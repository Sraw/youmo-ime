//! What lies in the place the user chose: each build's files, by the list beside this program, and the text pack for all
//! users. The folders above may be a user's: everything here is done while the place is held, and only what has a name of
//! ours is taken away.

use crate::order;
use crate::place::{Place, Refused, chosen, made, true_place};
use crate::{folders, installed_name};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{E_FAIL, HANDLE, LocalFree};
use windows::Win32::Security::Authorization::{ConvertStringSidToSidW, SE_FILE_OBJECT, SetSecurityInfo};
use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSID,
    SetKernelObjectSecurity,
};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, WRITE_DAC, WRITE_OWNER};
use windows::core::{Error, Result, w};
use youmo_pack::built::checker;
use youmo_pack::manifest::PackKind;
use youmo_win_common::engine::{ENGINE, refused};
use youmo_win_common::{descriptor, diag, held, installed};

/// The names of a build's files in its place, a line each: under Program Files, and once more in the place for a build
/// whose folder there is gone.
const LIST: &str = "files.txt";
// what the installer reads after a `place`, in this program's folder
const SAID: &str = "said";
// in the build's folder in the place: the installer's own, open from before [check] till it ends, the text pack as it came,
// and as it is mapped
const OPEN: &str = "installing";
const CAME: &str = "text.came";
const PART: &str = "text.part";
// beside the builds under Program Files: the installer has the one open for as long as it runs, this program the other
// while it changes something, as it may outlive an installer that is ended
const LOCKS: [&str; 2] = ["installing", "busy"];

const LOOK: Duration = Duration::from_millis(100);
// for an engine, a settings window that is ending by itself
const ENDS: Duration = Duration::from_secs(5);
const BUSY: Duration = Duration::from_secs(120);

fn same(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

/// Nobody else installs or removes while it lives.
pub struct Lock {
    _files: Vec<File>,
}

impl Lock {
    /// Against another of these programs, which is waited for.
    pub fn busy() -> Result<Lock> {
        let root = folders::root()?;
        // the installer's own, which a user could hold open after an installer that was ended
        let _ = administrators_only(&root.join(LOCKS[0]));
        let until = Instant::now() + BUSY;
        loop {
            match locked(&root.join(LOCKS[1])) {
                Err(_) if Instant::now() < until => std::thread::sleep(LOOK),
                taken => return Ok(Lock { _files: vec![taken?] }),
            }
        }
    }

    /// Against installers too: refused at once where one is open.
    pub fn alone() -> Result<Lock> {
        let installers = locked(&folders::root()?.join(LOCKS[0]))?;
        let mut lock = Lock::busy()?;
        lock._files.push(installers);
        Ok(lock)
    }
}

fn locked(path: &Path) -> Result<File> {
    let file = File::options().write(true).create(true).truncate(false).share_mode(0).open(path)?;
    let _ = administrators_only(path);
    Ok(file)
}

fn administrators_only(path: &Path) -> Result<()> {
    let rights = descriptor("D:P(A;;FA;;;SY)(A;;FA;;;BA)")?;
    let file = File::options().access_mode(WRITE_DAC.0).open(path)?;
    let what = DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION;
    // SAFETY: an open file, and a descriptor the system made, freed once used.
    unsafe {
        let done = SetKernelObjectSecurity(HANDLE(file.as_raw_handle()), what, rights);
        LocalFree(Some(windows::Win32::Foundation::HLOCAL(rights.0)));
        done
    }
}

// `volume`: the one it was on, where that is written down
fn open(top: &Path, volume: Option<&str>) -> Result<Place> {
    // that under Program Files is as Windows has it
    if same(top, &folders::root()?) {
        return Place::fixed(top);
    }
    let place = Place::open(top)?;
    if volume.is_none_or(|v| place.on_volume().is_ok_and(|on| on.eq_ignore_ascii_case(v))) {
        Ok(place)
    } else {
        Err(refused())
    }
}

// that of a build which is written down, its folder's name taken off
fn open_of(build: &str, folder: &Path) -> Result<Place> {
    let volume = installed::volume_of(build).ok_or_else(refused)?;
    let top = volume.rsplit_once('\\').ok_or_else(refused)?.0;
    open(folder.parent().ok_or_else(refused)?, Some(top))
}

/// `youmo-setup place <megabytes> <pack or -> <its megabytes> <place>`: the place made ready for this build. What came of
/// it is in [SAID]: `write` or `whole`, the pack being there already; else why it is refused. True: it is not.
pub fn place(megabytes: &str, pack: &str, pack_megabytes: &str, text: &str) -> Result<bool> {
    let own = folders::own()?;
    let _busy = Lock::busy()?;
    let bytes = |megabytes: &str| megabytes.parse::<u64>().map(|m| m << 20).map_err(|_| Error::from(E_FAIL));
    let pack = if pack == "-" { None } else { Some((pack, bytes(pack_megabytes)?)) };
    let ready = ready(&own, bytes(megabytes)?, pack, text);
    diag::note(|| format!("{text:?}: {ready:?}"));
    let said = match &ready {
        Ok(true) => "whole".to_owned(),
        Ok(false) => "write".to_owned(),
        Err((Refused::Room, need)) => format!("room {}", need.div_ceil(1 << 20)),
        Err((why, _)) => why.word().to_owned(),
    };
    fs::write(own.join(SAID), said)?;
    Ok(ready.is_ok())
}

// whether the pack is there already, which is then not written again; refused with the bytes that are needed
fn ready(own: &Path, files: u64, pack: Option<(&str, u64)>, text: &str) -> std::result::Result<bool, (Refused, u64)> {
    let other = |_| (Refused::Other, 0);
    let root = folders::root().map_err(other)?;
    let path = chosen(text).map_err(|why| (why, 0))?;
    let path = if same(&path, &root) { root.clone() } else { true_place(&path).map_err(|why| (why, 0))? };
    let build = installed_name(own).map_err(other)?;
    let place = if same(&path, &root) {
        Place::fixed(&root).map_err(other)?
    } else {
        Place::make(&path).map_err(|why| (why, 0))?
    };
    // all of it read: its name says only that it once was whole
    let there = pack.is_some_and(|(name, _)| checker().check_file(&place.path.join(name)).is_ok());
    // the one to be brought along from the place before
    let brought = installed::folder()
        .filter(|_| pack.is_none())
        .and_then(|b| installed::pack_of(b.file_name()?.to_str()?))
        .filter(|p| p.parent().is_none_or(|top| !same(top, &place.path)));
    let need = files
        + pack.filter(|_| !there).map_or(0, |(_, bytes)| bytes)
        + brought.and_then(|p| fs::metadata(p).ok()).map_or(0, |m| m.len());
    if place.free() < need {
        place.leave();
        return Err((Refused::Room, need));
    }
    let folder = place.path.join(&build);
    // written down first: what is there and is not would never go again
    let made = || if same(&folder, own) { Ok(()) } else { made(&folder) };
    let record = |top: String| installed::record(&build, &folder, &format!(r"{top}\{build}"));
    if place.on_volume().and_then(record).and_then(|()| made()).is_err() {
        let _ = installed::unrecord(&build);
        place.leave();
        return Err((Refused::Other, 0));
    }
    Ok(there)
}

/// `youmo-setup check`: the installer has [OPEN] open in the build's folder by now, so that none above it is renamed any
/// more: whether it is the folder [place] made.
pub fn check() -> Result<()> {
    let own = folders::own()?;
    let build = installed_name(&own)?;
    let folder = installed::place_of(&build).ok_or_else(refused)?;
    if same(&folder, &own) {
        return Ok(());
    }
    let held = held::Held::folder(&folder)?.administrators()?;
    let open = || File::options().write(true).open(folder.join(OPEN)).is_err_and(|e| e.kind() != ErrorKind::NotFound);
    if held.is_on(installed::volume_of(&build).as_deref())? && open() { Ok(()) } else { Err(refused()) }
}

/// Everything the installer has written is on the disk and the administrators', the starter would start it, and the build's
/// text pack is written down: `pack` where one came with it, else that of `before`. The place stays held with what this
/// gives.
pub fn finish(own: &Path, pack: Option<&str>, before: Option<&str>) -> Result<Place> {
    let build = installed_name(own)?;
    let folder = installed::place_of(&build).ok_or_else(refused)?;
    let place = open_of(&build, &folder)?;
    let fixed = same(&folder, own);
    owned(own)?;
    for file in fs::read_dir(own)?.flatten().map(|f| f.path()).filter(|f| f.is_file()) {
        owned(&file)?;
        // this program's own cannot be opened to write while it runs
        if !file.file_name().is_some_and(|n| n == "youmo-setup.exe" || n == OPEN) {
            flushed(&file)?;
        }
    }
    if !fixed {
        owned(&folder)?;
        fs::copy(own.join(LIST), folder.join(LIST))?;
        for name in listed(own).iter().map(String::as_str).chain([LIST]) {
            owned(&folder.join(name))?;
            flushed(&folder.join(name))?;
        }
    }
    // as the starter will, for every user
    for name in [ENGINE, installed::SETTINGS] {
        if !held::program(&build, own, name)?.file.is_file() {
            return Err(refused());
        }
    }
    let pack = match pack {
        Some(name) => Some(put(&place, &folder, &folder.join(CAME), name)?),
        None => before.and_then(|b| Some((b, installed::pack_of(b)?))).and_then(|(b, p)| bring(&place, &folder, b, &p)),
    };
    diag::note(|| format!("the text pack: {pack:?}"));
    if let Some(pack) = pack {
        installed::set_pack(&build, &pack)?;
    }
    Ok(place)
}

// An administrator's own where a policy makes who writes a file its owner, who may change its rights.
fn owned(path: &Path) -> Result<()> {
    let file = File::options().access_mode(WRITE_OWNER.0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(path)?;
    let mut administrators = PSID::default();
    // SAFETY: an open file and a SID the system made, small enough to be left to the process's end.
    unsafe {
        ConvertStringSidToSidW(w!("S-1-5-32-544"), &mut administrators)?;
        let handle = HANDLE(file.as_raw_handle());
        SetSecurityInfo(handle, SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, Some(administrators), None, None, None).ok()
    }
}

fn flushed(path: &Path) -> Result<()> {
    Ok(File::options().write(true).open(path)?.sync_all()?)
}

// The pack at `from` checked whole and written as it is mapped, then under its `name`: whatever is cut off before leaves
// nothing of that name. One there already is whole, [place] having read it.
fn put(place: &Place, folder: &Path, from: &Path, name: &str) -> Result<PathBuf> {
    let (part, to) = (folder.join(PART), place.path.join(name));
    if from.is_file() {
        let begun = checker().begin(from).ok().filter(|c| c.manifest().kind == PackKind::Text);
        let written = begun.map(|c| c.write_to(&part));
        if !matches!(&written, Some(Ok(m)) if order::pack_name(&m.content_sha256()) == name) {
            diag::note(|| format!("the text pack that came: {written:?}"));
            let _ = fs::remove_file(&part);
            return Err(E_FAIL.into());
        }
        owned(&part)?;
        flushed(&part)?;
        youmo_os_file::rename(&part, &to)?;
        if same(from, &folder.join(CAME)) {
            let _ = fs::remove_file(from);
        }
    }
    if !to.is_file() {
        return Err(E_FAIL.into());
    }
    owned(&to)?;
    Ok(to)
}

// None: that pack cannot be had any more, and the user is asked for one as where none came
fn bring(place: &Place, folder: &Path, before: &str, from: &Path) -> Option<PathBuf> {
    let top = from.parent()?;
    if same(top, &place.path) {
        return from.is_file().then(|| from.to_owned());
    }
    let _held = open_of(before, &installed::place_of(before)?).ok()?;
    put(place, folder, from, from.file_name()?.to_str()?).ok()
}

// plain names only
fn listed(folder: &Path) -> Vec<String> {
    let list = fs::read_to_string(folder.join(LIST)).unwrap_or_default();
    let plain = |n: &&str| !n.is_empty() && !n.contains(['\\', '/', ':']) && !n.starts_with('.');
    list.lines().map(str::trim).filter(plain).map(str::to_owned).collect()
}

/// `youmo-setup drop <folder>`: the installer gives up, and what was put into `folder`, this build's in the place, goes.
pub fn drop_this(folder: &str) -> Result<()> {
    let own = folders::own()?;
    let _busy = Lock::busy()?;
    let build = installed_name(&own)?;
    if installed::folder().is_some_and(|f| same(&f, &own)) {
        return Ok(());
    }
    let folder = Path::new(folder);
    // a first install that failed has taken all that was written down away
    let place = match installed::place_of(&build) {
        Some(written) => open_of(&build, &written)?,
        None if folder.file_name().is_some_and(|n| n.eq_ignore_ascii_case(&build)) => {
            open(folder.parent().ok_or_else(refused)?, None)?
        }
        None => return Err(refused()),
    };
    let names = listed(&own);
    let gone = emptied(&place, &build, &names);
    packs_gone(&place, Some(&build));
    diag::note(|| format!("not installed; all of it gone: {gone}"));
    if gone {
        let _ = installed::unrecord(&build);
    }
    left(place);
    Ok(())
}

fn left(place: Place) {
    if folders::root().is_ok_and(|root| same(&place.path, &root)) { drop(place) } else { place.leave() }
}

/// All builds but the installed one are taken away, in their places and under Program Files, with the text packs no build
/// is left of. `all`: that one too. The places something is left in, as where the drive is not there; true: programs have
/// some of it in use still, and Windows deletes that as it starts next.
pub fn sweep(all: bool) -> Result<(Vec<PathBuf>, bool)> {
    let root = folders::root()?;
    let folder = installed::folder();
    let keeps = folder.as_ref().and_then(|f| f.file_name()?.to_str());
    if !all && keeps.is_none() {
        return Ok((Vec::new(), false));
    }
    let keeps = keeps.filter(|_| !all);
    let written = installed::records();
    let mut stay = order::others(&written, keeps);
    let mut places: Vec<(PathBuf, Option<Place>)> = Vec::new();
    for build in &written {
        let Some(folder) = installed::place_of(build) else { continue };
        let Some(top) = folder.parent() else { continue };
        if !places.iter().any(|(p, held)| same(p, top) && held.is_some()) {
            let held = open_of(build, &folder);
            diag::note(|| format!("{}: {:?}", top.display(), held.as_ref().err()));
            places.push((top.to_owned(), held.ok()));
        }
    }
    stay.retain(|build| {
        let folder = installed::place_of(build);
        let place = places.iter().find(|(p, _)| folder.as_deref().and_then(Path::parent).is_some_and(|t| same(p, t)));
        // written down without a place, it has nothing anywhere
        let gone = match place {
            Some((_, Some(place))) => emptied(place, build, &listed(&root.join(build))),
            Some((_, None)) => false,
            None => true,
        };
        !(gone && installed::unrecord(build).is_ok())
    });
    let mut full = Vec::new();
    for (path, held) in places {
        let fixed = same(&path, &root);
        let Some(place) = held else {
            full.push(path);
            continue;
        };
        if !fixed {
            strays(&place, keeps);
        }
        packs_gone(&place, None);
        left(place);
        // what is still in use there goes as Windows starts
        if all && !fixed && path.exists() {
            full.push(path);
        }
    }
    full.dedup_by(|a, b| same(a, b));
    let waits = folders::sweep(&root, keeps, if all { &[] } else { &stay });
    Ok((full, waits))
}

// builds nothing says anything of any more: Windows was installed anew, or an installer before places swept them away
fn strays(place: &Place, keeps: Option<&str>) {
    let written = installed::records();
    for folder in fs::read_dir(&place.path).into_iter().flatten().flatten().map(|f| f.path()) {
        let Some(name) = folder.file_name().and_then(|n| n.to_str()) else { continue };
        let known = written.iter().map(String::as_str).chain(keeps).any(|b| b.eq_ignore_ascii_case(name));
        if order::Build::of(&folder).is_none() || known {
            continue;
        }
        // a link is no folder of ours, and is not looked into
        if held::Held::folder(&folder).and_then(held::Held::administrators).is_ok() {
            let gone = emptied(place, name, &listed(&folder));
            diag::note(|| format!("{name}, written down nowhere: gone {gone}"));
        }
    }
}

// The files of `build` in the place, named in `names`; under Program Files its folder goes whole later. True: nothing of it
// is left.
fn emptied(place: &Place, build: &str, names: &[String]) -> bool {
    let until = Instant::now() + ENDS;
    let folder = place.path.join(build);
    let mut gone = true;
    // every one is tried, whichever of them stays
    for name in [CAME, PART, OPEN] {
        gone &= removed(&folder.join(name), until);
    }
    if folders::root().is_ok_and(|root| same(&place.path, &root)) {
        return gone;
    }
    for name in names.iter().filter(|n| *n != LIST) {
        gone &= removed(&folder.join(name), until);
    }
    // last: it says what else there is
    if gone {
        gone = removed(&folder.join(LIST), until) && tried(until, || fs::remove_dir(&folder));
    }
    gone
}

// Every text pack in the place that no build, or none but `but`, has written down.
fn packs_gone(place: &Place, but: Option<&str>) {
    let written = installed::records();
    let used: Vec<PathBuf> =
        written.iter().filter(|b| Some(b.as_str()) != but).filter_map(|b| installed::pack_of(b)).collect();
    let fixed = folders::root().is_ok_and(|root| same(&place.path, &root));
    for file in fs::read_dir(&place.path).into_iter().flatten().flatten().map(|f| f.path()) {
        if !order::is_pack(&file) || used.iter().any(|p| same(p, &file)) || removed(&file, Instant::now() + ENDS) {
            continue;
        }
        // By a name no later installer finds: Windows deletes it by that as it starts next.
        let aside = place.path.join(format!("pack-{}.old", std::process::id()));
        if fixed && fs::rename(&file, &aside).is_ok() {
            folders::later(&aside);
        }
    }
}

fn removed(file: &Path, until: Instant) -> bool {
    tried(until, || fs::remove_file(file))
}

fn tried(until: Instant, remove: impl Fn() -> std::io::Result<()>) -> bool {
    loop {
        match remove() {
            Ok(()) => return true,
            Err(e) if e.kind() == ErrorKind::NotFound => return true,
            Err(_) if Instant::now() > until => return false,
            Err(_) => std::thread::sleep(LOOK),
        }
    }
}

/// The bytes of a build, its text pack too.
pub fn size(own: &Path) -> u64 {
    let build = installed_name(own).unwrap_or_default();
    let folder = installed::place_of(&build).filter(|f| !same(f, own));
    let pack = installed::pack_of(&build).and_then(|p| fs::metadata(p).ok()).map_or(0, |m| m.len());
    folders::size(own) + folder.map_or(0, |f| folders::size(&f)) + pack
}

#[cfg(test)]
mod tests {
    use super::*;

    // administrators alone may make a place
    #[test]
    fn what_is_taken_away_is_what_the_list_names_and_a_photo_stays() {
        let root = std::env::temp_dir().join(format!("youmo-files-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let there = File::options().read(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(&root).unwrap();
        let root = held::true_path(&there).unwrap();
        drop(there);
        let place = match Place::make(&root.join("Youmo")) {
            Err(Refused::Other) if std::env::var_os("CI").is_none() => {
                return println!("not looked at: this may not make a folder the administrators'");
            }
            place => place.unwrap_or_else(|e| panic!("{e:?}")),
        };
        let build = "0.8.2-01dc0a1b2c3d4e5f";
        let folder = place.path.join(build);
        made(&folder).unwrap();
        for name in ["engine", CAME, PART, "photo"] {
            fs::write(folder.join(name), "x").unwrap();
        }
        fs::write(folder.join(LIST), "engine\r\n..\\up\nC:\\x\n.hidden\n\ngone").unwrap();
        fs::write(place.path.join("up"), "x").unwrap();
        assert_eq!(listed(&folder), ["engine", "gone"]);
        assert!(!emptied(&place, build, &listed(&folder)), "the photo is in the way");
        let left = fs::read_dir(&folder).unwrap().flatten().map(|f| f.file_name()).collect::<Vec<_>>();
        assert_eq!(left, ["photo"]);
        fs::remove_file(folder.join("photo")).unwrap();
        assert!(emptied(&place, build, &[]) && !folder.exists());
        fs::remove_file(place.path.join("up")).unwrap();
        place.leave();
        assert!(!root.join("Youmo").exists());
        fs::remove_dir(&root).unwrap();
    }
}

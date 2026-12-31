//! What lies in the place the user chose: each build's files, by the list beside this program, and the text pack for all
//! users. The folders above may be a user's: everything here is done while the place is held, and only what has a name of
//! ours is taken away.

use crate::order;
use crate::place::{Place, Refused, chosen, made, true_place};
use crate::{folders, installed_name};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    E_FAIL, ERROR_ACCESS_DENIED, ERROR_DISK_FULL, ERROR_SHARING_VIOLATION, GENERIC_WRITE, HANDLE, LocalFree,
};
use windows::Win32::Security::Authorization::{ConvertStringSidToSidW, SE_FILE_OBJECT, SetSecurityInfo};
use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSID,
    SECURITY_ATTRIBUTES, SetKernelObjectSecurity,
};
use windows::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_BACKUP_SEMANTICS, FILE_SHARE_MODE, FILE_SHARE_READ,
    WRITE_DAC, WRITE_OWNER,
};
use windows::core::{Error, HSTRING, Result, w};
use youmo_pack::built::checker;
use youmo_pack::manifest::{Manifest, PackKind};
use youmo_win_common::engine::{ENGINE, refused};
use youmo_win_common::held::{self, Held};
use youmo_win_common::{descriptor, diag, installed};

/// The names of a build's files in its place, a line each: under Program Files, and once more in the place for a build
/// whose folder there is gone.
const LIST: &str = "files.txt";
// what the installer reads after a `place`, in this program's folder
const SAID: &str = "said";
// in the build's folder in the place: the one the installer has open from before [check] till all is there, the text pack as it came,
// as it is mapped, and one of its name that was not whole
const OPEN: &str = "installing";
const CAME: &str = "text.came";
const PART: &str = "text.part";
const OLD: &str = "text.old";
// beside the builds under Program Files: the installer has the one open for as long as it runs, this program the other
// while it changes something, as it may outlive an installer that is ended
const LOCKS: [&str; 2] = ["installing", "busy"];

const LOOK: Duration = Duration::from_millis(100);
// for an engine, a settings window that is ending by itself
const ENDS: Duration = Duration::from_secs(5);
const BUSY: Duration = Duration::from_secs(120);
// for a scanner that has a file just written open
const SCANNED: Duration = Duration::from_secs(3);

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
            match locked(&root.join(LOCKS[1]), 0) {
                Err(_) if Instant::now() < until => std::thread::sleep(LOOK),
                taken => return Ok(Lock { _files: vec![taken?] }),
            }
        }
    }

    /// Against installers too: refused at once where one is open.
    pub fn alone() -> Result<Lock> {
        // shared with who only reads: a user may have it open since before it was the administrators' alone
        let installers = locked(&folders::root()?.join(LOCKS[0]), FILE_SHARE_READ.0)?;
        let mut lock = Lock::busy()?;
        lock._files.push(installers);
        Ok(lock)
    }
}

fn locked(path: &Path, share: u32) -> Result<File> {
    let file = File::options().write(true).create(true).truncate(false).share_mode(share).open(path)?;
    let _ = administrators_only(path);
    Ok(file)
}

const ALONE: &str = "O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)";

// An empty file that is the administrators' alone from the start: a user who could open it for a moment could hold it.
fn made_alone(path: &Path) -> Result<()> {
    let with = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor(ALONE)?.0,
        bInheritHandle: false.into(),
    };
    let (path, none) = (HSTRING::from(path), FILE_SHARE_MODE::default());
    // SAFETY: a string and a structure that outlive the call; the handle is nobody else's.
    unsafe {
        let file = CreateFileW(&path, GENERIC_WRITE.0, none, Some(&with), CREATE_NEW, FILE_ATTRIBUTE_NORMAL, None)?;
        drop(OwnedHandle::from_raw_handle(file.0));
    }
    Ok(())
}

// Whether an installer has it open: it lets others read, which no user may.
fn is_held(path: &Path) -> bool {
    let to_write = File::options().write(true).open(path);
    to_write.is_err_and(|e| e.raw_os_error() == Some(ERROR_SHARING_VIOLATION.0 as i32))
}

fn administrators_only(path: &Path) -> Result<()> {
    let rights = descriptor(ALONE)?;
    let file = File::options().access_mode(WRITE_DAC.0).open(path)?;
    let what = DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION;
    // SAFETY: an open file, and a descriptor the system made, freed once used.
    unsafe {
        let done = SetKernelObjectSecurity(HANDLE(file.as_raw_handle()), what, rights);
        LocalFree(Some(windows::Win32::Foundation::HLOCAL(rights.0)));
        done
    }
}

fn open(top: &Path, volume: &str) -> Result<Place> {
    // that under Program Files is as Windows has it
    if same(top, &folders::root()?) {
        return Place::fixed(top);
    }
    let place = Place::open(top)?;
    if place.on_volume()?.eq_ignore_ascii_case(volume) { Ok(place) } else { Err(refused()) }
}

// The place of a build that is written down, by its path and by the volume's own name: two disks may have had one letter.
fn top_of(build: &str) -> Option<(PathBuf, String)> {
    let top = installed::place_of(build)?.parent()?.to_owned();
    Some((top, installed::volume_of(build)?.rsplit_once('\\')?.0.to_owned()))
}

// How many folders above that place were made for it, by whichever build of ours: an update finds them there.
fn made_above(top: &(PathBuf, String)) -> u32 {
    let in_it = installed::records().into_iter().filter(|b| top_of(b).is_some_and(|t| is_it(&t, top)));
    in_it.map(|b| installed::above_of(&b)).max().unwrap_or(0)
}

fn is_it(a: &(PathBuf, String), b: &(PathBuf, String)) -> bool {
    same(&a.0, &b.0) && a.1.eq_ignore_ascii_case(&b.1)
}

fn open_of(build: &str) -> Result<Place> {
    let (top, volume) = top_of(build).ok_or_else(refused)?;
    open(&top, &volume)
}

// tried again while a scanner may be what is in the way
fn patient<T>(mut go: impl FnMut() -> Result<T>) -> Result<T> {
    let until = Instant::now() + SCANNED;
    let in_the_way = [ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION].map(|e| e.to_hresult());
    loop {
        match go() {
            Err(e) if in_the_way.contains(&e.code()) && Instant::now() < until => std::thread::sleep(LOOK),
            done => return done,
        }
    }
}

fn is_fixed(place: &Place) -> bool {
    folders::root().is_ok_and(|root| same(&place.path, &root))
}

// Whether the text pack `name` lies in the place, read through, as the engine maps it, and nobody else may change it: one
// may have been put there before the place was ours.
fn whole(place: &Place, name: &str) -> bool {
    let path = place.path.join(name);
    if !path.is_file() {
        return false;
    }
    let held = patient(|| Held::file(&path)).and_then(|h| if is_fixed(place) { Ok(h) } else { h.administrators() });
    let ours = |m: &Manifest| m.kind == PackKind::Text && order::pack_name(&m.content_sha256()) == name;
    held.is_ok() && checker().installed(&path).is_ok() && checker().check_file(&path).is_ok_and(|m| ours(&m))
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
    let there = pack.is_some_and(|(name, _)| whole(&place, name));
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
    // written down first, and the list the first file: what is there and is in neither would never go again
    let made = || {
        if !same(&folder, own) {
            made(&folder)?;
            fs::copy(own.join(LIST), folder.join(LIST))?;
            flushed(&folder.join(LIST))?;
        }
        // made while the place is held: the installer, which has its path alone, only opens it
        made_alone(&folder.join(OPEN))?;
        flushed(&own.join(LIST))
    };
    let record = |top: String| {
        let volume = format!(r"{top}\{build}");
        installed::record(&build, &folder, &volume, place.above().max(made_above(&(place.path.clone(), top))))
    };
    if place.on_volume().and_then(record).and_then(|()| made()).is_err() {
        taken(&place, &build, &listed(own));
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
    // the file first: while it is open nothing above it is renamed, and what is looked at after stays so
    let open = File::open(folder.join(OPEN))?;
    if !same(&held::true_path(&open)?, &folder.join(OPEN)) || !held::administrators_alone(&open)? {
        return Err(refused());
    }
    let held = Held::folder(&folder)?.administrators()?;
    let on = held.is_on(installed::volume_of(&build).as_deref())?;
    if on && is_held(&folder.join(OPEN)) { Ok(()) } else { Err(refused()) }
}

/// Everything the installer has written is on the disk and the administrators', the starter would start it, and the build's
/// text pack is written down: `pack` where one came with it, else that of `before`. The place stays held with what this
/// gives.
pub fn finish(own: &Path, pack: Option<&str>, before: Option<&str>) -> Result<Place> {
    let build = installed_name(own)?;
    let folder = installed::place_of(&build).ok_or_else(refused)?;
    let place = open_of(&build)?;
    owned(own)?;
    for file in fs::read_dir(own)?.flatten().map(|f| f.path()).filter(|f| f.is_file()) {
        owned(&file)?;
        // this program's own cannot be opened to write while it runs
        if !file.file_name().is_some_and(|n| n == "youmo-setup.exe" || n == OPEN) {
            flushed(&file)?;
        }
    }
    if !same(&folder, own) {
        owned(&folder)?;
        for name in listed(own).iter().map(String::as_str).chain([LIST]) {
            owned(&folder.join(name))?;
            flushed(&folder.join(name))?;
        }
    }
    // as the starter will, for every user
    for name in [ENGINE, installed::SETTINGS] {
        if !patient(|| held::program(&build, own, name))?.file.is_file() {
            return Err(refused());
        }
    }
    let pack = match pack {
        Some(name) => Some(put(&place, &build, &folder.join(CAME), name)?),
        None => before.and_then(|b| Some((b, installed::pack_of(b)?))).and_then(|(b, p)| bring(&place, &build, b, &p)),
    };
    diag::note(|| format!("the text pack: {pack:?}"));
    Ok(place)
}

// An administrator's own where a policy makes who writes a file its owner, who may change its rights.
fn owned(path: &Path) -> Result<()> {
    let open = || File::options().access_mode(WRITE_OWNER.0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(path);
    let file = patient(|| Ok(open()?))?;
    let mut administrators = PSID::default();
    // SAFETY: an open file and a SID the system made, small enough to be left to the process's end.
    unsafe {
        ConvertStringSidToSidW(w!("S-1-5-32-544"), &mut administrators)?;
        let handle = HANDLE(file.as_raw_handle());
        SetSecurityInfo(handle, SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, Some(administrators), None, None, None).ok()
    }
}

fn flushed(path: &Path) -> Result<()> {
    patient(|| Ok(File::options().write(true).open(path)?.sync_all()?))
}

// The text pack `name` in the place, for `build`: the one that is there, else that at `from`, checked and written as it is
// mapped, then given its name, so that whatever is cut off before leaves nothing of that name.
fn put(place: &Place, build: &str, from: &Path, name: &str) -> Result<PathBuf> {
    let folder = place.path.join(build);
    let (part, to, old) = (folder.join(PART), place.path.join(name), folder.join(OLD));
    if whole(place, name) {
        installed::set_pack(build, &to)?;
        return Ok(to);
    }
    let begun = checker().begin(from).ok().filter(|c| c.manifest().kind == PackKind::Text);
    let need = begun.as_ref().map_or(0, |c| c.manifest().size());
    let written = begun.map(|c| c.write_to(&part));
    if !matches!(&written, Some(Ok(m)) if order::pack_name(&m.content_sha256()) == name) {
        diag::note(|| format!("the text pack that came: {written:?}"));
        let _ = fs::remove_file(&part);
        // the refusal has no code, only the system's words
        let full = matches!(&written, Some(Err(_))) && place.free() < need;
        return Err(if full { ERROR_DISK_FULL.into() } else { E_FAIL.into() });
    }
    owned(&part)?;
    flushed(&part)?;
    // an engine that has it mapped lets it be renamed, but not replaced
    let aside = to.exists() && youmo_os_file::rename(&to, &old).is_ok();
    // written down before it is there: what is cut off here is taken away with the build
    let done = installed::set_pack(build, &to).and_then(|()| Ok(youmo_os_file::rename(&part, &to)?));
    if done.is_err() && aside {
        let _ = youmo_os_file::rename(&old, &to);
    }
    done?;
    if same(from, &folder.join(CAME)) {
        let _ = fs::remove_file(from);
    }
    Ok(to)
}

// None: that pack cannot be had any more, and the user is asked for one as where none came
fn bring(place: &Place, build: &str, before: &str, from: &Path) -> Option<PathBuf> {
    let _held = if same(from.parent()?, &place.path) { None } else { Some(open_of(before).ok()?) };
    put(place, build, from, from.file_name()?.to_str()?).ok()
}

// plain names only
fn listed(folder: &Path) -> Vec<String> {
    let list = fs::read_to_string(folder.join(LIST)).unwrap_or_default();
    let plain = |n: &&str| !n.is_empty() && !n.contains(['\\', '/', ':']) && !n.starts_with('.');
    list.lines().map(str::trim).filter(plain).map(str::to_owned).collect()
}

// The names of the files a build has in the place. An installer before places takes the list under Program Files away.
fn names_of(place: &Place, build: &str) -> Vec<String> {
    let names = folders::root().map(|root| listed(&root.join(build))).unwrap_or_default();
    let folder = place.path.join(build);
    if names.is_empty() && Held::folder(&folder).and_then(Held::administrators).is_ok() {
        return listed(&folder);
    }
    names
}

/// `youmo-setup drop`: the installer gives up, and what was put into this build's folder in the place goes.
pub fn drop_this() -> Result<()> {
    let own = folders::own()?;
    let _busy = Lock::busy()?;
    let build = installed_name(&own)?;
    if installed::folder().is_some_and(|f| same(&f, &own)) {
        return Ok(());
    }
    // asked before its record goes
    let above = installed::above_of(&build);
    let place = open_of(&build)?.made_with(above);
    let gone = taken(&place, &build, &listed(&own));
    diag::note(|| format!("not installed; all of it gone: {gone}"));
    if is_fixed(&place) {
        packs_gone(&place);
    }
    left(place);
    // of a first installation nothing stays
    if installed::folder().is_none() && installed::floor().is_none() {
        let _ = installed::forget();
    }
    Ok(())
}

fn left(place: Place) {
    if is_fixed(&place) { drop(place) } else { place.leave() }
}

/// All builds but the installed one are taken away, in their places and under Program Files, with the text packs no build
/// is left of. `all`: that one too. In a place the user chose only what is written down goes: another Windows of the
/// computer may have its own there, and then no text pack does. The places something of ours is left in, as where the drive is not there; true:
/// programs have some of it in use still, and Windows deletes that as it starts next.
pub fn sweep(all: bool) -> Result<(Vec<PathBuf>, bool)> {
    let root = folders::root()?;
    let folder = installed::folder();
    let keeps = folder.as_ref().and_then(|f| f.file_name()?.to_str());
    if !all && keeps.is_none() {
        return Ok((Vec::new(), false));
    }
    let keeps = keeps.filter(|_| !all);
    let mut stay = order::others(&installed::records(), keeps);
    let mut places: Vec<((PathBuf, String), Option<Place>)> = Vec::new();
    stay.retain(|build| {
        let Some(top) = top_of(build) else {
            // written down without a place, it has nothing anywhere
            return installed::unrecord(build).is_err();
        };
        let at = places.iter().position(|(p, _)| is_it(p, &top)).unwrap_or_else(|| {
            // before a record of it goes
            let above = made_above(&top);
            let place = open_of(build).map(|p| p.made_with(above));
            diag::note(|| format!("{}: {:?}", top.0.display(), place.as_ref().err()));
            places.push((top.clone(), place.ok()));
            places.len() - 1
        });
        !places[at].1.as_ref().is_some_and(|place| taken(place, build, &names_of(place, build)))
    });
    places.into_iter().filter_map(|(_, place)| place).for_each(left);
    if let Some((_place, build)) = keeps.and_then(|k| Some((open_of(k).ok()?, k))) {
        // the engine that had the one open has ended by now, and the installer has closed the other
        for name in [OLD, OPEN] {
            let _ = installed::place_of(build).is_some_and(|f| removed(&f.join(name), Instant::now() + ENDS));
        }
    }
    packs_gone(&Place::fixed(&root)?);
    let mut full: Vec<PathBuf> = stay.iter().filter_map(|b| top_of(b)).map(|t| t.0).collect();
    full.retain(|p| !same(p, &root));
    full.sort();
    full.dedup_by(|a, b| same(a, b));
    let waits = folders::sweep(&root, keeps, if all { &[] } else { &stay });
    Ok((full, waits))
}

// The files of `build` in the place, its text pack where no other build has it, then its record. False: something is left,
// and the record with it.
fn taken(place: &Place, build: &str, names: &[String]) -> bool {
    let written = installed::records();
    // where it cannot be read, there may be one
    let shared = fs::read_dir(&place.path)
        .map_or(true, |all| order::has_unknown(&all.flatten().map(|f| f.path()).collect::<Vec<_>>(), &written));
    let packs: Vec<_> = written.into_iter().filter_map(|b| Some((installed::pack_of(&b)?, b))).collect();
    // under Program Files [packs_gone] does it
    let pack = order::own_pack(&packs, build)
        .filter(|p| !shared && !is_fixed(place) && p.parent().is_some_and(|t| same(t, &place.path)));
    emptied(place, build, names)
        && pack.is_none_or(|p| removed(p, Instant::now() + ENDS))
        && installed::unrecord(build).is_ok()
}

// The files of `build` in the place, named in `names`; under Program Files its folder goes whole later. True: nothing of it
// is left.
fn emptied(place: &Place, build: &str, names: &[String]) -> bool {
    let until = Instant::now() + ENDS;
    let folder = place.path.join(build);
    let mut gone = true;
    // every one is tried, whichever of them stays
    for name in [CAME, PART, OLD, OPEN] {
        gone &= removed(&folder.join(name), until);
    }
    if is_fixed(place) {
        return gone;
    }
    for name in names.iter().filter(|n| *n != LIST) {
        gone &= removed(&folder.join(name), until);
    }
    // last: it says what else there is, but where it was not read
    if gone && !names.is_empty() {
        gone = removed(&folder.join(LIST), until);
    }
    gone && tried(until, || fs::remove_dir(&folder))
}

// Every text pack under Program Files that no build has written down.
fn packs_gone(place: &Place) {
    let used: Vec<PathBuf> = installed::records().iter().filter_map(|b| installed::pack_of(b)).collect();
    for file in fs::read_dir(&place.path).into_iter().flatten().flatten().map(|f| f.path()) {
        if !order::is_pack(&file) || used.iter().any(|p| same(p, &file)) || removed(&file, Instant::now() + ENDS) {
            continue;
        }
        // By a name no later installer finds: Windows deletes it by that as it starts next.
        let spare = |n: u32| place.path.join(format!("pack-{}-{n}.old", std::process::id()));
        let aside = (0..).map(spare).find(|p| !p.exists());
        if let Some(aside) = aside.filter(|aside| fs::rename(&file, aside).is_ok()) {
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
        for name in ["engine", CAME, PART, OLD, "photo"] {
            fs::write(folder.join(name), "x").unwrap();
        }
        let open = folder.join(OPEN);
        made_alone(&open).unwrap();
        assert!(made_alone(&open).is_err(), "there is one");
        let alone = |path: &Path| held::administrators_alone(&File::open(path).unwrap()).unwrap();
        assert!(alone(&open) && !alone(&folder.join("engine")), "every user reads what else is there");
        assert!(!is_held(&open) && !is_held(&folder.join("none")));
        // as NSIS opens it
        let installers = File::options().read(true).share_mode(FILE_SHARE_READ.0).open(&open).unwrap();
        assert!(is_held(&open) && alone(&open));
        drop(installers);
        fs::write(folder.join(LIST), "engine\r\n..\\up\nC:\\x\n.hidden\n\ngone").unwrap();
        fs::write(place.path.join("up"), "x").unwrap();
        assert_eq!(listed(&folder), ["engine", "gone"]);
        assert_eq!(names_of(&place, build), ["engine", "gone"], "there is none under Program Files");
        assert!(!emptied(&place, build, &[]) && folder.join(LIST).is_file(), "it was not read");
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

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
use windows::Win32::Foundation::{E_FAIL, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Security::Authorization::{ConvertStringSidToSidW, SE_FILE_OBJECT, SetSecurityInfo};
use windows::Win32::Security::{OWNER_SECURITY_INFORMATION, PSID};
use windows::Win32::Storage::FileSystem::WRITE_OWNER;
use windows::core::{Error, Result, w};
use youmo_pack::built::checker;
use youmo_win_common::{diag, installed};

/// The names of a build's files in its place, a line each.
const LIST: &str = "files.txt";
// what the installer waits for one of, in this program's folder
const HELD: &str = "held";
const REFUSED: &str = "refused";
const PART: &str = "text.part";
// the installer's own, open for as long as it runs
const LOCK: &str = "installing";

const LOOK: Duration = Duration::from_millis(100);
// for an engine, a settings window that is ending by itself
const ENDS: Duration = Duration::from_secs(5);

fn same(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

fn open(top: &Path) -> Result<Place> {
    // that under Program Files is as Windows has it
    if same(top, &folders::root()?) { Place::fixed(top) } else { Place::open(top) }
}

/// `youmo-setup hold <megabytes> <pack or -> <place>`: the place made ready for this build and held until the installer has
/// ended or taken [HELD] away; what was put there goes again where this build is not the installed one by then.
pub fn hold(megabytes: &str, pack: &str, place: &str) -> Result<()> {
    let own = folders::own()?;
    let need = megabytes.parse::<u64>().map_err(|_| E_FAIL)? << 20;
    let pack = (pack != "-").then_some(pack);
    let (place, whole) = match ready(&own, need, pack, place) {
        Ok(ready) => ready,
        Err(why) => {
            diag::note(|| format!("{place:?} is refused: {why:?}"));
            return tell(&own, REFUSED, why.word());
        }
    };
    diag::note(|| format!("{} is held, the pack there already: {whole}", place.path.display()));
    tell(&own, HELD, if whole { "whole" } else { "write" })?;
    let lock = folders::root()?.join(LOCK);
    let installer_runs = || File::options().write(true).open(&lock).is_err_and(|e| e.kind() != ErrorKind::NotFound);
    while own.join(HELD).exists() && installer_runs() {
        std::thread::sleep(LOOK);
    }
    if installed::folder().is_some_and(|f| same(&f, &own)) {
        return Ok(());
    }
    let build = installed_name(&own)?;
    // not from what is written down: a first install that failed has taken all of that away
    let (folder, pack) =
        (place.path.join(&build), pack.map(|p| place.path.join(p)).or_else(|| installed::pack_of(&build)));
    let gone = emptied(place, &build, &folder, pack);
    let _ = installed::unrecord(&build);
    diag::note(|| format!("not installed; all of it gone: {gone}"));
    Ok(())
}

// seen by the installer only once it is whole
fn tell(own: &Path, name: &str, word: &str) -> Result<()> {
    let new = own.join("told");
    fs::write(&new, word)?;
    Ok(fs::rename(new, own.join(name))?)
}

// and whether the pack is there already, which is then not written again
fn ready(own: &Path, need: u64, pack: Option<&str>, text: &str) -> std::result::Result<(Place, bool), Refused> {
    let other = |_| Refused::Other;
    let root = folders::root().map_err(other)?;
    let path = chosen(text)?;
    let path = if same(&path, &root) { root } else { true_place(&path)? };
    let build = installed_name(own).map_err(other)?;
    let place = if same(&path, &folders::root().map_err(other)?) {
        Place::fixed(&path).map_err(other)?
    } else {
        Place::make(&path)?
    };
    // of an installer that was cut off; then all of the pack is read: its name says only that it once was whole
    let _ = fs::remove_file(place.path.join(PART));
    let there = pack.map(|p| place.path.join(p)).filter(|p| checker().check_file(p).is_ok());
    let size = |p: &PathBuf| fs::metadata(p).map_or(0, |m| m.len());
    // the one to be brought along from the place before
    let brought = installed::folder()
        .filter(|_| pack.is_none())
        .and_then(|b| installed::pack_of(b.file_name()?.to_str()?))
        .filter(|p| p.parent().is_none_or(|top| !same(top, &place.path)));
    let need = (need + brought.as_ref().map_or(0, size)).saturating_sub(there.as_ref().map_or(0, size));
    if place.free() < need {
        place.leave();
        return Err(Refused::Room);
    }
    let folder = place.path.join(&build);
    // written down first: what is there and is not would never go again
    let made = || if same(&folder, own) { Ok(()) } else { made(&folder) };
    let record = |top: String| installed::record(&build, &folder, &format!(r"{top}\{build}"));
    if place.held.on_volume().and_then(record).and_then(|()| made()).is_err() {
        let _ = installed::unrecord(&build);
        place.leave();
        return Err(Refused::Other);
    }
    Ok((place, there.is_some()))
}

/// Everything the installer has written is on the disk and the administrators', and the build's text pack is written down:
/// `pack` where one came with it, else that of `before`.
pub fn finish(own: &Path, pack: Option<&str>, before: Option<&str>) -> Result<()> {
    let build = installed_name(own)?;
    let folder = installed::place_of(&build).unwrap_or_else(|| own.to_owned());
    let place = open(folder.parent().ok_or(E_FAIL)?)?;
    for name in listed(own) {
        ours(&folder.join(name))?;
    }
    if !same(&folder, own) {
        for file in fs::read_dir(own)?.flatten() {
            // the installer's page is told by some of them, which come and go
            if ![HELD, REFUSED].iter().any(|n| file.file_name() == *n) {
                let _ = ours(&file.path());
            }
        }
    }
    let pack = match pack {
        Some(name) => Some(put(&place, name)?),
        None => before.and_then(installed::pack_of).and_then(|p| bring(&place, &p)),
    };
    diag::note(|| format!("the text pack: {pack:?}"));
    if let Some(pack) = pack { installed::set_pack(&build, &pack) } else { Ok(()) }
}

// An administrator's own where a policy makes who writes a file its owner, who may change its rights.
fn ours(file: &Path) -> Result<()> {
    let mut open = File::options();
    let file = open.access_mode(GENERIC_READ.0 | GENERIC_WRITE.0 | WRITE_OWNER.0).open(file)?;
    let mut administrators = PSID::default();
    // SAFETY: an open file and a SID the system made, small enough to be left to the process's end.
    unsafe {
        ConvertStringSidToSidW(w!("S-1-5-32-544"), &mut administrators)?;
        let handle = HANDLE(file.as_raw_handle());
        SetSecurityInfo(handle, SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, Some(administrators), None, None, None)
            .ok()?;
    }
    Ok(file.sync_all()?)
}

fn put(place: &Place, name: &str) -> Result<PathBuf> {
    let (part, to) = (place.path.join(PART), place.path.join(name));
    if part.is_file() {
        let read = checker().check_file(&part);
        if !read.as_ref().is_ok_and(|m| order::pack_name(&m.content_sha256()) == name) {
            diag::note(|| format!("the text pack that came: {read:?}"));
            return Err(E_FAIL.into());
        }
        ours(&part)?;
        youmo_os_file::rename(&part, &to)?;
    }
    if to.is_file() { Ok(to) } else { Err(E_FAIL.into()) }
}

// None: that pack cannot be had any more, and the user is asked for one as where none came
fn bring(place: &Place, from: &Path) -> Option<PathBuf> {
    let top = from.parent()?;
    if same(top, &place.path) {
        return from.is_file().then(|| from.to_owned());
    }
    let _held = open(top).ok()?;
    let part = place.path.join(PART);
    let copied = youmo_os_file::create_anew(&part).and_then(|mut to| std::io::copy(&mut File::open(from)?, &mut to));
    let name = from.file_name()?.to_str()?;
    let put = copied.map_err(Error::from).and_then(|_| put(place, name)).ok();
    if put.is_none() {
        let _ = fs::remove_file(&part);
    }
    put
}

// plain names only
fn listed(own: &Path) -> Vec<String> {
    let list = fs::read_to_string(own.join(LIST)).unwrap_or_default();
    let plain = |n: &&str| !n.is_empty() && !n.contains(['\\', '/', ':']) && !n.starts_with('.');
    list.lines().map(str::trim).filter(plain).map(str::to_owned).collect()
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
    let mut left = Vec::new();
    let mut stay = Vec::new();
    for build in order::others(&installed::records(), keeps) {
        if !clear(&build) {
            left.extend(installed::place_of(&build).and_then(|p| Some(p.parent()?.to_owned())));
            stay.push(build);
        }
    }
    left.dedup();
    let waits = folders::sweep(&root, keeps, if all { &[] } else { &stay });
    Ok((left, waits))
}

// A build written down is, once nothing of it is left in its place, no more. Its folder under Program Files stays, with
// the list of its files.
fn clear(build: &str) -> bool {
    let Some(folder) = installed::place_of(build) else { return true };
    let Some(top) = folder.parent() else { return false };
    match open(top) {
        Ok(place) => emptied(place, build, &folder, installed::pack_of(build)) && installed::unrecord(build).is_ok(),
        Err(e) => {
            diag::note(|| format!("{} is left alone: {e}", top.display()));
            false
        }
    }
}

// `folder`, the build's own in the place, and `pack` where no other build has it. True: nothing of them is left.
fn emptied(place: Place, build: &str, folder: &Path, pack: Option<PathBuf>) -> bool {
    let Ok(root) = folders::root() else { return false };
    let fixed = same(&place.path, &root);
    let until = Instant::now() + ENDS;
    let mut gone = removed(&place.path.join(PART), until);
    if !fixed {
        // every one is tried, whichever of them stays
        for name in listed(&root.join(build)) {
            gone &= removed(&folder.join(name), until);
        }
        gone &= fs::remove_dir(folder).is_ok() || !folder.exists();
    }
    let others = |p: &Path| {
        installed::records().iter().any(|b| b != build && installed::pack_of(b).is_some_and(|of| same(&of, p)))
    };
    let ours = |p: &PathBuf| p.parent().is_some_and(|top| same(top, &place.path)) && order::is_pack(p) && !others(p);
    if let Some(pack) = pack.filter(ours) {
        gone &= removed(&pack, until);
    }
    if !fixed {
        place.leave();
    }
    gone
}

fn removed(file: &Path, until: Instant) -> bool {
    loop {
        match fs::remove_file(file) {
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

//! The user's files on their way to the input method and back. macOS lets a program have what its own user picked in it,
//! and the input method was picked nothing: a file is copied to `run/in` for it, and what it writes to `run/out` goes
//! from there to where the user wants it. It empties both as it starts.

use crate::door::Door;
use crate::kinds::Kind;
use objc2_foundation::{
    NSFileManager, NSFileManagerItemReplacementOptions, NSSearchPathDirectory,
    NSSearchPathDomainMask, NSURL,
};
use serde_json::{Value as Json, json};
use std::ffi::CString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use youmo_desk_socket::system::free;

static NEXT: AtomicU32 = AtomicU32::new(0);
const WAYS: [&str; 2] = ["in", "out"];

// a folder of one file's own, gone with it: the file keeps its name, which the engine tells the user
struct Passed(PathBuf);

impl Passed {
    fn new(run: &Path, way: &str) -> io::Result<Passed> {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = run
            .join(way)
            .join(format!("{}-{number}", std::process::id()));
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)?;
        Ok(Passed(dir))
    }
}

impl Drop for Passed {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// What a program that ended with a file on its way left there: the input method may run for weeks before it starts again.
pub fn clear(run: &Path) {
    let all = WAYS
        .iter()
        .filter_map(|way| fs::read_dir(run.join(way)).ok());
    for dir in all.flatten().flatten() {
        let name = dir.file_name();
        let pid = name
            .to_str()
            .and_then(|n| n.split('-').next()?.parse().ok());
        // SAFETY: signal 0 only asks whether there is such a process.
        if pid.is_some_and(|pid: i32| pid > 0 && unsafe { libc::kill(pid, 0) } != 0) {
            drop(Passed(dir.path()));
        }
    }
}

/// `kind` asked of the engine with the file the user picked at `at`.
pub fn ask(door: &Door, run: &Path, kind: &Kind, at: &Path) -> Json {
    // first, as an engine that starts empties the folders, and where none does nothing is to be written
    let there = door.ask(&json!({"do": "hello"}));
    if there.get("error").is_some() {
        return there;
    }
    passed(door, run, kind, at).unwrap_or_else(|e| wrong(&e, kind, run, at))
}

// as the engine says it, had it been the one with no room
fn wrong(e: &io::Error, kind: &Kind, run: &Path, at: &Path) -> Json {
    use io::ErrorKind::{QuotaExceeded, StorageFull};
    if !matches!(e.kind(), StorageFull | QuotaExceeded) {
        return json!({"error": "io", "why": e.to_string()});
    }
    match (kind.ask, fs::metadata(at), free(run)) {
        // the copy on its way, and the pack itself
        ("pack.file", Ok(pack), Some(free)) => {
            json!({"error": "pack.no_room", "need": pack.len() * 2, "free": free})
        }
        _ => json!({"error": "no_room"}),
    }
}

// `at` as `file`: on one disk it takes no room, and on another as much as it has
fn copied(at: &Path, file: &Path, run: &Path) -> io::Result<()> {
    let from = fs::metadata(at)?;
    if from.dev() != fs::metadata(run)?.dev() && free(run).is_some_and(|f| f < from.len()) {
        return Err(io::ErrorKind::StorageFull.into());
    }
    fs::copy(at, file)?;
    // one locked in the Finder has a locked copy, which nobody could remove
    let name = CString::new(file.as_os_str().as_bytes())?;
    // SAFETY: `name` ends in a 0.
    match unsafe { libc::chflags(name.as_ptr(), 0) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

fn passed(door: &Door, run: &Path, kind: &Kind, at: &Path) -> io::Result<Json> {
    let name = at.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let way = Passed::new(run, if kind.saves { "out" } else { "in" })?;
    let file = way.0.join(name);
    if !kind.saves {
        copied(at, &file, run)?;
    }
    let answer = door.ask(&json!({"do": kind.ask, "path": file}));
    if kind.saves && answer.get("error").is_none() {
        put(&file, at)?;
    }
    Ok(answer)
}

/// `file` in the place of what is at `to`, which stays as it is where that fails.
fn put(file: &Path, to: &Path) -> io::Result<()> {
    let wrong = |e: objc2::rc::Retained<objc2_foundation::NSError>| {
        io::Error::other(e.localizedDescription().to_string())
    };
    let files = NSFileManager::defaultManager();
    let to_url = NSURL::from_file_path(to).ok_or(io::ErrorKind::InvalidInput)?;
    // on the same disk as `to`, and where macOS lets this program write without asking
    let beside = files
        .URLForDirectory_inDomain_appropriateForURL_create_error(
            NSSearchPathDirectory::ItemReplacementDirectory,
            NSSearchPathDomainMask::UserDomainMask,
            Some(&to_url),
            true,
        )
        .map_err(wrong)?;
    let dir = beside.to_file_path().ok_or(io::ErrorKind::InvalidInput)?;
    let copy = dir.join(to.file_name().ok_or(io::ErrorKind::InvalidInput)?);
    let done = fs::copy(file, &copy)
        .and_then(|_| fs::File::open(&copy)?.sync_all())
        .and_then(|()| {
            let from = NSURL::from_file_path(&copy).ok_or(io::ErrorKind::InvalidInput)?;
            if fs::symlink_metadata(to).is_ok() {
                files
                    .replaceItemAtURL_withItemAtURL_backupItemName_options_resultingItemURL_error(
                        &to_url,
                        &from,
                        None,
                        NSFileManagerItemReplacementOptions::UsingNewMetadataOnly,
                        None,
                    )
                    .map_err(wrong)
            } else {
                files
                    .moveItemAtURL_toURL_error(&from, &to_url)
                    .map_err(wrong)
            }
        });
    let _ = fs::remove_dir_all(dir);
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds;

    #[test]
    fn what_was_there_is_replaced_whole_or_stays() {
        let dir = std::env::temp_dir().join(format!("youmo-put-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (new, to) = (dir.join("new"), dir.join("to.zip"));
        fs::write(&new, "one").unwrap();
        put(&new, &to).unwrap();
        fs::write(&new, "two").unwrap();
        put(&new, &to).unwrap();
        assert_eq!(fs::read(&to).unwrap(), b"two");
        assert!(put(&dir.join("none"), &to).is_err());
        assert_eq!(fs::read(&to).unwrap(), b"two");
        let mut left: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|f| f.unwrap().file_name())
            .collect();
        left.sort();
        assert_eq!(left, ["new", "to.zip"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_ended_programs_left_goes_and_what_is_on_its_way_stays() {
        let run = std::env::temp_dir().join(format!("youmo-clear-{}", std::process::id()));
        let mut gone = std::process::Command::new("/usr/bin/true").spawn().unwrap();
        gone.wait().unwrap();
        let own = Passed::new(&run, "in").unwrap();
        for way in WAYS {
            fs::create_dir_all(run.join(way).join(format!("{}-0", gone.id()))).unwrap();
        }
        clear(&run);
        let left = |way| fs::read_dir(run.join(way)).unwrap().count();
        assert_eq!((left("in"), left("out")), (1, 0));
        assert!(own.0.is_dir());
        drop(own);
        fs::remove_dir_all(run).unwrap();
    }

    #[test]
    fn a_full_disk_is_said_as_the_engine_says_it() {
        let (here, full) = (std::env::temp_dir(), io::ErrorKind::StorageFull.into());
        let pack = std::env::current_exe().unwrap();
        let said = wrong(&full, kinds::of("pack.file").unwrap(), &here, &pack);
        assert_eq!(said["error"], "pack.no_room");
        assert_eq!(said["need"], fs::metadata(&pack).unwrap().len() * 2);
        assert!(said["free"].is_u64());
        let said = wrong(&full, kinds::of("backup.file").unwrap(), &here, &pack);
        assert_eq!(said, json!({"error": "no_room"}));
        let other = io::ErrorKind::NotFound.into();
        let said = wrong(&other, kinds::of("pack.file").unwrap(), &here, &pack);
        assert_eq!(said["error"], "io");
    }
}

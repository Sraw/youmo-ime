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
use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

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

/// `kind` asked of the engine with the file the user picked at `at`.
pub fn ask(door: &Door, run: &Path, kind: &Kind, at: &Path) -> Json {
    // first, as an engine that starts empties the folders, and where none does nothing is to be written
    let there = door.ask(&json!({"do": "hello"}));
    if there.get("error").is_some() {
        return there;
    }
    passed(door, run, kind, at).unwrap_or_else(|e| json!({"error": "io", "why": e.to_string()}))
}

fn passed(door: &Door, run: &Path, kind: &Kind, at: &Path) -> io::Result<Json> {
    let name = at.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let way = Passed::new(run, if kind.saves { "out" } else { "in" })?;
    let file = way.0.join(name);
    if !kind.saves {
        fs::copy(at, &file)?;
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
}

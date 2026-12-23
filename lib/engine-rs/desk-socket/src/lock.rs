//! One engine to a folder: whoever holds the lock may write it, for as long as its process lives.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

/// An engine that is leaving writes what was learned first.
pub const WAIT: Duration = Duration::from_secs(10);
const AGAIN: Duration = Duration::from_millis(100);

#[derive(Debug)]
pub enum Lock {
    /// Let go with the process.
    Held(File),
    /// The folder cannot be written or its disk has no locks: the engine types, and nothing is kept.
    None(String),
}

/// Another engine has it.
#[derive(Debug, PartialEq, Eq)]
pub struct Taken;

/// Takes `file`, waiting up to `most` for the engine that has it.
pub fn take(file: &Path, most: Duration) -> Result<Lock, Taken> {
    let start = Instant::now();
    if let Some(dir) = file.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let held = match OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).open(file) {
        Ok(held) => held,
        Err(e) => return Ok(Lock::None(e.to_string())),
    };
    loop {
        match held.try_lock() {
            Ok(()) => return Ok(Lock::Held(held)),
            Err(TryLockError::Error(e)) => return Ok(Lock::None(e.to_string())),
            Err(TryLockError::WouldBlock) if start.elapsed() >= most => return Err(Taken),
            Err(TryLockError::WouldBlock) => std::thread::sleep(AGAIN),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_waits_its_time_and_has_it_once_let_go() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("data.lock");
        let first = take(&file, Duration::ZERO).unwrap();
        assert!(matches!(first, Lock::Held(_)));
        let start = Instant::now();
        assert!(matches!(take(&file, Duration::from_millis(200)), Err(Taken)));
        assert!(start.elapsed() >= Duration::from_millis(200));
        let other = std::thread::spawn(move || take(&file, WAIT));
        std::thread::sleep(Duration::from_millis(50));
        drop(first);
        assert!(matches!(other.join().unwrap(), Ok(Lock::Held(_))));
    }

    #[test]
    fn where_no_lock_can_be_made_there_is_none_and_no_wait() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("file"), "").unwrap();
        assert!(matches!(take(&dir.path().join("file/data.lock"), WAIT), Ok(Lock::None(_))));
    }
}

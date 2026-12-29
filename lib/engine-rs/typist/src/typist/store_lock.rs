//! One process at a time on a user directory.

use super::OpenError;
use std::ffi::OsString;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::ErrorKind as IoKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The lock beside a user directory (`<dir>.lock`), so one process at a time has its engine on it: the engine
/// replays `learn.log` once at its open and folds it by renaming a rewrite over it, so a second process appending
/// meanwhile would write into the file renamed away, and neither would see the other's records. `flock(2)`: let go
/// when the file closes, so also when a process dies holding it. None only where the container may not be written
/// (a keyboard without 完全访问, where none was made): its engine cannot write there either, and a rename is atomic
/// to a reader. Any other failure (no space, too many files) is Failed: a process that can write must not do so unlocked.
pub fn lock_user_dir(dir: &Path, wait: Duration) -> Result<Option<File>, OpenError> {
    let mut name = OsString::from(dir.as_os_str());
    name.push(".lock");
    let path = PathBuf::from(name);
    let failed = |e: std::io::Error| OpenError::Failed(format!("{}: {e}", path.display()));
    let file = match OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&path) {
        Ok(f) => f,
        Err(e) if matches!(e.kind(), IoKind::PermissionDenied | IoKind::ReadOnlyFilesystem) => {
            match File::open(&path) {
                Ok(f) => f,
                Err(_) => return Ok(None),
            }
        }
        Err(e) => return Err(failed(e)),
    };
    let until = Instant::now() + wait;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::WouldBlock) if Instant::now() < until => std::thread::sleep(Duration::from_millis(10)),
            Err(TryLockError::WouldBlock) => return Err(OpenError::Busy),
            Err(TryLockError::Error(e)) => return Err(failed(e)),
        }
    }
}

/// A user directory's lock as held, shared with what lets go of it later: the thread waiting out writes that
/// outlast a close, and the platform's last word before the process is suspended ([StoreLock::let_go]).
#[derive(Clone, Default)]
pub struct StoreLock {
    file: Arc<Mutex<Option<File>>>,
    // the engine's own close returned: what may still write is its threads' work on files beside the log
    closed: Arc<AtomicBool>,
    // gives up what a closed engine has not begun to write ([RustEngine::abandons_learned])
    pub(crate) abandon: Arc<OnceLock<Box<dyn Fn() -> bool + Send + Sync>>>,
}

impl StoreLock {
    pub(crate) fn new(file: Option<File>) -> StoreLock {
        StoreLock { file: Arc::new(Mutex::new(file)), closed: Arc::default(), abandon: Arc::default() }
    }

    fn file(&self) -> std::sync::MutexGuard<'_, Option<File>> {
        self.file.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(crate) fn engine_closed(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }

    /// [close] (the engine's own close, which may fold and rename in place), the lock its own until it returns.
    pub(crate) fn closing<T>(&self, close: impl FnOnce() -> T) -> T {
        let r = close();
        self.engine_closed();
        r
    }

    pub fn held(&self) -> bool {
        self.file().is_some()
    }

    /// Waits up to [wait] for the writes a close left running to end, then gives up what was learned and not begun to
    /// be written and lets go; true if they ended first. For a process about to be suspended: iOS kills one holding a lock in a shared container (0xdead10cc).
    /// An engine not yet closed keeps it (false), and one the disk has not answered: its close or its write may still
    /// fold and rename over what another process wrote meanwhile, and a process killed holding the lock writes
    /// nothing more.
    pub fn let_go(&self, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        while self.held() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        if !self.closed.load(Ordering::SeqCst) || self.held() && self.abandon.get().is_some_and(|given_up| !given_up())
        {
            return !self.held();
        }
        self.file().take().is_none()
    }

    /// Let go of once [writes] (given up to the ms to wait) says the writes ended, else kept until they do
    /// ([StoreLock::keep_until]); whether they had. A close's and a failed open's, one order for both.
    pub(crate) fn after_writes(&self, timeout_ms: u64, mut writes: impl FnMut(u64) -> bool + Send + 'static) -> bool {
        let written = writes(timeout_ms);
        if written {
            self.file().take();
        } else if self.held() {
            self.keep_until(move || writes(1000));
        }
        written
    }

    /// Kept until [ended] says the writes are done, on a thread of its own: let go before, the other process could
    /// open the store and append to a `learn.log` the late fold then renames over.
    pub(crate) fn keep_until(&self, mut ended: impl FnMut() -> bool + Send + 'static) {
        let lock = self.clone();
        std::thread::spawn(move || {
            // [ended] may answer at once (its worker gone): not a spin
            while !ended() {
                std::thread::sleep(Duration::from_millis(10));
            }
            lock.file().take();
        });
    }
}

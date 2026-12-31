//! Files the app and the keyboard both write, in the directory they share: each change reads them under a lock the other process
//! waits for and replaces them whole, so neither loses the other's, and what could not be read is never written back.

use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};
use youmo_os_file::FileId;

// the main thread waits: a process the system froze holding the lock must not hang the keyboard
const WAIT: Duration = Duration::from_millis(300);

/// Why these files were not read or changed. Of [Trouble::Unread] alone is a clear the way out: of the others the user would
/// lose what is whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The lock held by another.
    Busy,
    /// No space to write in.
    Full,
    /// Broken, of a newer version, or no file at all.
    Unread,
}

impl Trouble {
    /// None: some other failure of the system's, with nothing to say of the files.
    pub fn of(e: &io::Error) -> Option<Self> {
        match e.kind() {
            ErrorKind::WouldBlock => Some(Trouble::Busy),
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Some(Trouble::Full),
            ErrorKind::InvalidData | ErrorKind::Unsupported => Some(Trouble::Unread),
            _ => None,
        }
    }

    /// As the pages say it after 没能保存：.
    pub fn said(self) -> &'static str {
        match self {
            Trouble::Busy => "正忙，过一会儿再试",
            Trouble::Full => "存储空间不够，腾出一些空间再试",
            Trouble::Unread => "原来的内容读不出",
        }
    }
}

// the tests' full disk
#[cfg(test)]
thread_local! {
    pub(crate) static FULL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[derive(Clone, Debug)]
pub struct Kept {
    dir: PathBuf,
    locked_reads: bool,
}

// the tests' step in between the lock's file opened and locked
#[cfg(test)]
thread_local! {
    static OPENED: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
}

impl Kept {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, locked_reads: cfg!(target_env = "ohos") }
    }

    /// Whether [Kept::reading] takes the lock, on HarmonyOS alone unless told.
    pub fn with_locked_reads(self, locked_reads: bool) -> Self {
        Self { locked_reads, ..self }
    }

    pub fn locks_reads(&self) -> bool {
        self.locked_reads
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// [f] while no other process is at them. Fails before the first unlock, when a file's name is not found though it
    /// is there: its lock cannot be made then.
    pub fn locked<T>(&self, f: impl FnOnce(&Self) -> io::Result<T>) -> io::Result<T> {
        let _lock = self.hold()?;
        f(self)
    }

    /// The lock, held by the file. A restore puts another directory in this one's place, its lock another file: one
    /// waited for meanwhile is no longer the lock.
    pub fn hold(&self) -> io::Result<File> {
        let until = Instant::now() + WAIT;
        let mut again = false;
        loop {
            fs::create_dir_all(&self.dir)?;
            let lock = match File::options().create(true).truncate(false).write(true).open(self.path(".lock")) {
                // the directory moved away since it was made; before the first unlock it stays so
                Err(e) if e.kind() == ErrorKind::NotFound && !again => {
                    again = true;
                    continue;
                }
                opened => opened?,
            };
            #[cfg(test)]
            OPENED.with(|probe| probe.take().map(|f| f()));
            match lock.try_lock() {
                Ok(()) => {
                    let ours = FileId::of(&lock)?;
                    match FileId::at(&self.path(".lock")) {
                        Ok(there) if there == ours => return Ok(lock),
                        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
                        _ => {}
                    }
                }
                Err(TryLockError::WouldBlock) => {}
                Err(TryLockError::Error(e)) => return Err(e),
            }
            if Instant::now() >= until {
                return Err(ErrorKind::WouldBlock.into());
            }
            sleep(Duration::from_millis(5));
        }
    }

    /// [f], which only reads. A file is replaced whole, so it needs no lock: an iOS process suspended holding one in the
    /// App Group is killed. HarmonyOS's takes it for what [Kept::locked] says of the first unlock.
    pub fn reading<T>(&self, f: impl FnOnce(&Self) -> io::Result<T>) -> io::Result<T> {
        if self.locked_reads { self.locked(f) } else { f(self) }
    }

    /// None where it is not there. One the system does not give now may be whole: not [Trouble::Unread], but for a directory
    /// in its place.
    pub fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        match fs::read(self.path(name)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            // Windows' own error for one is that of a file it does not give
            Err(e) if self.path(name).is_dir() => Err(io::Error::new(ErrorKind::InvalidData, e)),
            Err(e) => Err(e),
        }
    }

    pub fn replace(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let (to, new) = (self.path(name), self.path(&format!("{name}.new")));
        fs::create_dir_all(to.parent().unwrap_or(Path::new(".")))?;
        #[cfg(test)]
        if FULL.get() {
            return Err(ErrorKind::StorageFull.into());
        }
        let mut file = youmo_os_file::create_anew(&new)?;
        let whole = file.write_all(bytes).and_then(|()| written(&file));
        drop(file);
        // between two keys: a scanner is not waited for longer than a program waits for the next
        whole
            .and_then(|()| youmo_os_file::rename_within(&new, to, Duration::from_millis(100)))
            .inspect_err(|_| drop(fs::remove_file(&new)))
    }
}

/// [file]'s bytes on the disk before the rename is. Rust's own sync has the drive empty its cache on Apple's systems, too
/// slow for the main thread: the last change may be lost with the power there, never the file.
#[cfg(target_vendor = "apple")]
fn written(file: &File) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    // SAFETY: the descriptor is open as long as [file], and the command takes no pointer
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_BARRIERFSYNC) } == 0 { Ok(()) } else { file.sync_all() }
}

#[cfg(not(target_vendor = "apple"))]
fn written(file: &File) -> io::Result<()> {
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_waits_for_the_lock_only_where_it_is_to() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Kept::new(dir.path().into());
        let read = |locked| {
            let other = kept.clone().with_locked_reads(locked);
            kept.locked(|_| Ok(other.reading(|k| k.read("a")).map_err(|e| e.kind()))).unwrap()
        };
        assert_eq!(read(false), Ok(None), "iOS");
        assert_eq!(read(true), Err(ErrorKind::WouldBlock), "HarmonyOS");
    }

    // the app and the keyboard at once: one would write over the other's change
    #[test]
    fn a_lock_whose_file_was_deleted_as_it_was_taken_is_waited_for_anew() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Kept::new(dir.path().into());
        let other = kept.clone();
        OPENED.set(Some(Box::new(move || {
            fs::remove_file(other.path(".lock")).unwrap();
            std::mem::forget(other.hold().unwrap());
        })));
        assert_eq!(kept.hold().map_err(|e| e.kind()).err(), Some(ErrorKind::WouldBlock));
    }

    #[test]
    fn a_file_that_cannot_take_its_place_leaves_nothing_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("a")).unwrap();
        assert!(Kept::new(dir.path().into()).replace("a", b"x").is_err());
        assert!(!dir.path().join("a.new").exists());
    }

    #[test]
    fn a_lock_whose_directory_was_replaced_while_waited_for_is_taken_anew() {
        let dir = tempfile::TempDir::new().unwrap();
        let kept = Kept::new(dir.path().join("q"));
        let held = kept.hold().unwrap();
        let waiting = kept.clone();
        let waiter = std::thread::spawn(move || {
            let lock = waiting.hold().unwrap();
            (FileId::of(&lock).unwrap(), FileId::at(&waiting.path(".lock")).unwrap())
        });
        sleep(Duration::from_millis(30));
        let moved = fs::rename(dir.path().join("q"), dir.path().join("old"));
        // Windows moves no directory with a file open in it: there a restore waits for the lock to go
        if cfg!(windows) {
            assert_eq!(moved.unwrap_err().kind(), ErrorKind::PermissionDenied);
            drop(held);
            let (ours, there) = waiter.join().unwrap();
            assert_eq!(ours, there);
            return;
        }
        moved.unwrap();
        drop(held);
        let (ours, there) = waiter.join().unwrap();
        assert_eq!(ours, there);
    }
}

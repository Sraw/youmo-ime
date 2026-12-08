//! What a restore does to the disk, each change one call a kill leaves done or not done. The tests stop or fail a
//! restore at any of them.

use crate::Refusal;
use crate::inspect::Roots;
use std::collections::BTreeSet;
use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Beside `.youmo-restore/`, so it outlives each restore's own directory.
pub const LOCK: &str = ".youmo-restore.lock";
/// Each volume's directory of what is let go of: no restore's, anyone deletes what is in it without the lock. One name, as
/// Android's backup rules leave out no other; made with a restore and never deleted, so a full disk still has it.
pub const TRASH: &str = ".youmo-restore-trash";

macro_rules! ask {
    ($op:ident, $a:expr, $b:expr) => {
        #[cfg(test)]
        hook::ask(hook::Op::$op, $a, $b)?;
    };
}

/// Epoch millis.
pub(crate) fn now() -> u64 {
    #[cfg(test)]
    if let Some(t) = hook::NOW.get() {
        return t;
    }
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

pub(crate) fn absent(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

/// Whether the phone has no room left.
pub fn full(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded)
}

/// A failure of the phone's is never told as a damaged backup: the user might delete a good one.
pub(crate) fn refusal(e: io::Error) -> Refusal {
    match e.kind() {
        _ if full(&e) => Refusal::NoRoom,
        // a journal or a text not as it was written
        ErrorKind::InvalidData => Refusal::Corrupt { item: None },
        ErrorKind::WouldBlock => Refusal::Busy,
        _ => Refusal::Io,
    }
}

/// Whether anything is at `p`, a link itself counted; an error where the disk does not say.
pub(crate) fn there(p: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(p) {
        Ok(_) => Ok(true),
        Err(e) if absent(&e) => Ok(false),
        Err(e) => Err(e),
    }
}

/// The names in `dir`; none where it is not there.
pub(crate) fn names(dir: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(dir) {
        Err(e) if absent(&e) => return Ok(Vec::new()),
        r => r?,
    };
    let mut out = entries.map(|e| Ok(e?.file_name().to_string_lossy().into_owned())).collect::<io::Result<Vec<_>>>()?;
    out.sort();
    Ok(out)
}

/// `p` read whole; None where it is not there.
pub(crate) fn get(p: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(p) {
        Ok(b) => Ok(Some(b)),
        Err(e) if absent(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    ask!(Move, from, to);
    fs::rename(from, to)
}

pub(crate) fn mkdirs(dir: &Path) -> io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    if let Some(up) = dir.parent() {
        mkdirs(up)?;
    }
    ask!(Make, dir, dir);
    match fs::create_dir(dir) {
        Err(e) if e.kind() == ErrorKind::AlreadyExists && dir.is_dir() => Ok(()),
        r => r,
    }
}

/// `p` written whole or left as it was.
pub(crate) fn put(p: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut name = p.as_os_str().to_owned();
    name.push(".tmp");
    let tmp = PathBuf::from(name);
    ask!(Make, &tmp, p);
    let write = || {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        sync(&f, p)?;
        rename(&tmp, p)
    };
    write().inspect_err(|_| drop(fs::remove_file(&tmp)))?;
    sync_dir(p.parent());
    Ok(())
}

/// An empty file, its name not synced.
pub(crate) fn make(p: &Path) -> io::Result<()> {
    ask!(Make, p, p);
    File::create(p).map(drop)
}

/// The file `p` gone, or not there.
pub(crate) fn remove(p: &Path) -> io::Result<()> {
    ask!(Remove, p, p);
    match fs::remove_file(p) {
        Err(e) if !absent(&e) => Err(e),
        _ => Ok(()),
    }
}

/// `_p`: the name the hook is told.
fn sync(f: &File, _p: &Path) -> io::Result<()> {
    ask!(Sync, _p, _p);
    // slow
    if cfg!(test) { Ok(()) } else { f.sync_all() }
}

/// A directory's names on disk, where its file system can say so.
pub(crate) fn sync_dir(dir: Option<&Path>) {
    if let Some(d) = dir
        && let Ok(f) = File::open(d)
    {
        let _ = sync(&f, d);
    }
}

/// `p`, and every file and directory under it.
pub(crate) fn under(p: &Path, out: &mut BTreeSet<PathBuf>) -> io::Result<()> {
    if fs::symlink_metadata(p)?.is_dir() {
        for n in names(p)? {
            under(&p.join(n), out)?;
        }
    }
    out.insert(p.to_path_buf());
    Ok(())
}

/// `p` and each directory above it, up to `top`.
pub(crate) fn up_to<'a>(top: &'a Path, p: &'a Path) -> impl Iterator<Item = PathBuf> + 'a {
    p.ancestors().take_while(move |d| d.starts_with(top)).map(Path::to_path_buf)
}

/// Each file and directory on disk. Several at once: a disk takes their syncs together, 5000 small files in a fifth
/// of the time.
pub(crate) fn sync_all(paths: &BTreeSet<PathBuf>) -> io::Result<()> {
    const THREADS: usize = 8;
    #[cfg(test)]
    for p in paths {
        hook::ask(hook::Op::Sync, p, p)?;
    }
    if cfg!(test) {
        return Ok(());
    }
    let one = |p: &PathBuf| {
        let f = File::open(p)?;
        match f.sync_all() {
            // not every file system syncs one
            Err(_) if f.metadata()?.is_dir() => Ok(()),
            r => r,
        }
    };
    let paths: Vec<&PathBuf> = paths.iter().collect();
    std::thread::scope(|s| {
        let parts = paths.chunks(paths.len().div_ceil(THREADS).max(1));
        let parts: Vec<_> = parts.map(|c| s.spawn(move || c.iter().try_for_each(|p| one(p)))).collect();
        parts.into_iter().try_for_each(|t| t.join().unwrap_or_else(|_| Err(ErrorKind::Other.into())))
    })
}

/// Every file under `dir` by its path there, with its bytes; a link is one, not followed.
pub(crate) fn sizes(dir: &Path, rel: &str, out: &mut Vec<(String, u64)>) -> io::Result<()> {
    for n in names(dir)? {
        let (p, r) = (dir.join(&n), format!("{rel}{n}"));
        let m = fs::symlink_metadata(&p)?;
        if m.is_dir() {
            sizes(&p, &format!("{r}/"), out)?;
        } else {
            out.push((r, m.len()));
        }
    }
    Ok(())
}

/// A name in a volume's trash not taken yet.
pub(crate) fn trash(volume: &Path) -> io::Result<PathBuf> {
    mkdirs(&volume.join(TRASH))?;
    let mut n = 0;
    loop {
        let to = volume.join(TRASH).join(n.to_string());
        if !there(&to)? {
            return Ok(to);
        }
        n += 1;
    }
}

/// Moves `p` out of the way, into its volume's trash.
pub(crate) fn toss(volume: &Path, p: &Path) -> io::Result<()> {
    rename(p, &trash(volume)?)
}

/// Every volume's trash deleted, off this thread: a backup's 2 GB are never deleted on an App's main one.
pub(crate) fn sweep(roots: &Roots) {
    let mut trash = Vec::new();
    for dir in roots.volumes().iter().flatten().map(|v| v.join(TRASH)) {
        trash.extend(names(&dir).unwrap_or_default().iter().map(|n| dir.join(n)));
    }
    if trash.is_empty() {
        return;
    }
    let delete = move || {
        for t in trash {
            let _ = fs::remove_dir_all(&t).or_else(|_| fs::remove_file(&t));
        }
    };
    if cfg!(test) {
        delete();
    } else {
        // not started: deleted the next time
        let _ = std::thread::Builder::new().name("youmo-trash".into()).spawn(delete);
    }
}

/// The restores' lock, between processes and threads alike (`flock(2)` is the open file's): let go as it drops, or as
/// its process dies.
pub(crate) struct Lock(#[allow(dead_code)] File);

/// Waits for the lock: without end, or `wait` or the roots' own at most, then `WouldBlock`.
pub(crate) fn lock(roots: &Roots, wait: Option<Duration>) -> io::Result<Lock> {
    let f = File::options().read(true).write(true).create(true).truncate(false).open(roots.primary().join(LOCK))?;
    let Some(wait) = wait.or(roots.wait) else {
        loop {
            match f.lock() {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                r => return r.map(|()| Lock(f)),
            }
        }
    };
    let until = Instant::now() + wait;
    loop {
        match f.try_lock() {
            Ok(()) => return Ok(Lock(f)),
            Err(TryLockError::WouldBlock) if Instant::now() < until => std::thread::sleep(Duration::from_millis(10)),
            Err(TryLockError::WouldBlock) => return Err(ErrorKind::WouldBlock.into()),
            Err(TryLockError::Error(e)) if e.kind() == ErrorKind::Interrupted => {}
            Err(TryLockError::Error(e)) => return Err(e),
        }
    }
}

#[cfg(test)]
pub(crate) mod hook {
    use std::cell::{Cell, RefCell};
    use std::io;
    use std::path::Path;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Op {
        /// a rename: needs no room
        Move,
        /// a file or a directory made
        Make,
        Remove,
        /// a file's bytes or a directory's names on disk
        Sync,
    }

    type Hook = Box<dyn FnMut(Op, &Path, &Path) -> io::Result<()>>;

    thread_local! {
        pub static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
        pub static NOW: Cell<Option<u64>> = const { Cell::new(None) };
    }

    pub fn ask(op: Op, a: &Path, b: &Path) -> io::Result<()> {
        HOOK.with_borrow_mut(|h| h.as_mut().map_or(Ok(()), |h| h(op, a, b)))
    }
}

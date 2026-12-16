//! What a restore does to the disk, each change one call a kill leaves done or not done. The tests stop or fail a
//! restore at any of them.

use crate::Refusal;
use crate::inspect::{RESTORE_DIR, Roots};
use crate::snapshot::UNDO_DIR;
use std::collections::BTreeSet;
use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Beside `.youmo-restore/`, so it outlives each restore's own directory.
pub const LOCK: &str = ".youmo-restore.lock";
/// Each volume's directory of what is let go of: no restore's, anyone deletes what is in it without the lock. One name, as
/// Android's backup rules leave out no other; made with a restore and never deleted, so a full disk still has it.
pub const TRASH: &str = ".youmo-restore-trash";
/// Trash beside where it was, by the start of its name: what [TRASH] does not take, its file system refusing a
/// directory another parent (HarmonyOS's data group).
const GONE: &str = ".youmo-gone-";
/// The directory being moved by [carry], and where to: beside the lock.
const CARRY: &str = ".youmo-restore.move";
/// Beside where it was: the directory carried, its files not all out of it yet.
const OUT: &str = ".youmo-out";
/// Beside where it goes: the same, not all in it yet.
const IN: &str = ".youmo-in";
/// Either of them found alone with files in it, by the start of its name: no one knows whose, so no one deletes it.
const STRAY: &str = ".youmo-stray-";
/// Under a restore's `<token>/`: what [carry] lets go of on a full disk, for the directories it makes.
const ROOM: &str = "room";
/// 100 themes' directories, twice over.
const ROOM_BYTES: usize = 2 << 20;
/// Whether the file system lets a directory be renamed and not given another parent: HarmonyOS's data group. Nowhere else,
/// as Android's backup rules name each file a restore leaves and [carry]'s are beside the user's themes.
const ONE_PARENT: bool = cfg!(target_env = "ohos");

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

/// With the lock held where `from` may be a directory.
pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    match plain(from, to) {
        Err(e) if unparented(&e, from, to) => match from.ancestors().skip(1).find(|a| a.join(LOCK).is_file()) {
            Some(home) if to.starts_with(home) => carry(home, from, to),
            _ => Err(e),
        },
        r => r,
    }
}

fn plain(from: &Path, to: &Path) -> io::Result<()> {
    ask!(Move, from, to);
    #[cfg(test)]
    if hook::ONE_PARENT.get() && from.parent() != to.parent() && from.is_dir() {
        return Err(ErrorKind::PermissionDenied.into());
    }
    youmo_os_file::rename(from, to)
}

fn one_parent() -> bool {
    #[cfg(test)]
    if hook::ONE_PARENT.get() {
        return true;
    }
    ONE_PARENT
}

/// Whether `e` may be such a file system's.
fn unparented(e: &io::Error, from: &Path, to: &Path) -> bool {
    one_parent()
        && e.kind() == ErrorKind::PermissionDenied
        && from.parent() != to.parent()
        && fs::symlink_metadata(from).is_ok_and(|m| m.is_dir())
}

/// The directory `from` moved by its files. One rename takes it from its place and one puts it in the other, so neither
/// ever shows a part of it; in between it is in neither, and [CARRY] has the next holder of the lock finish before it
/// looks. All that needs room is made before the first, in [ROOM]'s place on a full disk. Failed, it is where it was, or
/// still to be finished.
fn carry(home: &Path, from: &Path, to: &Path) -> io::Result<()> {
    finish(home)?;
    if there(to)? {
        return Err(ErrorKind::AlreadyExists.into());
    }
    let rel = |p: &Path| p.strip_prefix(home).ok().and_then(|p| p.to_str()).map(str::to_owned);
    let (Some(a), Some(b)) = (rel(from), rel(to)) else { return Err(ErrorKind::InvalidInput.into()) };
    let (out, into) = (from.with_file_name(OUT), to.with_file_name(IN));
    let told = serde_json::json!([a, b]).to_string();
    let make = || put(&home.join(CARRY), told.as_bytes()).and_then(|()| frame(from, &into));
    let made = make().or_else(|e| if full(&e) && give_room(home) { make() } else { Err(e) });
    if let Err(e) = made.and_then(|()| plain(from, &out)) {
        let _ = finish(home);
        return Err(e);
    }
    let done = pour(&out, &into).and_then(|()| plain(&into, to));
    if done.is_err() {
        pour(&into, &out).and_then(|()| plain(&out, from))?;
    }
    // what is left to tidy is the next one's where it fails
    let _ = finish(home);
    done
}

/// Room kept for the moves of `dir`'s restore, where they need any.
pub(crate) fn keep_room(dir: &Path) -> io::Result<()> {
    let p = dir.join(ROOM);
    if one_parent() && !there(&p)? { put(&p, &vec![b'r'; ROOM_BYTES]) } else { Ok(()) }
}

/// Whether any was kept; it is free now.
fn give_room(home: &Path) -> bool {
    let dir = home.join(RESTORE_DIR);
    names(&dir).unwrap_or_default().iter().any(|t| fs::remove_file(dir.join(t).join(ROOM)).is_ok())
}

/// What is no part of a restore given up unread gone from its `dir`.
pub(crate) fn tidy(dir: &Path) -> io::Result<()> {
    for n in names(dir)? {
        if n.starts_with(GONE) {
            fs::remove_dir_all(dir.join(n))?;
        } else if n == ROOM {
            fs::remove_file(dir.join(n))?;
        }
    }
    Ok(())
}

/// The move [CARRY] tells of, if any, done: or taken back where others made something in its place since.
fn finish(home: &Path) -> io::Result<()> {
    let Some(told) = get(&home.join(CARRY))? else { return Ok(()) };
    if let Ok((from, to)) = serde_json::from_slice::<(String, String)>(&told) {
        let (from, to) = (home.join(from), home.join(to));
        let (out, into) = (from.with_file_name(OUT), to.with_file_name(IN));
        // without `into` it is in its place, without `out` it never left
        if there(&into)? && there(&out)? {
            if there(&to)? {
                pour(&into, &out)?;
                if there(&from)? {
                    return Err(ErrorKind::AlreadyExists.into());
                }
                plain(&out, &from)?;
            } else {
                pour(&out, &into)?;
                plain(&into, &to)?;
            }
        }
        for d in [&into, &out] {
            // the other let go of with what it was in: not to stop every restore after it
            if unframe(d).is_err() && there(d)? {
                plain(d, &free(d.parent().unwrap_or(d), STRAY)?)?;
            }
        }
        // the last, and with it all before it
        sync_dir(to.parent());
    }
    remove(&home.join(CARRY))
}

fn dirs_in(dir: &Path) -> io::Result<Vec<String>> {
    let is = |n: &String| fs::symlink_metadata(dir.join(n)).is_ok_and(|m| m.is_dir());
    Ok(names(dir)?.into_iter().filter(is).collect())
}

/// `from`'s directories made in `to`.
fn frame(from: &Path, to: &Path) -> io::Result<()> {
    mkdirs(to)?;
    dirs_in(from)?.iter().try_for_each(|d| frame(&from.join(d), &to.join(d)))
}

/// Every file of `from` moved into `to`, which has its directories.
fn pour(from: &Path, to: &Path) -> io::Result<()> {
    let dirs = dirs_in(from)?;
    for n in names(from)? {
        let (a, b) = (from.join(&n), to.join(&n));
        if dirs.contains(&n) { pour(&a, &b)? } else { plain(&a, &b)? }
    }
    Ok(())
}

/// `dir` and the directories in it gone; a file in one is an error, and stays.
fn unframe(dir: &Path) -> io::Result<()> {
    if !there(dir)? {
        return Ok(());
    }
    dirs_in(dir)?.iter().try_for_each(|d| unframe(&dir.join(d)))?;
    ask!(Remove, dir, dir);
    fs::remove_dir(dir)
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
        && let Ok(f) = youmo_os_file::open_to_sync(d)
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
        let f = youmo_os_file::open_to_sync(p)?;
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

/// A name in `dir` not taken yet.
fn free(dir: &Path, start: &str) -> io::Result<PathBuf> {
    let mut n = 0;
    loop {
        let to = dir.join(format!("{start}{n}"));
        if !there(&to)? {
            return Ok(to);
        }
        n += 1;
    }
}

/// Moves `p` out of the way, into its volume's trash; where it is now.
pub(crate) fn toss_to(volume: &Path, p: &Path) -> io::Result<PathBuf> {
    // a name never given before: a sweep, of this or another process, deletes what it listed a while ago
    static TOSSED: AtomicU64 = AtomicU64::new(0);
    mkdirs(&volume.join(TRASH))?;
    let name = format!("{}-{}-{}-", std::process::id(), now(), TOSSED.fetch_add(1, Ordering::Relaxed));
    let to = free(&volume.join(TRASH), &name)?;
    match plain(p, &to) {
        // not carried: that needs room, and a full disk is why most is let go of
        Err(e) if unparented(&e, p, &to) => {
            // as unique as the trash's: a sweep deletes every `.youmo-gone-*` it listed, a while ago too
            let to = free(p.parent().unwrap_or(p), &format!("{GONE}{name}"))?;
            plain(p, &to).map(|()| to)
        }
        r => r.map(|()| to),
    }
}

pub(crate) fn toss(volume: &Path, p: &Path) -> io::Result<()> {
    toss_to(volume, p).map(drop)
}

/// Every volume's trash deleted, off this thread: a backup's 2 GB are never deleted on an App's main one.
pub(crate) fn sweep(roots: &Roots) {
    let mut trash = Vec::new();
    for v in roots.volumes().iter().flatten() {
        let dir = v.join(TRASH);
        trash.extend(names(&dir).unwrap_or_default().iter().map(|n| dir.join(n)));
        for dir in [v.clone(), v.join(RESTORE_DIR), v.join(UNDO_DIR)].into_iter().chain(roots.parents()) {
            let gone = names(&dir).unwrap_or_default();
            trash.extend(gone.iter().filter(|n| n.starts_with(GONE)).map(|n| dir.join(n)));
        }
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

/// Waits for the lock: without end, or `wait` or the roots' own at most, then `WouldBlock`. A move its last holder was
/// killed in is finished first.
pub(crate) fn lock(roots: &Roots, wait: Option<Duration>) -> io::Result<Lock> {
    let held = take(roots, wait)?;
    finish(roots.primary())?;
    Ok(held)
}

/// Whether a move is to be finished.
pub(crate) fn carrying(roots: &Roots) -> bool {
    there(&roots.primary().join(CARRY)).unwrap_or(true)
}

/// What a kill left of [CARRY] being written, with the lock held.
pub(crate) fn no_move(roots: &Roots) {
    let _ = fs::remove_file(roots.primary().join(format!("{CARRY}.tmp")));
}

fn take(roots: &Roots, wait: Option<Duration>) -> io::Result<Lock> {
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
        /// a directory is given no other parent
        pub static ONE_PARENT: Cell<bool> = const { Cell::new(false) };
    }

    pub fn ask(op: Op, a: &Path, b: &Path) -> io::Result<()> {
        HOOK.with_borrow_mut(|h| h.as_mut().map_or(Ok(()), |h| h(op, a, b)))
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Learning backups in the app's own directory (`Backups`): automatic ones every [EVERY] typing days (the [KEEP]
//! newest of this install stay), ones copied from elsewhere (kept till deleted), and the pre-restore copy
//! ([BEFORE_RESTORE]). The install's id is kept in the no-backup directory, so a copied-in backup is another
//! install's.

use super::learn_backup::{self, BackupHead, EXTENSION};
use crate::learn::clock::{LearnClock, MINUTE};
use crate::platform::{self, LogFile, UserFiles};
use crate::store::{Executor, OnError, replace_file};
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

pub const EVERY: i32 = 7;
pub const KEEP: usize = 2;
pub const DIR: &str = "backups";
pub const BEFORE_RESTORE: &str = "before-restore.fxlb";
/// Beside [BEFORE_RESTORE]: the stashes merged since that copy was made, a name a line. What undoing a whole restore
/// asks before it goes back to the copy: the copy is that restore's alone only where its stash is the one listed.
pub const BEFORE_RESTORE_STASHES: &str = "before-restore.stashes";
/// Beside [BEFORE_RESTORE]: which restore went on from that copy and is not all on disk yet, by its backup; then
/// trying it again keeps the copy.
pub const BEFORE_RESTORE_UNSAVED: &str = "before-restore.unsaved";
/// Beside [BEFORE_RESTORE]: a 退回恢复前 under way, as a backup of the lists it started from; what it adds and removes
/// is what that and the copy differ by, so any engine can finish it from the disk alone.
pub const BEFORE_RESTORE_PLAN: &str = "before-restore.revert";
/// What [unsaved_restore](Backups::unsaved_restore) says of a 退回恢复前 whose record has not gone back yet: the plan
/// with a mark beside it; also what that mark holds where it was none of a restore's.
pub const REVERTING: &str = "revert";
/// The same once the record went back, the mark deleted (a deletion takes no space): the lists are left to put back.
pub const REVERT_LISTS: &str = "revert-lists";
const AUTO_PREFIX: &str = "auto-";
// what a file of this directory is written as before it takes its name
const NEW: &str = ".new";

/// A backup kept (`BackupInfo`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupInfo {
    pub name: String,
    pub head: BackupHead,
    pub own: bool,
    pub size: i64,
}

/// What an automatic backup is made of: its bytes, None if there is nothing to back up yet.
pub type Make = Box<dyn FnOnce() -> io::Result<Option<Vec<u8>>> + Send>;

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// what a background write needs, shared with it
struct Dir {
    dir: Option<Arc<dyn UserFiles>>,
    install_id: i64,
    on_error: OnError,
    clock: Arc<dyn LearnClock>,
    // asked on every commit; None: unknown, Some(i32::MIN): none made
    last_auto: Mutex<Option<i32>>,
}

const NONE: i32 = i32::MIN;

impl Dir {
    fn list(&self) -> Vec<BackupInfo> {
        let Some(dir) = &self.dir else { return Vec::new() };
        let mut infos: Vec<BackupInfo> = dir
            .files()
            .into_iter()
            .filter(|n| n.ends_with(EXTENSION) && n != BEFORE_RESTORE)
            .filter_map(|n| self.info(&*dir.file(&n)))
            .collect();
        // stable, as sortedByDescending
        infos.sort_by_key(|b| std::cmp::Reverse(b.head.time));
        infos
    }

    fn info(&self, file: &dyn LogFile) -> Option<BackupInfo> {
        match learn_backup::head(&|n| file.read_prefix(n)) {
            Ok(head) => head.map(|h| BackupInfo {
                name: file.name(),
                own: h.install_id == self.install_id,
                head: h,
                size: file.length() as i64,
            }),
            // listed, then deleted by an automatic backup's clean-up on its thread: gone, not unreadable
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => {
                (self.on_error)(io::Error::other(format!("{} does not read as a backup: {e}", file.path())));
                None
            }
        }
    }

    fn not_written(&self, e: io::Error) {
        *locked(&self.last_auto) = None;
        (self.on_error)(e);
    }

    fn save(&self, dir: &dyn UserFiles, make: Make) {
        let bytes = match make() {
            Ok(Some(b)) => b,
            // nothing to back up yet: due again
            Ok(None) => {
                *locked(&self.last_auto) = None;
                return;
            }
            // damaged: as it will be found till the next start, so not read again at each commit
            Err(e) if e.kind() == io::ErrorKind::InvalidData => return (self.on_error)(e),
            Err(e) => return self.not_written(e),
        };
        let time = match learn_backup::head_of(&bytes) {
            Ok(Some(h)) => h.time,
            Ok(None) => self.clock.now(),
            Err(e) => return self.not_written(e),
        };
        let name = format!("{AUTO_PREFIX}{time}{EXTENSION}");
        if let Err(e) = write(&*dir.file(&name), &bytes) {
            return self.not_written(e);
        }
        // keep the new one and the newest of the others by typing day: neither a clock set back nor a restarted log
        // may make it the one dropped
        let mut others: Vec<BackupInfo> =
            self.list().into_iter().filter(|b| b.own && b.head.kind == BackupHead::AUTO && b.name != name).collect();
        others.sort_by(|a, b| b.head.day.cmp(&a.head.day).then(b.head.time.cmp(&a.head.time)));
        for b in others.into_iter().skip(KEEP - 1) {
            dir.file(&b.name).delete();
        }
    }
}

// an automatic backup's write (`FutureTask`): run once, here if no thread has started it
struct Task {
    job: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    done: Mutex<bool>,
    finished: Condvar,
}

impl Task {
    fn run(&self) {
        let Some(job) = locked(&self.job).take() else { return };
        job();
        *locked(&self.done) = true;
        self.finished.notify_all();
    }

    fn is_done(&self) -> bool {
        *locked(&self.done)
    }

    fn wait(&self) {
        self.run();
        let mut done = locked(&self.done);
        while !*done {
            done = self.finished.wait(done).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// The learning backups in [dir] (`Backups`); [background] writes due ones so the key does not wait on disk (None:
/// inline).
pub struct Backups {
    shared: Arc<Dir>,
    background: Option<Arc<dyn Executor>>,
    auto: AtomicBool,
    // what invalidate waits for
    writing: Mutex<Vec<Arc<Task>>>,
    // [BEFORE_RESTORE_UNSAVED] as last seen by this engine: unknown, none, there; a commit asks without a file's stat
    marked: AtomicU8,
}

const MARK_UNKNOWN: u8 = 0;
const MARK_NONE: u8 = 1;
const MARK_THERE: u8 = 2;

impl Backups {
    pub fn new(
        dir: Option<Arc<dyn UserFiles>>,
        install_id: i64,
        on_error: OnError,
        background: Option<Arc<dyn Executor>>,
        clock: Arc<dyn LearnClock>,
    ) -> Self {
        Backups {
            shared: Arc::new(Dir { dir, install_id, on_error, clock, last_auto: Mutex::new(None) }),
            background,
            auto: AtomicBool::new(true),
            writing: Mutex::new(Vec::new()),
            marked: AtomicU8::new(MARK_UNKNOWN),
        }
    }

    pub fn install_id(&self) -> i64 {
        self.shared.install_id
    }

    pub fn auto(&self) -> bool {
        self.auto.load(Ordering::SeqCst)
    }

    pub fn set_auto(&self, on: bool) {
        self.auto.store(on, Ordering::SeqCst);
    }

    /// Newest first; the pre-restore copy apart ([before_restore](Self::before_restore)).
    pub fn list(&self) -> Vec<BackupInfo> {
        self.shared.list()
    }

    pub fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        match self.file(name) {
            Some(f) if f.exists() => f.read().map(Some),
            _ => Ok(None),
        }
    }

    pub fn delete(&self, name: &str) -> bool {
        let gone = self.file(name).is_some_and(|f| f.delete());
        if gone {
            *locked(&self.shared.last_auto) = None;
        }
        gone
    }

    // a listed name only: never a path out of the directory, nor the pre-restore copy
    fn file(&self, name: &str) -> Option<Arc<dyn LogFile>> {
        let dir = self.shared.dir.as_ref()?;
        (!name.contains('/') && name != BEFORE_RESTORE && name.ends_with(EXTENSION)).then(|| dir.file(name))
    }

    /// On the first typing day, then every [EVERY]; never for an install without an id.
    pub fn due(&self, day: i32) -> bool {
        if !self.auto() || self.shared.dir.is_none() {
            return false;
        }
        if self.shared.install_id == 0 || day < 1 {
            return false;
        }
        let known = *locked(&self.shared.last_auto);
        let last = match known {
            Some(l) => l,
            None => {
                // the newest not after [day]: a backup from before the log went back would make every earlier day due
                let l = self
                    .list()
                    .iter()
                    .filter(|b| b.own && b.head.kind == BackupHead::AUTO && b.head.day <= day)
                    .map(|b| b.head.day)
                    .max()
                    .unwrap_or(NONE);
                *locked(&self.shared.last_auto) = Some(l);
                l
            }
        };
        last == NONE || day.wrapping_sub(last) >= EVERY || day < last
    }

    /// Saves the automatic backup [make] builds and drops this install's older ones past [KEEP]; in the background
    /// if any.
    pub fn save_auto(&self, day: i32, make: Make) {
        let Some(dir) = self.shared.dir.clone() else { return };
        *locked(&self.shared.last_auto) = Some(day);
        let shared = self.shared.clone();
        let job: Box<dyn FnOnce() + Send> = Box::new(move || {
            let saved = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| shared.save(&*dir, make)));
            if saved.is_err() {
                // report; never let the thread die unseen
                shared.not_written(io::Error::other("an automatic backup not made"));
            }
        });
        let task = Arc::new(Task { job: Mutex::new(Some(job)), done: Mutex::new(false), finished: Condvar::new() });
        {
            let mut w = locked(&self.writing);
            w.retain(|t| !t.is_done());
            w.push(task.clone());
        }
        let run = task.clone();
        match &self.background {
            Some(b) => {
                if let Err(refused) = b.execute(Box::new(move || run.run())) {
                    refused();
                }
            }
            None => task.run(),
        }
    }

    pub fn save_before_restore(&self, bytes: &[u8]) -> io::Result<()> {
        let dir = self.shared.dir.as_ref().ok_or_else(|| io::Error::other("no directory for backups"))?;
        // first: the old copy's stashes are never the new one's, nor a 退回 left of it one from the new copy
        dir.file(BEFORE_RESTORE_STASHES).delete();
        gone(&*dir.file(BEFORE_RESTORE_PLAN))?;
        self.marked.store(MARK_UNKNOWN, Ordering::SeqCst);
        write(&*dir.file(BEFORE_RESTORE), bytes)
    }

    /// The stashes merged since the pre-restore copy was made.
    pub fn before_restore_stashes(&self) -> Vec<i64> {
        let Some(dir) = &self.shared.dir else { return Vec::new() };
        let f = dir.file(BEFORE_RESTORE_STASHES);
        if f.exists() { f.read().map(|b| parse_stashes(&b)).unwrap_or_default() } else { Vec::new() }
    }

    /// None listed where they do not write: the copy is then no restore's alone.
    pub fn set_before_restore_stashes(&self, stashes: &[i64]) {
        let Some(dir) = &self.shared.dir else { return };
        let f = dir.file(BEFORE_RESTORE_STASHES);
        let lines: String = stashes.iter().map(|s| format!("{s}\n")).collect();
        if stashes.is_empty() || write(&*f, lines.as_bytes()).is_err() {
            f.delete();
        }
    }

    /// What is not all saved of the copy's restore or 退回 ([REVERTING], [REVERT_LISTS]), where the copy is there.
    pub fn unsaved_restore(&self) -> Option<String> {
        let read = || {
            let dir = self.shared.dir.as_ref()?;
            if !self.has_before_restore() {
                return None;
            }
            let f = dir.file(BEFORE_RESTORE_UNSAVED);
            if dir.file(BEFORE_RESTORE_PLAN).exists() {
                return Some(if f.exists() { REVERTING } else { REVERT_LISTS }.into());
            }
            if !f.exists() {
                return None;
            }
            match f.read() {
                // a 退回's mark without its plan: stopped before it changed anything
                Ok(b) if b == REVERTING.as_bytes() => None,
                Ok(b) => Some(String::from_utf8_lossy(&b).into_owned()),
                // a restore's whose name did not read: its copy kept; written back where nothing is restored, as such
                Err(_) => Some(String::new()),
            }
        };
        let of = read();
        self.marked.store(if of.is_some() { MARK_THERE } else { MARK_NONE }, Ordering::SeqCst);
        of
    }

    /// Whether [unsaved_restore](Self::unsaved_restore) may name one, without the files where this engine knows.
    pub fn may_be_unsaved(&self) -> bool {
        self.marked.load(Ordering::SeqCst) != MARK_NONE && self.unsaved_restore().is_some()
    }

    pub fn set_unsaved_restore(&self, of: Option<&str>) -> io::Result<()> {
        let Some(dir) = &self.shared.dir else { return Ok(()) };
        let f = dir.file(BEFORE_RESTORE_UNSAVED);
        self.marked.store(MARK_UNKNOWN, Ordering::SeqCst);
        match of {
            Some(of) => write(&*f, of.as_bytes()),
            None => {
                f.delete();
                Ok(())
            }
        }
    }

    /// Whether a 退回恢复前 is under way, by one stat (an engine's start asks).
    pub fn revert_under_way(&self) -> bool {
        self.shared.dir.as_ref().is_some_and(|d| d.file(BEFORE_RESTORE_PLAN).exists()) && self.has_before_restore()
    }

    /// A 退回's start, before it changes anything: marked where no restore's mark is (whether it was so), then [plan]
    /// written; refused, nothing is left of it.
    pub fn start_revert(&self, plan: &[u8]) -> io::Result<()> {
        let dir = self.shared.dir.as_ref().ok_or_else(|| io::Error::other("no directory for backups"))?;
        self.marked.store(MARK_UNKNOWN, Ordering::SeqCst);
        let mark = dir.file(BEFORE_RESTORE_UNSAVED);
        if !mark.exists() {
            write(&*mark, REVERTING.as_bytes())?;
        }
        write(&*dir.file(BEFORE_RESTORE_PLAN), plan).inspect_err(|_| self.unmark_revert(&*mark))
    }

    /// The plan of the 退回 under way.
    pub fn revert_plan(&self) -> io::Result<Vec<u8>> {
        let dir = self.shared.dir.as_ref().ok_or_else(|| io::Error::other("no directory for backups"))?;
        dir.file(BEFORE_RESTORE_PLAN).read()
    }

    /// A 退回 given up before its record went back: deleted alone, so the disk being full never stops it; a restore's
    /// mark stays.
    pub fn abandon_revert(&self) -> io::Result<()> {
        let dir = self.shared.dir.as_ref().ok_or_else(|| io::Error::other("no directory for backups"))?;
        self.marked.store(MARK_UNKNOWN, Ordering::SeqCst);
        gone(&*dir.file(BEFORE_RESTORE_PLAN))?;
        self.unmark_revert(&*dir.file(BEFORE_RESTORE_UNSAVED));
        Ok(())
    }

    // only the mark a 退回 wrote; one left (deletion refused) reads as none without the plan
    fn unmark_revert(&self, mark: &dyn LogFile) {
        if mark.read().is_ok_and(|b| b == REVERTING.as_bytes()) {
            mark.delete();
        }
    }

    /// The 退回's record went back: marked by deleting, which the disk being full does not refuse; told if not.
    pub fn record_reverted(&self) {
        let Some(dir) = &self.shared.dir else { return };
        self.marked.store(MARK_UNKNOWN, Ordering::SeqCst);
        if let Err(e) = gone(&*dir.file(BEFORE_RESTORE_UNSAVED)) {
            (self.shared.on_error)(e);
        }
    }

    pub fn before_restore(&self) -> io::Result<Option<Vec<u8>>> {
        match &self.shared.dir {
            Some(d) => {
                let f = d.file(BEFORE_RESTORE);
                if f.exists() { f.read().map(Some) } else { Ok(None) }
            }
            None => Ok(None),
        }
    }

    /// Without reading it (it may be megabytes).
    pub fn has_before_restore(&self) -> bool {
        self.shared.dir.as_ref().is_some_and(|d| d.file(BEFORE_RESTORE).exists())
    }

    pub fn before_restore_time(&self) -> Option<i64> {
        let f = self.shared.dir.as_ref()?.file(BEFORE_RESTORE);
        if !f.exists() {
            return None;
        }
        self.shared.info(&*f).map(|i| i.head.time)
    }

    /// The copy first: the rest left without it is nothing, while a plan gone with the copy kept would be a 退回 to
    /// do again; an error where the copy stays.
    pub fn drop_before_restore(&self) -> io::Result<()> {
        self.marked.store(MARK_UNKNOWN, Ordering::SeqCst);
        let Some(d) = &self.shared.dir else { return Ok(()) };
        gone(&*d.file(BEFORE_RESTORE))?;
        for f in [BEFORE_RESTORE_PLAN, BEFORE_RESTORE_STASHES, BEFORE_RESTORE_UNSAVED] {
            d.file(f).delete();
        }
        Ok(())
    }

    /// Before a clear's rewrite: finishes pending automatic backups, then deletes this install's made at or after
    /// [from_minute] (from the first, those that do not read too), the pre-restore copy and what a write killed halfway
    /// left, so none brings back what is cleared. One not deleted is told.
    pub fn invalidate(&self, from_minute: i32) {
        let pending: Vec<Arc<Task>> = std::mem::take(&mut *locked(&self.writing));
        for t in pending {
            t.wait();
        }
        let from = if from_minute == i32::MIN { i64::MIN } else { from_minute as i64 * MINUTE };
        let listed = self.list();
        if let Err(e) = self.drop_before_restore() {
            (self.shared.on_error)(e);
        }
        if let Some(d) = &self.shared.dir {
            let taken = |name: &str| match listed.iter().find(|b| b.name == name) {
                Some(b) => b.own && b.head.kind == BackupHead::AUTO && b.head.time >= from,
                // one that does not read may be this install's: all are cleared, or it is left
                None => from_minute == i32::MIN && name.starts_with(AUTO_PREFIX) && name.ends_with(EXTENSION),
            };
            // [NEW] of any time: one cut short has no head to say when
            for name in d.files().iter().filter(|n| n.ends_with(NEW) || taken(n)) {
                if let Err(e) = gone(&*d.file(name)) {
                    (self.shared.on_error)(e);
                }
            }
        }
        *locked(&self.shared.last_auto) = None;
    }
}

fn gone(file: &dyn LogFile) -> io::Result<()> {
    if file.delete() || !file.exists() {
        Ok(())
    } else {
        Err(io::Error::other(format!("{} is not deleted", file.path())))
    }
}

/// [BEFORE_RESTORE_STASHES]' bytes; none where a line is not a name.
pub fn parse_stashes(bytes: &[u8]) -> Vec<i64> {
    String::from_utf8_lossy(bytes).lines().map(|l| l.parse().ok()).collect::<Option<_>>().unwrap_or_default()
}

fn write(file: &dyn LogFile, bytes: &[u8]) -> io::Result<()> {
    file.mkdirs();
    replace_file(file, &*file.beside(NEW), |t| platform::write(t, bytes))
}

/// The install's id from [file], made the first time; random without a file (`installId`). 0 if unreadable and
/// unwritable, never a fresh one each start, which would make this install's backups another's.
pub fn install_id(file: Option<&dyn LogFile>, on_error: &dyn Fn(io::Error)) -> i64 {
    let Some(file) = file else { return random() };
    let kept = if file.exists() {
        match file.read() {
            Ok(b) => Some(String::from_utf8_lossy(&b).into_owned()),
            Err(e) => {
                on_error(io::Error::other(format!("no install id: backups not made: {e}")));
                return 0;
            }
        }
    } else {
        None
    };
    if let Some(id) = kept.as_deref().and_then(|k| to_long(trim(k))) {
        return id;
    }
    let id = random();
    // garbled: this install's backups become another's from here on
    if kept.is_some() {
        on_error(io::Error::other(format!("{} does not read as an install id: a new one made", file.path())));
    }
    file.mkdirs();
    match replace_file(file, &*file.beside(".new"), |t| platform::write(t, id.to_string().as_bytes())) {
        Ok(()) => id,
        Err(e) => {
            on_error(io::Error::other(format!("no install id: backups not made: {e}")));
            0
        }
    }
}

// Kotlin's trim: its whitespace, by UTF-16 unit
fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| (c as u32) < 0x10000 && crate::text::is_whitespace(c as u16))
}

// Kotlin's toLongOrNull for what the file holds: a sign, then decimal digits
fn to_long(s: &str) -> Option<i64> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

// never 0, which means no known install
fn random() -> i64 {
    use std::hash::{BuildHasher, Hasher};
    loop {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
        let id = h.finish() as i64;
        if id != 0 {
            return id;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learn::state::LearnState;
    use crate::platform::StdFiles;
    use crate::store::Background;
    use crate::text::u16s;

    struct Fixed;

    impl LearnClock for Fixed {
        fn now(&self) -> i64 {
            1_765_000_000_000
        }

        fn offset(&self, _: i64) -> i32 {
            0
        }
    }

    // holds the writes it is given, run by a thread or never
    struct Held(Mutex<Vec<Background>>, bool);

    impl Executor for Held {
        fn execute(&self, task: Background) -> Result<(), Background> {
            if self.1 {
                std::thread::spawn(task);
            } else {
                locked(&self.0).push(task);
            }
            Ok(())
        }
    }

    fn made(dir: &std::path::Path, background: Arc<Held>) -> Backups {
        let files: Arc<dyn UserFiles> = Arc::new(StdFiles::new(dir));
        Backups::new(Some(files.dir(DIR)), 7, Arc::new(|_| {}), Some(background), Arc::new(Fixed))
    }

    fn backup(day: i32) -> Make {
        let time = 1_765_000_000_000 + day as i64 * MINUTE;
        let head = BackupHead { time, day, install_id: 7, kind: BackupHead::AUTO, version: u16s("t") };
        Box::new(move || learn_backup::bytes(&head, &LearnState::new(), &[], &[], None, &[]).map(Some))
    }

    #[test]
    fn a_backup_deleted_after_listing_is_no_error_and_a_short_one_is() {
        let dir = std::env::temp_dir().join(format!("youmo-backups-gone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let files: Arc<dyn UserFiles> = Arc::new(StdFiles::new(&dir));
        let errors = Arc::new(Mutex::new(0));
        let counted = errors.clone();
        let on_error: OnError = Arc::new(move |_| *locked(&counted) += 1);
        let backups = files.dir(DIR);
        let shared = Dir {
            dir: Some(backups.clone()),
            install_id: 7,
            on_error,
            clock: Arc::new(Fixed),
            last_auto: Mutex::new(None),
        };
        assert!(shared.info(&*backups.file(&format!("gone{EXTENSION}"))).is_none());
        assert_eq!(*locked(&errors), 0);
        let short = backups.file(&format!("short{EXTENSION}"));
        std::fs::create_dir_all(dir.join(DIR)).unwrap();
        crate::platform::write(&*short, &[1, 2]).unwrap();
        assert!(shared.info(&*short).is_none());
        assert_eq!(*locked(&errors), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalidate_finishes_a_write_no_thread_took() {
        let dir = std::env::temp_dir().join(format!("youmo-backups-held-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let held = Arc::new(Held(Mutex::new(Vec::new()), false));
        let backups = made(&dir, held.clone());
        backups.save_auto(1, backup(1));
        assert!(backups.list().is_empty());
        // later than the backup: kept, so seen written
        backups.invalidate(i32::MAX);
        assert_eq!(backups.list().len(), 1);
        // the executor's copy runs nothing again
        for t in std::mem::take(&mut *locked(&held.0)) {
            t();
        }
        assert_eq!(backups.list().len(), 1);
        backups.invalidate(i32::MIN);
        assert!(backups.list().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalidate_waits_for_a_write_under_way() {
        let dir = std::env::temp_dir().join(format!("youmo-backups-thread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let backups = made(&dir, Arc::new(Held(Mutex::new(Vec::new()), true)));
        backups.save_auto(1, backup(1));
        backups.save_auto(8, backup(8));
        backups.invalidate(i32::MAX);
        assert_eq!(backups.list().len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_ids_kept_made_and_garbled() {
        let dir = std::env::temp_dir().join(format!("youmo-backups-install-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let errors = std::sync::atomic::AtomicUsize::new(0);
        let told = |_| {
            errors.fetch_add(1, Ordering::SeqCst);
        };
        let file = platform::StdFile::new(dir.join("id"));
        std::fs::write(dir.join("id"), " +42\n").unwrap();
        assert_eq!(install_id(Some(&file), &told), 42);
        std::fs::write(dir.join("id"), "4x").unwrap();
        let made = install_id(Some(&file), &told);
        assert_ne!(made, 0);
        assert_eq!(errors.load(Ordering::SeqCst), 1);
        assert_eq!(install_id(Some(&file), &told), made);
        assert_ne!(install_id(None, &told), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A directory of backups deleted after, with the install 1's.
    struct Kept(std::path::PathBuf, Arc<Mutex<Vec<io::Error>>>);

    impl Kept {
        fn new(name: &str) -> Kept {
            let dir = std::env::temp_dir().join(format!("youmo-backups-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join(DIR)).unwrap();
            Kept(dir, Arc::default())
        }

        fn install(&self, id: i64) -> Backups {
            let files: Arc<dyn UserFiles> = Arc::new(StdFiles::new(&self.0));
            let errors = self.1.clone();
            let on_error: OnError = Arc::new(move |e| locked(&errors).push(e));
            Backups::new(Some(files.dir(DIR)), id, on_error, None, Arc::new(Fixed))
        }

        // as copied here by hand
        fn put(&self, name: &str, bytes: &[u8]) {
            std::fs::write(self.0.join(DIR).join(name), bytes).unwrap();
        }
    }

    impl Drop for Kept {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn bytes_of(day: i32, install_id: i64, time: i64, kind: i32) -> Vec<u8> {
        let head = BackupHead { time, day, install_id, kind, version: u16s("t") };
        learn_backup::bytes(&head, &LearnState::new(), &[], &[], None, &[]).unwrap()
    }

    fn save(backups: &Backups, day: i32, time: i64) {
        let bytes = bytes_of(day, 1, time, BackupHead::AUTO);
        backups.save_auto(day, Box::new(move || Ok(Some(bytes))));
    }

    fn days(backups: &Backups) -> Vec<i32> {
        backups.list().iter().map(|b| b.head.day).collect()
    }

    #[test]
    fn a_backup_is_due_on_the_first_typing_day_then_every_seven() {
        let dir = Kept::new("due");
        let backups = dir.install(1);
        assert!(!backups.due(0) && backups.due(1));
        save(&backups, 1, 1);
        assert!(!backups.due(7) && backups.due(8));
        save(&backups, 8, 2);
        assert!(backups.due(3), "a record begun again, behind the newest");
        backups.set_auto(false);
        assert!(!backups.due(8));
        assert!(!dir.install(0).due(1), "an install whose id was not kept");
        // another start: by this install's automatic ones alone
        dir.put("others.fxlb", &bytes_of(13, 2, 3, BackupHead::AUTO));
        dir.put("saved.fxlb", &bytes_of(13, 1, 4, BackupHead::SAVED));
        assert!(!dir.install(1).due(14) && dir.install(1).due(15));
    }

    #[test]
    fn the_newest_by_typing_day_and_the_one_just_made_are_kept_and_anothers_left() {
        // (why, the typing day and the time of each made in turn, the days kept)
        for (why, made, kept) in [
            ("the two newest", &[(1, 1000), (8, 8000), (15, 15_000)][..], &[15, 8, 3][..]),
            ("the clock set back between", &[(1, 5000), (8, 4000), (15, 3500)], &[8, 15, 3]),
            ("a record behind the newest", &[(8, 8000), (15, 15_000), (2, 99_000)], &[2, 15, 3]),
        ] {
            let dir = Kept::new("kept");
            let backups = dir.install(1);
            dir.put("copied.fxlb", &bytes_of(3, 2, 3000, BackupHead::AUTO));
            made.iter().for_each(|&(day, time)| save(&backups, day, time));
            assert_eq!(days(&backups), kept, "{why}");
            assert_eq!(backups.list().iter().map(|b| b.own).collect::<Vec<_>>(), [true, true, false], "{why}");
        }
        // the one made for the record as it is now is read at the next start, not the newest
        let dir = Kept::new("behind");
        [(15, 1000), (3, 99_000)].iter().for_each(|&(day, time)| save(&dir.install(1), day, time));
        assert!(!dir.install(1).due(4) && dir.install(1).due(10));
    }

    #[test]
    fn a_clear_drops_this_installs_backups_made_since_its_cut_and_the_copy_before_a_restore() {
        for (from, left) in [(i32::MIN, &[3][..]), (15, &[3, 1])] {
            let dir = Kept::new("clear");
            let backups = dir.install(1);
            save(&backups, 1, 10 * MINUTE);
            save(&backups, 8, 20 * MINUTE);
            dir.put("copied.fxlb", &bytes_of(3, 2, 30 * MINUTE, BackupHead::AUTO));
            backups.save_before_restore(&bytes_of(1, 1, 1, BackupHead::BEFORE_RESTORE)).unwrap();
            assert!(backups.has_before_restore() && !backups.due(9));
            backups.invalidate(from);
            assert_eq!(days(&backups), left, "{from}");
            assert!(!backups.has_before_restore() && backups.before_restore().unwrap().is_none());
            assert!(backups.due(9), "{from}: one is due at once");
        }
    }

    // cut short by a kill, one has no head to say when it was made
    #[test]
    fn a_clear_takes_what_a_write_killed_halfway_left() {
        for from in [i32::MIN, i32::MAX] {
            let dir = Kept::new("half");
            let backups = dir.install(1);
            dir.put("copied.fxlb", &bytes_of(3, 2, 30 * MINUTE, BackupHead::AUTO));
            for half in ["auto-1.fxlb.new", "before-restore.fxlb.new", "before-restore.revert.new"] {
                dir.put(half, b"FX");
            }
            backups.invalidate(from);
            let left: Vec<_> = std::fs::read_dir(dir.0.join(DIR)).unwrap().map(|f| f.unwrap().file_name()).collect();
            assert_eq!(left, ["copied.fxlb"], "{from}");
            assert!(locked(&dir.1).is_empty());
        }
    }

    #[test]
    fn a_clear_of_everything_takes_an_automatic_backup_that_does_not_read_and_only_that() {
        for (from, taken) in [(i32::MIN, true), (15, false)] {
            let dir = Kept::new("unread");
            let backups = dir.install(1);
            dir.put("auto-1.fxlb", b"garbled");
            dir.put("auto-2.fxlb", &bytes_of(3, 2, 30 * MINUTE, BackupHead::AUTO));
            dir.put("copied.fxlb", b"garbled");
            backups.invalidate(from);
            let there = |name: &str| dir.0.join(DIR).join(name).exists();
            assert_eq!([there("auto-1.fxlb"), there("auto-2.fxlb"), there("copied.fxlb")], [!taken, true, true]);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_clear_says_which_backups_it_could_not_delete() {
        use std::os::unix::fs::PermissionsExt;
        let dir = Kept::new("undeleted");
        let backups = dir.install(1);
        save(&backups, 1, 10 * MINUTE);
        dir.put("auto-1.fxlb", b"garbled");
        let writable = |mode| std::fs::set_permissions(dir.0.join(DIR), PermissionsExt::from_mode(mode)).unwrap();
        writable(0o555);
        backups.invalidate(i32::MIN);
        writable(0o755);
        let told: Vec<String> = locked(&dir.1).iter().map(|e| e.to_string()).collect();
        for name in ["auto-600000.fxlb", "auto-1.fxlb"] {
            assert!(told.iter().any(|t| t.ends_with(&format!("{name} is not deleted"))), "{name}: {told:?}");
        }
    }

    #[test]
    fn a_backup_not_written_is_due_again_and_told() {
        let dir = Kept::new("again");
        let backups = dir.install(1);
        // (what makes it, how many are told by then)
        let rows: [(Make, usize); 3] = [
            (Box::new(|| Err(io::Error::other("disk full"))), 1),
            (Box::new(|| panic!("the log read wrong")), 2),
            // nothing to back up yet
            (Box::new(|| Ok(None)), 2),
        ];
        for (make, told) in rows {
            backups.save_auto(1, make);
            assert!(backups.due(1), "after {told}");
            assert_eq!(locked(&dir.1).len(), told);
        }
    }

    #[test]
    fn a_name_is_no_path_out_of_the_directory_nor_the_copy_before_a_restore() {
        let dir = Kept::new("names");
        let backups = dir.install(1);
        let outside = dir.0.join("outside.fxlb");
        std::fs::write(&outside, b"outside").unwrap();
        backups.save_before_restore(&bytes_of(1, 1, 1, BackupHead::BEFORE_RESTORE)).unwrap();
        let round = format!("../{DIR}/../outside.fxlb");
        for name in ["../outside.fxlb", "..", &round, BEFORE_RESTORE] {
            assert!(!backups.delete(name), "{name}");
            assert!(backups.read(name).unwrap().is_none(), "{name}");
        }
        assert!(outside.exists() && backups.has_before_restore() && backups.list().is_empty());
    }

    #[test]
    fn an_install_id_that_cannot_be_kept_is_none() {
        let dir = Kept::new("no-id");
        std::fs::write(dir.0.join("a-file"), b"").unwrap();
        std::fs::create_dir_all(dir.0.join("a-dir/x")).unwrap();
        for path in ["a-file/learn.install", "a-dir"] {
            let told = Mutex::new(0);
            let file = platform::StdFile::new(dir.0.join(path));
            assert_eq!(install_id(Some(&file), &|_| *locked(&told) += 1), 0, "{path}");
            assert_eq!(*locked(&told), 1, "{path}");
        }
    }
}

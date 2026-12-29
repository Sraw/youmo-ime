// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::claim::Claim;
use super::{IoError, RecordFormat, next_whole};
use crate::platform::{LogFile, LogOutput};
use std::fmt;
use std::io::{self, BufWriter, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// RecordStore's mark of an emptied log: no fields, and a type no format uses (they count from 1).
pub const EMPTIED: i8 = 0;
pub const DEFAULT_COMPACT_AT: u64 = 1 << 20;
pub const UNREADABLE: &str = ".unreadable";
const COMPACTING: &str = ".compacting";

// the stores made in this process, for a name of each one's own
static STORES: AtomicU64 = AtomicU64::new(0);

/// Told to an `on_error` when the log or part of it was kept aside unread: the user is to be told (`KeptAside`).
#[derive(Debug)]
pub struct KeptAside(pub String);

/// Told to an `on_error` when a user's change lives in memory alone (`Unsaved`).
#[derive(Debug)]
pub struct Unsaved(pub String);

impl fmt::Display for KeptAside {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for Unsaved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for KeptAside {}
impl std::error::Error for Unsaved {}

/// Runs a compaction off the learning thread; gives the task back if it takes no more.
pub trait Executor: Send + Sync {
    fn execute(&self, task: Background) -> Result<(), Background>;
}

/// One thread's queue, which can be waited for.
pub trait Writer: Executor {
    /// Waits up to [timeout] for all it was given to be done: whether it was.
    fn settle(&self, timeout: Duration) -> bool;
}

/// A compaction's file to write, for an [Executor].
pub type Background = Box<dyn FnOnce() + Send>;

/// Compacts the log from its own first bytes as of when due into the writer; false for nothing to compact.
pub type Fold = dyn Fn(&[u8], &mut dyn Write) -> io::Result<bool> + Send + Sync;

/// Takes a record's type and fields as the log is read.
pub type Replay<'a> = dyn FnMut(i8, &[u8]) -> Result<(), IoError> + 'a;
pub type OnError = Arc<dyn Fn(io::Error) + Send + Sync>;
pub type OpenAppend = Box<dyn Fn(&dyn LogFile) -> io::Result<Box<dyn LogOutput>> + Send>;
/// The counts a compaction without a [Fold] writes, each record to the callback.
pub type Counts = Box<dyn FnMut(&mut dyn FnMut(&[u8])) + Send>;

/// Whether [name] is a copy of log [log] kept aside: `<log>.unreadable`, then `.unreadable.1`, ...
pub fn is_aside(log: &str, name: &str) -> bool {
    let Some(rest) = name.strip_prefix(log).and_then(|r| r.strip_prefix(UNREADABLE)) else { return false };
    rest.is_empty() || (rest.len() > 1 && rest.starts_with('.') && rest[1..].bytes().all(|c| c.is_ascii_digit()))
}

/// Replaces [dest] with what [write] puts in [temp], whole or not at all, leaving no [temp] (`replaceFile`).
pub fn replace_file(
    dest: &dyn LogFile,
    temp: &dyn LogFile,
    write: impl FnOnce(&dyn LogFile) -> io::Result<()>,
) -> io::Result<()> {
    let r = (|| {
        write(temp)?;
        // the sync below would make a missing one, empty, and rename it over dest
        if !temp.exists() {
            return Err(io::Error::other(format!("cannot replace {}: nothing written", dest.name())));
        }
        // on disk before the rename: else a power cut may leave the new name on an empty file
        temp.append()?.sync()?;
        if !temp.rename_to(dest) {
            return Err(io::Error::other(format!("cannot replace {}", dest.name())));
        }
        Ok(())
    })();
    temp.delete();
    r
}

/// [dest] deleted with what a [replace_file] killed halfway left beside it (`.new`); an error if either stays.
pub fn delete_replaced(dest: &dyn LogFile) -> io::Result<()> {
    for f in [&*dest.beside(".new"), dest] {
        if f.taken() && !f.delete() && f.taken() {
            return Err(io::Error::other(format!("cannot delete {}", f.path())));
        }
    }
    Ok(())
}

type Job = Box<dyn FnOnce() -> io::Result<i64> + Send>;

enum TaskState {
    New(Job),
    Running,
    Done(Option<io::Result<i64>>),
}

/// A compaction's file being written (`FutureTask`): run once, here if no thread has started it.
struct Task {
    state: Mutex<TaskState>,
    done: Condvar,
}

impl Task {
    fn new(job: Job) -> Arc<Task> {
        Arc::new(Task { state: Mutex::new(TaskState::New(job)), done: Condvar::new() })
    }

    fn run(&self) {
        let job = {
            let mut s = self.state.lock().unwrap();
            match std::mem::replace(&mut *s, TaskState::Running) {
                TaskState::New(job) => job,
                other => {
                    *s = other;
                    return;
                }
            }
        };
        // a panic must not leave a waiter on this file forever
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job))
            .unwrap_or_else(|_| Err(io::Error::other("a compaction failed")));
        *self.state.lock().unwrap() = TaskState::Done(Some(result));
        self.done.notify_all();
    }

    fn is_done(&self) -> bool {
        matches!(*self.state.lock().unwrap(), TaskState::Done(_))
    }

    /// Waits for its file, running it here if no thread has started it: its length, -1 for nothing, or its error.
    fn written(&self) -> io::Result<i64> {
        self.run();
        let mut s = self.state.lock().unwrap();
        loop {
            if let TaskState::Done(r) = &mut *s {
                return r.take().unwrap_or_else(|| Err(io::Error::other("a compaction's result taken twice")));
            }
            s = self.done.wait(s).unwrap();
        }
    }
}

/// A compaction the background is writing, and the records appended since.
struct Pending {
    task: Arc<Task>,
    counts_written: Arc<AtomicBool>,
    since: Vec<Vec<u8>>,
    // an append failed after the counts were written (not before: those counts did reach the disk after it)
    refused_since: bool,
    // the log has records of another store's since, which it lacks
    behind: bool,
}

impl Pending {
    fn refused(&mut self) {
        if self.counts_written.load(Ordering::SeqCst) {
            self.refused_since = true;
        }
    }
}

/// A user's learning in [file], a log of [format] (`RecordStore`): [open](Self::open) replays it, each append is
/// one write. Past `compact_at` bytes (or twice the last compaction) it is rewritten into a new file renamed over
/// the old, on the background executor if given. A last record cut short is cut off; a file of another format is
/// kept aside as `<name>.unreadable` and learning starts afresh; garbled records with whole ones after are
/// dropped. Writing never fails the learning that asked for it. A log opened again by another store of this process
/// is that one's: this one changes it no more, whatever it had begun ([Claim]).
pub struct RecordStore {
    file: Arc<dyn LogFile>,
    // what the background compacts into, no other store's: one given up on, or in a process suspended, may still be
    // writing its own
    next: Arc<dyn LogFile>,
    claim: Arc<Claim>,
    format: RecordFormat,
    compact_at: u64,
    on_error: OnError,
    open_append: OpenAppend,
    background: Option<Arc<dyn Executor>>,
    fold: Option<Arc<Fold>>,
    out: Option<Box<dyn LogOutput>>,
    opened: bool,
    closed: bool,
    // the last append failed: a cut-back and reopen prove nothing (a full disk allows both)
    refused: bool,
    // found so since it was opened
    damaged: bool,
    // another store wrote to it since this one's owner read it whole
    others: bool,
    end: u64,
    // the counts alone may outgrow compact_at: then compact again only once the log doubles
    compacted: u64,
    counts: Counts,
    pending: Option<Pending>,
}

fn err(message: String) -> io::Error {
    io::Error::other(message)
}

impl RecordStore {
    pub fn new(
        file: Arc<dyn LogFile>,
        format: RecordFormat,
        compact_at: u64,
        on_error: OnError,
        background: Option<Arc<dyn Executor>>,
        fold: Option<Arc<Fold>>,
    ) -> Self {
        Self::with_append(file, format, compact_at, on_error, Box::new(|f: &dyn LogFile| f.append()), background, fold)
    }

    /// [open_append]: a seam for tests, a disk that fails part-way through a write.
    pub fn with_append(
        file: Arc<dyn LogFile>,
        format: RecordFormat,
        compact_at: u64,
        on_error: OnError,
        open_append: OpenAppend,
        background: Option<Arc<dyn Executor>>,
        fold: Option<Arc<Fold>>,
    ) -> Self {
        let store = STORES.fetch_add(1, Ordering::Relaxed);
        RecordStore {
            next: file.beside(&format!(".{:x}-{store:x}{COMPACTING}", std::process::id())),
            claim: Arc::default(),
            file,
            format,
            compact_at,
            on_error,
            open_append,
            background,
            fold,
            out: None,
            opened: false,
            closed: false,
            refused: false,
            damaged: false,
            others: false,
            end: 0,
            compacted: 0,
            counts: Box::new(|_| {}),
            pending: None,
        }
    }

    /// Replays the log into [replay] and appends from now on; once only. An empty log is first filled by [seed]
    /// and written as counts, all or nothing, else it stays empty and the next open seeds again.
    pub fn open(
        &mut self,
        replay: &mut Replay<'_>,
        counts: Counts,
        seed: Option<&mut dyn FnMut() -> bool>,
    ) -> io::Result<()> {
        self.open_only(replay, counts, seed)?;
        self.compact_if_due(Some(self.compacted));
        Ok(())
    }

    /// [open](Self::open) for a caller that tells [compact_if_due](Self::compact_if_due) what it read.
    pub fn open_only(
        &mut self,
        replay: &mut Replay<'_>,
        counts: Counts,
        seed: Option<&mut dyn FnMut() -> bool>,
    ) -> io::Result<()> {
        assert!(self.out.is_none() && !self.closed, "opened already");
        self.counts = counts;
        self.claim = Claim::take(self.file.path());
        // a compaction's file no store put in place, as at a kill: it may have words cleared since
        self.file.delete_beside(COMPACTING);
        if self.file.taken() {
            let bytes = self.file.read()?;
            if self.format.has_header(&bytes) {
                let mut unread = 0;
                let mut cause: Option<IoError> = None;
                let mut garbled: Vec<(usize, usize)> = Vec::new();
                let end = self.format.read(
                    &bytes,
                    &mut |e| {
                        unread += 1;
                        cause.get_or_insert(e);
                    },
                    Some(&mut |from, to| garbled.push((from, to))),
                    &mut |kind, fields| if kind != EMPTIED { replay(kind, fields) } else { Ok(()) },
                );
                if unread > 0 {
                    let cause = cause.map(|c| format!(": {c}")).unwrap_or_default();
                    (self.on_error)(err(format!("{}: {unread} unreadable records skipped{cause}", self.file.path())));
                }
                if !garbled.is_empty() {
                    self.drop_garbled(&bytes, end, &garbled)?;
                } else if end < bytes.len() {
                    self.cut(&bytes, end)?;
                }
            } else if self.format.header().get(..bytes.len()) == Some(&bytes[..]) {
                // killed before the header was all written: nothing to keep
                crate::platform::write(&*self.file, &self.format.header())?;
            } else {
                self.move_aside()?;
            }
        }
        let empty = !self.file.taken() || self.file.length() <= RecordFormat::HEADER_SIZE as u64;
        let seeding = empty && seed.is_some_and(|s| s());
        if seeding {
            self.write_counts(true)?;
        }
        if !self.file.taken() {
            crate::platform::write(&*self.file, &self.format.header())?;
        }
        self.end = self.file.length();
        if seeding {
            self.compacted = self.end;
        }
        self.out = Some((self.open_append)(&*self.file)?);
        self.opened = true;
        Ok(())
    }

    /// Just opened, with the log's first [compacted] bytes as a compaction left them, None for nothing in it to
    /// compact: compacts if due, as after a kill before a compaction was put in place.
    pub fn compact_if_due(&mut self, compacted: Option<u64>) {
        self.compacted = compacted.unwrap_or(self.end);
        if self.too_long() {
            self.compact_due();
        }
    }

    /// Cuts the log back to [end]; anywhere but a torn last record that is damage, so the log is kept aside first
    /// and, left empty, marked emptied so no seed overwrites it.
    fn cut(&mut self, bytes: &[u8], end: usize) -> io::Result<()> {
        let damaged = !torn_append(bytes, end);
        if damaged {
            let aside = self.aside();
            // on disk before the log is cut: else a power cut could lose both
            write_synced(&*aside, &mut |w| w.write_all(bytes))?;
            (self.on_error)(io::Error::other(KeptAside(format!(
                "{} damaged at byte {end}: kept whole as {}",
                self.file.path(),
                aside.name()
            ))));
        }
        self.file.truncate(end as u64)?;
        if damaged && end <= RecordFormat::HEADER_SIZE {
            self.file.append()?.write_all(&self.format.record(EMPTIED, &[]))?;
        }
        Ok(())
    }

    /// Rewrites the log without the [garbled] records and what follows [end], once kept aside.
    fn drop_garbled(&mut self, bytes: &[u8], end: usize, garbled: &[(usize, usize)]) -> io::Result<()> {
        let aside = self.aside();
        write_synced(&*aside, &mut |w| w.write_all(bytes))?;
        let tail = if end < bytes.len() && !torn_append(bytes, end) {
            format!(", and stops reading at byte {end}")
        } else {
            String::new()
        };
        (self.on_error)(io::Error::other(KeptAside(format!(
            "{}: {} garbled records skipped{tail}: kept whole as {}",
            self.file.path(),
            garbled.len(),
            aside.name()
        ))));
        let next = self.file.beside(COMPACTING);
        replace_file(&*self.file, &*next, |next| {
            let mut stream = next.create()?;
            let mut at = 0;
            for &(from, to) in garbled {
                stream.write_all(&bytes[at..from])?;
                at = to;
            }
            stream.write_all(&bytes[at..end])
        })
    }

    fn move_aside(&mut self) -> io::Result<()> {
        let aside = self.aside();
        if !self.file.rename_to(&*aside) {
            return Err(err(format!("cannot move {} aside", self.file.path())));
        }
        (self.on_error)(io::Error::other(KeptAside(format!(
            "{} is not a log this reads: kept as {}",
            self.file.path(),
            aside.name()
        ))));
        Ok(())
    }

    // never over an earlier file kept aside: it may be a newer version's log
    fn aside(&self) -> Arc<dyn LogFile> {
        let mut aside = self.file.beside(UNREADABLE);
        let mut n = 1;
        while aside.taken() {
            aside = self.file.beside(&format!("{UNREADABLE}.{n}"));
            n += 1;
        }
        aside
    }

    /// Whether appends reach the disk: open, and the last one written.
    pub fn writing(&self) -> bool {
        self.out.is_some() && !self.refused
    }

    /// Whether a [rewrite](Self::rewrite) may be tried again: false once the log was found damaged or is another
    /// store's, till the next open.
    pub fn takes_rewrites(&self) -> bool {
        self.opened && !self.closed && !self.damaged && !self.claim.lost()
    }

    fn too_long(&self) -> bool {
        self.end > self.compact_at.max(2 * self.compacted)
    }

    /// Appends [record], unless not open or too long for a reader; whether it was written.
    pub fn append(&mut self, record: &[u8]) -> bool {
        // the reader would take it for garbage and drop the rest of the log with it
        if !self.ready() || !self.fits(record) {
            return false;
        }
        if let Err(e) = self.out.as_mut().unwrap().write_all(record) {
            self.refused(e);
            return false;
        }
        if self.gave_way() {
            return false;
        }
        self.end += record.len() as u64;
        self.refused = false;
        self.after_append(&[record]);
        true
    }

    /// Appends [records] in one write; one that does not fit is left out and reported.
    pub fn append_all(&mut self, records: &[Vec<u8>]) -> bool {
        if !self.ready() {
            return records.is_empty();
        }
        let kept: Vec<&[u8]> = records.iter().map(Vec::as_slice).filter(|r| self.fits(r)).collect();
        if kept.is_empty() {
            return records.is_empty();
        }
        let all = kept.concat();
        if let Err(e) = self.out.as_mut().unwrap().write_all(&all) {
            self.refused(e);
            return false;
        }
        if self.gave_way() {
            return false;
        }
        self.end += all.len() as u64;
        self.refused = false;
        let n = kept.len();
        self.after_append(&kept);
        n == records.len()
    }

    /// Whether another store has the log now: then nothing more is written, and what was being written is not known to
    /// be in the log, as that one may have renamed over it.
    fn gave_way(&mut self) -> bool {
        let lost = self.claim.lost();
        if lost && self.out.take().is_some() {
            (self.on_error)(err(format!("{} was opened again: no more written from here", self.file.path())));
        }
        lost
    }

    // for a write: open, again if it could not be after a refusal, and still its own
    fn ready(&mut self) -> bool {
        if self.gave_way() || !self.opened || self.closed {
            return false;
        }
        // one shorter than what was written to it is not what this store left
        if self.out.is_none() && self.file.length() >= self.end {
            self.recover();
        }
        if self.out.is_none() {
            return false;
        }
        self.count_others();
        true
    }

    /// Whether the log has records written by another store since this one read it whole.
    pub fn has_others(&mut self) -> bool {
        self.count_others();
        self.others
    }

    /// A store given up on in the midst of a write leaves its record in the log once the disk answers: counted in, so
    /// that a cut or a compaction keeps it, and a compaction begun without it is not put in place.
    fn count_others(&mut self) {
        // one that does not take writes may have a torn end of its own
        if self.out.is_none() {
            return;
        }
        let length = self.file.length();
        if length > self.end {
            self.end = length;
            self.others = true;
            if let Some(p) = self.pending.as_mut() {
                p.behind = true;
            }
        }
    }

    fn refused(&mut self, e: io::Error) {
        self.refused = true;
        if let Some(p) = self.pending.as_mut() {
            p.refused();
        }
        (self.on_error)(e);
        self.recover();
    }

    // copied only while a compaction is pending, which must append them again after it
    fn after_append(&mut self, records: &[&[u8]]) {
        if let Some(p) = self.pending.as_mut() {
            p.since.extend(records.iter().map(|r| r.to_vec()));
            if p.task.is_done() {
                let p = self.pending.take().unwrap();
                self.finish(p);
            }
        } else if self.too_long() {
            self.compact_due();
        }
    }

    pub fn compact_soon(&mut self) {
        if !self.opened || self.closed {
            return;
        }
        if self.out.is_some() && self.pending.is_none() {
            self.compact_due();
        }
    }

    fn compact_due(&mut self) {
        self.count_others();
        match self.background.clone() {
            Some(b) => self.compact_in_background(&*b),
            None => self.compact(),
        }
    }

    /// Whether a reader takes [record]: not too long, nor of [EMPTIED]'s type.
    fn fits(&self, record: &[u8]) -> bool {
        // the reader limits the fields alone, not the length before them and the CRC after
        if record.len() > 4 + RecordFormat::MAX_RECORD + 4 {
            (self.on_error)(err(format!(
                "{}: a record of {} bytes not written, longer than a reader takes",
                self.file.path(),
                record.len()
            )));
            return false;
        }
        if record.len() > 4 && record[4] as i8 == EMPTIED {
            (self.on_error)(err(format!(
                "{}: a record of type {EMPTIED} not written, the type that marks a log emptied",
                self.file.path()
            )));
            return false;
        }
        true
    }

    fn recover(&mut self) {
        self.out = None;
        let claim = self.claim.clone();
        // another's log is not cut
        let Some(_held) = claim.held() else { return };
        let r = self.file.truncate(self.end).and_then(|_| (self.open_append)(&*self.file));
        match r {
            Ok(out) => self.out = Some(out),
            Err(e) => (self.on_error)(e),
        }
    }

    /// Compacts now, here.
    pub fn compact(&mut self) {
        assert!(self.opened && !self.closed, "not open");
        if !self.ready() {
            return;
        }
        // one being written in the background goes first: both would write the same file
        if let Some(p) = self.pending.take() {
            self.finish(p);
        }
        if let Some(fold) = self.fold.clone() {
            let written = Arc::new(AtomicBool::new(false));
            let task = self.fold_task(fold, written.clone());
            task.run();
            self.finish(Pending {
                task,
                counts_written: written,
                since: Vec::new(),
                refused_since: false,
                behind: false,
            });
            return;
        }
        if let Err(e) = self.write_counts(false) {
            (self.on_error)(e);
            self.compacted = self.end;
            return;
        }
        let length = self.file.length();
        self.reopen(length, true);
    }

    /// Rewrites the log whole as the user asked: [transform] reads it and writes what is kept, header first; false
    /// leaves it. Returns the bytes written, None if nothing was.
    pub fn rewrite(&mut self, transform: &mut dyn FnMut(&[u8], &mut Vec<u8>) -> bool) -> io::Result<Option<Vec<u8>>> {
        // what [transform] leaves needs no writes
        let open = self.check_open();
        let mut written = Vec::new();
        let log = self.read_whole()?;
        if !transform(&log, &mut written) {
            return Ok(None);
        }
        open?;
        self.replace(written)
    }

    /// Puts [written], header first, in the log's place whatever it holds, damaged too: made of nothing in it.
    pub fn replace(&mut self, mut written: Vec<u8>) -> io::Result<Option<Vec<u8>>> {
        self.check_open()?;
        if written.len() < RecordFormat::HEADER_SIZE {
            (self.on_error)(err("a rewrite to less than a header declined".into()));
            return Ok(None);
        }
        // a header alone is a log a start seeds again: mark it emptied
        if written.len() == RecordFormat::HEADER_SIZE {
            written.extend(self.format.record(EMPTIED, &[]));
        }
        let next = self.file.beside(COMPACTING);
        let claim = self.claim.clone();
        let Some(_held) = claim.held() else { return Err(self.stopped()) };
        replace_file(&*self.file, &*next, |f| crate::platform::write(f, &written))?;
        (self.damaged, self.others) = (false, false);
        let length = self.file.length();
        self.reopen(length, true);
        Ok(Some(written))
    }

    /// What [rewrite](Self::rewrite) checks first.
    pub fn check_rewrites(&mut self) -> io::Result<()> {
        self.check_open()?;
        self.read_whole().map(|_| ())
    }

    /// The log as on disk, without what a torn write left; an error if it was damaged since it was opened.
    pub fn read_whole(&mut self) -> io::Result<Vec<u8>> {
        let mut log = self.file.read()?;
        let whole = check_whole(&*self.file, self.format, &log);
        self.damaged = whole.is_err();
        let end = whole?;
        // a write refused in part, not cut back yet, may have left whole records too
        log.truncate(if self.out.is_none() { end.min(self.end as usize) } else { end });
        Ok(log)
    }

    /// Fails for a log that takes no writes.
    pub fn check_open(&mut self) -> io::Result<()> {
        assert!(self.opened && !self.closed, "not open");
        if !self.ready() {
            return Err(self.stopped());
        }
        if let Some(p) = self.pending.take() {
            self.finish(p);
        }
        if self.out.is_none() {
            return Err(self.stopped());
        }
        Ok(())
    }

    fn stopped(&self) -> io::Error {
        err(format!("{} takes no writes (a write failed, or it did not open again): not rewritten", self.file.path()))
    }

    /// Folds the log's first [end] bytes into the next file, synced: its length, or -1 for nothing.
    fn fold_task(&self, fold: Arc<Fold>, written: Arc<AtomicBool>) -> Arc<Task> {
        let length = self.end as usize;
        let (file, next, claim, format) = (self.file.clone(), self.next.clone(), self.claim.clone(), self.format);
        Task::new(Box::new(move || {
            let log = file.read_prefix(length)?;
            check_whole(&*file, format, &log)?;
            let mut folded = false;
            write_synced(&*next, &mut |w| {
                folded = fold(&log, w)?;
                if folded {
                    written.store(true, Ordering::SeqCst);
                }
                Ok(())
            })?;
            // of a store given up on, nobody puts it in place
            if folded && !claim.lost() {
                Ok(next.length() as i64)
            } else {
                next.delete();
                Ok(-1)
            }
        }))
    }

    /// As [compact](Self::compact), but [executor] writes and syncs and [finish] puts the file in place.
    fn compact_in_background(&mut self, executor: &dyn Executor) {
        // set on the executor's thread once its last byte is written; read here at a refusal
        let written = Arc::new(AtomicBool::new(false));
        let task = match self.fold.clone() {
            Some(fold) => self.fold_task(fold, written.clone()),
            None => {
                let mut bytes = Vec::new();
                self.counts_to(&mut bytes, false);
                let next = self.next.clone();
                let w = written.clone();
                Task::new(Box::new(move || {
                    write_synced(&*next, &mut |out| {
                        out.write_all(&bytes)?;
                        w.store(true, Ordering::SeqCst);
                        Ok(())
                    })?;
                    Ok(bytes.len() as i64)
                }))
            }
        };
        self.pending = Some(Pending {
            task: task.clone(),
            counts_written: written,
            since: Vec::new(),
            refused_since: false,
            behind: false,
        });
        let run = task.clone();
        // an executor shut down must not fail the learning: written here after all
        if let Err(back) = executor.execute(Box::new(move || run.run())) {
            back();
        }
    }

    fn finish(&mut self, compacting: Pending) {
        self.pending = None;
        let (next, claim) = (self.next.clone(), self.claim.clone());
        let end = self.end;
        let r = (|| -> io::Result<Option<u64>> {
            let size = compacting.task.written()?;
            if size < 0 {
                return Ok(None);
            }
            append_since(&*next, size as u64, &compacting)?;
            // held over the rename, so none opens the log between. In a process suspended here the thread is still at
            // this work, and the user directory's lock is kept while it is
            let Some(_held) = claim.held() else {
                next.delete();
                return Ok(None);
            };
            self.count_others();
            if compacting.behind || self.end > end {
                next.delete();
                return Ok(None);
            }
            if !next.rename_to(&*self.file) {
                return Err(err(format!("cannot replace {}", self.file.path())));
            }
            Ok(Some(size as u64))
        })();
        match r {
            Ok(Some(size)) => self.reopen(size, !compacting.refused_since || !compacting.since.is_empty()),
            Ok(None) => self.compacted = self.end,
            Err(e) => {
                next.delete();
                (self.on_error)(e);
                self.compacted = self.end;
            }
        }
    }

    /// Appends from the end of the log just renamed in; [wrote]: the disk took bytes since the last refusal.
    fn reopen(&mut self, compacted_to: u64, wrote: bool) {
        // the old stream writes to the file renamed over, now unlinked
        if let Some(mut out) = self.out.take()
            && let Err(e) = out.flush()
        {
            (self.on_error)(e);
        }
        self.end = self.file.length();
        self.compacted = compacted_to;
        match (self.open_append)(&*self.file) {
            Ok(out) => {
                self.out = Some(out);
                if wrote {
                    self.refused = false;
                }
            }
            Err(e) => (self.on_error)(e),
        }
    }

    fn write_counts(&mut self, seeding: bool) -> io::Result<()> {
        let mut bytes = Vec::new();
        self.counts_to(&mut bytes, seeding);
        let next = self.file.beside(COMPACTING);
        let claim = self.claim.clone();
        let Some(_held) = claim.held() else { return Err(self.stopped()) };
        replace_file(&*self.file, &*next, |next| {
            let mut out = BufWriter::new(next.create()?);
            out.write_all(&bytes)?;
            out.flush()
        })
    }

    fn counts_to(&mut self, out: &mut Vec<u8>, seeding: bool) {
        out.extend(self.format.header());
        let mut none = true;
        let mut records: Vec<Vec<u8>> = Vec::new();
        (self.counts)(&mut |r| records.push(r.to_vec()));
        for r in records {
            if self.fits(&r) {
                out.extend(r);
                none = false;
            }
        }
        // a header alone is seeded again: meant for a seed that found nothing, not for all forgotten
        if none && !seeding {
            out.extend(self.format.record(EMPTIED, &[]));
        }
    }

    pub fn close(&mut self) {
        self.closed = true;
        if let Some(p) = self.pending.take() {
            self.finish(p);
        }
        if let Some(mut out) = self.out.take() {
            let _ = out.flush();
        }
    }
}

// never closed, its close given up as the process is suspended: nobody puts in place what it was compacting
impl Drop for RecordStore {
    fn drop(&mut self) {
        if self.pending.is_some() {
            self.claim.lose();
        }
    }
}

/// Fails (InvalidData) for a [log] damaged since it was opened: written anew it would lose the records past the damage,
/// which the next open reads, keeping the log aside. Where its records end: a torn last one goes as it would there.
pub fn check_whole(file: &dyn LogFile, format: RecordFormat, log: &[u8]) -> io::Result<usize> {
    if !format.has_header(log) {
        return Err(damaged(format!("{} lost its header: not written anew", file.path())));
    }
    let end = format.spans(log, &mut |_, _| {});
    if end == log.len() || torn_append(log, end) {
        return Ok(end);
    }
    Err(damaged(format!("{} damaged at byte {end}: not written anew", file.path())))
}

fn damaged(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Whether the records stop at [end] as a torn append leaves them: a last record running past the end, and none whole
/// past where it starts, as where its length was garbled.
fn torn_append(bytes: &[u8], end: usize) -> bool {
    let left = bytes.len() - end;
    if left < 4 {
        return true;
    }
    let length = i32::from_be_bytes(bytes[end..end + 4].try_into().unwrap());
    (1..=RecordFormat::MAX_RECORD as i32).contains(&length)
        && left < 4 + length as usize + 4
        && next_whole(bytes, end).is_none()
}

fn append_since(next: &dyn LogFile, size: u64, compacting: &Pending) -> io::Result<()> {
    // one gone would be made anew, empty, and renamed over the log
    if next.length() != size {
        return Err(err(format!("{} is not the {size} bytes of counts written", next.path())));
    }
    // synced before the rename: a power cut after it would otherwise lose what was appended meanwhile
    let mut stream = next.append()?;
    for r in &compacting.since {
        stream.write_all(r)?;
    }
    stream.sync()
}

/// Writes and syncs [to], or leaves no [to] at all.
fn write_synced(to: &dyn LogFile, write: &mut dyn FnMut(&mut dyn Write) -> io::Result<()>) -> io::Result<()> {
    let r = (|| {
        let mut out = to.create()?;
        write(&mut out)?;
        out.flush()?;
        out.sync()
    })();
    if r.is_err() {
        // a copy aside cut short is no copy, and each start would leave another
        to.delete();
    }
    r
}

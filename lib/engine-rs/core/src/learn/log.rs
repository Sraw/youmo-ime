// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::clock::{self, LearnClock};
use super::control::log_rewrites;
use super::habit_ranker;
use super::kept::{self, KeptStore};
use super::record::{Before, Code, Commit, EnCommit, LearnRecord, Mine, Row, Take, Words};
use super::records::{ABSORBED_ROWS, FORMAT, Reader, SnapshotWriter, try_encode};
use super::state::{Changes, LearnState, OldOrder};
use crate::platform::LogFile;
use crate::store::{
    DEFAULT_COMPACT_AT, EMPTIED, Executor, Fold, OnError, OpenAppend, RecordFormat, RecordStore, Writer,
    delete_replaced,
};
use crate::text::{Text, code_point_count};
use crate::util::LinkedMap;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{self, BufWriter, Write};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

/// In the engine's user directory.
pub const FILE: &str = "learn.log";
const MAX_TAKES: usize = 255;
/// How many of the last commits may be taken back.
pub const UNDOABLE: usize = 16;
/// How long a commit may be taken back (or else the same calendar day): the tail.
pub const TAIL_MINUTES: i32 = 60;

/// How long an act that needs the file waits for what typing left to write: past it, it fails as on a disk that refuses.
pub const SETTLE: Duration = Duration::from_secs(5);
/// The most typing leaves to write, in bytes; what is typed past it is in memory alone. An act always waits its turn.
const MAX_HELD: usize = 1 << 20;
/// Of it, at most what goes in one write.
const DRAINED: usize = 1 << 16;
/// How many minutes after a [Snapshot] not written the next is tried, but for what needs it.
const CATCH_UP_AGAIN: u32 = 5;
// a waiting record's own keeping, on top of its bytes
const HELD_EACH: usize = 128;

// [rewrites] source: one per log and rewrite in this process
static GENERATIONS: AtomicI64 = AtomicI64::new(0);

/// What a [LearnLog] is given besides its file and clock.
pub struct LogOptions {
    pub on_error: OnError,
    pub background: Option<Arc<dyn Executor>>,
    pub compact_at: u64,
    /// A seam for tests: folded only as it grows, not each calendar day and start.
    pub fold_daily: bool,
    /// Told once, at the first applied record that did not reach disk; from [writer](Self::writer)'s thread too.
    pub unkept: Box<dyn FnMut() + Send>,
    /// Writes what typing learns, so no key waits for the disk; this log's alone. None: written in place.
    pub writer: Option<Arc<dyn Writer>>,
    /// Told the open file, for a backup read on another thread.
    pub opened: Arc<Opened>,
    /// A seam for tests: a disk that refuses a write.
    pub open_append: Option<OpenAppend>,
}

impl Default for LogOptions {
    fn default() -> Self {
        LogOptions {
            on_error: Arc::new(|_| {}),
            background: None,
            compact_at: DEFAULT_COMPACT_AT,
            fold_daily: true,
            unkept: Box::new(|| {}),
            writer: None,
            opened: Arc::default(),
            open_append: None,
        }
    }
}

/// A commit the user may still take back: it and what it changed, as it was.
struct Undoable {
    commit: LearnRecord,
    befores: Vec<Before>,
    /// The state alone has it, and will its undo.
    lost: bool,
    /// What a run ending learned of the words it wrote, taken back with it.
    of_run: Vec<Undoable>,
}

/// Told once that something learned did not reach the disk.
struct Told {
    told: AtomicBool,
    unkept: Mutex<Box<dyn FnMut() + Send>>,
}

impl Told {
    fn tell(&self) {
        if !self.told.swap(true, Ordering::SeqCst) {
            locked(&self.unkept)();
        }
    }
}

/// What one write is: an act's records, or a commit's one.
type Item = Vec<Vec<u8>>;

fn size(item: &Item) -> usize {
    item.iter().map(|r| r.len() + HELD_EACH).sum()
}

/// What the file lacks of the history, oldest first.
#[derive(Default)]
struct Missed {
    items: VecDeque<Item>,
    /// Records past [MAX_HELD], which the state alone has till a [Snapshot] of it is written; what is typed after them is
    /// written without them.
    lost: usize,
    /// Whether what was typed last is one of them.
    left_out: bool,
    /// Of them, those the ones on their way have.
    caught: usize,
    /// The minute the last one was not written.
    failed: Option<i32>,
}

/// The open file, with what it lacks: the two together are the whole history, and nothing learned later is written
/// before what is missed. [missed](Self::missed) loses its first only under [store](Self::store)'s lock.
struct Disk {
    store: Mutex<RecordStore>,
    // [RecordStore::writing] and [RecordStore::takes_rewrites] as last left
    writing: AtomicBool,
    takes_rewrites: AtomicBool,
    missed: Mutex<Missed>,
    // the bytes [missed] and the writer have to write
    held: AtomicUsize,
    /// The cut of the last [Snapshot] written.
    cut: AtomicI32,
    told: Arc<Told>,
}

impl Disk {
    fn new(store: RecordStore, told: Arc<Told>) -> Arc<Self> {
        let disk = Disk {
            store: Mutex::new(store),
            writing: AtomicBool::new(false),
            takes_rewrites: AtomicBool::new(false),
            missed: Mutex::default(),
            held: AtomicUsize::new(0),
            cut: AtomicI32::new(i32::MIN),
            told,
        };
        disk.with(|_| ());
        Arc::new(disk)
    }

    fn with<T>(&self, f: impl FnOnce(&mut RecordStore) -> T) -> T {
        let mut store = locked(&self.store);
        let r = f(&mut store);
        self.writing.store(store.writing(), Ordering::SeqCst);
        self.takes_rewrites.store(store.takes_rewrites(), Ordering::SeqCst);
        r
    }

    /// Writes [item] after all the file lacks; one refused waits for the next write if it is [kept].
    fn write(&self, item: &Item, kept: bool) -> bool {
        let written = self.with(|s| {
            let written = self.drain(s) && s.append_all(item);
            if !written && kept {
                self.miss(item.clone());
            }
            written
        });
        if !written && kept {
            self.told.tell();
        }
        written
    }

    /// Writes what the file lacks, till the disk refuses: whether it has it all.
    fn drain(&self, s: &mut RecordStore) -> bool {
        // many in one write, on a thread that may be the keyboard's; then one by one, for the room there is
        for most in [DRAINED, 0] {
            loop {
                let mut held = 0;
                let mut items: Vec<Item> = Vec::new();
                for item in &locked(&self.missed).items {
                    if !items.is_empty() && held + size(item) > most {
                        break;
                    }
                    held += size(item);
                    items.push(item.clone());
                }
                if items.is_empty() {
                    return true;
                }
                let n = items.len();
                if !s.append_all(&items.concat()) {
                    if n == 1 {
                        return false;
                    }
                    break;
                }
                locked(&self.missed).items.drain(..n);
                self.held.fetch_sub(held, Ordering::SeqCst);
            }
        }
        false
    }

    fn miss(&self, item: Item) {
        self.held.fetch_add(size(&item), Ordering::SeqCst);
        locked(&self.missed).items.push_back(item);
    }

    // the file has all but [items]
    fn lacks_only(&self, items: VecDeque<Item>) {
        let now = items.iter().map(size).sum::<usize>();
        let mut missed = locked(&self.missed);
        let was = std::mem::replace(&mut missed.items, items);
        missed.lost = 0;
        self.held.fetch_add(now, Ordering::SeqCst);
        self.held.fetch_sub(was.iter().map(size).sum(), Ordering::SeqCst);
    }

    fn lacks(&self) -> Vec<u8> {
        locked(&self.missed).items.iter().flatten().flatten().copied().collect()
    }

    fn lost(&self) -> bool {
        locked(&self.missed).lost > 0
    }

    fn unwritten(&self) -> usize {
        let missed = locked(&self.missed);
        missed.items.iter().map(Vec::len).sum::<usize>() + missed.lost
    }

    /// The whole history as a log's bytes.
    fn history(&self) -> io::Result<Vec<u8>> {
        self.with(|s| {
            let mut log = s.read_whole()?;
            log.append(&mut self.lacks());
            Ok(log)
        })
    }

    /// The history rewritten; what is written, if anything. One that leaves the file's part as it is needs no disk.
    fn rewrite(&self, how: Rewrite, transform: &mut Transform<'_>) -> io::Result<Option<Vec<u8>>> {
        self.with(|s| {
            let lost = self.lost();
            if lost && how != Rewrite::Forgetting {
                return Err(io::Error::other("more was learned than waits for the disk: a rewrite would lose it"));
            }
            let lacks = self.lacks();
            let mut kept = None;
            let written = s.rewrite(&mut |file, out| {
                let mut log = unmarked(file);
                let own = log.len();
                log.extend_from_slice(&lacks);
                if !transform(&log, out) {
                    kept = lost.then(|| (log, lacks.clone()));
                    return false;
                }
                if how == Rewrite::Whole || lacks.is_empty() || !out.starts_with(&log[..own]) {
                    return true;
                }
                let left = out[own..].to_vec();
                kept = Some((std::mem::take(out), left));
                false
            })?;
            let Some((log, left)) = kept else {
                if written.is_some() {
                    self.lacks_only(VecDeque::new());
                }
                return Ok(written);
            };
            let was = locked(&self.missed).items.clone();
            self.lacks_only(items_of(&left, &was));
            self.drain(s);
            Ok(Some(log))
        })
    }
}

/// What a rewrite is for.
#[derive(Clone, Copy, PartialEq)]
enum Rewrite {
    /// What it writes is all in the file after.
    Whole,
    Act,
    /// 清掉最近: what the state alone has may go with it.
    Forgetting,
}

type Transform<'a> = dyn FnMut(&[u8], &mut Vec<u8>) -> bool + 'a;

// [bytes], records with no header, what one act of [was] is left of still one write
fn items_of(bytes: &[u8], was: &VecDeque<Item>) -> VecDeque<Item> {
    let log = [&FORMAT.header()[..], bytes].concat();
    let mut old = was.iter().enumerate().flat_map(|(i, item)| item.iter().map(move |r| (i, r)));
    let (mut items, mut last) = (VecDeque::<Item>::new(), None);
    FORMAT.spans(&log, &mut |from, to| {
        let record = &log[from..to];
        let mut on = old.clone();
        let of = on.find(|(_, r)| *r == record).map(|(i, _)| i);
        if of.is_some() {
            old = on;
        }
        match items.back_mut().filter(|_| of.is_some() && of == last) {
            Some(item) => item.push(record.to_vec()),
            None => items.push_back(vec![record.to_vec()]),
        }
        last = of;
    });
    items
}

// [log] without the mark of one emptied, which a rewrite leaves out
fn unmarked(log: &[u8]) -> Vec<u8> {
    let mut out = log[..RecordFormat::HEADER_SIZE].to_vec();
    FORMAT.spans(log, &mut |from, to| {
        if log[from + 4] as i8 != EMPTIED {
            out.extend_from_slice(&log[from..to]);
        }
    });
    out
}

/// The record an engine has open, of which a backup reads what the file lacks too.
#[derive(Default)]
pub struct Opened(Mutex<Weak<Disk>>);

impl Opened {
    /// The whole history as a log's bytes; None where no record is open.
    pub fn history(&self) -> Option<io::Result<Vec<u8>>> {
        let disk = locked(&self.0).upgrade()?;
        Some(disk.history())
    }
}

/// An item waiting for the writer: one it never wrote, dropped or panicked at, is missed too.
struct Behind {
    disk: Arc<Disk>,
    item: Item,
    size: usize,
}

impl Behind {
    fn new(disk: Arc<Disk>, item: Item) -> Self {
        let size = size(&item);
        disk.held.fetch_add(size, Ordering::SeqCst);
        Behind { disk, item, size }
    }

    fn write(mut self) {
        self.disk.write(&self.item, true);
        self.item = Vec::new();
    }
}

impl Drop for Behind {
    fn drop(&mut self) {
        if !self.item.is_empty() {
            self.disk.miss(std::mem::take(&mut self.item));
            self.disk.told.tell();
        }
        self.disk.held.fetch_sub(self.size, Ordering::SeqCst);
    }
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Who learned a record: typing, which no disk may hold up, or an act, which is told whether it was written.
#[derive(Clone, Copy, PartialEq)]
enum By {
    Typing,
    Act,
}

#[derive(PartialEq)]
enum Put {
    TooLong,
    Refused,
    InMemory,
    OnDisk,
}

/// Hears what each record applied changed that the user model keeps apart.
pub type Listener = Box<dyn FnMut(&Changes) + Send>;
/// Sees the state just before a record changes it: what the last change heard left.
pub type Changing = Box<dyn FnMut(&LearnState) + Send>;
/// Hears each record appended, as written.
pub type Appended = Box<dyn FnMut(&LearnRecord) + Send>;

/// The learning record (`LearnLog`): `learn.log` of learning records, replayed into [state](Self::state) at
/// [open](Self::open), each commit or user act appended as one write and applied as written. Folded in the
/// background from the file's own bytes: what is older than the cut becomes a snapshot, newer stays as written so it
/// can still be cleared. Without a file (no user directory, a test) it learns in memory alone.
pub struct LearnLog {
    file: Option<Arc<dyn LogFile>>,
    clock: Arc<dyn LearnClock>,
    on_error: OnError,
    background: Option<Arc<dyn Executor>>,
    compact_at: u64,
    fold_daily: bool,
    told: Arc<Told>,
    opened: Arc<Opened>,
    writer: Option<Arc<dyn Writer>>,
    open_append: Option<OpenAppend>,
    state: LearnState,
    pub listener: Option<Listener>,
    pub changing: Option<Changing>,
    pub appended: Option<Appended>,
    store: Option<Arc<Disk>>,
    undoable: LinkedMap<i64, Undoable>,
    rewrites: i64,
    refused: usize,
    /// While set, what the disk refuses is not done in memory either: a deletion that would come back.
    pub only_kept: bool,
    /// The words the user added by hand, which the record does not have: a [forget](Self::forget) deletes one.
    pub added: HashSet<Text>,
    kept: KeptStore,
}

/// The state as it was, on its way to the disk in place of a history the file does not have whole. What was typed since
/// is written after it, written or not.
struct Snapshot {
    disk: Arc<Disk>,
    state: LearnState,
    cut: i32,
    /// Of [Missed::lost], those it has and none before it.
    caught: usize,
    on_error: OnError,
    written: bool,
}

impl Snapshot {
    fn write(mut self) {
        let disk = self.disk.clone();
        let written = disk.with(|s| {
            if !disk.drain(s) {
                return Ok(false);
            }
            if s.has_others() {
                return Err(io::Error::other("another engine wrote to the record: what is in memory alone stays so"));
            }
            let mut reader = Reader::new();
            each(&s.read_whole()?, &mut reader, &mut |_, _, _| {});
            let mut out = FORMAT.header().to_vec();
            write_snapshot(&self.state, self.cut, &mut |b| out.extend(b), reader.kinds(), &|_| true);
            Ok(s.replace(out)?.is_some())
        });
        self.written = written.unwrap_or_else(|e| {
            (self.on_error)(e);
            false
        });
    }
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        let mut missed = locked(&self.disk.missed);
        if self.written {
            missed.lost -= self.caught;
            self.disk.cut.store(self.cut, Ordering::SeqCst);
        }
        missed.failed = (!self.written).then_some(self.cut);
        missed.caught -= self.caught;
    }
}

impl LearnLog {
    pub fn new(file: Option<Arc<dyn LogFile>>, clock: Arc<dyn LearnClock>, options: LogOptions) -> Self {
        LearnLog {
            kept: KeptStore::new(file.as_ref().map(|f| f.beside(kept::SUFFIX))),
            file,
            clock,
            on_error: options.on_error,
            background: options.background,
            compact_at: options.compact_at,
            fold_daily: options.fold_daily,
            told: Arc::new(Told { told: AtomicBool::new(false), unkept: Mutex::new(options.unkept) }),
            opened: options.opened,
            writer: options.writer,
            open_append: options.open_append,
            state: LearnState::new(),
            listener: None,
            changing: None,
            appended: None,
            store: None,
            undoable: LinkedMap::new(),
            rewrites: GENERATIONS.fetch_add(1, Ordering::SeqCst) + 1,
            refused: 0,
            only_kept: false,
            added: HashSet::new(),
        }
    }

    pub fn state(&self) -> &LearnState {
        &self.state
    }

    /// Deletes the files beside the record that a clear takes, before it rewrites the record: 0.8.0's stretches waiting
    /// to be learned, and for [all] the words deleted, so a kill between leaves no word to come back. An error if one stays.
    pub fn clear_beside(&mut self, all: bool) -> io::Result<()> {
        self.clear_staged()?;
        if all { self.kept.clear() } else { Ok(()) }
    }

    // nothing reads them now, and they are words typed
    fn clear_staged(&self) -> io::Result<()> {
        self.file.as_ref().map_or(Ok(()), |f| delete_replaced(&*f.beside(".staged")))
    }

    /// Which writing of the record this is: changes on every rewrite and differs from any other log's.
    pub fn rewrites(&self) -> i64 {
        self.rewrites
    }

    /// No commit before is taken back any more, nor a session's kept.
    pub fn rewritten(&mut self) {
        self.undoable.clear();
        self.rewrites = GENERATIONS.fetch_add(1, Ordering::SeqCst) + 1;
    }

    /// Replays the log, then appends; once only. If it does not open, learns in memory this time.
    pub fn open(&mut self) {
        let Some(file) = self.file.clone() else { return };
        // one closed just now may still have this file's last records to write
        if let Err(e) = self.settled() {
            return (self.on_error)(e);
        }
        // one that stays is tried again at the next start
        let _ = self.clear_staged();
        let Some(oldest_tail) = self.open_store(file) else { return };
        if self.fold_daily
            && oldest_tail < clock::cut(&*self.clock)
            && let Some(s) = self.store.as_ref()
        {
            s.with(RecordStore::compact_soon);
        }
        for row in self.kept.lost(&self.state) {
            // too long, kept for this run
            if !self.write(row.clone()) {
                self.state.apply(&row);
            }
        }
        self.keep_beside();
        self.state.take_changes();
    }

    // the file beside the record as the state has it, not while the record lacks any of it: it would say the old firsts
    // were moved where none were
    fn keep_beside(&mut self) {
        if self.on_disk() && self.unwritten() == 0 {
            self.kept.keep(&self.state);
        }
    }

    // the store on [file]: its tail's oldest minute, or None if it did not open (in memory this time)
    fn open_store(&mut self, file: Arc<dyn LogFile>) -> Option<i32> {
        let mut reader = Reader::new();
        let mut in_tail = true;
        let mut oldest_tail = i32::MAX;
        let mut split = Split::new(clock::cut(&*self.clock));
        let clock = self.clock.clone();
        let fold: Arc<Fold> = Arc::new(move |log: &[u8], to: &mut dyn Write| fold(log, clock::cut(&*clock), to));
        let on_error = self.on_error.clone();
        let mut store = match self.open_append.take() {
            Some(open_append) => RecordStore::with_append(
                file,
                FORMAT,
                self.compact_at,
                on_error,
                open_append,
                self.background.clone(),
                Some(fold),
            ),
            None => RecordStore::new(file, FORMAT, self.compact_at, on_error, self.background.clone(), Some(fold)),
        };
        let state = &mut self.state;
        let opened = store.open_only(
            &mut |kind, fields| {
                let record = reader.decode(kind, fields);
                split.see(record.as_ref(), fields.len());
                if let Some(record) = record {
                    state.replay(&record);
                    match record {
                        LearnRecord::Head(_) => in_tail = false,
                        LearnRecord::Cut => in_tail = true,
                        _ => {}
                    }
                    if let Some(m) = record.minute()
                        && in_tail
                        && m < oldest_tail
                    {
                        oldest_tail = m;
                    }
                }
                Ok(())
            },
            // never asked: a store given a fold compacts with it
            Box::new(|_| {}),
            None,
        );
        if let Err(e) = opened {
            (self.on_error)(e);
            // learned in memory this time
            self.state = LearnState::new();
            return None;
        }
        // with nothing to fold, as after a fold that found nothing: a day's import is not decoded again at each open
        store.compact_if_due(split.folds().then_some(split.snapshot));
        let disk = Disk::new(store, self.told.clone());
        *locked(&self.opened.0) = Arc::downgrade(&disk);
        self.store = Some(disk);
        Some(oldest_tail)
    }

    fn stamp(&self, commit: bool) -> clock::Stamp {
        clock::stamp(&*self.clock, &self.state, commit)
    }

    /// Appends and applies a commit of [rows] (and nine-key [takes]), stamped now; one too long for a record drops
    /// its level-3 rows first, then itself. None if not kept.
    pub fn record(&mut self, rows: Vec<Row>, takes: &[Take], continued: &[u16]) -> Option<Commit> {
        self.recorded(rows, takes, continued, None)
    }

    /// [record](Self::record) for a word of a run, taken back with the commit [by] that wrote its last character.
    pub fn record_of_run(&mut self, rows: Vec<Row>, by: Option<i64>) {
        self.recorded(rows, &[], &[], by);
    }

    fn deleted(&self, row: &Row) -> bool {
        let text = &row.words.text;
        row.origin == Row::NONE
            && code_point_count(text) > 1
            && self.state.buried.contains(text)
            && !self.state.mine.contains_key(text)
    }

    fn recorded(&mut self, mut rows: Vec<Row>, takes: &[Take], continued: &[u16], by: Option<i64>) -> Option<Commit> {
        // a word the user deleted, made of its parts by hand, is not learned back
        rows.retain(|r| !self.deleted(r));
        if rows.is_empty() {
            return None;
        }
        let stamp = self.stamp(true);
        let n = rows.len();
        let mut record = LearnRecord::Commit(Commit {
            seq: self.state.next_seq,
            minute: stamp.minute,
            day: stamp.day,
            local_day: stamp.local_day,
            flags: 0,
            rows,
            takes: takes.iter().take(MAX_TAKES).cloned().collect(),
            continued: continued.to_vec(),
        });
        let mut bytes = encoded(&record);
        if bytes.is_none()
            && let LearnRecord::Commit(c) = &mut record
        {
            c.rows.retain(|r| r.flags & (Row::PICK | Row::WHOLE) != 0);
            bytes = encoded(&record);
        }
        let Some(bytes) = bytes else {
            (self.on_error)(io::Error::other(format!("a commit of {n} rows is too long to keep")));
            return None;
        };
        let LearnRecord::Commit(commit) = &record else { unreachable!("made a commit above") };
        let (seq, new_day) = (commit.seq, self.new_day(commit.local_day));
        let commit = commit.clone();
        self.append(vec![bytes], By::Typing);
        self.changing();
        let befores = self.state.apply(&record);
        if let Some(a) = self.appended.as_mut() {
            a(&record);
        }
        self.changed();
        self.remember(seq, record, befores, new_day, by);
        Some(commit)
    }

    fn new_day(&self, local_day: i32) -> bool {
        self.state.local_day != i32::MIN && local_day > self.state.local_day
    }

    // one of the last few to take back; the first commit of a calendar day lets yesterday's records be folded
    fn remember(&mut self, seq: i64, commit: LearnRecord, befores: Vec<Before>, new_day: bool, by: Option<i64>) {
        let lost = self.store.as_ref().is_some_and(|d| locked(&d.missed).left_out);
        let made = Undoable { commit, befores, lost, of_run: Vec::new() };
        match by.filter(|by| self.undoable.contains_key(by)) {
            Some(by) => self.undoable.entry_or(by, || unreachable!()).of_run.push(made),
            None => drop(self.undoable.insert(seq, made)),
        }
        while self.undoable.len() > UNDOABLE {
            let first = *self.undoable.keys().next().unwrap();
            self.undoable.remove(&first);
        }
        if new_day
            && self.fold_daily
            && let Some(s) = self.store.clone()
        {
            self.in_turn(move || s.with(RecordStore::compact_soon));
        }
    }

    // [work] after what waits to be written, on the writer's thread; here without one
    fn in_turn(&self, work: impl FnOnce() + Send + 'static) {
        match &self.writer {
            Some(w) => {
                if let Err(refused) = w.execute(Box::new(work)) {
                    refused();
                }
            }
            None => work(),
        }
    }

    /// If one of the last few; whether it was.
    pub fn undo(&mut self, seq: i64) -> bool {
        self.changing();
        let undone = self.undo_quietly(seq);
        self.changed();
        undone
    }

    fn undo_quietly(&mut self, seq: i64) -> bool {
        let of = |u: &Undoable| (u.commit.clone(), u.befores.clone(), u.lost);
        while let Some(u) = self.undoable.get(&seq) {
            let Some(last) = u.of_run.last().map(of) else { break };
            if !self.undone(last) {
                return false;
            }
            self.undoable.entry_or(seq, || unreachable!()).of_run.pop();
        }
        let Some(own) = self.undoable.get(&seq).map(of) else { return false };
        // taken off the list once written: an Undo too long for a record says so, not silently nothing
        if !self.undone(own) {
            return false;
        }
        self.undoable.remove(&seq);
        true
    }

    fn undone(&mut self, (commit, befores, lost): (LearnRecord, Vec<Before>, bool)) -> bool {
        let seq = match &commit {
            LearnRecord::Commit(c) => c.seq,
            LearnRecord::EnCommit(c) => c.seq,
            _ => unreachable!("a commit"),
        };
        let stamp = self.stamp(false);
        let undo = LearnRecord::Undo {
            undone_seq: seq,
            minute: stamp.minute,
            day: stamp.day,
            local_day: self.state.local_day,
            undone: Box::new(commit),
            befores,
        };
        match self.store.as_ref().filter(|_| lost) {
            // in the file it would take an older use for this one
            Some(disk) => {
                locked(&disk.missed).lost += 1;
                self.apply(&undo, false);
                true
            }
            None => !matches!(self.put_told(undo, By::Typing, false), Put::TooLong | Put::Refused),
        }
    }

    /// [undo](Self::undo) for a commit deleted right after writing: only one in the tail (the last hour or the same
    /// calendar day).
    pub fn undo_recent(&mut self, seq: i64, commit: Option<&LearnRecord>) -> bool {
        self.changing();
        let undone = self.undo_recent_quietly(seq, commit);
        self.changed();
        undone
    }

    /// [undo_recent](Self::undo_recent) of each of [commits] in turn, the listener told once: [undone] told whether
    /// each was as it is, so a panic on the way leaves those before it told.
    pub fn undo_all(&mut self, commits: &[Commit], undone: &mut dyn FnMut(bool)) {
        self.changing();
        for c in commits {
            undone(self.undo_recent_quietly(c.seq, Some(&LearnRecord::Commit(c.clone()))));
        }
        self.changed();
    }

    fn undo_recent_quietly(&mut self, seq: i64, commit: Option<&LearnRecord>) -> bool {
        let c = self.undoable.get(&seq).map(|u| &u.commit);
        // the commit kept, not another with its seq: a rolled-back record reissues seqs
        if commit.is_some() && c != commit {
            return false;
        }
        let (minute, local_day) = match c {
            Some(LearnRecord::Commit(c)) => (c.minute, c.local_day),
            Some(LearnRecord::EnCommit(c)) => (c.minute, c.local_day),
            _ => return false,
        };
        let now = self.stamp(false).minute;
        if now.wrapping_sub(minute) > TAIL_MINUTES && local_day != clock::local_day(&*self.clock, now) {
            return false;
        }
        self.undo_quietly(seq)
    }

    /// Pins [text] first under [code], or unpins it.
    pub fn pin(&mut self, code: &Code, text: &[u16], reading: &[u16], on: bool) {
        let stamp = self.stamp(false);
        let mut records = Vec::new();
        // another pin there is unpinned first in its own record, so an act's undo (the opposites) pins it again
        let was = self.state.pins.get(code).filter(|w| on && (w.text != text || w.reading != reading)).cloned();
        if let Some(w) = was {
            records.push(LearnRecord::Pin {
                minute: stamp.minute,
                day: stamp.day,
                code: code.clone(),
                text: w.text,
                reading: w.reading,
                on: false,
            });
        }
        // a pin of a demoted word ends the demotion the same way, so the act's undo demotes it again
        if on {
            let words = Words::of(text.to_vec(), reading.to_vec());
            let lifted: Vec<Words> = self
                .state
                .demoted
                .get(code)
                .map(|set| set.iter().filter(|w| habit_ranker::matches(&words, w)).cloned().collect())
                .unwrap_or_default();
            for w in lifted {
                records.push(LearnRecord::Demote {
                    minute: stamp.minute,
                    day: stamp.day,
                    code: code.clone(),
                    text: w.text,
                    reading: w.reading,
                    on: false,
                });
            }
        }
        records.push(LearnRecord::Pin {
            minute: stamp.minute,
            day: stamp.day,
            code: code.clone(),
            text: text.to_vec(),
            reading: reading.to_vec(),
            on,
        });
        self.write_all(records);
    }

    /// 往后排 [text] under [code], or puts it back.
    pub fn demote(&mut self, code: &Code, text: &[u16], reading: &[u16], on: bool) {
        let stamp = self.stamp(false);
        self.write(LearnRecord::Demote {
            minute: stamp.minute,
            day: stamp.day,
            code: code.clone(),
            text: text.to_vec(),
            reading: reading.to_vec(),
            on,
        });
    }

    /// Takes in [rows] the log lacks, stamped now: an export's words, a table's saved phrases. Whether all reached
    /// the disk.
    pub fn absorb(&mut self, rows: &[LearnRecord]) -> bool {
        self.absorb_most(rows) == rows.len()
    }

    /// [absorb](Self::absorb): how many it took, none after the first the disk refuses: a list waiting for the disk would
    /// keep what is typed after it off the disk too.
    pub fn absorb_most(&mut self, rows: &[LearnRecord]) -> usize {
        if rows.is_empty() {
            return 0;
        }
        let minute = self.stamp(false).minute;
        let kept = std::mem::replace(&mut self.only_kept, true);
        let mut taken = 0;
        // the listener told once, as imports: each chunk recounts, and a copy of the state per chunk ran out of memory
        self.changing();
        for chunk in rows.chunks(ABSORBED_ROWS) {
            let done = self.absorbed(minute, chunk);
            taken += done.unwrap_or_else(|n| n);
            if done.is_err() {
                break;
            }
        }
        self.changed();
        self.only_kept = kept;
        taken
    }

    // how many it took, an error once the disk refuses. Long rows can push a record past 64 KB: halved till they fit,
    // not dropped whole
    fn absorbed(&mut self, minute: i32, rows: &[LearnRecord]) -> Result<usize, usize> {
        let record = LearnRecord::Absorbed { minute, added: rows.to_vec(), removed: Vec::new(), remembered: false };
        // a row too long for any record is reported once, by writing it alone
        if rows.len() == 1 || encoded(&record).is_some() {
            return match self.put_quietly(record) {
                Put::Refused => Err(0),
                Put::TooLong => Ok(0),
                Put::InMemory | Put::OnDisk => Ok(rows.len()),
            };
        }
        let half = rows.len() / 2;
        let first = self.absorbed(minute, &rows[..half])?;
        self.absorbed(minute, &rows[half..]).map(|n| first + n).map_err(|n| first + n)
    }

    /// [text] read [reading] the user's word from now, as a pick of it; nothing if it is already.
    pub fn make_mine(&mut self, text: &[u16], reading: &[u16]) {
        let seq = self.state.next_seq;
        self.made_mine(text, reading, seq);
    }

    // made the user's by commit [seq]: whether it is now
    fn made_mine(&mut self, text: &[u16], reading: &[u16], seq: i64) -> bool {
        if self.state.mine.contains_key(text) {
            return false;
        }
        let stamp = self.stamp(false);
        let value = Mine {
            reading: reading.to_vec(),
            how: Mine::FORMED,
            since: stamp.day,
            since_seq: seq,
            last_used_day: stamp.day,
            last_used_local_day: stamp.local_day,
            last_by: seq,
        };
        self.typed(LearnRecord::Absorbed {
            minute: stamp.minute,
            added: vec![LearnRecord::MineRow { text: text.to_vec(), value }],
            removed: Vec::new(),
            remembered: true,
        });
        self.state.mine.contains_key(text)
    }

    /// [make_mine](Self::make_mine) for a word of a run, taken back with the commit [by] that wrote its last character.
    pub fn make_mine_of_run(&mut self, text: &[u16], reading: &[u16], by: Option<i64>) {
        let Some(seq) = by.filter(|by| self.undoable.contains_key(by)) else {
            return self.make_mine(text, reading);
        };
        if self.made_mine(text, reading, seq) {
            let u = self.undoable.entry_or(seq, || unreachable!());
            u.befores.push(Before::OfMine { text: text.to_vec(), value: None });
        }
    }

    /// [word] typed a character at a time in 笔画, gone with the commit [by] that wrote its last one.
    pub fn run_typed(&mut self, word: Text, by: Option<i64>) {
        let seq = by.filter(|by| self.undoable.contains_key(by)).unwrap_or(0);
        let stamp = self.stamp(false);
        self.typed(LearnRecord::RunTyped { seq, minute: stamp.minute, day: stamp.day, words: vec![word] });
    }

    /// A word [im]'s table remembers under [code], from today.
    pub fn remember_table_word(&mut self, im: &[u16], code: &[u16], text: &[u16]) {
        let stamp = self.stamp(false);
        let row =
            LearnRecord::TableWordRow { im: im.to_vec(), code: code.to_vec(), text: text.to_vec(), since: stamp.day };
        self.typed(LearnRecord::Absorbed {
            minute: stamp.minute,
            added: vec![row],
            removed: Vec::new(),
            remembered: true,
        });
    }

    /// 不再联想: turns [text] off as a prediction after [prev], or on again.
    pub fn no_predict(&mut self, prev: &[u16], text: &[u16], on: bool) {
        let minute = self.stamp(false).minute;
        self.write(LearnRecord::NoPredict { minute, prev: prev.to_vec(), text: text.to_vec(), on });
    }

    /// What is learned of [text]: a word of the user's deleted, never learned back with no pick of it; any other
    /// (the dictionary's, one only recalled) has its uses and order alone gone and is learned again as it is typed, its pins kept.
    pub fn forget(&mut self, text: &[u16]) {
        let theirs = self.state.mine.contains_key(text)
            || self.added.contains(text)
            || !self.state.imports.places_of(text).is_empty();
        self.forget_as(text, theirs);
    }

    /// [forget](Self::forget) of a word taken off the user's own list, whatever the record has of it.
    pub fn delete(&mut self, text: &[u16]) {
        self.forget_as(text, true);
    }

    /// [delete](Self::delete) of each of [texts], the listener told and the file beside the record written once.
    pub fn delete_all(&mut self, texts: &[Text]) {
        let stamp = self.stamp(false);
        let older: HashSet<Text> = self.state.table_words.keys().map(|k| k.2.clone()).collect();
        let mut records = Vec::new();
        for text in texts {
            let (minute, day) = (stamp.minute, stamp.day);
            let older = older.contains(text);
            records.extend(self.pins_of(text, minute, day));
            records.push(LearnRecord::Forget { minute, day, text: text.clone(), older, buries: true });
        }
        self.write_all(records);
        self.keep_beside();
    }

    // [text] unpinned under every code: a pin shows a word deleted all the same
    fn pins_of(&self, text: &[u16], minute: i32, day: i32) -> Vec<LearnRecord> {
        let pins = self.state.pins.iter().filter(|(_, w)| w.text == text);
        pins.map(|(code, w)| LearnRecord::Pin {
            minute,
            day,
            code: code.clone(),
            text: w.text.clone(),
            reading: w.reading.clone(),
            on: false,
        })
        .collect()
    }

    fn forget_as(&mut self, text: &[u16], theirs: bool) {
        let stamp = self.stamp(false);
        // a word some table still keeps the old way goes from there too
        let older = self.state.table_words.keys().any(|k| k.2 == text);
        let buries = theirs || older;
        let mut records = if buries { self.pins_of(text, stamp.minute, stamp.day) } else { Vec::new() };
        records.push(LearnRecord::Forget { minute: stamp.minute, day: stamp.day, text: text.to_vec(), older, buries });
        self.write_all(records);
        self.keep_beside();
    }

    /// Forgets only the whole phrase [text]'s count.
    pub fn forget_phrase(&mut self, text: &[u16]) {
        let minute = self.stamp(false).minute;
        self.write(LearnRecord::PhraseForget { minute, text: text.to_vec() });
    }

    /// Appends and applies an English [word] committed after [prev], [typed] as keyed, stamped now: it makes a
    /// typing day and [undo](Self::undo) can take it back. None if too long to keep.
    pub fn record_english(&mut self, prev: &[u16], word: &[u16], typed: &[u16], how: i32) -> Option<EnCommit> {
        let stamp = self.stamp(true);
        let commit = EnCommit {
            seq: self.state.next_seq,
            minute: stamp.minute,
            day: stamp.day,
            local_day: stamp.local_day,
            flags: 0,
            prev: prev.to_vec(),
            word: word.to_vec(),
            typed: typed.to_vec(),
            how,
        };
        let new_day = self.new_day(commit.local_day);
        if !self.typed(LearnRecord::EnCommit(commit.clone())) {
            return None;
        }
        self.remember(commit.seq, LearnRecord::EnCommit(commit.clone()), Vec::new(), new_day, None);
        Some(commit)
    }

    /// Adds the English [word] by hand, or takes that back.
    pub fn add_english(&mut self, word: &[u16], on: bool) {
        let minute = self.stamp(false).minute;
        self.write(LearnRecord::EnAdd { minute, word: word.to_vec(), on });
    }

    /// Lets the English [word] be corrected again, keeping its uses and pairs.
    pub fn correct_english(&mut self, word: &[u16]) {
        let minute = self.stamp(false).minute;
        self.write(LearnRecord::EnCorrect { minute, word: word.to_vec() });
    }

    /// Forgets the English [word]: uses, pairs, whether it was added or never corrected, and its pins in pinyin,
    /// which would show it on.
    pub fn forget_english(&mut self, word: &[u16]) {
        let stamp = self.stamp(false);
        let minute = stamp.minute;
        let mut records = self.pins_of(word, minute, stamp.day);
        records.push(LearnRecord::EnForget { minute, word: word.to_vec() });
        self.write_all(records);
    }

    /// Writes an import's [records], each applied as written, the listener told once at the end. One too long to
    /// keep is left out and reported. False where the disk refused them, nothing of them done: they do not wait, for
    /// what is typed would wait behind so many.
    pub fn imports(&mut self, records: Vec<LearnRecord>) -> bool {
        assert!(
            records.iter().all(|r| matches!(
                r,
                LearnRecord::ImportBatch { .. } | LearnRecord::Imported { .. } | LearnRecord::ImportUndo { .. }
            )),
            "not an import's"
        );
        let only_kept = std::mem::replace(&mut self.only_kept, true);
        let done = self.write_all(records);
        self.only_kept = only_kept;
        // a word deleted before is no longer one
        self.keep_beside();
        done
    }

    /// 0.7.3's table firsts moved by [order], once per record.
    pub fn move_firsts(&mut self, order: &OldOrder) {
        if self.state.firsts_moved {
            return;
        }
        let (tables, kept) = order.clone();
        self.event(|minute, _| LearnRecord::FirstsMoved { minute, tables, kept });
        self.keep_beside();
    }

    /// 0.7.3's table words with a reading [reading_of] gives made the user's, once each.
    pub fn convert_table_words(
        &mut self,
        codes: &dyn Fn(&super::state::TableWordKey) -> bool,
        reading_of: &dyn Fn(&[u16]) -> Option<Text>,
    ) {
        if self.state.table_words.is_empty() {
            return;
        }
        let minute = self.stamp(false).minute;
        let records = super::converted::table_words_converted(&self.state, minute, codes, reading_of);
        if records.is_empty() {
            return;
        }
        let kept = std::mem::replace(&mut self.only_kept, true);
        self.changing();
        for r in records {
            // as [absorb_most](Self::absorb_most): the rest at the next start
            if self.put_quietly(r) == Put::Refused {
                break;
            }
        }
        self.changed();
        self.only_kept = kept;
    }

    /// Appends and applies the record [make] builds for the current minute and typing day, for events no method
    /// here writes (a block under a table's code, its 忘掉). Whether kept.
    pub fn event(&mut self, make: impl FnOnce(i32, i32) -> LearnRecord) -> bool {
        let stamp = self.stamp(false);
        let record = make(stamp.minute, stamp.day);
        self.write(record)
    }

    /// [event](Self::event) of several records: the file has them all or none.
    pub fn events(&mut self, make: impl FnOnce(i32, i32) -> Vec<LearnRecord>) {
        let stamp = self.stamp(false);
        self.write_all(make(stamp.minute, stamp.day));
    }

    fn typed(&mut self, record: LearnRecord) -> bool {
        !matches!(self.put_told(record, By::Typing, true), Put::TooLong | Put::Refused)
    }

    /// Waits for what typing left to write, up to [timeout]: whether the disk answered for all of it.
    pub fn settle(&self, timeout: Duration) -> bool {
        self.writer.as_ref().is_none_or(|w| w.settle(timeout))
    }

    pub(crate) fn settled(&self) -> io::Result<()> {
        if self.settle(SETTLE) { Ok(()) } else { Err(unanswered()) }
    }

    // the open file once nothing waits to be written to it
    fn at_rest(&self) -> io::Result<Option<&Disk>> {
        if self.store.is_some() {
            self.settled()?;
        }
        Ok(self.store.as_deref())
    }

    // whether [item] was written, or goes to the writer in its turn; what the disk refuses waits, but for [only_kept]
    fn append(&self, item: Item, by: By) -> bool {
        let kept = !self.only_kept;
        let Some(disk) = &self.store else {
            if kept {
                self.told.tell();
            }
            return false;
        };
        if by == By::Typing && kept {
            if !self.has_room(disk, &item) {
                return false;
            }
            if self.writer.is_some() {
                self.append_behind(disk, item);
                return true;
            }
        }
        if let Err(e) = self.settled() {
            (self.on_error)(e);
            if kept {
                self.append_behind(disk, item);
                self.told.tell();
            }
            return false;
        }
        disk.write(&item, kept)
    }

    fn append_behind(&self, disk: &Arc<Disk>, item: Item) {
        let behind = Behind::new(disk.clone(), item);
        self.in_turn(move || behind.write());
    }

    fn has_room(&self, disk: &Disk, item: &Item) -> bool {
        let held = disk.held.load(Ordering::SeqCst);
        let mut missed = locked(&disk.missed);
        missed.left_out = held > 0 && held + size(item) > MAX_HELD;
        if !missed.left_out {
            return true;
        }
        if missed.lost == 0 {
            (self.on_error)(io::Error::other("the disk is too far behind what is learned: in memory alone"));
        }
        missed.lost += item.len();
        drop(missed);
        self.told.tell();
        self.drain_behind();
        false
    }

    fn drain_behind(&self) {
        let Some(disk) = self.store.clone() else { return };
        if self.unwritten() > 0 && self.settle(Duration::ZERO) {
            self.in_turn(move || {
                disk.with(|s| disk.drain(s));
            });
        }
    }

    /// Tries what the disk refused again, as a field starts.
    pub fn retry(&self) {
        self.drain_behind();
    }

    /// Where the state alone has what was typed past [MAX_HELD], sends the writer the whole of it as a [Snapshot], once
    /// no more is typed for now: here only the copy is made. Not soon after one was not written.
    pub fn catch_up(&mut self) {
        let failed = self.store.as_ref().and_then(|d| locked(&d.missed).failed);
        if failed.is_none_or(|at| self.stamp(false).minute.abs_diff(at) >= CATCH_UP_AGAIN) {
            self.catch_up_behind(false);
        }
    }

    // as after a restore, no commit before is taken back, and a clear of a span starts here at the earliest; the [last]
    // is made though one is on its way, for what was typed since
    fn catch_up_behind(&mut self, last: bool) {
        let Some(disk) = self.store.clone() else { return };
        let caught = {
            let mut missed = locked(&disk.missed);
            let caught = missed.lost - missed.caught;
            if caught == 0 || missed.caught > 0 && !last {
                return;
            }
            missed.caught = missed.lost;
            caught
        };
        self.rewritten();
        let (cut, on_error) = (self.stamp(false).minute, self.on_error.clone());
        let snapshot = Snapshot { disk, state: self.state.clone(), cut, caught, on_error, written: false };
        self.in_turn(move || snapshot.write());
    }

    fn lost(&self) -> bool {
        self.store.as_ref().is_some_and(|d| d.lost())
    }

    /// The minute the record is folded to: no clear of a span reaches before it.
    pub(super) fn cut(&self) -> i32 {
        self.store.as_ref().map_or(i32::MIN, |d| d.cut.load(Ordering::SeqCst)).max(self.state.cut)
    }

    fn write(&mut self, record: LearnRecord) -> bool {
        !matches!(self.put(record), Put::TooLong | Put::Refused)
    }

    // [records] of one act written at once, applied and told after: the file has them all or none. One too long to keep
    // is left out and reported. Whether done.
    fn write_all(&mut self, records: Vec<LearnRecord>) -> bool {
        let mut kept = Vec::with_capacity(records.len());
        let mut bytes = Vec::with_capacity(records.len());
        for record in records {
            let Some(b) = encoded(&record) else {
                (self.on_error)(too_long(&record));
                continue;
            };
            kept.push(record);
            bytes.push(b);
        }
        // one write for all: a write per word took over a second for 100 000 words
        let written = bytes.is_empty() || self.append(bytes, By::Act);
        if self.refuses(written) {
            return false;
        }
        self.changing();
        for record in &kept {
            self.state.apply(record);
            if let Some(a) = self.appended.as_mut() {
                a(record);
            }
        }
        self.changed();
        true
    }

    // [record] applied unless too long to keep; on disk or in the state alone
    fn put(&mut self, record: LearnRecord) -> Put {
        self.put_told(record, By::Act, true)
    }

    // [put] inside a changing()/changed() the caller makes around several records
    fn put_quietly(&mut self, record: LearnRecord) -> Put {
        self.put_told(record, By::Act, false)
    }

    fn put_told(&mut self, record: LearnRecord, by: By, tell: bool) -> Put {
        let Some(bytes) = encoded(&record) else {
            (self.on_error)(too_long(&record));
            return Put::TooLong;
        };
        let kept = self.append(vec![bytes], by);
        if self.refuses(kept) {
            return Put::Refused;
        }
        self.apply(&record, tell);
        if kept { Put::OnDisk } else { Put::InMemory }
    }

    fn apply(&mut self, record: &LearnRecord, tell: bool) {
        if tell {
            self.changing();
        }
        self.state.replay(record);
        if let Some(a) = self.appended.as_mut() {
            a(record);
        }
        if tell {
            self.changed();
        }
    }

    /// Records of the open file's history it lacks.
    pub fn unwritten(&self) -> usize {
        self.store.as_ref().map_or(0, |d| d.unwritten())
    }

    /// Changes the disk did not take, so far.
    pub fn refused(&self) -> usize {
        self.refused
    }

    // whether a change [written] or not is left undone
    fn refuses(&mut self, written: bool) -> bool {
        // in memory by design: nothing to come back
        if written || self.file.is_none() {
            return false;
        }
        self.refused += 1;
        self.only_kept
    }

    /// Rewrites the whole log, what the disk refused of it too, with [transform]; the state becomes what the written
    /// bytes replay to, the listener told what that changed, and no earlier commit may be taken back. False if
    /// nothing was written; an error if the disk failed, the file stopped taking writes, or more was learned than
    /// waits for the disk.
    pub fn rewrite(&mut self, transform: &mut dyn FnMut(&[u8], &mut Vec<u8>) -> bool) -> io::Result<bool> {
        self.rewrite_for(Rewrite::Act, transform)
    }

    /// [rewrite](Self::rewrite), all of it in the file after.
    pub fn rewrite_whole(&mut self, transform: &mut dyn FnMut(&[u8], &mut Vec<u8>) -> bool) -> io::Result<bool> {
        self.rewrite_for(Rewrite::Whole, transform)
    }

    /// [rewrite](Self::rewrite) for what may take with it what the state alone has.
    pub fn rewrite_forgetting(&mut self, transform: &mut dyn FnMut(&[u8], &mut Vec<u8>) -> bool) -> io::Result<bool> {
        self.rewrite_for(Rewrite::Forgetting, transform)
    }

    /// Fails as [rewrite](Self::rewrite) would for a file that stopped taking writes, before anything is read or
    /// written. Nothing for an in-memory or unopened log.
    pub fn check_rewrites(&mut self) -> io::Result<()> {
        self.at_rest()?.map_or(Ok(()), |d| d.with(RecordStore::check_rewrites))
    }

    /// Fails for a file that stopped taking writes, as [replace](Self::replace) would.
    pub fn check_open(&mut self) -> io::Result<()> {
        self.at_rest()?.map_or(Ok(()), |d| d.with(RecordStore::check_open))
    }

    /// As [rewrite](Self::rewrite) with [written], header first, made of the state alone: a damaged file is no matter.
    pub fn replace(&mut self, written: Vec<u8>) -> io::Result<bool> {
        if self.store.is_none() && self.file.is_some() {
            return Ok(false);
        }
        let bytes = match self.at_rest() {
            Ok(Some(d)) => d.with(|s| {
                let bytes = s.replace(written)?;
                if bytes.is_some() {
                    d.lacks_only(VecDeque::new());
                }
                Ok(bytes)
            }),
            Ok(None) => Ok(Some(written)),
            Err(e) => Err(e),
        };
        let Ok(Some(bytes)) = bytes else {
            // still the record before, with what [clear_beside](Self::clear_beside) took
            self.keep_beside();
            return bytes.map(|_| false);
        };
        self.rewritten();
        self.read(&bytes);
        self.keep_beside();
        Ok(true)
    }

    fn rewrite_for(&mut self, how: Rewrite, transform: &mut Transform<'_>) -> io::Result<bool> {
        // a record that did not open learns in memory, where a rewrite would not last: not done
        if self.store.is_none() && self.file.is_some() {
            return Ok(false);
        }
        if how != Rewrite::Forgetting {
            // one on its way first
            if self.lost() && self.settle(SETTLE) {
                self.catch_up_behind(false);
            }
        }
        let bytes = match self.at_rest()? {
            Some(d) => d.rewrite(how, transform)?,
            None => self.in_memory(transform),
        };
        let Some(bytes) = bytes else { return Ok(false) };
        // written: what was read of it before is gone, whatever rereading does
        self.rewritten();
        self.read(&bytes);
        self.keep_beside();
        Ok(true)
    }

    /// Takes the import [batch], taken back, out of the file too: till a fold each start would hold its words again.
    /// Its undo ends. False if it was left as it is, which loses nothing.
    pub fn purge_import(&mut self, batch: i32) -> bool {
        if let Err(e) = self.settled() {
            (self.on_error)(e);
            return false;
        }
        if !self.saving() {
            return false;
        }
        self.rewrite(&mut |log, to| log_rewrites::without_import(log, batch, to)).unwrap_or_else(|e| {
            (self.on_error)(e);
            false
        })
    }

    // the state made what [bytes] replay to, the listener told what that changed of the user's words
    fn read(&mut self, bytes: &[u8]) {
        let mut now = replay(bytes);
        // replaying is no change of the user's: [Changes::between] reports that
        now.take_changes();
        self.changing();
        let mut was = std::mem::replace(&mut self.state, now);
        // imported words keep their places, so a model over them and a typing session go on
        self.state.keep_imports_of(&mut was, true);
        if let Some(l) = self.listener.as_mut() {
            l(&Changes::between(&was, &self.state));
        }
    }

    /// False for a file that did not open: the state is not what it holds.
    pub fn read_whole(&self) -> bool {
        self.store.is_some() || self.file.is_none()
    }

    /// Whether writes last: a file, opened.
    pub fn on_disk(&self) -> bool {
        self.store.is_some()
    }

    /// Whether learning reaches disk now: [on_disk](Self::on_disk), with writes not stopped by a failure, as last
    /// known while one is under way.
    pub fn saving(&self) -> bool {
        self.store.as_ref().is_some_and(|d| d.writing.load(Ordering::SeqCst) && !d.lost())
    }

    /// False once the file stopped taking writes or was found damaged this run, and for one that did not open; true
    /// for an in-memory log.
    pub fn takes_rewrites(&self) -> bool {
        match &self.store {
            Some(d) => d.takes_rewrites.load(Ordering::SeqCst),
            None => self.file.is_none(),
        }
    }

    // in memory (no user directory yet): the log the state would fold to, rewritten as a disk one would be
    fn in_memory(&self, transform: &mut dyn FnMut(&[u8], &mut Vec<u8>) -> bool) -> Option<Vec<u8>> {
        let mut log = FORMAT.header();
        write_snapshot(&self.state, clock::cut(&*self.clock), &mut |b| log.extend(b), &HashMap::new(), &|_| true);
        let mut written = Vec::new();
        transform(&log, &mut written).then_some(written)
    }

    fn changing(&mut self) {
        if let Some(c) = self.changing.as_mut() {
            c(&self.state);
        }
    }

    fn changed(&mut self) {
        let changes = self.state.take_changes();
        if !changes.is_empty()
            && let Some(l) = self.listener.as_mut()
        {
            l(&changes);
        }
    }

    /// Folds now, as the background would: for tests.
    pub fn fold(&mut self) {
        if let Ok(Some(d)) = self.at_rest() {
            d.with(RecordStore::compact);
        }
    }

    /// Closed here, or, while something is still to be written, on the writer's thread after it: its owner waits for
    /// that.
    pub fn close(&mut self) {
        self.catch_up_behind(true);
        let Some(d) = self.store.take() else { return };
        let rests = self.settle(Duration::ZERO) && d.unwritten() == 0;
        let work = move || {
            d.with(|s| {
                d.drain(s);
                s.close();
            })
        };
        if rests { work() } else { self.in_turn(work) }
    }
}

/// Of an act that needs the file while the disk has not answered for what came before it.
pub fn unanswered() -> io::Error {
    io::Error::other("the disk has not taken what was learned before")
}

// None for a record too long to keep or unwritable (a field past 64 KB as UTF-8): reported by the caller once
fn encoded(record: &LearnRecord) -> Option<Vec<u8>> {
    try_encode(record).filter(|r| r.len() <= 4 + RecordFormat::MAX_RECORD + 4)
}

// its kind alone: an error goes to a log users send
fn too_long(record: &LearnRecord) -> io::Error {
    let all = format!("{record:?}");
    let kind = all.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default();
    io::Error::other(format!("a record too long to keep: {kind}, {} long", all.len()))
}

/// [state] as a snapshot cut at [cut], each record handed to [write]; only those it [keeps].
pub fn write_snapshot(
    state: &LearnState,
    cut: i32,
    write: &mut dyn FnMut(Vec<u8>),
    kinds: &HashMap<i32, Text>,
    keeps: &dyn Fn(&LearnRecord) -> bool,
) {
    let mut writer = SnapshotWriter::new(write, kinds);
    state.each_row(cut, &mut |r| {
        if keeps(&r) {
            writer.write(&r);
        }
    });
}

/// The state log [bytes] (header and records) replay to: what a start reads.
pub fn replay(bytes: &[u8]) -> LearnState {
    let mut state = LearnState::new();
    let mut reader = Reader::new();
    FORMAT.read(bytes, &mut |_| {}, None, &mut |kind, fields| {
        if kind != EMPTIED
            && let Some(r) = reader.decode(kind, fields)
        {
            state.replay(&r);
        }
        Ok(())
    });
    state
}

fn is_import(r: &LearnRecord) -> bool {
    matches!(r, LearnRecord::ImportBatch { .. } | LearnRecord::Imported { .. } | LearnRecord::ImportUndo { .. })
}

/// Where a log's records (all but emptied ones, in order) are folded at [cut](Self::cut): after the last tail record
/// older than it. One with no minute goes with those before it, but an import's is as old as the record before it: a
/// tail of imports alone folds with no commit after it.
struct Split {
    cut: i32,
    before: i32,
    seen: usize,
    at: u64,
    /// The first record after the snapshot's Cut.
    tail: usize,
    /// The bytes up to there, 0 for no snapshot.
    snapshot: u64,
    /// How many records are folded, if any of the tail's are.
    until: usize,
}

impl Split {
    fn new(cut: i32) -> Self {
        Split { cut, before: i32::MIN, seen: 0, at: RecordFormat::HEADER_SIZE as u64, tail: 0, snapshot: 0, until: 0 }
    }

    /// The next record, None for one that gives none, and its fields' length.
    fn see(&mut self, record: Option<&LearnRecord>, fields: usize) {
        self.seen += 1;
        // its length, type and CRC
        self.at += 4 + 1 + fields as u64 + 4;
        let own = record.and_then(LearnRecord::minute);
        let minute = own.unwrap_or(if record.is_some_and(is_import) { self.before } else { i32::MAX });
        self.before = own.unwrap_or(self.before);
        if minute < self.cut {
            self.until = self.seen;
        }
        if self.tail == 0 && matches!(record, Some(LearnRecord::Cut)) {
            self.tail = self.seen;
            self.snapshot = self.at;
        }
    }

    fn folds(&self) -> bool {
        self.until > self.tail
    }
}

/// Folds [log] (header and records) at [cut]: the snapshot and the records up to the last one older than the cut,
/// replayed, become a snapshot; later records stay as written. False, nothing written, if no tail record is older
/// than the cut. Decoded twice, a record at a time: all of them at once were several times the log's size.
pub fn fold(log: &[u8], cut: i32, to: &mut dyn Write) -> io::Result<bool> {
    let mut split = Split::new(cut);
    let mut reader = Reader::new();
    // where the records folded end, and all of them
    let (mut folded, mut end) = (RecordFormat::HEADER_SIZE, RecordFormat::HEADER_SIZE);
    each(log, &mut reader, &mut |r, start, to| {
        split.see(r.as_ref(), to - start - 9);
        if split.until == split.seen {
            folded = to;
        }
        end = to;
    });
    if !split.folds() {
        return Ok(false);
    }
    let mut state = LearnState::new();
    each(&log[..folded], &mut Reader::new(), &mut |r, _, _| {
        if let Some(r) = r {
            state.replay(&r);
        }
    });
    // told to nobody
    state.take_changes();
    let mut out = BufWriter::new(to);
    out.write_all(&FORMAT.header())?;
    let mut failed = None;
    write_snapshot(
        &state,
        cut,
        &mut |b| {
            if failed.is_none()
                && let Err(e) = out.write_all(&b)
            {
                failed = Some(e);
            }
        },
        reader.kinds(),
        &|_| true,
    );
    if let Some(e) = failed {
        return Err(e);
    }
    out.write_all(&log[folded..end])?;
    out.flush()?;
    Ok(true)
}

// [log]'s records except emptied ones, each with its span; one that does not read is kept as it is ([Reader])
fn each(log: &[u8], reader: &mut Reader, see: &mut dyn FnMut(Option<LearnRecord>, usize, usize)) {
    FORMAT.spans(log, &mut |start, end| {
        if log[start + 4] as i8 != EMPTIED {
            see(reader.decode(log[start + 4] as i8, &log[start + 5..end - 4]), start, end);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learn::clock::SystemClock;
    use crate::learn::record::Mine;
    use std::sync::atomic::AtomicUsize;

    // an export of 10 000 words: the state copied for one change at most, the listener told once
    #[test]
    fn a_large_absorb_is_one_change() {
        let mut log = LearnLog::new(None, Arc::new(SystemClock { offset: 0 }), LogOptions::default());
        let (changing, told) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (c, t) = (changing.clone(), told.clone());
        log.changing = Some(Box::new(move |_: &LearnState| {
            c.fetch_add(1, Ordering::SeqCst);
        }));
        log.listener = Some(Box::new(move |_: &Changes| {
            t.fetch_add(1, Ordering::SeqCst);
        }));
        let rows: Vec<LearnRecord> = (0..10_000)
            .map(|i| LearnRecord::MineRow {
                text: crate::text::u16s(&format!("词{i}")),
                value: Mine {
                    reading: crate::text::u16s("ci"),
                    how: Mine::TAKEN_IN,
                    since: 0,
                    since_seq: i,
                    last_used_day: 0,
                    last_used_local_day: 0,
                    last_by: 0,
                },
            })
            .collect();
        log.absorb(&rows);
        assert_eq!(log.state().mine.len(), 10_000);
        assert_eq!((changing.load(Ordering::SeqCst), told.load(Ordering::SeqCst)), (1, 1));
    }

    #[test]
    fn a_record_too_long_is_told_by_its_kind_not_what_it_says() {
        let told = too_long(&LearnRecord::PhraseForget { minute: 1, text: crate::text::u16s("秘") }).to_string();
        assert!(told.contains("PhraseForget") && !told.contains(&(u32::from('秘')).to_string()), "{told}");
    }
}

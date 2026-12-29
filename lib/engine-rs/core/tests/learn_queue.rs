// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The learning record over a disk that refuses, tears or hangs at random, the process killed anywhere: what the file
//! has and what it lacks are together the whole history, in its order. What a record means is the engine's own
//! `replay` and `log_rewrites`, tested elsewhere: this holds which records there are.

#[allow(dead_code)]
#[path = "runtime/disk.rs"]
mod disk;

use disk::{OnDisk, Refusing, on};
use std::cell::Cell;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use youmo_engine::learn::clock::{LearnClock, MINUTE};
use youmo_engine::learn::control::learning_control::{SharedLog, TakenBack};
use youmo_engine::learn::control::{LearningControl, Span, log_rewrites};
use youmo_engine::learn::imported::{Incoming, plan};
use youmo_engine::learn::log::{Opened, replay};
use youmo_engine::learn::record::{kinds, words};
use youmo_engine::learn::records::{FORMAT, encode};
use youmo_engine::learn::{Code, DayCounts, LearnLog, LearnRecord, LogOptions, Row};
use youmo_engine::platform::{LogFile, StdFile};
use youmo_engine::store::{Background, EMPTIED, Executor, Writer};
use youmo_engine::text::{Text, u16s};

const WORDS: [(&str, &str); 6] = [
    ("指导", "zhi dao"),
    ("直到", "zhi dao"),
    ("点了", "dian le"),
    ("鲸园", "jing yuan"),
    ("汪小明", "wang xiao ming"),
    ("甜王", "tian wang"),
];

struct Clock(AtomicI64);

impl LearnClock for Clock {
    fn now(&self) -> i64 {
        self.0.load(SeqCst)
    }
    fn offset(&self, _: i64) -> i32 {
        0
    }
}

/// The writer's thread, run by the test: nothing it is given is begun while the disk hangs.
#[derive(Default)]
struct Turn {
    waiting: Mutex<VecDeque<Background>>,
    hangs: AtomicBool,
}

impl Turn {
    fn run(&self) {
        while !on(&self.hangs) {
            let Some(work) = locked(&self.waiting).pop_front() else { return };
            work();
        }
    }
    fn waits(&self) -> bool {
        !locked(&self.waiting).is_empty()
    }
}

impl Executor for Turn {
    fn execute(&self, work: Background) -> Result<(), Background> {
        locked(&self.waiting).push_back(work);
        Ok(())
    }
}

impl Writer for Turn {
    fn settle(&self, _: Duration) -> bool {
        self.run();
        !self.waits()
    }
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
}

type Records = Vec<Vec<u8>>;

// the records of a log, a torn last one and the mark of an emptied one left out
fn records(log: &[u8]) -> Records {
    let mut out = Vec::new();
    FORMAT.spans(log, &mut |from, to| {
        if log[from + 4] as i8 != EMPTIED {
            out.push(log[from..to].to_vec());
        }
    });
    out
}

fn log_of(records: &Records) -> Vec<u8> {
    [FORMAT.header(), records.concat()].concat()
}

fn state_of(records: &Records) -> Vec<LearnRecord> {
    uncut(replay(&log_of(records)).snapshot(0))
}

// a snapshot says where it was cut, which the state it was made of does not
fn uncut(mut rows: Vec<LearnRecord>) -> Vec<LearnRecord> {
    for r in &mut rows {
        if let LearnRecord::Head(h) = r {
            h.cut = 0;
        }
    }
    rows
}

// [some] of [all], in its order
fn within(some: &Records, all: &Records) -> bool {
    let mut left = all.iter();
    some.iter().all(|r| left.any(|b| b == r))
}

fn rewritten(history: &Records, by: impl FnOnce(&[u8], &mut Vec<u8>) -> bool) -> Option<Records> {
    let mut out = Vec::new();
    by(&log_of(history), &mut out).then(|| records(&out))
}

fn rows(word: usize) -> Vec<Row> {
    let (text, reading) = WORDS[word];
    vec![Row {
        flags: Row::PICK | Row::WHOLE | Row::CORRECTED,
        code: Code::new(u16s(kinds::FULL), u16s(&reading.replace(' ', ""))),
        prev: Text::new(),
        words: words(text, reading),
        how: Row::HOW_PICKED,
        origin: Row::NONE,
        shown: Text::new(),
    }]
}

struct Process {
    path: PathBuf,
    disk: Arc<Refusing>,
    clock: Arc<Clock>,
    turn: Option<Arc<Turn>>,
    opened: Arc<Opened>,
    log: SharedLog,
    control: LearningControl,
    /// Every record the state is made of.
    history: Arc<Mutex<Records>>,
    // more was typed than waits for the disk
    over: Arc<AtomicBool>,
    /// Whether it types what is long.
    long: bool,
    uncut: Cell<bool>,
    // a snapshot is on its way
    snapping: bool,
    seqs: Vec<i64>,
    last: Option<(i64, i64, Vec<LearnRecord>)>,
    removed: Option<(Vec<LearnRecord>, Vec<LearnRecord>)>,
}

impl Process {
    fn start(path: &Path, clock: &Arc<Clock>, written_behind: bool, long: bool) -> Process {
        // what it adds to the record is not of this
        let _ = std::fs::remove_file(path.with_extension("log.kept"));
        let disk: Arc<Refusing> = Arc::default();
        let turn: Option<Arc<Turn>> = written_behind.then(Arc::default);
        let (opened, over): (Arc<Opened>, Arc<AtomicBool>) = Default::default();
        let lost = over.clone();
        let real: Arc<dyn LogFile> = Arc::new(StdFile::new(path));
        let file = Arc::new(OnDisk { real, refusing: disk.clone() });
        let options = LogOptions {
            on_error: Arc::new(move |e| lost.store(on(&lost) || e.to_string().contains("too far behind"), SeqCst)),
            writer: turn.clone().map(|t| t as Arc<dyn Writer>),
            opened: opened.clone(),
            compact_at: 1 << 30,
            fold_daily: false,
            ..LogOptions::default()
        };
        let mut log = LearnLog::new(Some(file), clock.clone(), options);
        log.open();
        assert!(log.on_disk());
        let history = Arc::new(Mutex::new(records(&std::fs::read(path).unwrap())));
        let log = Arc::new(Mutex::new(log));
        let shared = log.clone();
        let control = LearningControl::new(move || shared.clone(), clock.clone());
        control.attach(&mut locked(&log));
        let mut heard = locked(&log).appended.take().unwrap();
        let of = history.clone();
        locked(&log).appended = Some(Box::new(move |r| {
            heard(r);
            locked(&of).push(encode(r));
        }));
        let (clock, path) = (clock.clone(), path.to_path_buf());
        let (uncut, snapping, seqs, last, removed) = Default::default();
        Process {
            path,
            disk,
            clock,
            turn,
            opened,
            log,
            control,
            history,
            over,
            long,
            uncut,
            snapping,
            seqs,
            last,
            removed,
        }
    }

    fn log(&self) -> MutexGuard<'_, LearnLog> {
        locked(&self.log)
    }

    fn state(&self) -> Vec<LearnRecord> {
        uncut(self.log().state().snapshot(0))
    }

    fn history(&self) -> Records {
        locked(&self.history).clone()
    }

    fn filed(&self) -> Records {
        records(&std::fs::read(&self.path).unwrap())
    }

    /// The file's and what it lacks, as a backup reads them.
    fn both(&self) -> Records {
        records(&self.opened.history().unwrap().unwrap())
    }

    fn waits(&self) -> bool {
        self.turn.as_ref().is_some_and(|t| t.waits())
    }

    /// Whether nothing waits for the writer once it did what it can.
    fn rests(&self) -> bool {
        self.turn.iter().for_each(|t| t.run());
        !self.waits()
    }

    fn answers(&self) -> bool {
        !self.turn.as_ref().is_some_and(|t| on(&t.hangs))
    }

    fn healthy(&self) -> bool {
        let d = &self.disk;
        let refuses = [&d.full, &d.opens, &d.cuts, &d.creates, &d.next].into_iter().any(on);
        self.answers() && !refuses && d.room.load(SeqCst) == 0
    }

    fn heals(&self) {
        let d = &self.disk;
        for flag in [&d.full, &d.opens, &d.cuts, &d.creates, &d.next] {
            flag.store(false, SeqCst);
        }
        d.room.store(0, SeqCst);
        self.turn.iter().for_each(|t| t.hangs.store(false, SeqCst));
    }

    fn breaks(&self, r: &mut Random) {
        let d = &self.disk;
        self.heals();
        if let Some(t) = &self.turn {
            t.hangs.store(r.one_in(8), SeqCst);
        }
        // it takes no more, yet is rewritten; or takes more, but no copy of it
        let over = on(&self.over) && r.one_in(2);
        match if over { 3 + r.below(2) } else { r.below(8) } {
            0 | 1 => d.full.store(true, SeqCst),
            2 => {
                d.room.store(1 + r.below(400), SeqCst);
                d.cuts.store(r.one_in(3), SeqCst);
            }
            3 => {
                d.next.store(true, SeqCst);
                d.opens.store(over || r.one_in(2), SeqCst);
            }
            4 => d.creates.store(true, SeqCst),
            _ => {}
        }
    }

    /// Whether the file may have the first records of an act refused, which the disk did not let it cut back since.
    fn torn(&self) -> bool {
        let torn = !self.log().saving() && (self.uncut.get() || on(&self.disk.cuts));
        self.uncut.set(torn);
        torn
    }

    /// More was typed than waits: once the disk took it all, the file is a snapshot of the state and what came since.
    fn catches_up(&mut self, why: &str) {
        let healthy = self.healthy();
        // again past a write refused once, which the act's own try would be
        for _ in 0..3 {
            if on(&self.over) {
                self.clock.0.fetch_add(5 * MINUTE, SeqCst);
                self.log().catch_up();
                self.snapping |= !self.rests();
                self.caught_up(why);
            }
        }
        assert!(!healthy || !on(&self.over), "{why}: not caught up though it can be");
    }

    fn caught_up(&mut self, why: &str) {
        if self.log().unwritten() > 0 || self.waits() {
            return;
        }
        let now = self.filed();
        assert!(state_of(&now) == self.state(), "{why}: not all caught up");
        CAUGHT_UP.fetch_add(1, SeqCst);
        *locked(&self.history) = now;
        self.over.store(false, SeqCst);
        (self.last, self.snapping) = (None, false);
        self.seqs.clear();
    }

    /// Whether the disk takes a record, if not a copy of them all.
    fn takes(&self) -> bool {
        let d = &self.disk;
        self.answers() && ![&d.full, &d.opens, &d.cuts, &d.next].into_iter().any(on) && d.room.load(SeqCst) == 0
    }

    // folded as in the background: the same state, the undone of a commit before it still to be taken
    fn folds(&mut self, next_day: bool, why: &str) {
        if self.waits() || on(&self.over) {
            return;
        }
        if next_day {
            self.clock.0.fetch_add(1500 * MINUTE, SeqCst);
        }
        let (was, waited) = (self.state(), self.log().unwritten());
        self.log().fold();
        let both = self.both();
        assert!(state_of(&both) == state_of(&self.history()) && self.state() == was, "{why}: folded to another");
        assert_eq!(self.log().unwritten(), waited, "{why}: folded away");
        if both != self.history() {
            (self.last, self.removed) = (None, None);
        }
        *locked(&self.history) = both;
    }

    fn check(&mut self, why: &str) {
        if on(&self.over) {
            self.caught_up(why);
        }
        let history = self.history();
        assert!(self.state() == state_of(&history), "{why}: the state");
        let (filed, both) = (self.filed(), self.both());
        if on(&self.over) {
            assert!(!self.log().saving(), "{why}: said to be saving");
            // what was typed since is there too
            let whole = self.snapping || self.torn() || within(&both, &history);
            assert!(whole, "{why}: over, the file with what it lacks");
            if !self.waits() && !self.snapping && !self.torn() {
                assert_eq!(filed.len() + self.log().unwritten(), history.len(), "{why}: over, what is not there");
            }
            return;
        }
        assert!(self.torn() || history.starts_with(&filed), "{why}: the file is not how it began");
        assert!(history.starts_with(&both), "{why}: the file with what it lacks");
        if !self.waits() {
            assert!(history == both, "{why}: not all of it");
            let unwritten = self.log().unwritten();
            // one the disk took in part, and did not cut back, may be in both
            assert!(history.len() <= filed.len() + unwritten, "{why}: {unwritten} said to be unwritten");
        }
    }

    // a rewrite left [now], or, [now] None, nothing changed since [was]
    fn became(&mut self, was: &[LearnRecord], now: Option<Records>, why: &str) {
        match now {
            None => assert!(self.state() == was, "{why}: changed though refused"),
            Some(now) => {
                *locked(&self.history) = now;
                self.last = None;
                self.seqs.clear();
            }
        }
    }

    fn act(&mut self, act: impl FnOnce(&mut LearnLog)) {
        let rewrites = self.log().rewrites();
        let log = self.log.clone();
        let token = self.control.undoable(|| {}, || act(&mut locked(&log)));
        self.last = Some((token, rewrites, self.control.written(token).unwrap()));
    }

    fn takes_back(&mut self, why: &str) {
        let Some((token, _, records)) = self.last.take() else { return };
        let (was, history, rewrites) = (self.state(), self.history(), self.log().rewrites());
        let rests = self.rests();
        let held = self.log().unwritten() >= records.len();
        let got = self.control.take_back(token);
        if got == TakenBack::Done && self.log().rewrites() != rewrites {
            let from = history.len() - records.len();
            assert!(history[from..] == records.iter().map(encode).collect::<Vec<_>>(), "{why}: not the last");
            return self.became(&was, Some(history[..from].to_vec()), why);
        }
        if got != TakenBack::Done {
            let could = !on(&self.over) && rests && (self.healthy() || held);
            assert!(!could, "{why}: {got:?}");
            self.became(&was, None, why);
        }
    }

    fn takes_out(&mut self, why: &str) {
        let Some((gone, rows)) = self.removed.take() else { return };
        let (was, history) = (self.state(), self.history());
        if self.control.take_out(&gone, &rows) != TakenBack::Done {
            return self.became(&was, None, why);
        }
        assert!(!on(&self.over), "{why}: past what waits");
        let now = rewritten(&history, |log, out| log_rewrites::without_run(log, &gone, out));
        // one folded in is there again as a row
        self.became(&was, Some(now.unwrap_or_else(|| self.both())), why);
    }

    fn clears_recent(&mut self, why: &str) {
        let (was, over) = (self.state(), on(&self.over));
        let history = if over && self.rests() { self.both() } else { self.history() };
        self.last = None;
        let Ok(cut) = self.control.clear_recent(Span::TenMinutes, &mut |_| {}) else {
            return self.became(&was, None, why);
        };
        let now = rewritten(&history, |log, out| log_rewrites::clear_since(log, cut.unwrap(), out));
        self.became(&was, Some(now.unwrap_or(history)), why);
        self.over.store(false, SeqCst);
        self.removed = None;
    }

    fn step(&mut self, r: &mut Random, why: &str) {
        let word = r.below(WORDS.len());
        let (text, reading) = (u16s(WORDS[word].0), u16s(WORDS[word].1));
        let act = r.below(21);
        // all but typing would do it amid the act
        if act > 6 && act != 14 {
            if on(&self.over) && r.one_in(3) {
                self.heals();
            }
            self.catches_up(why);
        }
        match act {
            19 => self.folds(r.one_in(2), why),
            0..=5 if !self.long || r.one_in(2) => {
                let takes = self.takes();
                let made = self.log().record(rows(word), &[], &[]);
                self.last = None;
                self.seqs.extend(made.iter().map(|c| c.seq));
                if made.is_some() && self.rests() && takes && !self.snapping {
                    if on(&self.over) {
                        // the first may be past what waits, which it had written
                        let made = self.log().record(rows(word), &[], &[]);
                        self.seqs.extend(made.map(|c| c.seq));
                        self.rests();
                    }
                    assert_eq!(self.filed().last(), self.history().last(), "{why}: not written though it can be");
                }
            }
            // more than waits for the disk
            5 if self.long => {
                let long: Text = u16s(&"长".repeat(20_000));
                for _ in 0..if r.one_in(3) || on(&self.disk.full) { 20 } else { 2 } {
                    let made = self.log().record(rows(word), &[], &long);
                    self.seqs.extend(made.map(|c| c.seq));
                }
                self.last = None;
            }
            0..=6 => {
                if let Some(seq) = self.seqs.pop() {
                    self.log().undo(seq);
                    self.last = None;
                }
            }
            7 | 8 => {
                let rows = self.control.rows_of([text.clone()].into());
                self.act(|l| l.delete(&text));
                self.removed = self.last.clone().map(|(_, _, gone)| (gone, rows));
            }
            9 => self.act(|l| l.pin(&Code::new(u16s(kinds::FULL), u16s("zd")), &text, &reading, true)),
            10 => self.act(|l| l.add_english(&u16s("store"), true)),
            11 | 12 => self.takes_back(why),
            13 => self.takes_out(why),
            14 => {
                let was = self.state();
                let list = [Incoming { text, reading, frequency: None }];
                let id = self.log().state().imports.last_id + 1;
                let records = plan(id, &u16s("a.txt"), 20_000, &list, &mut |_, _| false);
                let done = self.log().imports(records);
                self.last = None;
                if !done {
                    self.became(&was, None, why);
                }
            }
            15 => {
                let (was, history) = (self.state(), self.history());
                let batch = self.log().state().imports.last_id;
                let undone = self.log().imports(vec![LearnRecord::ImportUndo { batch }]);
                self.last = None;
                let (was, history) = if undone { (self.state(), self.history()) } else { (was, history) };
                if self.log().purge_import(batch) {
                    let now = rewritten(&history, |log, out| log_rewrites::without_import(log, batch, out));
                    self.became(&was, Some(now.expect("purged")), why);
                    self.removed = None;
                }
            }
            16 => self.clears_recent(why),
            17 => {
                let was = self.state();
                let (count, refused) = (self.history().len(), self.log().refused());
                self.log().only_kept = true;
                self.log().delete(&text);
                self.log().only_kept = false;
                self.last = None;
                if self.log().refused() > refused {
                    assert_eq!(self.history().len(), count, "{why}");
                    self.became(&was, None, why);
                }
            }
            18 => {
                let healthy = self.healthy();
                self.log().retry();
                if healthy {
                    self.turn.iter().for_each(|t| t.run());
                    assert!(on(&self.over) || self.log().unwritten() == 0, "{why}: not written though it can be");
                }
            }
            _ => {
                let was = self.state();
                self.last = None;
                let done = self.control.clear_learned(r.one_in(2), &mut |_| {});
                let now = done.is_ok_and(|d| d).then(|| self.both());
                if now.is_some() {
                    self.over.store(false, SeqCst);
                    self.removed = None;
                }
                self.became(&was, now, why);
            }
        }
        if on(&self.over) && r.one_in(2) {
            self.catches_up(why);
            self.act(|l| l.delete(&u16s(WORDS[word].0)));
            self.takes_back(why);
        }
        self.clock.0.fetch_add(r.below(8) as i64 * MINUTE, SeqCst);
    }

    // killed at a change of a file in the midst of an undo or a clear, or between two acts
    fn killed(mut self, r: &mut Random, why: &str) {
        self.catches_up(why);
        let (before, over) = (self.history(), on(&self.over));
        self.disk.kill_in.store(1 + r.below(3), SeqCst);
        let undoes = r.one_in(2);
        let act = self.last.as_ref().map_or(0, |(_, _, records)| records.len());
        let died = catch_unwind(AssertUnwindSafe(|| {
            if undoes {
                self.takes_back(why);
            } else {
                self.clears_recent(why);
            }
        }));
        let (filed, after, torn) = (self.filed(), self.history(), self.torn());
        // what a clear left of it, in its order
        let mut left = before.iter();
        let cleared = !undoes && filed.iter().all(|r| left.any(|b| b == r));
        let undone = undoes && before[..before.len() - act].starts_with(&filed);
        let whole =
            if died.is_err() { before.starts_with(&filed) || undone || cleared } else { after.starts_with(&filed) };
        assert!(over || torn || whole, "{why}: killed, undoing {undoes}");
        std::mem::forget(self);
    }

    fn closed(self, why: &str) {
        let (history, over, healthy) = (self.history(), on(&self.over) || self.torn(), self.healthy());
        self.log().close();
        if let Some(t) = &self.turn {
            t.run();
        }
        let filed = self.filed();
        assert!(over || history.starts_with(&filed), "{why}: closed");
        assert!(over || !healthy || history == filed, "{why}: not all written at the close");
    }
}

fn round(seed: u64) {
    let dir = std::env::temp_dir().join(format!("youmo-learn-queue-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("learn.log");
    let mut r = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let clock = Arc::new(Clock(AtomicI64::new(1_792_461_600_000)));
    for run in 0..3 {
        let mut p = Process::start(&path, &clock, r.one_in(2), seed % 2 == 0);
        p.check("opened");
        for n in 0..5 + r.below(30) {
            let why = format!("seed {seed}, run {run}, act {n}");
            if r.one_in(4) {
                p.breaks(&mut r);
            }
            p.step(&mut r, &why);
            if let Some(t) = p.turn.as_ref().filter(|_| r.one_in(2)) {
                t.run();
            }
            p.check(&why);
        }
        let why = format!("seed {seed}, run {run}, the end");
        if r.one_in(3) { p.closed(&why) } else { p.killed(&mut r, &why) }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

static CAUGHT_UP: AtomicUsize = AtomicUsize::new(0);

/// A process of its own that writes in place.
fn alone(name: &str) -> Process {
    of_its_own(name, false)
}

fn of_its_own(name: &str, written_behind: bool) -> Process {
    let dir = std::env::temp_dir().join(format!("youmo-learn-queue-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Process::start(&dir.join("learn.log"), &Arc::new(Clock(AtomicI64::new(1_792_461_600_000))), written_behind, false)
}

/// One whose disk hangs with more typed than waits, 「占满」 the last of it, and a snapshot of it all on its way.
fn hung(name: &str) -> Process {
    let p = of_its_own(name, true);
    let turn = p.turn.as_ref().unwrap();
    p.types("先打", &Text::new());
    turn.hangs.store(true, SeqCst);
    p.overflows();
    p.disk.full.store(false, SeqCst);
    p.log().catch_up();
    p
}

impl Process {
    fn answered(&self) {
        let turn = self.turn.as_ref().unwrap();
        turn.hangs.store(false, SeqCst);
        turn.run();
    }

    fn types(&self, text: &str, shown: &Text) -> i64 {
        let mut rows = rows(0);
        rows[0].words = words(text, "zhi dao");
        self.log().record(rows, &[], shown).unwrap().seq
    }

    /// Types more than waits for a full disk.
    fn overflows(&self) {
        self.disk.full.store(true, SeqCst);
        let long: Text = u16s(&"长".repeat(20_000));
        while !on(&self.over) {
            self.types("占满", &long);
        }
    }

    fn has(&self, texts: &[&str]) -> Vec<bool> {
        let filed = replay(&std::fs::read(&self.path).unwrap());
        texts.iter().map(|t| filed.word_uses.contains_key(&u16s(t))).collect()
    }
}

// @Uat("WD-46")
#[test]
fn a_list_the_disk_has_no_room_for_does_not_keep_what_is_typed_after_it_off_the_disk() {
    let p = alone("absorbed");
    let used = |i| LearnRecord::WordUseRow {
        text: u16s(&format!("词语{i}")),
        reading: u16s("ci yu"),
        uses: DayCounts::of(&[(1, 1)]),
        last: 0,
    };
    p.disk.room.store(20_000, SeqCst);
    let taken = p.log().absorb_most(&(0..20_000).map(used).collect::<Vec<_>>());
    assert!((1..20_000).contains(&taken), "{taken}");
    assert_eq!(p.log().state().word_uses.len(), taken, "what is told is what is there");
    assert_eq!(p.log().unwritten(), 0);
    p.disk.full.store(true, SeqCst);
    assert_eq!(p.log().absorb_most(&[used(20_000)]), 0);
    p.types("后打", &Text::new());
    p.disk.full.store(false, SeqCst);
    p.types("再打", &Text::new());
    assert_eq!(p.has(&["词语0", "后打", "再打"]), [true; 3]);
}

// @Uat("WD-46")
#[test]
fn what_was_typed_past_what_waits_is_saved_once_there_is_room() {
    // killed at each change of a file as it is
    for kill in 0..5 {
        let p = alone("caught-up");
        p.types("先打", &Text::new());
        p.overflows();
        p.types("后打", &Text::new());
        let was = p.state();
        p.disk.full.store(false, SeqCst);
        p.disk.kill_in.store(kill, SeqCst);
        let died = catch_unwind(AssertUnwindSafe(|| p.log().catch_up())).is_err();
        p.disk.kill_in.store(0, SeqCst);
        assert_eq!(p.has(&["先打"]), [true], "{kill}");
        if died {
            continue;
        }
        assert!(p.log().saving());
        assert_eq!((p.log().unwritten(), p.has(&["占满", "后打"])), (0, vec![true; 2]), "{kill}");
        assert!(p.state().len() == was.len());
        assert!(p.log().saving());
        let gone = u16s("后打");
        let log = p.log.clone();
        let mut control = p.control;
        let token = control.undoable(|| {}, || locked(&log).delete(&gone));
        assert!(!locked(&log).state().word_uses.contains_key(&gone));
        assert_eq!(control.take_back(token), TakenBack::Done);
        assert!(locked(&log).state().word_uses.contains_key(&gone));
        let same = &mut |bytes: &[u8], out: &mut Vec<u8>| {
            out.extend_from_slice(bytes);
            true
        };
        assert!(locked(&log).rewrite_whole(same).unwrap(), "a restore");
    }
}

// @Uat("WD-46")
#[test]
fn what_is_typed_is_saved_where_the_disk_has_no_room_for_a_copy() {
    let p = alone("no-copy");
    p.overflows();
    p.disk.full.store(false, SeqCst);
    p.disk.creates.store(true, SeqCst);
    p.types("占满", &Text::new());
    for field in ["一", "二", "三"] {
        p.log().retry();
        p.types(&format!("{field}先"), &Text::new());
        p.types(&format!("{field}后"), &Text::new());
        p.clock.0.fetch_add(5 * MINUTE, SeqCst);
        p.log().catch_up();
        assert!(!p.log().saving(), "what the state alone has is not saved");
    }
    // killed here
    assert_eq!(p.has(&["一先", "一后", "二先", "二后", "三先", "三后"]), [true; 6]);
    p.disk.creates.store(false, SeqCst);
    p.log().catch_up();
    assert!(!p.log().saving(), "tried again at once");
    p.clock.0.fetch_add(5 * MINUTE, SeqCst);
    p.log().catch_up();
    assert!(p.log().saving() && p.log().unwritten() == 0);
}

#[test]
fn a_snapshot_does_not_write_over_what_another_engine_wrote() {
    use std::io::Write;
    let p = alone("others");
    p.types("我的", &Text::new());
    let record = p.filed().pop().unwrap();
    p.overflows();
    p.disk.full.store(false, SeqCst);
    // a given-up engine's last write, the disk having answered
    std::fs::OpenOptions::new().append(true).open(&p.path).unwrap().write_all(&record).unwrap();
    let theirs = p.filed().len();
    p.log().catch_up();
    assert!(p.filed().len() >= theirs && !p.log().saving());
}

#[test]
fn an_undo_of_what_the_file_never_had_takes_nothing_else_out_of_it() {
    let p = alone("undone");
    p.types("老词", &Text::new());
    p.overflows();
    // as long as the one there was no room for
    let seq = p.types("老词", &u16s(&"长".repeat(20_000)));
    p.disk.full.store(false, SeqCst);
    // writes all that waits
    p.types("占满", &Text::new());
    assert!(p.log().undo(seq));
    p.types("占满", &Text::new());
    assert_eq!(p.has(&["老词"]), [true], "killed here");
    p.log().catch_up();
    assert_eq!(p.has(&["老词"]), [true]);
    assert!(p.log().state().word_uses.contains_key(&u16s("老词")));
}

#[test]
fn what_an_undo_leaves_waiting_is_still_written_an_act_at_a_time() {
    let code = Code::new(u16s(kinds::FULL), u16s("zd"));
    for room in (10..400).step_by(5) {
        let mut p = alone("acts");
        p.log().pin(&code, &u16s("指导"), &u16s("zhi dao"), true);
        p.disk.full.store(true, SeqCst);
        // in the first's place: off and on
        p.log().pin(&code, &u16s("直到"), &u16s("zhi dao"), true);
        p.act(|l| l.delete(&u16s("点了")));
        let (token, ..) = p.last.take().unwrap();
        assert_eq!(p.control.take_back(token), TakenBack::Done);
        p.disk.full.store(false, SeqCst);
        p.disk.room.store(room, SeqCst);
        p.log().retry();
        assert_eq!(replay(&std::fs::read(&p.path).unwrap()).pins.len(), 1, "{room} bytes more");
    }
}

// @Uat("WD-46")
#[test]
fn what_is_typed_while_a_snapshot_is_on_its_way_is_not_said_to_be_saved_with_it() {
    let p = hung("since");
    let waits = || locked(&p.turn.as_ref().unwrap().waiting).len();
    let long = u16s(&"长".repeat(20_000));
    let before = waits();
    p.types("后漏", &long);
    p.log().catch_up();
    assert_eq!(waits(), before, "a copy of the whole for each field");
    p.answered();
    assert_eq!(p.has(&["占满", "后漏"]), [true, false]);
    assert!(!p.log().saving() && p.log().unwritten() == 1);
    p.log().catch_up();
    p.answered();
    assert_eq!(p.has(&["占满", "后漏"]), [true; 2]);
    assert!(p.log().saving());
}

#[test]
fn what_a_snapshot_on_its_way_has_is_not_taken_back_by_its_own_undo() {
    let p = of_its_own("copied", true);
    p.turn.as_ref().unwrap().hangs.store(true, SeqCst);
    p.overflows();
    let seq = p.types("后打", &u16s(&"长".repeat(20_000)));
    p.disk.full.store(false, SeqCst);
    p.log().catch_up();
    assert!(!p.log().undo(seq));
    p.answered();
    assert!(state_of(&p.filed()) == p.state());
}

// @Uat("WD-46")
#[test]
fn an_engine_closed_with_more_typed_than_waits_has_it_all_written_once_the_disk_answers() {
    let long = u16s(&"长".repeat(20_000));
    for copied in [false, true] {
        let p = if copied { hung("closed-after") } else { of_its_own("closed", true) };
        p.turn.as_ref().unwrap().hangs.store(true, SeqCst);
        if !copied {
            p.overflows();
            p.disk.full.store(false, SeqCst);
        }
        p.types("后漏", &long);
        p.log().close();
        p.answered();
        assert_eq!(p.has(&["占满", "后漏"]), [true; 2], "{copied}");
        assert!(state_of(&p.filed()) == p.state(), "{copied}");
    }
}

// @Uat("WD-46")
#[test]
fn a_clear_after_a_snapshot_says_it_goes_back_no_further() {
    let mut p = hung("cleared");
    p.answered();
    let copied = (p.clock.now() / MINUTE) as i32;
    p.clock.0.fetch_add(2 * MINUTE, SeqCst);
    p.types("后打", &Text::new());
    assert_eq!(p.control.clear_recent(Span::TenMinutes, &mut |_| {}).unwrap(), Some(copied));
    p.answered();
    assert_eq!(p.has(&["占满", "后打"]), [true, false]);
}

// more rounds: YOUMO_RANDOM_ROUNDS
// @Uat("WD-46")
#[test]
fn whatever_the_disk_does_the_file_and_what_it_lacks_are_the_history() {
    static KILLED: AtomicUsize = AtomicUsize::new(0);
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.payload().downcast_ref::<&str>().is_some_and(|m| *m == "killed") {
            KILLED.fetch_add(1, SeqCst);
        } else {
            quiet(info);
        }
    }));
    let rounds = std::env::var("YOUMO_RANDOM_ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(100);
    for seed in 1..=rounds {
        round(seed);
    }
    assert!(KILLED.load(SeqCst) > 0 && CAUGHT_UP.load(SeqCst) > 0);
    println!("{KILLED:?} killed, {CAUGHT_UP:?} caught up");
}

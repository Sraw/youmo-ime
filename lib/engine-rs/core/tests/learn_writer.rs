// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What typing learns, written by a thread of its own: over a disk that hangs, refuses or is cut off, against a log
//! written in place.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use youmo_engine::data::Bytes;
use youmo_engine::learn::clock::LearnClock;
use youmo_engine::learn::control::learning_control::TakenBack;
use youmo_engine::learn::control::{LearningControl, log_rewrites};
use youmo_engine::learn::log::{Opened, replay};
use youmo_engine::learn::{Code, LearnLog, LogOptions, Row, Words};
use youmo_engine::platform::{LogFile, LogOutput, StdFile};
use youmo_engine::runtime::background::Queued;
use youmo_engine::store::{Executor, OpenAppend, Writer};
use youmo_engine::text::u16s;

const DAY: i64 = 86_400_000;

/// Noon of a day, moved by the test.
struct Noon(Arc<AtomicI64>);

impl LearnClock for Noon {
    fn now(&self) -> i64 {
        (20_000 + self.0.load(SeqCst)) * DAY + DAY / 2
    }
    fn offset(&self, _at: i64) -> i32 {
        0
    }
}

/// A disk under the log: each write waits for a leave of its own while it hangs, and is refused while [refuses].
#[derive(Default)]
struct Slow {
    hangs: AtomicBool,
    leaves: Mutex<usize>,
    changed: Condvar,
    refuses: AtomicBool,
    begun: AtomicUsize,
}

impl Slow {
    fn hang(&self) {
        self.hangs.store(true, SeqCst);
    }
    fn let_one(&self) {
        *self.leaves.lock().unwrap() += 1;
        self.changed.notify_all();
    }
    fn answer(&self) {
        let _leaves = self.leaves.lock().unwrap();
        self.hangs.store(false, SeqCst);
        self.changed.notify_all();
    }
    /// Until [n] of them began.
    fn until(&self, n: usize) {
        let until = Instant::now() + Duration::from_secs(20);
        while self.begun.load(SeqCst) < n {
            assert!(Instant::now() < until, "{n} writes");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn waited(&self) -> io::Result<()> {
        self.begun.fetch_add(1, SeqCst);
        let mut leaves = self.leaves.lock().unwrap();
        while self.hangs.load(SeqCst) && *leaves == 0 {
            leaves = self.changed.wait(leaves).unwrap();
        }
        *leaves = leaves.saturating_sub(1);
        if self.refuses.load(SeqCst) { Err(io::Error::other("refused")) } else { Ok(()) }
    }
}

struct Out(Box<dyn LogOutput>, Arc<Slow>);

impl Write for Out {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.1.waited()?;
        self.0.write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl LogOutput for Out {
    fn sync(&mut self) -> io::Result<()> {
        self.0.sync()
    }
}

/// The log's file, the disk under what it is compacted into its own: making it, each write to it and each rename waits.
struct Compacted(StdFile, Arc<Slow>);

impl Compacted {
    fn compacting(&self) -> bool {
        self.0.path().ends_with(".compacting")
    }
}

impl LogFile for Compacted {
    fn name(&self) -> String {
        self.0.name()
    }
    fn exists(&self) -> bool {
        self.0.exists()
    }
    fn taken(&self) -> bool {
        self.0.taken()
    }
    fn length(&self) -> u64 {
        self.0.length()
    }
    fn read(&self) -> io::Result<Vec<u8>> {
        self.0.read()
    }
    fn read_prefix(&self, length: usize) -> io::Result<Vec<u8>> {
        self.0.read_prefix(length)
    }
    fn map(&self) -> io::Result<Bytes> {
        self.0.map()
    }
    fn last_modified(&self) -> i64 {
        self.0.last_modified()
    }
    fn set_last_modified(&self, time: i64) -> bool {
        self.0.set_last_modified(time)
    }
    fn create(&self) -> io::Result<Box<dyn LogOutput>> {
        if !self.compacting() {
            return self.0.create();
        }
        self.1.waited()?;
        Ok(Box::new(Out(self.0.create()?, self.1.clone())))
    }
    fn append(&self) -> io::Result<Box<dyn LogOutput>> {
        self.0.append()
    }
    fn truncate(&self, length: u64) -> io::Result<()> {
        self.0.truncate(length)
    }
    fn rename_to(&self, dest: &dyn LogFile) -> bool {
        self.1.waited().is_ok() && self.0.rename_to(dest)
    }
    fn delete(&self) -> bool {
        self.0.delete()
    }
    fn create_new(&self) -> io::Result<bool> {
        self.0.create_new()
    }
    fn mkdirs(&self) {
        self.0.mkdirs()
    }
    fn beside(&self, suffix: &str) -> Arc<dyn LogFile> {
        Arc::new(Compacted(StdFile::new(format!("{}{suffix}", self.0.path())), self.1.clone()))
    }
    fn delete_beside(&self, ending: &str) {
        self.0.delete_beside(ending);
    }
    fn path(&self) -> String {
        self.0.path()
    }
}

fn runs(queued: &Arc<Queued>) -> JoinHandle<()> {
    let q = queued.clone();
    std::thread::spawn(move || while !(q.wait(Duration::from_secs(60)) && q.run() == 0 && q.is_closed()) {})
}

/// An engine's log, its two threads and the disk under it.
struct Bench {
    dir: PathBuf,
    day: Arc<AtomicI64>,
    disk: Arc<Slow>,
    folds: Arc<Slow>,
    queued: Arc<Queued>,
    folding: Arc<Queued>,
    threads: Vec<JoinHandle<()>>,
    unkept: Arc<AtomicUsize>,
    errors: Arc<Mutex<Vec<String>>>,
}

impl Bench {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("youmo-learn-writer-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self::on(dir, 0)
    }

    fn on(dir: PathBuf, day: i64) -> Self {
        let (queued, folding) = (Queued::new(), Queued::new());
        Bench {
            dir,
            day: Arc::new(AtomicI64::new(day)),
            disk: Arc::default(),
            folds: Arc::default(),
            threads: vec![runs(&queued), runs(&folding)],
            queued,
            folding,
            unkept: Arc::default(),
            errors: Arc::default(),
        }
    }

    /// Another engine on the same log, its disk and its day its own: of the next process, or the next in this one.
    fn next(&self, day: i64) -> Self {
        Self::on(self.dir.clone(), day)
    }

    fn path(&self) -> PathBuf {
        self.dir.join("learn.log")
    }

    fn open_at(&self, path: &Path, writer: Option<Arc<dyn Writer>>) -> LearnLog {
        self.opened(Arc::new(StdFile::new(path)), writer, None, Arc::default())
    }

    /// [open](Self::open), [opened] telling a backup of it.
    fn open_told(&self, opened: Arc<Opened>) -> LearnLog {
        self.opened(Arc::new(StdFile::new(self.path())), Some(self.queued.clone()), None, opened)
    }

    /// As an engine opens it, its folds in the background.
    fn open_folding(&self) -> LearnLog {
        let file = Compacted(StdFile::new(self.path()), self.folds.clone());
        self.opened(Arc::new(file), Some(self.queued.clone()), Some(self.folding.clone()), Arc::default())
    }

    fn opened(
        &self,
        file: Arc<dyn LogFile>,
        writer: Option<Arc<dyn Writer>>,
        background: Option<Arc<dyn Executor>>,
        opened: Arc<Opened>,
    ) -> LearnLog {
        let (disk, unkept, errors) = (self.disk.clone(), self.unkept.clone(), self.errors.clone());
        let append: OpenAppend =
            Box::new(move |f: &dyn LogFile| Ok(Box::new(Out(f.append()?, disk.clone())) as Box<dyn LogOutput>));
        let options = LogOptions {
            on_error: Arc::new(move |e| errors.lock().unwrap().push(e.to_string())),
            unkept: Box::new(move || _ = unkept.fetch_add(1, SeqCst)),
            open_append: Some(append),
            writer,
            background,
            opened,
            ..LogOptions::default()
        };
        let mut log = LearnLog::new(Some(file), Arc::new(Noon(self.day.clone())), options);
        log.open();
        log
    }

    fn open(&self) -> LearnLog {
        self.open_at(&self.path(), Some(self.queued.clone()))
    }

    /// [learn] into a log written in place, each record's end in it.
    fn in_place(&self, learn: impl FnOnce(&mut LearnLog)) -> Vec<u8> {
        let path = self.dir.join("in-place.log");
        let mut log = self.open_at(&path, None);
        learn(&mut log);
        log.close();
        let bytes = fs::read(&path).unwrap();
        fs::remove_file(path).unwrap();
        bytes
    }

    fn bytes(&self) -> Vec<u8> {
        fs::read(self.path()).unwrap()
    }

    fn settled(&self) {
        assert!(self.queued.settle(Duration::from_secs(20)));
    }

    /// Until [n] writes began.
    fn begun(&self, n: usize) {
        self.disk.until(n);
    }

    /// Which of [words] the file has.
    fn has<const N: usize>(&self, words: [usize; N]) -> [bool; N] {
        let on_disk = replay(&self.bytes());
        words.map(|i| on_disk.word_uses.contains_key(&u16s(&format!("词{i}"))))
    }

    /// Closed as an engine whose writes outlast its close.
    fn closed_late(&self, mut log: LearnLog) {
        log.close();
        drop(log);
        self.queued.close(Duration::ZERO);
        self.folding.close(Duration::ZERO);
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.disk.answer();
        self.folds.answer();
        self.queued.close(Duration::from_secs(20));
        self.folding.close(Duration::from_secs(20));
        let ended = self.threads.drain(..).all(|t| t.join().is_ok());
        let _ = fs::remove_dir_all(&self.dir);
        assert!(ended || std::thread::panicking());
    }
}

fn word(i: usize) -> Vec<Row> {
    let text = u16s(&format!("词{i}"));
    vec![Row {
        code: Code::new(u16s("full"), u16s("ci")),
        prev: Vec::new(),
        words: Words::of(text, u16s("ci")),
        flags: Row::PICK | Row::WHOLE,
        how: Row::HOW_PICKED,
        origin: Row::DICTIONARY,
        shown: Vec::new(),
    }]
}

/// What a typist leaves: commits, one taken back, an English word, a word made the user's, a run.
fn type_on(log: &mut LearnLog, words: std::ops::Range<usize>) {
    for i in words {
        let commit = log.record(word(i), &[], &[]).expect("kept");
        match i % 5 {
            1 => assert!(log.undo(commit.seq)),
            2 => assert!(log.record_english(&[], &u16s("hello"), &u16s("helo"), 0).is_some()),
            3 => log.make_mine(&u16s(&format!("词{i}")), &u16s("ci")),
            4 => log.run_typed(u16s(&format!("词{i}")), Some(commit.seq)),
            _ => {}
        }
    }
}

#[test]
fn a_key_is_answered_while_the_disk_hangs_and_the_file_is_as_written_in_place() {
    let b = Bench::new("hangs");
    let want = b.in_place(|l| type_on(l, 0..200));
    let mut log = b.open();
    b.disk.hang();
    let empty = b.bytes();
    let at = Instant::now();
    type_on(&mut log, 0..200);
    // the disk never answered: a key that waited for it would be here still
    assert!(at.elapsed() < Duration::from_secs(5), "{:?}", at.elapsed());
    assert_eq!(b.bytes(), empty);
    assert!(log.saving() && log.unwritten() == 0);
    b.disk.answer();
    b.settled();
    assert!(b.bytes() == want);
    assert!(replay(&want).mine.len() == log.state().mine.len());
    assert_eq!(b.unkept.load(SeqCst), 0);
}

#[test]
fn a_kill_leaves_all_the_disk_answered_for_and_no_more_is_written_after_it() {
    let b = Bench::new("kill");
    let mut log = b.open();
    b.disk.hang();
    type_on(&mut log, 0..10);
    let mut ends = vec![b.bytes()];
    for n in 1..=6 {
        b.begun(n);
        // killed here: what was written before this write, whole
        assert_eq!(b.bytes(), ends[n - 1], "write {n} under way");
        b.disk.let_one();
        b.begun(n + 1);
        ends.push(b.bytes());
        assert!(ends[n].len() > ends[n - 1].len() && ends[n].starts_with(&ends[n - 1]), "write {n}");
    }
    log.close();
    assert!(!b.queued.close(Duration::ZERO) && !b.queued.abandon(), "one write under way");
    b.disk.answer();
    b.settled();
    let left = b.bytes();
    assert!(b.queued.abandon());
    let whole = b.in_place(|l| type_on(l, 0..10));
    assert!(
        left.len() > ends[6].len() && left.len() < whole.len() && whole.starts_with(&left),
        "the write under way alone"
    );
    assert_eq!(b.unkept.load(SeqCst), 1, "told");
}

#[test]
fn a_close_waits_its_turn_and_the_log_opened_again_waits_for_it() {
    let b = Bench::new("close");
    let want = b.in_place(|l| type_on(l, 0..20));
    let mut log = b.open();
    b.disk.hang();
    type_on(&mut log, 0..20);
    log.close();
    let disk = b.disk.clone();
    let answers = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        disk.answer();
    });
    log.open();
    answers.join().unwrap();
    assert!(b.bytes() == want);
    assert_eq!(log.state().next_seq, replay(&want).next_seq);
}

#[test]
fn a_clear_takes_what_was_waiting_too() {
    let b = Bench::new("clear");
    let mut log = b.open();
    b.disk.hang();
    type_on(&mut log, 0..20);
    let disk = b.disk.clone();
    let answers = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        disk.answer();
    });
    let mut seen = 0;
    let cleared = log.rewrite(&mut |bytes, out| {
        seen = replay(bytes).next_seq;
        log_rewrites::clear_since(bytes, 0, out)
    });
    answers.join().unwrap();
    assert!(cleared.unwrap() && seen > 20, "{seen}");
    b.settled();
    assert!(replay(&b.bytes()).mine.is_empty() && log.state().mine.is_empty());
}

#[test]
fn an_act_the_disk_does_not_answer_for_is_not_done() {
    let b = Bench::new("act");
    let mut log = b.open();
    type_on(&mut log, 0..5);
    b.settled();
    b.disk.hang();
    type_on(&mut log, 5..6);
    log.only_kept = true;
    log.delete(&u16s("词3"));
    log.only_kept = false;
    assert!(log.state().mine.contains_key(&u16s("词3")));
    assert_eq!(log.refused(), 1);
    // one done whatever the disk does goes to it in its turn
    log.pin(&Code::new(u16s("qp"), u16s("ci")), &u16s("词3"), &u16s("ci"), true);
    assert_eq!((log.state().pins.len(), b.unkept.load(SeqCst)), (1, 1));
    b.disk.answer();
    b.settled();
    assert_eq!(replay(&b.bytes()).pins.len(), 1);
    assert!(replay(&b.bytes()).mine.contains_key(&u16s("词3")));
    log.only_kept = true;
    log.delete(&u16s("词3"));
    assert!(!replay(&b.bytes()).mine.contains_key(&u16s("词3")), "written as it is answered");
}

// @Uat("WD-126")
#[test]
fn a_removal_the_disk_is_slow_to_answer_for_is_taken_out_or_said_not_to_be() {
    for refused in [false, true] {
        let b = Bench::new(if refused { "take-out-refused" } else { "take-out" });
        let mut log = b.open();
        type_on(&mut log, 0..5);
        b.settled();
        b.disk.hang();
        // typed right before the removal, and waiting with it
        type_on(&mut log, 5..9);
        let gone = u16s("词3");
        let log = Arc::new(Mutex::new(log));
        let l = log.clone();
        let mut control = LearningControl::new(move || l.clone(), Arc::new(Noon(b.day.clone())));
        control.attach(&mut log.lock().unwrap());
        let rows = control.rows_of([gone.clone()].into());
        let answering = |refused| {
            let disk = b.disk.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                disk.refuses.store(refused, SeqCst);
                disk.answer();
            })
        };
        let answers = answering(false);
        let token = control.undoable(|| {}, || log.lock().unwrap().delete(&gone));
        let records = control.written(token).unwrap();
        assert!(!records.is_empty() && !log.lock().unwrap().state().mine.contains_key(&gone));
        answers.join().unwrap();
        // and what is typed before the undo waits too
        b.disk.hang();
        type_on(&mut log.lock().unwrap(), 9..11);
        let answers = answering(refused);
        let taken = control.take_out(&records, &rows);
        answers.join().unwrap();
        b.settled();
        // what was typed since, refused or not, is on the disk with it
        assert_eq!(taken, TakenBack::Done);
        for s in [&replay(&b.bytes()), log.lock().unwrap().state()] {
            assert!(s.mine.contains_key(&gone) && !s.buried.contains(&gone));
            assert!(s.word_uses.contains_key(&u16s("词5")) && s.mine.contains_key(&u16s("词8")));
            assert!(s.word_uses.contains_key(&u16s("词10")));
        }
    }
}

// @Uat("WD-126")
#[test]
fn a_record_refused_once_does_not_keep_a_later_removal_from_being_taken_back() {
    for (name, refused, taken_back) in [("a-few", 20..22, true), ("too-many", 20..9000, false)] {
        let b = Bench::new(&format!("take-out-after-{name}"));
        let mut log = b.open();
        type_on(&mut log, 0..5);
        b.settled();
        b.disk.refuses.store(true, SeqCst);
        for i in refused {
            log.record(word(i), &[], &[]);
            b.settled();
        }
        // deleted since: the refused record of it goes before that, not after it
        log.delete(&u16s("词21"));
        assert!(log.unwritten() > 2);
        b.disk.refuses.store(false, SeqCst);
        type_on(&mut log, 5..6);
        b.settled();
        type_on(&mut log, 6..9);
        assert_eq!(log.unwritten() > 0, !taken_back, "{name}");
        let gone = u16s("词3");
        let log = Arc::new(Mutex::new(log));
        let l = log.clone();
        let mut control = LearningControl::new(move || l.clone(), Arc::new(Noon(b.day.clone())));
        control.attach(&mut log.lock().unwrap());
        let rows = control.rows_of([gone.clone()].into());
        let token = control.undoable(|| {}, || log.lock().unwrap().delete(&gone));
        let records = control.written(token).unwrap();
        type_on(&mut log.lock().unwrap(), 9..11);
        let was = log.lock().unwrap().state().snapshot(0);
        let taken = control.take_out(&records, &rows);
        let shared = log;
        let mut log = shared.lock().unwrap();
        if !taken_back {
            // more than waits to be written: nothing is lost of it
            assert_eq!((taken, log.state().snapshot(0)), (TakenBack::Failed, was), "{name}");
            let same = &mut |bytes: &[u8], out: &mut Vec<u8>| {
                out.extend_from_slice(bytes);
                true
            };
            assert!(log.rewrite_whole(same).is_err(), "a restore");
            drop(log);
            assert!(control.clear_learned(true, &mut |_| {}).unwrap());
            let mut log = shared.lock().unwrap();
            type_on(&mut log, 10..11);
            assert_eq!((log.unwritten(), log.saving()), (0, true));
            assert!(log.rewrite_whole(same).unwrap() && log.state().word_uses.len() == 1);
            continue;
        }
        assert_eq!((taken, log.unwritten()), (TakenBack::Done, 0), "{name}");
        for s in [&replay(&b.bytes()), log.state()] {
            assert!(s.mine.contains_key(&gone) && !s.buried.contains(&gone));
            assert!(s.word_uses.contains_key(&u16s("词20")) && s.word_uses.contains_key(&u16s("词10")));
            assert!(!s.word_uses.contains_key(&u16s("词21")) && s.buried.contains(&u16s("词21")));
        }
    }
}

#[test]
fn a_write_refused_later_is_told_and_written_before_what_follows() {
    let b = Bench::new("refused");
    let mut log = b.open();
    b.disk.hang();
    b.disk.refuses.store(true, SeqCst);
    assert!(log.record(word(0), &[], &[]).is_some());
    assert_eq!((b.unkept.load(SeqCst), log.unwritten()), (0, 0));
    b.disk.answer();
    b.settled();
    assert_eq!((b.unkept.load(SeqCst), log.unwritten(), log.saving()), (1, 1, false));
    b.disk.refuses.store(false, SeqCst);
    log.record(word(1), &[], &[]);
    b.settled();
    assert_eq!((b.unkept.load(SeqCst), log.unwritten(), log.saving()), (1, 0, true));
    let on_disk = replay(&b.bytes());
    let texts =
        |s: &youmo_engine::learn::LearnState| [0, 1].map(|i| s.word_uses.contains_key(&u16s(&format!("词{i}"))));
    assert_eq!((texts(log.state()), texts(&on_disk)), ([true, true], [true, true]));
}

// a backup made on another thread meanwhile
// @Uat("PR-27")
#[test]
fn a_backup_as_the_file_is_given_what_it_lacked_has_each_record_once() {
    let b = Bench::new("backup");
    let opened: Arc<Opened> = Arc::default();
    let mut log = b.open_told(opened.clone());
    assert_eq!(opened.history().unwrap().unwrap(), b.bytes());
    b.disk.refuses.store(true, SeqCst);
    type_on(&mut log, 0..6);
    b.settled();
    b.disk.refuses.store(false, SeqCst);
    let lacked = log.unwritten();
    let begun = b.disk.begun.load(SeqCst);
    b.disk.hang();
    log.retry();
    // the first of them written, the next on its way
    b.disk.let_one();
    b.begun(begun + 2);
    let backup = std::thread::spawn(move || opened.history().unwrap().unwrap());
    std::thread::sleep(Duration::from_millis(50));
    b.disk.answer();
    let copy = backup.join().unwrap();
    b.settled();
    assert!(lacked > 6 && log.unwritten() == 0 && copy == b.bytes());
    assert!(replay(&copy).snapshot(0) == log.state().snapshot(0));
}

#[test]
fn no_more_typed_waits_for_the_disk_than_a_buffer_holds() {
    let b = Bench::new("full");
    let mut log = b.open();
    b.disk.hang();
    let mut n = 0;
    while log.unwritten() == 0 {
        log.record(word(n), &[], &[]);
        n += 1;
        assert!(n < 20_000, "nothing left out");
    }
    assert!(n > 2000, "{n}");
    assert_eq!(b.unkept.load(SeqCst), 1);
    b.disk.answer();
    b.settled();
    assert_eq!(replay(&b.bytes()).word_uses.len(), n - 1, "all before it");
    log.record(word(n), &[], &[]);
    b.settled();
    assert_eq!(replay(&b.bytes()).word_uses.len(), n);
}

/// Fifty words of day 0, to be folded any day after.
fn a_day_of_words(b: &Bench) {
    let mut log = b.open();
    for i in 0..50 {
        log.record(word(i), &[], &[]);
    }
    log.close();
    b.settled();
}

#[test]
fn a_new_days_first_key_does_not_wait_to_have_the_day_before_folded() {
    let b = Bench::new("new-day");
    let mut log = b.open_folding();
    log.record(word(0), &[], &[]);
    b.settled();
    b.disk.hang();
    log.record(word(1), &[], &[]);
    b.begun(2);
    b.day.store(3, SeqCst);
    let (answered, answer) = std::sync::mpsc::channel();
    let key = std::thread::spawn(move || {
        log.record(word(2), &[], &[]);
        answered.send(()).unwrap();
        log
    });
    let in_time = answer.recv_timeout(Duration::from_secs(5));
    b.disk.answer();
    let mut log = key.join().unwrap();
    assert!(in_time.is_ok(), "waited for the disk");
    b.settled();
    log.close();
    assert_eq!(b.has([0, 1, 2]), [true; 3]);
}

// the iPhone's keyboard suspended in the midst of a fold, its lock let go of: the app has the log
#[test]
fn a_fold_still_written_once_the_lock_is_let_go_of_goes_into_no_other_engines_file() {
    // its file not made yet, and made and being written
    for made in [false, true] {
        let b = Bench::new("let-go");
        a_day_of_words(&b);
        let old = b.next(1);
        old.folds.hang();
        let mut log = old.open_folding();
        old.folds.until(1);
        if made {
            old.folds.let_one();
            old.folds.until(2);
        }
        old.disk.hang();
        log.record(word(50), &[], &[]);
        old.begun(1);
        old.closed_late(log);
        // as StoreLock::let_go asks, again and again
        assert!(!old.queued.abandon(), "a write under way keeps the lock");
        old.disk.answer();
        old.settled();
        assert!(old.queued.abandon() && old.folding.busy() == 1, "let go of, the fold still written");
        let new = b.next(3);
        let mut log = new.open_folding();
        assert!(new.folding.settle(Duration::from_secs(20)));
        for i in 51..56 {
            log.record(word(i), &[], &[]);
        }
        log.close();
        new.settled();
        let left = b.bytes();
        old.folds.answer();
        assert!(old.folding.settle(Duration::from_secs(20)));
        assert!(b.bytes() == left, "written over by the one let go of, {made}");
        assert_eq!(b.has([0, 49, 50, 51, 55]), [true; 5]);
        assert_eq!(fs::read_dir(&b.dir).unwrap().count(), 1, "nothing left beside it");
    }
}

// Android's next engine, made once the last one's writes outlasted every wait
#[test]
fn an_engine_given_up_on_puts_no_fold_over_the_next_ones_log() {
    let b = Bench::new("given-up");
    a_day_of_words(&b);
    let old = b.next(3);
    let mut log = old.open_folding();
    assert!(old.folding.settle(Duration::from_secs(20)));
    old.disk.hang();
    log.record(word(50), &[], &[]);
    old.begun(1);
    log.record(word(51), &[], &[]);
    old.closed_late(log);
    let new = b.next(3);
    let mut log = new.open_folding();
    assert!(new.folding.settle(Duration::from_secs(20)));
    old.disk.answer();
    old.settled();
    for i in 52..57 {
        log.record(word(i), &[], &[]);
    }
    new.settled();
    // what the old one was writing is in the log, and what it had yet to write is not, and told
    assert_eq!(b.has([0, 50, 51, 52, 56]), [true, true, false, true, true]);
    assert_eq!((old.unkept.load(SeqCst), log.unwritten()), (1, 0));
    // folded with it in
    log.fold();
    log.close();
    assert_eq!(b.has([0, 50, 52, 56]), [true; 4]);
    assert!(new.errors.lock().unwrap().is_empty());
}

// the next one's fold in place first: the word being written goes to the file renamed over
#[test]
fn a_word_an_engine_given_up_on_wrote_too_late_is_told() {
    let b = Bench::new("too-late");
    a_day_of_words(&b);
    let old = b.next(3);
    let mut log = old.open_folding();
    old.disk.hang();
    log.record(word(50), &[], &[]);
    old.begun(1);
    old.closed_late(log);
    let new = b.next(3);
    let mut log = new.open_folding();
    log.record(word(51), &[], &[]);
    new.settled();
    log.fold();
    old.disk.answer();
    old.settled();
    log.record(word(52), &[], &[]);
    log.close();
    new.settled();
    assert_eq!(b.has([0, 50, 51, 52]), [true, false, true, true]);
    assert_eq!(old.unkept.load(SeqCst), 1);
}

#[test]
fn a_log_is_not_opened_nor_its_lock_let_go_of_between_a_folds_check_and_its_rename() {
    let b = Bench::new("rename");
    a_day_of_words(&b);
    let old = b.next(3);
    let mut log = old.open_folding();
    assert!(old.folding.settle(Duration::from_secs(20)));
    let written = old.folds.begun.load(SeqCst);
    old.folds.hang();
    log.record(word(50), &[], &[]);
    old.folds.until(written + 1);
    old.closed_late(log);
    assert!(!old.queued.abandon(), "the lock kept over the rename");
    let new = b.next(3);
    std::thread::scope(|s| {
        let opens = s.spawn(|| new.open_folding());
        std::thread::sleep(Duration::from_millis(200));
        assert!(!opens.is_finished(), "opened under the rename");
        old.folds.answer();
        let mut log = opens.join().unwrap();
        log.record(word(51), &[], &[]);
        log.close();
    });
    new.settled();
    assert_eq!(b.has([0, 50, 51]), [true; 3]);
}

#[test]
fn a_write_refused_an_engine_given_up_on_does_not_cut_the_next_ones_log() {
    let b = Bench::new("cut");
    a_day_of_words(&b);
    let old = b.next(0);
    let mut log = old.open_folding();
    old.disk.hang();
    log.record(word(50), &[], &[]);
    old.begun(1);
    old.closed_late(log);
    let new = b.next(0);
    let mut log = new.open_folding();
    log.record(word(51), &[], &[]);
    new.settled();
    let left = b.bytes();
    old.disk.refuses.store(true, SeqCst);
    old.disk.answer();
    old.settled();
    assert!(b.bytes() == left);
    assert_eq!(old.unkept.load(SeqCst), 1);
    log.close();
}

// no engine opens the log after it in this process
#[test]
fn a_fold_nobody_will_put_in_place_is_not_left_on_the_disk() {
    let b = Bench::new("left");
    a_day_of_words(&b);
    let old = b.next(3);
    old.folds.hang();
    let log = old.open_folding();
    old.folds.until(1);
    drop(log);
    old.folds.answer();
    assert!(old.folding.settle(Duration::from_secs(20)));
    assert_eq!(fs::read_dir(&b.dir).unwrap().count(), 1);
}

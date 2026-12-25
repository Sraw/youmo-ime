// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! When an opening folds `learn.log`, and that a kill at any step of a fold loses nothing.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use youmo_engine::learn::LearnRecord;
use youmo_engine::learn::clock::LearnClock;
use youmo_engine::learn::control::log_rewrites;
use youmo_engine::learn::imported::{Incoming, plan};
use youmo_engine::learn::log::{self, LearnLog, LogOptions};
use youmo_engine::learn::records::{FORMAT, Reader, encode};
use youmo_engine::platform::{LogFile, LogOutput, StdFile};
use youmo_engine::store::{Background, Executor, OpenAppend, RecordFormat};
use youmo_engine::text::{Text, u16s};

const DAY: i64 = 86_400_000;

struct Clock(AtomicI64);

impl LearnClock for Clock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
    fn offset(&self, _: i64) -> i32 {
        0
    }
}

#[derive(Default)]
struct Later(Mutex<Vec<Background>>);

impl Executor for Later {
    fn execute(&self, task: Background) -> Result<(), Background> {
        self.0.lock().unwrap().push(task);
        Ok(())
    }
}

impl Later {
    fn len(&self) -> usize {
        self.0.lock().unwrap().len()
    }
    fn run(&self) {
        let tasks = std::mem::take(&mut *self.0.lock().unwrap());
        tasks.into_iter().for_each(|t| t());
    }
}

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("youmo-learn-folds-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }
    fn log(&self) -> PathBuf {
        self.0.join("learn.log")
    }
    // as a store of a process gone names it
    fn next(&self) -> PathBuf {
        self.0.join("learn.log.0-0.compacting")
    }
    /// What a compaction wrote and none has put in place.
    fn compacting(&self) -> Option<PathBuf> {
        let mut there = fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().path());
        there.find(|p| p.to_string_lossy().ends_with(".compacting"))
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn open(path: &Path, clock: &Arc<Clock>) -> (LearnLog, Arc<Later>) {
    let later = Arc::new(Later::default());
    let options = LogOptions {
        background: Some(later.clone()),
        compact_at: 1000,
        on_error: Arc::new(|e| panic!("{e}")),
        ..Default::default()
    };
    let mut log = LearnLog::new(Some(Arc::new(StdFile::new(path))), clock.clone(), options);
    log.open();
    (log, later)
}

fn import(log: &mut LearnLog, batch: i32, words: usize) {
    let (chars, spelt) = (["八", "大", "他", "那", "拉"], ["ba", "da", "ta", "na", "la"]);
    let five = |i: usize, of: &[&str], by: &str| [i / 125, i / 25, i / 5, i].map(|n| of[n % 5]).join(by);
    let words: Vec<Incoming> = (0..words)
        .map(|i| Incoming {
            text: u16s(&format!("{}{batch}", five(i, &chars, ""))),
            reading: u16s(&five(i, &spelt, " ")),
            frequency: None,
        })
        .collect();
    log.imports(plan(batch, &u16s("a.txt"), 20_000, &words, &mut |_, _| false));
}

// what the log says, the snapshot's cut apart
fn rows(path: &Path) -> Vec<LearnRecord> {
    log::replay(&fs::read(path).unwrap()).snapshot(0)
}

#[test]
fn an_opening_folds_only_what_is_new() {
    let dir = Dir::new("opening");
    let clock = Arc::new(Clock(AtomicI64::new(1_765_000_000_000)));
    let (mut log, later) = open(&dir.log(), &clock);
    log.add_english(&u16s("youmo"), true);
    import(&mut log, 1, 300);
    // due by its size, but all of it is today's
    assert_eq!(1, later.len());
    later.run();
    log.close();
    let was = fs::read(dir.log()).unwrap();
    assert!(was.len() > 5000);
    let (mut log, later) = open(&dir.log(), &clock);
    assert_eq!(0, later.len(), "nothing to fold yet");
    log.close();
    assert_eq!(was, fs::read(dir.log()).unwrap());

    let before = rows(&dir.log());
    clock.0.fetch_add(2 * DAY, Ordering::SeqCst);
    let (mut log, later) = open(&dir.log(), &clock);
    assert_eq!(1, later.len(), "the day is over");
    later.run();
    log.close();
    assert_ne!(was, fs::read(dir.log()).unwrap());
    assert_eq!(before, rows(&dir.log()));

    for _ in 0..3 {
        let (mut log, later) = open(&dir.log(), &clock);
        assert_eq!(0, later.len(), "a snapshot past the size folded again");
        log.close();
    }
    // a small import after the snapshot waits, one as long as the snapshot does not
    let (mut log, later) = open(&dir.log(), &clock);
    import(&mut log, 2, 10);
    log.close();
    assert_eq!(0, later.len());
    let (mut log, later) = open(&dir.log(), &clock);
    assert_eq!(0, later.len());
    import(&mut log, 3, 600);
    assert_eq!(1, later.len());
    // killed before it was written: the next opening folds it
    let all = rows(&dir.log());
    std::mem::forget(log);
    let (mut log, later) = open(&dir.log(), &clock);
    assert_eq!(1, later.len());
    later.run();
    log.close();
    assert_eq!(all, rows(&dir.log()));
    assert_eq!(0, open(&dir.log(), &clock).1.len());
}

#[test]
fn a_kill_at_any_step_of_a_fold_loses_nothing() {
    let dir = Dir::new("kill");
    let clock = Arc::new(Clock(AtomicI64::new(1_765_000_000_000)));
    let (mut log, _) = open(&dir.log(), &clock);
    log.add_english(&u16s("one"), true);
    import(&mut log, 1, 300);
    log.close();
    clock.0.fetch_add(2 * DAY, Ordering::SeqCst);

    // each kill over the last one's files: not started, then cut short at each of these, then written whole
    let whole = {
        let (mut log, later) = open(&dir.log(), &clock);
        assert_eq!(1, later.len());
        log.add_english(&u16s("two"), true);
        // counted: twice if it were both folded and left in the tail
        log.record_english(&[], &u16s("two"), &u16s("two"), 0);
        std::mem::forget(log);
        let (log, later2) = open(&dir.log(), &clock);
        assert_eq!(1, later2.len());
        later2.run();
        std::mem::forget(log);
        fs::read(dir.compacting().unwrap()).unwrap()
    };
    let want = rows(&dir.log());
    let was = fs::read(dir.log()).unwrap();
    for cut in [0, 5, 8, 100, whole.len() / 2, whole.len() - 1, whole.len()] {
        fs::write(dir.next(), &whole[..cut]).unwrap();
        let (log, later) = open(&dir.log(), &clock);
        assert_eq!(1, later.len(), "killed at {cut}");
        assert_eq!(want, log.state().snapshot(0), "killed at {cut}");
        assert_eq!(was, fs::read(dir.log()).unwrap(), "killed at {cut}");
        std::mem::forget(log);
    }
    // in place, then killed: what was written while it ran is there too
    let (mut log, later) = open(&dir.log(), &clock);
    later.run();
    log.add_english(&u16s("three"), true);
    let live = log.state().snapshot(0);
    std::mem::forget(log);
    assert!(dir.compacting().is_none());
    let (mut log, later) = open(&dir.log(), &clock);
    assert_eq!((0, live), (later.len(), log.state().snapshot(0)));
    log.close();
}

#[test]
fn a_tail_begins_at_the_first_cut() {
    let dir = Dir::new("cuts");
    let clock = Arc::new(Clock(AtomicI64::new(1_765_000_000_000)));
    let (mut log, _) = open(&dir.log(), &clock);
    log.add_english(&u16s("one"), true);
    log.close();
    let minute = |days: i64| ((clock.now() + days * DAY) / 60_000) as i32;
    let mut first = Vec::new();
    assert!(log::fold(&fs::read(dir.log()).unwrap(), minute(1), &mut first).unwrap());
    // an old record, then another cut
    first.extend(encode(&LearnRecord::EnAdd { minute: minute(0), word: u16s("two"), on: true }));
    first.extend(encode(&LearnRecord::Cut));
    let mut second = Vec::new();
    assert!(log::fold(&first, minute(1), &mut second).unwrap(), "what is between them is to fold");
    assert_eq!(log::replay(&first).snapshot(0), log::replay(&second).snapshot(0));
}

// the batches' words held, gone ones too, and the live ones
fn held(log: &LearnLog) -> (usize, usize) {
    (log.state().imports.places(), log.state().imports.size as usize)
}

fn take_back(log: &mut LearnLog, batch: i32) -> bool {
    log.imports(vec![LearnRecord::ImportUndo { batch }]);
    log.purge_import(batch)
}

#[test]
fn an_import_taken_back_leaves_the_record_at_once() {
    for later_day in [false, true] {
        let dir = Dir::new(if later_day { "purge-later" } else { "purge" });
        let clock = Arc::new(Clock(AtomicI64::new(1_765_000_000_000)));
        let (mut log, later) = open(&dir.log(), &clock);
        log.add_english(&u16s("one"), true);
        import(&mut log, 1, 300);
        log.record_english(&[], &u16s("typed"), &u16s("typed"), 0);
        log.delete(&u16s("八八八八1"));
        later.run();
        log.close();
        if later_day {
            // the first list in the snapshot
            clock.0.fetch_add(2 * DAY, Ordering::SeqCst);
            let (mut log, later) = open(&dir.log(), &clock);
            later.run();
            log.close();
        }
        let (mut log, later) = open(&dir.log(), &clock);
        assert!(!log.purge_import(1), "still there: left as it is");
        let was = fs::read(dir.log()).unwrap();
        assert!(take_back(&mut log, 1));
        // the others as they were written, in their order
        let now = fs::read(dir.log()).unwrap();
        let (mut had, mut left) = (records(&was), records(&now));
        had.retain(|(r, _)| !import_of(r, 1));
        assert_eq!(had, left);
        left.retain(|(r, _)| import_of(r, 1));
        assert!(left.is_empty() && now.len() < was.len() / 4);
        assert!(!log.purge_import(1), "nothing left of it");
        import(&mut log, 2, 300);
        later.run();
        let want = log.state().snapshot(0);
        log.close();
        assert_eq!(want, rows(&dir.log()));
        // the keyboard, the next day: it holds the second list alone, and so does its fold
        clock.0.fetch_add(DAY, Ordering::SeqCst);
        let (mut log, later) = open(&dir.log(), &clock);
        assert_eq!((300, 300), held(&log));
        log.record_english(&[], &u16s("more"), &u16s("more"), 0);
        later.run();
        log.close();
        assert_eq!((300, 300), held(&open(&dir.log(), &clock).0));
    }
}

fn import_of(r: &Option<LearnRecord>, of: i32) -> bool {
    use LearnRecord::*;
    match r {
        Some(ImportBatch { id, .. } | BatchRow { id, .. }) => *id == of,
        Some(Imported { batch, .. } | ImportedRow { batch, .. } | ImportUndo { batch }) => *batch == of,
        _ => false,
    }
}

// each record of a log with its bytes
fn records(log: &[u8]) -> Vec<(Option<LearnRecord>, Vec<u8>)> {
    let (mut out, mut reader) = (Vec::new(), Reader::new());
    FORMAT.spans(log, &mut |from, to| {
        out.push((reader.decode(log[from + 4] as i8, &log[from + 5..to - 4]), log[from..to].to_vec()))
    });
    out
}

#[test]
fn a_word_another_batch_has_too_stays_when_the_first_is_taken_back() {
    let dir = Dir::new("both");
    let clock = Arc::new(Clock(AtomicI64::new(1_765_000_000_000)));
    let (mut log, _) = open(&dir.log(), &clock);
    for id in [1, 2] {
        log.imports(vec![
            LearnRecord::ImportBatch { id, file: u16s("a"), local_day: 1, count: 1 },
            LearnRecord::Imported { batch: id, order: 0, text: u16s("八"), reading: u16s("ba") },
        ]);
    }
    assert!(take_back(&mut log, 1));
    let of = |s: &youmo_engine::learn::state::LearnState| {
        (s.imports.size, s.imports.order(&u16s("八")) >> 32, s.imports.batches().len())
    };
    let read = || log::replay(&fs::read(dir.log()).unwrap());
    assert_eq!([of(log.state()), of(&read())], [(1, 2, 1); 2]);
    assert!(take_back(&mut log, 2));
    log.close();
    assert_eq!(0, read().imports.size);
}

#[test]
fn a_kill_at_any_step_of_a_purge_loses_nothing_and_brings_nothing_back() {
    let dir = Dir::new("purge-kill");
    let clock = Arc::new(Clock(AtomicI64::new(1_765_000_000_000)));
    let (mut log, _) = open(&dir.log(), &clock);
    log.add_english(&u16s("one"), true);
    import(&mut log, 1, 200);
    import(&mut log, 2, 100);
    log.imports(vec![LearnRecord::ImportUndo { batch: 1 }]);
    log.close();
    let (want, was) = (rows(&dir.log()), fs::read(dir.log()).unwrap());
    let mut whole = Vec::new();
    assert!(log_rewrites::without_import(&was, 1, &mut whole));
    for cut in [0, 5, 8, 100, whole.len() / 2, whole.len() - 1, whole.len()] {
        fs::write(dir.next(), &whole[..cut]).unwrap();
        let (log, _) = open(&dir.log(), &clock);
        assert_eq!((want.clone(), &was), (log.state().snapshot(0), &fs::read(dir.log()).unwrap()), "killed at {cut}");
        std::mem::forget(log);
    }
    // in place, then killed: what was written after it is there too
    let (mut log, _) = open(&dir.log(), &clock);
    assert!(log.purge_import(1));
    assert_eq!((want, &whole), (rows(&dir.log()), &fs::read(dir.log()).unwrap()));
    log.add_english(&u16s("two"), true);
    let live = log.state().snapshot(0);
    std::mem::forget(log);
    let (log, _) = open(&dir.log(), &clock);
    assert_eq!((live, (100, 100)), (log.state().snapshot(0), held(&log)));
    assert!(dir.compacting().is_none());
}

/// A disk with [left] bytes of room.
struct Room {
    file: Box<dyn LogOutput>,
    left: Arc<AtomicI64>,
}

impl Write for Room {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.left.load(Ordering::SeqCst) < b.len() as i64 {
            return Err(io::Error::other("disk full"));
        }
        self.left.fetch_sub(b.len() as i64, Ordering::SeqCst);
        self.file.write(b)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

impl LogOutput for Room {
    fn sync(&mut self) -> io::Result<()> {
        self.file.sync()
    }
}

#[test]
fn an_import_refused_is_not_done_and_a_small_one_after_it_is_written() {
    let dir = Dir::new("room");
    let room = Arc::new(AtomicI64::new(400));
    let append: OpenAppend = Box::new(move |f: &dyn LogFile| {
        Ok(Box::new(Room { file: f.append()?, left: room.clone() }) as Box<dyn LogOutput>)
    });
    let clock = Arc::new(Clock(AtomicI64::new(20_000 * DAY)));
    let options = LogOptions { open_append: Some(append), ..Default::default() };
    let mut log = LearnLog::new(Some(Arc::new(StdFile::new(dir.log()))), clock, options);
    log.open();
    import(&mut log, 1, 200);
    assert!(!log.saving() && log.state().imports.size == 0);
    import(&mut log, 2, 1);
    assert_eq!((log.saving(), log.unwritten(), log.state().imports.size), (true, 0, 1));
    log.close();
    assert_eq!(log::replay(&fs::read(dir.log()).unwrap()).imports.size, 1);
}

#[test]
fn a_log_damaged_since_it_was_opened_is_not_written_anew() {
    let dir = Dir::new("damaged");
    let clock = Arc::new(Clock(AtomicI64::new(20_000 * DAY)));
    let errors = Arc::new(AtomicI64::new(0));
    let open = || {
        let e = errors.clone();
        let on_error = Arc::new(move |_| {
            e.fetch_add(1, Ordering::SeqCst);
        });
        let mut log = LearnLog::new(
            Some(Arc::new(StdFile::new(dir.log()))),
            clock.clone(),
            LogOptions { on_error, fold_daily: false, ..Default::default() },
        );
        log.open();
        log
    };
    let mut log = open();
    import(&mut log, 1, 3);
    import(&mut log, 2, 3);
    log.imports(vec![LearnRecord::ImportUndo { batch: 1 }]);
    let mut bytes = fs::read(dir.log()).unwrap();
    // in the first record's fields
    bytes[RecordFormat::HEADER_SIZE + 6] ^= 1;
    fs::write(dir.log(), &bytes).unwrap();
    assert!(!log.purge_import(1) && log.check_rewrites().is_err());
    clock.0.fetch_add(400 * DAY, Ordering::SeqCst);
    log.fold();
    assert_eq!(errors.load(Ordering::SeqCst), 2);
    assert!(fs::read(dir.log()).unwrap() == bytes, "as it was");
    log.close();

    let mut log = open();
    assert_eq!(held(&log).1, 3, "the records past the damage");
    log.fold();
    assert!(log.check_rewrites().is_ok());
    // a last record torn goes, as at an open
    let whole = fs::read(dir.log()).unwrap();
    fs::write(dir.log(), [&whole[..], &[0, 0, 0, 9, 1]].concat()).unwrap();
    assert!(log.check_rewrites().is_ok());
    log.close();
}

#[test]
fn what_the_disk_refused_is_not_dropped_for_a_damaged_log() {
    let dir = Dir::new("refused-damaged");
    let room = Arc::new(AtomicI64::new(400));
    let append: OpenAppend = Box::new(move |f: &dyn LogFile| {
        Ok(Box::new(Room { file: f.append()?, left: room.clone() }) as Box<dyn LogOutput>)
    });
    let clock = Arc::new(Clock(AtomicI64::new(20_000 * DAY)));
    let options = LogOptions { open_append: Some(append), ..Default::default() };
    let mut log = LearnLog::new(Some(Arc::new(StdFile::new(dir.log()))), clock, options);
    log.open();
    import(&mut log, 1, 2);
    let words: Vec<Text> = (0..100).map(|i| u16s(&format!("甲{i}"))).collect();
    log.delete_all(&words);
    assert!(log.unwritten() > 0);
    let whole = fs::read(dir.log()).unwrap();
    let live = log.state().snapshot(0);
    let same = &mut |bytes: &[u8], out: &mut Vec<u8>| {
        out.extend_from_slice(bytes);
        true
    };
    for at in [0, RecordFormat::HEADER_SIZE + 6] {
        let mut bytes = whole.clone();
        bytes[at] ^= 1;
        fs::write(dir.log(), &bytes).unwrap();
        assert!(log.rewrite(same).is_err());
        assert!(log.state().snapshot(0) == live);
    }
    fs::write(dir.log(), &whole).unwrap();
    assert!(log.rewrite(same).unwrap());
    assert!(log.state().snapshot(0) == live && log.unwritten() > 0);
}

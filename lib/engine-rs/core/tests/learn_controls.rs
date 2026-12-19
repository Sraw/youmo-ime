// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's controls over the learning record where the goldens' sessions do not go: a disk that refuses writes or
//! reads, and a clear killed half way.

use std::io::{self, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use youmo_engine::learn::clock::{LearnClock, MINUTE};
use youmo_engine::learn::control::learning_control::{ALL, Files, SharedLog, TakenBack};
use youmo_engine::learn::control::log_rewrites;
use youmo_engine::learn::control::{LearningControl, Span};
use youmo_engine::learn::record::{kinds, words};
use youmo_engine::learn::records::{FORMAT, encode};
use youmo_engine::learn::{Code, LearnLog, LearnRecord, LearnState, LogOptions, Row, log};
use youmo_engine::platform::{LogFile, LogOutput, StdFile};
use youmo_engine::store::EMPTIED;
use youmo_engine::text::{Text, u16s};

/// 2026-10-20 10:00 in UTC+8.
const START: i64 = 1_792_461_600_000;

struct Clock(AtomicI64);

impl Clock {
    fn new() -> Arc<Clock> {
        Arc::new(Clock(AtomicI64::new(START)))
    }

    fn minutes(&self, n: i64) {
        self.0.fetch_add(n * MINUTE, Ordering::SeqCst);
    }
}

impl LearnClock for Clock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn offset(&self, _: i64) -> i32 {
        8 * 3_600_000
    }
}

struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("youmo-learn-controls-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    fn file(&self, name: &str) -> Arc<dyn LogFile> {
        Arc::new(StdFile::new(self.0.join(name)))
    }

    fn made(&self, name: &str) -> Arc<dyn LogFile> {
        let f = self.file(name);
        assert!(f.create_new().unwrap());
        f
    }

    fn log(&self) -> Vec<u8> {
        std::fs::read(self.0.join(log::FILE)).unwrap()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What fails of the record's disk, as a phone's would.
#[derive(Default)]
struct Disk {
    full: AtomicBool,
    unreadable: AtomicBool,
    refuse_opens: AtomicBool,
    refuse_next_write: AtomicBool,
    not_cut_back: AtomicBool,
    killed_at_rename: AtomicBool,
    /// Killed at this many changes of its files from now; 0: not.
    kill_in: AtomicUsize,
}

impl Disk {
    fn changes(&self) {
        let left = self.kill_in.load(Ordering::SeqCst);
        self.kill_in.store(left.saturating_sub(1), Ordering::SeqCst);
        assert!(left != 1, "killed");
    }
}

fn on(flag: &AtomicBool) -> bool {
    flag.load(Ordering::SeqCst)
}

fn set(flag: &AtomicBool, to: bool) {
    flag.store(to, Ordering::SeqCst);
}

fn refused<T>() -> io::Result<T> {
    Err(io::Error::other("refused"))
}

struct OnDisk {
    real: Arc<dyn LogFile>,
    disk: Arc<Disk>,
}

struct Appended {
    real: Box<dyn LogOutput>,
    disk: Arc<Disk>,
}

impl Write for Appended {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if on(&self.disk.full) || self.disk.refuse_next_write.swap(false, Ordering::SeqCst) {
            return refused();
        }
        self.real.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.real.flush()
    }
}

impl LogOutput for Appended {
    fn sync(&mut self) -> io::Result<()> {
        self.real.sync()
    }
}

impl LogFile for OnDisk {
    fn name(&self) -> String {
        self.real.name()
    }
    fn exists(&self) -> bool {
        self.real.exists()
    }
    fn taken(&self) -> bool {
        self.real.taken()
    }
    fn length(&self) -> u64 {
        self.real.length()
    }
    fn read(&self) -> io::Result<Vec<u8>> {
        if on(&self.disk.unreadable) { refused() } else { self.real.read() }
    }
    fn read_prefix(&self, length: usize) -> io::Result<Vec<u8>> {
        self.real.read_prefix(length)
    }
    fn last_modified(&self) -> i64 {
        self.real.last_modified()
    }
    fn set_last_modified(&self, time: i64) -> bool {
        self.real.set_last_modified(time)
    }
    fn create(&self) -> io::Result<Box<dyn LogOutput>> {
        self.disk.changes();
        if on(&self.disk.full) { refused() } else { self.real.create() }
    }
    fn append(&self) -> io::Result<Box<dyn LogOutput>> {
        if on(&self.disk.refuse_opens) {
            return refused();
        }
        Ok(Box::new(Appended { real: self.real.append()?, disk: self.disk.clone() }))
    }
    fn truncate(&self, length: u64) -> io::Result<()> {
        if on(&self.disk.not_cut_back) { refused() } else { self.real.truncate(length) }
    }
    fn rename_to(&self, dest: &dyn LogFile) -> bool {
        assert!(!on(&self.disk.killed_at_rename), "killed");
        self.disk.changes();
        self.real.rename_to(dest)
    }
    fn delete(&self) -> bool {
        self.disk.changes();
        self.real.delete()
    }
    fn create_new(&self) -> io::Result<bool> {
        self.real.create_new()
    }
    fn mkdirs(&self) {
        self.real.mkdirs();
    }
    fn beside(&self, suffix: &str) -> Arc<dyn LogFile> {
        Arc::new(OnDisk { real: self.real.beside(suffix), disk: self.disk.clone() })
    }
    fn path(&self) -> String {
        self.real.path()
    }
}

fn corrected(keys: &str, text: &str, reading: &str, prev: &str, origin: i32) -> Vec<Row> {
    vec![Row {
        flags: Row::PICK | Row::WHOLE | Row::CORRECTED,
        code: Code::new(u16s(kinds::FULL), u16s(keys)),
        prev: u16s(prev),
        words: words(text, reading),
        how: Row::HOW_PICKED,
        origin,
        shown: Text::new(),
    }]
}

// the state's rows, the cut apart
fn dump(state: &LearnState) -> Vec<LearnRecord> {
    state.snapshot(0)
}

fn uses(state: &LearnState, text: &str) -> i32 {
    let text = u16s(text);
    state.stats().iter().filter(|(k, _)| k.text == text).map(|(_, s)| s.uses.sum_from(i32::MIN)).sum()
}

/// A record on a [Disk] with its control, and what each told.
struct Scene {
    dir: Dir,
    disk: Arc<Disk>,
    clock: Arc<Clock>,
    log: SharedLog,
    control: LearningControl,
    told: Arc<AtomicUsize>,
}

impl Scene {
    fn new() -> Scene {
        Scene::opened(Disk::default())
    }

    fn opened(disk: Disk) -> Scene {
        let (dir, clock, disk) = (Dir::new(), Clock::new(), Arc::new(disk));
        let file = Arc::new(OnDisk { real: dir.file(log::FILE), disk: disk.clone() });
        let options = LogOptions { compact_at: 1 << 30, ..Default::default() };
        let mut log = LearnLog::new(Some(file), clock.clone(), options);
        log.open();
        let log = Arc::new(Mutex::new(log));
        let (shared, told) = (log.clone(), Arc::new(AtomicUsize::new(0)));
        let count = told.clone();
        let control = LearningControl::new(move || shared.clone(), clock.clone()).on_error(move |_| {
            count.fetch_add(1, Ordering::SeqCst);
        });
        control.attach(&mut log.lock().unwrap());
        Scene { dir, disk, clock, log, control, told }
    }

    // 指导 in the file
    fn guided() -> Scene {
        let s = Scene::new();
        s.guide();
        s
    }

    fn log(&self) -> std::sync::MutexGuard<'_, LearnLog> {
        self.log.lock().unwrap()
    }

    fn learn(&self, rows: Vec<Row>) -> i64 {
        self.log().record(rows, &[], &[]).unwrap().seq
    }

    // 指导 corrected to after 老师
    fn guide(&self) -> i64 {
        self.learn(corrected("zhidao", "指导", "zhi dao", "老师", Row::DICTIONARY))
    }

    fn until(&self) {
        self.learn(corrected("zhidao", "直到", "zhi dao", "一直", Row::DICTIONARY));
    }

    fn clicked(&self) {
        self.learn(corrected("dl", "点了", "dian le", "我", Row::NONE));
    }

    fn full(&self, full: bool) {
        set(&self.disk.full, full);
    }

    fn forget(&mut self, text: &str) -> i64 {
        let log = self.log.clone();
        let token = self.control.undoable(|| {}, || log.lock().unwrap().forget(&u16s(text)));
        assert_eq!(uses(self.log().state(), text), 0);
        token
    }

    // 指导 forgotten with the file taking it, 点了 with the disk full
    fn forget_in_part(&mut self) -> i64 {
        let (log, disk) = (self.log.clone(), self.disk.clone());
        self.control.undoable(
            || {},
            || {
                log.lock().unwrap().forget(&u16s("指导"));
                set(&disk.full, true);
                log.lock().unwrap().forget(&u16s("点了"));
            },
        )
    }

    fn state(&self) -> Vec<LearnRecord> {
        dump(self.log().state())
    }

    fn filed(&self) -> LearnState {
        log::replay(&self.dir.log())
    }

    // 指导's uses in memory and in the file
    fn uses(&self) -> (i32, i32) {
        (uses(self.log().state(), "指导"), uses(&self.filed(), "指导"))
    }

    fn told(&self) -> usize {
        self.told.load(Ordering::SeqCst)
    }

    // no rewrite: the file as it was, nothing said, and not twice
    fn taken_back_in_memory(&mut self, token: i64, why: &str) {
        let written = self.dir.log();
        assert_eq!(self.control.take_back(token), TakenBack::Done, "{why}");
        assert_eq!(self.uses(), (1, 1), "{why}");
        assert!(written == self.dir.log(), "{why}: the file");
        assert_eq!(self.control.take_back(token), TakenBack::Gone, "{why}: twice");
        assert_eq!(self.told(), 0, "{why}");
    }

    // the state and the file as the act left them; [told]: whether the disk is said to have failed
    fn not_taken_back(&mut self, token: i64, expected: TakenBack, why: &str) {
        let (state, written) = (self.state(), self.dir.log());
        assert_eq!(self.control.take_back(token), expected, "{why}");
        assert!(state == self.state(), "{why}: the state");
        assert!(written == self.dir.log(), "{why}: the file");
        let told = (expected == TakenBack::Failed) as usize;
        assert_eq!(self.told(), told, "{why}");
        assert_eq!(self.control.take_back(token), TakenBack::Gone, "{why}: twice");
        assert_eq!(self.told(), told, "{why}: told once");
    }
}

#[test]
fn a_clear_of_a_record_that_stopped_taking_writes_fails_with_no_backup_told_to_go() {
    for not_cut_back in [false, true] {
        for recent in [true, false] {
            let why = format!("not cut back {not_cut_back}, the recent {recent}");
            let mut s = Scene::guided();
            set(if not_cut_back { &s.disk.not_cut_back } else { &s.disk.refuse_opens }, true);
            set(&s.disk.refuse_next_write, true);
            s.guide();
            assert!(!s.log().saving(), "{why}");
            let mut told = Vec::new();
            let cleared = if recent {
                s.control.clear_recent(Span::TenMinutes, &mut |m| told.push(m)).map(|_| ())
            } else {
                s.control.clear_learned(false, &mut |m| told.push(m)).map(|_| ())
            };
            assert!(cleared.is_err(), "{why}");
            assert_eq!(s.uses(), (2, 1), "{why}: nothing cleared");
            assert_eq!(told, Vec::<i32>::new(), "{why}");
        }
    }
}

#[test]
fn a_clear_of_a_span_the_disk_refused_takes_it_from_memory_too() {
    // (what was typed half an hour before the clear and within its ten minutes: whether the file took each, whether
    // the user model is told)
    for (before, since, hears) in [
        (&[true][..], &[false][..], true),
        (&[true], &[true, false], true),
        // one refused before the span goes too: it would not outlast the process
        (&[true, false], &[false], true),
        (&[true], &[], false),
    ] {
        let why = format!("{before:?} {since:?}");
        let mut s = Scene::new();
        let typed = |kept: &[bool]| {
            let seqs: Vec<i64> = kept
                .iter()
                .map(|&k| {
                    s.full(!k);
                    s.guide()
                })
                .collect();
            s.full(false);
            seqs
        };
        let first = typed(before)[0];
        s.clock.minutes(30);
        typed(since);
        let heard = Arc::new(AtomicUsize::new(0));
        let h = heard.clone();
        s.log().listener = Some(Box::new(move |_| {
            h.fetch_add(1, Ordering::SeqCst);
        }));
        assert!(s.control.clear_recent(Span::TenMinutes, &mut |_| {}).unwrap().is_some(), "{why}");
        assert_eq!(s.uses(), (1, 1), "{why}");
        assert_eq!(heard.load(Ordering::SeqCst), hears as usize, "{why}: the user model told");
        assert!(!s.log().undo(first), "{why}: no commit before is taken back");
    }
}

#[test]
fn a_forget_the_file_never_took_is_taken_back_in_memory() {
    let mut s = Scene::guided();
    s.full(true);
    let token = s.forget("指导");
    assert!(!s.log().saving() && s.log().takes_rewrites());
    assert_eq!(s.uses(), (0, 1), "forgotten in memory alone");
    s.taken_back_in_memory(token, "the storage full");
    let token = s.forget("指导");
    s.taken_back_in_memory(token, "a second one");

    let mut s = Scene::guided();
    set(&s.disk.refuse_opens, true);
    set(&s.disk.refuse_next_write, true);
    let token = s.forget("指导");
    assert!(!s.log().takes_rewrites());
    s.taken_back_in_memory(token, "the record stopped");
}

#[test]
fn a_forget_is_not_taken_back_where_the_disk_still_refuses() {
    let mut s = Scene::guided();
    let token = s.forget("指导");
    assert_eq!(s.uses(), (0, 0));
    s.full(true);
    s.not_taken_back(token, TakenBack::Failed, "written, the storage full at the rewrite without it");
    assert!(s.log().takes_rewrites(), "once there is room");

    let mut s = Scene::guided();
    s.full(true);
    let token = s.forget("指导");
    set(&s.disk.unreadable, true);
    assert_eq!(s.control.take_back(token), TakenBack::Failed, "the file does not read");
    assert_eq!((uses(s.log().state(), "指导"), s.told()), (0, 1));
    assert_eq!(s.control.take_back(token), TakenBack::Gone);

    let mut s = Scene::guided();
    s.clicked();
    let token = s.forget_in_part();
    s.not_taken_back(token, TakenBack::Failed, "written in part, the storage still full");
}

#[test]
fn an_act_the_file_took_in_part_is_taken_back_whole() {
    let mut s = Scene::guided();
    s.clicked();
    let token = s.forget_in_part();
    s.full(false);
    assert_eq!(s.uses(), (0, 0));
    assert_eq!(s.control.take_back(token), TakenBack::Done);
    assert_eq!(s.uses(), (1, 1));
    assert!(s.state() == dump(&s.filed()), "the forget refused is gone with the rewrite");
    assert_eq!(s.told(), 0);
}

#[test]
fn taking_an_act_back_never_drops_what_else_the_disk_refused() {
    // a word on the disk deleted, nothing else unwritten
    let mut s = Scene::guided();
    s.clicked();
    s.full(true);
    let token = s.forget("指导");
    s.taken_back_in_memory(token, "nothing else unwritten");

    let mut s = Scene::guided();
    s.clicked();
    s.full(true);
    s.guide();
    s.until();
    let token = s.forget("直到");
    s.not_taken_back(token, TakenBack::Gone, "learned and deleted, the disk full all along");
    assert_eq!(s.uses(), (2, 1));
    assert_eq!(uses(s.log().state(), "直到"), 0, "the file has none of it to bring back");

    let mut s = Scene::guided();
    s.clicked();
    s.full(true);
    let token = s.forget("点了");
    let hears = s.log().appended.take();
    s.guide();
    s.log().appended = hears;
    s.not_taken_back(token, TakenBack::Gone, "another learned after, the act still the last");
    assert_eq!(s.uses(), (2, 1));

    let mut s = Scene::guided();
    s.clicked();
    s.full(true);
    s.until();
    s.full(false);
    let token = s.forget_in_part();
    s.full(false);
    s.not_taken_back(token, TakenBack::Gone, "taken in part, another learned in memory before");
    assert_eq!(uses(s.log().state(), "直到"), 1);
}

#[test]
fn what_is_unwritten_is_counted_a_record_and_anew_once_the_state_is_the_files() {
    let mut s = Scene::guided();
    s.clicked();
    s.full(true);
    s.guide();
    s.full(false);
    let token = s.forget("点了");
    assert_eq!(s.log().unwritten(), 1);
    assert_eq!(s.control.take_back(token), TakenBack::Done);
    assert!(s.state() == dump(&s.filed()));
    assert_eq!((s.uses(), s.log().unwritten()), ((1, 1), 0));
    s.full(true);
    let token = s.forget("指导");
    s.taken_back_in_memory(token, "after the rewrite");

    let mut s = Scene::guided();
    s.full(true);
    let imported = |order, text: &str, reading: &str| LearnRecord::Imported {
        batch: 1,
        order,
        text: u16s(text),
        reading: u16s(reading),
    };
    let batch = vec![
        LearnRecord::ImportBatch { id: 1, file: u16s("a.txt"), local_day: 20_000, count: 2 },
        imported(0, "鲸园", "jing yuan"),
        imported(1, "汪小明", "wang xiao ming"),
    ];
    let log = s.log.clone();
    let token = s.control.undoable(|| {}, || log.lock().unwrap().imports(batch));
    assert_eq!(s.log().unwritten(), 3);
    assert!(s.state() != dump(&s.filed()), "the batch in the state");
    assert_eq!(s.control.take_back(token), TakenBack::Done);
    assert!(s.state() == dump(&s.filed()));
    assert_eq!(s.told(), 0);
}

#[test]
fn an_act_with_an_opposite_is_taken_back_whatever_is_unwritten() {
    type Act = fn(&mut LearnLog);
    let acts: [(&str, Act); 3] = [
        ("固定首位", |l| {
            l.pin(&Code::new(u16s(kinds::FULL), u16s("zhidao")), &u16s("指导"), &u16s("zhi dao"), true)
        }),
        ("不再联想", |l| l.no_predict(&u16s("老师"), &u16s("指导"), true)),
        ("a table's block", |l| {
            let (im, code, text) = (u16s("engine-wbx"), u16s("wqiy"), u16s("你"));
            l.event(|minute, _| LearnRecord::TableBlock { minute, im, code, text, on: true });
        }),
    ];
    for (why, act) in acts {
        let mut s = Scene::guided();
        s.full(true);
        s.clicked();
        let before = s.state();
        let log = s.log.clone();
        let token = s.control.undoable(|| {}, || act(&mut log.lock().unwrap()));
        assert!(before != s.state(), "{why}: the act in the state");
        assert_eq!(s.control.take_back(token), TakenBack::Done, "{why}");
        assert!(before == s.state(), "{why}: what was learned in memory kept");
        assert_eq!(s.told(), 0, "{why}");
    }
}

#[test]
fn a_record_whose_file_did_not_open_takes_no_rewrite_and_no_act_back() {
    let copied = |s: &Scene| {
        s.log()
            .rewrite(&mut |bytes, out| {
                out.extend_from_slice(bytes);
                true
            })
            .unwrap()
    };
    let mut s = Scene::opened(Disk { refuse_opens: AtomicBool::new(true), ..Default::default() });
    assert!(!s.log().on_disk() && !s.log().takes_rewrites());
    assert!(!copied(&s));
    s.guide();
    let learned = s.state();
    let token = s.forget("指导");
    let forgotten = s.state();
    assert!(learned != forgotten);
    assert_eq!(s.control.take_back(token), TakenBack::Gone);
    assert!(forgotten == s.state(), "still deleted");
    assert_eq!((s.told(), s.log().unwritten()), (0, 0));
    let (old, log, mut told) = (s.dir.made("pinyin.user"), s.log.clone(), Vec::new());
    let files = vec![old.clone()];
    let mut control = LearningControl::new(move || log.clone(), s.clock.clone()).legacy(move |_| files.clone());
    assert!(!control.clear_learned(false, &mut |m| told.push(m)).unwrap());
    assert!(told.is_empty() && old.exists(), "the backups and the older builds' files kept");

    let s = Scene::guided();
    assert!(copied(&s) && s.log().takes_rewrites());
    s.log().close();
    // as one that did not open, till it is opened again
    assert!(!s.log().takes_rewrites() && !copied(&s));
}

#[test]
fn a_killed_clear_is_finished_as_the_clear_it_was() {
    // (set aside when killed, gone after, still there) of the older builds' two files, two tables' logs not yet
    // read into the record, and the copies of a damaged record
    let (pinyin, english, wubi, cangjie) = ("pinyin.user", "english.user", "wubi.log", "cangjie.log");
    let (copy, other) = ("learn.log.unreadable", "learn.log.unreadable.1");
    for (aside, gone, kept) in [
        (&[pinyin][..], &[pinyin, english, copy, other][..], &[wubi, cangjie][..]),
        (&[wubi], &[pinyin, english, wubi, cangjie, copy, other], &[]),
        // the copies are set aside last, so one alone aside is a shorter span's
        (&[copy], &[copy, other], &[pinyin, english, wubi, cangjie]),
        (&[], &[], &[pinyin, english, wubi, cangjie, copy, other]),
    ] {
        let dir = Dir::new();
        let files: Files = [pinyin, english, wubi, cangjie, copy, other].iter().map(|n| dir.made(n)).collect();
        for name in aside {
            assert!(dir.file(name).rename_to(&*dir.file(name).beside(".cleared")));
        }
        let clock = Clock::new();
        let log = Arc::new(Mutex::new(LearnLog::new(None, clock.clone(), LogOptions::default())));
        let (legacy, copies): (Files, Files) = (files[..4].to_vec(), files[4..].to_vec());
        let control = LearningControl::new(move || log.clone(), clock)
            .legacy(move |all| if all { legacy.clone() } else { legacy[..2].to_vec() })
            .copies(move || copies.clone())
            .on_error(|e| panic!("{e}"));
        assert_eq!(control.resume_drop(), !aside.is_empty(), "{aside:?}");
        control.finish_drop();
        for name in gone {
            assert!(!dir.file(name).exists() && !dir.file(name).beside(".cleared").exists(), "{aside:?}: {name}");
        }
        for name in kept {
            assert!(dir.file(name).exists(), "{aside:?}: {name}");
        }
        assert!(!control.resume_drop(), "{aside:?}: finished");
    }
}

#[test]
fn a_whole_clear_killed_half_way_is_finished_with_the_tables_logs() {
    let mut s = Scene::guided();
    let (pinyin, wubi) = (s.dir.made("pinyin.user"), s.dir.made("wubi.log"));
    let disk = Arc::new(Disk::default());
    set(&disk.killed_at_rename, true);
    let killing: Arc<dyn LogFile> = Arc::new(OnDisk { real: pinyin.clone(), disk });
    let legacy = |pinyin: Arc<dyn LogFile>| {
        let wubi = wubi.clone();
        move |all: bool| if all { vec![pinyin.clone(), wubi.clone()] } else { vec![pinyin.clone()] }
    };
    let control = |s: &Scene, pinyin: Arc<dyn LogFile>| {
        let log = s.log.clone();
        LearningControl::new(move || log.clone(), s.clock.clone()).legacy(legacy(pinyin))
    };
    let mut clearing = control(&s, killing);
    assert!(catch_unwind(AssertUnwindSafe(|| clearing.clear_learned(true, &mut |_| {}))).is_err());
    // the table's log was set aside before pinyin's, so this is told from a shorter clear
    s.control = control(&s, pinyin.clone());
    assert!(s.control.resume_drop());
    s.control.finish_drop();
    for f in [&pinyin, &wubi] {
        assert!(!f.exists() && !f.beside(".cleared").exists(), "{}", f.name());
    }
}

#[test]
fn a_record_in_memory_is_cleared_of_what_was_learned_but_not_by_time() {
    let clock = Clock::new();
    let mut log = LearnLog::new(None, clock.clone(), LogOptions::default());
    log.open();
    let log = Arc::new(Mutex::new(log));
    let shared = log.clone();
    let mut control = LearningControl::new(move || shared.clone(), clock);
    control.attach(&mut log.lock().unwrap());
    let guide = || log.lock().unwrap().record(corrected("zhidao", "指导", "zhi dao", "", 0), &[], &[]);
    let guided = || uses(log.lock().unwrap().state(), "指导");
    guide();
    assert!(control.clear_recent(Span::Hour, &mut |_| {}).unwrap().is_none());
    assert_eq!(guided(), 1);
    let token = control.undoable(|| {}, || log.lock().unwrap().forget(&u16s("指导")));
    assert!(!control.undo(token));
    guide();
    let dz = Code::new(u16s(kinds::FULL), u16s("dz"));
    log.lock().unwrap().pin(&dz, &u16s("地址"), &u16s("di zhi"), true);
    let mut told = Vec::new();
    assert!(control.clear_learned(false, &mut |m| told.push(m)).unwrap());
    assert_eq!((guided(), log.lock().unwrap().state().pins.len()), (0, 1));
    assert!(told.is_empty(), "no backups are made of one in memory");
}

// killed between the two, a backup made meanwhile would bring back what the clear took
#[test]
fn the_backups_go_before_the_log_is_written_anew() {
    let mut s = Scene::guided();
    let (file, written) = (s.dir.file(log::FILE), s.dir.log());
    let now = s.clock.now();
    let mut told = Vec::new();
    let mut unwritten = |from: i32| {
        told.push(from);
        assert!(file.read().unwrap() == written);
    };
    assert!(s.control.clear_recent(Span::TenMinutes, &mut unwritten).unwrap().is_some());
    assert_eq!(s.uses(), (0, 0));
    assert_eq!(told, [(now / MINUTE) as i32 - 10]);

    s.guide();
    let written = s.dir.log();
    let mut told = Vec::new();
    let mut unwritten = |from: i32| {
        told.push(from);
        assert!(file.read().unwrap() == written);
    };
    assert!(s.control.clear_learned(false, &mut unwritten).unwrap());
    assert_eq!(told, [ALL]);
}

// @Uat("WD-70")
#[test]
fn a_word_put_back_is_taken_back_and_cleared_as_the_users_act() {
    let mut s = Scene::new();
    let shi = Code::new(u16s(kinds::FULL), u16s("shi"));
    let demoted = |s: &Scene| {
        let of = |state: &LearnState| state.demoted.get(&shi).cloned().unwrap_or_default();
        let live = of(s.log().state());
        assert_eq!(live, of(&s.filed()));
        live == [words("是", "shi")]
    };
    let log = s.log.clone();
    let put_back = |on: bool| log.lock().unwrap().demote(&shi, &u16s("是"), &u16s("shi"), on);
    let token = s.control.undoable(|| {}, || put_back(true));
    assert!(demoted(&s) && s.control.undo(token) && !demoted(&s));
    put_back(true);
    let token = s.control.undoable(|| {}, || put_back(false));
    assert!(!demoted(&s) && s.control.undo(token) && demoted(&s));
    // a pin lifts it, and gives it back with the pin gone
    let token = s.control.undoable(|| {}, || log.lock().unwrap().pin(&shi, &u16s("是"), &u16s("shi"), true));
    assert!(!demoted(&s) && s.control.undo(token) && demoted(&s));
    assert!(s.log().state().pins.is_empty());

    // a pick lifts it till the pick is cleared
    s.clock.minutes(120);
    s.learn(corrected("shi", "是", "shi", "", Row::DICTIONARY));
    assert!(!demoted(&s));
    assert!(s.control.clear_recent(Span::TenMinutes, &mut |_| {}).unwrap().is_some());
    assert!(demoted(&s));
    for all in [false, true] {
        assert!(s.control.clear_learned(all, &mut |_| {}).unwrap());
        assert_eq!(demoted(&s), !all);
    }
}

#[test]
fn clearing_all_leaves_nothing_but_the_typing_days() {
    let mut s = Scene::guided();
    // where a restored backup's days went, which a clear of what was learned keeps, and what a later build added
    let offset = LearnRecord::Unknown { kind: log_rewrites::ORIGIN, fields: vec![0; 12] };
    let later = LearnRecord::Unknown { kind: 120, fields: vec![1] };
    let restored = s.log().rewrite(&mut |bytes, out| {
        out.extend([bytes, &encode(&offset), &encode(&later)].concat());
        true
    });
    assert!(restored.unwrap());
    let block = LearnRecord::TableBlockRow { im: u16s("wubi"), code: u16s("a"), text: u16s("工") };
    assert!(s.log().absorb(&[block]));
    s.log().pin(&Code::new(u16s(kinds::FULL), u16s("dz")), &u16s("地址"), &u16s("di zhi"), true);
    assert!(s.control.clear_learned(false, &mut |_| {}).unwrap());
    assert_eq!(s.log().state().kept, [offset]);
    assert!(s.control.clear_learned(true, &mut |_| {}).unwrap());
    let filed = s.filed();
    for state in [s.log().state(), &filed] {
        assert!(state.is_empty());
        assert_eq!(state.day, 1);
    }
}

#[test]
fn an_act_is_not_taken_back_after_one_that_panicked_nor_after_the_log_was_rewritten() {
    let mut s = Scene::guided();
    let first = s.forget("指导");
    let log = s.log.clone();
    let act = AssertUnwindSafe(|| {
        s.control.undoable(
            || {},
            || {
                log.lock().unwrap().no_predict(&u16s("我"), &u16s("的"), true);
                panic!("the act failed");
            },
        )
    });
    assert!(catch_unwind(act).is_err());
    assert!(!s.control.undo(first));
    // what is typed after is no part of the act that panicked
    s.guide();
    let token = s.forget("指导");
    assert!(s.control.undo(token));
    assert_eq!(s.uses(), (1, 1));

    let token = s.forget("指导");
    let copied = s.log().rewrite(&mut |bytes, out| {
        out.extend_from_slice(bytes);
        true
    });
    assert!(copied.unwrap());
    assert!(!s.control.undo(token));
    assert_eq!(s.uses(), (0, 0));
}

#[test]
fn only_the_logs_last_records_are_dropped_an_emptied_mark_not_among_them() {
    let forget = |text: &str| LearnRecord::Forget { minute: 10, day: 1, text: u16s(text), older: false };
    let (header, act) = (FORMAT.header(), forget("幽默"));
    let emptied = FORMAT.record(EMPTIED, &[]);
    let log = [&header[..], &emptied, &encode(&act)].concat();
    let dropped = |log: &[u8], records: &[LearnRecord]| {
        let mut out = Vec::new();
        let dropped = log_rewrites::drop_last(log, records, &mut out);
        assert_eq!(dropped, !out.is_empty());
        dropped.then_some(out)
    };
    assert_eq!(dropped(&log, std::slice::from_ref(&act)), Some(header));
    assert_eq!(dropped(&log, &[act.clone(), act.clone()]), None, "more than the log holds");
    assert_eq!(dropped(&log, &[]), None);
    assert_eq!(dropped(&[log, encode(&forget("你"))].concat(), &[act]), None, "not the last");
}

#[test]
fn every_clear_takes_the_staged_stretches_with_it() {
    let staged =
        |s: &Scene, before: &str| s.log().staged().seen(&u16s("wubi"), &u16s("甜王"), &u16s(before), &u16s(""));
    for clear in 0..3 {
        let mut s = Scene::guided();
        assert!(!staged(&s, "叫"));
        let on_disk = s.dir.file(&format!("{}.staged", log::FILE));
        assert!(on_disk.exists());
        match clear {
            0 => assert!(s.control.clear_recent(Span::TenMinutes, &mut |_| {}).unwrap().is_some()),
            _ => assert!(s.control.clear_learned(clear == 2, &mut |_| {}).unwrap()),
        }
        assert!(!on_disk.exists(), "{clear}");
        assert!(!staged(&s, "去"), "seen once since: {clear}");
    }
}

/// The files of [dir] holding [text] as plain UTF-8, with the record's name cut off.
fn holding(dir: &Dir, text: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(&dir.0)
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|f| f.is_file() && String::from_utf8_lossy(&std::fs::read(f).unwrap()).contains(text))
        .map(|f| f.file_name().unwrap().to_string_lossy().strip_prefix(log::FILE).unwrap().to_string())
        .collect();
    names.sort();
    names
}

/// 指导 deleted, and 甜王 staged; what a writing of each file killed halfway left beside it.
fn with_files_beside() -> Scene {
    let mut s = Scene::guided();
    s.forget("指导");
    assert!(!s.log().staged().seen(&u16s("wubi"), &u16s("甜王"), &u16s("叫"), &u16s("")));
    std::fs::write(s.dir.0.join("learn.log.kept.new"), "youmo-kept 1\nburied\t指导\n").unwrap();
    std::fs::write(s.dir.0.join("learn.log.staged.new"), "youmo-staged 1\nwubi\t甜王\t叫\t\n").unwrap();
    assert_eq!(holding(&s.dir, "指导"), ["", ".kept", ".kept.new"]);
    assert_eq!(holding(&s.dir, "甜王"), [".staged", ".staged.new"]);
    s
}

fn no_word(dir: &Dir, why: &str) {
    for text in ["指导", "甜王"] {
        assert_eq!(holding(dir, text), [""; 0], "{why}: {text}");
    }
}

#[test]
fn a_clear_of_everything_killed_at_any_step_leaves_no_word_beside_a_cleared_record() {
    let mut kills = 0;
    loop {
        let mut s = with_files_beside();
        s.disk.kill_in.store(kills + 1, Ordering::SeqCst);
        let killed = catch_unwind(AssertUnwindSafe(|| s.control.clear_learned(true, &mut |_| {}).unwrap())).is_err();
        s.disk.kill_in.store(0, Ordering::SeqCst);
        let cleared = !holding(&s.dir, "指导").contains(&String::new());
        assert!(killed || cleared);
        if cleared {
            no_word(&s.dir, &format!("killed at {kills}"));
        }
        // the next start, and the clear again where it was not done
        let mut log = LearnLog::new(Some(s.dir.file(log::FILE)), s.clock.clone(), LogOptions::default());
        log.open();
        assert_eq!(log.state().buried.contains(&u16s("指导")), !cleared, "killed at {kills}");
        let log = Arc::new(Mutex::new(log));
        let shared = log.clone();
        let mut control = LearningControl::new(move || shared.clone(), s.clock.clone());
        if !cleared {
            assert!(control.clear_learned(true, &mut |_| {}).unwrap());
        }
        assert!(log.lock().unwrap().state().buried.is_empty());
        no_word(&s.dir, &format!("after the start past a kill at {kills}"));
        if !killed {
            break;
        }
        kills += 1;
    }
    assert!(kills >= 6, "{kills}: the four files, the record's new one and its rename");
}

#[test]
fn a_clear_of_everything_fails_where_a_file_beside_the_record_is_not_deleted() {
    for name in [".kept", ".kept.new", ".staged", ".staged.new"] {
        let mut s = with_files_beside();
        let stuck = s.dir.0.join(format!("{}{name}", log::FILE));
        std::fs::remove_file(&stuck).unwrap();
        std::fs::create_dir_all(stuck.join("in the way")).unwrap();
        let (state, written) = (s.state(), s.dir.log());
        let mut told = 0;
        assert!(s.control.clear_learned(true, &mut |_| told += 1).is_err(), "{name}");
        assert!(state == s.state() && written == s.dir.log(), "{name}");
        assert_eq!(told, 0, "{name}: the backups stay");
        std::fs::remove_dir_all(&stuck).unwrap();
        assert!(s.control.clear_learned(true, &mut |_| {}).unwrap());
        no_word(&s.dir, name);
    }
}

#[test]
fn a_clear_of_everything_the_record_does_not_take_keeps_the_words_deleted_beside_it() {
    let mut s = with_files_beside();
    s.full(true);
    assert!(s.control.clear_learned(true, &mut |_| {}).is_err());
    s.full(false);
    assert!(s.log().state().buried.contains(&u16s("指导")));
    // written with the next deletion if not at once
    s.forget("直到");
    assert!(holding(&s.dir, "指导").contains(&".kept".to_string()));
}

#[test]
fn a_word_made_before_and_taken_back_since_stays_gone_through_a_clear_of_the_recent() {
    let mut s = Scene::new();
    s.log().make_mine(&u16s("指导"), &u16s("zhi dao"));
    s.clock.minutes(60);
    s.log().unmake_mine(&u16s("指导"));
    assert!(s.control.clear_recent(Span::TenMinutes, &mut |_| {}).unwrap().is_some());
    for state in [s.log().state(), &s.filed()] {
        assert!(!state.mine.contains_key(&u16s("指导")));
        assert!(!state.buried.contains(&u16s("指导")));
    }
}

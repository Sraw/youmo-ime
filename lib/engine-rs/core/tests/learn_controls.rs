// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's controls over the learning record where the goldens' sessions do not go: a disk that refuses writes or
//! reads, and a clear killed half way.

#[allow(dead_code)]
#[path = "runtime/disk.rs"]
mod disk;

use disk::{OnDisk, Refusing};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use youmo_engine::learn::clock::{LearnClock, MINUTE};
use youmo_engine::learn::control::learning_control::{ALL, Files, SharedLog, TakenBack};
use youmo_engine::learn::control::log_rewrites;
use youmo_engine::learn::control::{LearningControl, Span};
use youmo_engine::learn::record::{kinds, words};
use youmo_engine::learn::records::{self, FORMAT, encode};
use youmo_engine::learn::{Code, LearnLog, LearnRecord, LearnState, LogOptions, Row, log};
use youmo_engine::platform::{LogFile, StdFile};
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

fn set(flag: &AtomicBool, to: bool) {
    flag.store(to, Ordering::SeqCst);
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
    disk: Arc<Refusing>,
    clock: Arc<Clock>,
    log: SharedLog,
    control: LearningControl,
    told: Arc<AtomicUsize>,
}

impl Scene {
    fn new() -> Scene {
        Scene::opened(Refusing::default())
    }

    fn opened(disk: Refusing) -> Scene {
        Scene::over(Dir::new(), disk)
    }

    fn over(dir: Dir, disk: Refusing) -> Scene {
        let (clock, disk) = (Clock::new(), Arc::new(disk));
        let file = Arc::new(OnDisk { real: dir.file(log::FILE), refusing: disk.clone() });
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

    /// The next start, [disk] refusing.
    fn reopened(self, disk: Refusing) -> Scene {
        self.log().close();
        Scene::over(self.dir, disk)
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
        let token = self.control.undoable(|| {}, || log.lock().unwrap().delete(&u16s(text)));
        assert_eq!(uses(self.log().state(), text), 0);
        token
    }

    // 指导 forgotten with the file taking it, 点了 with the disk full
    fn forget_in_part(&mut self) -> i64 {
        let (log, disk) = (self.log.clone(), self.disk.clone());
        self.control.undoable(
            || {},
            || {
                log.lock().unwrap().delete(&u16s("指导"));
                set(&disk.full, true);
                log.lock().unwrap().delete(&u16s("点了"));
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

    // how many records the file lacks, and whether it takes any
    fn lacks(&self) -> (usize, bool) {
        let log = self.log();
        (log.unwritten(), log.saving())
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
            set(if not_cut_back { &s.disk.cuts } else { &s.disk.opens }, true);
            set(&s.disk.next, true);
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
    // the user model is told; whether the storage is still full at the clear, what the file has after)
    for (before, since, hears, full, filed) in [
        (&[true][..], &[false][..], true, false, 1),
        (&[true], &[true, false], true, false, 1),
        (&[true, false], &[false], true, false, 2),
        // older ones refused too, and still no room to write the record anew
        (&[true, false], &[false], true, true, 1),
        (&[true], &[], false, false, 1),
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
        s.full(full);
        let heard = Arc::new(AtomicUsize::new(0));
        let h = heard.clone();
        s.log().listener = Some(Box::new(move |_| {
            h.fetch_add(1, Ordering::SeqCst);
        }));
        assert!(s.control.clear_recent(Span::TenMinutes, &mut |_| {}).unwrap().is_some(), "{why}");
        assert_eq!(s.uses(), (before.len() as i32, filed), "{why}");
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
    set(&s.disk.opens, true);
    set(&s.disk.next, true);
    let token = s.forget("指导");
    assert!(!s.log().saving());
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
    set(&s.disk.reads, true);
    assert_eq!(s.control.take_back(token), TakenBack::Failed, "the file does not read");
    assert_eq!((uses(s.log().state(), "指导"), s.told()), (0, 1));
    assert_eq!(s.control.take_back(token), TakenBack::Gone);

    let mut s = Scene::guided();
    s.clicked();
    let token = s.forget_in_part();
    s.not_taken_back(token, TakenBack::Failed, "written in part, the storage still full");
}

#[test]
fn pins_the_file_took_in_part_are_off_it_once_the_disk_takes_that() {
    let pinned = |full: bool| {
        let mut s = Scene::guided();
        let (log, disk) = (s.log.clone(), s.disk.clone());
        let pin = |keys: &str| {
            let code = Code::new(u16s(kinds::FULL), u16s(keys));
            log.lock().unwrap().pin(&code, &u16s("指导"), &u16s("zhi dao"), true);
        };
        let token = s.control.undoable(
            || {},
            || {
                pin("zhidao");
                set(&disk.full, true);
                pin("zd");
            },
        );
        s.full(full);
        (s, token)
    };
    for full in [true, false] {
        let (mut s, token) = pinned(full);
        assert_eq!(s.control.take_back(token), TakenBack::Done);
        let kept = s.log().state().pins.len();
        assert_eq!((kept, s.filed().pins.len()), (0, full as usize), "{full}");
        s.full(false);
        s.log().retry();
        assert!(s.filed().pins.is_empty(), "{full}");
    }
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
fn the_file_has_an_act_of_several_records_whole_or_not_at_all_wherever_the_disk_fills() {
    let pin = |l: &mut LearnLog, keys: &str, text: &str, reading: &str| {
        l.pin(&Code::new(u16s(kinds::FULL), u16s(keys)), &u16s(text), &u16s(reading), true)
    };
    type Act<'a> = (&'a str, &'a dyn Fn(&mut LearnLog));
    let acts: [Act<'_>; 4] = [
        ("固定首位 over another", &|l| pin(l, "zhidao", "直到", "zhi dao")),
        ("忘掉 of one pinned", &|l| l.delete(&u16s("指导"))),
        ("several deleted", &|l| l.delete_all(&[u16s("指导"), u16s("点了")])),
        ("an English word", &|l| l.forget_english(&u16s("store"))),
    ];
    for (why, act) in acts {
        for undone in [false, true] {
            // where the disk fills in the act, or in its undo; till it does not
            for room in 1.. {
                let mut s = Scene::guided();
                s.clicked();
                pin(&mut s.log(), "zhidao", "指导", "zhi dao");
                pin(&mut s.log(), "zd", "指导", "zhi dao");
                s.log().demote(&Code::new(u16s(kinds::FULL), u16s("zhidao")), &u16s("直到"), &u16s("zhi dao"), true);
                s.log().add_english(&u16s("store"), true);
                pin(&mut s.log(), "store", "store", "S T O R E");
                let before = dump(&s.filed());
                let fills = |s: &Scene| s.disk.room.store(room, Ordering::SeqCst);
                if !undone {
                    fills(&s);
                }
                let log = s.log.clone();
                let token = s.control.undoable(|| {}, || act(&mut log.lock().unwrap()));
                let after = s.state();
                assert!(before != after, "{why}");
                if undone {
                    fills(&s);
                    let told = s.control.take_back(token);
                    let state = if told == TakenBack::Done { &before } else { &after };
                    assert!(s.state() == *state, "{why}, {room}: {told:?}, the state");
                }
                let filed = dump(&s.filed());
                assert!(filed == before || filed == after, "{why}, {undone}, {room}: in part");
                if !s.disk.full.load(Ordering::SeqCst) {
                    assert!((filed == before) == undone, "{why}, {undone}, {room}");
                    break;
                }
            }
        }
    }
}

#[test]
fn taking_an_act_back_never_drops_what_else_the_disk_refused() {
    // a word on the disk deleted, nothing else unwritten
    let mut s = Scene::guided();
    s.clicked();
    s.full(true);
    let token = s.forget("指导");
    s.taken_back_in_memory(token, "nothing else unwritten");

    // the disk full all along
    let mut s = Scene::guided();
    s.clicked();
    s.full(true);
    s.guide();
    s.until();
    let token = s.forget("直到");
    let written = s.dir.log();
    assert_eq!(s.control.take_back(token), TakenBack::Done);
    assert_eq!((s.uses(), s.lacks()), ((2, 1), (2, false)));
    assert_eq!(uses(s.log().state(), "直到"), 1);
    assert!(written == s.dir.log() && s.told() == 0);
    s.full(false);
    s.log().retry();
    assert!(s.state() == dump(&s.filed()));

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
    assert_eq!(s.control.take_back(token), TakenBack::Done, "taken in part, another refused before");
    assert_eq!((s.uses(), uses(&s.filed(), "直到"), uses(&s.filed(), "点了")), ((1, 1), 1, 1));
}

// @Uat("WD-46")
#[test]
fn an_act_refused_and_written_since_is_taken_back_out_of_the_file() {
    let mut s = Scene::guided();
    s.full(true);
    s.until();
    let token = s.forget("指导");
    s.full(false);
    s.log().retry();
    assert_eq!((s.uses(), s.lacks()), ((0, 0), (0, true)));
    assert_eq!(s.control.take_back(token), TakenBack::Done);
    assert_eq!((s.uses(), uses(&s.filed(), "直到")), ((1, 1), 1));
}

// @Uat("WD-46")
#[test]
fn what_the_disk_refused_is_written_before_what_is_learned_after_it() {
    let s = Scene::guided();
    s.full(true);
    s.until();
    s.clicked();
    assert_eq!(s.log().unwritten(), 2);
    s.full(false);
    s.guide();
    assert_eq!((s.lacks(), s.uses()), ((0, true), (2, 2)));
    assert!(s.state() == dump(&s.filed()));
    // the last tried as the record is closed
    s.full(true);
    s.until();
    s.full(false);
    let state = s.state();
    s.log().close();
    assert!(state == dump(&s.filed()));
}

// @Uat("WD-46")
#[test]
fn an_import_the_disk_refused_is_not_done_and_nothing_waits_behind_it() {
    let s = Scene::guided();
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
    s.disk.room.store(60, Ordering::SeqCst);
    let before = s.state();
    assert!(!s.log().imports(batch.clone()));
    assert!(before == s.state() && before == dump(&s.filed()));
    assert_eq!(s.lacks(), (0, false));
    s.full(false);
    s.until();
    assert_eq!(uses(&s.filed(), "直到"), 1, "a small one there is room for");
    assert!(s.log().imports(batch));
    assert_eq!(s.log().state().imports.size, 2);
}

// @Uat("WD-46")
#[test]
fn an_act_is_taken_back_after_more_was_typed_which_stays_learned() {
    type Act = fn(&mut LearnLog);
    let code = || Code::new(u16s(kinds::FULL), u16s("zhidao"));
    let acts: [(&str, Act); 5] = [
        ("固定首位", |l| {
            l.pin(&Code::new(u16s(kinds::FULL), u16s("zhidao")), &u16s("指导"), &u16s("zhi dao"), true)
        }),
        ("往后排", |l| {
            l.demote(&Code::new(u16s(kinds::FULL), u16s("zhidao")), &u16s("直到"), &u16s("zhi dao"), true)
        }),
        ("不再联想", |l| l.no_predict(&u16s("老师"), &u16s("指导"), true)),
        ("忘掉", |l| l.delete(&u16s("指导"))),
        ("屏蔽, which only the lists have", |_| {}),
    ];
    // typed since, the word itself too, and one of them taken back with a backspace
    let typed = |s: &Scene| {
        s.guide();
        s.clicked();
        // a table's words made of single characters
        for (text, reading) in [("甜王", "tian wang"), ("指导", "zhi dao")] {
            s.log().make_mine(&u16s(text), &u16s(reading));
        }
        let last = s.guide();
        assert!(s.log().undo_recent(last, None));
    };
    for (why, act) in acts {
        let plain = Scene::guided();
        typed(&plain);
        let mut s = Scene::guided();
        let log = s.log.clone();
        let token = s.control.undoable(|| {}, || act(&mut log.lock().unwrap()));
        typed(&s);
        assert!(s.control.holds(token), "{why}");
        assert_eq!(s.control.take_back(token), TakenBack::Done, "{why}");
        assert!(plain.state() == s.state(), "{why}: as if it was never done");
        assert!(s.state() == dump(&s.filed()), "{why}: the file too");
        assert_eq!((s.uses(), s.told()), ((2, 2), 0), "{why}");
        assert!(!s.control.holds(token) && s.control.take_back(token) == TakenBack::Gone, "{why}: twice");
    }

    // the night's fold may have taken a deletion in, which nothing then takes out; a pin is still turned off
    let mut s = Scene::guided();
    let token = s.forget("指导");
    s.clock.minutes(30);
    assert!(s.control.holds(token), "within the hour");
    s.clock.minutes(2 * 24 * 60);
    assert!(!s.control.holds(token), "days after");
    let log = s.log.clone();
    let token = s.control.undoable(|| {}, || log.lock().unwrap().pin(&code(), &u16s("直到"), &u16s("zhi dao"), true));
    s.clock.minutes(2 * 24 * 60);
    s.guide();
    assert!(s.control.holds(token) && s.control.undo(token));

    // another act of the user's since: what it did is not to be mixed up
    for other in [
        LearnRecord::Pin { minute: 0, day: 0, code: code(), text: u16s("直到"), reading: u16s("zhi dao"), on: true },
        LearnRecord::Forget { minute: 0, day: 0, text: u16s("指导"), older: false, buries: true },
    ] {
        let mut s = Scene::guided();
        let token = s.forget("指导");
        s.log().event(|_, _| other);
        assert!(!s.control.holds(token));
        assert_eq!(s.control.take_back(token), TakenBack::Gone);
    }
}

// @Uat("WD-46")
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

// @Uat("WD-46")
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
    let mut s = Scene::opened(Refusing { opens: AtomicBool::new(true), ..Default::default() });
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
    let disk = Arc::new(Refusing::default());
    set(&disk.killed_at_rename, true);
    let killing: Arc<dyn LogFile> = Arc::new(OnDisk { real: pinyin.clone(), refusing: disk });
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
    let forget = |text: &str| LearnRecord::Forget { minute: 10, day: 1, text: u16s(text), older: false, buries: true };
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

// 0.8.0's words waiting to be learned
#[test]
fn a_start_deletes_the_staged_file_an_older_version_left() {
    let s = with_files_beside();
    let mut log = LearnLog::new(Some(s.dir.file(log::FILE)), s.clock.clone(), LogOptions::default());
    log.open();
    assert_eq!(holding(&s.dir, "甜王"), [""; 0]);
    assert!(log.state().buried.contains(&u16s("指导")));
}

// contract: 0.8.0's record of 甜王 typed in 笔画 a character at a time, an event and a snapshot's row
// @Uat("TBL-106")
#[test]
fn the_words_0_8_0_kept_of_strokes_typed_apart_are_read_as_nothing_and_gone_once_the_record_is_written_anew() {
    let sweet = [&[0, 6][..], "甜王".as_bytes()].concat();
    let typed = [&1i64.to_be_bytes()[..], &[0, 0, 0, 9, 0, 0, 0, 1, 0, 1], &sweet].concat();
    let row = [&sweet[..], &[0, 1, 0, 0, 0, 1, 0, 2], &1i64.to_be_bytes()].concat();
    let old = [FORMAT.record(records::RUN_ROW, &row), FORMAT.record(records::RUN_TYPED, &typed)].concat();
    let holds = |s: &Scene| s.dir.log().windows(6).any(|w| w == "甜王".as_bytes());
    let rewrites: [fn(&mut Scene); 2] = [
        |s| assert!(s.control.clear_recent(Span::TenMinutes, &mut |_| {}).unwrap().is_some()),
        |s| assert!(s.control.clear_learned(false, &mut |_| {}).unwrap()),
    ];
    for rewrite in rewrites {
        let s = Scene::guided();
        let (rows, log) = (dump(s.log().state()), [s.dir.log(), old.clone()].concat());
        std::fs::write(s.dir.0.join(log::FILE), log).unwrap();
        let mut s = s.reopened(Refusing::default());
        assert!(holds(&s));
        assert_eq!(dump(s.log().state()), rows);
        rewrite(&mut s);
        assert!(!holds(&s));
    }
}

// the lines of the file beside the record, its header left out
fn kept(dir: &Dir) -> Vec<String> {
    let file = std::fs::read_to_string(dir.0.join(format!("{}.kept", log::FILE))).unwrap_or_default();
    file.lines().skip(1).map(str::to_string).collect()
}

#[test]
fn the_old_firsts_the_disk_did_not_take_as_moved_are_moved_at_the_next_start() {
    let order = || (vec![u16s("tb:wbx")], Vec::new());
    let rows = [("the file not opened", true), ("its write refused", false)];
    let got = rows.map(|(why, opens)| {
        let s = Scene::guided().reopened(Refusing { opens: AtomicBool::new(opens), ..Default::default() });
        set(&s.disk.full, !opens);
        s.log().move_firsts(&order());
        assert!(s.log().state().firsts_moved);
        let refused = kept(&s.dir);
        let s = s.reopened(Refusing::default());
        let moved = s.log().state().firsts_moved;
        s.log().move_firsts(&order());
        (why, refused, moved, kept(&s.dir))
    });
    assert_eq!(got, rows.map(|(why, _)| (why, vec![], false, vec!["firsts_moved".to_string()])));
}

#[test]
fn the_words_deleted_beside_the_record_are_those_it_has() {
    let mut s = Scene::guided();
    s.full(true);
    s.forget("直到");
    assert_eq!(s.log().unwritten(), 1);
    assert_eq!(kept(&s.dir), [""; 0], "not while the record lacks one");
    s.full(false);
    s.forget("指导");
    let mut both = kept(&s.dir);
    both.sort();
    assert_eq!(both, ["buried\t指导", "buried\t直到"]);
}

#[test]
fn many_words_deleted_at_once_write_the_file_beside_the_record_once() {
    let words: Vec<Text> = (0..20).map(|i| u16s(&format!("甲{i}"))).collect();
    let changes = |texts: &[Text]| {
        let s = Scene::guided();
        s.disk.kill_in.store(1000, Ordering::SeqCst);
        s.log().delete_all(texts);
        assert_eq!((kept(&s.dir).len(), s.filed().buried.len()), (texts.len(), texts.len()));
        1000 - s.disk.kill_in.load(Ordering::SeqCst)
    };
    assert_eq!(changes(&words), changes(&words[..1]));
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

/// 指导 deleted, and 甜王 staged by 0.8.0; what a writing of each file killed halfway left beside it.
fn with_files_beside() -> Scene {
    let mut s = Scene::guided();
    s.forget("指导");
    std::fs::write(s.dir.0.join("learn.log.kept.new"), "youmo-kept 1\nburied\t指导\n").unwrap();
    for name in ["learn.log.staged", "learn.log.staged.new"] {
        std::fs::write(s.dir.0.join(name), "youmo-staged 1\nwubi\t甜王\t叫\t\n").unwrap();
    }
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

// a kill between the import and the file beside the record
#[test]
fn a_word_deleted_then_imported_is_not_buried_again_by_the_file_beside_left_as_it_was() {
    let s = Scene::guided();
    s.log().delete_all(&[u16s("指导")]);
    let beside = s.dir.0.join(format!("{}.kept", log::FILE));
    let before = std::fs::read(&beside).unwrap();
    s.log().imports(vec![
        LearnRecord::ImportBatch { id: 1, file: u16s("a"), local_day: 1, count: 1 },
        LearnRecord::Imported { batch: 1, order: 0, text: u16s("指导"), reading: u16s("zhi dao") },
    ]);
    std::fs::write(&beside, before).unwrap();
    let mut log = LearnLog::new(Some(s.dir.file(log::FILE)), s.clock.clone(), LogOptions::default());
    log.open();
    assert!(log.state().buried.is_empty());
    assert!(!beside.exists(), "nothing left to keep");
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

// @Uat("PR-21")
#[test]
fn the_recent_is_cleared_after_a_clock_days_ahead_was_put_right() {
    for restored in [false, true] {
        let s = Scene::new();
        s.until();
        s.clock.minutes(3 * 24 * 60);
        // the first commit of a day folds what is before it, at a cut days ahead
        s.until();
        if restored {
            s.log().event(|minute, _| LearnRecord::Restored { minute });
        }
        // the next start's clock is right
        let mut s = s.reopened(Refusing::default());
        let now = (s.clock.now() / MINUTE) as i32;
        let ahead = if restored { s.log().state().restored_minute } else { s.log().state().cut };
        assert!(ahead > now, "restored {restored}: {ahead}");
        s.guide();
        assert_eq!(s.uses(), (1, 1), "restored {restored}");
        let mut told = Vec::new();
        let cleared = s.control.clear_recent(Span::TenMinutes, &mut |m| told.push(m)).unwrap();
        assert_eq!((cleared, told), (Some(now - 10), vec![now - 10]), "restored {restored}");
        assert_eq!(s.uses(), (0, 0), "restored {restored}");
        assert!(uses(s.log().state(), "直到") > 0, "restored {restored}: what was folded stays");
    }
}

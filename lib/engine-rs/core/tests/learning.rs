// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the learning record keeps where the goldens' sessions do not go: records too long to write, logs of older and
//! later builds, and a record that fails.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use youmo_engine::learn::clock::{LearnClock, MINUTE};
use youmo_engine::learn::imported::{Incoming, plan};
use youmo_engine::learn::record::{EnCommit, Head, Mine, Take, Word, kinds, words};
use youmo_engine::learn::records::{self, FORMAT, Reader, SnapshotWriter, encode};
use youmo_engine::learn::state::{Changes, FirstKey};
use youmo_engine::learn::{
    Code, Commit, DayCounts, Habits, LearnLog, LearnRecord, LearnState, LogHabits, LogOptions, Row, Words, log,
};
use youmo_engine::store::DataOut;
use youmo_engine::text::{Text, lossy, u16s};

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

    fn days(&self, n: i64) {
        self.minutes(n * 24 * 60);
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

// what the panic left untold would be taken back again
#[test]
fn commits_taken_back_before_a_failure_are_told_so() {
    let (mut log, _) = in_memory(&Clock::new());
    log.open();
    let commits: Vec<Commit> = ["ni", "hao", "le"]
        .iter()
        .map(|k| log.record(vec![row(k, "\u{4f60}", k)], &[], &[]).expect("recorded"))
        .collect();
    let mut left = 1;
    log.appended = Some(Box::new(move |_| {
        assert!(left > 0, "the second fails");
        left -= 1;
    }));
    let failures = Arc::new(AtomicUsize::new(0));
    let told = failures.clone();
    let on_error = Arc::new(move |_| _ = told.fetch_add(1, Ordering::SeqCst));
    let habits = LogHabits::new(Arc::new(Mutex::new(log)), on_error);
    assert_eq!(habits.undo_all(&commits), [true, false, false]);
    assert_eq!(failures.load(Ordering::SeqCst), 1);
}

/// A record in memory, and what it told.
fn in_memory(clock: &Arc<Clock>) -> (LearnLog, Arc<AtomicUsize>) {
    let told = Arc::new(AtomicUsize::new(0));
    let t = told.clone();
    let on_error = Arc::new(move |_| {
        t.fetch_add(1, Ordering::SeqCst);
    });
    (LearnLog::new(None, clock.clone(), LogOptions { on_error, ..Default::default() }), told)
}

fn row(keys: &str, text: &str, reading: &str) -> Row {
    Row {
        flags: Row::PICK | Row::WHOLE,
        code: Code::new(u16s(kinds::FULL), u16s(keys)),
        prev: Text::new(),
        words: words(text, reading),
        how: Row::HOW_FIRST,
        origin: Row::DICTIONARY,
        shown: Text::new(),
    }
}

fn corrected(keys: &str, text: &str, reading: &str) -> Row {
    Row { flags: Row::PICK | Row::WHOLE | Row::CORRECTED, how: Row::HOW_PICKED, ..row(keys, text, reading) }
}

fn mine_row(text: &str, reading: &str) -> LearnRecord {
    let reading = u16s(reading);
    let value = Mine {
        reading,
        how: Mine::TAKEN_IN,
        since: 1,
        since_seq: 1,
        last_used_day: 1,
        last_used_local_day: 1,
        last_by: 1,
    };
    LearnRecord::MineRow { text: u16s(text), value }
}

fn commit(seq: i64, flags: i32, rows: Vec<Row>) -> Commit {
    Commit { seq, minute: 10, day: 0, local_day: 0, flags, rows, takes: Vec::new(), continued: Text::new() }
}

fn undo(undone_seq: i64, undone: LearnRecord) -> LearnRecord {
    LearnRecord::Undo { undone_seq, minute: 11, day: 0, local_day: 0, undone: Box::new(undone), befores: Vec::new() }
}

/// A log of [snapshot], then [tail].
fn log_of(snapshot: &[LearnRecord], tail: &[LearnRecord]) -> Vec<u8> {
    let mut bytes = FORMAT.header();
    {
        let mut write = |b: Vec<u8>| bytes.extend(b);
        let mut writer = SnapshotWriter::new(&mut write, &HashMap::new());
        snapshot.iter().for_each(|r| writer.write(r));
    }
    tail.iter().for_each(|r| bytes.extend(encode(r)));
    bytes
}

fn head(next_seq: i64) -> LearnRecord {
    LearnRecord::Head(Head {
        cut: -1,
        last_minute: 0,
        day: 0,
        local_day: 0,
        next_seq,
        converted_day: 0,
        restored_minute: -1,
        converted_tables: Text::new(),
    })
}

fn folded(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    assert!(log::fold(bytes, i32::MAX, &mut out).unwrap());
    out
}

// the state's rows, the cut apart
fn dump(state: &LearnState) -> Vec<LearnRecord> {
    state.snapshot(0)
}

fn uses(state: &LearnState, text: &str) -> i32 {
    let of = state.word_uses.get(&u16s(text));
    of.map_or(0, |by_reading| by_reading.values().map(|n| n.sum_from(i32::MIN)).sum())
}

#[test]
fn rows_taken_in_are_split_among_records_and_only_one_no_record_holds_is_left_out() {
    let (mut log, told) = in_memory(&Clock::new());
    // too long for 200 of them in one record
    let long: Vec<LearnRecord> = (0..200).map(|i| mine_row(&format!("{}{i}", "长".repeat(400)), "")).collect();
    log.absorb(&long);
    assert_eq!((log.state().mine.len(), told.load(Ordering::SeqCst)), (200, 0));

    let (mut log, told) = in_memory(&Clock::new());
    let with_one: Vec<LearnRecord> =
        (0..200).map(|i| mine_row(&if i == 7 { "长".repeat(22_000) } else { format!("长{i}") }, "")).collect();
    log.absorb(&with_one);
    assert_eq!((log.state().mine.len(), told.load(Ordering::SeqCst)), (199, 1), "told once");
}

#[test]
fn a_commit_too_long_to_write_loses_its_sentences_words_then_itself() {
    let (mut log, told) = in_memory(&Clock::new());
    let long = "长".repeat(4000);
    let of = |flags: i32| -> Vec<Row> { (0..6).map(|i| Row { flags, ..row(&format!("x{i}"), &long, "") }).collect() };
    let rows = [vec![row("x", "你", "ni")], of(Row::WORD)].concat();
    assert_eq!(log.record(rows, &[], &[]).unwrap().rows.len(), 1);
    assert_eq!(told.load(Ordering::SeqCst), 0);
    assert!(log.record(of(Row::PICK | Row::WHOLE), &[], &[]).is_none());
    assert_eq!(told.load(Ordering::SeqCst), 1);
}

#[test]
fn a_commit_whose_undo_is_too_long_to_write_stays() {
    let (mut log, told) = in_memory(&Clock::new());
    // long keys: in the commit once, and again in what each row changed
    let rows = (0..100).map(|i| corrected(&format!("{}{i}", "k".repeat(400)), "字", "zi")).collect();
    let seq = log.record(rows, &[], &[]).unwrap().seq;
    assert!(!log.undo(seq) && !log.undo(seq));
    assert_eq!((told.load(Ordering::SeqCst), log.state().firsts.len()), (2, 100));
}

#[test]
fn a_commit_is_taken_back_as_itself_and_none_after_a_rewrite() {
    let clock = Clock::new();
    let (mut log, _) = in_memory(&clock);
    assert_ne!(log.rewrites(), in_memory(&clock).0.rewrites());
    let typed = |log: &mut LearnLog| log.record(vec![row("ni", "你", "ni")], &[], &[]).unwrap();
    let a = typed(&mut log);
    let other = LearnRecord::Commit(Commit { rows: vec![row("ma", "吗", "ma")], ..a.clone() });
    assert!(!log.undo_recent(a.seq, Some(&other)));
    let before = log.rewrites();
    log.rewritten();
    assert_ne!(log.rewrites(), before);
    assert!(!log.undo_recent(a.seq, Some(&LearnRecord::Commit(a.clone()))));
    let b = typed(&mut log);
    assert!(log.undo_recent(b.seq, Some(&LearnRecord::Commit(b.clone()))));
}

#[test]
fn only_the_last_sixteen_commits_are_taken_back_each_once() {
    let (mut log, _) = in_memory(&Clock::new());
    let seqs: Vec<i64> = (0..17).map(|_| log.record(vec![row("ni", "你", "ni")], &[], &[]).unwrap().seq).collect();
    assert!(!log.undo(seqs[0]));
    assert!(log.undo(seqs[1]) && log.undo(seqs[16]));
    assert!(!log.undo(seqs[16]));
    assert_eq!(uses(log.state(), "你"), 15);
}

#[test]
fn the_tables_own_first_taken_over_another_shown_first_starts_the_count_anew() {
    for kind in [kinds::table(&u16s("wubi")), u16s(kinds::FULL)] {
        let (mut log, _) = in_memory(&Clock::new());
        let key = FirstKey { code: Code::new(kind, u16s("kkkk")), prev: Text::new() };
        let mut pick = |text: &str, own: bool| {
            let flags = Row::PICK | Row::WHOLE | Row::CORRECTED | if own { Row::OWN_FIRST } else { 0 };
            log.record(vec![Row { flags, code: key.code.clone(), ..row("", text, "") }], &[], &[]);
            log.state().firsts.get(&key).and_then(|f| f.first.as_ref()).map(|w| lossy(&w.text))
        };
        let firsts = [("员", false), ("叫", true), ("员", false), ("员", false), ("叫", true), ("叫", true)];
        let firsts = firsts.map(|(text, own)| pick(text, own));
        let expected = [None, None, None, Some("员"), Some("员"), Some("叫")];
        assert_eq!(firsts.each_ref().map(Option::as_deref), expected);
    }
}

#[test]
fn a_rewrite_hands_the_next_commit_none_of_what_it_read_again() {
    let (mut log, _) = in_memory(&Clock::new());
    log.forget(&u16s("拟"));
    let told: Arc<Mutex<Vec<(usize, usize)>>> = Arc::default();
    let t = told.clone();
    log.listener = Some(Box::new(move |c: &Changes| t.lock().unwrap().push((c.forgotten.len(), c.commits.len()))));
    let copied = log.rewrite(&mut |bytes, out| {
        out.extend_from_slice(bytes);
        true
    });
    assert!(copied.unwrap());
    told.lock().unwrap().clear();
    log.record(vec![corrected("ni", "你", "ni")], &[], &[]);
    assert_eq!(*told.lock().unwrap(), [(0, 1)]);
}

#[test]
fn a_rewritten_record_tells_the_words_that_came_and_went_by_text() {
    let of = |words: &[(&str, &str)]| {
        let mut state = LearnState::new();
        for (text, reading) in words {
            state.apply(&mine_row(text, reading));
        }
        state
    };
    let texts = |words: Vec<(&Text, &Text)>| -> Vec<(String, String)> {
        words.into_iter().map(|(t, r)| (lossy(t), lossy(r))).collect()
    };
    let words = [("点了", "dian le"), ("汪小明", "wang xiao ming"), ("你好", "ni hao"), ("阿姨", "a yi")];
    let by_text: Vec<(String, String)> =
        [words[2], words[1], words[0], words[3]].iter().map(|(t, r)| (t.to_string(), r.to_string())).collect();
    let (none, some) = (of(&[]), of(&words));
    let came = Changes::between(&none, &some);
    assert_eq!(texts(came.formed.iter().collect()), by_text);
    assert!(came.removed.iter().next().is_none() && came.recount);
    let went = Changes::between(&some, &none);
    assert_eq!(texts(went.removed.iter().collect()), by_text);
    assert!(went.formed.iter().next().is_none() && went.recount);
    let same = Changes::between(&some, &some);
    assert!(same.formed.iter().next().is_none() && same.removed.iter().next().is_none());
}

// older builds marked a search field's commits 2, an address or number field's 1
#[test]
fn an_older_builds_marked_commits_count_like_any_and_their_undos_leave_nothing() {
    let after = |prev: &str| vec![Row { prev: u16s(prev), ..row("de", "的", "de") }];
    let english = EnCommit {
        seq: 4,
        minute: 10,
        day: 0,
        local_day: 0,
        flags: 2,
        prev: u16s("the"),
        word: u16s("cat"),
        typed: u16s("cat"),
        how: EnCommit::TYPED,
    };
    let commits = [commit(1, 2, after("我")), commit(2, 1, after("你")), commit(3, 0, after("他"))];
    let mut tail: Vec<LearnRecord> = commits.into_iter().map(LearnRecord::Commit).collect();
    tail.push(LearnRecord::EnCommit(english));
    let state = log::replay(&log_of(&[], &tail));
    assert_eq!((state.pairs.len(), uses(&state, "的"), state.en_pairs.len()), (3, 3, 1));

    let phrase = Row { prev: u16s("我"), ..row("nihaoma", "你好吗", "ni hao ma") };
    let marked = LearnRecord::Commit(commit(1, 2, vec![phrase]));
    let taken_back = undo(1, marked.clone());
    let state = log::replay(&log_of(&[], &[marked, taken_back.clone()]));
    assert!(state.pairs.is_empty() && state.phrases.is_empty() && state.stats().is_empty());

    // an older build's snapshot folded the commit, its undo still after it: taken off once, alike before and after a
    // fold
    let (next, next_reading) = (u16s("你好吗"), u16s("ni hao ma"));
    let pair = LearnRecord::PairRow { prev: u16s("我"), next, next_reading, count: 1, last_day: 0 };
    let counted = LearnRecord::PhraseRow { text: u16s("你好吗"), count: 1, last_day: 0 };
    let bytes = log_of(&[head(2), pair, counted], &[taken_back]);
    let state = log::replay(&bytes);
    assert!(state.pairs.is_empty() && state.phrases.is_empty());
    assert!(dump(&state) == dump(&log::replay(&folded(&bytes))));
}

// 0.6.2's Forget, of three fields, dropped the tables' remembered words too
#[test]
fn an_older_builds_forget_drops_a_tables_word_and_this_ones_does_not() {
    let (im, code) = (u16s("engine-wubi"), u16s("wqvb"));
    let word =
        |text: &str| LearnRecord::TableWordRow { im: im.clone(), code: code.clone(), text: u16s(text), since: 0 };
    let forget = |text: &str, older| LearnRecord::Forget { minute: 5, day: 0, text: u16s(text), older, buries: true };
    let state = log::replay(&log_of(
        &[head(1), word("你好"), word("汪小明")],
        &[forget("汪小明", false), forget("你好", true)],
    ));
    let left: Vec<Text> = state.table_words.iter().map(|(k, _)| k.2.clone()).collect();
    assert_eq!(left, [u16s("汪小明")]);
}

#[test]
fn what_this_build_does_not_read_outlasts_a_fold() {
    let mut own = DataOut::new();
    own.utf(&u16s("later"));
    let own = FORMAT.record(99, &own.bytes);
    // an undo putting back something of a kind this build has none of
    let mut undo = DataOut::new();
    undo.long(1);
    (0..3).for_each(|_| undo.int(0));
    let undone = encode(&LearnRecord::Commit(commit(1, 0, vec![row("ni", "你", "ni")])));
    undo.int(undone.len() as i32);
    undo.write(&undone);
    undo.short(1);
    undo.byte(60);
    undo.boolean(true);
    undo.utf(&u16s("a later build's"));
    let undo = FORMAT.record(records::UNDO, &undo.bytes);
    let typed = LearnRecord::Commit(commit(1, 0, vec![row("ni", "你", "ni")]));
    let bytes = [log_of(&[], std::slice::from_ref(&typed)), own.clone(), undo.clone()].concat();
    let out = folded(&bytes);
    for later in [own, undo] {
        assert!(out.windows(later.len()).any(|w| w == later));
    }
    assert!(dump(&log::replay(&bytes)) == dump(&log::replay(&out)));

    // a row naming its kind by an id still names it after a fold that names kinds of its own
    let mut bytes = FORMAT.header();
    {
        let mut write = |b: Vec<u8>| bytes.extend(b);
        SnapshotWriter::new(&mut write, &HashMap::new()).write(&head(1));
    }
    let mut kind = DataOut::new();
    kind.short(5);
    kind.utf(&u16s("later"));
    bytes.extend(FORMAT.record(records::KIND, &kind.bytes));
    bytes.extend(FORMAT.record(120, &[0, 5]));
    bytes.extend(encode(&typed));
    let (mut reader, mut kept) = (Reader::new(), false);
    FORMAT.read(&folded(&bytes), &mut |_| {}, None, &mut |kind, fields| {
        kept |= kind == 120 && fields == [0, 5];
        reader.decode(kind, fields);
        Ok(())
    });
    assert!(kept);
    assert_eq!(reader.kinds().get(&5), Some(&u16s("later")));
    let others: Vec<&Text> = reader.kinds().iter().filter(|(id, _)| **id != 5).map(|(_, t)| t).collect();
    assert_eq!(others, [&u16s(kinds::FULL)]);
}

// 输入习惯's counts of a word: its texts together once corrected to or the user's, else each word it was read as
#[test]
fn a_sentence_counts_as_one_word_once_corrected_to_or_the_users() {
    let (mut log, _) = in_memory(&Clock::new());
    let typed = |log: &mut LearnLog, flags: i32| {
        let ni_zai = Words::new(vec![Word::new(u16s("拟"), u16s("ni")), Word::new(u16s("再"), u16s("zai"))]);
        let row = Row { flags, words: ni_zai, origin: Row::NONE, ..row("nizai", "", "") };
        log.record(vec![row], &[], &[]).unwrap().seq
    };
    let counted = |log: &LearnLog| ["拟", "再", "拟再"].map(|t| uses(log.state(), t));
    let (read, over) = (Row::PICK | Row::WHOLE, Row::PICK | Row::WHOLE | Row::CORRECTED);
    typed(&mut log, over);
    assert_eq!(counted(&log), [0, 0, 1]);
    log.forget(&u16s("拟再"));
    typed(&mut log, read);
    assert_eq!(counted(&log), [1, 1, 0]);
    // made the user's word by the second
    let forming = typed(&mut log, read);
    assert!(log.state().mine.contains_key(&u16s("拟再")));
    assert_eq!(counted(&log), [1, 1, 1]);
    log.undo(forming);
    assert_eq!(counted(&log), [1, 1, 0]);
}

#[test]
fn words_taken_in_keep_their_uses_where_the_phone_has_none() {
    let (mut log, _) = in_memory(&Clock::new());
    log.record(vec![row("nihao", "你好", "ni hao")], &[], &[]);
    let day = log.state().day;
    let used = |text: &str, n| LearnRecord::WordUseRow {
        text: u16s(text),
        reading: u16s("ni hao"),
        uses: DayCounts::of(&[(day, n)]),
        last: 0,
    };
    log.absorb(&[mine_row("拟好", "ni hao"), used("拟好", 3), used("你好", 5)]);
    assert_eq!((uses(log.state(), "拟好"), uses(log.state(), "你好")), (3, 1));
    log.absorb(&[used("拟好", 5)]);
    assert_eq!(uses(log.state(), "拟好"), 3);
}

#[test]
fn a_word_is_forgotten_after_thirty_typing_days_without_a_use_and_not_for_days_untyped() {
    let clock = Clock::new();
    let (mut log, _) = in_memory(&clock);
    let first = FirstKey { code: Code::new(u16s(kinds::FULL), u16s("ni")), prev: Text::new() };
    let phrase = u16s("你好呀亲爱的");
    for _ in 0..2 {
        log.record(vec![corrected("ni", "拟", "ni")], &[], &[]);
    }
    log.record(vec![row("k", "你好呀亲爱的", "")], &[], &[]);
    let typed = |log: &mut LearnLog, days: i64| {
        clock.days(days);
        log.record(vec![row("zai", "再", "zai")], &[], &[]);
    };
    (0..29).for_each(|_| typed(&mut log, 1));
    assert!(log.state().firsts.contains_key(&first) && log.state().phrases.contains_key(&phrase));
    // the 30th, months later
    typed(&mut log, 100);
    assert!(log.state().firsts.is_empty() && !log.state().phrases.contains_key(&phrase));
    assert_eq!((uses(log.state(), "拟"), uses(log.state(), "再")), (0, 30));

    // one used every typing day stays first
    let (mut log, _) = in_memory(&clock);
    for _ in 0..2 {
        log.record(vec![corrected("ni", "拟", "ni")], &[], &[]);
    }
    for _ in 0..40 {
        clock.days(1);
        log.record(vec![row("ni", "拟", "ni")], &[], &[]);
    }
    assert_eq!(log.state().firsts.get(&first).unwrap().first, Some(words("拟", "ni")));
}

#[test]
fn englishs_words_change_with_englishs_records_alone() {
    let (mut log, _) = in_memory(&Clock::new());
    log.record(vec![row("nihao", "你好", "ni hao")], &[], &[]);
    let at = log.state().english_version;
    log.record(vec![row("nihao", "你好", "ni hao")], &[], &[]);
    assert_eq!(log.state().english_version, at);
    log.record_english(&[], &u16s("GitHub"), &u16s("github"), EnCommit::TYPED);
    assert!(log.state().english_version > at);
    // a pair taken in with a snapshot, as a restore's
    let mut state = LearnState::new();
    let at = state.english_version;
    state.apply(&LearnRecord::EnPairRow { prev: u16s("i"), word: u16s("am"), count: 1, last_day: 1 });
    assert!(state.english_version > at);
}

#[test]
fn a_fault_of_the_record_turns_learning_off_and_is_reported_once() {
    struct Faulty;
    impl LearnClock for Faulty {
        fn now(&self) -> i64 {
            panic!("a bug")
        }
        fn offset(&self, _: i64) -> i32 {
            0
        }
    }
    let told = Arc::new(AtomicUsize::new(0));
    let t = told.clone();
    let on_error = Arc::new(move |_| {
        t.fetch_add(1, Ordering::SeqCst);
    });
    let log = LearnLog::new(None, Arc::new(Faulty), LogOptions::default());
    let habits = LogHabits::new(Arc::new(Mutex::new(log)), on_error);
    assert!(habits.learns());
    assert!(habits.record(vec![row("ni", "你", "ni")], &[]).is_none());
    habits.forget(&u16s("你"));
    habits.pin(&Code::new(u16s(kinds::FULL), u16s("ni")), &u16s("你"), &u16s("ni"), true);
    assert!(!habits.learns());
    assert_eq!(told.load(Ordering::SeqCst), 1);
}

// the texts of each commit put in place, more than are kept among them
#[test]
fn the_words_put_in_whole_are_in_order_after_every_change() {
    let clock = Clock::new();
    let (mut log, _) = in_memory(&clock);
    let named = |i: usize| -> Text {
        let c = |n: usize| 0x4E00 + n as u16;
        if i.is_multiple_of(3) { vec![c(i / 100), c(i % 100), c(7)] } else { vec![c(i / 100), c(i % 100)] }
    };
    let uses = DayCounts::of(&[(log.state().day, 1)]);
    let rows = (0..5_040).map(|i| LearnRecord::WordUseRow {
        text: named(i),
        reading: Text::new(),
        uses: uses.clone(),
        last: 0,
    });
    log.absorb(&rows.collect::<Vec<_>>());
    let log = Arc::new(Mutex::new(log));
    let made = || LogHabits::new(log.clone(), Arc::new(|e| panic!("{e}")));
    let kept = made();
    let (mut seed, mut seqs) = (1usize, Vec::new());
    let mut random = |n: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % n
    };
    for step in 0..200 {
        let text = named(random(90) + 5_000);
        let what = random(20);
        let mut l = log.lock().unwrap();
        match what {
            0..=7 => {
                seqs.extend(l.record(vec![Row { words: Words::of(text, Text::new()), ..row("k", "", "") }], &[], &[]))
            }
            8..=13 => l.run_typed(text, seqs.last().map(|c: &Commit| c.seq)),
            14 => l.make_mine(&text, &u16s("a a")),
            15 => l.forget(&text),
            16 => l.delete(&text),
            17 => _ = seqs.pop().map(|c| l.undo(c.seq)),
            18 => _ = l.record(vec![row("ni", "你", "ni")], &[], &[]),
            _ if step % 4 == 0 => clock.days(1),
            _ => {}
        }
        drop(l);
        let fresh = made();
        for n in [1, 2, 3] {
            let got = |h: &LogHabits| (h.typed_whole(n), h.typed_apart(n));
            assert_eq!(got(&kept), got(&fresh), "step {step}, {what}, of {n}");
        }
    }
    let listed = [2, 3].map(|n| (kept.typed_whole(n).len(), kept.typed_apart(n).len()));
    assert_eq!(listed.iter().map(|(whole, apart)| whole + apart).sum::<usize>(), 5_000, "{listed:?}");
    assert!(listed[0].1 > 5, "{listed:?}");
}

#[test]
fn a_commit_is_learned_as_it_reads_back() {
    let (mut log, _) = in_memory(&Clock::new());
    let take = Take { layout: u16s("abc"), digits: u16s("64"), syllable: u16s("ni") };
    let typed = LearnRecord::Commit(log.record(vec![row("ni", "你", "ni")], &[take], &[]).unwrap());
    assert_eq!(records::decode(&encode(&typed), &mut Reader::new()), Some(typed));
}

/// The records importing [words], each a text and its reading, as batch [id].
fn import(id: i32, words: &[(&str, &str)]) -> Vec<LearnRecord> {
    let words: Vec<Incoming> =
        words.iter().map(|(t, r)| Incoming { text: u16s(t), reading: u16s(r), frequency: None }).collect();
    plan(id, &u16s("a.txt"), 20_000, &words, &mut |_, _| false)
}

fn has(state: &LearnState, text: &str, reading: &str) -> bool {
    state.imports.has_reading(&u16s(text), &u16s(reading))
}

fn copied(bytes: &[u8], out: &mut Vec<u8>) -> bool {
    out.extend_from_slice(bytes);
    true
}

#[test]
fn an_import_leaves_out_what_is_known_and_repeats_and_goes_by_the_files_counts() {
    let words = [
        ("汪小明", "wang xiao ming", None),
        ("鲸园", "jing yuan", Some(3.0)),
        ("你好", "ni hao", Some(9.0)),
        ("鲸园", "jing yuan", Some(5.0)),
        ("量子", "liang zi", Some(7.0)),
    ];
    let words = words.map(|(t, r, frequency)| Incoming { text: u16s(t), reading: u16s(r), frequency });
    let records = plan(4, &u16s("a.scel"), 20_000, &words, &mut |text, _| text == u16s("你好"));
    let batch = LearnRecord::ImportBatch { id: 4, file: u16s("a.scel"), local_day: 20_000, count: 3 };
    assert_eq!(records[0], batch);
    let of = |r: &LearnRecord| match r {
        LearnRecord::Imported { batch: 4, order, text, reading } => {
            format!("{order} {} {}", lossy(text), lossy(reading))
        }
        other => panic!("{other:?}"),
    };
    // 鲸园 once, with the count it first has; the one of no count last
    let expected = ["0 量子 liang zi", "1 鲸园 jing yuan", "2 汪小明 wang xiao ming"];
    assert_eq!(records[1..].iter().map(of).collect::<Vec<_>>(), expected);
    assert!(plan(1, &u16s("b.txt"), 0, &words[..1], &mut |_, _| true).is_empty());
}

#[test]
fn imported_words_keep_their_first_batch_and_order_through_a_fold() {
    let first = import(1, &[("汪小明", "wang xiao ming"), ("行长", "hang zhang")]);
    let second = import(2, &[("行长", "xing zhang"), ("汪小明", "wang xiao ming"), ("鲸园", "jing yuan")]);
    // no minute of their own, with or without a commit after them
    let typed = LearnRecord::Commit(commit(1, 0, vec![row("ni", "你", "ni")]));
    let imports = [first, second].concat();
    for tail in [imports.clone(), [imports, vec![typed]].concat()] {
        let bytes = log_of(&[], &tail);
        let state = log::replay(&bytes);
        assert_eq!(state.imports.batches().iter().map(|b| b.id).collect::<Vec<_>>(), [1, 2]);
        assert!(has(&state, "行长", "hang zhang") && has(&state, "行长", "xing zhang"));
        assert!(!has(&state, "行长", "hang chang"));
        let order = |text: &str| state.imports.order(&u16s(text));
        assert!(order("汪小明") < order("行长") && order("行长") < order("鲸园"));
        assert_eq!((order("你好"), state.imports.size), (-1, 4));
        let folded = folded(&bytes);
        assert!(dump(&log::replay(&folded)) == dump(&state));
        assert!(!log::fold(&folded, i32::MAX, &mut Vec::new()).unwrap(), "all of it folded");
    }
}

#[test]
fn a_batch_taken_back_is_put_back_once_less_what_was_forgotten_and_a_word_made_the_users_stays() {
    let (mut log, _) = in_memory(&Clock::new());
    let yuan = ("鲸园", "jing yuan");
    log.imports(import(1, &[("汪小明", "wang xiao ming"), ("行长", "hang zhang"), ("行长", "xing zhang"), yuan]));
    let corrected = Row { origin: Row::IMPORTED, ..corrected("wangxiaoming", "汪小明", "wang xiao ming") };
    for _ in 0..2 {
        log.record(vec![corrected.clone()], &[], &[]);
    }
    assert_eq!(log.state().mine[&u16s("汪小明")].how, Mine::FORMED_FROM_IMPORT);
    log.forget(&u16s("行长"));
    assert_eq!(log.state().imports.size, 2);

    let back = LearnRecord::ImportUndo { batch: 1 };
    log.imports(vec![back.clone()]);
    assert!(log.state().imports.is_empty());
    assert!(log.state().mine.contains_key(&u16s("汪小明")));
    // a word comes back with its batch alone
    log.imports(vec![LearnRecord::Imported { batch: 1, order: 3, text: u16s(yuan.0), reading: u16s(yuan.1) }]);
    assert!(!has(log.state(), yuan.0, yuan.1));
    let again = log.state().imports.restore(1);
    assert_eq!(again.len(), 3, "the batch, 汪小明 and 鲸园");
    log.imports(again);
    assert!(has(log.state(), yuan.0, yuan.1) && has(log.state(), "汪小明", "wang xiao ming"));
    assert!(!has(log.state(), "行长", "hang zhang"));
    assert_eq!((log.state().imports.last_id, log.state().imports.size), (1, 2));
    assert!(log.state().imports.restore(1).is_empty());

    // nothing left of it to put back
    ["汪小明", yuan.0].iter().for_each(|t| log.forget(&u16s(t)));
    log.imports(vec![back]);
    assert!(log.state().imports.restore(1).is_empty());
}

#[test]
fn a_rewrite_ends_taking_an_import_back_and_leaves_the_others_their_places() {
    for (undone, emptied) in [(false, true), (true, true), (true, false)] {
        let (mut log, _) = in_memory(&Clock::new());
        log.imports(import(1, &[("汪小明", "wang xiao ming"), ("行长", "hang zhang")]));
        log.imports(import(2, &[("鲸园", "jing yuan"), ("鲸喵", "jing miao")]));
        if undone {
            log.imports(vec![LearnRecord::ImportUndo { batch: 1 }]);
            assert!(!log.state().imports.restore(1).is_empty());
        }
        let rewritten =
            log.rewrite(&mut |bytes, out| if emptied { copied(&FORMAT.header(), out) } else { copied(bytes, out) });
        assert!(rewritten.unwrap());
        let imports = &log.state().imports;
        assert!(imports.restore(1).is_empty(), "{undone} {emptied}");
        assert!(!has(log.state(), "汪小明", "wang xiao ming"));
        // the user model counts them by place
        let left: Vec<(usize, Text)> =
            imports.live_places(None).into_iter().map(|p| (p, imports.text(p).to_vec())).collect();
        let expected = if emptied { Vec::new() } else { vec![(2, u16s("鲸园")), (3, u16s("鲸喵"))] };
        assert_eq!(left, expected);
        assert_eq!(imports.size as usize, expected.len());
        assert_eq!(imports.last_id, 2, "the next batch's id is its own");
    }
}

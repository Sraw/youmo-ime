// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's habits as a session sees them (`Habits.kt`): what it records commits into and ranks by; never the
//! log itself. [Off] is 「用我的输入习惯」 off; [LogHabits] reads and writes a [LearnLog].

use super::habit_ranker::{self, View};
use super::record::kinds;
use super::spelled_form::SpelledForm;
use super::state::{ANY_PREV, FirstKey, StatKey, WINDOW};
use super::{Code, Commit, LearnLog, LearnRecord, LearnState, Row, Take, Words};
use crate::store::OnError;
use crate::text::{Text, code_point_count};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// Typed words 笔画 recalls at most.
const TYPED_MOST: usize = 5_000;

/// [Habits::spelled]'s counts: uses under codes spelling a word in full, corrections under 简拼 ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spelled {
    pub full_uses: i32,
    pub initials_corrections: i32,
}

impl Spelled {
    pub const NONE: Spelled = Spelled { full_uses: 0, initials_corrections: 0 };
}

/// A [Habits::spelled_from] word with its counts and syllables, computed once per record state.
#[derive(Clone, Debug)]
pub struct SpelledWord {
    pub words: Words,
    pub spelled: Spelled,
    pub syllables: Vec<Text>,
    pub letters: usize,
}

impl SpelledWord {
    pub fn new(words: Words, spelled: Spelled) -> Self {
        let syllables: Vec<Text> = words.reading.split(|&c| c == b' ' as u16).map(<[u16]>::to_vec).collect();
        let letters = syllables.iter().map(Vec::len).sum();
        SpelledWord { words, spelled, syllables, letters }
    }
}

/// A pin ([prev] None), or the user's first after [prev]: what the user's sentences keep.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub code: Code,
    pub prev: Option<Text>,
    pub words: Words,
}

/// What the user puts first under a code after the word [prev], after any where None: [sure], picked over another twice
/// running; else once.
#[derive(Clone, Debug, PartialEq)]
pub struct PutFirst {
    pub prev: Option<Text>,
    pub text: Text,
    pub sure: bool,
}

/// [PutFirst]s by the keys of their code.
pub type Firsts = HashMap<Text, Vec<PutFirst>>;

/// The user's habits (`Habits`). Reads and writes take `&self`: a session shares them with the others.
pub trait Habits: Send + Sync {
    fn learns(&self) -> bool;
    /// The typing day (打字日).
    fn today(&self) -> i32;
    fn record(&self, rows: Vec<Row>, takes: &[Take]) -> Option<Commit>;
    /// A 联想 pick ([rows]) continued with the whole phrase [continued]: a use of it whole.
    fn record_continued(&self, rows: Vec<Row>, continued: &[u16]) -> Option<Commit>;
    fn pin(&self, code: &Code, text: &[u16], reading: &[u16], on: bool);
    /// What is learned of [text]; the user's own word is deleted ([delete](Self::delete)).
    fn forget(&self, text: &[u16]);
    /// [text] no word of the user's again till they add it or import it.
    fn delete(&self, text: &[u16]) {
        self.forget(text);
    }
    /// [delete](Self::delete) of each of [texts], as one change.
    fn delete_all(&self, texts: &[Text]) {
        texts.iter().for_each(|t| self.delete(t));
    }
    /// Forgets the whole phrase [text]: its count, no word of that text.
    fn forget_phrase(&self, text: &[u16]);
    /// A fault of learning's own, never the commit's: reported, and nothing more learned this run.
    fn failed(&self, _why: &str) {}
    /// In the last 30 typing days.
    fn uses(&self, code: &Code, words: &Words) -> i32;
    /// While still in use there.
    fn corrections(&self, code: &Code, words: &Words) -> i32;
    fn first(&self, code: &Code, prev: &[u16]) -> Option<Words>;
    fn pinned(&self, code: &Code) -> Option<Words>;
    /// Used under [code] in the last 30 typing days, to inject where the decoder lacks them.
    fn used(&self, code: &Code) -> Vec<Words>;
    /// The commit that first used [words] under [code], 0 if none or unknown: breaks ties of uses.
    fn first_use(&self, code: &Code, words: &Words) -> i64;
    /// The commit [text] became the user's word in, or -1: the order of their words.
    fn mine_order(&self, text: &[u16]) -> i64;
    /// Anything learned of [text]: what forgetting it would forget.
    fn knows(&self, text: &[u16]) -> bool;
    /// `ImportedWords.order`, -1 if none.
    fn import_order(&self, _text: &[u16]) -> i64 {
        -1
    }
    /// The reading [text] waits at to become the user's word, None if none.
    fn pending_reading(&self, _text: &[u16]) -> Option<Text> {
        None
    }
    /// The user deleted [text]: what is learned unpicked leaves it.
    fn buried(&self, _text: &[u16]) -> bool {
        false
    }
    /// [text] read [reading] the user's word at once.
    fn make_mine(&self, _text: &[u16], _reading: &[u16]) {}
    /// [make_mine](Self::make_mine) for a word of a run, taken back with the commit [by] that wrote its last character.
    fn make_mine_of_run(&self, _text: &[u16], _reading: &[u16], _by: Option<i64>) {}
    /// [record](Self::record) for a word of a run, taken back as [make_mine_of_run](Self::make_mine_of_run)'s.
    fn record_of_run(&self, rows: Vec<Row>, _by: Option<i64>) {
        self.record(rows, &[]);
    }
    /// [word] typed a character at a time in 笔画: its 分词 recalls it ([typed_whole](Self::typed_whole)), and it is no
    /// word of the user's. Taken back as [make_mine_of_run](Self::make_mine_of_run)'s.
    fn run_typed(&self, _word: Text, _by: Option<i64>) {}
    /// A word for `LastWord`: the user's.
    fn is_word(&self, text: &[u16]) -> bool;
    /// [words] across one keyboard [kind]'s spellings: uses under codes spelling it in full, corrections under 简拼
    /// ones.
    fn spelled(&self, _kind: &[u16], _words: &Words) -> Spelled {
        Spelled::NONE
    }
    /// [kind]'s words with a [spelled](Self::spelled) count, typed under codes starting with [first].
    fn spelled_from(&self, _kind: &[u16], _first: u16) -> Arc<Vec<SpelledWord>> {
        Arc::new(Vec::new())
    }
    /// The texts of [length] characters put in whole with no reading (by strokes or a table) in the last 30 typing
    /// days, or typed by strokes a character at a time and the user's since, most used first, then the last used; of
    /// all lengths, with [typed_apart](Self::typed_apart)'s, the first [TYPED_MOST].
    fn typed_whole(&self, _length: usize) -> Arc<Vec<Text>> {
        Arc::default()
    }
    /// Those only ever typed by strokes a character at a time ([run_typed](Self::run_typed)), in the same order.
    fn typed_apart(&self, _length: usize) -> Arc<Vec<Text>> {
        Arc::default()
    }
    /// How often each syllable was taken for [digits] on the nine keys of [layout].
    fn bar(&self, layout: &[u16], digits: &[u16]) -> HashMap<Text, i32>;
    /// Takes [commit] back if one of the last few and in the tail; whether it was.
    fn undo(&self, _commit: &Commit) -> bool {
        false
    }
    /// [undo](Self::undo) of each of [commits] in turn: whether each was.
    fn undo_all(&self, commits: &[Commit]) -> Vec<bool> {
        commits.iter().map(|c| self.undo(c)).collect()
    }
    /// Which writing of the record this is: on a change, commits a session kept are no longer the record's.
    fn rewrites(&self) -> i64 {
        0
    }
    /// Pins under [kind]'s codes and the user's multi-character firsts: what the user's sentences keep.
    fn kept(&self, _kind: &[u16]) -> Arc<Vec<Kept>> {
        Arc::new(Vec::new())
    }
    /// The user's firsts under the codes of [kind].
    fn firsts_of(&self, _kind: &[u16]) -> Arc<Firsts> {
        Arc::default()
    }
    // no defaults below: a wrapper that forgot one would silently lose the user's blocks or resets
    /// Texts blocked under a table's [code] alone.
    fn blocked_under(&self, code: &Code) -> HashSet<Text>;
    /// Blocks [text] under a table's [code] alone, or ([on] false) lets it show there again.
    fn block_under(&self, code: &Code, text: &[u16], on: bool);
    /// 往后排: the words put past the first page under [code].
    fn demoted(&self, code: &Code) -> Vec<Words>;
    /// Whether [text] is among [demoted]'s words under [code], asked per candidate without copying them.
    fn demotes(&self, code: &Code, text: &[u16]) -> bool {
        self.demoted(code).iter().any(|w| w.text == text)
    }
    /// Whether any word is put past the first page anywhere: false, no candidate's code need be asked.
    fn demotes_any(&self) -> bool;
    /// Puts [text] read [reading] past the first page under [code], or ([on] false) back where it ranks.
    fn demote(&self, code: &Code, text: &[u16], reading: &[u16], on: bool);
    /// Whether [text] has an order learned under [code]: uses, or a first there.
    fn knows_under(&self, _code: &Code, _text: &[u16]) -> bool {
        false
    }
    /// Forgets [text]'s order learned under [code] alone.
    fn forget_under(&self, _code: &Code, _text: &[u16]) {}
}

/// 「用我的输入习惯」 off (`Habits.OFF`): nothing learned or read.
pub struct Off;

impl Habits for Off {
    fn learns(&self) -> bool {
        false
    }
    fn today(&self) -> i32 {
        0
    }
    fn record(&self, _: Vec<Row>, _: &[Take]) -> Option<Commit> {
        None
    }
    fn record_continued(&self, _: Vec<Row>, _: &[u16]) -> Option<Commit> {
        None
    }
    fn pin(&self, _: &Code, _: &[u16], _: &[u16], _: bool) {}
    fn forget(&self, _: &[u16]) {}
    fn forget_phrase(&self, _: &[u16]) {}
    fn uses(&self, _: &Code, _: &Words) -> i32 {
        0
    }
    fn corrections(&self, _: &Code, _: &Words) -> i32 {
        0
    }
    fn first(&self, _: &Code, _: &[u16]) -> Option<Words> {
        None
    }
    fn pinned(&self, _: &Code) -> Option<Words> {
        None
    }
    fn used(&self, _: &Code) -> Vec<Words> {
        Vec::new()
    }
    fn first_use(&self, _: &Code, _: &Words) -> i64 {
        0
    }
    fn mine_order(&self, _: &[u16]) -> i64 {
        -1
    }
    fn knows(&self, _: &[u16]) -> bool {
        false
    }
    fn is_word(&self, _: &[u16]) -> bool {
        false
    }
    fn bar(&self, _: &[u16], _: &[u16]) -> HashMap<Text, i32> {
        HashMap::new()
    }
    fn blocked_under(&self, _: &Code) -> HashSet<Text> {
        HashSet::new()
    }
    fn block_under(&self, _: &Code, _: &[u16], _: bool) {}
    fn demoted(&self, _: &Code) -> Vec<Words> {
        Vec::new()
    }
    fn demotes_any(&self) -> bool {
        false
    }
    fn demote(&self, _: &Code, _: &[u16], _: &[u16], _: bool) {}
}

/// Hand-added words go after formed ones, in list order.
pub const HAND: i64 = i64::MAX / 2;

/// These habits as `HabitRanker` reads them (`rankView`): without [pins] nothing is pinned (tables, handwriting);
/// without [mine] the user's words are no tier; without [imports] neither are imported words.
pub struct RankView<'a> {
    habits: &'a dyn Habits,
    pins: bool,
    mine: bool,
    imports: bool,
    added: &'a [Text],
    alone: bool,
}

impl<'a> RankView<'a> {
    /// With the words [added] by hand the user's own as those learned are.
    pub fn with_added(self, added: &'a [Text]) -> Self {
        RankView { added, ..self }
    }

    /// With [words] alone the user's own, though the record has others.
    pub fn with_alone(self, words: &'a [Text]) -> Self {
        RankView { added: words, alone: true, ..self }
    }
}

pub fn rank_view(habits: &dyn Habits, pins: bool, mine: bool, imports: bool) -> RankView<'_> {
    RankView { habits, pins, mine, imports, added: &[], alone: false }
}

impl View for RankView<'_> {
    fn pinned(&self, code: &Code) -> Option<Words> {
        if self.pins { self.habits.pinned(code) } else { None }
    }
    fn first(&self, code: &Code, prev: &[u16]) -> Option<Words> {
        self.habits.first(code, prev)
    }
    fn uses(&self, code: &Code, words: &Words) -> i32 {
        self.habits.uses(code, words)
    }
    fn corrections(&self, code: &Code, words: &Words) -> i32 {
        self.habits.corrections(code, words)
    }
    fn first_use(&self, code: &Code, words: &Words) -> i64 {
        self.habits.first_use(code, words)
    }
    fn mine_order(&self, text: &[u16]) -> i64 {
        if !self.mine {
            return -1;
        }
        let m = if self.alone && !self.added.iter().any(|t| t == text) { -1 } else { self.habits.mine_order(text) };
        if m >= 0 { m } else { self.added.iter().position(|t| t == text).map_or(-1, |i| HAND + i as i64) }
    }
    fn import_order(&self, text: &[u16]) -> i64 {
        if self.imports { self.habits.import_order(text) } else { -1 }
    }
    fn spelled(&self, kind: &[u16], words: &Words) -> Spelled {
        self.habits.spelled(kind, words)
    }
}

type Bars = HashMap<(Text, Text), HashMap<Text, i32>>;
type KeptByKind = HashMap<Text, Arc<Vec<Kept>>>;
/// [Habits::typed_whole]'s and [Habits::typed_apart]'s of one length.
type TypedWhole = [Arc<Vec<Text>>; 2];

// what is gathered once per record state (its id and version): asked many times a key
#[derive(Default)]
struct Caches {
    row_texts: Option<(u64, i64, Arc<HashSet<Text>>)>,
    from: Option<(u64, i64, i32)>,
    from_cache: HashMap<(Text, u16), Arc<Vec<SpelledWord>>>,
    bars: Option<(u64, i64, Arc<Bars>)>,
    kept: Option<(u64, i64, Arc<KeptByKind>)>,
    firsts: Option<(u64, i64, Text, Arc<Firsts>)>,
    whole: Option<Whole>,
}

/// [Habits] over a [LearnLog] (`LogHabits`), opened by whoever made it. A write failing other than on disk (a
/// record bug, a panic here) turns learning off for the run, reported to [on_error] once: typing goes on as if off.
pub struct LogHabits {
    log: Arc<Mutex<LearnLog>>,
    on_error: OnError,
    failed: AtomicBool,
    caches: Mutex<Caches>,
}

/// A lock a panic while held left poisoned is still taken: learning stops (LogHabits::guarded), typing goes on.
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl LogHabits {
    pub fn new(log: Arc<Mutex<LearnLog>>, on_error: OnError) -> Self {
        LogHabits { log, on_error, failed: AtomicBool::new(false), caches: Mutex::new(Caches::default()) }
    }

    pub fn log(&self) -> &Arc<Mutex<LearnLog>> {
        &self.log
    }

    fn guarded<T>(&self, otherwise: T, write: impl FnOnce(&mut LearnLog) -> T) -> T {
        if self.failed.load(Ordering::SeqCst) {
            return otherwise;
        }
        let result = panic::catch_unwind(AssertUnwindSafe(|| write(&mut lock(&self.log))));
        match result {
            Ok(t) => t,
            Err(e) => {
                let why = e
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| e.downcast_ref::<&str>().copied())
                    .unwrap_or("a panic");
                self.failed(why);
                otherwise
            }
        }
    }

    fn read<T>(&self, f: impl FnOnce(&LearnState) -> T) -> T {
        f(lock(&self.log).state())
    }

    fn stat_uses(s: &LearnState, code: &Code, words: &Words) -> Option<(i32, i32, i64)> {
        let key = StatKey { code: code.clone(), text: words.text.clone(), reading: words.reading.clone() };
        s.stats().get(&key).map(|st| {
            let uses = st.uses.sum_from(s.day.wrapping_sub(WINDOW).wrapping_add(1));
            let corrections = st.corrections.sum_from(i32::MIN).wrapping_add(st.older);
            (uses, corrections, st.first_seq)
        })
    }

    fn row_texts(&self, s: &LearnState) -> Arc<HashSet<Text>> {
        let mut c = lock(&self.caches);
        if let Some((id, v, t)) = &c.row_texts
            && *id == s.id
            && *v == s.version
        {
            return t.clone();
        }
        let mut texts = HashSet::new();
        for k in s.stats().keys() {
            texts.insert(k.text.clone());
        }
        for k in s.pairs.keys() {
            texts.insert(k.prev.clone());
            texts.insert(k.next.clone());
        }
        for (k, f) in s.firsts.iter() {
            texts.insert(k.prev.clone());
            if let Some(w) = &f.first {
                texts.insert(w.text.clone());
            }
            for w in &f.set {
                texts.insert(w.text.clone());
            }
        }
        let texts = Arc::new(texts);
        c.row_texts = Some((s.id, s.version, texts.clone()));
        texts
    }

    // read off the state's rows for the word, keyboard and first key: no index rebuilt after each commit
    fn spelled_in(s: &LearnState, kind: &[u16], words: &Words) -> Spelled {
        let keyboard = kinds::keyboard(kind);
        let from = s.day.wrapping_sub(WINDOW).wrapping_add(1);
        let mut uses = 0i32;
        let mut corrections = 0i32;
        for (key, stat) in s.stats_of_word(&words.text, &words.reading) {
            if kinds::keyboard(&key.code.kind) != keyboard {
                continue;
            }
            match SpelledForm::of(&key.code.kind, &key.code.keys, &key.reading) {
                Some(SpelledForm::Full) => uses = uses.wrapping_add(stat.uses.sum_from(from)),
                Some(SpelledForm::Initials) => {
                    corrections = corrections.wrapping_add(stat.corrections.sum_from(i32::MIN).wrapping_add(stat.older))
                }
                Some(SpelledForm::Part) | None => {}
            }
        }
        if uses == 0 && corrections == 0 {
            Spelled::NONE
        } else {
            Spelled { full_uses: uses, initials_corrections: corrections }
        }
    }

    fn spelled_from_in(s: &LearnState, kind: &[u16], keyboard: &[u16], first: u16) -> Vec<SpelledWord> {
        // a nine-key digit: the words of each letter on its key
        let mut firsts = SpelledForm::nine_key_letters(keyboard, first);
        if firsts.is_empty() {
            firsts.push(first);
        }
        let mut seen = HashSet::new();
        let mut words = Vec::new();
        for c in firsts {
            for (_, stat) in s.spelled_from(keyboard, c) {
                if seen.insert(stat.words.clone()) {
                    words.push(stat.words.clone());
                }
            }
        }
        // only those that move a word: walked every key. Counts as the keyboard has them (kind's own)
        words
            .into_iter()
            .filter_map(|w| {
                let sp = Self::spelled_in(s, kind, &w);
                (sp.full_uses >= habit_ranker::FULL_USES || sp.initials_corrections > 0)
                    .then(|| SpelledWord::new(w, sp))
            })
            .collect()
    }

    fn several(words: &Words) -> bool {
        code_point_count(&words.text) > 1
    }

    // each 分词 key asks, and the record may hold tens of thousands of words: gathered whole once a day or after a
    // deletion, and each commit's texts put in place
    fn typed(&self, apart: bool, length: usize) -> Arc<Vec<Text>> {
        self.read(|s| {
            let mut c = lock(&self.caches);
            let whole = c.whole.get_or_insert_default();
            whole.read(s);
            whole.of(length)[apart as usize].clone()
        })
    }
}

/// What [LogHabits::typed] gathers of one state.
#[derive(Default)]
struct Whole {
    of: Option<(u64, i64, i32)>,
    // in order, the first TYPED_MOST
    most: Vec<PutIn>,
    by: HashMap<usize, TypedWhole>,
}

// the most used first, then the last used, then by text
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct PutIn {
    used: Reverse<(i32, i32, i64)>,
    text: Text,
    apart: bool,
}

impl PutIn {
    fn of(s: &LearnState, text: &Text) -> Option<PutIn> {
        let whole = s.word_uses.get(text).and_then(|readings| readings.get(&[][..]));
        let from = s.day.wrapping_sub(WINDOW).wrapping_add(1);
        let (mut count, mut last) = (0, i32::MIN);
        for u in whole.into_iter().chain(s.runs.get(text)) {
            let n = u.sum_from(from);
            if n > 0 {
                count += n;
                last = last.max(u.last_day());
            }
        }
        (count > 0 && text.len() > 1).then(|| PutIn {
            used: Reverse((count, last, s.last_put_in(text))),
            text: text.clone(),
            apart: whole.is_none() && !s.mine.contains_key(text),
        })
    }
}

impl Whole {
    fn read(&mut self, s: &LearnState) {
        let now = (s.id, s.version, s.day);
        let Some(was) = self.of.replace(now).filter(|was| (was.0, was.2) == (now.0, now.2)) else {
            return self.gather(s);
        };
        if was.1 == now.1 {
            return;
        }
        let Some(changed) = s.put_in_since(was.1) else { return self.gather(s) };
        if changed.is_empty() {
            return;
        }
        self.by.clear();
        // each only moves up, so what is past the first TYPED_MOST stays there
        self.most.retain(|p| !changed.contains(&p.text));
        for p in changed.into_iter().filter_map(|t| PutIn::of(s, t)) {
            let at = self.most.partition_point(|q| *q < p);
            self.most.insert(at, p);
        }
        self.most.truncate(TYPED_MOST);
    }

    fn gather(&mut self, s: &LearnState) {
        let whole = s.word_uses.iter().filter(|(_, readings)| readings.contains_key(&[][..])).map(|(t, _)| t);
        let runs = s.runs.keys().filter(|t| !s.word_uses.get(*t).is_some_and(|r| r.contains_key(&[][..])));
        let mut all: Vec<PutIn> = whole.chain(runs).filter_map(|t| PutIn::of(s, t)).collect();
        if all.len() > TYPED_MOST {
            all.select_nth_unstable(TYPED_MOST);
            all.truncate(TYPED_MOST);
        }
        all.sort_unstable();
        self.most = all;
        self.by.clear();
    }

    // by characters, not UTF-16 units, a part of 分词 being a character
    fn of(&mut self, length: usize) -> &TypedWhole {
        let most = &self.most;
        self.by.entry(length).or_insert_with(|| {
            [false, true].map(|apart| {
                let fits = |p: &&PutIn| p.apart == apart && length > 1 && code_point_count(&p.text) == length;
                Arc::new(most.iter().filter(fits).map(|p| p.text.clone()).collect())
            })
        })
    }
}

impl Habits for LogHabits {
    fn learns(&self) -> bool {
        !self.failed.load(Ordering::SeqCst)
    }

    fn today(&self) -> i32 {
        self.read(|s| s.day)
    }

    fn rewrites(&self) -> i64 {
        self.guarded(0, |log| log.rewrites())
    }

    fn record(&self, rows: Vec<Row>, takes: &[Take]) -> Option<Commit> {
        self.guarded(None, |log| log.record(rows, takes, &[]))
    }

    fn record_continued(&self, rows: Vec<Row>, continued: &[u16]) -> Option<Commit> {
        self.guarded(None, |log| log.record(rows, &[], continued))
    }

    fn pin(&self, code: &Code, text: &[u16], reading: &[u16], on: bool) {
        self.guarded((), |log| log.pin(code, text, reading, on))
    }

    fn forget(&self, text: &[u16]) {
        self.guarded((), |log| log.forget(text))
    }

    fn delete(&self, text: &[u16]) {
        self.guarded((), |log| log.delete(text))
    }

    fn delete_all(&self, texts: &[Text]) {
        self.guarded((), |log| log.delete_all(texts))
    }

    fn forget_phrase(&self, text: &[u16]) {
        self.guarded((), |log| log.forget_phrase(text))
    }

    fn buried(&self, text: &[u16]) -> bool {
        self.read(|s| s.buried.contains(text))
    }

    fn make_mine(&self, text: &[u16], reading: &[u16]) {
        self.guarded((), |log| log.make_mine(text, reading))
    }

    fn make_mine_of_run(&self, text: &[u16], reading: &[u16], by: Option<i64>) {
        self.guarded((), |log| log.make_mine_of_run(text, reading, by))
    }

    fn record_of_run(&self, rows: Vec<Row>, by: Option<i64>) {
        self.guarded((), |log| log.record_of_run(rows, by))
    }

    fn run_typed(&self, word: Text, by: Option<i64>) {
        self.guarded((), |log| log.run_typed(word, by))
    }

    fn block_under(&self, code: &Code, text: &[u16], on: bool) {
        self.guarded((), |log| {
            log.event(|minute, _| LearnRecord::TableBlock {
                minute,
                im: kinds::table_of(&code.kind),
                code: code.keys.clone(),
                text: text.to_vec(),
                on,
            });
        })
    }

    fn knows_under(&self, code: &Code, text: &[u16]) -> bool {
        self.read(|s| {
            s.stats_of(code).iter().any(|(k, _)| k.text == text)
                || s.firsts.iter().any(|(k, f)| {
                    k.code == *code
                        && (f.first.as_ref().is_some_and(|w| w.text == text) || f.set.iter().any(|w| w.text == text))
                })
        })
    }

    fn forget_under(&self, code: &Code, text: &[u16]) {
        self.guarded((), |log| {
            log.event(|minute, _| LearnRecord::TableForget {
                minute,
                im: kinds::table_of(&code.kind),
                code: code.keys.clone(),
                text: text.to_vec(),
            });
        })
    }

    fn undo(&self, commit: &Commit) -> bool {
        self.guarded(false, |log| log.undo_recent(commit.seq, Some(&LearnRecord::Commit(commit.clone()))))
    }

    fn undo_all(&self, commits: &[Commit]) -> Vec<bool> {
        let mut undone = Vec::with_capacity(commits.len());
        self.guarded((), |log| log.undo_all(commits, &mut |u| undone.push(u)));
        undone.resize(commits.len(), false);
        undone
    }

    fn failed(&self, why: &str) {
        if self.failed.swap(true, Ordering::SeqCst) {
            return;
        }
        (self.on_error)(io::Error::other(format!("learning off for this run: {why}")));
    }

    fn uses(&self, code: &Code, words: &Words) -> i32 {
        self.read(|s| Self::stat_uses(s, code, words).map_or(0, |u| u.0))
    }

    fn corrections(&self, code: &Code, words: &Words) -> i32 {
        self.read(|s| Self::stat_uses(s, code, words).map_or(0, |u| u.1))
    }

    fn first(&self, code: &Code, prev: &[u16]) -> Option<Words> {
        // the first after [prev], else the code's first after any word
        let at = |p: &[u16]| FirstKey { code: code.clone(), prev: p.to_vec() };
        self.read(|s| [prev, &ANY_PREV[..]].iter().find_map(|p| s.firsts.get(&at(p)).and_then(|f| f.first.clone())))
    }

    fn pinned(&self, code: &Code) -> Option<Words> {
        self.read(|s| s.pins.get(code).cloned())
    }

    fn used(&self, code: &Code) -> Vec<Words> {
        self.read(|s| {
            let from = s.day.wrapping_sub(WINDOW).wrapping_add(1);
            s.stats_of(code)
                .into_iter()
                .filter(|(_, st)| st.uses.sum_from(from) > 0)
                .map(|(_, st)| st.words.clone())
                .collect()
        })
    }

    fn first_use(&self, code: &Code, words: &Words) -> i64 {
        self.read(|s| Self::stat_uses(s, code, words).map_or(0, |u| u.2))
    }

    fn mine_order(&self, text: &[u16]) -> i64 {
        self.read(|s| s.mine.get(text).map_or(-1, |m| m.since_seq))
    }

    // asked a few times per long press: the texts the rows hold, gathered once per state. An imported word is the
    // user's to delete, typed or not
    fn knows(&self, text: &[u16]) -> bool {
        self.read(|s| {
            s.mine.contains_key(text)
                || !s.imports.places_of(text).is_empty()
                || s.pending.contains_key(text)
                || s.word_uses.contains_key(text)
                || s.runs.contains_key(text)
                || self.row_texts(s).contains(text)
        })
    }

    fn is_word(&self, text: &[u16]) -> bool {
        self.read(|s| s.mine.contains_key(text))
    }

    fn spelled(&self, kind: &[u16], words: &Words) -> Spelled {
        self.read(|s| Self::spelled_in(s, kind, words))
    }

    fn typed_whole(&self, length: usize) -> Arc<Vec<Text>> {
        self.typed(false, length)
    }

    fn typed_apart(&self, length: usize) -> Arc<Vec<Text>> {
        self.typed(true, length)
    }

    fn spelled_from(&self, kind: &[u16], first: u16) -> Arc<Vec<SpelledWord>> {
        self.read(|s| {
            let mut c = lock(&self.caches);
            // advance() moves the day with no version of its own
            if c.from != Some((s.id, s.version, s.day)) {
                c.from = Some((s.id, s.version, s.day));
                c.from_cache.clear();
            }
            let keyboard = kinds::keyboard(kind);
            c.from_cache
                .entry((keyboard.clone(), first))
                .or_insert_with(|| Arc::new(Self::spelled_from_in(s, kind, &keyboard, first)))
                .clone()
        })
    }

    fn import_order(&self, text: &[u16]) -> i64 {
        self.read(|s| s.imports.order(text))
    }

    fn pending_reading(&self, text: &[u16]) -> Option<Text> {
        self.read(|s| s.pending.get(text).map(|p| p.reading.clone()))
    }

    fn demoted(&self, code: &Code) -> Vec<Words> {
        self.read(|s| s.demoted.get(code).cloned().unwrap_or_default())
    }

    fn demotes(&self, code: &Code, text: &[u16]) -> bool {
        self.read(|s| s.demoted.get(code).is_some_and(|set| set.iter().any(|w| w.text == text)))
    }

    fn demotes_any(&self) -> bool {
        self.read(|s| !s.demoted.is_empty())
    }

    fn demote(&self, code: &Code, text: &[u16], reading: &[u16], on: bool) {
        self.guarded((), |log| log.demote(code, text, reading, on))
    }

    fn blocked_under(&self, code: &Code) -> HashSet<Text> {
        let key = (kinds::table_of(&code.kind), code.keys.clone());
        self.read(|s| s.table_blocks.get(&key).cloned().unwrap_or_default())
    }

    fn kept(&self, kind: &[u16]) -> Arc<Vec<Kept>> {
        self.read(|s| {
            let mut c = lock(&self.caches);
            let by_kind = match &c.kept {
                Some((id, v, k)) if *id == s.id && *v == s.version => k.clone(),
                _ => {
                    // a lone character is the sentence's to read (得 pinned, wodeshu still 我的书)
                    let pins = s.pins.iter().filter(|(_, w)| Self::several(w)).map(|(code, w)| Kept {
                        code: code.clone(),
                        prev: None,
                        words: w.clone(),
                    });
                    let firsts = s.firsts.iter().filter_map(|(k, f)| {
                        f.first.as_ref().filter(|w| Self::several(w)).map(|w| Kept {
                            code: k.code.clone(),
                            prev: (k.prev != ANY_PREV).then(|| k.prev.clone()),
                            words: w.clone(),
                        })
                    });
                    let mut grouped: HashMap<Text, Vec<Kept>> = HashMap::new();
                    for k in pins.chain(firsts) {
                        grouped.entry(k.code.kind.clone()).or_default().push(k);
                    }
                    let by_kind: Arc<KeptByKind> =
                        Arc::new(grouped.into_iter().map(|(k, v)| (k, Arc::new(v))).collect());
                    c.kept = Some((s.id, s.version, by_kind.clone()));
                    by_kind
                }
            };
            by_kind.get(kind).cloned().unwrap_or_default()
        })
    }

    fn firsts_of(&self, kind: &[u16]) -> Arc<Firsts> {
        self.read(|s| {
            let mut c = lock(&self.caches);
            if let Some((id, v, k, firsts)) = &c.firsts
                && (*id, *v, k.as_slice()) == (s.id, s.version, kind)
            {
                return firsts.clone();
            }
            let mut firsts = Firsts::new();
            for (key, f) in s.firsts.iter().filter(|(key, _)| key.code.kind == kind) {
                if let Some(w) = f.first.as_ref().or(f.set.last()) {
                    let prev = (key.prev != ANY_PREV).then(|| key.prev.clone());
                    let put = PutFirst { prev, text: w.text.clone(), sure: f.first.is_some() };
                    firsts.entry(key.code.keys.clone()).or_default().push(put);
                }
            }
            // a hash map's order is no order
            firsts.values_mut().for_each(|f| f.sort_by(|a, b| a.prev.cmp(&b.prev)));
            let firsts = Arc::new(firsts);
            c.firsts = Some((s.id, s.version, kind.to_vec(), firsts.clone()));
            firsts
        })
    }

    fn bar(&self, layout: &[u16], digits: &[u16]) -> HashMap<Text, i32> {
        self.read(|s| {
            let mut c = lock(&self.caches);
            let bars = match &c.bars {
                Some((id, v, b)) if *id == s.id && *v == s.version => b.clone(),
                _ => {
                    let mut by: Bars = HashMap::new();
                    for (take, counted) in &s.bars {
                        by.entry((take.layout.clone(), take.digits.clone()))
                            .or_default()
                            .insert(take.syllable.clone(), counted.count);
                    }
                    let by = Arc::new(by);
                    c.bars = Some((s.id, s.version, by.clone()));
                    by
                }
            };
            bars.get(&(layout.to_vec(), digits.to_vec())).cloned().unwrap_or_default()
        })
    }
}

/// Maps the app's text to what learning reads.
pub type Simplify = Arc<dyn Fn(&[u16]) -> Text + Send + Sync>;

/// How a session learns into the record (`LearnTo`): [kind] files its keys; [simplify] maps the app's traditional
/// characters to simplified (`Simplifier`).
#[derive(Clone)]
pub struct LearnTo {
    pub habits: Arc<dyn Habits>,
    pub kind: Text,
    pub simplify: Simplify,
}

impl Default for LearnTo {
    fn default() -> Self {
        LearnTo { habits: Arc::new(Off), kind: crate::text::u16s(kinds::FULL), simplify: Arc::new(|t| t.to_vec()) }
    }
}

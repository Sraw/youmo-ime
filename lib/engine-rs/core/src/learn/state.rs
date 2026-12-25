// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::DayCounts;
use super::habit_ranker;
use super::imported::ImportedWords;
use super::phrases;
use super::record::{
    Before, Code, Commit, EnCommit, First, LearnRecord, Mine, Pending, Row, Take, Word, Words, en_word, kinds,
};
use super::spelled_form::SpelledForm;
use crate::text::{Text, all_han, code_point_count};
use crate::util::LinkedMap;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// 最近: in typing days.
pub const WINDOW: i32 = 30;
// the last texts put in that are told apart, more being gathered anew: a 分词 asks after a commit or a few
const PUT_IN_KEPT: usize = 64;
/// A commit longer than this is not made a word.
pub const MAX_FORMED: usize = 4;
/// A word typed split by its parts' strokes is the user's at its first commit up to this long.
pub const MAX_SPLIT: usize = 12;
/// A first's last change by a forget: no undo restores it.
pub const FORGOTTEN: i64 = -1;
/// The word before of a first under its code after any word ([LearnRecord::FirstsMoved]'s): never a text typed.
pub const ANY_PREV: [u16; 1] = [0xFFFF];
/// What [LearnRecord::FirstsMoved] moves by: every table's kind, and the kinds 调频 was on for with the shortest code
/// it sorted.
pub type OldOrder = (Vec<Text>, Vec<(Text, i32)>);

/// (code, words) used in commits, by typing day (`LearnState.Stat`).
#[derive(Clone, Debug)]
pub struct Stat {
    pub words: Words,
    pub uses: DayCounts,
    pub corrections: DayCounts,
    pub older: i32,
    pub first_seq: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StatKey {
    pub code: Code,
    pub text: Text,
    pub reading: Text,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FirstKey {
    pub code: Code,
    pub prev: Text,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PairKey {
    pub prev: Text,
    pub next: Text,
    pub next_reading: Text,
}

/// A count and the typing day it last went up.
#[derive(Clone, Debug)]
pub struct Counted {
    pub count: i32,
    pub last_day: i32,
}

#[derive(Clone, Debug)]
pub struct EnWord {
    pub flags: i32,
    pub uses: DayCounts,
}

pub type TableWordKey = (Text, Text, Text);

/// What applying records changed that the user model keeps apart (`LearnState.Changes`).
#[derive(Clone, Default, Debug)]
pub struct Changes {
    pub formed: LinkedMap<Text, Text>,
    pub removed: LinkedMap<Text, Text>,
    pub forgotten: Vec<Text>,
    pub recount: bool,
    // counted anew for more than commits taken back
    anew: bool,
    /// Pinyin's and the tables' commits taken back.
    pub undone: Vec<Commit>,
    pub window: bool,
    pub commits: Vec<Commit>,
    pub imports: bool,
    pub pins: bool,
}

impl Changes {
    /// An English commit taken back is none: the user model counts no English.
    pub fn is_empty(&self) -> bool {
        self.formed.is_empty()
            && self.removed.is_empty()
            && self.forgotten.is_empty()
            && (!self.recount || self.only_undone().is_some_and(<[Commit]>::is_empty))
            && !self.window
            && self.commits.is_empty()
            && !self.imports
            && !self.pins
    }

    /// The commits taken back, where the counts change for those alone.
    pub fn only_undone(&self) -> Option<&[Commit]> {
        let more = self.anew || self.window || self.imports || self.pins;
        (self.recount && !more && self.removed.is_empty() && self.commits.is_empty()).then_some(&self.undone)
    }

    fn all_anew(&mut self) {
        self.recount = true;
        self.anew = true;
    }

    /// From [was] to [now], a state rebuilt: user words that came and went, every count anew.
    pub fn between(was: &LearnState, now: &LearnState) -> Changes {
        let mut c = Changes::default();
        let mut was_mine: Vec<_> = was.mine.iter().collect();
        was_mine.sort_by(|a, b| a.0.cmp(b.0));
        for (text, m) in was_mine {
            if now.mine.get(text).map(|n| &n.reading) != Some(&m.reading) {
                c.removed.insert(text.clone(), m.reading.clone());
            }
        }
        let mut now_mine: Vec<_> = now.mine.iter().collect();
        now_mine.sort_by(|a, b| a.0.cmp(b.0));
        for (text, m) in now_mine {
            if was.mine.get(text).map(|w| &w.reading) != Some(&m.reading) {
                c.formed.insert(text.clone(), m.reading.clone());
            }
        }
        c.all_anew();
        c.imports = true;
        c
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum BeforeKey {
    First(FirstKey),
    Mine(Text),
    Pending(Text),
}

static IDS: AtomicU64 = AtomicU64::new(0);

/// What the learning record says (`LearnState`): built only by [apply](Self::apply), record after record.
/// Cloned for a learner that hears a change after the next record (`UserSide`).
#[derive(Clone)]
pub struct LearnState {
    pub cut: i32,
    pub last_minute: i32,
    pub day: i32,
    pub local_day: i32,
    pub next_seq: i64,
    pub restored_minute: i32,
    stat_map: HashMap<Arc<StatKey>, Stat>,
    // the map's keys, in insertion order, as Kotlin's LinkedHashMaps: their order reaches what sessions inject
    stats_by_code: HashMap<Code, Vec<Arc<StatKey>>>,
    stats_by_word: HashMap<(Text, Text), Vec<Arc<StatKey>>>,
    spelled_by_first: HashMap<(Text, u16), Vec<Arc<StatKey>>>,
    pub word_uses: HashMap<Text, HashMap<Text, DayCounts>>,
    /// Words of characters 笔画 typed one at a time, for its 分词 alone.
    pub runs: HashMap<Text, DayCounts>,
    // the commits of the last day each of [runs] was typed by with the day each was counted on, for their undo, and the
    // last each text was put in whole by: these order the texts of one day, the last of the two kept in their rows
    run_by: HashMap<Text, Vec<(i64, i32)>>,
    put_in: HashMap<Text, i64>,
    // the texts put in whole, typed in a run or become the user's, with the version each was at; all from the second
    put_in_at: VecDeque<(i64, Text)>,
    put_in_from: i64,
    pub firsts: LinkedMap<FirstKey, First>,
    pub pending: HashMap<Text, Pending>,
    pub mine: HashMap<Text, Mine>,
    pub pairs: HashMap<PairKey, Counted>,
    pub phrases: HashMap<Text, Counted>,
    pub pins: LinkedMap<Code, Words>,
    /// 往后排: words put past the first page under each code, each set in insertion order.
    pub demoted: HashMap<Code, Vec<Words>>,
    // a demotion a commit's pick lifted, by the commit's seq: its undo puts it back. Only the tail's commits can be
    // undone and the tail is replayed at each open, so this needs no row
    lifted_by: Vec<((Code, Words), i64)>,
    pub bars: HashMap<Take, Counted>,
    pub en_words: HashMap<Text, EnWord>,
    pub en_pairs: HashMap<(Text, Text), Counted>,
    /// In save order, which a table offers them in under one code.
    pub table_words: LinkedMap<TableWordKey, i32>,
    pub no_predict: HashSet<(Text, Text)>,
    /// Words the user deleted and has not imported since: what is learned unpicked never brings them back.
    pub buried: HashSet<Text>,
    pub dates: HashMap<i32, i32>,
    pub imports: ImportedWords,
    pub table_blocks: HashMap<(Text, Text), HashSet<Text>>,
    /// [LearnRecord::FirstsMoved] is done: never again in this record.
    pub firsts_moved: bool,
    /// Records of a type this build does not know, kept as they are.
    pub kept: Vec<LearnRecord>,
    changes: Changes,
    pub version: i64,
    pub english_version: i64,
    pub table_blocks_version: i64,
    pub table_words_version: i64,
    pub id: u64,
}

impl Default for LearnState {
    fn default() -> Self {
        Self::new()
    }
}

fn old(last_day: i32, today: i32) -> bool {
    last_day == i32::MIN || today.wrapping_sub(last_day) >= WINDOW
}

impl LearnState {
    pub fn new() -> Self {
        LearnState {
            cut: -1,
            last_minute: i32::MIN,
            day: 0,
            local_day: i32::MIN,
            next_seq: 1,
            restored_minute: -1,
            stat_map: HashMap::new(),
            stats_by_code: HashMap::new(),
            stats_by_word: HashMap::new(),
            spelled_by_first: HashMap::new(),
            word_uses: HashMap::new(),
            runs: HashMap::new(),
            run_by: HashMap::new(),
            put_in: HashMap::new(),
            put_in_at: VecDeque::new(),
            put_in_from: 0,
            firsts: LinkedMap::new(),
            pending: HashMap::new(),
            mine: HashMap::new(),
            pairs: HashMap::new(),
            phrases: HashMap::new(),
            pins: LinkedMap::new(),
            demoted: HashMap::new(),
            lifted_by: Vec::new(),
            bars: HashMap::new(),
            en_words: HashMap::new(),
            en_pairs: HashMap::new(),
            table_words: LinkedMap::new(),
            no_predict: HashSet::new(),
            buried: HashSet::new(),
            dates: HashMap::new(),
            imports: ImportedWords::new(),
            table_blocks: HashMap::new(),
            firsts_moved: false,
            kept: Vec::new(),
            changes: Changes::default(),
            version: 0,
            english_version: 0,
            table_blocks_version: 0,
            table_words_version: 0,
            id: IDS.fetch_add(1, Ordering::Relaxed) + 1,
        }
    }

    pub fn stats(&self) -> &HashMap<Arc<StatKey>, Stat> {
        &self.stat_map
    }

    /// The rows of what was used under [code].
    pub fn stats_of(&self, code: &Code) -> Vec<(&StatKey, &Stat)> {
        self.indexed(self.stats_by_code.get(code))
    }

    /// Rows of [text] read [reading] under codes spelling it in full or by 简拼, on any keyboard.
    pub fn stats_of_word(&self, text: &[u16], reading: &[u16]) -> Vec<(&StatKey, &Stat)> {
        self.indexed(self.stats_by_word.get(&(text.to_vec(), reading.to_vec())))
    }

    /// Rows spelling their words in full or by 简拼 on [keyboard], filed under [first].
    pub fn spelled_from(&self, keyboard: &[u16], first: u16) -> Vec<(&StatKey, &Stat)> {
        self.indexed(self.spelled_by_first.get(&(keyboard.to_vec(), first)))
    }

    fn indexed(&self, keys: Option<&Vec<Arc<StatKey>>>) -> Vec<(&StatKey, &Stat)> {
        keys.into_iter().flatten().map(|k| self.stat_map.get_key_value(k).map(|(k, s)| (&**k, s)).unwrap()).collect()
    }

    /// Makes [was]'s imported words this state's, keeping their places.
    pub fn keep_imports_of(&mut self, was: &mut LearnState, end_undo: bool) {
        let mut imports = std::mem::take(&mut was.imports);
        imports.take_from(&self.imports, end_undo);
        self.imports = imports.clone();
        was.imports = imports;
    }

    /// What changed since last taken.
    pub fn take_changes(&mut self) -> Changes {
        std::mem::take(&mut self.changes)
    }

    pub fn changes(&self) -> &Changes {
        &self.changes
    }

    /// Nothing learned.
    pub fn is_empty(&self) -> bool {
        self.stat_map.is_empty()
            && self.word_uses.is_empty()
            && self.runs.is_empty()
            && self.firsts.is_empty()
            && self.pending.is_empty()
            && self.mine.is_empty()
            && self.pairs.is_empty()
            && self.phrases.is_empty()
            && self.pins.is_empty()
            && self.demoted.is_empty()
            && self.bars.is_empty()
            && self.en_words.is_empty()
            && self.en_pairs.is_empty()
            && self.table_words.is_empty()
            && self.no_predict.is_empty()
            && self.table_blocks.is_empty()
            && self.imports.is_empty()
            && self.kept.is_empty()
    }

    /// Returns the rows it changed as they were, for an undo to restore.
    pub fn apply(&mut self, record: &LearnRecord) -> Vec<Before> {
        use LearnRecord::*;
        if let Some(said) = self.said(record) {
            return self.apply(&said);
        }
        self.version += 1;
        // the rest may take a text away, or change any
        if !matches!(record, Commit(_) | RunTyped { .. } | Pin { .. } | EnCommit(_)) {
            self.forget_put_in();
        }
        if matches!(
            record,
            EnCommit(_) | EnForget { .. } | EnAdd { .. } | EnCorrect { .. } | Undo { .. } | Absorbed { .. }
        ) || matches!(record, EnWordRow { .. } | EnPairRow { .. })
        {
            self.english_version += 1;
        }
        if let Some(m) = record.minute() {
            self.last_minute = m;
        }
        match record {
            Commit(c) => return self.commit(c),
            Undo { undone_seq, undone, befores, .. } => self.undo(*undone_seq, undone, befores),
            Pin { code, text, reading, on, .. } => {
                if *on {
                    self.pins.insert(code.clone(), Words::of(text.clone(), reading.clone()));
                } else if self.pins.get(code).is_some_and(|w| &w.text == text) {
                    self.pins.remove(code);
                }
                self.changes.pins = true;
            }
            Demote { code, text, reading, on, .. } => self.demote(code, Words::of(text.clone(), reading.clone()), *on),
            Forget { text, older, buries, .. } => {
                if *older {
                    let before = self.table_words.len();
                    self.table_words.retain(|k, _| &k.2 != text);
                    if self.table_words.len() != before {
                        self.table_words_version += 1;
                    }
                }
                if *buries {
                    self.buried.insert(text.clone());
                }
                self.forget(text);
            }
            PhraseForget { text, .. } => {
                self.changes.all_anew();
                self.phrases.remove(text);
            }
            NoPredict { prev, text, on, .. } => {
                let key = (prev.clone(), text.clone());
                if *on {
                    self.no_predict.insert(key);
                } else {
                    self.no_predict.remove(&key);
                }
            }
            TableOrderReset { im, .. } => self.table_order_reset(im),
            // a table's own word: its order under the code forgotten, no tombstone: it is no word of the user's to come
            // back, and its uses count again as pinyin's do
            TableForget { im, code, text, .. } => self.forget_under(&Code::new(kinds::table(im), code.clone()), text),
            TableBlock { im, code, text, on, .. } => self.table_block(im, code, text, *on),
            EnCommit(c) => self.en_commit(c),
            EnForget { word, .. } => {
                self.en_words.remove(word);
                self.en_pairs.retain(|k, _| &k.0 != word && &k.1 != word);
            }
            EnAdd { word, on, .. } => self.en_add(word, *on),
            EnCorrect { word, .. } => self.en_correct(word),
            Restored { minute } => self.restored_minute = *minute,
            Absorbed { minute, added, removed, .. } => self.absorb(*minute, added, removed),
            FirstsMoved { tables, kept, .. } => self.move_firsts(tables, kept),
            RunTyped { seq, day, words, .. } => {
                words.iter().for_each(|w| self.run_typed(w, *day, *seq));
            }
            ImportBatch { .. } | Imported { .. } | ImportUndo { .. } => {
                let changed = self.imports.apply(record);
                // wanted again: its batch undone later is no deletion of it
                if changed && let Imported { text, .. } = record {
                    self.buried.remove(text);
                }
                self.note_imports(changed);
            }
            _ => self.row(record),
        }
        Vec::new()
    }

    // a snapshot's row, or a record kept as it is
    fn row(&mut self, record: &LearnRecord) {
        use LearnRecord::*;
        match record {
            Head(h) => {
                self.cut = h.cut;
                self.last_minute = h.last_minute;
                self.day = h.day;
                self.local_day = h.local_day;
                self.next_seq = h.next_seq;
                self.restored_minute = h.restored_minute;
            }
            StatRow { code, words, uses, corrections, older, first_seq } => {
                let key = StatKey { code: code.clone(), text: words.text.clone(), reading: words.reading.clone() };
                let stat = Stat {
                    words: words.clone(),
                    uses: uses.clone(),
                    corrections: corrections.clone(),
                    older: *older,
                    first_seq: *first_seq,
                };
                self.put_stat(key, stat);
            }
            FirstRow { code, prev, value } => {
                self.firsts.insert(FirstKey { code: code.clone(), prev: prev.clone() }, value.clone());
            }
            PendingRow { text, value } => {
                self.pending.insert(text.clone(), value.clone());
            }
            MineRow { text, value } => self.set_mine(text, value.clone()),
            PairRow { prev, next, next_reading, count, last_day } => {
                let key = PairKey { prev: prev.clone(), next: next.clone(), next_reading: next_reading.clone() };
                self.pairs.insert(key, Counted { count: *count, last_day: *last_day });
            }
            PinRow { code, text, reading } => {
                self.pins.insert(code.clone(), Words::of(text.clone(), reading.clone()));
            }
            BarRow { take, count, last_day } => {
                self.bars.insert(take.clone(), Counted { count: *count, last_day: *last_day });
            }
            PhraseRow { text, count, last_day } => {
                self.phrases.insert(text.clone(), Counted { count: *count, last_day: *last_day });
            }
            EnWordRow { word, flags, uses } => {
                self.en_words.insert(word.clone(), EnWord { flags: *flags, uses: uses.clone() });
            }
            EnPairRow { prev, word, count, last_day } => {
                self.en_pairs.insert((prev.clone(), word.clone()), Counted { count: *count, last_day: *last_day });
            }
            TableWordRow { im, code, text, since } => {
                self.table_words.insert((im.clone(), code.clone(), text.clone()), *since);
                self.table_words_version += 1;
            }
            NoPredictRow { prev, text } => {
                self.no_predict.insert((prev.clone(), text.clone()));
            }
            BuriedRow { text } => {
                self.buried.insert(text.clone());
            }
            TableBlockRow { im, code, text } => self.table_block(im, code, text, true),
            WordUseRow { text, reading, uses, last } => {
                self.put_in_row(text, *last);
                self.word_uses.entry(text.clone()).or_default().insert(reading.clone(), uses.clone());
            }
            RunRow { text, uses, last } => {
                self.put_in_row(text, *last);
                self.runs.insert(text.clone(), uses.clone());
            }
            DateRow { day, local_day } => {
                self.dates.insert(*day, *local_day);
            }
            BatchRow { .. } | ImportedRow { .. } => {
                let changed = self.imports.apply(record);
                self.note_imports(changed);
            }
            Cut => {}
            DemoteRow { code, text, reading } => self.demote(code, Words::of(text.clone(), reading.clone()), true),
            FirstsMovedRow => self.firsts_moved = true,
            _ => self.kept.push(record.clone()),
        }
    }

    fn demote(&mut self, code: &Code, words: Words, on: bool) {
        if on {
            let set = self.demoted.entry(code.clone()).or_default();
            if !set.contains(&words) {
                set.push(words.clone());
            }
        } else {
            let Some(set) = self.demoted.get_mut(code) else { return };
            set.retain(|w| w != &words);
            if set.is_empty() {
                self.demoted.remove(code);
            }
        }
        self.lifted_by.retain(|((c, w), _)| !(c == code && w == &words));
    }

    // a word picked where it was demoted is wanted there again; only a pick, not a sentence or word holding it
    fn lift(&mut self, row: &Row, seq: i64) {
        if row.flags & Row::PICK == 0 {
            return;
        }
        let Some(set) = self.demoted.get(&row.code) else { return };
        let lifted: Vec<Words> = set.iter().filter(|w| habit_ranker::matches(&row.words, w)).cloned().collect();
        for w in lifted {
            self.demote(&row.code, w.clone(), false);
            self.lifted_by.push(((row.code.clone(), w), seq));
        }
    }

    /// Moves the typing day to [to], first sweeping what has gone unused for [WINDOW] days by then.
    fn advance(&mut self, to: i32) {
        if to <= self.day {
            return;
        }
        if self.day > 0 {
            self.sweep(to);
        }
        self.day = to;
        self.english_version += 1;
        self.changes.window = true;
    }

    /// The day's sweep up to typing day [today], without moving the day.
    pub fn sweep_to(&mut self, today: i32) {
        self.version += 1;
        self.english_version += 1;
        self.forget_put_in();
        self.sweep(today);
    }

    fn note_put_in(&mut self, text: &[u16]) {
        self.put_in_at.push_back((self.version, text.to_vec()));
        if self.put_in_at.len() > PUT_IN_KEPT
            && let Some((version, _)) = self.put_in_at.pop_front()
        {
            self.put_in_from = version;
        }
    }

    fn forget_put_in(&mut self) {
        self.put_in_at.clear();
        self.put_in_from = self.version;
    }

    /// The texts put in whole, typed in a run or become the user's since [version](Self::version) was [at], each only
    /// used more than then; None where more changed, or otherwise.
    pub fn put_in_since(&self, at: i64) -> Option<HashSet<&Text>> {
        (at >= self.put_in_from && at <= self.version)
            .then(|| self.put_in_at.iter().rev().take_while(|(v, _)| *v > at).map(|(_, t)| t).collect())
    }

    fn sweep(&mut self, today: i32) {
        let from = today.wrapping_sub(WINDOW).wrapping_add(1);
        self.remove_stats_if(|_, s| old(s.uses.last_day(), today));
        for s in self.stat_map.values_mut() {
            s.uses.drop_before(from);
            s.older = s.older.wrapping_add(s.corrections.drop_before(from));
        }
        self.word_uses.retain(|_, readings| {
            readings.retain(|_, uses| {
                uses.drop_before(from);
                !uses.is_empty()
            });
            !readings.is_empty()
        });
        self.runs.retain(|_, uses| {
            uses.drop_before(from);
            !uses.is_empty()
        });
        let (words, runs) = (&self.word_uses, &self.runs);
        self.put_in.retain(|t, _| words.contains_key(t) || runs.contains_key(t));
        self.run_by.retain(|t, _| runs.contains_key(t));
        // yesterday's are past undoing
        self.run_by.values_mut().for_each(|by| by.drain(..by.len().saturating_sub(1)).for_each(drop));
        self.firsts.retain(|_, f| !old(f.last_day, today));
        self.dates.retain(|&d, _| d >= from);
        self.pending.retain(|_, p| !old(p.first_day, today));
        self.pairs.retain(|_, c| !old(c.last_day, today));
        self.phrases.retain(|_, c| !old(c.last_day, today));
        self.bars.retain(|_, c| !old(c.last_day, today));
        self.en_pairs.retain(|_, c| !old(c.last_day, today));
        self.en_words.retain(|_, w| {
            w.uses.drop_before(from);
            !(w.uses.is_empty() && w.flags == 0)
        });
    }

    fn commit(&mut self, c: &Commit) -> Vec<Before> {
        self.advance(c.day);
        self.local_day = c.local_day;
        self.next_seq = self.next_seq.max(c.seq.wrapping_add(1));
        self.dates.entry(c.day).or_insert(c.local_day);
        let mut befores: LinkedMap<BeforeKey, Before> = LinkedMap::new();
        self.changes.commits.push(c.clone());
        for row in &c.rows {
            self.lift(row, c.seq);
        }
        for row in &c.rows {
            if !keyed(row) {
                continue;
            }
            let key =
                StatKey { code: row.code.clone(), text: row.words.text.clone(), reading: row.words.reading.clone() };
            if !self.stat_map.contains_key(&key) {
                let stat = Stat {
                    words: row.words.clone(),
                    uses: DayCounts::new(),
                    corrections: DayCounts::new(),
                    older: 0,
                    first_seq: c.seq,
                };
                self.put_stat(key.clone(), stat);
            }
            let stat = self.stat_map.get_mut(&key).unwrap();
            stat.words = row.words.clone();
            stat.uses.add(c.day, 1);
            if row.corrected() {
                stat.corrections.add(c.day, 1);
            }
            self.first(row, c, &mut befores);
            if let Some(m) = self.mine.get_mut(&row.words.text)
                && m.reading == row.words.reading
            {
                m.last_used_day = c.day;
                m.last_used_local_day = c.local_day;
            }
        }
        for row in &c.rows {
            if !row.whole() {
                continue;
            }
            // formed first: the commit that makes it the user's word counts it as one, as its undo does
            self.form(row, c, &mut befores);
            for w in self.counted_words_of(row, c) {
                if w.reading.is_empty() && w.text.len() > 1 {
                    self.put_in.insert(w.text.clone(), c.seq);
                    self.note_put_in(&w.text);
                }
                self.word_uses.entry(w.text).or_default().entry(w.reading).or_default().add(c.day, 1);
            }
            for key in pairs_of(row) {
                let p = self.pairs.entry(key).or_insert(Counted { count: 0, last_day: c.day });
                p.count = p.count.wrapping_add(1);
                p.last_day = c.day;
            }
        }
        for text in phrases_of(c) {
            let p = self.phrases.entry(text).or_insert(Counted { count: 0, last_day: c.day });
            p.count = p.count.wrapping_add(1);
            p.last_day = c.day;
        }
        for take in &c.takes {
            let b = self.bars.entry(take.clone()).or_insert(Counted { count: 0, last_day: c.day });
            b.count = b.count.wrapping_add(1);
            b.last_day = c.day;
        }
        befores.values().cloned().collect()
    }

    /// 「连着纠正两次」: a word corrected to, then picked again with no use of the original first between, becomes
    /// the first (see the Kotlin `first`).
    fn first(&mut self, row: &Row, c: &Commit, befores: &mut LinkedMap<BeforeKey, Before>) {
        self.first_anywhere(row, c, befores);
        let key = FirstKey { code: row.code.clone(), prev: row.prev.clone() };
        let old = self.firsts.get(&key).cloned();
        if old.is_none() && !row.corrected() {
            return;
        }
        let mut first = old.as_ref().and_then(|o| o.first.clone());
        let mut set = old.as_ref().map(|o| o.set.clone()).unwrap_or_default();
        if Some(&row.words) == first.as_ref() {
            set = Vec::new();
        } else if set.contains(&row.words) {
            first = Some(row.words.clone());
            set = Vec::new();
        } else if row.own_first() {
            set = vec![row.words.clone()];
        } else if !row.corrected() {
            set = Vec::new();
        } else {
            set.push(row.words.clone());
        }
        let changed = old.as_ref().is_none_or(|o| first != o.first || set != o.set);
        if changed {
            befores.entry_or(BeforeKey::First(key.clone()), || Before::OfFirst {
                code: key.code.clone(),
                prev: key.prev.clone(),
                value: old.clone(),
            });
        }
        let last_by = if changed { c.seq } else { old.unwrap().last_by };
        self.firsts.insert(key, First { first, set, last_day: c.day, last_by });
    }

    // a first after any word stays while picked and goes at the first pick of another over it
    fn first_anywhere(&mut self, row: &Row, c: &Commit, befores: &mut LinkedMap<BeforeKey, Before>) {
        let key = FirstKey { code: row.code.clone(), prev: ANY_PREV.to_vec() };
        let Some(old) = self.firsts.get(&key).filter(|f| f.first.is_some()).cloned() else { return };
        let picked = old.first.as_ref().is_some_and(|w| w.text == row.words.text);
        if picked {
            self.firsts.insert(key, First { last_day: c.day, ..old });
        } else if row.corrected() {
            befores.entry_or(BeforeKey::First(key.clone()), || Before::OfFirst {
                code: key.code.clone(),
                prev: key.prev.clone(),
                value: Some(old.clone()),
            });
            self.firsts.insert(key, First { first: None, set: Vec::new(), last_day: old.last_day, last_by: c.seq });
        }
    }

    /// Whether anything was learned under a code of [kind].
    pub fn learned_under(&self, kind: &[u16]) -> bool {
        self.stats_by_code.keys().chain(self.firsts.keys().map(|k| &k.code)).any(|c| c.kind == kind)
    }

    /// Whether [move_firsts](Self::move_firsts) has any of [tables] to move yet.
    pub fn has_old_firsts(&self, tables: &[Text]) -> bool {
        !self.firsts_moved && self.firsts.keys().any(|k| k.prev.is_empty() && tables.contains(&k.code.kind))
    }

    // a table first learned with no word before is the code's first after any word where [kept] keeps it, else gone
    pub fn move_firsts(&mut self, tables: &[Text], kept: &[(Text, i32)]) {
        self.firsts_moved = true;
        let old: Vec<FirstKey> =
            self.firsts.keys().filter(|k| k.prev.is_empty() && tables.contains(&k.code.kind)).cloned().collect();
        for key in old {
            let Some(f) = self.firsts.remove(&key) else { continue };
            let keeps = kept.iter().any(|(kind, from)| *kind == key.code.kind && key.code.keys.len() as i32 >= *from);
            if let Some(first) = f.first.filter(|_| keeps) {
                let any = FirstKey { code: key.code, prev: ANY_PREV.to_vec() };
                self.firsts
                    .insert(any, First { first: Some(first), set: Vec::new(), last_day: f.last_day, last_by: 0 });
            }
        }
    }

    /// Text in no dictionary (2 to 4 Han) or imported, committed twice within [WINDOW] typing days, becomes the user's;
    /// one picked in pieces by strokes ([Row::SPLIT], to [MAX_SPLIT] Han) at once.
    fn form(&mut self, row: &Row, c: &Commit, befores: &mut LinkedMap<BeforeKey, Before>) {
        let text = &row.words.text;
        let split = row.flags & Row::SPLIT != 0
            && row.origin == Row::NONE
            && (2..=MAX_SPLIT).contains(&code_point_count(text))
            && all_han(text);
        if !(split || formable(row)) || row.words.reading.is_empty() || self.mine.contains_key(text) {
            return;
        }
        let was = self.pending.get(text).cloned();
        if split || was.as_ref().is_some_and(|w| c.day.wrapping_sub(w.first_day) < WINDOW) {
            befores.entry_or(BeforeKey::Mine(text.clone()), || Before::OfMine { text: text.clone(), value: None });
            let how = if row.origin == Row::IMPORTED { Mine::FORMED_FROM_IMPORT } else { Mine::FORMED };
            let mine = Mine {
                reading: row.words.reading.clone(),
                how,
                since: c.day,
                since_seq: c.seq,
                last_used_day: c.day,
                last_used_local_day: c.local_day,
                last_by: c.seq,
            };
            self.set_mine(text, mine);
        } else {
            befores.entry_or(BeforeKey::Pending(text.clone()), || Before::OfPending { text: text.clone(), value: was });
            self.pending
                .insert(text.clone(), Pending { reading: row.words.reading.clone(), first_day: c.day, last_by: c.seq });
        }
    }

    /// [row]'s words the decoder counts: its text as one word if [c] read it as the user's word (or made it so).
    pub fn counted_words_of(&self, row: &Row, c: &Commit) -> Vec<Word> {
        let is_word =
            self.mine.get(&row.words.text).is_some_and(|m| m.reading == row.words.reading && m.since_seq <= c.seq);
        counted_words(row, is_word)
    }

    fn set_mine(&mut self, text: &[u16], value: Mine) {
        let reading = value.reading.clone();
        let was = self.mine.insert(text.to_vec(), value);
        self.note_put_in(text);
        if was.as_ref().is_none_or(|w| w.reading != reading) {
            if let Some(w) = was {
                self.note_removed(text, &w.reading);
            }
            if self.changes.removed.get(&text.to_vec()) == Some(&reading) {
                self.changes.removed.remove(&text.to_vec());
            } else {
                self.changes.formed.insert(text.to_vec(), reading);
            }
        }
    }

    fn drop_mine(&mut self, text: &[u16]) {
        if let Some(m) = self.mine.remove(text) {
            self.note_removed(text, &m.reading);
        }
    }

    fn note_imports(&mut self, changed: bool) {
        if changed {
            self.changes.imports = true;
        }
    }

    fn note_removed(&mut self, text: &[u16], reading: &[u16]) {
        let key = text.to_vec();
        if self.changes.formed.get(&key).map(Vec::as_slice) == Some(reading) {
            self.changes.formed.remove(&key);
        } else {
            self.changes.removed.insert(key, reading.to_vec());
        }
    }

    fn put_stat(&mut self, key: StatKey, stat: Stat) {
        // one key for the map and its three indexes: codes and texts are most of the record's memory
        let key = Arc::new(key);
        if self.stat_map.insert(key.clone(), stat).is_some() {
            return;
        }
        self.stats_by_code.entry(key.code.clone()).or_default().push(key.clone());
        let Some(spelled) = spelled_key(&key) else { return };
        self.stats_by_word.entry((key.text.clone(), key.reading.clone())).or_default().push(key.clone());
        self.spelled_by_first.entry(spelled).or_default().push(key);
    }

    fn remove_stat(&mut self, key: &StatKey) {
        let Some((key, _)) = self.stat_map.remove_entry(key) else { return };
        let key = &key;
        drop_from(&mut self.stats_by_code, &key.code, key);
        let Some(spelled) = spelled_key(key) else { return };
        drop_from(&mut self.stats_by_word, &(key.text.clone(), key.reading.clone()), key);
        drop_from(&mut self.spelled_by_first, &spelled, key);
    }

    fn remove_stats_if(&mut self, drop: impl Fn(&StatKey, &Stat) -> bool) {
        let gone: Vec<Arc<StatKey>> =
            self.stat_map.iter().filter(|(k, s)| drop(k, s)).map(|(k, _)| k.clone()).collect();
        for k in &gone {
            self.remove_stat(k);
        }
    }

    fn run_typed(&mut self, word: &[u16], day: i32, seq: i64) {
        self.runs.entry(word.to_vec()).or_default().add(day, 1);
        self.run_by.entry(word.to_vec()).or_default().push((seq, day));
        self.note_put_in(word);
    }

    // the words commit [seq] ended go with it
    fn run_undone(&mut self, seq: i64) {
        let LearnState { runs, run_by, .. } = self;
        run_by.retain(|text, by| {
            while let Some(i) = by.iter().position(|&(s, _)| s == seq) {
                let (_, day) = by.remove(i);
                if let Some(uses) = runs.get_mut(text) {
                    uses.add(day, -1);
                    if uses.is_empty() {
                        runs.remove(text);
                    }
                }
            }
            !by.is_empty()
        });
    }

    fn put_in_row(&mut self, text: &Text, last: i64) {
        if last > self.put_in.get(text).copied().unwrap_or(0) {
            self.put_in.insert(text.clone(), last);
        }
    }

    /// The commit [text] was last put in whole or typed in a run by, 0 not known: orders those of one day.
    pub fn last_put_in(&self, text: &[u16]) -> i64 {
        let run = self.run_by.get(text).and_then(|by| by.last()).map(|(seq, _)| seq);
        run.max(self.put_in.get(text)).copied().unwrap_or(0)
    }

    fn undo(&mut self, undone_seq: i64, undone: &LearnRecord, befores: &[Before]) {
        self.changes.recount = true;
        match undone {
            LearnRecord::Commit(c) => {
                self.changes.undone.push(c.clone());
                self.run_undone(undone_seq);
                self.uncount(c)
            }
            LearnRecord::EnCommit(c) => {
                // a word left with no use and no flag goes, as a taken-back EN_ADD leaves it
                if let Some(w) = self.en_words.get_mut(&c.word) {
                    w.uses.add(c.day, -1);
                    if w.flags == 0 && w.uses.is_empty() {
                        self.en_words.remove(&c.word);
                    }
                }
                if !c.prev.is_empty() {
                    let key = (c.prev.clone(), c.word.clone());
                    if let Some(p) = self.en_pairs.get_mut(&key) {
                        p.count = p.count.wrapping_sub(1);
                        if p.count <= 0 {
                            self.en_pairs.remove(&key);
                        }
                    }
                }
            }
            _ => {}
        }
        for b in befores {
            self.restore(b, undone_seq);
        }
        let back: Vec<(Code, Words)> =
            self.lifted_by.iter().filter(|(_, seq)| *seq == undone_seq).map(|(k, _)| k.clone()).collect();
        for (code, words) in back {
            self.demote(&code, words, true);
        }
    }

    fn unuse(&mut self, w: &Word, day: i32) {
        let Some(readings) = self.word_uses.get_mut(&w.text) else { return };
        if let Some(uses) = readings.get_mut(&w.reading) {
            uses.add(day, -1);
            if uses.is_empty() {
                readings.remove(&w.reading);
            }
        }
        if readings.is_empty() {
            self.word_uses.remove(&w.text);
        }
    }

    fn uncount(&mut self, c: &Commit) {
        for row in &c.rows {
            let key =
                StatKey { code: row.code.clone(), text: row.words.text.clone(), reading: row.words.reading.clone() };
            if !keyed(row) {
                continue;
            }
            let Some(stat) = self.stat_map.get_mut(&key) else { continue };
            stat.uses.add(c.day, -1);
            if row.corrected() {
                stat.corrections.add(c.day, -1);
            }
            if stat.uses.is_empty() && stat.corrections.is_empty() && stat.older == 0 {
                self.remove_stat(&key);
            }
        }
        for row in &c.rows {
            if !row.whole() {
                continue;
            }
            for w in self.counted_words_of(row, c) {
                self.unuse(&w, c.day);
            }
            for key in pairs_of(row) {
                if let Some(p) = self.pairs.get_mut(&key) {
                    p.count = p.count.wrapping_sub(1);
                    if p.count <= 0 {
                        self.pairs.remove(&key);
                    }
                }
            }
        }
        for text in phrases_of(c) {
            if let Some(p) = self.phrases.get_mut(&text) {
                p.count = p.count.wrapping_sub(1);
                if p.count <= 0 {
                    self.phrases.remove(&text);
                }
            }
        }
        for take in &c.takes {
            if let Some(b) = self.bars.get_mut(take) {
                b.count = b.count.wrapping_sub(1);
                if b.count <= 0 {
                    self.bars.remove(take);
                }
            }
        }
    }

    fn restore(&mut self, b: &Before, seq: i64) {
        match b {
            Before::OfFirst { code, prev, value } => {
                let key = FirstKey { code: code.clone(), prev: prev.clone() };
                if self.firsts.get(&key).map(|f| f.last_by) != Some(seq) {
                    return;
                }
                match value {
                    None => self.firsts.remove(&key),
                    Some(v) => self.firsts.insert(key, v.clone()),
                };
            }
            Before::OfPending { text, value } => {
                if self.pending.get(text).map(|p| p.last_by) != Some(seq) {
                    return;
                }
                match value {
                    None => self.pending.remove(text),
                    Some(v) => self.pending.insert(text.clone(), v.clone()),
                };
            }
            Before::OfMine { text, value } => {
                if self.mine.get(text).map(|m| m.last_by) != Some(seq) {
                    return;
                }
                match value {
                    None => self.drop_mine(text),
                    Some(v) => self.set_mine(text, v.clone()),
                }
            }
        }
    }

    /// Forgets [text] under every code and after every word, and its pieces' habits of following each other in it;
    /// no undo restores its firsts.
    fn forget(&mut self, text: &[u16]) {
        self.changes.all_anew();
        self.changes.forgotten.push(text.to_vec());
        self.remove_stats_if(|k, _| k.text == text);
        self.word_uses.remove(text);
        self.runs.remove(text);
        self.run_by.remove(text);
        self.put_in.remove(text);
        self.firsts.retain(|key, _| key.prev != text);
        let less: Vec<_> = self
            .firsts
            .iter()
            .filter_map(|(key, f)| Some((key.clone(), first_without(f, &|w| w == text || within(text, &key.prev, w))?)))
            .collect();
        less.into_iter().for_each(|(key, f)| drop(self.firsts.insert(key, f)));
        self.pending.remove(text);
        self.drop_mine(text);
        self.pairs.retain(|k, _| k.prev != text && k.next != text && !within(text, &k.prev, &k.next));
        let changed = self.imports.forget(text);
        self.note_imports(changed);
    }

    /// [gone], forgotten, as they were before it by the [rows] it [takes](Gone::takes); what was learned since stays.
    pub fn remember(&mut self, gone: &Gone, rows: &[LearnRecord]) {
        use LearnRecord::*;
        self.buried.retain(|t| !gone.words.contains(t));
        for r in rows.iter().filter(|r| gone.takes(r)) {
            let since = match r {
                StatRow { code, words: w, .. } => {
                    let key = StatKey { code: code.clone(), text: w.text.clone(), reading: w.reading.clone() };
                    self.stat_map.contains_key(&key)
                }
                FirstRow { code, prev, value } => {
                    let now = self.firsts.get(&FirstKey { code: code.clone(), prev: prev.clone() });
                    let left = first_without(value, &|w| gone.after(prev, w));
                    now.is_some_and(|f| gone.words.contains(prev) || Some(f) != left.as_ref())
                }
                PendingRow { text, .. } => self.pending.contains_key(text),
                MineRow { text, .. } => self.mine.contains_key(text),
                PairRow { prev, next, next_reading, .. } => {
                    let key = PairKey { prev: prev.clone(), next: next.clone(), next_reading: next_reading.clone() };
                    self.pairs.contains_key(&key)
                }
                WordUseRow { text, reading, .. } => self.word_uses.get(text).is_some_and(|u| u.contains_key(reading)),
                RunRow { text, .. } => self.runs.contains_key(text),
                TableWordRow { im, code, text, .. } => {
                    self.table_words.contains_key(&(im.clone(), code.clone(), text.clone()))
                }
                PinRow { code, .. } => self.pins.contains_key(code),
                _ => false,
            };
            if !since {
                self.row(r);
            }
        }
    }

    /// [remember](Self::remember) for English [words].
    pub fn remember_english(&mut self, words: &HashSet<Text>, rows: &[LearnRecord]) {
        use LearnRecord::*;
        for r in rows {
            let gone = match r {
                EnWordRow { word, .. } => words.contains(word),
                EnPairRow { prev, word, .. } => {
                    // a pair with a word forgotten since would bring that one back
                    (words.contains(word) || words.contains(prev) && self.en_words.contains_key(word))
                        && !self.en_pairs.contains_key(&(prev.clone(), word.clone()))
                }
                PinRow { code, text, .. } => words.contains(text) && !self.pins.contains_key(code),
                _ => false,
            };
            if gone {
                self.row(r);
            }
        }
    }

    fn absorb(&mut self, minute: i32, added: &[LearnRecord], removed: &[LearnRecord]) {
        use LearnRecord::*;
        self.changes.all_anew();
        for r in removed {
            match r {
                MineRow { text, .. } => self.forget(text),
                TableWordRow { im, code, text, .. } => {
                    if self.table_words.remove(&(im.clone(), code.clone(), text.clone())).is_some() {
                        self.table_words_version += 1;
                    }
                }
                EnWordRow { word, .. } => {
                    self.apply(&EnForget { minute, word: word.clone() });
                }
                _ => {}
            }
        }
        for r in added {
            match r {
                MineRow { text, value } => {
                    if !self.mine.contains_key(text) {
                        self.set_mine(text, value.clone());
                    }
                    // its sequence taken: no later commit shares it
                    self.next_seq = self.next_seq.max(value.since_seq.wrapping_add(1));
                }
                WordUseRow { text, reading, uses, .. } => {
                    let readings = self.word_uses.entry(text.clone()).or_default();
                    readings.entry(reading.clone()).or_insert_with(|| uses.clone());
                }
                TableWordRow { im, code, text, since } => {
                    let key = (im.clone(), code.clone(), text.clone());
                    if !self.table_words.contains_key(&key) {
                        self.table_words.insert(key, *since);
                        self.table_words_version += 1;
                    }
                }
                EnWordRow { word, flags, .. } => {
                    let w = self
                        .en_words
                        .entry(word.clone())
                        .or_insert_with(|| EnWord { flags: 0, uses: DayCounts::new() });
                    w.flags |= flags;
                }
                _ => {}
            }
        }
    }

    fn table_block(&mut self, im: &[u16], code: &[u16], text: &[u16], on: bool) {
        let key = (im.to_vec(), code.to_vec());
        self.table_blocks_version += 1;
        if on {
            self.table_blocks.entry(key).or_default().insert(text.to_vec());
        } else {
            let Some(texts) = self.table_blocks.get_mut(&key) else { return };
            texts.remove(text);
            if texts.is_empty() {
                self.table_blocks.remove(&key);
            }
        }
    }

    // a table's 忘掉学到的: the text's uses and firsts under one code, nothing of it elsewhere
    fn forget_under(&mut self, code: &Code, text: &[u16]) {
        self.remove_stats_if(|k, _| &k.code == code && k.text == text);
        let keys: Vec<FirstKey> = self.firsts.keys().filter(|k| &k.code == code).cloned().collect();
        for key in keys {
            let f = self.firsts.get(&key).unwrap();
            let first = f.first.clone().filter(|w| w.text != text);
            let set: Vec<Words> = f.set.iter().filter(|w| w.text != text).cloned().collect();
            if first != f.first || set.len() != f.set.len() {
                let last_day = f.last_day;
                self.firsts.insert(key, First { first, set, last_day, last_by: FORGOTTEN });
            }
        }
    }

    fn table_order_reset(&mut self, im: &[u16]) {
        let kind = kinds::table(im);
        self.remove_stats_if(|k, _| k.code.kind == kind);
        self.firsts.retain(|k, _| k.code.kind != kind);
    }

    fn en_commit(&mut self, c: &EnCommit) {
        self.advance(c.day);
        self.local_day = c.local_day;
        self.next_seq = self.next_seq.max(c.seq.wrapping_add(1));
        self.dates.entry(c.day).or_insert(c.local_day);
        let w = self.en_words.entry(c.word.clone()).or_insert_with(|| EnWord { flags: 0, uses: DayCounts::new() });
        w.uses.add(c.day, 1);
        if c.how == EnCommit::REVERTED {
            w.flags |= en_word::NEVER_CORRECT;
        }
        if !c.prev.is_empty() {
            let p =
                self.en_pairs.entry((c.prev.clone(), c.word.clone())).or_insert(Counted { count: 0, last_day: c.day });
            p.count = p.count.wrapping_add(1);
            p.last_day = c.day;
        }
    }

    fn en_correct(&mut self, word: &[u16]) {
        let Some(w) = self.en_words.get_mut(word) else { return };
        w.flags &= !(en_word::NEVER_CORRECT | en_word::ADDED);
        if w.flags == 0 && w.uses.is_empty() {
            self.en_words.remove(word);
        }
    }

    fn en_add(&mut self, word: &[u16], on: bool) {
        let w = self.en_words.entry(word.to_vec()).or_insert_with(|| EnWord { flags: 0, uses: DayCounts::new() });
        w.flags = if on { w.flags | en_word::ADDED } else { w.flags & !en_word::ADDED };
        if w.flags == 0 && w.uses.is_empty() {
            self.en_words.remove(word);
        }
    }

    /// [each_row](Self::each_row)'s rows.
    pub fn snapshot(&self, cut: i32) -> Vec<LearnRecord> {
        let mut out = Vec::new();
        self.each_row(cut, &mut |r| out.push(r));
        out
    }

    /// The state as snapshot rows cut at [cut], each kind in canonical order but the tables' saved phrases (save
    /// order), then [kept], then the cut; each handed to [row] as made, as 100 000 imported words' rows at once were
    /// 30 MB.
    pub fn each_row(&self, cut: i32, row: &mut dyn FnMut(LearnRecord)) {
        use LearnRecord::*;
        row(Head(super::record::Head {
            cut,
            last_minute: self.last_minute,
            day: self.day,
            local_day: self.local_day,
            next_seq: self.next_seq,
            converted_day: -1,
            restored_minute: self.restored_minute,
            converted_tables: Text::new(),
        }));
        for (k, s) in sorted(&self.stat_map) {
            row(StatRow {
                code: k.code.clone(),
                words: s.words.clone(),
                uses: s.uses.clone(),
                corrections: s.corrections.clone(),
                older: s.older,
                first_seq: s.first_seq,
            });
        }
        for (k, f) in sorted(self.firsts.iter()) {
            row(FirstRow { code: k.code.clone(), prev: k.prev.clone(), value: f.clone() });
        }
        if self.firsts_moved {
            row(FirstsMovedRow);
        }
        for (t, p) in sorted(&self.pending) {
            row(PendingRow { text: t.clone(), value: p.clone() });
        }
        for (t, m) in sorted(&self.mine) {
            row(MineRow { text: t.clone(), value: m.clone() });
        }
        for (k, c) in sorted(&self.pairs) {
            row(PairRow {
                prev: k.prev.clone(),
                next: k.next.clone(),
                next_reading: k.next_reading.clone(),
                count: c.count,
                last_day: c.last_day,
            });
        }
        for (t, c) in sorted(&self.phrases) {
            row(PhraseRow { text: t.clone(), count: c.count, last_day: c.last_day });
        }
        for (code, w) in sorted(self.pins.iter()) {
            row(PinRow { code: code.clone(), text: w.text.clone(), reading: w.reading.clone() });
        }
        for (code, set) in sorted(&self.demoted) {
            let mut set: Vec<&Words> = set.iter().collect();
            set.sort_by(|a, b| a.text.cmp(&b.text).then_with(|| a.reading.cmp(&b.reading)));
            for w in set {
                row(DemoteRow { code: code.clone(), text: w.text.clone(), reading: w.reading.clone() });
            }
        }
        for (t, c) in sorted(&self.bars) {
            row(BarRow { take: t.clone(), count: c.count, last_day: c.last_day });
        }
        for (word, w) in sorted(&self.en_words) {
            row(EnWordRow { word: word.clone(), flags: w.flags, uses: w.uses.clone() });
        }
        for (k, c) in sorted(&self.en_pairs) {
            row(EnPairRow { prev: k.0.clone(), word: k.1.clone(), count: c.count, last_day: c.last_day });
        }
        for (k, &since) in self.table_words.iter() {
            row(TableWordRow { im: k.0.clone(), code: k.1.clone(), text: k.2.clone(), since });
        }
        let mut no_predict: Vec<_> = self.no_predict.iter().collect();
        no_predict.sort();
        for (prev, text) in no_predict {
            row(NoPredictRow { prev: prev.clone(), text: text.clone() });
        }
        let mut buried: Vec<_> = self.buried.iter().collect();
        buried.sort();
        for text in buried {
            row(BuriedRow { text: text.clone() });
        }
        for (k, texts) in sorted(&self.table_blocks) {
            let mut texts: Vec<_> = texts.iter().collect();
            texts.sort();
            for text in texts {
                row(TableBlockRow { im: k.0.clone(), code: k.1.clone(), text: text.clone() });
            }
        }
        for (text, readings) in sorted(&self.word_uses) {
            for (reading, uses) in sorted(readings) {
                let last = if reading.is_empty() { self.last_put_in(text) } else { 0 };
                row(WordUseRow { text: text.clone(), reading: reading.clone(), uses: uses.clone(), last });
            }
        }
        for (text, uses) in sorted(&self.runs) {
            row(RunRow { text: text.clone(), uses: uses.clone(), last: self.last_put_in(text) });
        }
        for (&d, &local) in sorted(&self.dates) {
            row(DateRow { day: d, local_day: local });
        }
        self.imports.rows(row);
        self.kept.iter().cloned().for_each(&mut *row);
        row(Cut);
    }
}

fn sorted<'m, K: Ord + 'm, V: 'm>(m: impl IntoIterator<Item = (&'m K, &'m V)>) -> Vec<(&'m K, &'m V)> {
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| a.0.cmp(b.0));
    v
}

fn drop_from<K: std::hash::Hash + Eq>(index: &mut HashMap<K, Vec<Arc<StatKey>>>, at: &K, key: &Arc<StatKey>) {
    let Some(keys) = index.get_mut(at) else { return };
    // the key itself, not one like it: an initial's list has thousands
    keys.retain(|k| !Arc::ptr_eq(k, key));
    if keys.is_empty() {
        index.remove(at);
    }
}

fn spelled_key(key: &StatKey) -> Option<(Text, u16)> {
    let form = SpelledForm::of(&key.code.kind, &key.code.keys, &key.reading)?;
    if form != SpelledForm::Full && form != SpelledForm::Initials {
        return None;
    }
    let kind = kinds::keyboard(&key.code.kind);
    let first = SpelledForm::filed_under(&kind, &key.code.keys, &key.reading)?;
    Some((kind, first))
}

/// Whether [prev] then [next], neither empty, is a stretch of [text]: two of its pieces one after the other.
fn within(text: &[u16], prev: &[u16], next: &[u16]) -> bool {
    let n = prev.len() + next.len();
    !prev.is_empty() && !next.is_empty() && text.windows(n).any(|w| w.starts_with(prev) && w.ends_with(next))
}

// [f] with the [gone] words forgotten; None where it has none of them
fn first_without(f: &First, gone: &dyn Fn(&[u16]) -> bool) -> Option<First> {
    let first = f.first.as_ref().filter(|w| !gone(&w.text)).cloned();
    let set: Vec<Words> = f.set.iter().filter(|w| !gone(&w.text)).cloned().collect();
    let less = first != f.first || set.len() != f.set.len();
    less.then_some(First { first, set, last_day: f.last_day, last_by: FORGOTTEN })
}

/// Words forgotten together.
pub struct Gone {
    words: HashSet<Text>,
    /// Their stretches of two characters or more: [within] of any of them.
    stretches: HashSet<Text>,
}

impl Gone {
    pub fn new(words: HashSet<Text>) -> Self {
        let of = |t: &Text| (2..=t.len()).flat_map(|n| t.windows(n).map(<[u16]>::to_vec)).collect::<Vec<_>>();
        let stretches = words.iter().flat_map(of).collect();
        Gone { words, stretches }
    }

    // a piece picked after the piece before it in a word would rank the deleted word first again
    fn after(&self, prev: &[u16], next: &[u16]) -> bool {
        self.words.contains(next)
            || !prev.is_empty() && !next.is_empty() && self.stretches.contains(&[prev, next].concat())
    }

    /// Whether forgetting them takes [row], or some of it.
    pub fn takes(&self, row: &LearnRecord) -> bool {
        use LearnRecord::*;
        match row {
            StatRow { words, .. } => self.words.contains(&words.text),
            PendingRow { text, .. }
            | MineRow { text, .. }
            | WordUseRow { text, .. }
            | RunRow { text, .. }
            | TableWordRow { text, .. }
            | ImportedRow { text, .. }
            | PinRow { text, .. }
            | BuriedRow { text } => self.words.contains(text),
            PairRow { prev, next, .. } => self.words.contains(prev) || self.after(prev, next),
            FirstRow { prev, value, .. } => {
                self.words.contains(prev) || first_without(value, &|w| self.after(prev, w)).is_some()
            }
            _ => false,
        }
    }
}

// a table's or handwriting's whole commit, under no keys: its words' uses and pairs only, for 联想
fn keyed(row: &Row) -> bool {
    !row.code.keys.is_empty() || !kinds::by_text(&row.code.kind)
}

// the pairs a commit's words make, after the word before them
pub(crate) fn pairs_of(row: &Row) -> Vec<PairKey> {
    let mut out = Vec::new();
    let mut prev = row.prev.clone();
    for w in heard(row) {
        if !prev.is_empty() {
            out.push(PairKey { prev: prev.clone(), next: w.text.clone(), next_reading: w.reading.clone() });
        }
        prev = w.text;
    }
    out
}

/// Whole phrases [c] used: its whole rows' texts and the phrase a 联想 pick continued with.
pub(crate) fn phrases_of(c: &Commit) -> Vec<Text> {
    let mut out = Vec::new();
    for row in &c.rows {
        if !row.whole() || row.flags & Row::RETYPED != 0 || kinds::is(&row.code.kind, kinds::PREDICTION) {
            continue;
        }
        if phrases::learnable(&row.words.text) {
            out.push(row.words.text.clone());
        }
    }
    if phrases::learnable(&c.continued) {
        out.push(c.continued.clone());
    }
    out
}

/// [row]'s words as they count (`heard`): a table's, handwriting's or 联想's by text alone.
pub fn heard(row: &Row) -> Vec<Word> {
    if kinds::by_text(&row.code.kind) {
        row.words
            .list
            .iter()
            .map(|w| if w.reading.is_empty() { w.clone() } else { Word::new(w.text.clone(), Text::new()) })
            .collect()
    } else {
        row.words.list.clone()
    }
}

/// Whether [row]'s text can form a user word: in no dictionary and 2 to 4 Han characters, or imported.
pub fn formable(row: &Row) -> bool {
    let text = &row.words.text;
    row.origin == Row::IMPORTED
        || (row.origin == Row::NONE && (2..=MAX_FORMED).contains(&code_point_count(text)) && all_han(text))
}

/// A whole row's words the decoder counts (`countedWords`), once per occurrence.
pub fn counted_words(row: &Row, is_word: bool) -> Vec<Word> {
    let list = heard(row);
    let one = (row.corrected() && formable(row)) || is_word;
    if one && list.len() > 1 && list.iter().all(|w| !w.reading.is_empty()) {
        return vec![Word::new(row.words.text.clone(), row.words.reading.clone())];
    }
    let by_text = kinds::by_text(&row.code.kind);
    list.into_iter().filter(|w| !w.text.is_empty() && (!w.reading.is_empty() || by_text)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learn::record::{Commit, words};
    use crate::text::u16s;

    fn code() -> Code {
        Code::new(u16s("qp"), u16s("shi"))
    }

    #[test]
    fn the_stats_indexes_are_the_rows_in_the_order_they_came() {
        let (mut state, mut rows) = (LearnState::new(), Vec::<StatKey>::new());
        let mut seed = 7u64;
        let mut any = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for _ in 0..3000 {
            let kind = ["qp", "sp:ZIRANMA", "t9", "wbx"][any(4)];
            let keys = ["shi", "s", "ta", "sh", "t"][any(5)];
            let (text, reading) = [("是", "shi"), ("时", "shi"), ("他", "ta"), ("是", "")][any(4)];
            let key = StatKey { code: Code::new(u16s(kind), u16s(keys)), text: u16s(text), reading: u16s(reading) };
            if any(5) < 3 {
                let stat = Stat {
                    words: words(text, reading),
                    uses: DayCounts::default(),
                    corrections: DayCounts::default(),
                    older: 0,
                    first_seq: 0,
                };
                state.put_stat(key.clone(), stat);
                if !rows.contains(&key) {
                    rows.push(key);
                }
            } else {
                state.remove_stat(&key);
                rows.retain(|k| *k != key);
            }
            let like = |of: &dyn Fn(&StatKey) -> bool| rows.iter().filter(|k| of(k)).collect::<Vec<_>>();
            let at = |found: Vec<(&StatKey, &Stat)>| found.into_iter().map(|(k, _)| k.clone()).collect::<Vec<_>>();
            assert_eq!(state.stats().len(), rows.len());
            for k in &rows {
                assert_eq!(at(state.stats_of(&k.code)).iter().collect::<Vec<_>>(), like(&|o| o.code == k.code));
                let Some((kind, first)) = spelled_key(k) else { continue };
                let word = like(&|o| (&o.text, &o.reading) == (&k.text, &k.reading) && spelled_key(o).is_some());
                assert_eq!(at(state.stats_of_word(&k.text, &k.reading)).iter().collect::<Vec<_>>(), word);
                let from = like(&|o| spelled_key(o) == Some((kind.clone(), first)));
                assert_eq!(at(state.spelled_from(&kind, first)).iter().collect::<Vec<_>>(), from);
            }
        }
        rows.iter().for_each(|k| state.remove_stat(k));
        let left = (state.stats_by_code.len(), state.stats_by_word.len(), state.spelled_by_first.len());
        assert_eq!(left, (0, 0, 0));
    }

    fn demote(on: bool) -> LearnRecord {
        LearnRecord::Demote { minute: 1, day: 1, code: code(), text: u16s("是"), reading: u16s("shi"), on }
    }

    fn pick(seq: i64) -> LearnRecord {
        let row = Row {
            flags: Row::PICK,
            code: code(),
            prev: Text::new(),
            words: words("是", "shi"),
            how: Row::HOW_PICKED,
            origin: Row::DICTIONARY,
            shown: u16s("是"),
        };
        LearnRecord::Commit(Commit {
            seq,
            minute: 2,
            day: 1,
            local_day: 20000,
            flags: 0,
            rows: vec![row],
            takes: vec![],
            continued: Text::new(),
        })
    }

    fn table_pick(seq: i64, day: i32, text: &str, corrected: bool) -> LearnRecord {
        let row = Row {
            flags: Row::PICK | if corrected { Row::CORRECTED } else { 0 },
            code: Code::new(u16s("tb:wbx"), u16s("fcu")),
            prev: u16s("要"),
            words: words(text, ""),
            how: Row::HOW_PICKED,
            origin: Row::DICTIONARY,
            shown: u16s(text),
        };
        LearnRecord::Commit(Commit {
            seq,
            minute: day * 1440,
            day,
            local_day: 20000 + day,
            flags: 0,
            rows: vec![row],
            takes: vec![],
            continued: Text::new(),
        })
    }

    // the record of 0.8.0, which took a word deleted back; this version writes no such commit
    #[test]
    fn a_word_deleted_and_put_in_twice_by_an_older_version_is_still_the_users() {
        let mut s = LearnState::new();
        s.apply(&LearnRecord::Forget { minute: 1, day: 1, text: u16s("甜王"), older: false, buries: true });
        for seq in 1..=2 {
            let row = Row {
                flags: Row::PICK | Row::WHOLE,
                code: Code::new(u16s("qp"), u16s("tianwang")),
                prev: Text::new(),
                words: words("甜王", "tian wang"),
                how: Row::HOW_PICKED,
                origin: Row::NONE,
                shown: Text::new(),
            };
            s.apply(&LearnRecord::Commit(Commit {
                seq,
                minute: 2,
                day: 1,
                local_day: 20000,
                flags: 0,
                rows: vec![row],
                takes: vec![],
                continued: Text::new(),
            }));
        }
        assert!(s.mine.contains_key(&u16s("甜王")));
    }

    #[test]
    fn a_word_typed_split_is_the_users_at_once_up_to_twelve_characters_and_only_split() {
        let made = |text: &str, flags: i32| {
            let n = text.chars().count();
            let row = Row {
                flags,
                code: Code::new(u16s("tb:stroke"), Text::new()),
                prev: Text::new(),
                words: words(text, &vec!["ren"; n].join("'")),
                how: Row::HOW_PICKED,
                origin: Row::NONE,
                shown: Text::new(),
            };
            let c = Commit {
                seq: 1,
                minute: 2,
                day: 1,
                local_day: 20000,
                flags: 0,
                rows: vec![row],
                takes: vec![],
                continued: Text::new(),
            };
            let mut s = LearnState::default();
            s.apply(&LearnRecord::Commit(c));
            s.mine.contains_key(&u16s(text))
        };
        let twelve = "人人人人人人人人人人人人";
        assert_eq!(
            [made(&twelve[3..], Row::WHOLE | Row::SPLIT), made(twelve, Row::WHOLE | Row::SPLIT)],
            [true, true],
            "11 and 12"
        );
        assert!(!made(&format!("{twelve}人"), Row::WHOLE | Row::SPLIT), "13");
        assert!(!made("人乭", Row::WHOLE), "not split: twice, as ever");
    }

    fn first_of(s: &LearnState, kind: &str, keys: &str, prev: &[u16]) -> Option<String> {
        let key = FirstKey { code: Code::new(u16s(kind), u16s(keys)), prev: prev.to_vec() };
        s.firsts.get(&key).and_then(|f| f.first.as_ref()).map(|w| String::from_utf16_lossy(&w.text))
    }

    fn moved() -> LearnState {
        let mut s = LearnState::new();
        let first = |w: &str| First { first: Some(words(w, "")), set: Vec::new(), last_day: 1, last_by: 3 };
        for (kind, keys, prev, w) in [
            ("tb:wbx", "fcu", "", "云"),
            ("tb:wbx", "b", "", "子"),
            ("tb:wbx", "fcu", "白", "去"),
            ("tb:cj", "abc", "", "日"),
            ("tb:bh", "1", "", "一"),
        ] {
            s.firsts.insert(FirstKey { code: Code::new(u16s(kind), u16s(keys)), prev: u16s(prev) }, first(w));
        }
        let tables = vec![u16s("tb:wbx"), u16s("tb:cj")];
        s.apply(&LearnRecord::FirstsMoved { minute: 2, tables, kept: vec![(u16s("tb:wbx"), 3)] });
        s
    }

    #[test]
    fn words_typed_apart_by_strokes_are_no_words_of_the_users_and_go_with_their_commit_or_unused() {
        let typed = |seq| LearnRecord::RunTyped { seq, minute: 1, day: 1, words: vec![u16s("甜王"), u16s("李四")] };
        let undo = |seq| LearnRecord::Undo {
            undone_seq: seq,
            minute: 1,
            day: 1,
            local_day: 20001,
            undone: Box::new(table_pick(seq, 1, "王", false)),
            befores: vec![],
        };
        let mut s = LearnState::new();
        let (first, second) = (s.next_seq, s.next_seq + 1);
        for seq in [first, second] {
            s.apply(&table_pick(seq, 1, "王", false));
            s.apply(&typed(seq));
        }
        let uses = |s: &LearnState, t: &str| s.runs.get(&u16s(t)).map_or(0, |u| u.sum_from(1));
        assert_eq!((uses(&s, "甜王"), s.last_put_in(&u16s("甜王"))), (2, second));
        assert!(s.mine.is_empty() && !s.word_uses.contains_key(&u16s("甜王")));
        let mut again = LearnState::new();
        s.snapshot(0).iter().for_each(|r| _ = again.apply(r));
        assert_eq!((again.snapshot(0), uses(&again, "李四")), (s.snapshot(0), 2));
        s.apply(&undo(second));
        assert_eq!(uses(&s, "甜王"), 1);
        s.apply(&LearnRecord::Forget { minute: 1, day: 1, text: u16s("甜王"), older: false, buries: true });
        assert_eq!((uses(&s, "甜王"), uses(&s, "李四")), (0, 1));
        s.apply(&undo(first));
        assert!(s.runs.is_empty());
        again.sweep_to(WINDOW);
        assert_eq!(uses(&again, "甜王"), 2);
        again.sweep_to(WINDOW + 1);
        assert!(again.runs.is_empty());

        // its commit of the day before, as about midnight
        let mut s = LearnState::new();
        let seq = s.next_seq;
        s.apply(&table_pick(seq, 1, "王", false));
        s.apply(&LearnRecord::RunTyped { seq, minute: 1, day: 2, words: vec![u16s("甜王")] });
        s.apply(&undo(seq));
        assert!(s.runs.is_empty());
    }

    #[test]
    fn the_old_firsts_of_the_tables_move_where_kept_and_go_elsewhere_once() {
        let s = moved();
        assert_eq!(first_of(&s, "tb:wbx", "fcu", &ANY_PREV), Some("云".into()));
        let gone = [("tb:wbx", "fcu", ""), ("tb:wbx", "b", ""), ("tb:wbx", "b", "\u{FFFF}"), ("tb:cj", "abc", "")];
        for (kind, keys, prev) in gone {
            assert_eq!(first_of(&s, kind, keys, &u16s(prev)), None, "{kind} {keys}");
        }
        assert_eq!(first_of(&s, "tb:wbx", "fcu", &u16s("白")), Some("去".into()));
        assert_eq!(first_of(&s, "tb:bh", "1", &[]), Some("一".into()), "not a table's");
        // the snapshot keeps them, and that they moved
        let mut again = LearnState::new();
        for r in s.snapshot(s.cut) {
            again.apply(&r);
        }
        assert!(again.firsts_moved);
        assert_eq!(first_of(&again, "tb:wbx", "fcu", &ANY_PREV), Some("云".into()));
    }

    #[test]
    fn a_first_anywhere_stays_while_picked_and_goes_at_a_pick_over_it_till_undone() {
        let mut s = moved();
        s.apply(&table_pick(7, 20, "云", false));
        // a first after the word before shown over it: no correction of it
        s.apply(&table_pick(8, 20, "去", false));
        assert_eq!(first_of(&s, "tb:wbx", "fcu", &ANY_PREV), Some("云".into()));
        let commit = table_pick(9, 20, "去", true);
        let befores = s.apply(&commit);
        assert_eq!(first_of(&s, "tb:wbx", "fcu", &ANY_PREV), None);
        s.apply(&LearnRecord::Undo {
            undone_seq: 9,
            minute: 1,
            day: 20,
            local_day: 20020,
            undone: Box::new(commit),
            befores,
        });
        assert_eq!(first_of(&s, "tb:wbx", "fcu", &ANY_PREV), Some("云".into()));
        // its last pick on day 20: gone 30 typing days on
        s.sweep_to(49);
        assert_eq!(first_of(&s, "tb:wbx", "fcu", &ANY_PREV), Some("云".into()));
        s.sweep_to(50);
        assert_eq!(first_of(&s, "tb:wbx", "fcu", &ANY_PREV), None);
    }

    #[test]
    fn a_pick_lifts_a_demotion_and_its_undo_puts_it_back() {
        let mut s = LearnState::new();
        s.apply(&demote(true));
        assert_eq!(s.demoted.get(&code()).map(Vec::len), Some(1));
        let commit = pick(7);
        let befores = s.apply(&commit);
        assert!(!s.demoted.contains_key(&code()));
        s.apply(&LearnRecord::Undo {
            undone_seq: 7,
            minute: 3,
            day: 1,
            local_day: 20000,
            undone: Box::new(commit),
            befores,
        });
        assert_eq!(s.demoted.get(&code()).map(Vec::len), Some(1));
        s.apply(&demote(false));
        assert!(s.demoted.is_empty() && s.is_empty());
    }

    // `LearnStateForgetTest.aForgottenWordTakesItsPiecesFollowingEachOther`: deleted 莫猴 no longer comes first from 莫
    // then 猴 picked apart, while each piece's own habits stay
    #[test]
    fn a_forgotten_word_takes_its_pieces_following_each_other() {
        let mut s = LearnState::new();
        let pair = |p: &str, n: &str| PairKey { prev: u16s(p), next: u16s(n), next_reading: Text::new() };
        for (p, n) in [("莫", "猴"), ("我", "莫"), ("莫", "后"), ("猴", "子")] {
            s.pairs.insert(pair(p, n), Counted { count: 3, last_day: 1 });
        }
        let hou = Code::new(u16s("qp"), u16s("hou"));
        let after = |prev: &str| FirstKey { code: hou.clone(), prev: u16s(prev) };
        let monkey = || Some(words("猴", "hou"));
        s.firsts.insert(after("莫"), First { first: monkey(), set: vec![words("厚", "hou")], last_day: 1, last_by: 5 });
        s.firsts.insert(after("末"), First { first: monkey(), set: Vec::new(), last_day: 1, last_by: 5 });
        s.firsts.insert(after(""), First { first: None, set: vec![words("猴", "hou")], last_day: 1, last_by: 5 });
        s.apply(&LearnRecord::Forget { minute: 2, day: 1, text: u16s("莫猴"), older: false, buries: true });
        let mut left: Vec<(String, String)> =
            s.pairs.keys().map(|k| (String::from_utf16_lossy(&k.prev), String::from_utf16_lossy(&k.next))).collect();
        left.sort();
        let expected = [("我", "莫"), ("猴", "子"), ("莫", "后")].map(|(p, n)| (p.to_string(), n.to_string()));
        assert_eq!(left, expected);
        let f = s.firsts.get(&after("莫")).unwrap();
        assert_eq!((&f.first, &f.set, f.last_by), (&None, &vec![words("厚", "hou")], FORGOTTEN));
        assert_eq!(s.firsts.get(&after("末")).unwrap().first, monkey());
        assert_eq!(s.firsts.get(&after("")).unwrap().set, vec![words("猴", "hou")]);
    }

    // `LearnStateForgetTest.withinIsTwoPiecesOneAfterTheOther`
    #[test]
    fn within_is_two_pieces_one_after_the_other() {
        let w = |t: &str, p: &str, n: &str| within(&u16s(t), &u16s(p), &u16s(n));
        assert!(w("莫猴子", "猴", "子"));
        assert!(w("莫猴", "莫", "猴"));
        assert!(!w("莫猴", "猴", "莫"));
        assert!(!w("莫猴", "", "莫猴"));
        assert!(!w("猴", "猴", ""));
        // a character alone holds no two pieces
        assert!(!w("莫", "莫", "莫"));
        assert!(w("哈哈", "哈", "哈"));
        assert!(w("𠜎好", "𠜎", "好"));
        assert!(!w("𠜎好", "好", "𠜎"));
    }

    // `LearnStateForgetTest.aStretchLearnedElsewhereGoesAndALongerWordStays`: a pair of a stretch of the deleted word
    // goes wherever it was learned, a longer word of the user's that holds it stays
    #[test]
    fn a_stretch_learned_elsewhere_goes_and_a_longer_word_stays() {
        let mut s = LearnState::new();
        for (p, n) in [("我", "爱"), ("爱", "猫"), ("莫", "猴"), ("猴", "子")] {
            s.pairs.insert(
                PairKey { prev: u16s(p), next: u16s(n), next_reading: Text::new() },
                Counted { count: 3, last_day: 1 },
            );
        }
        let mine = Mine {
            reading: u16s("mo'hou'zi"),
            how: Mine::TAKEN_IN,
            since: 0,
            since_seq: 1,
            last_used_day: 1,
            last_used_local_day: 1,
            last_by: 0,
        };
        s.apply(&LearnRecord::MineRow { text: u16s("莫猴子"), value: mine });
        s.word_uses.entry(u16s("莫猴子")).or_default().entry(u16s("mo'hou'zi")).or_default().add(1, 2);
        s.apply(&LearnRecord::Forget { minute: 2, day: 1, text: u16s("我爱猫"), older: false, buries: true });
        s.apply(&LearnRecord::Forget { minute: 3, day: 1, text: u16s("莫猴"), older: false, buries: true });
        let mut left: Vec<String> =
            s.pairs.keys().map(|k| String::from_utf16_lossy(&[&k.prev[..], &k.next[..]].concat())).collect();
        left.sort();
        assert_eq!(left, ["猴子"]);
        assert!(s.mine.contains_key(&u16s("莫猴子")) && s.word_uses.contains_key(&u16s("莫猴子")));
    }

    // `DemoteLogTest.theLiftedComeBackInTheirOrder`: 取消往后排 takes the first that matches
    #[test]
    fn the_lifted_come_back_in_their_order() {
        for readings in [["shi", ""], ["", "shi"]] {
            let mut s = LearnState::new();
            for r in readings {
                let (text, reading) = (u16s("是"), u16s(r));
                s.apply(&LearnRecord::Demote { minute: 1, day: 1, code: code(), text, reading, on: true });
            }
            let commit = pick(7);
            let befores = s.apply(&commit);
            assert!(!s.demoted.contains_key(&code()));
            let undone = Box::new(commit);
            s.apply(&LearnRecord::Undo { undone_seq: 7, minute: 3, day: 1, local_day: 20000, undone, befores });
            let back: Vec<Words> = readings.iter().map(|r| words("是", r)).collect();
            assert_eq!(s.demoted.get(&code()), Some(&back));
        }
    }

    #[test]
    fn a_word_deleted_anywhere_is_buried_and_stays_so_through_a_snapshot_a_tables_own_forgotten_is_not() {
        let mut s = LearnState::new();
        s.apply(&LearnRecord::Forget { minute: 1, day: 1, text: u16s("读取"), older: false, buries: true });
        let (im, code, text) = (u16s("wubi86"), u16s("yfbw"), u16s("语法"));
        s.apply(&LearnRecord::TableForget { minute: 2, im, code, text });
        let mut again = LearnState::new();
        for r in s.snapshot(0) {
            again.apply(&r);
        }
        let mut buried: Vec<Text> = again.buried.into_iter().collect();
        buried.sort();
        assert_eq!(buried, vec![u16s("读取")]);
    }

    // a snapshot with both is an older build's, read as it was
    #[test]
    fn a_word_deleted_then_imported_is_buried_no_more_its_batch_undone_or_not() {
        let text = || u16s("读取");
        let forget = || LearnRecord::Forget { minute: 1, day: 1, text: text(), older: false, buries: true };
        let batch = || LearnRecord::ImportBatch { id: 1, file: u16s("a"), local_day: 1, count: 1 };
        let import = |id| LearnRecord::Imported { batch: id, order: 0, text: text(), reading: u16s("du qu") };
        let row = || LearnRecord::ImportedRow { batch: 1, order: 0, text: text(), reading: u16s("du qu") };
        let undo = || LearnRecord::ImportUndo { batch: 1 };
        let rows = [
            ("imported after", vec![forget(), batch(), import(1)], false),
            ("that batch undone", vec![forget(), batch(), import(1), undo()], false),
            ("imported before", vec![batch(), import(1), forget()], true),
            ("deleted again", vec![forget(), batch(), import(1), forget()], true),
            ("a batch not there", vec![forget(), import(2)], true),
            ("a snapshot's", vec![LearnRecord::BuriedRow { text: text() }, batch(), row()], true),
        ];
        let told = rows.each_ref().map(|(why, records, _)| {
            let mut s = LearnState::new();
            records.iter().for_each(|r| drop(s.apply(r)));
            (*why, s.buried.contains(&text()))
        });
        assert_eq!(told, rows.each_ref().map(|r| (r.0, r.2)));
    }
}

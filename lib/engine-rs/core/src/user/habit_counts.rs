// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Entry, UserModel};
use crate::data::NO_WORD;
use crate::learn::imported::syllables_of;
use crate::learn::state::{Counted, PairKey, WINDOW, heard};
use crate::learn::{Changes, Commit, DayCounts, LearnState, Word};
use crate::pinyin::is_letter;
use crate::text::Text;
use std::collections::{HashMap, HashSet};

/// `Predictor.PAIRS`: a pair or phrase is 联想's once used this often.
pub const PAIRS: i32 = 3;

/// [text] read [reading] as the model has words; None if a syllable is none of this build's.
pub fn entry(text: &[u16], reading: &[u16]) -> Option<Entry> {
    if text.is_empty() || reading.is_empty() {
        return None;
    }
    syllables_of(reading).map(|s| Entry::new(text.to_vec(), s))
}

pub fn entry_of_word(word: &Word) -> Option<Entry> {
    entry(&word.text, &word.reading)
}

// a text's readings in their order: which one a word is entered at must not hang on a hash map's
fn by_reading(readings: &HashMap<Text, DayCounts>) -> Vec<(&Text, &DayCounts)> {
    let mut out: Vec<(&Text, &DayCounts)> = readings.iter().collect();
    out.sort_by(|a, b| a.0.cmp(b.0));
    out
}

/// The counts a user model's scores and 联想 go by, from the learning record (`HabitCounts`): a word's uses in the
/// last 30 typing days; a pair's count capped at the word before's uses; 联想's pairs; the whole phrases used often
/// enough. Keyed by model ids. A word of no reading (a table's, handwriting's) is not counted, but it still counts
/// as the word before a pair, for 联想; a pair to it is 联想's alone.
///
/// [rebuild](Self::rebuild) remakes all; [committed](Self::committed) adds one commit. [attach](Self::attach) and
/// [apply](Self::apply) keep the user's own words in the model as the record has them.
#[derive(Default)]
pub struct HabitCounts {
    // ids by text and reading while the model's words are the same
    ids_at: i32,
    ids: HashMap<Text, HashMap<Text, i32>>,
    text_ids: HashMap<Text, Vec<i32>>,
    // 联想's counts by a pair's texts, each reading apart: 联想 offers a text whatever its reading, so they are summed
    predicted_counts: HashMap<(Text, Text), HashMap<Text, i32>>,
    /// A new typing day came: counts are remade as a field starts ([settle](Self::settle)).
    pub stale: bool,
}

impl HabitCounts {
    pub fn new() -> Self {
        HabitCounts { ids_at: -1, ..Default::default() }
    }

    fn ids_now(&mut self, user: &UserModel) {
        if self.ids_at == user.ids_changed() {
            return;
        }
        match user.texts_changed_since(self.ids_at) {
            None => {
                self.ids.clear();
                self.text_ids.clear();
            }
            Some(changed) => {
                for text in changed {
                    self.ids.remove(&text);
                    self.text_ids.remove(&text);
                }
            }
        }
        self.ids_at = user.ids_changed();
    }

    pub fn attach(&mut self, user: &mut UserModel, state: &LearnState) {
        // imports first: a word the user owns by now is owned as imported, one id
        user.attach_imports(&state.imports);
        // by text: the ids they are given must not hang on a hash map's order
        let mut mine: Vec<(&Text, &Text)> = state.mine.iter().map(|(t, m)| (t, &m.reading)).collect();
        mine.sort();
        for (text, reading) in mine {
            if let Some(e) = entry(text, reading) {
                user.own(&e);
            }
        }
        self.rebuild(user, state);
    }

    pub fn apply(&mut self, user: &mut UserModel, state: &LearnState, changes: &Changes) {
        if changes.imports {
            user.imports_changed(&state.imports);
        }
        for (text, reading) in changes.removed.iter() {
            if let Some(e) = entry(text, reading) {
                user.disown(&e);
            }
        }
        for (text, reading) in changes.formed.iter() {
            if let Some(e) = entry(text, reading) {
                user.own(&e);
            }
        }
        if changes.recount || !changes.removed.is_empty() {
            return self.rebuild(user, state);
        }
        if changes.pins {
            self.pinned(user, state);
        }
        // a new typing day: counts are remade as a field starts, not on the key that began the day
        if changes.window {
            self.stale = true;
        }
        for c in &changes.commits {
            self.committed(user, state, c);
        }
        // a word formed has an id now, and its uses before were counted under none
        if !changes.formed.is_empty() {
            let texts: HashSet<Text> = changes.formed.keys().cloned().collect();
            self.formed(user, state, &texts);
        }
    }

    // forming a word changes no uses: only its own count and its pairs move
    fn formed(&mut self, user: &mut UserModel, state: &LearnState, texts: &HashSet<Text>) {
        let from = from(state);
        for text in texts {
            self.count(user, state, text, from);
        }
        for (key, c) in &state.pairs {
            if texts.contains(&key.prev) || texts.contains(&key.next) {
                self.pair(user, state, key, c.count);
            }
        }
    }

    pub fn settle(&mut self, user: &mut UserModel, state: &LearnState) {
        if self.stale {
            self.rebuild(user, state);
        }
    }

    pub fn rebuild(&mut self, user: &mut UserModel, state: &LearnState) {
        self.stale = false;
        user.clear_counts();
        self.predicted_counts.clear();
        // listed first, or the uses and pairs of one no list has would find no id
        Self::list_pinned(user, state);
        let from = from(state);
        let mut counted: HashMap<i32, f32> = HashMap::new();
        let mut read: HashMap<i32, Entry> = HashMap::new();
        // 简拼 in the middle of 双拼 reads a word typed at each of its readings
        let mut also: Vec<(i32, Entry)> = Vec::new();
        for (text, readings) in &state.word_uses {
            for (reading, uses) in by_reading(readings) {
                // a table's or handwriting's, of no reading: never pinyin's to count
                let n = if reading.is_empty() { 0 } else { uses.sum_from(from) };
                let id = if n > 0 { self.id(user, state, text, reading) } else { NO_WORD };
                if id == NO_WORD {
                    continue;
                }
                *counted.entry(id).or_insert(0.0) += n as f32;
                if let Some(e) = entry(text, reading) {
                    if let std::collections::hash_map::Entry::Vacant(v) = read.entry(id) {
                        v.insert(e);
                    } else {
                        also.push((id, e));
                    }
                }
            }
        }
        for (id, n) in counted {
            user.set_count(id, n, read.get(&id));
        }
        for (id, e) in also {
            user.also_read(id, &e.syllables);
        }
        for (key, c) in &state.pairs {
            self.pair(user, state, key, c.count);
        }
        user.continuations.clear();
        for (text, c) in &state.phrases {
            phrase(user, text, Some(c));
        }
        self.count_pinned(user, state);
    }

    fn pinned(&mut self, user: &mut UserModel, state: &LearnState) {
        Self::list_pinned(user, state);
        self.count_pinned(user, state);
    }

    // pinned words count as typed at their pinned readings for good
    fn count_pinned(&mut self, user: &mut UserModel, state: &LearnState) {
        let mut words: HashMap<i32, Vec<Vec<i32>>> = HashMap::new();
        for pin in state.pins.values() {
            let Some(e) = entry(&pin.text, &pin.reading) else { continue };
            let id = self.id(user, state, &pin.text, &pin.reading);
            if id != NO_WORD {
                words.entry(id).or_default().push(e.syllables);
            }
        }
        user.set_pinned(words);
    }

    // the pack has one form of a Latin word (store): another, pinned while a pack had it (Store), is the user's
    fn list_pinned(user: &mut UserModel, state: &LearnState) {
        let latin: Vec<Entry> =
            state.pins.values().filter_map(|p| entry(&p.text, &p.reading)).flat_map(|e| latin_runs(&e)).collect();
        user.list_pinned(&latin);
    }

    /// What [commit] used, as [rebuild](Self::rebuild) would count it; a pair held to its word's old count stays so
    /// till the next rebuild.
    pub fn committed(&mut self, user: &mut UserModel, state: &LearnState, commit: &Commit) {
        let from = from(state);
        let mut touched: Vec<Text> = Vec::new();
        let mut pairs: Vec<PairKey> = Vec::new();
        for row in commit.rows.iter().filter(|r| r.whole()) {
            for w in state.counted_words_of(row, commit) {
                if !touched.contains(&w.text) {
                    touched.push(w.text);
                }
            }
            let mut prev = row.prev.clone();
            for w in heard(row) {
                if !prev.is_empty() {
                    let k = PairKey { prev: prev.clone(), next: w.text.clone(), next_reading: w.reading.clone() };
                    if !pairs.contains(&k) {
                        pairs.push(k);
                    }
                }
                prev = w.text;
            }
        }
        for text in &touched {
            self.count(user, state, text, from);
        }
        for key in &pairs {
            if let Some(c) = state.pairs.get(key) {
                self.pair(user, state, key, c.count);
            }
        }
        for row in commit.rows.iter().filter(|r| r.whole()) {
            phrase(user, &row.words.text, state.phrases.get(&row.words.text));
        }
        if !commit.continued.is_empty() {
            phrase(user, &commit.continued, state.phrases.get(&commit.continued));
        }
    }

    fn count(&mut self, user: &mut UserModel, state: &LearnState, text: &[u16], from: i32) {
        let Some(readings) = state.word_uses.get(text) else { return };
        let mut counted: Vec<(i32, f32)> = Vec::new();
        let mut read: HashMap<i32, Entry> = HashMap::new();
        let mut also: Vec<(i32, Entry)> = Vec::new();
        for (reading, uses) in by_reading(readings) {
            // a table's or handwriting's, of no reading: never pinyin's to count
            let id = if reading.is_empty() { NO_WORD } else { self.id(user, state, text, reading) };
            if id == NO_WORD {
                continue;
            }
            let n = uses.sum_from(from);
            match counted.iter_mut().find(|c| c.0 == id) {
                Some(c) => c.1 += n as f32,
                None => counted.push((id, n as f32)),
            }
            // a reading not used since is none the word was typed at: 了 typed as le is not read liao by a key alone
            if n > 0
                && let Some(e) = entry(text, reading)
            {
                if let std::collections::hash_map::Entry::Vacant(v) = read.entry(id) {
                    v.insert(e);
                } else {
                    also.push((id, e));
                }
            }
        }
        for (id, n) in counted {
            user.set_count(id, n, read.get(&id));
        }
        for (id, e) in also {
            user.also_read(id, &e.syllables);
        }
    }

    // a pair to each id of the word before: 联想's as counted; the decoder's held to that word's count, summed over
    // the readings of the same word. To a word of no reading it is 联想's alone
    fn pair(&mut self, user: &mut UserModel, state: &LearnState, key: &PairKey, count: i32) {
        let predicted = self.id(user, state, &key.next, &[]);
        let next = self.id(user, state, &key.next, &key.next_reading);
        if predicted == NO_WORD && next == NO_WORD {
            return;
        }
        let texts = (key.prev.clone(), key.next.clone());
        self.predicted_counts.entry(texts.clone()).or_default().insert(key.next_reading.clone(), count);
        let readings: Vec<(Text, i32)> = self.predicted_counts[&texts].iter().map(|(r, c)| (r.clone(), *c)).collect();
        let summed: i32 = readings.iter().map(|r| r.1).sum();
        let for_prediction = key.next_reading.is_empty();
        let mut paired = count;
        if !for_prediction {
            paired = 0;
            for (reading, c) in &readings {
                if !reading.is_empty() && self.id(user, state, &key.next, reading) == next {
                    paired += c;
                }
            }
        }
        let by_text =
            state.word_uses.get(&key.prev).and_then(|r| r.get(&Text::new())).map_or(0, |u| u.sum_from(from(state)));
        self.ids_now(user);
        if !self.text_ids.contains_key(&key.prev) {
            let ids = user.ids_of_text(&key.prev);
            self.text_ids.insert(key.prev.clone(), ids);
        }
        for prev in self.text_ids[&key.prev].clone() {
            if predicted != NO_WORD {
                user.set_predicted(prev, predicted, summed as f32);
            }
            if next != NO_WORD {
                let cap = user.count(prev).max(by_text as f32);
                user.set_pair(prev, next, (paired as f32).min(cap), for_prediction);
            }
        }
    }

    /// The model's id of [text] read [reading]; for no reading, the model's word of its text else the user's.
    fn id(&mut self, user: &mut UserModel, state: &LearnState, text: &[u16], reading: &[u16]) -> i32 {
        self.ids_now(user);
        if let Some(&id) = self.ids.get(text).and_then(|r| r.get(reading)) {
            return id;
        }
        let id = find(user, state, text, reading);
        self.ids.entry(text.to_vec()).or_default().insert(reading.to_vec(), id);
        id
    }
}

fn find(user: &mut UserModel, state: &LearnState, text: &[u16], reading: &[u16]) -> i32 {
    if !reading.is_empty() {
        return entry(text, reading).map_or(NO_WORD, |e| user.known(&e));
    }
    if let Some(&first) = user.ids_of_text(text).first() {
        return first;
    }
    state.mine.get(text).and_then(|m| entry(text, &m.reading)).map_or(NO_WORD, |e| user.known(&e))
}

// the words of [e] spelt by letters, each run of them one: APP of 我的APP
fn latin_runs(e: &Entry) -> Vec<Entry> {
    let text = String::from_utf16_lossy(&e.text);
    let chars: Vec<char> = text.chars().collect();
    if chars.len() != e.syllables.len() {
        return Vec::new();
    }
    let read: Vec<(char, i32)> = chars.into_iter().zip(e.syllables.iter().copied()).collect();
    read.chunk_by(|a, b| is_letter(a.1) == is_letter(b.1))
        .filter(|run| is_letter(run[0].1))
        .map(|run| Entry::new(run.iter().map(|r| r.0 as u16).collect(), run.iter().map(|r| r.1).collect()))
        .collect()
}

fn from(state: &LearnState) -> i32 {
    state.day - WINDOW + 1
}

fn phrase(user: &mut UserModel, text: &[u16], c: Option<&Counted>) {
    user.continuations.set(text, c.map_or(0, |c| c.count), c.map_or(0, |c| c.last_day), PAIRS);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learn::clock::LearnClock;
    use crate::learn::imported::{Incoming, plan};
    use crate::learn::log::{LearnLog, LogOptions};
    use crate::learn::record::{Code, Row, Words, kinds};
    use crate::text::u16s;
    use crate::user::fixture::{entry as read, words};
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicI64, Ordering};
    use std::sync::{Arc, Mutex};

    struct Days(AtomicI64);

    impl LearnClock for Days {
        fn now(&self) -> i64 {
            self.0.load(Ordering::SeqCst)
        }

        fn offset(&self, _: i64) -> i32 {
            0
        }
    }

    type Pairs = BTreeMap<String, f32>;

    // a record, and a model of the words counting what is put in it
    struct Learner {
        clock: Arc<Days>,
        log: LearnLog,
        changes: Arc<Mutex<Vec<Changes>>>,
        model: UserModel<'static>,
        counts: HabitCounts,
        // the counts a new typing day changed made anew at once, as if a field started after each commit
        settles: bool,
    }

    impl Learner {
        fn new() -> Self {
            let clock = Arc::new(Days(AtomicI64::new(1_790_000_000_000)));
            let mut log = LearnLog::new(None, clock.clone(), LogOptions::default());
            let changes: Arc<Mutex<Vec<Changes>>> = Arc::default();
            let told = changes.clone();
            log.listener = Some(Box::new(move |c: &Changes| told.lock().unwrap().push(c.clone())));
            let (mut model, mut counts) = (words().model(), HabitCounts::new());
            counts.attach(&mut model, log.state());
            Learner { clock, log, changes, model, counts, settles: true }
        }

        fn told(&mut self) {
            for c in std::mem::take(&mut *self.changes.lock().unwrap()) {
                self.counts.apply(&mut self.model, self.log.state(), &c);
                if self.settles {
                    self.counts.settle(&mut self.model, self.log.state());
                }
            }
        }

        fn commit(&mut self, row: Row) -> i64 {
            let seq = self.log.record(vec![row], &[], &[]).expect("recorded").seq;
            self.told();
            seq
        }

        // [text] typed in full pinyin after [prev]
        fn type_in(&mut self, text: &str, reading: &str, prev: &str) -> i64 {
            self.commit(row(kinds::FULL, text, reading, prev))
        }

        // [text] picked over the first candidate, which the dictionary lacks: the second time it is the user's
        fn make(&mut self, text: &str, reading: &str, prev: &str) {
            let row = row(kinds::FULL, text, reading, prev);
            self.commit(Row { flags: row.flags | Row::CORRECTED, how: 'B' as u16, origin: Row::NONE, ..row });
        }

        fn forget(&mut self, text: &str) {
            self.log.forget(&u16s(text));
            self.told();
        }

        fn days(&self, n: i64) {
            self.clock.0.fetch_add(n * 86_400_000, Ordering::SeqCst);
        }

        fn count(&self, text: &str, reading: &str) -> f32 {
            self.model.count(self.model.known_id(&read(text, reading)))
        }

        fn typed_below(&self, reading: &str) -> bool {
            use crate::lattice::UserWords;
            let dictionary = &words().data.dictionary;
            let node = read("的", reading).syllables.iter().fold(0, |n, &s| dictionary.child(n, s));
            self.model.typed_below(node)
        }

        fn words(&self) -> Pairs {
            let mut out = Pairs::new();
            self.model.for_each_count(&mut |e, c| _ = out.insert(shown(e), c), &mut |_, _, _| {});
            out
        }

        // what pinyin's order goes by
        fn pairs(&self) -> Pairs {
            let mut out = Pairs::new();
            self.model.for_each_count(&mut |_, _| {}, &mut |a, b, c| {
                _ = out.insert(format!("{} {}", shown(a), text(&b.text)), c)
            });
            out
        }

        // what 联想 goes by
        fn predicted(&self) -> Pairs {
            let data = words().data;
            let name = |id: i32| match usize::try_from(id) {
                Ok(i) if i < data.vocabulary.size() => text(&data.vocabulary.utf16(i)),
                _ => format!("#{id}"),
            };
            let mut out = Pairs::new();
            for prev in 0..(data.vocabulary.size() + self.model.size()) as i32 {
                self.model.for_each_predicted(prev, &mut |next, c| {
                    _ = out.insert(format!("{} {}", name(prev), name(next)), c)
                });
            }
            out
        }

        fn all(&self) -> [Pairs; 3] {
            [self.words(), self.pairs(), self.predicted()]
        }

        fn remade(&mut self) -> [Pairs; 3] {
            self.counts = HabitCounts::new();
            self.counts.rebuild(&mut self.model, self.log.state());
            self.all()
        }
    }

    fn text(t: &[u16]) -> String {
        String::from_utf16_lossy(t)
    }

    fn shown(e: &Entry) -> String {
        format!("{}({})", text(&e.text), text(&e.spelled()))
    }

    fn row(kind: &str, text: &str, reading: &str, prev: &str) -> Row {
        Row {
            flags: Row::PICK | Row::WHOLE,
            code: Code::new(u16s(kind), u16s("a")),
            prev: u16s(prev),
            words: Words::new(vec![Word::new(u16s(text), u16s(reading))]),
            how: 'A' as u16,
            origin: Row::DICTIONARY,
            shown: Text::new(),
        }
    }

    fn pairs_of(all: &[(&str, f32)]) -> Pairs {
        all.iter().map(|&(k, c)| (k.to_string(), c)).collect()
    }

    const WUBI: &str = "tb:wubi";

    #[test]
    fn a_word_counts_as_often_as_it_was_put_in() {
        let mut l = Learner::new();
        for _ in 0..3 {
            l.type_in("你好", "ni hao", "");
        }
        let hao = || Word::new(u16s("好"), u16s("hao"));
        l.commit(Row { words: Words::new(vec![hao(), hao()]), ..row(kinds::FULL, "好", "hao", "") });
        assert_eq!(l.words(), pairs_of(&[("你好(ni hao)", 3.0), ("好(hao)", 2.0)]));
        assert_eq!(l.pairs(), pairs_of(&[("好(hao) 好", 1.0)]));
    }

    #[test]
    fn a_pair_counts_no_more_than_the_word_before_it_and_over_every_reading_of_the_next() {
        let mut l = Learner::new();
        l.type_in("你好", "ni hao", "");
        for _ in 0..3 {
            l.type_in("了", "le", "你好");
        }
        assert_eq!(l.pairs(), pairs_of(&[("你好(ni hao) 了", 1.0)]));
        // 联想 counts it as often as it was put in
        assert_eq!(l.predicted(), pairs_of(&[("你好 了", 3.0)]));
        let mut l = Learner::new();
        for _ in 0..5 {
            l.type_in("你好", "ni hao", "");
        }
        for reading in ["le", "liao", "liao"] {
            l.type_in("了", reading, "你好");
        }
        assert_eq!(l.pairs(), pairs_of(&[("你好(ni hao) 了", 3.0)]));
        assert_eq!(l.remade()[1], pairs_of(&[("你好(ni hao) 了", 3.0)]));
    }

    #[test]
    fn the_word_before_is_found_by_its_text_whichever_reading_it_was_typed_at() {
        let mut l = Learner::new();
        l.type_in("了", "le", "");
        l.type_in("了", "liao", "");
        l.type_in("解", "jie", "了");
        let after: Vec<f32> = l.pairs().iter().filter(|(k, _)| k.ends_with(" 解")).map(|(_, c)| *c).collect();
        assert_eq!(after, [1.0]);
    }

    // a table's, handwriting's and 联想's words are put in by their text alone
    #[test]
    fn a_word_of_no_reading_counts_for_prediction_alone() {
        let after = |l: &Learner, prev: i32| {
            let mut out = Vec::new();
            l.model.for_each_after(prev, &mut |w| out.push(w));
            out
        };
        let mut l = Learner::new();
        l.commit(row(WUBI, "你好", "", ""));
        l.commit(row(kinds::HANDWRITING, "你好", "", ""));
        assert_eq!((l.count("你好", "ni hao"), l.words().len()), (0.0, 0));
        for _ in 0..3 {
            l.type_in("了", "le", "你好");
        }
        let (ni_hao, le) = (l.model.known_id(&read("你好", "ni hao")), l.model.known_id(&read("了", "le")));
        assert_eq!(after(&l, ni_hao), [le]);
        assert_eq!(l.remade()[0], pairs_of(&[("了(le)", 3.0)]));
        // a pair to such a word
        let mut l = Learner::new();
        for _ in 0..2 {
            l.type_in("你好", "ni hao", "");
        }
        l.type_in("了", "le", "");
        l.commit(row(WUBI, "了", "", "你好"));
        l.commit(row(kinds::PREDICTION, "了", "", "你好"));
        assert!(l.model.probability(ni_hao, le) > l.model.decoder_probability(ni_hao, le));
        assert_eq!(after(&l, ni_hao), [le]);
        assert_eq!((l.pairs(), l.count("了", "le")), (Pairs::new(), 1.0));
        assert_eq!(l.predicted(), pairs_of(&[("你好 了", 2.0)]));
    }

    #[test]
    fn what_follows_a_word_is_predicted_whatever_it_was_read_as_till_undone_or_forgotten() {
        let mut l = Learner::new();
        l.type_in("了", "le", "你好");
        l.type_in("了", "liao", "你好");
        l.commit(row(WUBI, "了", "", "你好"));
        let last = l.commit(row(WUBI, "了", "", "你好"));
        assert_eq!(l.predicted(), pairs_of(&[("你好 了", 4.0)]));
        assert_eq!(l.remade()[2], pairs_of(&[("你好 了", 4.0)]));
        l.log.undo(last);
        l.told();
        assert_eq!(l.predicted(), pairs_of(&[("你好 了", 3.0)]));
        l.forget("了");
        assert_eq!(l.predicted(), Pairs::new());
    }

    #[test]
    fn a_word_forgotten_counts_no_more_at_any_reading() {
        let mut l = Learner::new();
        l.type_in("了", "le", "");
        l.type_in("了", "liao", "");
        l.type_in("解", "jie", "了");
        l.forget("了");
        assert_eq!(l.all(), [pairs_of(&[("解(jie)", 1.0)]), Pairs::new(), Pairs::new()]);
    }

    // a calendar day with no typing is none
    #[test]
    fn a_word_unused_for_thirty_typing_days_counts_no_more_but_the_users_own_stays_theirs() {
        let mut l = Learner::new();
        for _ in 0..2 {
            l.make("你解", "ni jie", "");
        }
        assert_eq!(l.count("你解", "ni jie"), 2.0);
        l.days(100);
        for _ in 0..29 {
            l.days(1);
            l.type_in("好", "hao", "");
        }
        assert_eq!(l.count("你解", "ni jie"), 2.0);
        l.days(1);
        l.type_in("好", "hao", "");
        assert_eq!((l.count("你解", "ni jie"), l.count("好", "hao")), (0.0, 30.0));
        assert!(l.model.owns(l.model.known_id(&read("你解", "ni jie"))));
    }

    #[test]
    fn a_new_typing_days_counts_are_made_anew_as_a_field_starts() {
        let mut l = Learner::new();
        l.settles = false;
        l.type_in("解", "jie", "");
        l.type_in("了", "le", "你好");
        l.days(1);
        for _ in 0..30 {
            l.days(1);
            l.type_in("你", "ni", "好");
        }
        assert!(l.counts.stale);
        assert_eq!((l.count("解", "jie"), l.count("你", "ni")), (1.0, 30.0));
        assert_eq!(l.predicted(), pairs_of(&[("你好 了", 1.0), ("好 你", 30.0)]));
        l.counts.settle(&mut l.model, l.log.state());
        assert_eq!((l.count("解", "jie"), l.count("你", "ni")), (0.0, 30.0));
        assert_eq!(l.predicted(), pairs_of(&[("好 你", 30.0)]));
    }

    #[test]
    fn a_word_made_or_imported_meanwhile_counts_as_if_counted_anew() {
        for imported in [false, true] {
            let mut l = Learner::new();
            // an import is counted under its word as a commit comes: used twice first, a pair after 好 is held to
            // its count, which only counting anew raises
            for _ in 0..if imported { 2 } else { 1 } {
                l.type_in("好", "hao", "");
            }
            l.make("你解", "ni jie", "好");
            if imported {
                let words = [Incoming { text: u16s("你解"), reading: u16s("ni jie"), frequency: None }];
                l.log.imports(plan(1, &u16s("a.txt"), 20000, &words, &mut |_, _| false));
                l.told();
                l.make("你解", "ni jie", "好");
                l.type_in("好", "hao", "你解");
            } else {
                l.type_in("好", "hao", "你解");
                l.make("你解", "ni jie", "好");
            }
            assert_eq!(l.count("你解", "ni jie"), 2.0, "{imported}");
            let all = l.all();
            assert!(all[1].keys().any(|k| k.starts_with("你解")) && all[1].keys().any(|k| k.ends_with(" 你解")));
            assert_eq!(l.remade(), all, "{imported}");
        }
    }

    // @Uat("SP-44")
    #[test]
    fn the_way_to_a_word_typed_is_that_of_each_reading_it_was_typed_at() {
        let below = |l: &Learner| ["le", "liao", "ni", "ni hao", "hao", "jie"].map(|r| l.typed_below(r));
        let mut l = Learner::new();
        assert_eq!(below(&l), [false; 6]);
        l.type_in("了", "le", "");
        assert_eq!(below(&l), [true, false, false, false, false, false]);
        l.type_in("了", "liao", "");
        l.type_in("你好", "ni hao", "");
        assert_eq!(below(&l), [true, true, true, true, false, false]);
        l.remade();
        assert_eq!(below(&l), [true, true, true, true, false, false]);
        l.forget("了");
        assert_eq!(below(&l), [false, false, true, true, false, false]);
        for _ in 0..30 {
            l.days(1);
            l.type_in("解", "jie", "");
        }
        assert_eq!(below(&l), [false, false, false, false, false, true]);
    }
}

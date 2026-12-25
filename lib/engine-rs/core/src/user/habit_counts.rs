// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Entry, UserModel};
use crate::data::NO_WORD;
use crate::learn::imported::syllables_of;
use crate::learn::state::{Counted, PairKey, WINDOW, heard, pairs_of, phrases_of};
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
/// [rebuild](Self::rebuild) remakes all; [committed](Self::committed) adds one commit; [undone](Self::undone) counts
/// what a commit taken back used, and whatever else a rebuild then would change. [attach](Self::attach) and
/// [apply](Self::apply) keep the user's own words in the model as the record has them.
#[derive(Default)]
pub struct HabitCounts {
    // ids by text and reading while the model's words are the same
    ids_at: i32,
    ids: HashMap<Text, HashMap<Text, i32>>,
    text_ids: HashMap<Text, Vec<i32>>,
    // 联想's counts by a pair's texts, each reading apart: 联想 offers a text whatever its reading, so they are summed
    predicted_counts: HashMap<Text, HashMap<Text, Vec<(Text, i32)>>>,
    // the words before a pair held to their count, and the texts a rebuild would count otherwise than they are
    held: HashSet<Text>,
    behind: HashSet<Text>,
    // the model's ids the counts are of: how often they changed, and went
    ids_counted: i32,
    ids_dropped: i32,
    #[cfg(test)]
    rebuilt: i32,
    /// A new typing day came: counts are remade as a field starts ([settle](Self::settle)).
    pub stale: bool,
}

impl HabitCounts {
    pub fn new() -> Self {
        HabitCounts { ids_at: -1, ids_counted: -1, ..Default::default() }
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
        self.behind.extend(changes.formed.keys().cloned());
        if changes.recount || !changes.removed.is_empty() {
            if !changes.only_undone().is_some_and(|commits| self.undone(user, state, commits)) {
                self.rebuild(user, state);
            }
            return;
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
        for (key, c) in pairs_with(state, texts) {
            self.pair(user, state, key, c.count);
        }
    }

    /// What [commits], taken back, used, counted as [rebuild](Self::rebuild) would now, with all a rebuild would change
    /// besides. False, nothing done, where that is not known.
    fn undone(&mut self, user: &mut UserModel, state: &LearnState, commits: &[Commit]) -> bool {
        if self.stale || self.ids_dropped != user.ids_dropped {
            return false;
        }
        let Some(named) = user.texts_changed_since(self.ids_counted) else { return false };
        let named: HashSet<Text> = named.into_iter().collect();
        let mut texts: HashMap<Text, HashSet<Text>> = HashMap::new();
        for text in self.behind.drain().chain(named.iter().cloned()) {
            texts.entry(text).or_default();
        }
        for row in commits.iter().flat_map(|c| &c.rows).filter(|r| r.whole()) {
            texts.entry(row.words.text.clone()).or_default().insert(row.words.reading.clone());
            for w in heard(row) {
                texts.entry(w.text).or_default().insert(w.reading);
            }
        }
        let from = from(state);
        for (text, gone) in &texts {
            self.count_again(user, state, text, gone, from);
        }
        for text in texts.keys() {
            for next in
                self.predicted_counts.get(text).map(|n| n.keys().cloned().collect::<Vec<_>>()).unwrap_or_default()
            {
                self.pair_again(user, state, text, &next);
            }
        }
        for key in commits.iter().flat_map(|c| &c.rows).filter(|r| r.whole()).flat_map(pairs_of) {
            if !texts.contains_key(&key.prev) {
                self.pair_again(user, state, &key.prev, &key.next);
            }
        }
        if !named.is_empty() {
            let pairs = pairs_with(state, &named);
            // the next word may go by another id than it did
            for (key, _) in &pairs {
                let ids = user.ids_of_text(&key.next);
                for prev in user.ids_of_text(&key.prev) {
                    for &next in &ids {
                        user.set_predicted(prev, next, 0.0);
                        user.set_pair(prev, next, 0.0, true);
                    }
                }
            }
            for (key, c) in pairs {
                self.pair(user, state, key, c.count);
            }
        }
        for text in commits.iter().flat_map(phrases_of) {
            phrase(user, &text, state.phrases.get(&text));
        }
        self.pinned(user, state);
        user.recounted();
        self.counted(user);
        true
    }

    // every count is of the model's ids as they are now
    fn counted(&mut self, user: &UserModel) {
        self.behind.clear();
        self.ids_counted = user.ids_changed();
        self.ids_dropped = user.ids_dropped;
    }

    pub fn settle(&mut self, user: &mut UserModel, state: &LearnState) {
        if self.stale {
            self.rebuild(user, state);
        }
    }

    pub fn rebuild(&mut self, user: &mut UserModel, state: &LearnState) {
        self.stale = false;
        #[cfg(test)]
        {
            self.rebuilt += 1;
        }
        user.clear_counts();
        self.predicted_counts.clear();
        self.held.clear();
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
        self.counted(user);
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

    // [text] at each of its readings and those it may have [gone] from, none it was typed at before left
    fn count_again(&mut self, user: &mut UserModel, state: &LearnState, text: &[u16], gone: &HashSet<Text>, from: i32) {
        let uses = state.word_uses.get(text);
        let mut left: HashMap<i32, Vec<Vec<i32>>> = HashMap::new();
        for reading in gone.iter().filter(|r| !r.is_empty() && uses.is_none_or(|u| !u.contains_key(*r))) {
            let id = self.id(user, state, text, reading);
            if id != NO_WORD {
                left.insert(id, Vec::new());
            }
        }
        for (reading, uses) in uses.into_iter().flatten().filter(|(r, _)| !r.is_empty()) {
            let id = self.id(user, state, text, reading);
            if id != NO_WORD {
                let at = left.entry(id).or_default();
                if uses.sum_from(from) > 0 {
                    at.extend(entry(text, reading).map(|e| e.syllables));
                }
            }
        }
        for (&id, _) in left.iter().filter(|(_, at)| at.is_empty()) {
            user.set_count(id, 0.0, None);
        }
        self.count(user, state, text, from);
        if left.values().all(Vec::is_empty) {
            user.untyped(text);
        }
        for (id, at) in left {
            user.read_at(id, at);
        }
    }

    fn count(&mut self, user: &mut UserModel, state: &LearnState, text: &[u16], from: i32) {
        if self.held.contains(text) {
            self.behind.insert(text.to_vec());
        }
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
        let nexts = self.predicted_counts.entry(key.prev.clone()).or_default();
        let readings = nexts.entry(key.next.clone()).or_default();
        match readings.iter_mut().find(|r| r.0 == key.next_reading) {
            Some(r) => r.1 = count,
            None => readings.push((key.next_reading.clone(), count)),
        }
        let readings = readings.clone();
        self.set_pair(user, state, &key.prev, (&key.next, &key.next_reading), &readings);
    }

    // [next] after [prev] at each reading it was counted at, by what the record has now
    fn pair_again(&mut self, user: &mut UserModel, state: &LearnState, prev: &Text, next: &Text) {
        let Some(nexts) = self.predicted_counts.get_mut(prev) else { return };
        let Some(was) = nexts.get(next).cloned() else { return };
        let mut now = was.clone();
        now.retain_mut(|(reading, count)| {
            let key = PairKey { prev: prev.clone(), next: next.clone(), next_reading: reading.clone() };
            state.pairs.get(&key).map(|c| *count = c.count).is_some()
        });
        if now.is_empty() {
            nexts.remove(next);
            if nexts.is_empty() {
                self.predicted_counts.remove(prev);
            }
        } else {
            nexts.insert(next.clone(), now.clone());
        }
        for (reading, _) in &was {
            self.set_pair(user, state, prev, (next, reading), &now);
        }
    }

    // the counts of [next] read so after [prev], [readings] all it is counted at there
    fn set_pair(
        &mut self,
        user: &mut UserModel,
        state: &LearnState,
        before: &Text,
        (text, reading): (&Text, &Text),
        readings: &[(Text, i32)],
    ) {
        let predicted = self.id(user, state, text, &[]);
        let next = self.id(user, state, text, reading);
        let summed: i32 = readings.iter().map(|r| r.1).sum();
        let for_prediction = reading.is_empty();
        let mut paired = 0;
        for (r, c) in readings {
            let counts =
                if for_prediction { r.is_empty() } else { !r.is_empty() && self.id(user, state, text, r) == next };
            if counts {
                paired += c;
            }
        }
        let by_text =
            state.word_uses.get(before).and_then(|r| r.get(&Text::new())).map_or(0, |u| u.sum_from(from(state)));
        self.ids_now(user);
        if !self.text_ids.contains_key(before) {
            let ids = user.ids_of_text(before);
            self.text_ids.insert(before.clone(), ids);
        }
        for prev in self.text_ids[before].clone() {
            if predicted != NO_WORD {
                user.set_predicted(prev, predicted, summed as f32);
            }
            if next != NO_WORD {
                let cap = user.count(prev).max(by_text as f32);
                if cap < paired as f32 && !self.held.contains(before) {
                    self.held.insert(before.clone());
                }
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

// the record's pairs with one of [texts] in them; most of thousands are told by a character
fn pairs_with<'s>(state: &'s LearnState, texts: &HashSet<Text>) -> Vec<(&'s PairKey, &'s Counted)> {
    let bit = |t: &Text| t.first().map_or(0, |c| 1u64 << (c & 63));
    let firsts = texts.iter().map(bit).fold(0, |a, b| a | b);
    let has = |t: &Text| firsts & bit(t) != 0 && texts.contains(t);
    state.pairs.iter().filter(|(k, _)| has(&k.prev) || has(&k.next)).collect()
}

fn phrase(user: &mut UserModel, text: &[u16], c: Option<&Counted>) {
    user.continuations.set(text, c.map_or(0, |c| c.count), c.map_or(0, |c| c.last_day), PAIRS);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learn::LearnRecord;
    use crate::learn::clock::LearnClock;
    use crate::learn::control::log_rewrites::clear_since;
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
            Self::over(words().model())
        }

        fn over(mut model: UserModel<'static>) -> Self {
            let clock = Arc::new(Days(AtomicI64::new(1_790_000_000_000)));
            let mut log = LearnLog::new(None, clock.clone(), LogOptions::default());
            let changes: Arc<Mutex<Vec<Changes>>> = Arc::default();
            let told = changes.clone();
            log.listener = Some(Box::new(move |c: &Changes| told.lock().unwrap().push(c.clone())));
            let mut counts = HabitCounts::new();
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

        // 清掉最近, over the last [n] minutes
        fn reads_again(&mut self, n: i32) {
            let cut = self.log.state().last_minute.saturating_sub(n);
            self.log.rewrite_forgetting(&mut |log, to| clear_since(log, cut, to)).expect("rewritten");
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

    // what a rebuild gives, of the ways to a word and the totals too
    fn everything(l: &Learner) -> (Vec<Pairs>, Vec<bool>, Vec<String>) {
        let below = READINGS.iter().map(|(_, r)| l.typed_below(r)).collect();
        let mut more = vec![format!("{}", l.model.total)];
        for (t, _) in READINGS {
            more.push(format!("{t} {} {:?}", l.model.typed_text(&u16s(t)), l.model.continuations.of(&u16s(t))));
        }
        for (a, _) in READINGS {
            let mut after = Vec::new();
            l.model.for_each_after(first_id(l, a), &mut |w| after.push(w));
            more.push(format!("{a} {after:?}"));
            for (b, _) in READINGS {
                let p = l.model.probability(first_id(l, a), first_id(l, b));
                more.push(format!("{a}>{b} {p}"));
            }
        }
        (l.all().to_vec(), below, more)
    }

    fn first_id(l: &Learner, text: &str) -> i32 {
        l.model.ids_of_text(&u16s(text)).first().copied().unwrap_or(NO_WORD)
    }

    const READINGS: [(&str, &str); 11] = [
        ("你", "ni"),
        ("好", "hao"),
        ("了", "le"),
        ("了", "liao"),
        ("行", "hang"),
        ("行", "xing"),
        ("你好", "ni hao"),
        ("解", "jie"),
        ("你解", "ni jie"),
        ("好解", "hao jie"),
        ("解了", "jie le"),
    ];

    #[test]
    fn a_commit_taken_back_counts_as_if_all_were_counted_anew() {
        let (mut taken, mut rebuilt) = (0, 0);
        let seeds = std::env::var("SEEDS").map_or(8u64, |s| s.parse().expect("a number"));
        for seed in 0..seeds {
            let merged = ["好解 hao'jie 0.1", "行你 xing'ni 0.1"];
            let model = || if seed % 3 == 0 { words().merged(&merged) } else { words().model() };
            // the second counts all anew after each commit taken back
            let mut both = [Learner::over(model()), Learner::over(model())];
            let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let mut below = |n: usize| {
                r ^= r << 13;
                r ^= r >> 7;
                r ^= r << 17;
                (r >> 20) as usize % n
            };
            let mut put: Vec<Commit> = Vec::new();
            // the record a restore goes back to, and the rows a merge brings
            let (mut saved, mut rows) = (Vec::new(), Vec::new());
            // counts a new day left stale are made anew at a field's start alone
            both.iter_mut().for_each(|l| l.settles = seed % 2 == 0);
            for step in 0..150 {
                let (what, w, x, how) = (below(52), READINGS[below(11)], READINGS[below(11)], below(8));
                let which = below(6);
                let mut one = None;
                let was = both[0].counts.rebuilt;
                let back = (what < 12 && !put.is_empty()).then(|| {
                    let at = put.len().saturating_sub(1 + which);
                    put.drain(at..(at + 1 + how / 6).min(put.len())).rev().collect::<Vec<_>>()
                });
                for (i, l) in both.iter_mut().enumerate() {
                    let at = || Code::new(u16s(kinds::FULL), u16s("a"));
                    let last = put.last().map(|c| c.seq);
                    l.clock.0.fetch_add(60_000, Ordering::SeqCst);
                    match what {
                        0..12 => {
                            if let Some(back) = &back {
                                // one a restore or a rewrite put out of reach is not
                                let done = match &back[..] {
                                    [c] => l.log.undo(c.seq),
                                    all => {
                                        let mut any = false;
                                        l.log.undo_all(all, &mut |undone| any |= undone);
                                        any
                                    }
                                };
                                l.told();
                                if done && i == 1 {
                                    l.counts.rebuild(&mut l.model, l.log.state());
                                }
                            }
                        }
                        12 if how == 0 => l.forget(w.0),
                        13 => l.log.pin(&at(), &u16s(w.0), &u16s(w.1), how % 2 == 0),
                        14 => {
                            let words = [w, ("解你", "jie ni")].map(|(t, r)| Incoming {
                                text: u16s(t),
                                reading: u16s(r),
                                frequency: None,
                            });
                            l.log.imports(plan(step + 1, &u16s("a.txt"), 20000, &words, &mut |_, _| false));
                        }
                        15 => drop(l.log.event(|_, _| LearnRecord::ImportUndo { batch: step - 5 })),
                        16 if how == 0 => l.days(1),
                        17 => drop(l.model.list_by_hand(&read(w.0, w.1))),
                        18 => l.model.unlist_by_hand(&read(w.0, w.1)),
                        19 => drop(l.model.block(&read(w.0, w.1))),
                        20 if how == 0 => l.reads_again(10 * which as i32),
                        22 if how < 2 => {
                            let now = l.log.state();
                            rows = now.snapshot(now.last_minute);
                            rows.retain(|r| {
                                use LearnRecord::*;
                                matches!(r, WordUseRow { .. } | MineRow { .. } | PairRow { .. } | PhraseRow { .. })
                            });
                            let mut keep = |log: &[u8], _: &mut Vec<u8>| {
                                saved = log.to_vec();
                                false
                            };
                            l.log.rewrite(&mut keep).expect("read");
                        }
                        22 if how == 2 && !saved.is_empty() => drop(l.log.replace(saved.clone()).expect("restored")),
                        22 if how == 3 => drop(l.log.absorb(&rows)),
                        22 if how < 6 => {
                            let mut same = |log: &[u8], to: &mut Vec<u8>| {
                                to.extend_from_slice(log);
                                true
                            };
                            l.log.rewrite(&mut same).expect("rewritten");
                        }
                        21 => drop(l.log.record_english(&u16s("a"), &u16s("word"), &u16s("word"), 0)),
                        40 if how < 2 => l.log.delete_all(&[u16s(w.0), u16s(x.0)]),
                        41 => l.log.forget_phrase(&u16s(&format!("{}{}", w.0, x.0))),
                        42 => l.log.make_mine(&u16s(w.0), &u16s(w.1)),
                        43 if how % 2 == 0 => l.log.make_mine_of_run(&u16s(w.0), &u16s(w.1), last),
                        43 => l.log.run_typed(u16s(w.0), last),
                        44 => l.model.unlist(&read(w.0, w.1)),
                        45 => l.model.unblock(&read(w.0, w.1)),
                        46 => l.log.demote(&at(), &u16s(w.0), &u16s(w.1), how % 2 == 0),
                        47 => l.counts.settle(&mut l.model, l.log.state()),
                        _ => {
                            let kind = [WUBI, kinds::HANDWRITING, kinds::PREDICTION].get(how).copied();
                            let (unread, kind) = (kind.is_some(), kind.unwrap_or(kinds::FULL));
                            let word = |(t, r): (&str, &str)| Word::new(u16s(t), u16s(if unread { "" } else { r }));
                            let list = if how < 4 { vec![word(w)] } else { vec![word(w), word(x)] };
                            let made = how % 3 == 1;
                            let row = Row {
                                flags: Row::PICK | Row::WHOLE | if made { Row::CORRECTED } else { 0 },
                                words: Words::new(list),
                                origin: if made { Row::NONE } else { Row::DICTIONARY },
                                prev: u16s(if which == 0 { "" } else { READINGS[which + 1].0 }),
                                ..row(kind, w.0, w.1, "")
                            };
                            // a second row after the first, or a 联想 pick's whole phrase
                            let after =
                                Row { words: Words::new(vec![word(x)]), prev: row.words.text.clone(), ..row.clone() };
                            let whole = if kind == kinds::PREDICTION { [w.0, x.0].concat() } else { String::new() };
                            let rows = if which % 3 == 0 { vec![row, after] } else { vec![row] };
                            one = l.log.record(rows, &[], &u16s(&whole));
                        }
                    }
                    l.told();
                }
                put.extend(one);
                if back.is_some() {
                    taken += 1;
                    rebuilt += both[0].counts.rebuilt - was;
                }
                let [a, b] = &both;
                assert_eq!(everything(a), everything(b), "seed {seed} step {step}: {what} {w:?} {x:?} {how}");
            }
        }
        assert!(rebuilt * 4 < taken, "{rebuilt} of {taken} counted all anew");
    }
}

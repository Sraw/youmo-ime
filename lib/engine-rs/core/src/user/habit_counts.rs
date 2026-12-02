// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Entry, UserModel};
use crate::data::NO_WORD;
use crate::learn::imported::syllables_of;
use crate::learn::state::{Counted, PairKey, WINDOW, heard};
use crate::learn::{Changes, Commit, DayCounts, LearnState, Word};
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
        self.pinned(user, state);
    }

    // pinned words count as typed at their pinned readings for good
    fn pinned(&mut self, user: &mut UserModel, state: &LearnState) {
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

fn from(state: &LearnState) -> i32 {
    state.day - WINDOW + 1
}

fn phrase(user: &mut UserModel, text: &[u16], c: Option<&Counted>) {
    user.continuations.set(text, c.map_or(0, |c| c.count), c.map_or(0, |c| c.last_day), PAIRS);
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::record::{LearnRecord, Word};
use crate::pinyin::syllables;
use crate::text::{Text, lossy};
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;

/// A batch (`ImportedWords.Batch`): its source file, the calendar day it came in, how many words it brought.
#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    pub id: i32,
    pub file: Text,
    pub local_day: i32,
    pub count: i32,
}

const NO_BATCH: i32 = -1;

/// Words imported from other input methods' lists, as the learning record has them (`ImportedWords`): each word a
/// place (the user model's id), kept marked gone when removed till the record is reread. A clone shares the words:
/// the state and the user model both hold them, and 100 000 twice was a third of a phone keyboard's memory.
#[derive(Clone, Default)]
pub struct ImportedWords {
    batch_map: HashMap<i32, Batch>,
    undone: HashMap<i32, Batch>,
    words: Arc<Words>,
    /// Live words, every reading.
    pub size: i32,
    pub version: i32,
    pub grown: i32,
    pub last_id: i32,
}

/// The places' words, end to end: an allocation for each text and reading took three times as much.
#[derive(Clone, Default)]
struct Words {
    letters: Vec<u16>,
    letters_to: Vec<u32>,
    syllables: Vec<i32>,
    syllables_to: Vec<u32>,
    batch_of: Vec<i32>,
    order_of: Vec<i32>,
    gone: Vec<bool>,
    // a text's other readings, after its first place
    next_same: Vec<i32>,
    // each text's first place, at its hash's slot or the next free one (-1); at most half full
    first: Vec<i32>,
    texts: usize,
    hasher: RandomState,
}

fn span<'a, T>(all: &'a [T], to: &[u32], place: usize) -> &'a [T] {
    let from = if place == 0 { 0 } else { to[place - 1] as usize };
    &all[from..to[place] as usize]
}

impl Words {
    fn places(&self) -> usize {
        self.gone.len()
    }

    fn text(&self, place: usize) -> &[u16] {
        span(&self.letters, &self.letters_to, place)
    }

    fn syllables(&self, place: usize) -> &[i32] {
        span(&self.syllables, &self.syllables_to, place)
    }

    /// [text]'s slot in [first](Self::first), or the free one it would take; not for no slots.
    fn slot(&self, text: &[u16]) -> usize {
        let mask = self.first.len() - 1;
        let mut at = self.hasher.hash_one(text) as usize & mask;
        while self.first[at] >= 0 && self.text(self.first[at] as usize) != text {
            at = (at + 1) & mask;
        }
        at
    }

    /// -1 if none.
    fn first(&self, text: &[u16]) -> i32 {
        if self.first.is_empty() { -1 } else { self.first[self.slot(text)] }
    }

    fn append(&mut self, text: &[u16], read: &[i32]) -> usize {
        let place = self.places();
        self.letters.extend(text);
        self.letters_to.push(self.letters.len() as u32);
        self.syllables.extend(read);
        self.syllables_to.push(self.syllables.len() as u32);
        self.batch_of.push(0);
        self.order_of.push(0);
        self.gone.push(false);
        if 2 * (self.texts + 1) > self.first.len() {
            let more = vec![-1; (2 * self.first.len()).max(16)];
            for head in std::mem::replace(&mut self.first, more).into_iter().filter(|&p| p >= 0) {
                let slot = self.slot(self.text(head as usize));
                self.first[slot] = head;
            }
        }
        let slot = self.slot(text);
        let head = self.first[slot];
        if head >= 0 {
            // after the text's first: lookups start there
            self.next_same.push(self.next_same[head as usize]);
            self.next_same[head as usize] = place as i32;
        } else {
            self.next_same.push(-1);
            self.first[slot] = place as i32;
            self.texts += 1;
        }
        place
    }
}

/// Syllable ids of a space-separated reading; None if not one.
pub fn syllables_of(reading: &[u16]) -> Option<Vec<i32>> {
    if reading.is_empty() {
        return None;
    }
    let ids: Vec<i32> = reading.split(|&c| c == b' ' as u16).map(|p| syllables().id(&lossy(p))).collect();
    ids.iter().all(|&s| s >= 0).then_some(ids)
}

/// Syllables space-separated (`Syllables.spelled`).
pub fn spelled(ids: &[i32]) -> Text {
    let mut out = Text::new();
    for (i, &s) in ids.iter().enumerate() {
        if i > 0 {
            out.push(b' ' as u16);
        }
        out.extend(syllables().spelling(s).encode_utf16());
    }
    out
}

impl ImportedWords {
    pub fn new() -> Self {
        ImportedWords::default()
    }

    /// Every word put in since this record was read, gone ones too.
    pub fn places(&self) -> usize {
        self.words.places()
    }

    pub fn batches(&self) -> Vec<Batch> {
        let mut b: Vec<Batch> = self.batch_map.values().cloned().collect();
        b.sort_by_key(|b| b.id);
        b
    }

    pub fn is_empty(&self) -> bool {
        self.batch_map.is_empty() && self.size == 0
    }

    pub fn text(&self, place: usize) -> &[u16] {
        self.words.text(place)
    }

    pub fn syllables(&self, place: usize) -> &[i32] {
        self.words.syllables(place)
    }

    pub fn reading(&self, place: usize) -> Text {
        spelled(self.syllables(place))
    }

    pub fn batch(&self, place: usize) -> i32 {
        self.words.batch_of[place]
    }

    pub fn order_in_batch(&self, place: usize) -> i32 {
        self.words.order_of[place]
    }

    /// Not undone nor forgotten.
    pub fn has(&self, place: i32) -> bool {
        place >= 0 && (place as usize) < self.places() && !self.words.gone[place as usize]
    }

    /// -1 if none.
    pub fn find(&self, text: &[u16], syllables: &[i32]) -> i32 {
        self.find_in(text, syllables, true)
    }

    pub fn has_reading(&self, text: &[u16], reading: &[u16]) -> bool {
        syllables_of(reading).is_some_and(|s| self.find(text, &s) >= 0)
    }

    /// Readings still imported.
    pub fn places_of(&self, text: &[u16]) -> Vec<usize> {
        let mut out = Vec::new();
        let mut p = self.words.first(text);
        while p >= 0 {
            if !self.words.gone[p as usize] {
                out.push(p as usize);
            }
            p = self.words.next_same[p as usize];
        }
        out
    }

    /// Its batch, then its place there, over its earliest reading; -1 if none.
    pub fn order(&self, text: &[u16]) -> i64 {
        self.places_of(text).into_iter().map(|p| self.place_order(p)).min().unwrap_or(-1)
    }

    pub fn place_order(&self, place: usize) -> i64 {
        ((self.words.batch_of[place] as i64) << 32) | (self.words.order_of[place] as i64)
    }

    /// An import record, or a snapshot row of one; whether the words changed.
    pub fn apply(&mut self, record: &LearnRecord) -> bool {
        use LearnRecord::*;
        match record {
            ImportBatch { id, file, local_day, count } | BatchRow { id, file, local_day, count } => {
                self.put_batch(Batch { id: *id, file: file.clone(), local_day: *local_day, count: *count })
            }
            Imported { batch, order, text, reading } | ImportedRow { batch, order, text, reading } => {
                self.add(*batch, *order, text, reading)
            }
            ImportUndo { batch } => self.drop_batch(*batch),
            _ => false,
        }
    }

    fn put_batch(&mut self, batch: Batch) -> bool {
        let id = batch.id;
        self.batch_map.insert(id, batch);
        self.undone.remove(&id);
        self.last_id = self.last_id.max(id);
        false
    }

    fn add(&mut self, batch: i32, order: i32, text: &[u16], reading: &[u16]) -> bool {
        // a word of a batch not (or no longer) there is not taken: its undo was written first
        if !self.batch_map.contains_key(&batch) || text.is_empty() {
            return false;
        }
        let Some(read) = syllables_of(reading) else { return false };
        let known = self.find_in(text, &read, false);
        if known >= 0 && !self.words.gone[known as usize] {
            return false;
        }
        let words = Arc::make_mut(&mut self.words);
        let place = if known >= 0 { known as usize } else { words.append(text, &read) };
        words.gone[place] = false;
        words.batch_of[place] = batch;
        words.order_of[place] = order;
        self.size += 1;
        self.version += 1;
        self.grown += 1;
        true
    }

    fn drop_batch(&mut self, id: i32) -> bool {
        self.last_id = self.last_id.max(id);
        let Some(b) = self.batch_map.remove(&id) else { return false };
        self.undone.insert(id, b);
        let mut changed = false;
        for p in 0..self.places() {
            if self.words.batch_of[p] == id && !self.words.gone[p] {
                self.take(p);
                changed = true;
            }
        }
        changed
    }

    /// In every reading; whether it was imported.
    pub fn forget(&mut self, text: &[u16]) -> bool {
        let out = self.places_of(text);
        for &p in &out {
            self.take(p);
            Arc::make_mut(&mut self.words).batch_of[p] = NO_BATCH;
        }
        !out.is_empty()
    }

    fn take(&mut self, place: usize) {
        Arc::make_mut(&mut self.words).gone[place] = true;
        self.size -= 1;
        self.version += 1;
    }

    /// Becomes [now] (the record reread), each word keeping its place here (`takeFrom`).
    pub fn take_from(&mut self, now: &ImportedWords, end_undo: bool) {
        for p in 0..self.places() {
            if !self.words.gone[p] {
                self.take(p);
            }
        }
        self.batch_map.clear();
        for b in now.batches() {
            self.put_batch(b);
        }
        for p in now.live_places(None) {
            self.add(now.batch(p), now.order_in_batch(p), now.text(p), &now.reading(p));
        }
        self.last_id = self.last_id.max(now.last_id);
        if end_undo {
            self.undone.clear();
        } else {
            self.undone.retain(|k, _| now.undone.contains_key(k));
        }
    }

    /// Of [batch] alone if given, in place order.
    pub fn live_places(&self, batch: Option<i32>) -> Vec<usize> {
        (0..self.places())
            .filter(|&p| !self.words.gone[p] && batch.is_none_or(|b| self.words.batch_of[p] == b))
            .collect()
    }

    /// As snapshot rows, each to [row]: batches by id, then words by batch and place.
    pub fn rows(&self, row: &mut dyn FnMut(LearnRecord)) {
        for b in self.batches() {
            row(LearnRecord::BatchRow { id: b.id, file: b.file, local_day: b.local_day, count: b.count });
        }
        let mut all = self.live_places(None);
        all.sort_by(|&a, &b| {
            (self.batch(a), self.order_in_batch(a), self.text(a))
                .cmp(&(self.batch(b), self.order_in_batch(b), self.text(b)))
                .then_with(|| self.reading(a).cmp(&self.reading(b)))
        });
        for p in all {
            row(LearnRecord::ImportedRow {
                batch: self.batch(p),
                order: self.order_in_batch(p),
                text: self.text(p).to_vec(),
                reading: self.reading(p),
            });
        }
    }

    /// The records that restore [batch] as its undo removed it, minus words forgotten or re-imported since.
    pub fn restore(&self, batch: i32) -> Vec<LearnRecord> {
        let Some(b) = self.undone.get(&batch) else { return Vec::new() };
        let mut words: Vec<usize> = (0..self.places())
            .filter(|&p| {
                self.words.gone[p] && self.words.batch_of[p] == batch && self.find(self.text(p), self.syllables(p)) < 0
            })
            .collect();
        if words.is_empty() {
            return Vec::new();
        }
        words.sort_by_key(|&p| self.words.order_of[p]);
        let mut out =
            vec![LearnRecord::ImportBatch { id: b.id, file: b.file.clone(), local_day: b.local_day, count: b.count }];
        for p in words {
            out.push(LearnRecord::Imported {
                batch: b.id,
                order: self.words.order_of[p],
                text: self.text(p).to_vec(),
                reading: self.reading(p),
            });
        }
        out
    }

    fn find_in(&self, text: &[u16], read: &[i32], live: bool) -> i32 {
        let mut p = self.words.first(text);
        while p >= 0 {
            if (!live || !self.words.gone[p as usize]) && self.syllables(p as usize) == read {
                return p;
            }
            p = self.words.next_same[p as usize];
        }
        -1
    }
}

/// A word an import brings (`ImportedWords.Incoming`): [reading] spelt syllables space-separated.
pub struct Incoming {
    pub text: Text,
    pub reading: Text,
    pub frequency: Option<f64>,
}

/// The records importing [words] of [file] on [local_day] as batch [id] (`ImportedWords.plan`).
pub fn plan(
    id: i32,
    file: &[u16],
    local_day: i32,
    words: &[Incoming],
    known: &mut dyn FnMut(&[u16], &[u16]) -> bool,
) -> Vec<LearnRecord> {
    let mut seen = HashSet::new();
    let mut kept: Vec<(usize, &Incoming)> = Vec::new();
    for (i, w) in words.iter().enumerate() {
        if !w.text.is_empty()
            && seen.insert(Word::new(w.text.clone(), w.reading.clone()))
            && !known(&w.text, &w.reading)
        {
            kept.push((i, w));
        }
    }
    if kept.is_empty() {
        return Vec::new();
    }
    // by frequency, higher first (none lowest), then by place: Double's compareTo, NaN highest
    kept.sort_by(|a, b| {
        let f = |w: &Incoming| w.frequency.unwrap_or(f64::NEG_INFINITY);
        java_double_cmp(f(b.1), f(a.1)).then(a.0.cmp(&b.0))
    });
    let mut out = vec![LearnRecord::ImportBatch { id, file: file.to_vec(), local_day, count: kept.len() as i32 }];
    for (order, (_, w)) in kept.into_iter().enumerate() {
        out.push(LearnRecord::Imported {
            batch: id,
            order: order as i32,
            text: w.text.clone(),
            reading: w.reading.clone(),
        });
    }
    out
}

/// `Double.compareTo`: -0.0 below 0.0, every NaN one value above all.
pub fn java_double_cmp(a: f64, b: f64) -> std::cmp::Ordering {
    let canon = |x: f64| if x.is_nan() { f64::NAN } else { x };
    canon(a).total_cmp(&canon(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::u16s;

    fn imported(order: i32, text: &str, reading: &str) -> LearnRecord {
        LearnRecord::Imported { batch: 1, order, text: u16s(text), reading: u16s(reading) }
    }

    #[test]
    fn a_clone_shares_the_words_till_one_of_them_changes() {
        let mut words = ImportedWords::new();
        words.apply(&LearnRecord::ImportBatch { id: 1, file: u16s("a"), local_day: 1, count: 3 });
        for (i, (text, reading)) in [("行", "xing"), ("行", "hang"), ("行", "heng"), ("好", "hao")].iter().enumerate()
        {
            assert!(words.apply(&imported(i as i32, text, reading)));
        }
        // the first place, then the last put in first, as Kotlin's
        assert_eq!(vec![0, 2, 1], words.places_of(&u16s("行")));
        let held = words.clone();
        assert!(!words.forget(&u16s("没")));
        assert!(!words.apply(&imported(9, "好", "hao")));
        assert!(!words.apply(&LearnRecord::ImportUndo { batch: 7 }));
        assert!(Arc::ptr_eq(&words.words, &held.words));
        assert!(words.forget(&u16s("行")));
        assert_eq!((1, 4), (words.live_places(None).len(), held.live_places(None).len()));
        assert_eq!(vec![0, 2, 1], held.places_of(&u16s("行")));
    }

    #[test]
    fn every_text_is_found_as_the_slots_grow() {
        let mut words = ImportedWords::new();
        assert_eq!(-1, words.find(&u16s("0"), &[1]));
        words.apply(&LearnRecord::ImportBatch { id: 1, file: Text::new(), local_day: 1, count: 5000 });
        for i in 0..5000 {
            assert!(words.apply(&imported(i, &i.to_string(), "hao")));
        }
        let hao = syllables_of(&u16s("hao")).unwrap();
        for i in 0..5000 {
            assert_eq!(i, words.find(&u16s(&i.to_string()), &hao));
        }
        assert!(words.places_of(&u16s("5000")).is_empty());
    }
}

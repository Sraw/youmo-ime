// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::record::{LearnRecord, Word};
use crate::pinyin::syllables;
use crate::text::{Text, lossy};
use std::collections::{HashMap, HashSet};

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
/// place (the user model's id), kept marked gone when removed till the record is reread.
#[derive(Clone, Default)]
pub struct ImportedWords {
    batch_map: HashMap<i32, Batch>,
    undone: HashMap<i32, Batch>,
    texts: Vec<Text>,
    syllables: Vec<Vec<i32>>,
    batch_of: Vec<i32>,
    order_of: Vec<i32>,
    gone: Vec<bool>,
    // a text's first place; its other readings follow by next_same
    first: HashMap<Text, usize>,
    next_same: Vec<i32>,
    /// Live words, every reading.
    pub size: i32,
    pub version: i32,
    pub grown: i32,
    pub last_id: i32,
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
        self.texts.len()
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
        &self.texts[place]
    }

    pub fn syllables(&self, place: usize) -> &[i32] {
        &self.syllables[place]
    }

    pub fn reading(&self, place: usize) -> Text {
        spelled(&self.syllables[place])
    }

    pub fn batch(&self, place: usize) -> i32 {
        self.batch_of[place]
    }

    pub fn order_in_batch(&self, place: usize) -> i32 {
        self.order_of[place]
    }

    /// Not undone nor forgotten.
    pub fn has(&self, place: i32) -> bool {
        place >= 0 && (place as usize) < self.places() && !self.gone[place as usize]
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
        let mut p = self.first.get(text).map(|&p| p as i32).unwrap_or(-1);
        while p >= 0 {
            if !self.gone[p as usize] {
                out.push(p as usize);
            }
            p = self.next_same[p as usize];
        }
        out
    }

    /// Its batch, then its place there, over its earliest reading; -1 if none.
    pub fn order(&self, text: &[u16]) -> i64 {
        self.places_of(text).into_iter().map(|p| self.place_order(p)).min().unwrap_or(-1)
    }

    pub fn place_order(&self, place: usize) -> i64 {
        ((self.batch_of[place] as i64) << 32) | (self.order_of[place] as i64)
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
        if known >= 0 && !self.gone[known as usize] {
            return false;
        }
        let place = if known >= 0 { known as usize } else { self.append(text, read) };
        self.gone[place] = false;
        self.batch_of[place] = batch;
        self.order_of[place] = order;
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
            if self.batch_of[p] == id && !self.gone[p] {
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
            self.batch_of[p] = NO_BATCH;
        }
        !out.is_empty()
    }

    fn take(&mut self, place: usize) {
        self.gone[place] = true;
        self.size -= 1;
        self.version += 1;
    }

    /// Becomes [now] (the record reread), each word keeping its place here (`takeFrom`).
    pub fn take_from(&mut self, now: &ImportedWords, end_undo: bool) {
        for p in 0..self.places() {
            if !self.gone[p] {
                self.take(p);
            }
        }
        self.batch_map.clear();
        for b in now.batches() {
            self.put_batch(b);
        }
        for p in now.live_places(None) {
            self.add(now.batch_of[p], now.order_of[p], &now.texts[p], &now.reading(p));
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
        (0..self.places()).filter(|&p| !self.gone[p] && batch.is_none_or(|b| self.batch_of[p] == b)).collect()
    }

    /// As snapshot rows: batches by id, then words by batch and place.
    pub fn rows(&self) -> Vec<LearnRecord> {
        let mut out: Vec<LearnRecord> = self
            .batches()
            .into_iter()
            .map(|b| LearnRecord::BatchRow { id: b.id, file: b.file, local_day: b.local_day, count: b.count })
            .collect();
        let mut all: Vec<(i32, i32, Text, Text)> = self
            .live_places(None)
            .into_iter()
            .map(|p| (self.batch_of[p], self.order_of[p], self.texts[p].clone(), self.reading(p)))
            .collect();
        all.sort();
        out.extend(all.into_iter().map(|(batch, order, text, reading)| LearnRecord::ImportedRow {
            batch,
            order,
            text,
            reading,
        }));
        out
    }

    /// The records that restore [batch] as its undo removed it, minus words forgotten or re-imported since.
    pub fn restore(&self, batch: i32) -> Vec<LearnRecord> {
        let Some(b) = self.undone.get(&batch) else { return Vec::new() };
        let mut words: Vec<usize> = (0..self.places())
            .filter(|&p| self.gone[p] && self.batch_of[p] == batch && self.find(&self.texts[p], &self.syllables[p]) < 0)
            .collect();
        if words.is_empty() {
            return Vec::new();
        }
        words.sort_by_key(|&p| self.order_of[p]);
        let mut out =
            vec![LearnRecord::ImportBatch { id: b.id, file: b.file.clone(), local_day: b.local_day, count: b.count }];
        for p in words {
            out.push(LearnRecord::Imported {
                batch: b.id,
                order: self.order_of[p],
                text: self.texts[p].clone(),
                reading: self.reading(p),
            });
        }
        out
    }

    fn find_in(&self, text: &[u16], read: &[i32], live: bool) -> i32 {
        let mut p = self.first.get(text).map(|&p| p as i32).unwrap_or(-1);
        while p >= 0 {
            if (!live || !self.gone[p as usize]) && self.syllables[p as usize] == read {
                return p;
            }
            p = self.next_same[p as usize];
        }
        -1
    }

    fn append(&mut self, text: &[u16], read: Vec<i32>) -> usize {
        let place = self.texts.len();
        self.texts.push(text.to_vec());
        self.syllables.push(read);
        self.batch_of.push(0);
        self.order_of.push(0);
        self.gone.push(false);
        match self.first.get(text) {
            // after the text's first: lookups start there
            Some(&head) => {
                self.next_same.push(self.next_same[head]);
                self.next_same[head] = place as i32;
            }
            None => {
                self.next_same.push(-1);
                self.first.insert(text.to_vec(), place);
            }
        }
        place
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

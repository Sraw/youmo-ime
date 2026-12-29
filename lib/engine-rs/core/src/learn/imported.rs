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
/// How often in all a word may be another batch's too; past it an import leaves out what an earlier one brought, and
/// undoing that one takes the word.
pub const MAX_SHARED: usize = 100_000;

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
    // the earliest batch there that has it; of one gone, the last that had
    batch_of: Vec<i32>,
    order_of: Vec<i32>,
    gone: Vec<bool>,
    // the other batches that have it, undone ones too: the first of them in [owners], or -1
    also: Vec<i32>,
    owners: Vec<Owner>,
    // a text's other readings, after its first place
    next_same: Vec<i32>,
    // each text's first place, at its hash's slot or the next free one (-1); at most half full
    first: Vec<i32>,
    texts: usize,
    hasher: RandomState,
}

/// Another batch that has a word.
#[derive(Clone)]
struct Owner {
    batch: i32,
    order: i32,
    // of the same word, or -1
    next: i32,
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

    fn others(&self, place: usize) -> impl Iterator<Item = usize> {
        let at = |i: i32| usize::try_from(i).ok();
        std::iter::successors(at(self.also[place]), move |&o| at(self.owners[o].next))
    }

    fn owner(&self, place: usize, batch: i32) -> Option<usize> {
        self.others(place).find(|&o| self.owners[o].batch == batch)
    }

    /// Another batch of [place]'s word; None past [MAX_SHARED].
    fn own(&mut self, place: usize, batch: i32, order: i32) -> Option<usize> {
        if let Some(o) = self.owner(place, batch) {
            return Some(o);
        }
        if self.owners.len() >= MAX_SHARED {
            return None;
        }
        self.owners.push(Owner { batch, order, next: self.also[place] });
        self.also[place] = self.owners.len() as i32 - 1;
        Some(self.owners.len() - 1)
    }

    fn make_first(&mut self, place: usize, owner: usize) {
        let o = &mut self.owners[owner];
        std::mem::swap(&mut self.batch_of[place], &mut o.batch);
        std::mem::swap(&mut self.order_of[place], &mut o.order);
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
        self.also.push(-1);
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

    /// The earliest there that has it.
    pub fn batch(&self, place: usize) -> i32 {
        self.words.batch_of[place]
    }

    pub fn order_in_batch(&self, place: usize) -> i32 {
        self.words.order_of[place]
    }

    // batches there that have [place]'s word besides its first
    fn others(&self, place: usize) -> impl Iterator<Item = &Owner> {
        self.words.others(place).map(|o| &self.words.owners[o]).filter(|o| self.batch_map.contains_key(&o.batch))
    }

    /// Whether another batch there has [place]'s word too: undoing its first leaves it.
    pub fn shared(&self, place: usize) -> bool {
        self.others(place).next().is_some()
    }

    /// How many more words may be another batch's too.
    pub fn room(&self) -> usize {
        MAX_SHARED.saturating_sub(self.words.owners.len())
    }

    /// The words [batch] has, another's first too, each with its place there; of one undone, those it had.
    pub fn of(&self, batch: i32) -> Vec<(usize, i32)> {
        let w = &*self.words;
        let order = |p: usize| match w.batch_of[p] == batch {
            true => Some(w.order_of[p]),
            false => w.owner(p, batch).map(|o| w.owners[o].order),
        };
        (0..self.places()).filter_map(|p| Some((p, order(p)?))).collect()
    }

    pub fn has_of(&self, batch: i32, text: &[u16], reading: &[u16]) -> bool {
        let place = syllables_of(reading).map_or(-1, |s| self.find(text, &s));
        place >= 0 && (self.batch(place as usize) == batch || self.others(place as usize).any(|o| o.batch == batch))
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
            return self.share(known as usize, batch, order);
        }
        let words = Arc::make_mut(&mut self.words);
        let place = if known >= 0 { known as usize } else { words.append(text, &read) };
        let was = words.batch_of[place];
        if known >= 0 && was != batch && was != NO_BATCH {
            // the undone one is put back with it by its own 撤销
            match words.owner(place, batch) {
                Some(o) => words.make_first(place, o),
                None => {
                    words.own(place, was, words.order_of[place]);
                }
            }
        }
        words.gone[place] = false;
        words.batch_of[place] = batch;
        words.order_of[place] = order;
        self.size += 1;
        self.version += 1;
        self.grown += 1;
        true
    }

    // [batch] has the word at [place] too; whether that changed the word itself
    fn share(&mut self, place: usize, batch: i32, order: i32) -> bool {
        let first = self.words.batch_of[place];
        if batch == first || self.words.owner(place, batch).is_none() && self.room() == 0 {
            return false;
        }
        let words = Arc::make_mut(&mut self.words);
        let Some(o) = words.own(place, batch, order) else { return false };
        if batch < first {
            words.make_first(place, o);
            self.version += 1;
        }
        batch < first
    }

    fn drop_batch(&mut self, id: i32) -> bool {
        self.last_id = self.last_id.max(id);
        let Some(b) = self.batch_map.remove(&id) else { return false };
        self.undone.insert(id, b);
        let mut changed = false;
        for p in 0..self.places() {
            if self.words.batch_of[p] == id && !self.words.gone[p] {
                let there = |&o: &usize| self.batch_map.contains_key(&self.words.owners[o].batch);
                match self.words.others(p).filter(there).min_by_key(|&o| self.words.owners[o].batch) {
                    Some(o) => {
                        Arc::make_mut(&mut self.words).make_first(p, o);
                        self.version += 1;
                    }
                    None => self.take(p),
                }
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
            let words = Arc::make_mut(&mut self.words);
            words.batch_of[p] = NO_BATCH;
            words.also[p] = -1;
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
        let words = Arc::make_mut(&mut self.words);
        words.owners.clear();
        words.also.fill(-1);
        if end_undo {
            words.batch_of.fill(NO_BATCH);
        }
        self.batch_map.clear();
        for b in now.batches() {
            self.put_batch(b);
        }
        for p in now.live_places(None) {
            let (text, reading) = (now.text(p), now.reading(p));
            self.add(now.batch(p), now.order_in_batch(p), text, &reading);
            for o in now.others(p) {
                self.add(o.batch, o.order, text, &reading);
            }
        }
        self.last_id = self.last_id.max(now.last_id);
        if end_undo {
            self.undone.clear();
        } else {
            self.undone.retain(|k, _| now.undone.contains_key(k));
        }
    }

    /// Of [batch] alone if given, a word of more only its earliest's, in place order.
    pub fn live_places(&self, batch: Option<i32>) -> Vec<usize> {
        (0..self.places())
            .filter(|&p| !self.words.gone[p] && batch.is_none_or(|b| self.words.batch_of[p] == b))
            .collect()
    }

    /// As snapshot rows, each to [row]: batches by id, then words by batch and place, one a batch that has it.
    pub fn rows(&self, row: &mut dyn FnMut(LearnRecord)) {
        for b in self.batches() {
            row(LearnRecord::BatchRow { id: b.id, file: b.file, local_day: b.local_day, count: b.count });
        }
        let mut all: Vec<(i32, i32, usize)> = Vec::new();
        for p in self.live_places(None) {
            all.push((self.batch(p), self.order_in_batch(p), p));
            all.extend(self.others(p).map(|o| (o.batch, o.order, p)));
        }
        all.sort_by(|&(b1, o1, p1), &(b2, o2, p2)| {
            (b1, o1, self.text(p1)).cmp(&(b2, o2, self.text(p2))).then_with(|| self.reading(p1).cmp(&self.reading(p2)))
        });
        for (batch, order, p) in all {
            row(LearnRecord::ImportedRow { batch, order, text: self.text(p).to_vec(), reading: self.reading(p) });
        }
    }

    /// The records that restore [batch] as its undo removed it, minus words forgotten since.
    pub fn restore(&self, batch: i32) -> Vec<LearnRecord> {
        let Some(b) = self.undone.get(&batch) else { return Vec::new() };
        let mut words = self.of(batch);
        if words.is_empty() {
            return Vec::new();
        }
        words.sort_by_key(|&(_, order)| order);
        let mut out =
            vec![LearnRecord::ImportBatch { id: b.id, file: b.file.clone(), local_day: b.local_day, count: b.count }];
        for (p, order) in words {
            out.push(LearnRecord::Imported {
                batch: b.id,
                order,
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

    fn batch(id: i32, file: &str, words: &[&str]) -> Vec<LearnRecord> {
        let words = words.iter().enumerate().map(|(i, w)| LearnRecord::Imported {
            batch: id,
            order: i as i32,
            text: u16s(w),
            reading: u16s("hao"),
        });
        let count = words.len() as i32;
        [LearnRecord::ImportBatch { id, file: u16s(file), local_day: 1, count }].into_iter().chain(words).collect()
    }

    fn put(words: &mut ImportedWords, records: &[LearnRecord]) {
        for r in records {
            words.apply(r);
        }
    }

    fn rows(words: &ImportedWords) -> Vec<LearnRecord> {
        let mut out = Vec::new();
        words.rows(&mut |r| out.push(r));
        out
    }

    #[test]
    fn a_word_goes_with_the_last_batch_that_has_it() {
        let undo = |batch| LearnRecord::ImportUndo { batch };
        let of = |w: &ImportedWords, text: &str| w.order(&u16s(text));
        let mut words = ImportedWords::new();
        for (id, texts) in [(1, vec!["甲", "共"]), (2, vec!["共", "乙"]), (3, vec!["共"])] {
            put(&mut words, &batch(id, "a", &texts));
        }
        assert_eq!((words.size, of(&words, "共")), (3, (1 << 32) + 1));
        // a snapshot of it is the same words
        let mut read = ImportedWords::new();
        put(&mut read, &rows(&words));
        assert_eq!((rows(&words).len(), rows(&read)), (3 + 5, rows(&words)));
        for w in [&mut words, &mut read] {
            // the second first, then the first: the third has it still
            put(w, &[undo(2), undo(1)]);
            assert_eq!((w.size, of(w, "共"), of(w, "甲"), of(w, "乙")), (1, 3 << 32, -1, -1));
            // each back with all it had, the earliest first again
            put(w, &w.restore(2));
            assert_eq!((w.size, of(w, "共")), (2, 2 << 32));
            put(w, &w.restore(1));
            assert_eq!((w.size, of(w, "共")), (3, (1 << 32) + 1));
            put(w, &[undo(1), undo(3), undo(2)]);
            assert_eq!(w.size, 0);
            put(w, &w.restore(3));
            put(w, &w.restore(1));
            assert_eq!((w.size, of(w, "共")), (2, (1 << 32) + 1));
            // deleted by the user, no batch has it nor brings it back
            assert!(w.forget(&u16s("共")));
            put(w, &[undo(1)]);
            assert_eq!((w.size, w.restore(1).len(), w.restore(2).len()), (0, 2, 2));
        }
    }

    #[test]
    fn past_the_most_shared_a_word_is_its_first_batchs_alone() {
        let all: Vec<String> = (0..=MAX_SHARED).map(|i| i.to_string()).collect();
        let all: Vec<&str> = all.iter().map(String::as_str).collect();
        let mut words = ImportedWords::new();
        put(&mut words, &batch(1, "a", &all));
        assert_eq!(words.room(), MAX_SHARED);
        put(&mut words, &batch(2, "b", &all));
        assert_eq!((words.room(), words.of(2).len()), (0, MAX_SHARED));
        put(&mut words, &[LearnRecord::ImportUndo { batch: 1 }]);
        assert_eq!((words.size as usize, words.order(&u16s(all[MAX_SHARED]))), (MAX_SHARED, -1));
        assert_eq!(words.restore(1).len(), 1 + all.len());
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

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's English words and pairs as `learn.log`'s EN_COMMIT records (`EnglishUser`).

use crate::data::java_min0;
use crate::learn::clock::SystemClock;
use crate::learn::log::{LearnLog, LogOptions};
use crate::learn::record::en_word;
use crate::learn::state::{LearnState, WINDOW};
use crate::text::Text;
use crate::util::LinkedMap;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// `EnglishUser.ADDED_COUNT`: a word added by hand counts as this many uses at least.
pub const ADDED_COUNT: f32 = 2.0;
const UNSEEN: f32 = 20.0;
const PRIOR: f32 = 2.0;
const WEIGHT: f32 = 0.1;

#[derive(Default)]
struct Known {
    counts: HashMap<Text, f32>,
    pairs: HashMap<Text, HashMap<Text, f32>>,
    kept: HashSet<Text>,
    added: HashSet<Text>,
    total: f32,
}

/// The user's English words and pairs (`EnglishUser`), kept in `learn.log` so undo, clearing and backups cover
/// English as pinyin. Counts are uses in the last 30 typing days. Words whose correction was taken back or added by
/// hand are never corrected, surviving 清空学到的 till 恢复 or [forget](Self::forget). Without a log nothing is
/// learned.
pub struct EnglishUser {
    log: Option<Arc<Mutex<LearnLog>>>,
    known: RefCell<Rc<Known>>,
    // the log's writing, English version and day the counts were made at
    known_at: Cell<Option<(i64, i64, i32)>>,
    changed: Cell<i32>,
}

impl EnglishUser {
    pub fn new(log: Option<Arc<Mutex<LearnLog>>>) -> Self {
        EnglishUser {
            log,
            known: RefCell::new(Rc::new(Known::default())),
            known_at: Cell::new(None),
            changed: Cell::new(0),
        }
    }

    /// `EnglishUser.OFF`: learns nothing.
    pub fn off() -> Self {
        Self::new(None)
    }

    /// `EnglishUser()`: learning in memory alone.
    pub fn in_memory() -> Self {
        let log = LearnLog::new(None, Arc::new(SystemClock { offset: 0 }), LogOptions::default());
        Self::new(Some(Arc::new(Mutex::new(log))))
    }

    pub fn learns(&self) -> bool {
        self.log.is_some()
    }

    fn log(&self) -> Option<std::sync::MutexGuard<'_, LearnLog>> {
        self.log.as_ref().map(|l| crate::learn::habits::lock(l))
    }

    /// Changes as the counted words change, so a cached copy knows it is stale.
    pub fn changes(&self) -> i32 {
        self.known();
        self.changed.get()
    }

    fn known(&self) -> Rc<Known> {
        let Some(log) = self.log() else { return self.known.borrow().clone() };
        let state = log.state();
        // English's own version: pinyin commits leave the maps as they are, and a rebuild walks every English pair
        let at = (log.rewrites(), state.english_version, state.day);
        if self.known_at.get() == Some(at) {
            return self.known.borrow().clone();
        }
        let made = Rc::new(make(state));
        drop(log);
        let old = self.known.replace(made.clone());
        if made.counts.len() != old.counts.len() || made.counts.keys().any(|k| !old.counts.contains_key(k)) {
            self.changed.set(self.changed.get() + 1);
        }
        self.known_at.set(Some(at));
        made
    }

    pub fn count(&self, word: &[u16]) -> f32 {
        self.known().counts.get(word).copied().unwrap_or(0.0)
    }

    pub fn never_corrected(&self, word: &[u16]) -> bool {
        self.known().kept.contains(word)
    }

    /// `neverCorrectedWords`, in no order.
    pub fn never_corrected_words(&self) -> Vec<Text> {
        self.known().kept.iter().cloned().collect()
    }

    /// `addedWords`, in no order.
    pub fn added_words(&self) -> Vec<Text> {
        self.known().added.iter().cloned().collect()
    }

    pub fn total(&self) -> f32 {
        self.known().total
    }

    /// `words`: the counted words, in no order.
    pub fn words(&self) -> Vec<Text> {
        self.known().counts.keys().cloned().collect()
    }

    /// `followers`: the words counted after [prev], sorted, so equal scores rank alike in both engines.
    pub fn followers(&self, prev: &[u16]) -> Vec<Text> {
        let mut out: Vec<Text> = self.known().pairs.get(prev).map(|p| p.keys().cloned().collect()).unwrap_or_default();
        out.sort();
        out
    }

    /// `commit`: the commit's number for [undo](Self::undo), or None if nothing learned.
    pub fn commit(&self, prev: Option<&[u16]>, word: &[u16], typed: &[u16], how: i32) -> Option<i64> {
        self.log()?.record_english(prev.unwrap_or(&[]), word, typed, how).map(|c| c.seq)
    }

    pub fn undo(&self, seq: i64) -> bool {
        self.log().is_some_and(|mut l| l.undo(seq))
    }

    pub fn add(&self, word: &[u16]) {
        if !self.known().added.contains(word)
            && let Some(mut log) = self.log()
        {
            log.add_english(word, true);
        }
    }

    /// `restoreCorrection` (恢复): corrected again, no longer added, its uses and pairs kept.
    pub fn restore_correction(&self, words: &[Text]) {
        if self.log.is_none() {
            return;
        }
        let kept = self.known();
        for word in distinct(words) {
            if kept.kept.contains(word) {
                self.log().expect("a log").correct_english(word);
            }
        }
    }

    pub fn forget(&self, word: &[u16]) {
        self.forget_all(&[word.to_vec()]);
    }

    pub fn forget_all(&self, words: &[Text]) {
        let Some(mut log) = self.log() else { return };
        for word in distinct(words) {
            if log.state().en_words.contains_key(word) {
                log.forget_english(word);
            }
        }
    }

    /// The user's chance of [word] after [prev] from counts alone, as pinyin's `UserModel.probability`.
    pub fn probability(&self, prev: Option<&[u16]>, word: &[u16]) -> f32 {
        let k = self.known();
        let Some(&count) = k.counts.get(word) else { return 0.0 };
        let alone = count / (k.total + UNSEEN);
        let before = prev.and_then(|p| k.counts.get(p)).copied().unwrap_or(0.0);
        if before == 0.0 {
            return alone;
        }
        let pair = prev.and_then(|p| k.pairs.get(p)).and_then(|m| m.get(word)).copied().unwrap_or(0.0);
        (pair + PRIOR * alone) / (before + PRIOR)
    }

    /// `score`: [base] with the user's chance mixed in, capped at 0.
    pub fn score(&self, base: f32, prev: Option<&[u16]>, word: &[u16]) -> f32 {
        let p = self.probability(prev, word);
        if p == 0.0 {
            return java_min0(base);
        }
        // Kotlin's Float pow and log10 go through double
        let raised = 10f64.powf(base as f64) as f32;
        java_min0(((raised + WEIGHT * p) as f64).log10() as f32)
    }
}

// `toSet()`: each once, first first
fn distinct(words: &[Text]) -> Vec<&Text> {
    let mut seen: LinkedMap<&Text, ()> = LinkedMap::new();
    for w in words {
        seen.insert(w, ());
    }
    seen.keys().copied().collect()
}

fn make(state: &LearnState) -> Known {
    let from = state.day - WINDOW + 1;
    let mut k = Known::default();
    for (word, w) in &state.en_words {
        let uses = w.uses.sum_from(from) as f32;
        let added = w.flags & en_word::ADDED != 0;
        if added {
            k.added.insert(word.clone());
        }
        if added || w.flags & en_word::NEVER_CORRECT != 0 {
            k.kept.insert(word.clone());
        }
        let count = if added { uses.max(ADDED_COUNT) } else { uses };
        if count > 0.0 {
            k.counts.insert(word.clone(), count);
        }
    }
    for ((prev, word), c) in &state.en_pairs {
        let n = (c.count as f32).min(k.counts.get(prev).copied().unwrap_or(0.0));
        if n > 0.0 && k.counts.contains_key(word) {
            k.pairs.entry(prev.clone()).or_default().insert(word.clone(), n);
        }
    }
    // whole counts: exact in any order
    k.total = k.counts.values().sum();
    k
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learn::record::EnCommit;
    use crate::text::u16s;

    // @Uat("EN-26")
    #[test]
    fn a_word_typed_twice_is_corrected_still_and_one_a_correction_was_taken_back_from_is_not() {
        let user = EnglishUser::in_memory();
        let teh = u16s("teh");
        for _ in 0..2 {
            user.commit(None, &teh, &teh, EnCommit::TYPED);
        }
        assert!(!user.never_corrected(&teh));
        user.commit(None, &teh, &teh, EnCommit::REVERTED);
        assert!(user.never_corrected(&teh));
    }
}

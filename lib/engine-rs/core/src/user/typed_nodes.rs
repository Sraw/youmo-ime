// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::bits::BitSet;
use super::dictionary_file::DictionaryFile;
use crate::data::PinyinDictionary;
use std::collections::HashMap;
use std::ops::Range;

/// The words typed or chosen, each to a visitor.
pub type TypedWords<'a> = dyn Fn(&mut dyn FnMut(i32)) + 'a;

/// What [TypedNodes] reads of the model it marks for: the dictionaries, each word's reading as entered, and the
/// words typed or chosen.
pub struct Marking<'m, 'd> {
    pub dictionary: &'d PinyinDictionary<'d>,
    pub merged: Option<&'m DictionaryFile<'d>>,
    pub reading: &'m dyn Fn(i32) -> Option<&'m [i32]>,
}

/// The dictionary's and merged file's nodes on the way to each word the user typed or chose, along each reading typed
/// (`TypedNodes`): what a walk over a lone 双拼 key keeps to. Words added mark their nodes at once; one removed makes
/// it [stale], remarked when next asked.
#[derive(Clone, Debug)]
pub struct TypedNodes {
    dictionary_words: i32,
    merged_ids: Range<i32>,
    base: BitSet,
    merged_nodes: BitSet,
    pub stale: bool,
    pub indexed: i32,
    // readings a dictionary word was typed at besides the model's: 行 as xing and hang
    other_readings: HashMap<i32, Vec<Vec<i32>>>,
    by_hand: HashMap<i32, Vec<Vec<i32>>>,
    pinned: HashMap<i32, Vec<Vec<i32>>>,
}

impl TypedNodes {
    pub fn new(dictionary_words: i32, merged_ids: Range<i32>) -> Self {
        TypedNodes {
            dictionary_words,
            merged_ids,
            base: BitSet::new(),
            merged_nodes: BitSet::new(),
            stale: true,
            indexed: 0,
            other_readings: HashMap::new(),
            by_hand: HashMap::new(),
            pinned: HashMap::new(),
        }
    }

    fn in_dictionary(&self, word: i32) -> bool {
        (0..self.dictionary_words).contains(&word)
    }

    pub fn added(&mut self, m: &Marking, word: i32) {
        if !self.stale {
            self.mark_word(m, word);
        }
    }

    /// Typed for good: a dictionary word added by hand, or pinned.
    pub fn kept(&self, word: i32) -> bool {
        (!self.by_hand.is_empty() && self.by_hand.contains_key(&word))
            || (!self.pinned.is_empty() && self.pinned.contains_key(&word))
    }

    pub fn added_by_hand(&self, word: i32, syllables: &[i32]) -> bool {
        self.by_hand.get(&word).is_some_and(|r| r.iter().any(|s| s == syllables))
    }

    pub fn set_pinned(&mut self, words: HashMap<i32, Vec<Vec<i32>>>) {
        if self.pinned.is_empty() && words.is_empty() {
            return;
        }
        self.pinned = words;
        self.stale = true;
    }

    pub fn also_read(&mut self, m: &Marking, word: i32, syllables: &[i32]) {
        if !self.in_dictionary(word) || (m.reading)(word).is_some_and(|r| r == syllables) {
            return;
        }
        if add(&mut self.other_readings, word, syllables) && !self.stale {
            self.mark(m, syllables);
        }
    }

    /// [word]'s readings besides the model's, any other gone.
    pub fn read_at(&mut self, word: i32, others: Vec<Vec<i32>>) {
        if !self.in_dictionary(word) {
            return;
        }
        let had = self.other_readings.get(&word);
        if others.len() == had.map_or(0, Vec::len) && had.is_none_or(|h| others.iter().all(|r| h.contains(r))) {
            return;
        }
        if others.is_empty() {
            self.other_readings.remove(&word)
        } else {
            self.other_readings.insert(word, others)
        };
        self.stale = true;
    }

    pub fn by_hand(&mut self, m: &Marking, word: i32, syllables: &[i32], added: bool) {
        if added {
            if add(&mut self.by_hand, word, syllables) && !self.stale {
                self.mark(m, syllables);
            }
        } else {
            if let Some(readings) = self.by_hand.get_mut(&word) {
                readings.retain(|r| r != syllables);
                if readings.is_empty() {
                    self.by_hand.remove(&word);
                }
            }
            self.stale = true;
        }
    }

    pub fn forget_readings(&mut self, words: Option<&std::collections::HashSet<i32>>) {
        match words {
            None => self.other_readings.clear(),
            Some(w) => self.other_readings.retain(|k, _| !w.contains(k)),
        }
        self.stale = true;
    }

    /// Fresh: [index] first if [stale].
    pub fn below(&self, node: i32) -> bool {
        self.base.get(node)
    }

    pub fn next_below(&self, from: i32) -> i32 {
        self.base.next_set_bit(from)
    }

    pub fn merged_below(&self, node: i32) -> bool {
        self.merged_nodes.get(node)
    }

    /// Marks anew: [typed_words] calls back each typed or chosen word.
    pub fn index(&mut self, m: &Marking, typed_words: &TypedWords) {
        self.stale = false;
        self.indexed += 1;
        self.base.clear();
        self.merged_nodes.clear();
        typed_words(&mut |w| self.mark_word(m, w));
        let by_hand: Vec<Vec<i32>> = self.by_hand.values().flatten().cloned().collect();
        for r in &by_hand {
            self.mark(m, r);
        }
        let pinned: Vec<(i32, Vec<Vec<i32>>)> = self.pinned.iter().map(|(k, v)| (*k, v.clone())).collect();
        for (word, readings) in pinned {
            if self.merged_ids.contains(&word) {
                self.mark_merged(m, word - self.merged_ids.start);
            } else if self.in_dictionary(word) {
                for r in &readings {
                    self.mark(m, r);
                }
            }
        }
    }

    // a word of the user's own trie or only imported has no node to mark: those tries are walked whole
    fn mark_word(&mut self, m: &Marking, word: i32) {
        if self.in_dictionary(word) {
            if let Some(r) = (m.reading)(word) {
                self.mark(m, r);
            }
            if let Some(others) = self.other_readings.get(&word).cloned() {
                for r in &others {
                    self.mark(m, r);
                }
            }
        } else if self.merged_ids.contains(&word) {
            self.mark_merged(m, word - self.merged_ids.start);
        }
    }

    fn mark_merged(&mut self, m: &Marking, place: i32) {
        let Some(file) = m.merged else { return };
        let mut node = 0;
        for s in file.syllables(place) {
            node = file.child(node, s);
            if node < 0 {
                return;
            }
            self.merged_nodes.set(node);
        }
    }

    fn mark(&mut self, m: &Marking, syllables: &[i32]) {
        let mut node = PinyinDictionary::ROOT;
        for &s in syllables {
            node = m.dictionary.child(node, s);
            if node < 0 {
                return;
            }
            self.base.set(node);
        }
    }
}

fn add(to: &mut HashMap<i32, Vec<Vec<i32>>>, word: i32, syllables: &[i32]) -> bool {
    let readings = to.entry(word).or_default();
    if readings.iter().any(|r| r == syllables) {
        return false;
    }
    readings.push(syllables.to_vec());
    true
}

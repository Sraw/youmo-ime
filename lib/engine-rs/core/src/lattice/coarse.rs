// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::UserWords;
use std::cell::RefCell;
use std::collections::HashSet;

/// Words no one wants offered unasked (`CoarseWords`): typed, such a word is [PENALTY](Self::PENALTY) lower in
/// the decoder; once the user types one it is theirs.
#[derive(Default)]
pub struct CoarseWords {
    ids: Vec<u64>,
    texts: HashSet<Vec<u16>>,
    longest: usize,
    // coarse only as a whole candidate
    alone: HashSet<Vec<u16>>,
    // the merged dictionaries' ids of the listed texts, sorted, for the model (serial) they came from
    merged: RefCell<Option<(i64, Vec<i32>)>>,
}

impl CoarseWords {
    /// 10,000 times less likely.
    pub const PENALTY: f32 = -4.0;

    /// [find] gives a vocabulary id, or -1.
    pub fn of(words: &[String], find: impl Fn(&str) -> i32) -> Self {
        let mut ids = Vec::new();
        for w in words {
            let id = find(w);
            if id >= 0 {
                let (i, b) = (id as usize / 64, id as usize % 64);
                if ids.len() <= i {
                    ids.resize(i + 1, 0u64);
                }
                ids[i] |= 1 << b;
            }
        }
        let texts: HashSet<Vec<u16>> = words.iter().map(|w| w.encode_utf16().collect()).collect();
        CoarseWords {
            ids,
            longest: texts.iter().map(Vec::len).max().unwrap_or(0),
            texts,
            alone: HashSet::new(),
            merged: RefCell::new(None),
        }
    }

    /// Those coarse only where one is a candidate's whole text (鸡吧, but not in 买只鸡吧).
    pub fn with_alone(mut self, words: &[String]) -> Self {
        self.alone = words.iter().map(|w| w.encode_utf16().collect()).collect();
        self
    }

    pub fn any_alone(&self) -> bool {
        !self.alone.is_empty()
    }

    pub fn is_alone(&self, text: &[u16]) -> bool {
        self.alone.contains(text)
    }

    /// [word] is an id of the vocabulary this was made for.
    pub fn has(&self, word: i32) -> bool {
        word >= 0 && self.ids.get(word as usize / 64).is_some_and(|b| b >> (word as usize % 64) & 1 != 0)
    }

    pub fn has_text(&self, text: &[u16]) -> bool {
        self.texts.contains(text)
    }

    /// `longest`: the longest listed text, in UTF-16 units.
    pub fn longest(&self) -> usize {
        self.longest
    }

    /// Listed and never typed by the user; [word] in a vocabulary of [vocabulary_size], or the [user]'s past it.
    pub fn unasked(&self, word: i32, user: Option<&dyn UserWords>, vocabulary_size: usize) -> bool {
        let listed = self.has(word)
            || word as usize >= vocabulary_size
                && word >= 0
                && user.is_some_and(|u| {
                    if u.is_merged(word) { self.in_merged(u, word) } else { self.has_text(&u.text(word)) }
                });
        listed && user.is_none_or(|u| u.count(word) <= 0.0)
    }

    fn in_merged(&self, user: &dyn UserWords, word: i32) -> bool {
        let of = || {
            let mut out = Vec::new();
            for text in &self.texts {
                user.for_each_merged_of_text(text, &mut |id| out.push(id));
            }
            out.sort_unstable();
            out
        };
        // a model's merged words never change; an address could be another model's after a rebuild
        let Some(key) = user.serial() else { return of().binary_search(&word).is_ok() };
        let mut cache = self.merged.borrow_mut();
        if cache.as_ref().is_none_or(|(k, _)| *k != key) {
            *cache = Some((key, of()));
        }
        cache.as_ref().is_some_and(|(_, ids)| ids.binary_search(&word).is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::{CoarseWords, UserWords};
    use std::cell::Cell;

    // a model whose merged dictionaries hold the listed text as [id]
    struct Merged {
        serial: Option<i64>,
        id: i32,
        read: Cell<u32>,
    }

    impl Merged {
        fn new(serial: Option<i64>, id: i32) -> Self {
            Merged { serial, id, read: Cell::new(0) }
        }
    }

    impl UserWords for Merged {
        fn child(&self, _node: i32, _syllable: i32) -> i32 {
            -1
        }

        fn child_count(&self, _node: i32) -> i32 {
            0
        }

        fn word_count(&self, _node: i32) -> i32 {
            0
        }

        fn word(&self, _node: i32, _index: i32) -> i32 {
            -1
        }

        fn text(&self, _word: i32) -> Vec<u16> {
            Vec::new()
        }

        fn is_merged(&self, _word: i32) -> bool {
            true
        }

        fn serial(&self) -> Option<i64> {
            self.serial
        }

        fn for_each_merged_of_text(&self, _text: &[u16], visit: &mut dyn FnMut(i32)) {
            self.read.set(self.read.get() + 1);
            visit(self.id);
        }
    }

    // a rebuilt model may sit where the one before was: the cache is keyed by the model, not its address
    #[test]
    fn the_merged_ids_are_read_once_a_model() {
        let coarse = CoarseWords::of(&["啊".to_string()], |_| -1);
        let unasked = |u: &Merged, word| coarse.unasked(word, Some(u), 10);
        let first = Merged::new(Some(1), 20);
        assert!(unasked(&first, 20));
        assert!(unasked(&first, 20));
        assert_eq!(first.read.get(), 1, "the same model: read once");
        let rebuilt = Merged::new(Some(2), 30);
        assert!(unasked(&rebuilt, 30), "another model: its own ids");
        assert!(!unasked(&rebuilt, 20), "not the one before's");
        let unkept = Merged::new(None, 40);
        assert!(unasked(&unkept, 40));
        assert!(!unasked(&unkept, 30), "no serial: never the cache");
        assert_eq!(unkept.read.get(), 2, "read at each ask");
    }
}

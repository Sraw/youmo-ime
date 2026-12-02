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
    // the merged dictionaries' ids of the listed texts, sorted, for the merged trie they came from
    merged: RefCell<Option<(usize, Vec<i32>)>>,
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
        CoarseWords {
            ids,
            texts: words.iter().map(|w| w.encode_utf16().collect()).collect(),
            merged: RefCell::new(None),
        }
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
        self.texts.iter().map(Vec::len).max().unwrap_or(0)
    }

    /// Listed and never typed by the user; [word] in a vocabulary of [vocabulary_size], or the [user]'s past it.
    pub fn unasked(&self, word: i32, user: Option<&dyn UserWords>, vocabulary_size: usize) -> bool {
        let listed = self.has(word)
            || word as usize >= vocabulary_size
                && word >= 0
                && user.is_some_and(|u| {
                    if u.is_merged(word) {
                        self.merged_of(u).binary_search(&word).is_ok()
                    } else {
                        self.has_text(&u.text(word))
                    }
                });
        listed && user.is_none_or(|u| u.count(word) <= 0.0)
    }

    fn merged_of(&self, user: &dyn UserWords) -> Vec<i32> {
        let key = user.merged_words().map_or(0, |m| m as *const _ as *const () as usize);
        let mut cache = self.merged.borrow_mut();
        if cache.as_ref().is_none_or(|(k, _)| *k != key) {
            let mut out = Vec::new();
            for text in &self.texts {
                user.for_each_merged_of_text(text, &mut |id| out.push(id));
            }
            out.sort_unstable();
            *cache = Some((key, out));
        }
        cache.as_ref().unwrap().1.clone()
    }
}

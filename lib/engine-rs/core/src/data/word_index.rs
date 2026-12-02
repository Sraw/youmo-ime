// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{NO_WORD, Vocabulary};

const HASH_MULTIPLIER: i32 = 31;
// 2^32 / φ
const GOLDEN: i32 = -0x61c8_8647;

/// Text to word id for the model's words (`engine/data/WordIndex.kt`): open addressing over the vocabulary's
/// first [size] words, a duplicate keeping its first id.
pub struct WordIndex<'v, 'a> {
    vocabulary: &'v Vocabulary<'a>,
    // id + 1 of the word hashed there, 0 for none
    slots: Vec<i32>,
    mask: usize,
    shift: u32,
}

impl<'v, 'a> WordIndex<'v, 'a> {
    pub fn new(vocabulary: &'v Vocabulary<'a>, size: usize) -> Self {
        let n = (size.max(1) * 3 / 2) as u32;
        let slots = (1usize << (31 - n.leading_zeros())) << 1;
        let mut index =
            WordIndex { vocabulary, slots: vec![0; slots], mask: slots - 1, shift: 32 - slots.trailing_zeros() };
        for id in 0..size {
            let length = vocabulary.length(id);
            let mut slot = index.hash(length, |k| vocabulary.char_at(id, k));
            while index.slots[slot] != 0 {
                // a duplicate word keeps its first id, the model's likelier
                if index.same(index.slots[slot] - 1, length, |k| vocabulary.char_at(id, k)) {
                    break;
                }
                slot = (slot + 1) & index.mask;
            }
            if index.slots[slot] == 0 {
                index.slots[slot] = id as i32 + 1;
            }
        }
        index
    }

    /// `find`: [text]'s id, or [NO_WORD].
    pub fn find(&self, text: &[u16]) -> i32 {
        let mut slot = self.hash(text.len(), |k| text[k]);
        loop {
            let id = self.slots[slot] - 1;
            if id < 0 {
                return NO_WORD;
            }
            if self.same(id, text.len(), |k| text[k]) {
                return id;
            }
            slot = (slot + 1) & self.mask;
        }
    }

    fn same(&self, id: i32, length: usize, char: impl Fn(usize) -> u16) -> bool {
        let id = id as usize;
        self.vocabulary.length(id) == length && (0..length).all(|k| self.vocabulary.char_at(id, k) == char(k))
    }

    fn hash(&self, length: usize, char: impl Fn(usize) -> u16) -> usize {
        let mut h = length as i32;
        for k in 0..length {
            h = h.wrapping_mul(HASH_MULTIPLIER).wrapping_add(char(k) as i32);
        }
        // high bits of a Fibonacci hash: CJK code points are consecutive, so low bits alone make runs
        (h.wrapping_mul(GOLDEN) as u32 >> self.shift) as usize
    }
}

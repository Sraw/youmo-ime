// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{NO_WORD, Vocabulary};

/// Text to word id for the model's words, `WordIndex` of `engine/data/WordIndex.kt`: open addressing over the
/// vocabulary's first [size] words, hashing their UTF-16 in place. A duplicate word keeps its first id.
pub struct WordIndex<'v, 'a> {
    vocabulary: &'v Vocabulary<'a>,
    // id + 1 of the word hashed there, 0 for none
    slots: Vec<i32>,
    mask: usize,
    shift: u32,
}

const HASH_MULTIPLIER: i32 = 31;
const GOLDEN: i32 = -0x61c8_8647;

impl<'v, 'a> WordIndex<'v, 'a> {
    pub fn new(vocabulary: &'v Vocabulary<'a>, size: usize) -> Self {
        // Integer.highestOneBit, then doubled: at least two slots, at most two thirds full
        let wanted = (size.max(1) * 3 / 2) as u32;
        let len = (1usize << (31 - wanted.leading_zeros())) << 1;
        let shift = 32 - len.trailing_zeros();
        let mut index = WordIndex { vocabulary, slots: vec![0; len], mask: len - 1, shift };
        for id in 0..size {
            let length = vocabulary.length(id);
            let mut slot = index.hash(length, |i| vocabulary.char_at(id, i));
            while index.slots[slot] != 0 {
                if index.same(index.slots[slot] as usize - 1, length, |i| vocabulary.char_at(id, i)) {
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

    /// The id of [text], or [`NO_WORD`].
    pub fn find(&self, text: &[u16]) -> i32 {
        let mut slot = self.hash(text.len(), |i| text[i]);
        loop {
            let id = self.slots[slot] - 1;
            if id < 0 {
                return NO_WORD;
            }
            if self.same(id as usize, text.len(), |i| text[i]) {
                return id;
            }
            slot = (slot + 1) & self.mask;
        }
    }

    #[inline]
    fn same(&self, id: usize, length: usize, char: impl Fn(usize) -> u16) -> bool {
        self.vocabulary.length(id) == length && (0..length).all(|i| self.vocabulary.char_at(id, i) == char(i))
    }

    #[inline]
    fn hash(&self, length: usize, char: impl Fn(usize) -> u16) -> usize {
        let mut h = length as i32;
        for i in 0..length {
            h = h.wrapping_mul(HASH_MULTIPLIER).wrapping_add(char(i) as i32);
        }
        // high bits of a Fibonacci hash: CJK code points are consecutive, so low bits alone make runs
        (h.wrapping_mul(GOLDEN) as u32 >> self.shift) as usize
    }
}

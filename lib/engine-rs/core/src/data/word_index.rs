// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{NO_WORD, Vocabulary};

/// Text to word id for a vocabulary's first [size] words (`WordIndex`): open addressing, hashing the
/// vocabulary's UTF-16 in place. The vocabulary is handed to [find](Self::find), so the slots borrow nothing and
/// can live beside the data they index.
pub struct WordSlots {
    // id + 1 of the word hashed there, 0 for none; at most two thirds full
    slots: Vec<i32>,
    mask: usize,
    shift: u32,
}

const HASH_MULTIPLIER: i32 = 31;
// 2^32 / φ
const GOLDEN: i32 = -0x61c8_8647;

impl WordSlots {
    pub fn new(vocabulary: &Vocabulary, size: usize) -> Self {
        let wanted = (size.max(1) as i32).wrapping_mul(3) / 2;
        // Integer.highestOneBit(wanted) shl 1
        let len = if wanted <= 0 { 0 } else { (1usize << (31 - wanted.leading_zeros())) << 1 };
        let mut index = WordSlots { slots: vec![0; len], mask: len.wrapping_sub(1), shift: 32 - len.trailing_zeros() };
        for id in 0..size {
            let length = vocabulary.length(id);
            let mut slot = index.hash(length, |i| vocabulary.char_at(id, i));
            while index.slots[slot] != 0 {
                // a duplicate word keeps its first id, the model's likelier
                if Self::same(vocabulary, (index.slots[slot] - 1) as usize, length, |i| vocabulary.char_at(id, i)) {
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

    /// [text]'s id, or [NO_WORD].
    pub fn find(&self, vocabulary: &Vocabulary, text: &[u16]) -> i32 {
        let mut slot = self.hash(text.len(), |i| text[i]);
        loop {
            let id = self.slots[slot] - 1;
            if id < 0 {
                return NO_WORD;
            }
            if Self::same(vocabulary, id as usize, text.len(), |i| text[i]) {
                return id;
            }
            slot = (slot + 1) & self.mask;
        }
    }

    fn same(vocabulary: &Vocabulary, id: usize, length: usize, char: impl Fn(usize) -> u16) -> bool {
        vocabulary.length(id) == length && (0..length).all(|i| vocabulary.char_at(id, i) == char(i))
    }

    fn hash(&self, length: usize, char: impl Fn(usize) -> u16) -> usize {
        let mut h = length as i32;
        for i in 0..length {
            h = h.wrapping_mul(HASH_MULTIPLIER).wrapping_add(char(i) as i32);
        }
        // high bits of a Fibonacci hash: CJK code points are consecutive, so low bits alone make runs
        (h.wrapping_mul(GOLDEN) as u32 >> self.shift) as usize
    }
}

/// [`WordSlots`] with the vocabulary it indexes, for callers that hold both.
pub struct WordIndex<'v, 'a> {
    vocabulary: &'v Vocabulary<'a>,
    slots: WordSlots,
}

impl<'v, 'a> WordIndex<'v, 'a> {
    pub fn new(vocabulary: &'v Vocabulary<'a>, size: usize) -> Self {
        WordIndex { vocabulary, slots: WordSlots::new(vocabulary, size) }
    }

    /// `find`: [text]'s id, or [NO_WORD].
    pub fn find(&self, text: &[u16]) -> i32 {
        self.slots.find(self.vocabulary, text)
    }
}

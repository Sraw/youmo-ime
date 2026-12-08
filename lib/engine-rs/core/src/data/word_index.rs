// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{NO_WORD, Vocabulary};

/// Text to word id for a vocabulary's first [size] words (`WordIndex`): open addressing, hashing the
/// vocabulary's UTF-16 in place. The vocabulary is handed to [find](Self::find), so the slots borrow nothing and
/// can live beside the data they index.
pub struct WordSlots {
    // id + 1 of the word hashed there, 0 for none. Half full whatever the size, and three bytes each: 2 MB for the
    // model's words, held for the engine's life (an iOS keyboard has ~48 MB for everything)
    slots: Vec<[u8; 3]>,
}

const HASH_MULTIPLIER: i32 = 31;
// 2^32 / φ
const GOLDEN: i32 = -0x61c8_8647;

impl WordSlots {
    pub fn new(vocabulary: &Vocabulary, size: usize) -> Self {
        assert!(size < 1 << 24, "{size} words for three-byte slots");
        let mut index = WordSlots { slots: vec![[0; 3]; 2 * size + 1] };
        for id in 0..size {
            // each word's offsets unpacked once: this runs between keys while warming up
            let word = vocabulary.utf16_bytes(id);
            let mut slot = index.hash(word.len() / 2, |i| unit(word, i));
            while index.id(slot) >= 0 {
                // a duplicate word keeps its first id, the model's likelier
                if vocabulary.utf16_bytes(index.id(slot) as usize) == word {
                    break;
                }
                slot = index.after(slot);
            }
            if index.id(slot) < 0 {
                let [a, b, c, _] = (id as u32 + 1).to_le_bytes();
                index.slots[slot] = [a, b, c];
            }
        }
        index
    }

    /// [text]'s id, or [NO_WORD].
    pub fn find(&self, vocabulary: &Vocabulary, text: &[u16]) -> i32 {
        let mut slot = self.hash(text.len(), |i| text[i]);
        loop {
            let id = self.id(slot);
            if id < 0 {
                return NO_WORD;
            }
            let word = vocabulary.utf16_bytes(id as usize);
            if word.len() == text.len() * 2 && text.iter().enumerate().all(|(i, &c)| unit(word, i) == c) {
                return id;
            }
            slot = self.after(slot);
        }
    }

    // the word hashed at [slot], -1 for none
    #[inline]
    fn id(&self, slot: usize) -> i32 {
        let [a, b, c] = self.slots[slot];
        i32::from_le_bytes([a, b, c, 0]) - 1
    }

    #[inline]
    fn after(&self, slot: usize) -> usize {
        if slot + 1 == self.slots.len() { 0 } else { slot + 1 }
    }

    fn hash(&self, length: usize, char: impl Fn(usize) -> u16) -> usize {
        let mut h = length as i32;
        for i in 0..length {
            h = h.wrapping_mul(HASH_MULTIPLIER).wrapping_add(char(i) as i32);
        }
        // high bits of a Fibonacci hash: CJK code points are consecutive, so low bits alone make runs
        ((h.wrapping_mul(GOLDEN) as u32 as u64 * self.slots.len() as u64) >> 32) as usize
    }
}

#[inline]
fn unit(word: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([word[2 * i], word[2 * i + 1]])
}

/// [`WordSlots`] with the vocabulary it indexes, for callers that hold both.
pub struct WordIndex<'v, 'a> {
    vocabulary: &'v Vocabulary<'a>,
    size: usize,
    // made at the first find, as Kotlin's lazy index: a start need not wait for it
    slots: std::cell::OnceCell<WordSlots>,
}

impl<'v, 'a> WordIndex<'v, 'a> {
    pub fn new(vocabulary: &'v Vocabulary<'a>, size: usize) -> Self {
        WordIndex { vocabulary, size, slots: std::cell::OnceCell::new() }
    }

    fn slots(&self) -> &WordSlots {
        self.slots.get_or_init(|| WordSlots::new(self.vocabulary, self.size))
    }

    /// `find`: [text]'s id, or [NO_WORD].
    pub fn find(&self, text: &[u16]) -> i32 {
        self.slots().find(self.vocabulary, text)
    }

    /// Made now rather than at the first find.
    pub fn warm_up(&self) {
        self.slots();
    }

    pub fn is_made(&self) -> bool {
        self.slots.get().is_some()
    }
}

#[cfg(test)]
mod lazy_tests {
    use super::WordIndex;
    use crate::data::PinyinData;

    #[test]
    fn the_index_is_made_at_the_first_find_or_warm_up_and_finds_alike() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data");
        let buf = std::fs::read(path).expect("fixture.data");
        let data = PinyinData::open(&buf, true).unwrap();
        let size = data.model.vocabulary_size as usize;
        let (lazy, warmed) = (WordIndex::new(&data.vocabulary, size), WordIndex::new(&data.vocabulary, size));
        assert!(!lazy.is_made());
        warmed.warm_up();
        assert!(warmed.is_made());
        for id in 0..size {
            let word = data.vocabulary.utf16(id);
            assert_eq!(lazy.find(&word), warmed.find(&word));
        }
        assert!(lazy.is_made());
    }

    #[test]
    fn every_word_finds_its_first_id_and_no_other_text_one() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data");
        let buf = std::fs::read(path).expect("fixture.data");
        let data = PinyinData::open(&buf, true).unwrap();
        let size = data.model.vocabulary_size as usize;
        let index = WordIndex::new(&data.vocabulary, size);
        let mut first = std::collections::HashMap::new();
        for id in 0..size {
            first.entry(data.vocabulary.utf16(id)).or_insert(id as i32);
        }
        for (text, &id) in &first {
            assert_eq!(index.find(text), id);
            let mut longer = text.clone();
            longer.push(0xFFFF);
            assert_eq!(index.find(&longer), first.get(&longer).copied().unwrap_or(crate::data::NO_WORD));
        }
    }
}

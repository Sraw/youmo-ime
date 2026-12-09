// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{NO_WORD, Vocabulary};

/// Text to word id for a vocabulary's first [size] words (`WordIndex`): a hash table over the
/// vocabulary's UTF-16 in place. The vocabulary is handed to [find](Self::find), so the slots borrow nothing and
/// can live beside the data they index.
pub struct WordSlots {
    // by bucket, each a word's id + 1 and, in the bits above it, some of its hash, so that few other words are read;
    // 0 past a bucket's last word. Three bytes a word and no free ones: 1.3 MB with [starts] for the model's words,
    // held for the engine's life (an iOS keyboard on an iPhone 11 has 77 MB for everything)
    slots: Vec<[u8; 3]>,
    // where each bucket's slots start, then their end
    starts: Vec<u32>,
    id_bits: u32,
}

const HASH_MULTIPLIER: i32 = 31;
// 2^32 / φ
const GOLDEN: i32 = -0x61c8_8647;
const SLOT_BITS: u32 = 24;
/// A model has fewer words: checked as its file opens.
pub(super) const MAX_WORDS: usize = 1 << SLOT_BITS;
// words a bucket, on average
const BUCKET: usize = 8;

impl WordSlots {
    pub fn new(vocabulary: &Vocabulary, size: usize) -> Self {
        assert!(size < MAX_WORDS, "{size} words for three-byte slots");
        let mut index = WordSlots {
            slots: vec![[0; 3]; size],
            starts: vec![0; size / BUCKET + 2],
            id_bits: u32::BITS - (size as u32).leading_zeros(),
        };
        // kept for the second pass rather than hashed again: iOS builds this each time the keyboard shows
        let mut hashes = Vec::with_capacity(size);
        for id in 0..size {
            let word = vocabulary.utf16_bytes(id);
            let h = hash(word.len() / 2, |i| unit(word, i));
            let bucket = index.bucket(h);
            index.starts[bucket + 1] += 1;
            hashes.push(h);
        }
        for b in 1..index.starts.len() {
            index.starts[b] += index.starts[b - 1];
        }
        for (id, &h) in hashes.iter().enumerate() {
            let tag = index.tag(h);
            for slot in index.slots_of(h) {
                let held = index.slot(slot);
                if held == 0 {
                    let [a, b, c, _] = (tag | (id as u32 + 1)).to_le_bytes();
                    index.slots[slot] = [a, b, c];
                    break;
                }
                // a duplicate word keeps its first id, the model's likelier
                if index.id(held, tag).is_some_and(|held| vocabulary.utf16_bytes(held) == vocabulary.utf16_bytes(id)) {
                    break;
                }
            }
        }
        index
    }

    /// [text]'s id, or [NO_WORD].
    pub fn find(&self, vocabulary: &Vocabulary, text: &[u16]) -> i32 {
        let h = hash(text.len(), |i| text[i]);
        let tag = self.tag(h);
        for slot in self.slots_of(h) {
            let held = self.slot(slot);
            if held == 0 {
                break;
            }
            let Some(id) = self.id(held, tag) else { continue };
            let word = vocabulary.utf16_bytes(id);
            if word.len() == text.len() * 2 && text.iter().enumerate().all(|(i, &c)| unit(word, i) == c) {
                return id as i32;
            }
        }
        NO_WORD
    }

    #[inline]
    fn slot(&self, slot: usize) -> u32 {
        let [a, b, c] = self.slots[slot];
        u32::from_le_bytes([a, b, c, 0])
    }

    // the word [held] in a slot, if its hash has [tag] too
    #[inline]
    fn id(&self, held: u32, tag: u32) -> Option<usize> {
        let id = held ^ tag;
        (id >> self.id_bits == 0).then(|| id as usize - 1)
    }

    // the bits of [hash] kept in a slot, where they lie there: below those choosing the bucket
    #[inline]
    fn tag(&self, hash: u32) -> u32 {
        (hash >> 8 << self.id_bits) & ((1 << SLOT_BITS) - 1)
    }

    #[inline]
    fn bucket(&self, hash: u32) -> usize {
        ((hash as u64 * (self.starts.len() as u64 - 1)) >> 32) as usize
    }

    #[inline]
    fn slots_of(&self, hash: u32) -> std::ops::Range<usize> {
        let b = self.bucket(hash);
        self.starts[b] as usize..self.starts[b + 1] as usize
    }
}

// a Fibonacci hash, for its high bits: CJK code points are consecutive, so low bits alone make runs
fn hash(length: usize, char: impl Fn(usize) -> u16) -> u32 {
    let mut h = length as i32;
    for i in 0..length {
        h = h.wrapping_mul(HASH_MULTIPLIER).wrapping_add(char(i) as i32);
    }
    h.wrapping_mul(GOLDEN) as u32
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
    use crate::data::{BitPacked, NO_WORD, PinyinData, Vocabulary};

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

    // the fixture and the real data have no word twice and no size at a power of two
    #[test]
    fn a_word_there_twice_keeps_its_first_id_whatever_the_size() {
        for size in [0usize, 1, 2, 7, 8, 9, 255, 256, 257] {
            // every fifth word is there before, but never the last one
            let words: Vec<String> = (0..size).map(|i| format!("词{}", if i % 5 == 3 { i / 2 } else { i })).collect();
            let chars: Vec<u8> = words.iter().flat_map(|w| w.encode_utf16()).flat_map(u16::to_le_bytes).collect();
            // 16-bit values, four to a word
            let mut offsets = [16u32.to_le_bytes(), (size as u32 + 1).to_le_bytes()].concat();
            let mut end = 0u16;
            offsets.extend(end.to_le_bytes());
            for w in &words {
                end += w.encode_utf16().count() as u16;
                offsets.extend(end.to_le_bytes());
            }
            offsets.resize(offsets.len().next_multiple_of(8), 0);
            let vocabulary = Vocabulary::new(BitPacked::new(&offsets).unwrap(), &chars).unwrap();
            let index = WordIndex::new(&vocabulary, size);
            let find = |w: &str| index.find(&w.encode_utf16().collect::<Vec<_>>());
            for w in &words {
                let first = words.iter().position(|o| o == w).unwrap() as i32;
                assert_eq!(find(w), first, "{w} of {size}");
            }
            for w in ["", "词", "词x", "词1000"] {
                assert_eq!(find(w), NO_WORD, "{w} of {size}");
            }
        }
    }
}

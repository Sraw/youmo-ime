// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::chars::{is_upper, lower};
use crate::data::{BitPacked, DataError, DataFile, NgramModel, Result, Vocabulary, WordIndex, ensure};
use std::collections::HashMap;

// pinyin data's section ids, whose vocabulary and model sections this file shares
const META: i32 = 1;
const VOCAB_OFFSETS: i32 = 2;
const VOCAB_CHARS: i32 = 3;
// past them: `EnglishData.KEY_ORDER`
const KEY_ORDER: i32 = 30;

const KEY_AS_IS: u8 = 0;
const KEY_LOWERED: u8 = 1;
const KEY_STRIPPED: u8 = 2;

const APOSTROPHE: u16 = b'\'' as u16;

/// Compiled English data (`EnglishData`): words as written (I, London, don't), a trigram model, and words
/// sorted by [key] for lookup, read as a trie.
pub struct EnglishData<'a> {
    pub meta: HashMap<String, String>,
    pub vocabulary: Vocabulary<'a>,
    pub model: NgramModel<'a>,
    /// `<s>`: the context of a sentence's first word.
    pub start: i32,
    pub unknown: i32,
    key_order: BitPacked<'a>,
    // None: the order is broken, and English offers no word
    key_forms: Option<Vec<u8>>,
    /// What the Kotlin data's `onError` is told: a key order out of order.
    pub key_error: Option<DataError>,
    index: WordIndex,
}

/// `EnglishData.key`: a word as typed, without apostrophes and in lower case.
pub fn key(word: &[u16]) -> Vec<u16> {
    word.iter().filter(|&&c| c != APOSTROPHE).map(|&c| lower(c)).collect()
}

impl<'a> EnglishData<'a> {
    /// `EnglishData.VERSION`: bumped on any layout change.
    pub const VERSION: u32 = 2;

    /// `EnglishData.load`; [verify]: check every section's checksum first.
    pub fn open(buf: &'a [u8], verify: bool) -> Result<Self> {
        let file = DataFile::open(buf, DataFile::KIND_ENGLISH, Self::VERSION, verify)?;
        let meta = file.meta(META)?;
        let int = |key: &str| -> Result<i32> {
            meta.get(key).and_then(|v| v.parse::<i32>().ok()).ok_or_else(|| DataError(format!("meta {key} missing")))
        };
        let vocabulary = Vocabulary::new(file.bit_packed(VOCAB_OFFSETS)?, file.section(VOCAB_CHARS)?)?;
        let model = NgramModel::new(&file, int("lm.vocabulary")?, int("lm.unknown")?)?;
        let start = int("lm.start")?;
        let unknown = int("lm.unknown")?;
        let key_order = file.bit_packed(KEY_ORDER)?;
        let words = vocabulary.size();
        ensure!(model.vocabulary_size as usize == words, "the model has {} words of {words}", model.vocabulary_size);
        ensure!((0..words as i32).contains(&start), "start {start} is no word");
        key_order.check_below("key order", words as i32)?;
        let index = WordIndex::new(&vocabulary, words);
        let mut data =
            EnglishData { meta, vocabulary, model, start, unknown, key_order, key_forms: None, key_error: None, index };
        data.read_key_forms();
        Ok(data)
    }

    // checked here, not as sections open: a broken order offers no word, as the Kotlin data's lazy keys do
    fn read_key_forms(&mut self) {
        let forms: Vec<u8> = (0..self.key_order.size).map(|r| self.form(self.key_order.get(r))).collect();
        match (1..forms.len()).find(|&i| self.compare_keys(i - 1, i, &forms).is_gt()) {
            None => self.key_forms = Some(forms),
            Some(i) => {
                self.key_error =
                    Some(DataError(format!("key {i} of {} out of order: English offers no word", forms.len())))
            }
        }
    }

    /// How many words the key order holds; 0 where it is broken.
    pub fn keyed(&self) -> usize {
        if self.key_forms.is_some() { self.key_order.size } else { 0 }
    }

    #[inline]
    pub fn keyed_word(&self, rank: usize) -> i32 {
        self.key_order.get(rank)
    }

    #[inline]
    pub fn key_length(&self, rank: usize) -> usize {
        self.key_length_of(rank, self.forms())
    }

    #[inline]
    pub fn key_char(&self, rank: usize, at: usize) -> u16 {
        self.key_char_of(rank, at, self.forms())
    }

    pub fn key_at(&self, rank: usize) -> Vec<u16> {
        key(&self.vocabulary.utf16(self.key_order.get(rank) as usize))
    }

    fn forms(&self) -> &[u8] {
        self.key_forms.as_deref().expect("no key order")
    }

    fn form(&self, word: i32) -> u8 {
        let word = word as usize;
        let mut form = KEY_AS_IS;
        for i in 0..self.vocabulary.length(word) {
            let c = self.vocabulary.char_at(word, i);
            if c == APOSTROPHE {
                return KEY_STRIPPED;
            }
            if is_upper(c) {
                form = KEY_LOWERED;
            }
        }
        form
    }

    fn key_length_of(&self, rank: usize, forms: &[u8]) -> usize {
        let word = self.key_order.get(rank) as usize;
        let length = self.vocabulary.length(word);
        if forms[rank] != KEY_STRIPPED {
            return length;
        }
        (0..length).filter(|&i| self.vocabulary.char_at(word, i) != APOSTROPHE).count()
    }

    fn key_char_of(&self, rank: usize, at: usize, forms: &[u8]) -> u16 {
        let word = self.key_order.get(rank) as usize;
        match forms[rank] {
            KEY_AS_IS => return self.vocabulary.char_at(word, at),
            KEY_LOWERED => return lower(self.vocabulary.char_at(word, at)),
            _ => {}
        }
        let mut left = at;
        for i in 0..self.vocabulary.length(word) {
            let c = self.vocabulary.char_at(word, i);
            if c != APOSTROPHE {
                if left == 0 {
                    return lower(c);
                }
                left -= 1;
            }
        }
        panic!("key {rank} has no char {at}")
    }

    // as String.compareTo, which the builder sorted by
    fn compare_keys(&self, a: usize, b: usize, forms: &[u8]) -> std::cmp::Ordering {
        let (length_a, length_b) = (self.key_length_of(a, forms), self.key_length_of(b, forms));
        for k in 0..length_a.min(length_b) {
            let d = self.key_char_of(a, k, forms).cmp(&self.key_char_of(b, k, forms));
            if d.is_ne() {
                return d;
            }
        }
        length_a.cmp(&length_b)
    }

    /// [text]'s id, or `NO_WORD`.
    pub fn id(&self, text: &[u16]) -> i32 {
        self.index.find(&self.vocabulary, text)
    }

    pub fn id_of(&self, text: &str) -> i32 {
        self.id(&text.encode_utf16().collect::<Vec<_>>())
    }

    pub fn word(&self, id: i32) -> String {
        self.vocabulary.word(id as usize)
    }

    pub fn word_utf16(&self, id: i32) -> Vec<u16> {
        self.vocabulary.utf16(id as usize)
    }
}

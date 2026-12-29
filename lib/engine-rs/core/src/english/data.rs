// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::chars::{is_upper, lower};
use crate::data::pinyin_sections::{META, VOCAB_CHARS, VOCAB_OFFSETS};
use crate::data::{BitPacked, DataError, DataFile, NgramModel, Result, Vocabulary, WordSlots, ensure};
use std::cell::OnceCell;
use std::collections::HashMap;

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
    // read at first need, as the Kotlin data's lazy keys: Err where the order is broken, and English offers no word
    key_forms: OnceCell<std::result::Result<Vec<u8>, DataError>>,
    first_runs: OnceCell<[Vec<Run>; RUN_DEPTHS]>,
    // made at first need, as the Kotlin data's lazy index
    index: OnceCell<WordSlots>,
    // the Kotlin data's onError: told as the keys are first read and found broken
    on_key_error: OnceCell<KeyError>,
}

/// Told a broken key order once, when the keys are first read.
pub type KeyError = Box<dyn Fn(&DataError) + Send + Sync>;

/// Keys alike in their first letters: where they end in the key order, and the last of those letters.
pub(super) struct Run {
    pub end: u32,
    pub char: u16,
}

// letters whose runs are kept: some thousands of runs, looked for at every key otherwise
const RUN_DEPTHS: usize = 3;

/// `EnglishData.key`: a word as typed, without apostrophes and in lower case.
pub fn key(word: &[u16]) -> Vec<u16> {
    word.iter().filter(|&&c| c != APOSTROPHE).map(|&c| lower(c)).collect()
}

impl<'a> EnglishData<'a> {
    /// `EnglishData.VERSION`: bumped on any layout change.
    pub const VERSION: u32 = 2;

    /// Its one section beside the vocabulary's and the model's, which are as pinyin data's.
    pub const KEY_ORDER: i32 = 30;

    /// `EnglishData.load`; [verify]: check every section's checksum first.
    pub fn open(buf: &'a [u8], verify: bool) -> Result<Self> {
        let file = DataFile::open(buf, DataFile::KIND_ENGLISH, Self::VERSION, verify)?;
        let meta = file.meta(META)?;
        let int = |key: &str| -> Result<i32> {
            meta.get(key).and_then(|v| v.parse::<i32>().ok()).ok_or_else(|| DataError(format!("meta {key} missing")))
        };
        let vocabulary = Vocabulary::new(file.bit_packed(VOCAB_OFFSETS)?, file.section(VOCAB_CHARS)?)?;
        let model = NgramModel::new(&file, int("lm.vocabulary")?, int("lm.unknown")?, verify)?;
        let start = int("lm.start")?;
        let unknown = int("lm.unknown")?;
        let key_order = file.bit_packed(Self::KEY_ORDER)?;
        let words = vocabulary.size();
        ensure!(model.vocabulary_size as usize == words, "the model has {} words of {words}", model.vocabulary_size);
        ensure!((0..words as i32).contains(&start), "start {start} is no word");
        key_order.check_below("key order", words as i32)?;
        Ok(EnglishData {
            meta,
            vocabulary,
            model,
            start,
            unknown,
            key_order,
            key_forms: OnceCell::new(),
            first_runs: OnceCell::new(),
            index: OnceCell::new(),
            on_key_error: OnceCell::new(),
        })
    }

    // checked here, not as sections open: a broken order offers no word, as the Kotlin data's lazy keys do
    fn key_forms(&self) -> &std::result::Result<Vec<u8>, DataError> {
        self.key_forms.get_or_init(|| {
            let forms: Vec<u8> = (0..self.key_order.size).map(|r| self.form(self.key_order.get(r))).collect();
            match (1..forms.len()).find(|&i| self.compare_keys(i - 1, i, &forms).is_gt()) {
                None => Ok(forms),
                Some(i) => {
                    let e = DataError(format!("key {i} of {} out of order: English offers no word", forms.len()));
                    if let Some(tell) = self.on_key_error.get() {
                        tell(&e);
                    }
                    Err(e)
                }
            }
        })
    }

    /// `load(.., onError)`: [tell] is told if the key order is broken, once, as the keys are first read (the
    /// warm-up's or a word's); the first one set is kept.
    pub fn on_key_error(&self, tell: KeyError) {
        let _ = self.on_key_error.set(tell);
    }

    /// What the Kotlin data's `onError` is told: a key order out of order.
    pub fn key_error(&self) -> Option<&DataError> {
        self.key_forms().as_ref().err()
    }

    /// `warmUp`: the key forms and the index made now rather than at the first word asked.
    pub fn warm_up(&self) {
        self.key_forms();
        self.first_runs(0);
        self.index();
    }

    /// Whether [warm_up] has nothing left to make.
    pub fn is_warm(&self) -> bool {
        self.key_forms.get().is_some() && self.first_runs.get().is_some() && self.index.get().is_some()
    }

    fn index(&self) -> &WordSlots {
        self.index.get_or_init(|| WordSlots::new(&self.vocabulary, self.vocabulary.size()))
    }

    /// The runs of keys alike in their first [depth] letters and the next, in key order, of those that have it; None
    /// past the first few letters.
    pub(super) fn first_runs(&self, depth: usize) -> Option<&[Run]> {
        let runs = self.first_runs.get_or_init(|| {
            let mut runs: [Vec<Run>; RUN_DEPTHS] = Default::default();
            self.add_runs(&mut runs, 0, 0, self.keyed());
            runs
        });
        runs.get(depth).map(Vec::as_slice)
    }

    // those of the keys in [from, to), alike in their first [depth] letters
    fn add_runs(&self, runs: &mut [Vec<Run>; RUN_DEPTHS], depth: usize, from: usize, to: usize) {
        let mut pos = from;
        while pos < to && self.key_length(pos) == depth {
            pos += 1;
        }
        while pos < to {
            let char = self.key_char(pos, depth);
            let end = super::decoder::run_end(pos, to, char, |i| self.key_char(i, depth));
            runs[depth].push(Run { end: end as u32, char });
            if depth + 1 < RUN_DEPTHS {
                self.add_runs(runs, depth + 1, pos, end);
            }
            pos = end;
        }
    }

    /// How many words the key order holds; 0 where it is broken.
    pub fn keyed(&self) -> usize {
        if self.key_forms().is_ok() { self.key_order.size } else { 0 }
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
        self.key_forms().as_deref().expect("no key order")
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

    /// The words with [key], however written.
    pub fn spelt(&self, key: &[u16]) -> Vec<i32> {
        let (mut from, mut to) = (0, self.keyed());
        while from < to {
            let mid = from + (to - from) / 2;
            if self.key_at(mid).as_slice() < key { from = mid + 1 } else { to = mid }
        }
        (from..self.keyed()).take_while(|&r| self.key_at(r) == key).map(|r| self.keyed_word(r)).collect()
    }

    /// [text]'s id, or `NO_WORD`.
    pub fn id(&self, text: &[u16]) -> i32 {
        self.index().find(&self.vocabulary, text)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    // [values] bit-packed at 31 bits, as `BitPacked` reads them
    fn packed(values: &[u32]) -> Vec<u8> {
        let mut words = vec![0u64; (values.len() * 31).div_ceil(64) + 1];
        for (i, &v) in values.iter().enumerate() {
            let (w, shift) = (i * 31 / 64, (i * 31 % 64) as u32);
            words[w] |= u64::from(v) << shift;
            if shift + 31 > 64 {
                words[w + 1] |= u64::from(v) >> (64 - shift);
            }
        }
        let mut b = [31u32.to_le_bytes(), (values.len() as u32).to_le_bytes()].concat();
        words.iter().for_each(|w| b.extend_from_slice(&w.to_le_bytes()));
        b
    }

    #[test]
    fn the_runs_kept_are_the_keys_told_apart_one_by_one() {
        let buf = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/english/fixture.data")).unwrap();
        let data = EnglishData::open(&buf, false).unwrap();
        let keys: Vec<Vec<u16>> = (0..data.keyed()).map(|r| data.key_at(r)).collect();
        for depth in 0..RUN_DEPTHS {
            let mut expected: Vec<(u32, u16)> = Vec::new();
            for (rank, key) in keys.iter().enumerate().filter(|(_, k)| k.len() > depth) {
                let same = rank > 0 && keys[rank - 1].get(..=depth) == key.get(..=depth);
                if same {
                    expected.last_mut().unwrap().0 += 1;
                } else {
                    expected.push((rank as u32 + 1, key[depth]));
                }
            }
            let kept: Vec<(u32, u16)> = data.first_runs(depth).unwrap().iter().map(|r| (r.end, r.char)).collect();
            assert!(!kept.is_empty() && kept == expected, "{depth} letters and the next");
        }
        assert!(data.first_runs(RUN_DEPTHS).is_none());
    }

    #[test]
    fn a_broken_key_order_is_told_once_as_the_keys_are_first_read() {
        let buf = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/english/fixture.data")).unwrap();
        let told = Arc::new(Mutex::new(Vec::new()));
        let teller = || {
            let t = told.clone();
            Box::new(move |e: &DataError| t.lock().unwrap().push(e.to_string())) as KeyError
        };
        let whole = EnglishData::open(&buf, false).unwrap();
        whole.on_key_error(teller());
        whole.warm_up();
        assert!(told.lock().unwrap().is_empty(), "a whole order tells nothing");
        let backwards: Vec<u32> = (0..whole.key_order.size).rev().map(|r| whole.key_order.get(r) as u32).collect();
        let order = packed(&backwards);
        let mut broken = EnglishData::open(&buf, false).unwrap();
        broken.key_order = BitPacked::new(&order).unwrap();
        broken.on_key_error(teller());
        assert!(told.lock().unwrap().is_empty(), "nothing read yet");
        broken.warm_up();
        assert!(broken.key_error().is_some());
        broken.warm_up();
        let told = told.lock().unwrap();
        assert_eq!(told.len(), 1, "told once: {told:?}");
        assert!(told[0].contains("out of order"), "{told:?}");
    }
}

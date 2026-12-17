// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{BitPacked, DataFile, EliasFano, NO_WORD, Result, decode_table, ensure, rdf32};
use std::cell::Cell;

/// A trigram backoff model, `NgramModel` of `engine/data/PinyinData.kt`: unigram scores as floats, bigrams
/// and trigrams as words sorted per context with codebook-quantized scores. Log10 throughout.
pub struct NgramModel<'a> {
    pub vocabulary_size: i32,
    unknown: i32,
    uni_prob: &'a [u8],
    uni_backoff: &'a [u8],
    uni_bigram_start: BitPacked<'a>,
    bi_word: BitPacked<'a>,
    bi_prob: &'a [u8],
    bi_backoff: &'a [u8],
    bi_trigram_start: EliasFano<'a>,
    bi_prob_table: [f32; 256],
    bi_backoff_table: [f32; 256],
    tri_word: BitPacked<'a>,
    tri_prob: &'a [u8],
    tri_prob_table: [f32; 256],
    // direct-mapped cache of bigram lookups, as the Kotlin model's: one thread at a time, as the engine runs
    bigrams: Option<Box<[Cell<u64>]>>,
}

/// The run of a context's trigrams: (start, end).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trigrams(pub i32, pub i32);

pub mod section {
    pub const UNI_PROB: i32 = 8;
    pub const UNI_BACKOFF: i32 = 9;
    pub const UNI_BIGRAM_START: i32 = 10;
    pub const BI_WORD: i32 = 11;
    pub const BI_PROB: i32 = 12;
    pub const BI_BACKOFF: i32 = 13;
    pub const BI_TRIGRAM_START: i32 = 14;
    pub const BI_PROB_CODEBOOK: i32 = 15;
    pub const BI_BACKOFF_CODEBOOK: i32 = 16;
    pub const TRI_WORD: i32 = 17;
    pub const TRI_PROB: i32 = 18;
    pub const TRI_PROB_CODEBOOK: i32 = 19;
}

// bigram cache entries: key (prev + 1, word) above, the bigram's index + 1 below
const KEY_BITS: u32 = 20;
const VALUE_BITS: u32 = 24;
const VALUE_MASK: u64 = (1u64 << VALUE_BITS) - 1;
const KEY_MASK: u64 = !VALUE_MASK;
const CACHE_BITS: u32 = 15;
const HASH_A: i32 = -0x61c8_8647;
const HASH_B: i32 = -0x7a14_3595;

impl<'a> NgramModel<'a> {
    /// [verify]: walk the run starts too, as a file read unchecked is one the app's signed pack vouches for.
    pub fn new(file: &DataFile<'a>, vocabulary_size: i32, unknown: i32, verify: bool) -> Result<Self> {
        use section::*;
        let m = NgramModel {
            vocabulary_size,
            unknown,
            uni_prob: file.section(UNI_PROB)?,
            uni_backoff: file.section(UNI_BACKOFF)?,
            uni_bigram_start: file.bit_packed(UNI_BIGRAM_START)?,
            bi_word: file.bit_packed(BI_WORD)?,
            bi_prob: file.section(BI_PROB)?,
            bi_backoff: file.section(BI_BACKOFF)?,
            bi_trigram_start: file.elias_fano(BI_TRIGRAM_START)?,
            bi_prob_table: decode_table(file.section(BI_PROB_CODEBOOK)?)?,
            bi_backoff_table: decode_table(file.section(BI_BACKOFF_CODEBOOK)?)?,
            tri_word: file.bit_packed(TRI_WORD)?,
            tri_prob: file.section(TRI_PROB)?,
            tri_prob_table: decode_table(file.section(TRI_PROB_CODEBOOK)?)?,
            bigrams: None,
        };
        let v = vocabulary_size as i64;
        ensure!(
            v >= 1
                && m.uni_prob.len() as i64 == v * 4
                && m.uni_backoff.len() as i64 == v * 4
                && m.uni_bigram_start.size as i64 == v + 1,
            "unigram arrays disagree with the vocabulary of {vocabulary_size}"
        );
        ensure!(v < super::word_index::MAX_WORDS as i64, "{v} words are too many to index");
        ensure!((0..vocabulary_size).contains(&unknown), "unknown word {unknown} is outside the model");
        ensure!(
            m.bi_prob.len() == m.bi_word.size
                && m.bi_backoff.len() == m.bi_word.size
                && m.bi_trigram_start.size == m.bi_word.size + 1,
            "bigram arrays disagree on their sizes"
        );
        ensure!(m.tri_prob.len() == m.tri_word.size, "trigram arrays disagree on their sizes");
        if verify {
            m.uni_bigram_start.check_runs("bigram runs", 0, m.bi_word.size as i32)?;
            m.bi_trigram_start.check_runs("trigram runs", 0, m.tri_word.size as i32)?;
        }
        let cached = (vocabulary_size as u64) < (1 << KEY_BITS) && (m.bi_word.size as u64) < (1 << VALUE_BITS) - 1;
        let bigrams = cached.then(|| (0..1 << CACHE_BITS).map(|_| Cell::new(0)).collect());
        Ok(NgramModel { bigrams, ..m })
    }

    #[inline(always)]
    fn known(&self, word: i32) -> i32 {
        if (0..self.vocabulary_size).contains(&word) { word } else { self.unknown }
    }

    #[inline]
    pub fn score1(&self, word: i32) -> f32 {
        rdf32(self.uni_prob, self.known(word) as usize * 4)
    }

    #[inline]
    pub fn score2(&self, prev: i32, word: i32) -> f32 {
        if prev == NO_WORD {
            return self.score1(word);
        }
        let p = self.known(prev);
        let w = self.known(word);
        let bigram = self.bigram(p, w);
        if bigram >= 0 {
            self.bi_prob_table[self.bi_prob[bigram as usize] as usize]
        } else {
            rdf32(self.uni_backoff, p as usize * 4) + self.score1(w)
        }
    }

    /// [word]'s backoff weight, and the bigram [prev] [word]'s; 0 for a bigram the model has not.
    pub fn backoff1(&self, word: i32) -> f32 {
        rdf32(self.uni_backoff, self.known(word) as usize * 4)
    }

    pub fn backoff2(&self, prev: i32, word: i32) -> f32 {
        let bigram = self.bigram(self.known(prev), self.known(word));
        if bigram < 0 { 0.0 } else { self.bi_backoff_table[self.bi_backoff[bigram as usize] as usize] }
    }

    /// The words before as one value: [prev] above, the (prev2, prev) bigram's index below (-1 for none).
    #[inline]
    pub fn context(&self, prev2: i32, prev: i32) -> i64 {
        let bigram =
            if prev2 == NO_WORD || prev == NO_WORD { -1 } else { self.bigram(self.known(prev2), self.known(prev)) };
        ((prev as i64) << 32) | (bigram as u32 as i64)
    }

    #[inline]
    pub fn trigrams(&self, context: i64) -> Trigrams {
        let bigram = context as i32;
        if bigram < 0 {
            return Trigrams(0, 0);
        }
        let (s, e) = self.bi_trigram_start.run(bigram as usize);
        Trigrams(s, e)
    }

    /// [word]'s score after [context], whose trigrams are [trigrams].
    #[inline]
    pub fn score_after(&self, context: i64, trigrams: Trigrams, word: i32) -> f32 {
        let prev = (context >> 32) as i32;
        let bigram = context as i32;
        if bigram < 0 {
            return self.score2(prev, word);
        }
        let w = self.known(word);
        let (from, to) = (trigrams.0 as usize, trigrams.1 as usize);
        let at = self.tri_word.lower_bound(from, to, w);
        if at < to && self.tri_word.get(at) == w {
            return self.tri_prob_table[self.tri_prob[at] as usize];
        }
        self.bi_backoff_table[self.bi_backoff[bigram as usize] as usize] + self.score2(prev, word)
    }

    /// `prevOf`: the word a [context] follows.
    #[inline]
    pub fn prev_of(context: i64) -> i32 {
        (context >> 32) as i32
    }

    /// `scoreAfter(context, word)`: [word]'s score after [context], its trigrams looked up here.
    #[inline]
    pub fn score_after_context(&self, context: i64, word: i32) -> f32 {
        self.score_after(context, self.trigrams(context), word)
    }

    /// `forEachAfter`: every word seen after [context], in word order, with its score after it.
    pub fn for_each_after(&self, context: i64, mut visit: impl FnMut(i32, f32)) {
        let prev = Self::prev_of(context);
        if prev == NO_WORD {
            return;
        }
        let p = self.known(prev) as usize;
        let bigram = context as i32;
        let (mut b, b_end) = (self.uni_bigram_start.get(p) as usize, self.uni_bigram_start.get(p + 1) as usize);
        let Trigrams(t, t_end) = self.trigrams(context);
        let (mut t, t_end) = (t as usize, t_end as usize);
        let backoff = if bigram < 0 { 0.0 } else { self.bi_backoff_table[self.bi_backoff[bigram as usize] as usize] };
        // both runs are sorted by word: merge them
        while b < b_end || t < t_end {
            let bw = if b < b_end { self.bi_word.get(b) } else { i32::MAX };
            let tw = if t < t_end { self.tri_word.get(t) } else { i32::MAX };
            if b < b_end && bw >= self.vocabulary_size {
                // a word past the model, only in a damaged file
                b += 1;
            } else if t < t_end && tw >= self.vocabulary_size {
                t += 1;
            } else if tw <= bw {
                visit(tw, self.tri_prob_table[self.tri_prob[t] as usize]);
                t += 1;
                if tw == bw {
                    b += 1;
                }
            } else {
                visit(bw, backoff + self.bi_prob_table[self.bi_prob[b] as usize]);
                b += 1;
            }
        }
    }

    #[inline]
    fn bigram(&self, prev: i32, word: i32) -> i32 {
        let Some(cache) = &self.bigrams else { return self.search(prev, word) };
        let key = (((prev + 1) as u64) << (KEY_BITS + VALUE_BITS)) | ((word as u64) << VALUE_BITS);
        let slot = ((prev.wrapping_mul(HASH_A) ^ word).wrapping_mul(HASH_B) as u32 >> (32 - CACHE_BITS)) as usize;
        let held = cache[slot].get();
        if held & KEY_MASK == key {
            return (held & VALUE_MASK) as i32 - 1;
        }
        let at = self.search(prev, word);
        cache[slot].set(key | (at + 1) as u64);
        at
    }

    #[inline]
    fn search(&self, prev: i32, word: i32) -> i32 {
        let from = self.uni_bigram_start.get(prev as usize) as usize;
        let to = self.uni_bigram_start.get(prev as usize + 1) as usize;
        let at = self.bi_word.lower_bound(from, to, word);
        if at < to && self.bi_word.get(at) == word { at as i32 } else { -1 }
    }
}

/// `WordScorer.of(model)`: the model's scores held to at most 0, as a log probability is.
#[derive(Clone, Copy)]
pub struct ModelScorer<'m, 'a>(pub &'m NgramModel<'a>);

impl crate::lattice::WordScorer for ModelScorer<'_, '_> {
    #[inline]
    fn context(&self, prev2: i32, prev: i32) -> i64 {
        self.0.context(prev2, prev)
    }

    #[inline]
    fn trigrams(&self, context: i64) -> Trigrams {
        self.0.trigrams(context)
    }

    #[inline]
    fn score_after(&self, context: i64, trigrams: Trigrams, word: i32) -> f32 {
        java_min0(self.0.score_after(context, trigrams, word))
    }
}

/// Kotlin's `minOf(0f, x)`, which is Java's Math.min: NaN stays NaN, and -0 is below +0.
#[inline(always)]
pub fn java_min0(x: f32) -> f32 {
    if x.is_nan() || x < 0.0 || (x == 0.0 && x.is_sign_negative()) { x } else { 0.0 }
}

/// Kotlin's `maxOf` on floats, Java's `Math.max`: NaN wins, and +0 is above -0.
#[inline]
pub fn java_max(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        a
    } else if a == 0.0 && b == 0.0 && a.is_sign_negative() {
        b
    } else if a >= b {
        a
    } else {
        b
    }
}

#[cfg(test)]
mod tests {
    use super::{java_max, java_min0};

    // a pinyin file whose bigram runs are zeroed, its checksum made anew so only the runs' walk can tell
    fn zeroed_runs() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data");
        let mut buf = std::fs::read(path).expect("fixture.data");
        let rd32 = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        let rd64 = |b: &[u8], at: usize| u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) as usize;
        for e in 0..rd32(&buf, 16) as usize {
            let at = 24 + e * 24;
            if rd32(&buf, at) == super::section::UNI_BIGRAM_START as u32 {
                let (offset, length) = (rd64(&buf, at + 8), rd64(&buf, at + 16));
                buf[offset + 8..offset + length].fill(0);
                let crc = crate::data::crc32(&buf[offset..offset + length]);
                buf[at + 4..at + 8].copy_from_slice(&crc.to_le_bytes());
            }
        }
        buf
    }

    #[test]
    fn runs_are_walked_only_where_the_file_is_verified() {
        let buf = zeroed_runs();
        assert!(crate::data::PinyinData::open(&buf, false).is_ok(), "a signed pack's file opens unwalked");
        let e = crate::data::PinyinData::open(&buf, true).err().expect("a verified one is walked");
        assert!(e.0.contains("bigram runs"), "{}", e.0);
    }

    #[test]
    fn max_is_javas() {
        assert!(!java_max(-0.0, 0.0).is_sign_negative());
        assert!(!java_max(0.0, -0.0).is_sign_negative());
        assert!(java_max(f32::NAN, 1.0).is_nan());
        assert!(java_max(1.0, f32::NAN).is_nan());
    }

    #[test]
    fn min0_is_javas() {
        assert_eq!(java_min0(1.5), 0.0);
        assert_eq!(java_min0(-2.0), -2.0);
        assert!(java_min0(f32::NAN).is_nan());
        assert!(java_min0(-0.0).is_sign_negative());
        assert!(!java_min0(0.0).is_sign_negative());
    }
}

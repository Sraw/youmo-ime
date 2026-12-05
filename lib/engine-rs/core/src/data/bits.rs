// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Result, ensure, rd32, rd64};

/// Unsigned values of [width] bits each, packed into little-endian u64 words after an 8-byte header
/// (u32 width, u32 size): `engine/data/BitPacked.kt`.
#[derive(Clone, Copy)]
pub struct BitPacked<'a> {
    b: &'a [u8],
    width: u32,
    pub size: usize,
    mask: u64,
}

impl<'a> BitPacked<'a> {
    const HEADER_BYTES: usize = 8;
    pub const MAX_WIDTH: u32 = 31;

    pub fn new(b: &'a [u8]) -> Result<Self> {
        ensure!(b.len() >= Self::HEADER_BYTES, "truncated header");
        let width = rd32(b, 0);
        let size = rd32(b, 4) as i32;
        ensure!((1..=Self::MAX_WIDTH).contains(&width), "bad width {width}");
        ensure!(size >= 0, "bad size {size}");
        let words = (size as u64 * width as u64).div_ceil(64);
        ensure!(b.len() as u64 >= Self::HEADER_BYTES as u64 + words * 8, "truncated: {size} values of {width} bits");
        Ok(BitPacked { b, width, size: size as usize, mask: (1u64 << width) - 1 })
    }

    /// The same values read from [b], a copy of the bytes it was made over.
    #[inline(always)]
    pub(super) fn over<'b>(&self, b: &'b [u8]) -> BitPacked<'b> {
        BitPacked { b, width: self.width, size: self.size, mask: self.mask }
    }

    #[inline(always)]
    fn raw(&self, index: usize) -> u32 {
        let bit = index as u64 * self.width as u64;
        let word = Self::HEADER_BYTES + (bit >> 6) as usize * 8;
        let shift = (bit & 63) as u32;
        let mut v = rd64(self.b, word) >> shift;
        // a value across two words: the second is there, as the value's last bit is inside the checked size
        if shift + self.width > 64 {
            v |= rd64(self.b, word + 8) << (64 - shift);
        }
        (v & self.mask) as u32
    }

    #[inline(always)]
    pub fn get(&self, index: usize) -> i32 {
        assert!(index < self.size, "{index} of {}", self.size);
        self.raw(index) as i32
    }

    /// Index of the first value in [from, to) that is >= [key], for a range sorted ascending.
    #[inline]
    pub fn lower_bound(&self, from: usize, to: usize, key: i32) -> usize {
        assert!(from <= to && to <= self.size, "[{from}, {to}) of {}", self.size);
        let (mut lo, mut hi) = (from, to);
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if (self.raw(mid) as i32) < key { lo = mid + 1 } else { hi = mid }
        }
        lo
    }

    /// Non-decreasing from [first] to [end]: run starts, so every run a lookup reads is inside its array.
    pub fn check_runs(&self, what: &str, first: i32, end: i32) -> Result<()> {
        ensure!(self.size >= 1 && self.get(0) == first, "{what}: does not start at {first}");
        let mut prev = first;
        for i in 1..self.size {
            let v = self.get(i);
            ensure!(v >= prev, "{what}: decreases at {i}");
            prev = v;
        }
        ensure!(prev == end, "{what}: ends at {prev}, not {end}");
        Ok(())
    }

    pub fn check_below(&self, what: &str, limit: i32) -> Result<()> {
        for i in 0..self.size {
            ensure!(self.get(i) < limit, "{what}: {} at {i} is not below {limit}", self.get(i));
        }
        Ok(())
    }
}

/// A non-decreasing sequence in Elias-Fano form, with a select sample every [SAMPLE] values:
/// `engine/data/EliasFano.kt`. Header: u32 low width, u32 size, u32 upper words, u32 samples.
#[derive(Clone, Copy)]
pub struct EliasFano<'a> {
    b: &'a [u8],
    pub size: usize,
    low_width: u32,
    low_mask: u64,
    upper: usize,
    upper_words: usize,
    samples: usize,
}

const SAMPLE: usize = 64;
const MAX_UPPER_WORDS: i32 = i32::MAX / 64;

impl<'a> EliasFano<'a> {
    const HEADER_BYTES: usize = 16;

    pub fn new(b: &'a [u8]) -> Result<Self> {
        ensure!(b.len() >= Self::HEADER_BYTES, "truncated header");
        let low_width = rd32(b, 0);
        let size = rd32(b, 4) as i32;
        let upper_words = rd32(b, 8) as i32;
        let sample_count = rd32(b, 12) as i32;
        ensure!(low_width <= BitPacked::MAX_WIDTH, "bad low width {low_width}");
        ensure!(size >= 0, "bad size {size}");
        ensure!(
            (0..=MAX_UPPER_WORDS).contains(&upper_words)
                && sample_count >= 0
                && sample_count as u64 == (size as u64).div_ceil(SAMPLE as u64),
            "bad upper bits or samples"
        );
        let upper = Self::HEADER_BYTES + (size as u64 * low_width as u64).div_ceil(64) as usize * 8;
        let samples = upper + upper_words as usize * 8;
        ensure!(b.len() >= samples + sample_count as usize * 4, "truncated: {size} values");
        Ok(EliasFano {
            b,
            size: size as usize,
            low_width,
            low_mask: if low_width == 0 { 0 } else { (1u64 << low_width) - 1 },
            upper,
            upper_words: upper_words as usize,
            samples,
        })
    }

    #[inline(always)]
    fn word(&self, w: usize) -> u64 {
        assert!(w < self.upper_words, "upper word {w} of {}", self.upper_words);
        rd64(self.b, self.upper + w * 8)
    }

    // the upper bits' position of value [index]
    #[inline]
    fn select(&self, index: usize) -> usize {
        let start = rd32(self.b, self.samples + index / SAMPLE * 4) as usize;
        let mut left = (index % SAMPLE) as u32;
        let mut w = start >> 6;
        let mut bits = self.word(w) & (u64::MAX << (start & 63));
        loop {
            let count = bits.count_ones();
            if left < count {
                break;
            }
            left -= count;
            w += 1;
            bits = self.word(w);
        }
        w * 64 + select_in_word(bits, left) as usize
    }

    #[inline]
    fn next_set(&self, from: usize) -> usize {
        let mut w = from >> 6;
        let mut bits = self.word(w) & (u64::MAX << (from & 63));
        while bits == 0 {
            w += 1;
            bits = self.word(w);
        }
        w * 64 + bits.trailing_zeros() as usize
    }

    #[inline]
    fn value(&self, index: usize, bit: usize) -> i32 {
        let high = ((bit - index) as u64) << self.low_width;
        if self.low_width == 0 {
            return high as i32;
        }
        let at = index as u64 * self.low_width as u64;
        let word = Self::HEADER_BYTES + (at >> 6) as usize * 8;
        let shift = (at & 63) as u32;
        let mut low = rd64(self.b, word) >> shift;
        if shift + self.low_width > 64 {
            low |= rd64(self.b, word + 8) << (64 - shift);
        }
        (high | (low & self.low_mask)) as i32
    }

    /// Values [index] and [index] + 1: a run's start and end.
    #[inline]
    pub fn run(&self, index: usize) -> (i32, i32) {
        assert!(index + 1 < self.size, "{index} and the next of {}", self.size);
        let bit = self.select(index);
        (self.value(index, bit), self.value(index + 1, self.next_set(bit + 1)))
    }

    /// Every value read in order, its samples checked, non-decreasing from [first] to [end].
    pub fn check_runs(&self, what: &str, first: i32, end: i32) -> Result<()> {
        ensure!(self.size >= 1, "{what}: empty");
        let mut w = 0;
        let mut bits = if self.upper_words > 0 { self.word(0) } else { 0 };
        let mut prev = first;
        for i in 0..self.size {
            while bits == 0 {
                w += 1;
                ensure!(w < self.upper_words, "{what}: {i} of {} values", self.size);
                bits = self.word(w);
            }
            let bit = w * 64 + bits.trailing_zeros() as usize;
            bits &= bits - 1;
            if i % SAMPLE == 0 {
                ensure!(rd32(self.b, self.samples + i / SAMPLE * 4) as usize == bit, "{what}: sample {}", i / SAMPLE);
            }
            let v = self.value(i, bit);
            if i == 0 {
                ensure!(v == first, "{what}: does not start at {first}");
            } else {
                ensure!(v >= prev, "{what}: decreases at {i}");
            }
            prev = v;
        }
        ensure!(prev == end, "{what}: ends at {prev}, not {end}");
        Ok(())
    }
}

#[inline]
fn select_in_word(bits: u64, rank: u32) -> u32 {
    let (mut x, mut r, mut at) = (bits, rank, 0u32);
    let mut width = 32u32;
    while width > 0 {
        let count = (x & ((1u64 << width) - 1)).count_ones();
        if r >= count {
            r -= count;
            x >>= width;
            at += width;
        }
        width >>= 1;
    }
    at
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// BitPacked.write's bytes.
    pub(crate) fn packed(width: u32, values: &[u32]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&(values.len() as u32).to_le_bytes());
        let words = (values.len() as u64 * width as u64).div_ceil(64) as usize;
        let mut w = vec![0u64; words];
        for (i, &v) in values.iter().enumerate() {
            let bit = i as u64 * width as u64;
            let (word, shift) = ((bit >> 6) as usize, (bit & 63) as u32);
            w[word] |= (v as u64) << shift;
            if shift + width > 64 {
                w[word + 1] |= (v as u64) >> (64 - shift);
            }
        }
        for x in w {
            out.extend_from_slice(&x.to_le_bytes());
        }
        out
    }

    /// EliasFano.Builder's bytes.
    pub(crate) fn elias_fano(values: &[u32]) -> Vec<u8> {
        let size = values.len() as u64;
        let max = values.last().copied().unwrap_or(0) as u64;
        let low_width = if size == 0 || max <= size { 0 } else { 63 - (max / size).leading_zeros() };
        let upper_bits = size + (max >> low_width) + 1;
        let upper_words = upper_bits.div_ceil(64) as usize;
        let mut low = vec![0u64; (size * low_width as u64).div_ceil(64) as usize];
        let mut upper = vec![0u64; upper_words];
        let mut samples = Vec::new();
        for (i, &v) in values.iter().enumerate() {
            let v = v as u64;
            if low_width > 0 {
                let bit = i as u64 * low_width as u64;
                let (word, shift) = ((bit >> 6) as usize, (bit & 63) as u32);
                let l = v & ((1 << low_width) - 1);
                low[word] |= l << shift;
                if shift + low_width > 64 {
                    low[word + 1] |= l >> (64 - shift);
                }
            }
            let at = (v >> low_width) + i as u64;
            upper[(at >> 6) as usize] |= 1 << (at & 63);
            if i % SAMPLE == 0 {
                samples.push(at as u32);
            }
        }
        let mut out = Vec::new();
        for v in [low_width, size as u32, upper_words as u32, samples.len() as u32] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        low.iter().chain(&upper).for_each(|x| out.extend_from_slice(&x.to_le_bytes()));
        samples.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes()));
        out
    }

    #[test]
    fn bit_packed_reads_across_words() {
        let values: Vec<u32> = (0..200).map(|i| (i * 7919) % (1 << 13)).collect();
        let bytes = packed(13, &values);
        let p = BitPacked::new(&bytes).unwrap();
        assert_eq!(p.size, 200);
        for (i, &v) in values.iter().enumerate() {
            assert_eq!(p.get(i), v as i32);
        }
        let sorted: Vec<u32> = (0..100).map(|i| i * 3).collect();
        let bytes = packed(9, &sorted);
        let p = BitPacked::new(&bytes).unwrap();
        assert_eq!(p.lower_bound(0, 100, 30), 10);
        assert_eq!(p.lower_bound(0, 100, 31), 11);
        assert_eq!(p.lower_bound(0, 100, 1000), 100);
        assert!(p.check_runs("runs", 0, 297).is_ok());
        assert_eq!(p.check_runs("runs", 0, 300).unwrap_err().0, "runs: ends at 297, not 300");
    }

    #[test]
    fn bit_packed_refuses_a_short_file() {
        let bytes = packed(13, &[1, 2, 3, 4, 5, 6]);
        assert!(BitPacked::new(&bytes[..bytes.len() - 1]).is_err());
        assert!(BitPacked::new(&packed(32, &[1])).is_err());
    }

    #[test]
    fn elias_fano_reads_runs() {
        let values: Vec<u32> = (0..1000u32).map(|i| i * i / 7).collect();
        let bytes = elias_fano(&values);
        let ef = EliasFano::new(&bytes).unwrap();
        for i in 0..999 {
            assert_eq!(ef.run(i), (values[i] as i32, values[i + 1] as i32), "run {i}");
        }
        assert!(ef.check_runs("runs", 0, *values.last().unwrap() as i32).is_ok());
        let flat = elias_fano(&[0, 0, 0, 5, 5]);
        let ef = EliasFano::new(&flat).unwrap();
        assert_eq!(ef.run(2), (0, 5));
        assert_eq!(ef.run(3), (5, 5));
    }
}

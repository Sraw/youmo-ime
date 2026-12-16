// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A data file's bytes, as the engine's readers (`youmo_engine::data`) take them.

use crate::text::{Result, ensure, utf16_len};
use std::collections::BTreeMap;
use youmo_engine::data::{BitPacked, DataFile, crc32};

const HEADER_BYTES: usize = 24;
const ENTRY_BYTES: usize = 24;
const MAX_META_BYTES: usize = 64 * 1024;

/// A [DataFile] of [kind] at [version] being put together.
pub struct Writer {
    kind: u32,
    version: u32,
    sections: BTreeMap<i32, Vec<u8>>,
}

impl Writer {
    pub fn new(kind: u32, version: u32) -> Writer {
        Writer { kind, version, sections: BTreeMap::new() }
    }

    pub fn add(&mut self, id: i32, bytes: Vec<u8>) {
        assert!(self.sections.insert(id, bytes).is_none(), "section {id} added twice");
    }

    /// `key=value` lines, in the order given.
    pub fn meta(&mut self, id: i32, meta: &[(String, String)]) -> Result<()> {
        let mut out = String::new();
        for (k, v) in meta {
            ensure!(!k.contains(['=', '\n', '\r']) && !v.contains(['\n', '\r']), "bad meta entry {k}={v}");
            out.push_str(&format!("{k}={v}\n"));
        }
        ensure!(out.len() <= MAX_META_BYTES, "meta section of {} bytes, over {MAX_META_BYTES}", out.len());
        self.add(id, out.into_bytes());
        Ok(())
    }

    pub fn strings<'s>(&mut self, offsets: i32, chars: i32, strings: impl Iterator<Item = &'s str> + Clone) {
        let mut at = 0;
        let starts: Vec<i32> = std::iter::once(0)
            .chain(strings.clone().map(|s| {
                at += utf16_len(s) as i32;
                at
            }))
            .collect();
        self.add(offsets, packed(&starts));
        self.add(chars, strings.flat_map(|s| s.encode_utf16().flat_map(u16::to_le_bytes)).collect());
    }

    pub fn bytes(&self) -> Vec<u8> {
        let align = |n: usize| (n + 7) & !7;
        let mut out = b"FCITXIME".to_vec();
        for v in [DataFile::VERSION, self.kind, self.sections.len() as u32, self.version] {
            out.extend(v.to_le_bytes());
        }
        let mut offset = align(HEADER_BYTES + self.sections.len() * ENTRY_BYTES);
        for (id, bytes) in &self.sections {
            out.extend(id.to_le_bytes());
            out.extend(crc32(bytes).to_le_bytes());
            out.extend((offset as u64).to_le_bytes());
            out.extend((bytes.len() as u64).to_le_bytes());
            offset = align(offset + bytes.len());
        }
        for bytes in self.sections.values() {
            out.resize(align(out.len()), 0);
            out.extend(bytes);
        }
        out
    }
}

/// A [BitPacked]'s bytes.
pub fn packed(values: &[i32]) -> Vec<u8> {
    let max = values.iter().copied().max().unwrap_or(0).max(0) as u32;
    let width = (u32::BITS - max.leading_zeros()).max(1);
    assert!(width <= BitPacked::MAX_WIDTH && values.iter().all(|&v| v >= 0), "values to pack are not negative");
    let mut out = Vec::with_capacity(8 + (values.len() * width as usize).div_ceil(64) * 8);
    out.extend(width.to_le_bytes());
    out.extend((values.len() as u32).to_le_bytes());
    let (mut word, mut used) = (0u64, 0u32);
    for &v in values {
        word |= (v as u64) << used;
        used += width;
        if used >= 64 {
            out.extend(word.to_le_bytes());
            used -= 64;
            word = if used == 0 { 0 } else { v as u64 >> (width - used) };
        }
    }
    if used > 0 {
        out.extend(word.to_le_bytes());
    }
    out
}

/// An [EliasFano](youmo_engine::data::EliasFano)'s bytes; [values] never decrease.
pub fn elias_fano(values: &[i32]) -> Vec<u8> {
    const SAMPLE: usize = 64;
    let (size, max) = (values.len(), values.last().copied().unwrap_or(0).max(0) as u64);
    let low_width = if size == 0 { 0 } else { ((max + 1) / size as u64).max(1).ilog2() };
    let mut upper = vec![0u64; (size as u64 + (max >> low_width) + 1).div_ceil(64) as usize];
    let mut samples = Vec::with_capacity(size.div_ceil(SAMPLE));
    let mut low = Vec::new();
    let (mut word, mut used) = (0u64, 0u32);
    for (i, &v) in values.iter().enumerate() {
        assert!(v >= 0 && (i == 0 || v >= values[i - 1]), "values decrease at {i}");
        let v = v as u64;
        if low_width > 0 {
            let bits = v & ((1 << low_width) - 1);
            word |= bits << used;
            used += low_width;
            if used >= 64 {
                low.push(word);
                used -= 64;
                word = if used == 0 { 0 } else { bits >> (low_width - used) };
            }
        }
        let bit = (v >> low_width) as usize + i;
        upper[bit >> 6] |= 1 << (bit & 63);
        if i % SAMPLE == 0 {
            samples.push(bit as u32);
        }
    }
    if used > 0 {
        low.push(word);
    }
    let mut out = Vec::new();
    for v in [low_width, size as u32, upper.len() as u32, samples.len() as u32] {
        out.extend(v.to_le_bytes());
    }
    for w in low.iter().chain(&upper) {
        out.extend(w.to_le_bytes());
    }
    for s in &samples {
        out.extend(s.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_engine::data::EliasFano;

    #[test]
    fn the_engine_reads_back_what_is_packed() {
        for values in [vec![], vec![0], vec![5, 0, 1 << 20, 7], (0..500).map(|i| i * 13 % 257).collect::<Vec<_>>()] {
            let bytes = packed(&values);
            let read = BitPacked::new(&bytes).unwrap();
            assert_eq!((0..read.size).map(|i| read.get(i)).collect::<Vec<_>>(), values);
        }
        let runs = |v: &[i32]| v.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>();
        for values in [vec![0], vec![3, 3, 3], (0..500).map(|i| i * i / 7).collect::<Vec<_>>(), vec![0, i32::MAX - 1]] {
            let bytes = elias_fano(&values);
            let read = EliasFano::new(&bytes).unwrap();
            assert_eq!((0..read.size - 1).map(|i| read.run(i)).collect::<Vec<_>>(), runs(&values));
        }
    }

    #[test]
    fn the_engine_opens_what_is_written() {
        let mut w = Writer::new(2, 1);
        w.add(7, vec![1, 2, 3]);
        w.meta(1, &[("a".into(), "1".into())]).unwrap();
        w.strings(2, 3, ["甲", "", "\u{20BB7}"].into_iter());
        let bytes = w.bytes();
        let file = DataFile::open(&bytes, 2, 1, true).unwrap();
        assert_eq!(file.section(7).unwrap(), [1, 2, 3]);
        assert_eq!(file.meta(1).unwrap()["a"], "1");
        let offsets = file.bit_packed(2).unwrap();
        assert_eq!((0..4).map(|i| offsets.get(i)).collect::<Vec<_>>(), [0, 1, 1, 3]);
        assert!(w.meta(4, &[("a=b".into(), String::new())]).is_err());
    }
}

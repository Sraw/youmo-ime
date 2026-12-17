// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The engine's compiled data as the Kotlin engine reads it (`engine/data`): the container ([`DataFile`]), its
//! packed arrays ([`BitPacked`], [`EliasFano`]), codebooks, and `pinyin.data`'s vocabulary, dictionary,
//! language model and word layers ([`PinyinData`]); code tables ([`CodeTable`] over [`StringTable`]s: the tables'
//! and 笔画's `stroke.data`), the model's words by text ([`WordIndex`]) and `charinfo.data`'s stroke orders
//! ([`CharInfo`]). Little-endian and read in place, so a mapped file costs no heap.
//!
//! Every size is checked as a file is opened, as the Kotlin constructors check it: a damaged or hostile file
//! is a [`DataError`], never a read out of bounds. The n-gram runs and Elias-Fano samples are walked only when
//! opened with `verify`; the app opens without it and relies on the signed pack, so a damaged one can panic later.

mod bits;
mod bytes;
mod char_info;
mod char_levels;
pub(crate) mod code_table;
mod file;
mod ngram;
mod pinyin_data;
mod tone_table;
mod word_index;
pub mod write;

pub use bits::{BitPacked, EliasFano};
pub use bytes::Bytes;
pub use char_info::{CharEntry, CharInfo, section as char_info_sections};
pub use char_levels::{CharLevels, Level};
pub use code_table::{CodeTable, StringTable, Units, section as code_table_sections};
pub use file::DataFile;
pub use ngram::{ModelScorer, NgramModel, Trigrams, java_max, java_min0, section as ngram_sections};
pub use pinyin_data::{
    Misreading, PinyinData, PinyinDictionary, Vocabulary, WordLayers, decode_table, section as pinyin_sections,
};
pub use tone_table::ToneTable;
pub use word_index::{WordIndex, WordSlots};

use std::fmt;

/// A vocabulary id for no word: text kept as typed, or no context.
pub const NO_WORD: i32 = -1;

/// A data file that cannot be read: damaged, of another version, or built for another syllable table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataError(pub String);

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DataError {}

pub type Result<T> = std::result::Result<T, DataError>;

macro_rules! ensure {
    ($cond:expr, $($msg:tt)+) => {
        if !$cond {
            return Err($crate::data::DataError(format!($($msg)+)));
        }
    };
}
pub(crate) use ensure;

#[inline(always)]
pub(crate) fn rd64(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

#[inline(always)]
pub(crate) fn rd32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

#[inline(always)]
pub(crate) fn rdf32(b: &[u8], at: usize) -> f32 {
    f32::from_bits(rd32(b, at))
}

/// CRC-32 (IEEE), java.util.zip.CRC32's: the sections' checksums and the syllable table's.
pub fn crc32(bytes: &[u8]) -> u32 {
    crc32_on(0, bytes)
}

/// [crc32] of what gave [crc], then [bytes]: a stream's, a piece at a time.
pub(crate) fn crc32_on(crc: u32, bytes: &[u8]) -> u32 {
    // slicing by 8: the JVM's CRC32 runs on the CPU's crc32 instructions, a byte at a time is ~5x slower
    const fn tables() -> [[u32; 256]; 8] {
        let mut t = [[0u32; 256]; 8];
        let mut i = 0;
        while i < 256 {
            let mut c = i as u32;
            let mut k = 0;
            while k < 8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
                k += 1;
            }
            t[0][i] = c;
            i += 1;
        }
        let mut s = 1;
        while s < 8 {
            let mut i = 0;
            while i < 256 {
                let c = t[s - 1][i];
                t[s][i] = (c >> 8) ^ t[0][(c & 0xff) as usize];
                i += 1;
            }
            s += 1;
        }
        t
    }
    static T: [[u32; 256]; 8] = tables();
    let mut crc = !crc;
    let mut chunks = bytes.chunks_exact(8);
    for c in &mut chunks {
        let one = crc ^ u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        let two = u32::from_le_bytes([c[4], c[5], c[6], c[7]]);
        crc = T[7][(one & 0xff) as usize]
            ^ T[6][((one >> 8) & 0xff) as usize]
            ^ T[5][((one >> 16) & 0xff) as usize]
            ^ T[4][(one >> 24) as usize]
            ^ T[3][(two & 0xff) as usize]
            ^ T[2][((two >> 8) & 0xff) as usize]
            ^ T[1][((two >> 16) & 0xff) as usize]
            ^ T[0][(two >> 24) as usize];
    }
    for &b in chunks.remainder() {
        crc = T[0][((crc ^ b as u32) & 0xff) as usize] ^ (crc >> 8);
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_is_javas() {
        assert_eq!(crc32(b""), 0);
        // java.util.zip.CRC32 of "123456789", the check value of CRC-32/ISO-HDLC
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn crc32_by_eight_is_the_bytewise_one_at_any_length_and_split() {
        fn bytewise(crc: u32, bytes: &[u8]) -> u32 {
            let mut crc = !crc;
            for &b in bytes {
                crc ^= b as u32;
                for _ in 0..8 {
                    crc = if crc & 1 != 0 { 0xEDB8_8320 ^ (crc >> 1) } else { crc >> 1 };
                }
            }
            !crc
        }
        let bytes: Vec<u8> = (0u32..300).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        for n in 0..bytes.len() {
            assert_eq!(crc32(&bytes[..n]), bytewise(0, &bytes[..n]), "{n}");
            let cut = n / 3;
            assert_eq!(crc32_on(crc32(&bytes[..cut]), &bytes[cut..n]), bytewise(0, &bytes[..n]), "{n} at {cut}");
        }
    }
}

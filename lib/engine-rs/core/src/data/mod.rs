// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The engine's compiled data as the Kotlin engine reads it (`engine/data`): the container ([`DataFile`]), its
//! packed arrays ([`BitPacked`], [`EliasFano`]), codebooks, and `pinyin.data`'s vocabulary, dictionary,
//! language model and word layers ([`PinyinData`]); code tables ([`CodeTable`] over [`StringTable`]s: the tables'
//! and 笔画's `stroke.data`), the model's words by text ([`WordIndex`]) and `charinfo.data`'s stroke orders
//! ([`CharInfo`]). Little-endian and read in place, so a mapped file costs no heap.
//!
//! Every size is checked as a file is opened, as the Kotlin constructors check it: a damaged or hostile file
//! is a [`DataError`], never a read out of bounds. A read past what was checked panics, which is a bug.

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

pub use bits::{BitPacked, EliasFano};
pub use bytes::Bytes;
pub use char_info::{CharEntry, CharInfo};
pub use char_levels::{CharLevels, Level};
pub use code_table::{CodeTable, StringTable};
pub use file::DataFile;
pub use ngram::{ModelScorer, NgramModel, Trigrams, java_max, java_min0};
pub use pinyin_data::{Misreading, PinyinData, PinyinDictionary, Vocabulary, WordLayers, decode_table};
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
pub(crate) fn crc32(bytes: &[u8]) -> u32 {
    crc32_on(0, bytes)
}

/// [crc32] of what gave [crc], then [bytes]: a stream's, a piece at a time.
pub(crate) fn crc32_on(crc: u32, bytes: &[u8]) -> u32 {
    const fn table() -> [u32; 256] {
        let mut t = [0u32; 256];
        let mut i = 0;
        while i < 256 {
            let mut c = i as u32;
            let mut k = 0;
            while k < 8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
                k += 1;
            }
            t[i] = c;
            i += 1;
        }
        t
    }
    static TABLE: [u32; 256] = table();
    let mut crc = !crc;
    for &b in bytes {
        crc = TABLE[((crc ^ b as u32) & 0xff) as usize] ^ (crc >> 8);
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
}

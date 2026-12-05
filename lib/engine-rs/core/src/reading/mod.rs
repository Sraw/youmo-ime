// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Readings shown beside candidates and on cards (`engine/reading/`): tones per character and word
//! ([`ToneTable`](crate::data::ToneTable)), each character's readings and example words ([`CharReadings`]),
//! a candidate's reading per character in pinyin or zhuyin ([`CandidateReadings`]), and the character's and
//! word's cards.

mod candidate_readings;
mod cards;
mod char_readings;
pub mod dump;
mod tone_mark;
pub(crate) use tone_mark::decompose;

pub use crate::pinyin::Zhuyin;
pub use candidate_readings::{CandidateReadings, MORE, ReadingStyle, WordReading};
pub use cards::{CandidateCard, CardReading, CharCard, CharRow, Part, WordCard, WordRow, Words};
pub use char_readings::CharReadings;
pub use tone_mark::ToneMark;

use crate::pinyin::syllables;

/// `ReadingTable.MAINLAND`.
pub const MAINLAND: &str = "mainland";

/// `Zhuyin.symbols`: every symbol a syllable may use, initials first.
pub const ZHUYIN_SYMBOLS: &str = "ㄅㄆㄇㄈㄉㄊㄋㄌㄍㄎㄏㄐㄑㄒㄓㄔㄕㄖㄗㄘㄙㄧㄨㄩㄚㄛㄜㄝㄞㄟㄠㄡㄢㄣㄤㄥㄦ";

/// Which tone each character of a word has read a given way: shown in candidates, checked against typed tones
/// (`ReadingTable.kt`). Only [`MAINLAND`] exists.
pub trait ReadingTable {
    fn name(&self) -> &str;

    /// Per code point of [text] read as [syllables], [`ToneMark::NONE`] where unknown; [word] is its data id or
    /// -1 (by characters alone). None if [syllables] are not one per code point.
    fn tones(&self, text: &str, syllables: &[i32], word: i32) -> Option<Vec<i32>>;

    /// True for a character the table does not know.
    fn allows(&self, code_point: i32, syllable: i32, tone: i32) -> bool;
}

/// `Reading`: [tone] is 1–4 or [`ToneMark::NEUTRAL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Reading {
    pub syllable: i32,
    pub tone: i32,
}

impl Reading {
    /// háng
    pub fn pinyin(&self) -> String {
        ToneMark::pinyin(syllables().spelling(self.syllable), self.tone)
    }

    /// ㄏㄤˊ; empty for a syllable zhuyin does not write.
    pub fn zhuyin(&self) -> String {
        Zhuyin::of(self.syllable).map_or(String::new(), |z| ToneMark::zhuyin(&String::from_utf16_lossy(z), self.tone))
    }
}

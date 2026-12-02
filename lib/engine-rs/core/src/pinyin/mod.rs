// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Keys into syllables (`engine/pinyin`): the syllable table, the spelling index, and the segmenters, which
//! cut what is typed into a [`SyllableGraph`] of every reading.

mod fuzzy;
mod graph;
mod keys;
mod latin;
mod segmenter;
mod spelling_index;
mod syllables;

pub use fuzzy::Fuzzy;
pub use graph::{Kind, SEPARATOR, SyllableGraph, is_separator, tone_of};
pub use keys::{Near, SlipCost, Slips, Touch, key_neighbours};
pub use latin::{LatinSource, LatinWords, UserLatinWords, is_letter, letter_syllable};
pub use segmenter::{PinyinSegmenter, SLIP};
pub use spelling_index::{SpellingIndex, SyllableMatches};
pub use syllables::{Syllables, syllables};

/// [SyllableMatches] flags: how a syllable is reached.
pub mod flags {
    pub const FUZZY: i32 = 1;
    pub const TYPO: i32 = 2;
    pub const COMPLETION: i32 = 4;
    pub const NEIGHBOUR: i32 = 8;
    pub const ABBREV: i32 = 16;
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Keys into syllables (`engine/pinyin`): the syllable table, the spelling index, and full pinyin's
//! segmenter, which cuts what is typed into a [`SyllableGraph`] of every reading.
//!
//! Ported so far: full pinyin with typos on or off. Not yet: fuzzy pairs, slips onto neighbour keys, Latin
//! words, 双拼, the nine keys and the grouped keyboards.

mod graph;
mod segmenter;
mod spelling_index;
mod syllables;

pub use graph::{Kind, SEPARATOR, SyllableGraph};
pub use segmenter::PinyinSegmenter;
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

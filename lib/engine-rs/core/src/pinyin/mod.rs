// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Keys into syllables (`engine/pinyin`): the syllable table, the spelling index, and the segmenters, which
//! cut what is typed into a [`SyllableGraph`] of every reading.

mod corrections;
mod fuzzy;
mod graph;
mod grouped_shuangpin;
mod keyed;
#[cfg(test)]
mod keyed_reading_tests;
mod keys;
mod latin;
#[cfg(test)]
mod neighbour_slip_tests;
mod nine_keys;
pub mod own_schemes;
pub mod scheme_file;
mod segmenter;
mod settings_memo;
mod shuangpin;
mod spelling_index;
mod syllables;
mod t9;
mod zhuyin;

pub use corrections::Corrections;
pub use fuzzy::Fuzzy;
pub(crate) use graph::skip_separators;
pub use graph::{Hold, Kind, SEPARATOR, SyllableGraph, is_separator, tone_of};
pub use grouped_shuangpin::GroupedShuangpinSegmenter;
pub use keyed::{Keyed, Pin};
pub use keys::{Meant, Near, Slip, SlipCost, Slips, Touch, key_neighbours};
pub use latin::{LatinSource, LatinWords, UserLatinWords, is_letter, letter_syllable, marked_on_keys};
pub use nine_keys::{CHAIZI, KEY_DP, NineKeyLetters, place};
pub use segmenter::{PinyinSegmenter, SLIP};
pub use shuangpin::{CAPITAL_U, SHUANGPIN_SLIP, ShuangpinScheme, ShuangpinSegmenter, taken_letter};
pub(crate) use spelling_index::split;
pub use spelling_index::{SpellingIndex, SyllableMatches, split as split_spelling};
pub use syllables::{Syllables, syllables};
pub use t9::{KeySpelling, T9Segmenter};
pub use zhuyin::{GROUP_SYMBOLS, Zhuyin, ZhuyinKeys};

/// How the keys of an input were typed, a place each.
#[derive(Clone, Copy, Default)]
pub struct Typed<'a> {
    /// Where across its key each was tapped (NaN none), weighed on two-letter grouped keys.
    pub taps: Option<&'a [f32]>,
    /// The key tapped and its neighbours, for reading slips.
    pub touches: Option<&'a [Option<Touch>]>,
    /// Whether each was typed a key at a time, on glass or a hardware keyboard: neither glided nor a letter chosen. Only
    /// those are read as pressed twice, left out or swapped; None, none are.
    pub by_hand: Option<&'a [bool]>,
    /// What was taken off a bar over keys left as typed.
    pub pins: &'a [Pin],
    /// The input here is cut from a longer one: its last syllable is not still being typed.
    pub goes_on: bool,
}

/// Turns typed input into the syllables it may stand for, for every pinyin input style (`Segmenter.kt`).
pub trait Segmenter {
    fn segment_typed(&self, input: &[u16], typed: &Typed) -> SyllableGraph;

    /// [taps] and [touches] as in [Typed].
    fn segment_touched(&self, input: &[u16], taps: Option<&[f32]>, touches: Option<&[Option<Touch>]>) -> SyllableGraph {
        self.segment_typed(input, &Typed { taps, touches, ..Typed::default() })
    }

    fn segment(&self, input: &str) -> SyllableGraph {
        self.segment_touched(&input.encode_utf16().collect::<Vec<_>>(), None, None)
    }

    /// What a keyboard hands to the engine for this style.
    fn reads(&self, c: u16) -> bool {
        (b'a' as u16..=b'z' as u16).contains(&c)
    }

    /// False where [c] can only be punctuation after [before] (双拼's `;` final with no initial).
    fn reads_after(&self, _before: &[u16], _c: u16) -> bool {
        true
    }

    /// False for grouped keys, whose input is codes with syllables taken off a bar.
    fn types_letters(&self) -> bool {
        true
    }

    /// False in 双拼, where built-in phrase keys (`sj`, `xq`) spell syllables whose words they would push down.
    fn spells_full_pinyin(&self) -> bool {
        true
    }

    /// How [syllable] is typed in letters, for common-word keys: pinyin, or 双拼's taught keys; None if it cannot be.
    fn typed_as(&self, syllable: i32) -> Option<String> {
        Some(syllables().spelling(syllable).to_string())
    }

    /// [text] as shown or committed: grouped keys' codes as letters; letters typed elsewhere as they are.
    fn as_typed(&self, text: &[u16]) -> Vec<u16> {
        text.to_vec()
    }

    /// How many letters of [shown], a syllable's pinyin typed by the letters [keys], are its first key's; None where keys
    /// do not stand for an initial and a final (all but 双拼).
    fn first_key_letters(&self, _keys: &[u16], _shown: &[u16]) -> Option<usize> {
        None
    }

    /// 简拼 (the settings' switch): false, a key read as an initial alone only at the end, as a syllable still being
    /// typed.
    fn initials_alone(&self) -> bool {
        true
    }

    /// `phraseWays`: the letters a typed character may be in a phrase key (zhuyin's pinyin, 乱序17's initials); None:
    /// itself.
    fn phrase_ways(&self, _c: u16) -> Option<Vec<String>> {
        None
    }
}

/// [SyllableMatches] flags: how a syllable is reached.
pub mod flags {
    pub const FUZZY: i32 = 1;
    pub const TYPO: i32 = 2;
    pub const COMPLETION: i32 = 4;
    pub const NEIGHBOUR: i32 = 8;
    pub const ABBREV: i32 = 16;
    /// Through a key pressed twice, left out or swapped.
    pub const FIXED: i32 = 32;
    /// The first and the second of two syllables whose keys at the border are swapped: only the one after the other.
    pub const SWAP_OUT: i32 = 64;
    pub const SWAP_IN: i32 = 128;

    /// A word read [so_far] (0 at its start) going on over a match of [flags]: what it is then, None if it may not. One
    /// key pressed twice, left out or swapped a word; it does not end while [SWAP_OUT] is in it. Whatever walks a graph
    /// word by word over such edges asks it: the lattice's `collect` and `collect_start`, `session/reading.rs`'s and
    /// `session/habit_order.rs`'s walks; `session/retype.rs`'s knows no words, so only of [SWAP_OUT].
    #[inline]
    pub fn goes_on(so_far: i32, flags: i32) -> Option<i32> {
        if (so_far & SWAP_OUT != 0) != (flags & SWAP_IN != 0) {
            return None;
        }
        if flags & SWAP_IN != 0 {
            return Some(FIXED);
        }
        if so_far & flags & FIXED != 0 { None } else { Some((so_far | flags) & (FIXED | SWAP_OUT)) }
    }
}

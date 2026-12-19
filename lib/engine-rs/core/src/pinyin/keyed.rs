// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `KeyedSegmenter`: a segmenter of grouped keys, whose input is key codes and whose syllables are taken off a bar.

use super::graph::{SEPARATOR, SyllableGraph};
use super::keys::Touch;
use super::nine_keys::NineKeyLetters;
use super::{Segmenter, syllables};
use crate::text::Text;

/// A syllable or initial taken off the bar for [keys] keys at [at], the keys left in the input ([Keyed::pins]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pin {
    pub at: usize,
    pub keys: usize,
    pub spelling: Text,
}

/// `KeyedSegmenter`: input is key codes; syllables shown spelt and taken off a bar, a taken one standing in the
/// input as its letters and a separator.
pub trait Keyed: Segmenter {
    fn letters(&self) -> &NineKeyLetters;

    /// Whether the input stays as typed, a syllable taken being a [Pin] on its keys: a letter keyboard whose keys read
    /// several syllables (乱序17), so what it learned stays its own.
    fn pins(&self) -> bool {
        false
    }

    /// [segment_touched](Segmenter::segment_touched) with the places of [pins] read as taken.
    fn segment_pinned(&self, input: &[u16], touches: Option<&[Option<Touch>]>, _pins: &[Pin]) -> SyllableGraph {
        self.segment_touched(input, None, touches)
    }

    /// What stands in the input for the letter [c] (a capital) taken off the bar.
    fn letter_taken(&self, c: u16) -> u16 {
        c
    }

    /// `isKey`: a key code, or a letter typed as itself where there are such.
    fn is_key(&self, c: u16) -> bool;

    /// `initialsOf`: initials [code] may start a syllable with, for the bar's 简拼.
    fn initials_of(&self, code: u16) -> Vec<String>;

    /// `started`: how [syllable] shows when [keys] keys do not yet type it whole.
    fn started(&self, syllable: i32, keys: usize) -> Vec<u16>;

    /// `takenAs`: a bar-taken [spelling] as a custom phrase key, each way it is typed in letters.
    fn taken_as(&self, spelling: &str) -> Vec<String> {
        vec![spelling.to_string()]
    }

    /// `spelt`: pinyin, or symbols on zhuyin keyboards.
    fn spelt(&self, syllable: i32) -> Vec<u16> {
        syllables().spelling(syllable).encode_utf16().collect()
    }

    /// `shownOffered`: how a bar-offered syllable or initial shows.
    fn shown_offered(&self, offered: &[u16]) -> Vec<u16> {
        offered.to_vec()
    }

    /// `keysOffered`: a bar-offered syllable as the keys that type it; None: as shown. Only grouped 双拼 says.
    fn keys_offered(&self, _offered: &[u16]) -> Option<Vec<u16>> {
        None
    }

    /// `keyOf`: the key a bar-offered initial is taken as (zhuyin's symbol); None: as letters and a separator.
    fn key_of(&self, _offered: &[u16]) -> Option<u16> {
        None
    }

    /// `separates`: the separator, or a tone on zhuyin keyboards.
    fn separates(&self, c: u16) -> bool {
        c == SEPARATOR
    }

    /// `keysShown`: how [syllable] read off [text] shows as the keys pressed; None: as typed. Only grouped 双拼 says.
    fn keys_shown(&self, _text: &[u16], _syllable: i32) -> Option<Vec<u16>> {
        None
    }

    /// `endsSyllable`. Only grouped 双拼 says.
    fn ends_syllable_after(&self, _lead: &[u16], _final_key: u16) -> bool {
        false
    }

    /// `spaceTone`: what a space after a toneless syllable types (大千's first tone).
    fn space_tone(&self) -> Option<u16> {
        None
    }

    /// `tonesBySpace`: whether a space after [before] is [space_tone](Self::space_tone).
    fn tones_by_space(&self, before: &[u16]) -> bool {
        self.space_tone().is_some() && before.last().is_some_and(|&c| self.is_key(c))
    }
}

/// `ZhuyinKeys.PINYIN_WAYS`: pinyin letters each symbol may stand for in a phrase key, loosely.
pub(crate) fn pinyin_ways(symbol: u16) -> &'static [&'static str] {
    const WAYS: [(char, &[&str]); 37] = [
        ('ㄅ', &["b"]),
        ('ㄆ', &["p"]),
        ('ㄇ', &["m"]),
        ('ㄈ', &["f"]),
        ('ㄉ', &["d"]),
        ('ㄊ', &["t"]),
        ('ㄋ', &["n"]),
        ('ㄌ', &["l"]),
        ('ㄍ', &["g"]),
        ('ㄎ', &["k"]),
        ('ㄏ', &["h"]),
        ('ㄐ', &["j"]),
        ('ㄑ', &["q"]),
        ('ㄒ', &["x"]),
        ('ㄓ', &["zh", "zhi"]),
        ('ㄔ', &["ch", "chi"]),
        ('ㄕ', &["sh", "shi"]),
        ('ㄖ', &["r", "ri"]),
        ('ㄗ', &["z", "zi"]),
        ('ㄘ', &["c", "ci"]),
        ('ㄙ', &["s", "si"]),
        ('ㄚ', &["a"]),
        ('ㄛ', &["o"]),
        ('ㄜ', &["e"]),
        ('ㄝ', &["e"]),
        ('ㄞ', &["ai"]),
        ('ㄟ', &["ei", "i"]),
        ('ㄠ', &["ao"]),
        ('ㄡ', &["ou", "u"]),
        ('ㄢ', &["an"]),
        ('ㄣ', &["en", "n"]),
        ('ㄤ', &["ang"]),
        ('ㄥ', &["eng", "ng"]),
        ('ㄦ', &["er", "r"]),
        ('ㄧ', &["i", "y", "yi"]),
        ('ㄨ', &["u", "w", "wu", "o"]),
        ('ㄩ', &["v", "u", "yu"]),
    ];
    WAYS.iter().find(|(c, _)| *c as u32 == symbol as u32).map(|(_, w)| *w).expect("a zhuyin symbol")
}

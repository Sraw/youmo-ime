// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 笔画: characters and words by their strokes, `engine/stroke` of the Kotlin engine. [`Strokes`] reads
//! `stroke.data` (characters by their strokes' kinds `h s p n z`); [`StrokeIndex`] finds a pattern's characters
//! (`*` one stroke of any kind), the mainland's order ahead ([`Mainland`]); [`StrokeWords`] finds words of 2 to 4
//! by a pattern a character each (分词); [`StrokeFinder`] ranks them as the 笔画 session lists them;
//! [`StrokeFilter`] keeps another input method's candidates by strokes drawn (笔画筛选) and [`lookup_found`] is
//! pinyin's lookup by strokes (笔画查字). Text is UTF-16, as the Kotlin engine's `Char`s.
//!
//! What the user has learned (调频, pins, blocks, their own words) comes in through [`StrokeUser`]. The sessions:
//! [`StrokeSession`] (笔画 as an input method), [`StrokeLookup`] (笔画查字 over pinyin's) and
//! [`StrokeFilterSession`] (笔画筛选 over another's).

pub mod aux_code;
pub mod dump;
mod filter;
mod filter_session;
mod finder;
mod index;
pub mod lookup;
mod session;
pub mod session_dump;
mod shape;
mod strokes;
mod unicode;
mod words;

pub use filter::{
    CandidateSource, LOOK_AHEAD as FILTER_LOOK_AHEAD, SINGLES as FILTER_SINGLES, StrokeFilter, StrokeMode,
    StrokeStarts, TONES,
};
pub use filter_session::{AUX_KEY, AuxSource, FilterAct, StrokeFilterSession};
pub use finder::{Found, NoUser, StrokeFinder, StrokeUser};
pub use index::StrokeIndex;
pub use lookup::StrokeLookup;
pub use session::{BlockWith, CodeBlocks, IDLE_SPLIT, SHOWN_WILDCARD, StrokeOptions, StrokeParts, StrokeSession};
pub use shape::StrokeShape;
pub use strokes::{CharScore, Strokes, char_score, lookup_found};
pub use words::StrokeWords;

use crate::lattice::{ModelScores, TextWords};

/// The model's words as 笔画 weighs them: [`TextWords`] with its default scorer.
pub type ModelWords<'m, 'a> = TextWords<'m, 'a, ModelScores<'m, 'a>>;

/// What the sessions ask of a text, given as a closure: a reading, whether it is held, the blocks under strokes.
pub type TextTo<'d, T> = Box<dyn Fn(&[u16]) -> T + 'd>;

/// Told a text (a forgotten prediction's).
pub type TextSink<'d> = Box<dyn FnMut(&[u16]) + 'd>;

/// 笔画's screen keys as its session reads them, `StrokeKeys` of `engine/stroke/StrokeKeys.kt`: private use, so a
/// hardware `h` or `'` stays apart from the screen's.
pub struct StrokeKeys;

impl StrokeKeys {
    pub const HENG: u16 = 0xF860;
    pub const SHU: u16 = 0xF861;
    pub const PIE: u16 = 0xF862;
    pub const DIAN: u16 = 0xF863;
    pub const ZHE: u16 = 0xF864;
    pub const ANY: u16 = 0xF865;
    pub const SPLIT: u16 = 0xF866;
    pub const CLEAR: u16 = 0xF867;

    /// In [`Strokes::KEYS`]' order, then 通配, 分词, 重输.
    pub const CHARS: [u16; 8] =
        [Self::HENG, Self::SHU, Self::PIE, Self::DIAN, Self::ZHE, Self::ANY, Self::SPLIT, Self::CLEAR];

    /// In a typed pattern: one stroke of any kind.
    pub const WILDCARD: u16 = b'*' as u16;

    /// In a typed pattern: the next character's strokes begin.
    pub const SEPARATOR: u16 = b'\'' as u16;

    /// `patternChar`: what [c], a screen key, puts in the pattern; None for 重输 or no screen key.
    pub fn pattern_char(c: u16) -> Option<u16> {
        match Self::CHARS.iter().position(|&k| k == c)? {
            i if i < Strokes::KEYS.len() => Some(Strokes::KEYS[i]),
            5 => Some(Self::WILDCARD),
            6 => Some(Self::SEPARATOR),
            _ => None,
        }
    }

    pub fn is_screen_key(c: u16) -> bool {
        Self::CHARS.contains(&c)
    }
}

/// Whether a character's mainland stroke order fits, where it is known: the `mainland` functions the Kotlin
/// engine hands `StrokeIndex` and `StrokeFilter` (`CharInfo.orderMatches` and `orderStartsWith`). `()`: none known.
pub trait Mainland {
    /// Whether the order starts with [pattern] (`*` any stroke; [whole]: is just [pattern]); None if unknown.
    fn order_matches(&self, code_point: i32, pattern: &[u16], whole: bool) -> Option<bool>;

    /// Whether the order starts with [keys]; None if unknown.
    fn order_starts_with(&self, code_point: i32, keys: &[u16]) -> Option<bool>;
}

impl Mainland for () {
    fn order_matches(&self, _: i32, _: &[u16], _: bool) -> Option<bool> {
        None
    }

    fn order_starts_with(&self, _: i32, _: &[u16]) -> Option<bool> {
        None
    }
}

/// Java's `Float.compare`, which Kotlin's `Float.compareTo` and its sorts use: -0 below +0, NaN above all.
#[inline]
pub(crate) fn java_compare(a: f32, b: f32) -> std::cmp::Ordering {
    if a < b {
        std::cmp::Ordering::Less
    } else if a > b {
        std::cmp::Ordering::Greater
    } else {
        float_to_int_bits(a).cmp(&float_to_int_bits(b))
    }
}

/// `Float.floatToIntBits`: every NaN as the one canonical NaN.
#[inline]
pub(crate) fn float_to_int_bits(f: f32) -> i32 {
    if f.is_nan() { 0x7fc0_0000 } else { f.to_bits() as i32 }
}

/// Text as the Kotlin engine's `String`: UTF-16 units.
pub(crate) fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_compare_as_javas() {
        assert!(java_compare(-0.0, 0.0).is_lt());
        assert!(java_compare(f32::NAN, f32::INFINITY).is_gt());
        assert!(java_compare(f32::NEG_INFINITY, -1.0).is_lt());
    }

    #[test]
    fn screen_keys_read_as_the_pattern_has_them() {
        assert_eq!(StrokeKeys::pattern_char(StrokeKeys::DIAN), Some(b'n' as u16));
        assert_eq!(StrokeKeys::pattern_char(StrokeKeys::ANY), Some(StrokeKeys::WILDCARD));
        assert_eq!(StrokeKeys::pattern_char(StrokeKeys::SPLIT), Some(StrokeKeys::SEPARATOR));
        assert_eq!(StrokeKeys::pattern_char(StrokeKeys::CLEAR), None);
        assert_eq!(StrokeKeys::pattern_char(b'h' as u16), None);
    }
}

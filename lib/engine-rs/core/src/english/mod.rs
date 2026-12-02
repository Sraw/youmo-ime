// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! English typed a word at a time (`engine/english`): `english.data` read in place ([`EnglishData`]), the
//! words keys spell, start or spell with a slip ([`EnglishDecoder`]), the nine keys ([`NineKeyWords`]), glides
//! ([`GlideDecoder`]), the word space puts in place of the one typed ([`Autocorrect`]), and the text before as
//! the model reads it ([`text`]), and the session over them ([`EnglishSession`]) with the user's words
//! ([`EnglishUser`]), blocks ([`EnglishBlocks`]) and phrases ([`EnglishPhrases`]): decoders take the user's scores
//! through [`EnglishScorer`].

mod autocorrect;
pub mod blocks;
pub(crate) mod chars;
mod corrections;
mod data;
mod decoder;
pub mod dump;
mod glide_decoder;
mod misspellings;
mod nine_key_words;
mod phrases;
mod session;
pub mod session_dump;
pub mod text;
mod typed_keys;
mod user;

pub use autocorrect::{Autocorrect, KNOWN_MARGIN, MAX_CORRECTION, MIN_CORRECTED, NAME_CORRECTION};
pub use blocks::EnglishBlocks;
pub use corrections::{Corrections, Found, Made};
pub use data::{EnglishData, key};
pub(crate) use decoder::run_end;
pub use decoder::{
    EnglishDecoder, EnglishScorer, KeyCost, LIKE_CONTRACTIONS, MAX_KEYS, NINE_KEY_COSTS, Suggestion, TapCost,
    TypingCosts, nine_key_cost, nine_key_tap,
};
pub use glide_decoder::{GlideDecoder, GlideSuggestion};
pub use misspellings::misspellings;
pub use nine_key_words::{NineFound, NineKeyWords};
pub use phrases::EnglishPhrases;
pub use session::{DEFAULT_PAGE_SIZE, EnglishParts, EnglishSession, SUGGESTED};
pub use typed_keys::TypedKeys;
pub use user::{ADDED_COUNT, EnglishUser};

use std::cmp::Ordering;

/// Kotlin's `minOf(a, b)` of floats, which is Java's `Math.min`: NaN wins, and -0 is below +0.
#[inline(always)]
pub(crate) fn java_min(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        a
    } else if a == 0.0 && b == 0.0 && b.is_sign_negative() {
        b
    } else if a <= b {
        a
    } else {
        b
    }
}

/// Java's `Float.compare`, which Kotlin's comparators on a float use: -0 below +0, NaN above all.
#[inline]
pub(crate) fn java_compare(a: f32, b: f32) -> Ordering {
    match (a.is_nan(), b.is_nan()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        _ => a.total_cmp(&b),
    }
}

/// Where Kotlin's `List.binarySearch(comparison)` lands for a [comparison] of each index that never answers 0:
/// the insertion point it encodes as `-(point + 1)`.
#[inline]
pub(crate) fn kotlin_insertion(len: usize, comparison: impl Fn(usize) -> i32) -> usize {
    let (mut low, mut high) = (0i64, len as i64 - 1);
    while low <= high {
        let mid = (low + high) >> 1;
        let c = comparison(mid as usize);
        if c < 0 {
            low = mid + 1;
        } else if c > 0 {
            high = mid - 1;
        } else {
            return mid as usize;
        }
    }
    low as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_compare_as_java_has_them() {
        assert!(java_min(0.0, -0.0).is_sign_negative());
        assert!(java_min(-0.0, 0.0).is_sign_negative());
        assert!(java_min(f32::NAN, 1.0).is_nan() && java_min(1.0, f32::NAN).is_nan());
        assert_eq!(java_compare(-0.0, 0.0), Ordering::Less);
        assert_eq!(java_compare(f32::NAN, f32::INFINITY), Ordering::Greater);
        let sorted = [5.0f32, 3.0, 3.0, 1.0];
        assert_eq!(kotlin_insertion(4, |i| if sorted[i] > 3.0 { -1 } else { 1 }), 1);
        assert_eq!(kotlin_insertion(0, |_| 1), 0);
    }
}

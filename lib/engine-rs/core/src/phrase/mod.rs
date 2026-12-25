// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the input methods list beside their readings (`engine/phrase/`): custom phrases with their date and time
//! variables, common words, emoji, characters by the pinyin of their parts (拆字) on letter and grouped keys, and
//! each character's radical, strokes and parts ([`CharInfo`](crate::data::CharInfo)).

mod aside;
mod chaizi;
mod common_word_book;
mod common_words;
mod custom_phrases;
pub mod dump;
mod emoji;
mod keyed_lines;
mod keyed_parts;
mod lunar;
mod lunar_years;
mod phrase_book;
mod phrase_keys;
mod shuangpin_parts;
mod symbols;
mod text_variables;

pub use aside::{AsideCandidates, EmojiCandidates, Placed};
pub use chaizi::{Chaizi, PartsLookup};
pub use common_word_book::{CommonWordBook, SaveWords, Spelling};
pub use common_words::{
    Also, CommonWords, Found, Guess, Imported, Index, Problem, Read, Skipped, Spell, Word, WordKind,
};
pub use custom_phrases::{CustomPhrases, Offered, Phrase};
pub use emoji::EmojiData;
pub use keyed_parts::{CharWeights, KeyedParts};
pub use phrase_book::{PhraseBook, SavePhrases};
pub use phrase_keys::{PhraseKeys, Taken, Ways};
pub use shuangpin_parts::{ShuangpinParts, with_taken};
pub use symbols::Symbols;
pub use text_variables::{Now, Piece, Rate, TextProblem, TextVariables};

/// Kotlin's `lines()`: apart at `\r\n`, `\n` or `\r`; a final break leaves an empty last line.
pub fn kt_lines(text: &str) -> Vec<&str> {
    kt_lines_at(text).map(|(_, line)| line).collect()
}

/// [kt_lines] one at a time, each with where it starts.
fn kt_lines_at(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut next = Some(0);
    std::iter::from_fn(move || {
        let from = next?;
        let rest = &text[from..];
        let line = &rest[..line_end(rest.as_bytes())];
        let after = &rest[line.len()..];
        next = match after.as_bytes() {
            [] => None,
            [b'\r', b'\n', ..] => Some(from + line.len() + 2),
            _ => Some(from + line.len() + 1),
        };
        Some((from, line))
    })
}

fn line_end(text: &[u8]) -> usize {
    text.iter().position(|b| matches!(b, b'\n' | b'\r')).unwrap_or(text.len())
}

/// Kotlin's `Char.isWhitespace`: Java's `isWhitespace` or `isSpaceChar` (no-break spaces too, not U+0085).
pub(crate) fn kt_is_whitespace(c: char) -> bool {
    matches!(c, '\t'..='\r' | '\u{1C}'..='\u{20}' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}')
        || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}')
}

/// Kotlin's `trim()`.
pub(crate) fn kt_trim(s: &str) -> &str {
    s.trim_matches(kt_is_whitespace)
}

/// Kotlin's `isBlank()`.
pub(crate) fn kt_is_blank(s: &str) -> bool {
    s.chars().all(kt_is_whitespace)
}

/// Java regex `\s`.
pub(crate) fn regex_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{B}' | '\u{C}' | '\r')
}

/// A String's `length`: UTF-16 units.
pub(crate) fn len16(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// `Float.compareTo`: -0 before 0, NaN after everything.
pub(crate) fn java_compare(a: f32, b: f32) -> std::cmp::Ordering {
    let key = |x: f32| if x.is_nan() { f32::NAN.to_bits() as i32 } else { x.to_bits() as i32 };
    let (ka, kb) = (key(a), key(b));
    // Java's floatToIntBits order: flipping the negatives' magnitude bits sorts them as numbers
    let flip = |k: i32| if k < 0 { k ^ i32::MAX } else { k };
    flip(ka).cmp(&flip(kb))
}

/// `distinct()`: first of each, in order.
pub(crate) fn distinct<T: Eq + std::hash::Hash + Clone>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut seen = std::collections::HashSet::new();
    items.into_iter().filter(|i| seen.insert(i.clone())).collect()
}

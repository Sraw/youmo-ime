// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the engine's door reaches of voice (ime-core's `input/voice`): the recognizer's n-best reranked by the pinyin
//! model ([rerank]), the user's words put in where they read alike ([homophones]), and voice text followed as the
//! user edits it, to ask about a word retyped ([edits]). The recognizers, the polish and the audio stay with the
//! platform (specs/rust-engine.md).

mod chars;
pub mod edits;
pub mod homophones;
pub mod rerank;

fn in_ranges<T: Ord + Copy>(ranges: &[(T, T)], c: T) -> bool {
    ranges
        .binary_search_by(|&(from, to)| {
            if to < c {
                std::cmp::Ordering::Less
            } else if from > c {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// Of Java's seven punctuation categories.
pub fn is_punctuation(c: u16) -> bool {
    in_ranges(&chars::PUNCTUATION, c)
}

/// `Character.getType` FORMAT, NON_SPACING_MARK or ENCLOSING_MARK.
fn joining(c: u16) -> bool {
    in_ranges(&chars::JOINING, c)
}

/// Regex's `\p{IsHan}`.
pub fn is_han_script(c: u32) -> bool {
    in_ranges(&chars::HAN, c)
}

/// `VoiceHomophones.isHan`: by UTF-16 unit, as the characters' readings are looked up.
pub fn is_han(c: u16) -> bool {
    crate::text::is_ideographic(u32::from(c))
}

/// `String.indexOf(needle, from)`.
pub(crate) fn index_of(hay: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    if needle.len() > hay.len() {
        return None;
    }
    (from..=hay.len() - needle.len()).find(|&i| hay[i..i + needle.len()] == *needle)
}

/// `String.lastIndexOf(needle, from)`: the last start at or before [from].
pub(crate) fn last_index_of(hay: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    if needle.len() > hay.len() {
        return None;
    }
    let last = from.min(hay.len() - needle.len());
    (0..=last).rev().find(|&i| hay[i..i + needle.len()] == *needle)
}

/// `CharSequence.contains`.
pub(crate) fn contains(hay: &[u16], needle: &[u16]) -> bool {
    index_of(hay, needle, 0).is_some()
}

/// `String.regionMatches(at, other, 0, other.length)`.
pub(crate) fn region_matches(text: &[u16], at: usize, other: &[u16]) -> bool {
    at.checked_add(other.len()).is_some_and(|end| end <= text.len() && text[at..end] == *other)
}

/// `split(' ', '\'')`, the empty pieces left out, each a syllable's id (-1 for none).
pub(crate) fn syllable_ids(reading: &[u16]) -> Vec<i32> {
    reading
        .split(|&c| c == u16::from(b' ') || c == u16::from(b'\''))
        .filter(|p| !p.is_empty())
        .map(|p| crate::pinyin::syllables().id(&crate::text::lossy(p)))
        .collect()
}

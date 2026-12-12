// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A long text cut for committing (ime-core's `CommitPieces`): one-way binder calls share half the editor process's
//! 1 MB buffer, so a 297 000-character paste failed whole. Pieces of [MAX] units, cut between grapheme clusters (a
//! WebView turns a lone surrogate half into U+FFFD). Sent back to back they overflow the buffer; [GAP_MS] apart they do
//! not. A failed piece is retried after a pause, at most [RETRY_BUDGET_MS] in all.
//!
//! Clusters are Unicode 17's (`unicode-segmentation`), Kotlin's are its runtime's: on the JVM (Java 21, Unicode 15.0)
//! the golden files agree on every cluster kind they hold; apart are Indic conjuncts (GB9c, Unicode 15.1, joined here,
//! split by Java 21, joined by Android's ICU from 15.1), code points assigned after 15.0, and unassigned ones, which
//! Java takes as controls. Android itself uses ICU, of the device's Unicode.

use unicode_segmentation::UnicodeSegmentation;

use crate::text::{is_high_surrogate, is_low_surrogate};

/// Half the buffer; a text this long or shorter goes in one call.
pub const MAX: usize = 128 * 1024;

/// The editor's binder thread takes the last meanwhile.
pub const GAP_MS: i64 = 16;

/// In one commit.
pub const RETRY_BUDGET_MS: i64 = 1000;

/// Doubled each failure up to [LAST_RETRY_MS].
pub const FIRST_RETRY_MS: i64 = 8;
pub const LAST_RETRY_MS: i64 = 128;

/// Where grapheme clusters start in `text`, in code units, and its end; an unpaired surrogate is a cluster of its own
/// (a control, as UAX #29 has it).
pub fn cluster_bounds(text: &[u16]) -> Vec<usize> {
    // each unit or pair stands for one char of as many UTF-16 units, so the lengths carry over
    let s: String = char::decode_utf16(text.iter().copied()).map(|r| r.unwrap_or('\u{1}')).collect();
    let mut bounds = Vec::with_capacity(text.len() / 2 + 2);
    let mut at = 0;
    bounds.push(0);
    for g in s.graphemes(true) {
        at += g.chars().map(char::len_utf16).sum::<usize>();
        bounds.push(at);
    }
    bounds
}

/// Cut where a character ends (a code point, if one character is longer than `max`); `text` alone if it fits.
pub fn split(text: &[u16], max: usize) -> Vec<&[u16]> {
    assert!(max >= 2, "a piece holds a surrogate pair at least");
    if text.len() <= max {
        return vec![text];
    }
    let bounds = cluster_bounds(text);
    let mut pieces = Vec::with_capacity(text.len() / max + 1);
    let mut from = 0;
    while from < text.len() {
        let mut to = (from + max).min(text.len());
        if to < text.len() {
            let i = bounds.partition_point(|&b| b < to);
            if bounds.get(i) != Some(&to) {
                let before = bounds[i - 1];
                to = if before > from {
                    before
                } else if is_high_surrogate(text[to - 1]) && is_low_surrogate(text[to]) {
                    to - 1
                } else {
                    to
                };
            }
        }
        pieces.push(&text[from..to]);
        from = to;
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where Java 21 differs (its golden files leave these out): an Indic conjunct stays whole, as in ICU from
    /// Unicode 15.1; an unassigned code point joins a following mark, where Java takes it as a control.
    #[test]
    fn newer_unicode_than_java_21() {
        assert_eq!(cluster_bounds(&[0x915, 0x94D, 0x937]), [0, 3]);
        assert_eq!(cluster_bounds(&[0x379, 0x301]), [0, 2]);
        assert_eq!(cluster_bounds(&[0xD83D, 0x301]), [0, 1, 2]);
    }
}

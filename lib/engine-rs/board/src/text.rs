// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! UTF-16 text: code points counted over code units (ime-core's `CodePoints`).

pub fn is_high_surrogate(c: u16) -> bool {
    (0xD800..=0xDBFF).contains(&c)
}

pub fn is_low_surrogate(c: u16) -> bool {
    (0xDC00..=0xDFFF).contains(&c)
}

/// The code units the last `count` code points of `text` take, or all of `text` when it holds fewer; `None` with an
/// unpaired surrogate, which AOSP's `deleteSurroundingTextInCodePoints` refuses.
pub fn length_of_last(text: &[u16], count: i32) -> Option<usize> {
    let mut i = text.len();
    let mut n = 0;
    while i > 0 && n < count {
        let c = text[i - 1];
        i -= if is_low_surrogate(c) {
            if i >= 2 && is_high_surrogate(text[i - 2]) { 2 } else { return None }
        } else if is_high_surrogate(c) {
            return None;
        } else {
            1
        };
        n += 1;
    }
    Some(text.len() - i)
}

/// See [length_of_last].
pub fn length_of_first(text: &[u16], count: i32) -> Option<usize> {
    let mut i = 0;
    let mut n = 0;
    while i < text.len() && n < count {
        let c = text[i];
        i += if is_high_surrogate(c) {
            if i + 1 < text.len() && is_low_surrogate(text[i + 1]) { 2 } else { return None }
        } else if is_low_surrogate(c) {
            return None;
        } else {
            1
        };
        n += 1;
    }
    Some(i)
}

/// The code points of `text`; an unpaired surrogate is one, as Java's `codePoints()` gives it.
pub fn code_points(text: &[u16]) -> impl Iterator<Item = u32> + '_ {
    char::decode_utf16(text.iter().copied()).map(|r| r.map_or_else(|e| u32::from(e.unpaired_surrogate()), u32::from))
}

/// Java's `Character.PRIVATE_USE` (general category Co, which Unicode never changes): a keyboard's own character.
pub fn is_private_use(code_point: u32) -> bool {
    matches!(code_point, 0xe000..=0xf8ff | 0xf_0000..=0xf_fffd | 0x10_0000..=0x10_fffd)
}

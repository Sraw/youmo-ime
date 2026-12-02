// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Text as the Kotlin engine holds it: UTF-16 units, lone surrogates and all (a field can hand one over), compared
//! unit by unit as `String.compareTo` does; and the few `java.lang.Character` questions the engine asks.

mod digits;
mod letters;

/// A Kotlin `String`: `Vec<u16>`'s order is `String.compareTo`'s.
pub type Text = Vec<u16>;

pub fn u16s(s: &str) -> Text {
    s.encode_utf16().collect()
}

/// For messages and dumps: lone surrogates as U+FFFD.
pub fn lossy(s: &[u16]) -> String {
    String::from_utf16_lossy(s)
}

/// `String.codePointAt` over the whole text: a lone surrogate is a code point of its own.
pub fn code_points(s: &[u16]) -> impl Iterator<Item = u32> + '_ {
    let mut i = 0;
    std::iter::from_fn(move || {
        let c = *s.get(i)? as u32;
        i += 1;
        if (0xD800..0xDC00).contains(&c)
            && let Some(&low) = s.get(i)
            && (0xDC00..0xE000).contains(&(low as u32))
        {
            i += 1;
            return Some(0x10000 + ((c - 0xD800) << 10) + (low as u32 - 0xDC00));
        }
        Some(c)
    })
}

pub fn code_point_count(s: &[u16]) -> usize {
    code_points(s).count()
}

/// `Character.isLetter`.
pub fn is_letter(c: u32) -> bool {
    in_ranges(&letters::LETTERS, c)
}

fn in_ranges(ranges: &[(u32, u32)], c: u32) -> bool {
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

/// `Character.isDigit`.
pub fn is_digit(c: u32) -> bool {
    in_ranges(&digits::DIGITS, c)
}

/// `Character.isLetterOrDigit`.
pub fn is_letter_or_digit(c: u32) -> bool {
    is_letter(c) || is_digit(c)
}

/// Kotlin's `Char.isWhitespace`: Java's `isWhitespace` or `isSpaceChar`, so the no-break spaces too.
pub fn is_whitespace(c: u16) -> bool {
    matches!(c, 0x09..=0x0D | 0x1C..=0x20 | 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000)
}

/// Han characters by code point (`Han`): unified ideographs, extension A, the supplementary planes' and the
/// compatibility ones.
pub fn is_han(c: u32) -> bool {
    (0x4E00..=0x9FFF).contains(&c)
        || (0x3400..=0x4DBF).contains(&c)
        || (0x20000..=0x323AF).contains(&c)
        || (0xF900..=0xFAFF).contains(&c)
}

/// `Han.all`: false for empty text.
pub fn all_han(s: &[u16]) -> bool {
    !s.is_empty() && code_points(s).all(is_han)
}

/// `Han.any`.
pub fn any_han(s: &[u16]) -> bool {
    code_points(s).any(is_han)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_and_code_points_as_java() {
        assert!(is_letter('a' as u32) && is_letter('你' as u32) && is_letter(0x20000));
        assert!(!is_letter('1' as u32) && !is_letter(' ' as u32) && !is_letter('😀' as u32));
        let s: Text = u16s("a😀").into_iter().chain([0xDC00]).collect();
        assert_eq!(code_points(&s).collect::<Vec<_>>(), [0x61, 0x1F600, 0xDC00]);
        assert!(all_han(&u16s("你好")) && !all_han(&u16s("你a")) && !all_han(&[]));
    }
}

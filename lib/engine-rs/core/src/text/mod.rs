// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Text as the Kotlin engine holds it: UTF-16 units, lone surrogates and all (a field can hand one over), compared
//! unit by unit as `String.compareTo` does; and the few `java.lang.Character` questions the engine asks.

pub mod charset;
mod digits;
mod gb18030;
mod letters;
pub mod marks;
pub mod picked;

/// A Kotlin `String`: `Vec<u16>`'s order is `String.compareTo`'s.
pub type Text = Vec<u16>;

pub fn u16s(s: &str) -> Text {
    s.encode_utf16().collect()
}

/// For messages and dumps: lone surrogates as U+FFFD.
pub fn lossy(s: &[u16]) -> String {
    String::from_utf16_lossy(s)
}

/// As `String.toByteArray()` writes [s] once decoded: a lone surrogate as `?`.
pub fn java_encoded(s: &[u16]) -> String {
    char::decode_utf16(s.iter().copied()).map(|c| c.unwrap_or('?')).collect()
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

/// `String.offsetByCodePoints(index, n)`: [n] code points on from [index], a lone surrogate one of its own.
pub fn offset_by_code_points(s: &[u16], index: usize, n: usize) -> usize {
    let mut i = index;
    for _ in 0..n {
        let high = (0xD800..0xDC00).contains(&s[i]);
        i += 1;
        if high && i < s.len() && (0xDC00..0xE000).contains(&s[i]) {
            i += 1;
        }
    }
    i
}

/// `String.offsetByCodePoints(index, -n)`: [n] code points back from [index].
pub fn offset_back_by_code_points(s: &[u16], index: usize, n: usize) -> usize {
    let mut i = index;
    for _ in 0..n {
        i -= 1;
        if (0xDC00..0xE000).contains(&s[i]) && i > 0 && (0xD800..0xDC00).contains(&s[i - 1]) {
            i -= 1;
        }
    }
    i
}

/// `withoutLast`: [text] without its last code point.
pub fn without_last(text: &[u16]) -> Text {
    text[..offset_back_by_code_points(text, text.len(), usize::from(!text.is_empty()))].to_vec()
}

/// `takeLast(n)`: the last [n] units.
pub fn take_last(s: &[u16], n: usize) -> Text {
    s[s.len().saturating_sub(n)..].to_vec()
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

/// `Character.isIdeographic`, as Java 21 has it: Han, 〆〇, Hangzhou numerals, Tangut, Khitan, Nüshu.
pub fn is_ideographic(c: u32) -> bool {
    const RANGES: [(u32, u32); 20] = [
        (0x3006, 0x3007),
        (0x3021, 0x3029),
        (0x3038, 0x303A),
        (0x3400, 0x4DBF),
        (0x4E00, 0x9FFF),
        (0xF900, 0xFA6D),
        (0xFA70, 0xFAD9),
        (0x16FE4, 0x16FE4),
        (0x17000, 0x187F7),
        (0x18800, 0x18CD5),
        (0x18D00, 0x18D08),
        (0x1B170, 0x1B2FB),
        (0x20000, 0x2A6DF),
        (0x2A700, 0x2B739),
        (0x2B740, 0x2B81D),
        (0x2B820, 0x2CEA1),
        (0x2CEB0, 0x2EBE0),
        (0x2F800, 0x2FA1D),
        (0x30000, 0x3134A),
        (0x31350, 0x323AF),
    ];
    RANGES.iter().any(|&(from, to)| (from..=to).contains(&c))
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
        let less = |n| s[..n].to_vec();
        assert_eq!((without_last(&s), without_last(&less(3)), without_last(&[])), (less(3), less(1), vec![]));
        assert!(all_han(&u16s("你好")) && !all_han(&u16s("你a")) && !all_han(&[]));
    }
}

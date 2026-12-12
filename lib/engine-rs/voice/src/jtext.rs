// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Kotlin's `String` and `Char` as the voice code asks them, over UTF-16 units: indices, lengths and the character
//! classes must be the JVM's for the text to come out unit for unit the same.

use crate::chars;
pub use youmo_engine::text::{Text, code_point_count, code_points, is_ideographic, is_letter_or_digit, lossy, u16s};

/// Kotlin's `Char.isWhitespace`.
pub fn is_ws(c: u16) -> bool {
    youmo_engine::text::is_whitespace(c)
}

/// Java regex's `\s`, no Unicode classes: `[ \t\n\x0B\f\r]`.
pub fn is_regex_space(c: u16) -> bool {
    matches!(c, 0x09..=0x0D | 0x20)
}

/// `Char.isLetterOrDigit`: a surrogate unit is neither.
pub fn letter_or_digit(c: u16) -> bool {
    is_letter_or_digit(u32::from(c))
}

pub fn letter(c: u16) -> bool {
    youmo_engine::text::is_letter(u32::from(c))
}

/// `Char.isDigit`.
pub fn digit(c: u16) -> bool {
    youmo_engine::text::is_digit(u32::from(c))
}

pub fn ascii_digit(c: u16) -> bool {
    (0x30..=0x39).contains(&c)
}

/// [c] among [set]'s characters, all of them in the BMP.
pub fn among(c: u16, set: &str) -> bool {
    set.chars().any(|s| s as u32 == u32::from(c))
}

pub fn ch(c: char) -> u16 {
    c as u16
}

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

/// Regex's `\p{IsLatin}`.
pub fn is_latin_script(c: u32) -> bool {
    in_ranges(&chars::LATIN, c)
}

/// Regex's `\p{IsHan}`.
pub fn is_han_script(c: u32) -> bool {
    youmo_engine::voice::is_han_script(c)
}

fn mapped(table: &[(u16, u16)], c: u16) -> u16 {
    table.binary_search_by_key(&c, |&(from, _)| from).map_or(c, |i| table[i].1)
}

/// `Char.uppercaseChar`.
pub fn upper(c: u16) -> u16 {
    mapped(&chars::UPPER, c)
}

/// `Char.lowercaseChar`.
pub fn lower(c: u16) -> u16 {
    mapped(&chars::LOWER, c)
}

/// `Char.equals(other, ignoreCase = true)`.
pub fn equals_ignore_case(a: u16, b: u16) -> bool {
    if a == b {
        return true;
    }
    let (ua, ub) = (upper(a), upper(b));
    ua == ub || lower(ua) == lower(ub)
}

/// `String.codePointAt(i)`: the code point and its units.
pub fn code_point_at(s: &[u16], i: usize) -> (u32, usize) {
    let c = s[i];
    if (0xD800..0xDC00).contains(&c)
        && let Some(&low) = s.get(i + 1)
        && (0xDC00..0xE000).contains(&low)
    {
        return (0x10000 + ((u32::from(c) - 0xD800) << 10) + (u32::from(low) - 0xDC00), 2);
    }
    (u32::from(c), 1)
}

/// The code point ending just before [i], as a regex's look-behind reads it.
pub fn code_point_before(s: &[u16], i: usize) -> Option<u32> {
    if i == 0 {
        return None;
    }
    let low = s[i - 1];
    if (0xDC00..0xE000).contains(&low) && i >= 2 && (0xD800..0xDC00).contains(&s[i - 2]) {
        return Some(code_point_at(s, i - 2).0);
    }
    Some(u32::from(low))
}

/// `Character.toChars`, appended.
pub fn push_code_point(out: &mut Text, c: u32) {
    match char::from_u32(c) {
        Some(c) => {
            let mut b = [0u16; 2];
            out.extend_from_slice(c.encode_utf16(&mut b));
        }
        None => out.push(c as u16),
    }
}

/// `String.codePoints().toArray()`.
pub fn code_point_array(s: &[u16]) -> Vec<u32> {
    code_points(s).collect()
}

/// `String(codePoints, 0, n)`.
pub fn from_code_points(cs: &[u32]) -> Text {
    let mut out = Text::with_capacity(cs.len());
    for &c in cs {
        push_code_point(&mut out, c);
    }
    out
}

pub fn trim_end_by(s: &[u16], f: impl Fn(u16) -> bool) -> &[u16] {
    let mut end = s.len();
    while end > 0 && f(s[end - 1]) {
        end -= 1;
    }
    &s[..end]
}

pub fn trim_start_by(s: &[u16], f: impl Fn(u16) -> bool) -> &[u16] {
    let mut start = 0;
    while start < s.len() && f(s[start]) {
        start += 1;
    }
    &s[start..]
}

/// Kotlin's `trim()`.
pub fn trim(s: &[u16]) -> &[u16] {
    trim_start_by(trim_end_by(s, is_ws), is_ws)
}

pub fn trim_end(s: &[u16]) -> &[u16] {
    trim_end_by(s, is_ws)
}

pub fn starts_with(s: &[u16], p: &[u16]) -> bool {
    s.len() >= p.len() && s[..p.len()] == *p
}

pub fn starts_with_at(s: &[u16], p: &[u16], at: usize) -> bool {
    at <= s.len() && starts_with(&s[at..], p)
}

pub fn ends_with(s: &[u16], p: &[u16]) -> bool {
    s.len() >= p.len() && s[s.len() - p.len()..] == *p
}

/// `String.indexOf(needle, from)`.
pub fn index_of(hay: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    if needle.len() > hay.len() {
        return None;
    }
    (from..=hay.len() - needle.len()).find(|&i| hay[i..i + needle.len()] == *needle)
}

pub fn contains(hay: &[u16], needle: &[u16]) -> bool {
    index_of(hay, needle, 0).is_some()
}

/// `String.regionMatches(at, other, 0, n)`.
pub fn region_matches(s: &[u16], at: usize, other: &[u16], n: usize) -> bool {
    at.checked_add(n).is_some_and(|end| end <= s.len() && n <= other.len() && s[at..end] == other[..n])
}

/// `String.replace(old, new)`, every occurrence left to right.
pub fn replace(s: &[u16], old: &[u16], new: &[u16]) -> Text {
    if old.is_empty() {
        return s.to_vec();
    }
    let mut out = Text::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if starts_with(&s[i..], old) {
            out.extend_from_slice(new);
            i += old.len();
        } else {
            out.push(s[i]);
            i += 1;
        }
    }
    out
}

pub fn concat(a: &[u16], b: &[u16]) -> Text {
    let mut out = Text::with_capacity(a.len() + b.len());
    out.extend_from_slice(a);
    out.extend_from_slice(b);
    out
}

/// `take(n)`.
pub fn take(s: &[u16], n: usize) -> &[u16] {
    &s[..n.min(s.len())]
}

/// `takeLast(n)`.
pub fn take_last(s: &[u16], n: usize) -> &[u16] {
    &s[s.len().saturating_sub(n)..]
}

/// Kotlin's `lines()`: apart at `\r\n`, `\n` or `\r`.
pub fn lines(s: &[u16]) -> Vec<&[u16]> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < s.len() {
        if s[i] == 0x0A || s[i] == 0x0D {
            out.push(&s[start..i]);
            if s[i] == 0x0D && s.get(i + 1) == Some(&0x0A) {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    out.push(&s[start..]);
    out
}

/// `split(sep)` on one unit: every piece, empty ones too.
pub fn split(s: &[u16], sep: u16) -> Vec<&[u16]> {
    s.split(|&c| c == sep).collect()
}

/// Java's `%.<digits>f`, as Formatter writes it: the shortest digits that read back as [v], rounded half up.
pub fn format_fixed(v: f64, digits: usize) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let e = format!("{:e}", v.abs());
    let (mantissa, exp) = e.split_once('e').expect("LowerExp has an exponent");
    let exp: i32 = exp.parse().expect("an exponent");
    let all: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
    // the value is 0.d1d2d3... × 10^(exp + 1)
    let point = exp + 1;
    let wanted = point + digits as i32;
    let mut kept: Vec<u8> = if wanted <= 0 { Vec::new() } else { all.iter().copied().take(wanted as usize).collect() };
    let next = if wanted < 0 { 0 } else { all.get(wanted as usize).copied().unwrap_or(0) };
    while (kept.len() as i32) < wanted {
        kept.push(0);
    }
    let mut point = point;
    if next >= 5 {
        let mut i = kept.len();
        loop {
            if i == 0 {
                kept.insert(0, 1);
                point += 1;
                break;
            }
            i -= 1;
            if kept[i] == 9 {
                kept[i] = 0;
            } else {
                kept[i] += 1;
                break;
            }
        }
        if wanted <= 0 && kept.is_empty() {
            kept.push(1);
        }
    }
    let int_len = point.max(0) as usize;
    let mut digits_all: Vec<u8> = Vec::new();
    if point < 0 {
        digits_all.extend(std::iter::repeat_n(0, (-point) as usize));
    }
    digits_all.extend(kept);
    let total = int_len + digits;
    while digits_all.len() < total {
        digits_all.push(0);
    }
    let int_part: String =
        if int_len == 0 { "0".into() } else { digits_all[..int_len].iter().map(|d| char::from(b'0' + d)).collect() };
    let frac: String = digits_all[int_len..int_len + digits].iter().map(|d| char::from(b'0' + d)).collect();
    let sign = if v.is_sign_negative() { "-" } else { "" };
    if digits == 0 { format!("{sign}{int_part}") } else { format!("{sign}{int_part}.{frac}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_as_java_formats_it() {
        for (v, d, s) in [
            (0.15, 1, "0.2"),
            (-45.25, 1, "-45.3"),
            (-0.04, 1, "-0.0"),
            (9.96, 1, "10.0"),
            (0.0, 0, "0"),
            (-0.0, 1, "-0.0"),
            (123.456, 0, "123"),
            (-120.0, 0, "-120"),
            (1e-9, 1, "0.0"),
            (0.05, 1, "0.1"),
            (99.95, 1, "100.0"),
        ] {
            assert_eq!(format_fixed(v, d), s, "{v} {d}");
        }
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Text files' lines as the Kotlin engine reads them (`SourceText.kt`, `FcitxUtils`): fields, fcitx's quoted values,
//! and floats parsed and printed as on the JVM.

use crate::english::chars;

/// `Char.isWhitespace()` on the JVM, for a char of any plane.
pub fn is_whitespace(c: char) -> bool {
    (c as u32) <= 0xFFFF && chars::is_whitespace(c as u16)
}

/// `String.trimEnd()`.
pub fn trim_end(s: &str) -> &str {
    s.trim_end_matches(is_whitespace)
}

/// `String.trim()`.
pub fn trim(s: &str) -> &str {
    s.trim_matches(is_whitespace)
}

/// `String.isBlank()`.
pub fn is_blank(s: &str) -> bool {
    s.chars().all(is_whitespace)
}

/// `isSeparator`: space, tab, stray CR; not U+3000, which code tables list as a character.
pub fn is_separator(c: char) -> bool {
    c == ' ' || c == '\t' || c == '\r'
}

/// `String.fields()`: the runs between separators.
pub fn fields(s: &str) -> Vec<&str> {
    s.split(is_separator).filter(|f| !f.is_empty()).collect()
}

const WHITESPACE: &str = "\u{000C}\n\r\t\u{000B} ";
const ESCAPE_CHARS: &str = "\u{000C}\r\t\u{000B} \"\\\n";

fn unescaped(c: char) -> char {
    match c {
        'n' => '\n',
        'f' => '\u{000C}',
        'r' => '\r',
        't' => '\t',
        'v' => '\u{000B}',
        // \\, \" and an invalid escape are the character itself
        c => c,
    }
}

fn escaped(c: char) -> Option<char> {
    match c {
        '\\' => Some('\\'),
        '"' => Some('"'),
        '\n' => Some('n'),
        '\u{000C}' => Some('f'),
        '\r' => Some('r'),
        '\t' => Some('t'),
        '\u{000B}' => Some('v'),
        _ => None,
    }
}

/// `FcitxUtils.consumeMaybeEscapedValue`: past [skip], a quoted value unescaped to its closing quote, else (or
/// unclosed) up to the next [skip]; its end, or None if only [skip] is left.
pub fn consume_maybe_escaped_value(input: &str, from: usize, skip: &str, out: &mut String) -> Option<usize> {
    out.clear();
    let start = from + input[from..].find(|c| !skip.contains(c))?;
    let rest = &input[start..];
    if let Some(quoted) = rest.strip_prefix('"') {
        let mut it = quoted.char_indices();
        while let Some((i, c)) = it.next() {
            if c == '"' {
                return Some(start + 1 + i + 1);
            }
            if c == '\\' {
                if let Some((_, e)) = it.next() {
                    out.push(unescaped(e));
                    continue;
                }
            }
            out.push(c);
        }
        out.clear();
    }
    let first = rest.chars().next().map_or(0, char::len_utf8);
    let end = start + first + rest[first..].find(|c| skip.contains(c)).unwrap_or(rest.len() - first);
    out.push_str(&input[start..end]);
    Some(end)
}

/// `splitValues`: [line] split as fcitx's `consumeMaybeEscapedValue`.
pub fn split_values(line: &str) -> Vec<String> {
    let mut out = Vec::with_capacity(4);
    let mut value = String::new();
    let mut at = 0;
    while let Some(end) = consume_maybe_escaped_value(line, at, WHITESPACE, &mut value) {
        out.push(value.clone());
        at = end;
    }
    out
}

/// `escapeValue`: quoted and escaped if it holds any of fcitx's escape characters.
pub fn escape_value(value: &str) -> String {
    if !value.contains(|c| ESCAPE_CHARS.contains(c)) {
        return value.to_string();
    }
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match escaped(c) {
            Some(e) => {
                out.push('\\');
                out.push(e);
            }
            None => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `String.toFloatOrNull()` on the JVM: Java's float grammar (`NaN`, `Infinity`, a type suffix, hex) around ASCII
/// control characters and spaces, correctly rounded.
pub fn java_float(s: &str) -> Option<f32> {
    java_real(s, |d| d.parse::<f32>().ok(), |m, sticky, e| round_binary(m, sticky, e, 23, -149, 127) as f32)
}

/// `String.toDoubleOrNull()` on the JVM, as [java_float].
pub fn java_double(s: &str) -> Option<f64> {
    java_real(s, |d| d.parse::<f64>().ok(), |m, sticky, e| round_binary(m, sticky, e, 52, -1074, 1023))
}

fn java_real<T: std::ops::Neg<Output = T> + From<f32>>(
    s: &str,
    decimal: impl Fn(&str) -> Option<T>,
    binary: impl Fn(u128, bool, i64) -> T,
) -> Option<T> {
    let s = s.trim_matches(|c: char| c <= ' ');
    let (negative, body) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let value = match body {
        "NaN" => T::from(f32::NAN),
        "Infinity" => T::from(f32::INFINITY),
        _ => {
            let body = body.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(body);
            match body.get(..2) {
                Some("0x" | "0X") => {
                    let (m, sticky, e) = hex_parts(&body[2..])?;
                    binary(m, sticky, e)
                }
                _ => decimal_checked(body).and_then(&decimal)?,
            }
        }
    };
    Some(if negative { -value } else { value })
}

// Java's decimal grammar; the digits then read by Rust's correctly rounded parse
fn decimal_checked(s: &str) -> Option<&str> {
    let (mantissa, exponent) = match s.find(['e', 'E']) {
        Some(at) => (&s[..at], Some(&s[at + 1..])),
        None => (s, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |d: &str| d.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() && fraction.is_empty() || !digits(whole) || !digits(fraction) {
        return None;
    }
    if let Some(e) = exponent {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        if e.is_empty() || !digits(e) {
            return None;
        }
    }
    Some(s)
}

// Java's HexFloatingPointLiteral without its 0x: hex digits, maybe a point, then a binary exponent; as m × 2^e
fn hex_parts(s: &str) -> Option<(u128, bool, i64)> {
    let at = s.find(['p', 'P'])?;
    let (mantissa, exponent) = (&s[..at], &s[at + 1..]);
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let hex = |d: &str| d.bytes().all(|b| b.is_ascii_hexdigit());
    let e_digits = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
    if whole.is_empty() && fraction.is_empty() || !hex(whole) || !hex(fraction) {
        return None;
    }
    if e_digits.is_empty() || !e_digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // a huge exponent is as good as infinite either way
    let e: i64 = e_digits.parse::<i64>().unwrap_or(i64::MAX / 4).min(i64::MAX / 4);
    let e = if exponent.starts_with('-') { -e } else { e };
    let mut m: u128 = 0;
    let mut sticky = false;
    let mut scale: i64 = 0;
    for (i, b) in whole.bytes().chain(fraction.bytes()).enumerate() {
        let d = (b as char).to_digit(16)? as u128;
        if m >> 120 == 0 {
            m = m * 16 + d;
            if i >= whole.len() {
                scale -= 4;
            }
        } else {
            sticky |= d != 0;
            if i < whole.len() {
                scale += 4;
            }
        }
    }
    Some((m, sticky, e.saturating_add(scale)))
}

// 2^e for a normal double's exponent
fn pow2(e: i64) -> f64 {
    f64::from_bits(((e + 1023) as u64) << 52)
}

// m × 2^e (plus a sticky bit below m) rounded to the nearest value of [bits] fraction bits, [min] the least
// subnormal's exponent and [max] the greatest exponent, ties to even; exact in a double
fn round_binary(m: u128, sticky: bool, e: i64, bits: i64, min: i64, max: i64) -> f64 {
    if m == 0 {
        return 0.0;
    }
    let top = 127 - m.leading_zeros() as i64 + e;
    if top > max {
        return f64::INFINITY;
    }
    let lowest = (top - bits).max(min);
    let shift = lowest - e;
    let q = if shift <= 0 {
        m << (-shift)
    } else if shift >= 128 {
        0
    } else {
        let kept = m >> shift;
        let rest = m & ((1u128 << shift) - 1);
        let half = 1u128 << (shift - 1);
        let up = rest > half || rest == half && (sticky || kept & 1 == 1);
        kept + up as u128
    };
    // in two steps below the normal doubles, each exact
    if lowest < -1022 { q as f64 * pow2(lowest + 60) * pow2(-60) } else { q as f64 * pow2(lowest) }
}

/// A float or double as Java prints it.
trait JavaReal: Copy + PartialEq + PartialOrd + std::str::FromStr + std::fmt::LowerExp {
    const ZERO: Self;
    fn abs(self) -> Self;
    fn is_nan(self) -> bool;
    fn is_infinite(self) -> bool;
    fn is_sign_negative(self) -> bool;
}

macro_rules! java_real {
    ($t:ty) => {
        impl JavaReal for $t {
            const ZERO: Self = 0.0;
            fn abs(self) -> Self {
                <$t>::abs(self)
            }
            fn is_nan(self) -> bool {
                <$t>::is_nan(self)
            }
            fn is_infinite(self) -> bool {
                <$t>::is_infinite(self)
            }
            fn is_sign_negative(self) -> bool {
                <$t>::is_sign_negative(self)
            }
        }
    };
}

java_real!(f32);
java_real!(f64);

/// `Float.toString()` on the JVM (19 and later): the shortest decimal that reads back as [v], two digits where
/// one would do and two are closer, in plain notation from 10^-3 to 10^7 and computerized scientific outside it.
pub fn java_float_string(v: f32) -> String {
    java_string(v)
}

/// `Double.toString()` on the JVM (19 and later), as [java_float_string].
pub fn java_double_string(v: f64) -> String {
    java_string(v)
}

fn java_string<T: JavaReal>(v: T) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > T::ZERO { "Infinity" } else { "-Infinity" }.into();
    }
    if v == T::ZERO {
        return if v.is_sign_negative() { "-0.0" } else { "0.0" }.into();
    }
    let mut sci = format!("{:e}", v.abs());
    let length = sci.split('e').next().unwrap_or("").chars().filter(char::is_ascii_digit).count();
    if length == 1 {
        if let Some(two) = two_digits(v.abs()) {
            sci = two;
        }
    } else {
        // of the shortest, the closest (Rust's may be the other of a tie, Java's has the even digit)
        let closest = format!("{:.*e}", length - 1, v.abs());
        if closest.parse::<T>().ok() == Some(v.abs()) {
            sci = closest;
        }
    }
    let (mantissa, exponent) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let mut out = String::new();
    if v < T::ZERO {
        out.push('-');
    }
    if (-3..7).contains(&exponent) {
        if exponent >= 0 {
            let whole = exponent as usize + 1;
            if digits.len() <= whole {
                out.push_str(digits);
                out.extend(std::iter::repeat_n('0', whole - digits.len()));
                out.push_str(".0");
            } else {
                out.push_str(&digits[..whole]);
                out.push('.');
                out.push_str(&digits[whole..]);
            }
        } else {
            out.push_str("0.");
            out.extend(std::iter::repeat_n('0', (-exponent - 1) as usize));
            out.push_str(digits);
        }
    } else {
        out.push_str(&digits[..1]);
        out.push('.');
        out.push_str(if digits.len() > 1 { &digits[1..] } else { "0" });
        out.push('E');
        out.push_str(&exponent.to_string());
    }
    out
}

// the two-digit decimal closest to [v] that reads back as it: the nearest, else the nearest on v's other side
fn two_digits<T: JavaReal>(v: T) -> Option<String> {
    let nearest = format!("{:.1e}", v);
    let near = nearest.parse::<T>().ok()?;
    if near == v {
        return Some(nearest);
    }
    let (mantissa, exponent) = nearest.split_once('e')?;
    let (n, e): (i32, i32) = (mantissa.replace('.', "").parse().ok()?, exponent.parse().ok()?);
    let (n, e) = match if near > v { n - 1 } else { n + 1 } {
        9 => (99, e - 1),
        100 => (10, e + 1),
        n => (n, e),
    };
    let other = format!("{}.{}e{}", n / 10, n % 10, e);
    (other.parse::<T>().ok()? == v).then_some(other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_read_as_javas() {
        assert_eq!(java_float("1f"), Some(1.0));
        assert_eq!(java_float(" -12.75D "), Some(-12.75));
        assert_eq!(java_float("5."), Some(5.0));
        assert_eq!(java_float(".5"), Some(0.5));
        assert_eq!(java_float("0x1.8p1"), Some(3.0));
        assert_eq!(java_float("-0X.8P0f"), Some(-0.5));
        assert_eq!(java_float("0x1p-149"), Some(f32::from_bits(1)));
        assert_eq!(java_float("1e39"), Some(f32::INFINITY));
        assert_eq!(java_float("Infinity"), Some(f32::INFINITY));
        for bad in ["1e", "inf", "nan", "NaNf", "x", "", ".", "0x1", "0xp1", "1e+", "--1"] {
            assert_eq!(java_float(bad), None, "{bad}");
        }
    }

    #[test]
    fn floats_print_as_javas() {
        let cases = [
            (1.0, "1.0"),
            (-5.6, "-5.6"),
            (100.0, "100.0"),
            (1e7, "1.0E7"),
            (9999999.0, "9999999.0"),
            (0.001, "0.001"),
            (0.0001, "1.0E-4"),
            (f32::from_bits(1), "1.4E-45"),
            (f32::MAX, "3.4028235E38"),
            (1e10, "1.0E10"),
            (0.1, "0.1"),
            (-0.0, "-0.0"),
            (f32::from_bits(0x4a22_d939), "2668110.2"),
            (f32::from_bits(0xc70f_d190), "-36817.562"),
        ];
        for (v, s) in cases {
            assert_eq!(java_float_string(v), s);
        }
    }

    #[test]
    fn doubles_read_and_print_as_javas() {
        assert_eq!(java_double("3.398253139827843e-05"), Some(3.398253139827843e-05));
        assert_eq!(java_double("0x1p-1074"), Some(f64::from_bits(1)));
        assert_eq!(java_double("0x1.fffffffffffff8p1023"), Some(f64::INFINITY));
        assert_eq!(java_double("1d"), Some(1.0));
        assert_eq!(java_double("1e"), None);
        let cases = [
            (3.398253139827843e-05, "3.398253139827843E-5"),
            (120.0, "120.0"),
            (-2.5, "-2.5"),
            (1e7, "1.0E7"),
            (0.001, "0.001"),
            (f64::from_bits(1), "4.9E-324"),
            (f64::MAX, "1.7976931348623157E308"),
            (2e-3, "0.002"),
            (1.0e23, "1.0E23"),
        ];
        for (v, s) in cases {
            assert_eq!(java_double_string(v), s);
        }
    }
}

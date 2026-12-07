// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Java's `Character` tests on one UTF-16 unit, as the Kotlin engine's `Char` calls make them.

/// `Char.isUpperCase()`.
pub fn is_upper(c: u16) -> bool {
    char::from_u32(c as u32).is_some_and(char::is_uppercase)
}

/// `Char.isLetter()`; Java's letter categories, which Rust's alphabetic property widens only by marks and
/// letter numbers no English word holds.
pub fn is_letter(c: u16) -> bool {
    char::from_u32(c as u32).is_some_and(char::is_alphabetic)
}

/// `Char.lowercaseChar()`: the simple mapping, one unit to one.
pub fn lower(c: u16) -> u16 {
    if c < 0x80 {
        return (c as u8).to_ascii_lowercase() as u16;
    }
    // the one letter whose full lower case is two chars where the simple one is one
    if c == 0x130 {
        return b'i' as u16;
    }
    simple(c, char::to_lowercase)
}

/// `Char.uppercaseChar()`.
pub fn upper(c: u16) -> u16 {
    if c < 0x80 {
        return (c as u8).to_ascii_uppercase() as u16;
    }
    simple(c, char::to_uppercase)
}

// a full mapping to more than one char is taken as having no simple one (ß stays ß); the Greek letters with
// ypogegrammeni (U+1F80..) do have one in Java, but English's data holds none of them
fn simple<I: Iterator<Item = char>>(c: u16, map: impl Fn(char) -> I) -> u16 {
    let Some(ch) = char::from_u32(c as u32) else { return c };
    let mut mapped = map(ch);
    match (mapped.next(), mapped.next()) {
        (Some(m), None) if (m as u32) <= 0xFFFF => m as u16,
        _ => c,
    }
}

/// `Char.isWhitespace()` on the JVM: Java's whitespace or a space separator (Zs, Zl, Zp), so U+00A0 is one and
/// U+0085 is not.
pub fn is_whitespace(c: u16) -> bool {
    matches!(c, 0x09..=0x0D | 0x1C..=0x20 | 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000)
}

/// `Char.isDigit()`: a decimal digit (Nd) of the BMP.
pub fn is_digit(c: u16) -> bool {
    const ZEROS: [u16; 37] = [
        0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6, 0x0D66, 0x0DE6,
        0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90, 0x1B50, 0x1BB0, 0x1C40,
        0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
    ];
    ZEROS.iter().any(|&z| (z..z + 10).contains(&c))
}

/// `String.lowercase()`: the full mapping, as Java's `toLowerCase(Locale.ROOT)`.
pub fn lowercase(s: &[u16]) -> Vec<u16> {
    String::from_utf16_lossy(s).to_lowercase().encode_utf16().collect()
}

/// `String.uppercase()`.
pub fn uppercase(s: &[u16]) -> Vec<u16> {
    String::from_utf16_lossy(s).to_uppercase().encode_utf16().collect()
}

/// `String.equals(other, ignoreCase = true)`: Java's `equalsIgnoreCase`, unit by unit.
pub fn equals_ignore_case(a: &[u16], b: &[u16]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(&x, &y)| {
            x == y || {
                let (ux, uy) = (upper(x), upper(y));
                ux == uy || lower(ux) == lower(uy)
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_java_has_them() {
        assert_eq!(lower(b'A' as u16), b'a' as u16);
        assert_eq!(lower(0xC9), 0xE9);
        assert_eq!(lower(0x130), b'i' as u16);
        assert_eq!(upper(0xDF), 0xDF);
        assert!(is_upper(0xC9) && !is_upper(b'a' as u16) && !is_upper(b'\'' as u16));
        assert!(is_whitespace(0xA0) && !is_whitespace(0x85) && is_whitespace(0x1F));
        assert!(is_digit(b'7' as u16) && is_digit(0x0663) && !is_digit(b'a' as u16));
        let u = |s: &str| s.encode_utf16().collect::<Vec<_>>();
        assert!(equals_ignore_case(&u("London"), &u("lONDON")));
        assert!(!equals_ignore_case(&u("it's"), &u("its")));
    }
}

//! Kotlin `Sight`: what the eye takes a key's text for, and which characters it does not see.
use crate::categories::{self, Cat};
use crate::kt::{is_whitespace, trim};

/// Whether [c] may not appear in a layout's name or `<meta>`: controls, format characters, line or paragraph separators.
/// Kotlin asks it of UTF-16 units: past the basic plane those are surrogates, never hidden.
pub fn hidden(c: char) -> bool {
    matches!(categories::of(c), Some(Cat::Control | Cat::Format))
}

pub fn plain(text: &str) -> String {
    text.chars().filter(|&c| !hidden(c)).collect()
}

// Kotlin's common Char has no category past the BMP
pub(super) fn hidden_code(cp: u32) -> bool {
    if cp < SUPPLEMENTARY {
        char::from_u32(cp).is_some_and(hidden)
    } else {
        HIDDEN_ASTRAL.iter().any(|&(a, b)| (a..=b).contains(&cp))
    }
}

const HIDDEN_ASTRAL: [(u32, u32); 7] = [
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
];

pub(super) const SUPPLEMENTARY: u32 = 0x10000;

// one letter or digit, or 1 to 4 letters, as [seen] reads them: e, ｅ, е, é, qw; not 123, .com, Emoji, nor DEL
pub fn reads_as_letters(text: &str) -> bool {
    let signs = seen(text);
    if signs.len() == 1 {
        return signs[0] == 'L' || signs[0] == 'D';
    }
    (2..=4).contains(&signs.len())
        && signs.iter().all(|&s| s == 'L' || s == ';')
        && signs.contains(&'L')
        && !KEY_WORDS.contains(&trim(text).to_uppercase().as_str())
}

const KEY_WORDS: [&str; 13] =
    ["DEL", "ESC", "TAB", "FN", "ALT", "CTRL", "OK", "GO", "DONE", "NEXT", "SEND", "BACK", "EN"];

fn seen(text: &str) -> Vec<char> {
    text.chars()
        .filter(|&c| {
            let cp = u32::from(c);
            !(BLANKS.contains(&cp)
                || holds(&IGNORABLE, cp)
                || (holds(&ASTRAL_MARKS, cp) && !holds(&ASTRAL_LETTERS, cp))
                || (cp < 0x10000 && (is_whitespace(c) || matches!(categories::of(c), Some(Cat::Format | Cat::Mark)))))
        })
        .map(sign)
        .collect()
}

// fullwidth forms count as ASCII (common code has no NFKC); the tone marks ˉ ˊ ˇ ˋ are letters on purpose
fn sign(c: char) -> char {
    let cp = u32::from(c);
    if cp >= 0x10000 {
        return if (0x1D7CE..=0x1D7FF).contains(&cp) || (0x1FBF0..=0x1FBF9).contains(&cp) {
            'D'
        } else if (0x1D400..=0x1D7CD).contains(&cp) || holds(&ASTRAL_LETTERS, cp) {
            'L'
        } else {
            '?'
        };
    }
    let f = if (0xFF01..=0xFF5E).contains(&cp) { cp - 0xFEE0 } else { cp };
    let fc = char::from_u32(f).unwrap_or(c);
    if fc == ';' {
        ';'
    } else if holds(&NO_LETTERS, f) {
        '?'
    } else if categories::of(fc) == Some(Cat::Letter) || (0x249C..=0x24E9).contains(&f) {
        'L'
    } else if categories::of(fc) == Some(Cat::Number) {
        'D'
    } else {
        '?'
    }
}

// pairs of (first, last)
fn holds(pairs: &[u32], cp: u32) -> bool {
    pairs.chunks(2).any(|p| cp >= p[0] && cp <= p[1])
}

const IGNORABLE: [u32; 34] = [
    0x00AD, 0x00AD, 0x034F, 0x034F, 0x061C, 0x061C, 0x115F, 0x1160, 0x17B4, 0x17B5, 0x180B, 0x180F, 0x200B, 0x200F,
    0x202A, 0x202E, 0x2060, 0x206F, 0x3164, 0x3164, 0xFE00, 0xFE0F, 0xFEFF, 0xFEFF, 0xFFA0, 0xFFA0, 0xFFF0, 0xFFF8,
    0x1BCA0, 0x1BCA3, 0x1D173, 0x1D17A, 0xE0000, 0xE0FFF,
];

const BLANKS: [u32; 2] = [0x2800, 0x1D159];

// generated from Python's unicodedata (Unicode 17), stretches under 256 apart merged: only makes the check stricter
const ASTRAL_MARKS: [u32; 38] = [
    0x101FD, 0x1037A, 0x10A01, 0x10AE6, 0x10D24, 0x10D6D, 0x10EAB, 0x1172B, 0x1182C, 0x11D97, 0x11EF3, 0x11F5A,
    0x13440, 0x13455, 0x1611E, 0x1612F, 0x16AF0, 0x16B36, 0x16F4F, 0x16FF1, 0x1BC9D, 0x1BC9E, 0x1CF00, 0x1CF46,
    0x1D165, 0x1D244, 0x1DA00, 0x1DAAF, 0x1E000, 0x1E136, 0x1E2AE, 0x1E2EF, 0x1E4EC, 0x1E6F5, 0x1E8D0, 0x1E94A,
    0xE0100, 0xE01EF,
];

const ASTRAL_LETTERS: [u32; 12] =
    [0x1D18F, 0x1D194, 0x1F110, 0x1F12E, 0x1F130, 0x1F149, 0x1F150, 0x1F169, 0x1F170, 0x1F18A, 0x1F1E6, 0x1F1FF];

const NO_LETTERS: [u32; 18] = [
    0x1100, 0x11FF, 0x2E80, 0x2FDF, 0x3000, 0x31FF, 0x3400, 0x4DBF, 0x4E00, 0x9FFF, 0xA960, 0xA97F, 0xAC00, 0xD7FF,
    0xF900, 0xFAFF, 0xFF65, 0xFFDC,
];

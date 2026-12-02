// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

/// Tone marks on pinyin and zhuyin (`ToneMark.kt`). Java's `Normalizer` is replaced by the few compositions
/// and decompositions toned pinyin meets: Unicode's own for Latin letters and the four tone marks plus ü's
/// diaeresis (`tools/` would regenerate them from Java's tables).
pub struct ToneMark;

// combining marks of tones 1–4, as NFD splits them off (ǎ = a + U+030C)
const MARKS: [char; 4] = ['\u{304}', '\u{301}', '\u{30C}', '\u{300}'];
const DIAERESIS: char = '\u{308}';
// tones 2–4 follow the syllable, the neutral ˙ precedes it, tone 1 bare (as Taiwan's textbooks)
const ZHUYIN_SIGNS: [char; 3] = ['ˊ', 'ˇ', 'ˋ'];
const ZHUYIN_NEUTRAL: char = '˙';

// NFC of a letter and one tone mark (MARKS' order), where Unicode has one
#[rustfmt::skip]
const COMPOSED: &[(char, [u32; 4])] = &[
    ('a', [0x101, 0xE1, 0x1CE, 0xE0]), ('e', [0x113, 0xE9, 0x11B, 0xE8]), ('i', [0x12B, 0xED, 0x1D0, 0xEC]),
    ('o', [0x14D, 0xF3, 0x1D2, 0xF2]), ('u', [0x16B, 0xFA, 0x1D4, 0xF9]), ('ü', [0x1D6, 0x1D8, 0x1DA, 0x1DC]),
    ('Ü', [0x1D5, 0x1D7, 0x1D9, 0x1DB]), ('m', [0, 0x1E3F, 0, 0]), ('n', [0, 0x144, 0x148, 0x1F9]),
    ('c', [0, 0x107, 0x10D, 0]), ('d', [0, 0, 0x10F, 0]), ('g', [0x1E21, 0x1F5, 0x1E7, 0]), ('h', [0, 0, 0x21F, 0]),
    ('j', [0, 0, 0x1F0, 0]), ('k', [0, 0x1E31, 0x1E9, 0]), ('l', [0, 0x13A, 0x13E, 0]), ('p', [0, 0x1E55, 0, 0]),
    ('r', [0, 0x155, 0x159, 0]), ('s', [0, 0x15B, 0x161, 0]), ('t', [0, 0, 0x165, 0]), ('w', [0, 0x1E83, 0, 0x1E81]),
    ('y', [0x233, 0xFD, 0, 0x1EF3]), ('z', [0, 0x17A, 0x17E, 0]),
    ('A', [0x100, 0xC1, 0x1CD, 0xC0]), ('C', [0, 0x106, 0x10C, 0]), ('D', [0, 0, 0x10E, 0]),
    ('E', [0x112, 0xC9, 0x11A, 0xC8]), ('G', [0x1E20, 0x1F4, 0x1E6, 0]), ('H', [0, 0, 0x21E, 0]),
    ('I', [0x12A, 0xCD, 0x1CF, 0xCC]), ('K', [0, 0x1E30, 0x1E8, 0]), ('L', [0, 0x139, 0x13D, 0]), ('M', [0, 0x1E3E, 0, 0]),
    ('N', [0, 0x143, 0x147, 0x1F8]), ('O', [0x14C, 0xD3, 0x1D1, 0xD2]), ('P', [0, 0x1E54, 0, 0]), ('R', [0, 0x154, 0x158, 0]),
    ('S', [0, 0x15A, 0x160, 0]), ('T', [0, 0, 0x164, 0]), ('U', [0x16A, 0xDA, 0x1D3, 0xD9]), ('W', [0, 0x1E82, 0, 0x1E80]),
    ('Y', [0x232, 0xDD, 0, 0x1EF2]), ('Z', [0, 0x179, 0x17D, 0]),
];

// NFD of every character that decomposes into a–z, the tone marks and the diaeresis only; any other is no pinyin
#[rustfmt::skip]
const DECOMPOSED: &[(u32, &str)] = &[
    (0xE0, "a\u{300}"), (0xE1, "a\u{301}"), (0xE4, "a\u{308}"), (0xE8, "e\u{300}"), (0xE9, "e\u{301}"), (0xEB, "e\u{308}"),
    (0xEC, "i\u{300}"), (0xED, "i\u{301}"), (0xEF, "i\u{308}"), (0xF2, "o\u{300}"), (0xF3, "o\u{301}"), (0xF6, "o\u{308}"),
    (0xF9, "u\u{300}"), (0xFA, "u\u{301}"), (0xFC, "u\u{308}"), (0xFD, "y\u{301}"), (0xFF, "y\u{308}"), (0x101, "a\u{304}"),
    (0x107, "c\u{301}"), (0x10D, "c\u{30C}"), (0x10F, "d\u{30C}"), (0x113, "e\u{304}"), (0x11B, "e\u{30C}"), (0x12B, "i\u{304}"),
    (0x13A, "l\u{301}"), (0x13E, "l\u{30C}"), (0x144, "n\u{301}"), (0x148, "n\u{30C}"), (0x14D, "o\u{304}"), (0x155, "r\u{301}"),
    (0x159, "r\u{30C}"), (0x15B, "s\u{301}"), (0x161, "s\u{30C}"), (0x165, "t\u{30C}"), (0x16B, "u\u{304}"), (0x17A, "z\u{301}"),
    (0x17E, "z\u{30C}"), (0x1CE, "a\u{30C}"), (0x1D0, "i\u{30C}"), (0x1D2, "o\u{30C}"), (0x1D4, "u\u{30C}"), (0x1D6, "u\u{308}\u{304}"),
    (0x1D8, "u\u{308}\u{301}"), (0x1DA, "u\u{308}\u{30C}"), (0x1DC, "u\u{308}\u{300}"), (0x1DF, "a\u{308}\u{304}"), (0x1E7, "g\u{30C}"),
    (0x1E9, "k\u{30C}"), (0x1F0, "j\u{30C}"), (0x1F5, "g\u{301}"), (0x1F9, "n\u{300}"), (0x21F, "h\u{30C}"), (0x22B, "o\u{308}\u{304}"),
    (0x233, "y\u{304}"), (0x340, "\u{300}"), (0x341, "\u{301}"), (0x344, "\u{308}\u{301}"), (0x1E15, "e\u{304}\u{300}"),
    (0x1E17, "e\u{304}\u{301}"), (0x1E21, "g\u{304}"), (0x1E27, "h\u{308}"), (0x1E2F, "i\u{308}\u{301}"), (0x1E31, "k\u{301}"),
    (0x1E3F, "m\u{301}"), (0x1E51, "o\u{304}\u{300}"), (0x1E53, "o\u{304}\u{301}"), (0x1E55, "p\u{301}"), (0x1E7B, "u\u{304}\u{308}"),
    (0x1E81, "w\u{300}"), (0x1E83, "w\u{301}"), (0x1E85, "w\u{308}"), (0x1E8D, "x\u{308}"), (0x1E97, "t\u{308}"), (0x1EF3, "y\u{300}"),
];

fn compose(base: char, mark: char) -> Option<char> {
    let m = MARKS.iter().position(|&k| k == mark)?;
    let (_, c) = COMPOSED.iter().find(|(b, _)| *b == base)?;
    char::from_u32(c[m]).filter(|_| c[m] != 0)
}

/// NFD of text of the characters [`DECOMPOSED`] lists; others as they are (they read as no pinyin anyway).
pub(crate) fn decompose(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 4);
    for c in text.chars() {
        match DECOMPOSED.iter().find(|(k, _)| *k == c as u32) {
            Some((_, d)) => out.push_str(d),
            None => out.push(c),
        }
    }
    out
}

/// Whether [text] has a tone mark once decomposed (not ü's diaeresis).
pub(crate) fn has_tone_mark(text: &str) -> bool {
    decompose(text).chars().any(|c| MARKS.contains(&c))
}

impl ToneMark {
    pub const NONE: i32 = 0;
    pub const NEUTRAL: i32 = 5;

    /// `pinyin`: the mark on a or e, else the o of ou, else the last vowel (iu → iū, ui → uí); m, n, ng, hm on
    /// the m or n (ń, hm̀).
    pub fn pinyin(spelling: &str, tone: i32) -> String {
        let s: Vec<char> = spelling.chars().map(|c| if c == 'v' { 'ü' } else { c }).collect();
        if !(1..=4).contains(&tone) {
            return s.into_iter().collect();
        }
        let pos = |c: char| s.iter().position(|&x| x == c);
        let at = pos('a')
            .or_else(|| pos('e'))
            .or_else(|| s.windows(2).position(|w| w == ['o', 'u']))
            .or_else(|| s.iter().rposition(|c| "iouü".contains(*c)))
            .or_else(|| s.iter().position(|c| "mn".contains(*c)))
            .unwrap_or(0);
        let mut out: String = s[..at].iter().collect();
        let mark = MARKS[(tone - 1) as usize];
        // an empty spelling takes the mark alone, as Kotlin's substring(0, 1) would not: never asked
        match s.get(at) {
            Some(&base) => match compose(base, mark) {
                Some(c) => out.push(c),
                None => {
                    out.push(base);
                    out.push(mark);
                }
            },
            None => out.push(mark),
        }
        out.extend(s.iter().skip(at + 1));
        out
    }

    /// `zhuyin`: ㄏㄠˇ, ˙ㄗ, ㄊㄧㄢ for tone 1.
    pub fn zhuyin(zhuyin: &str, tone: i32) -> String {
        match tone {
            2..=4 => format!("{zhuyin}{}", ZHUYIN_SIGNS[(tone - 2) as usize]),
            Self::NEUTRAL => format!("{ZHUYIN_NEUTRAL}{zhuyin}"),
            _ => zhuyin.to_string(),
        }
    }

    /// `parse`: a marked syllable (`hǎo`, `lüè`, `ḿ`, `zi` neutral) or digit-toned one (`hao3`) as spelling and
    /// tone; None for non-pinyin letters.
    pub fn parse(marked: &str) -> Option<(String, i32)> {
        let d = decompose(&marked.to_lowercase());
        let mut tone = Self::NEUTRAL;
        let mut out = String::with_capacity(d.len());
        for c in d.chars() {
            if let Some(m) = MARKS.iter().position(|&k| k == c) {
                tone = m as i32 + 1;
            } else if c == DIAERESIS {
                if !out.ends_with('u') {
                    return None;
                }
                out.pop();
                out.push('v');
            } else if c.is_ascii_digit() && ('1'..='5').contains(&c) {
                tone = c as i32 - '0' as i32;
            } else if c.is_ascii_lowercase() {
                out.push(c);
            } else {
                return None;
            }
        }
        if out.is_empty() { None } else { Some((out, tone)) }
    }
}

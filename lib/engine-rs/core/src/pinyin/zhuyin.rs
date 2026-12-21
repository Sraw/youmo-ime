// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Zhuyin: each syllable in symbols (`reading/Zhuyin.kt`) and the zhuyin keyboards' keys (`ZhuyinKeys.kt`).

use super::graph::SEPARATOR;
use super::nine_keys::NineKeyLetters;
use super::syllables;
use std::collections::HashMap;
use std::sync::OnceLock;

const INITIALS: [(&str, &str); 21] = [
    ("zh", "ㄓ"),
    ("ch", "ㄔ"),
    ("sh", "ㄕ"),
    ("b", "ㄅ"),
    ("p", "ㄆ"),
    ("m", "ㄇ"),
    ("f", "ㄈ"),
    ("d", "ㄉ"),
    ("t", "ㄊ"),
    ("n", "ㄋ"),
    ("l", "ㄌ"),
    ("g", "ㄍ"),
    ("k", "ㄎ"),
    ("h", "ㄏ"),
    ("j", "ㄐ"),
    ("q", "ㄑ"),
    ("x", "ㄒ"),
    ("r", "ㄖ"),
    ("z", "ㄗ"),
    ("c", "ㄘ"),
    ("s", "ㄙ"),
];

// initials whose bare `i` (zhi, ci) is no vowel: zhuyin writes the initial alone
const BUZZING: [&str; 7] = ["zh", "ch", "sh", "r", "z", "c", "s"];

const FINALS: [(&str, &str); 36] = [
    ("a", "ㄚ"),
    ("o", "ㄛ"),
    ("e", "ㄜ"),
    ("ai", "ㄞ"),
    ("ei", "ㄟ"),
    ("ao", "ㄠ"),
    ("ou", "ㄡ"),
    ("an", "ㄢ"),
    ("en", "ㄣ"),
    ("ang", "ㄤ"),
    ("eng", "ㄥ"),
    ("er", "ㄦ"),
    ("ong", "ㄨㄥ"),
    ("i", "ㄧ"),
    ("ia", "ㄧㄚ"),
    ("io", "ㄧㄛ"),
    ("ie", "ㄧㄝ"),
    ("iao", "ㄧㄠ"),
    ("iu", "ㄧㄡ"),
    ("ian", "ㄧㄢ"),
    ("in", "ㄧㄣ"),
    ("iang", "ㄧㄤ"),
    ("ing", "ㄧㄥ"),
    ("iong", "ㄩㄥ"),
    ("u", "ㄨ"),
    ("ua", "ㄨㄚ"),
    ("uo", "ㄨㄛ"),
    ("uai", "ㄨㄞ"),
    ("ui", "ㄨㄟ"),
    ("uan", "ㄨㄢ"),
    ("un", "ㄨㄣ"),
    ("uang", "ㄨㄤ"),
    ("v", "ㄩ"),
    ("ve", "ㄩㄝ"),
    ("van", "ㄩㄢ"),
    ("vn", "ㄩㄣ"),
];

// no-initial syllables, whose y/w only spells a medial, and the interjections
const WHOLE: [(&str, &str); 31] = [
    ("yi", "ㄧ"),
    ("ya", "ㄧㄚ"),
    ("yo", "ㄧㄛ"),
    ("ye", "ㄧㄝ"),
    ("yao", "ㄧㄠ"),
    ("you", "ㄧㄡ"),
    ("yan", "ㄧㄢ"),
    ("yin", "ㄧㄣ"),
    ("yang", "ㄧㄤ"),
    ("ying", "ㄧㄥ"),
    ("yong", "ㄩㄥ"),
    ("wu", "ㄨ"),
    ("wa", "ㄨㄚ"),
    ("wo", "ㄨㄛ"),
    ("wai", "ㄨㄞ"),
    ("wei", "ㄨㄟ"),
    ("wan", "ㄨㄢ"),
    ("wen", "ㄨㄣ"),
    ("wang", "ㄨㄤ"),
    ("weng", "ㄨㄥ"),
    ("wong", "ㄨㄥ"),
    ("yu", "ㄩ"),
    ("yue", "ㄩㄝ"),
    ("yuan", "ㄩㄢ"),
    ("yun", "ㄩㄣ"),
    ("r", "ㄦ"),
    ("m", "ㄇ"),
    ("n", "ㄋ"),
    ("ng", "ㄫ"),
    ("hm", "ㄏㄇ"),
    ("hng", "ㄏㄫ"),
];

fn find(table: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|(p, _)| *p == key).map(|(_, z)| *z)
}

fn spell(pinyin: &str) -> Option<String> {
    if let Some(z) = find(&WHOLE, pinyin).or_else(|| find(&FINALS, pinyin)) {
        return Some(z.to_string());
    }
    for (p, z) in INITIALS {
        let Some(rest) = pinyin.strip_prefix(p) else { continue };
        if rest == "i" && BUZZING.contains(&p) {
            return Some(z.to_string());
        }
        // ju, quan, xue: pinyin drops ü's dots after j, q, x
        let rest = if matches!(p, "j" | "q" | "x") && rest.starts_with('u') {
            format!("v{}", &rest[1..])
        } else {
            rest.to_string()
        };
        return find(&FINALS, &rest).map(|f| format!("{z}{f}"));
    }
    None
}

struct Tables {
    by_syllable: Vec<Option<Vec<u16>>>,
    by_zhuyin: HashMap<Vec<u16>, i32>,
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let s = syllables();
        let by_syllable: Vec<Option<Vec<u16>>> =
            (0..s.count() as i32).map(|id| spell(s.spelling(id)).map(|z| z.encode_utf16().collect())).collect();
        let mut by_zhuyin = HashMap::new();
        for (id, z) in by_syllable.iter().enumerate() {
            if let Some(z) = z {
                by_zhuyin.entry(z.clone()).or_insert(id as i32);
            }
        }
        Tables { by_syllable, by_zhuyin }
    })
}

/// Each syllable in zhuyin (`zhi` ㄓ, `lve` ㄌㄩㄝ); two pairs share a spelling, read back as the first: `er`/`r`
/// (ㄦ), `weng`/`wong` (ㄨㄥ). Latin letters have none.
pub struct Zhuyin;

impl Zhuyin {
    pub fn of(syllable: i32) -> Option<&'static [u16]> {
        tables().by_syllable.get(syllable as usize).and_then(|z| z.as_deref())
    }

    /// None if [spelling] is not a syllable.
    pub fn of_spelling(spelling: &str) -> Option<&'static [u16]> {
        let id = syllables().id(spelling);
        if id < 0 { None } else { Self::of(id) }
    }

    /// [zhuyin] without tone mark; -1 if none.
    pub fn syllable(zhuyin: &[u16]) -> i32 {
        tables().by_zhuyin.get(zhuyin).copied().unwrap_or(-1)
    }
}

/// The zhuyin keyboards' keys: 注音九键's eleven groups and 大千's one symbol per key, codes private use from
/// U+F880 (symbols, groups, tones).
pub struct ZhuyinKeys;

/// ㄅ to ㄩ in Unicode's order: a symbol's index is its code's.
pub const SYMBOLS: &str = "ㄅㄆㄇㄈㄉㄊㄋㄌㄍㄎㄏㄐㄑㄒㄓㄔㄕㄖㄗㄘㄙㄚㄛㄜㄝㄞㄟㄠㄡㄢㄣㄤㄥㄦㄧㄨㄩ";
/// ˉ ˊ ˇ ˋ ˙ for 1 to 5.
pub const MARKS: &str = "ˉˊˇˋ˙";
pub const GROUP_SYMBOLS: [&str; 11] = [
    "ㄅㄉㄚ",
    "ㄍㄐㄞ",
    "ㄓㄗㄢㄦ",
    "ㄆㄊㄛ",
    "ㄎㄑㄟ",
    "ㄔㄘㄣㄧ",
    "ㄇㄋㄜ",
    "ㄏㄒㄠㄡ",
    "ㄕㄙㄤㄨ",
    "ㄈㄌㄝ",
    "ㄖㄥㄩ",
];
const FIRST: u16 = 0xF880;
const SYMBOL_COUNT: u16 = 37;
const FIRST_GROUP: u16 = FIRST + SYMBOL_COUNT;
const FIRST_TONE: u16 = FIRST_GROUP + GROUP_SYMBOLS.len() as u16;
const TONES: u16 = 5;

fn symbols() -> &'static [u16] {
    static S: OnceLock<Vec<u16>> = OnceLock::new();
    S.get_or_init(|| SYMBOLS.encode_utf16().collect())
}

impl ZhuyinKeys {
    pub fn symbol_code(symbol: u16) -> Option<u16> {
        symbols().iter().position(|&s| s == symbol).map(|i| FIRST + i as u16)
    }

    pub fn group_code(group: usize) -> u16 {
        FIRST_GROUP + group as u16
    }

    pub fn tone_code(tone: i32) -> u16 {
        FIRST_TONE + tone as u16 - 1
    }

    /// 0 for no tone code.
    pub fn tone_of(c: u16) -> i32 {
        if (FIRST_TONE..FIRST_TONE + TONES).contains(&c) { (c - FIRST_TONE + 1) as i32 } else { 0 }
    }

    /// None for any other code.
    pub fn symbol_of(c: u16) -> Option<u16> {
        (FIRST..FIRST_GROUP).contains(&c).then(|| symbols()[(c - FIRST) as usize])
    }

    pub fn mark(tone: i32) -> u16 {
        MARKS.encode_utf16().nth(tone as usize - 1).expect("a tone of 1 to 5")
    }

    /// 注音九键.
    pub fn nine() -> &'static NineKeyLetters {
        static S: OnceLock<NineKeyLetters> = OnceLock::new();
        S.get_or_init(|| {
            NineKeyLetters::zhuyin(
                GROUP_SYMBOLS.iter().map(|g| g.encode_utf16().collect()).collect(),
                (0..GROUP_SYMBOLS.len()).map(Self::group_code).collect(),
            )
        })
    }

    /// 大千: a symbol a key.
    pub fn dachen() -> &'static NineKeyLetters {
        static S: OnceLock<NineKeyLetters> = OnceLock::new();
        S.get_or_init(|| {
            NineKeyLetters::zhuyin(
                symbols().iter().map(|&s| vec![s]).collect(),
                (0..SYMBOL_COUNT).map(|i| FIRST + i).collect(),
            )
        })
    }

    /// 注音九键's code [n] as an input character: groups, then the tone key (bare separator, then tones), then symbols.
    pub fn nine_char(n: usize) -> u16 {
        let groups = GROUP_SYMBOLS.len();
        if n < groups {
            Self::group_code(n)
        } else if n == groups {
            SEPARATOR
        } else if n <= groups + TONES as usize {
            Self::tone_code((n - groups) as i32)
        } else {
            FIRST + (n - groups - 1 - TONES as usize) as u16
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn z(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn spells_syllables_tones_and_keys() {
        assert_eq!(Zhuyin::of_spelling("zhi"), Some(z("ㄓ").as_slice()));
        assert_eq!(Zhuyin::of_spelling("lve"), Some(z("ㄌㄩㄝ").as_slice()));
        assert_eq!(Zhuyin::of_spelling("quan"), Some(z("ㄑㄩㄢ").as_slice()));
        assert_eq!(Zhuyin::syllable(&z("ㄦ")), syllables().id("er"));
        assert_eq!(Zhuyin::of(syllables().id("A")), None);
        assert_eq!(ZhuyinKeys::tone_code(1), 0xF8B0);
        assert_eq!(ZhuyinKeys::symbol_of(0xF880), Some(z("ㄅ")[0]));
        assert_eq!(ZhuyinKeys::tone_of(0xF8B4), 5);
    }
}

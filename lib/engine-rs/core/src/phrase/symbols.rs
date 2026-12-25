// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use std::collections::HashMap;
use std::sync::OnceLock;

// in the library, not the text pack: the setting works without a pack imported anew
const TABLE: &str = include_str!("symbols.txt");

/// 符号候选: the symbols a name stands for (加号 +), from `symbols.txt`, at most [MAX](Self::MAX) a name.
pub struct Symbols;

impl Symbols {
    pub const MAX: usize = 3;

    /// `of`: [word]'s symbols, the commonest first; none for a word that names none.
    pub fn of(word: &str) -> &'static [String] {
        static ALL: OnceLock<HashMap<&'static str, Vec<String>>> = OnceLock::new();
        let all = ALL.get_or_init(|| Self::read(TABLE).into_iter().collect());
        all.get(word).map_or(&[], Vec::as_slice)
    }

    /// [word]'s symbols whose every character [shows]: a font is asked of one glyph, and °C or 《》 is two.
    pub fn drawn(word: &str, mut shows: impl FnMut(&str) -> bool) -> Vec<String> {
        let mut buf = [0u8; 4];
        Self::of(word).iter().filter(|s| s.chars().all(|c| shows(c.encode_utf8(&mut buf)))).cloned().collect()
    }

    /// Every character of every symbol, some more than once.
    pub fn every_char() -> impl Iterator<Item = char> {
        Self::read(TABLE)
            .into_iter()
            .flat_map(|(_, symbols)| symbols.into_iter().flat_map(|s| s.chars().collect::<Vec<_>>()))
    }

    fn read(text: &'static str) -> Vec<(&'static str, Vec<String>)> {
        text.lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(|l| l.split_once('\t'))
            .map(|(name, symbols)| (name, symbols.split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_line_names_a_word_of_two_characters_or_more_with_one_to_three_symbols() {
        let lines: Vec<&str> = TABLE.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        let read = Symbols::read(TABLE);
        assert_eq!(read.len(), lines.len(), "a line without its tab");
        let mut names = HashSet::new();
        for (name, symbols) in &read {
            assert!(name.chars().count() >= 2, "{name}: one character would come up everywhere");
            assert!(names.insert(*name), "{name} twice");
            assert!((1..=Symbols::MAX).contains(&symbols.len()), "{name}: {symbols:?}");
            assert_eq!(symbols.iter().collect::<HashSet<_>>().len(), symbols.len(), "{name}: a symbol twice");
        }
        assert!(read.len() >= 200);
    }

    // @Uat("PY-311")
    #[test]
    fn no_symbol_is_letters_one_types_anyway() {
        for (name, symbols) in Symbols::read(TABLE) {
            for s in symbols {
                let chars: Vec<char> = s.chars().collect();
                assert!(!chars.windows(2).any(|w| w[0].is_alphabetic() && w[1].is_alphabetic()), "{name}: {s}");
            }
        }
        assert_eq!(Symbols::of("公里"), ["㎞"]);
        assert_eq!(Symbols::of("美元"), ["$"]);
    }

    #[test]
    fn a_name_gives_its_symbols_commonest_first() {
        assert_eq!(Symbols::of("加号"), ["+", "＋"]);
        assert_eq!(Symbols::of("摄氏度"), ["℃", "°C"]);
        assert_eq!(Symbols::of("约等于")[0], "≈");
        assert_eq!(Symbols::of("平方")[0], "²");
        assert!(Symbols::of("你好").is_empty());
        assert!(Symbols::of("").is_empty());
    }

    #[test]
    fn a_symbol_of_several_characters_is_drawn_when_each_is() {
        assert_eq!(Symbols::drawn("摄氏度", |c| c != "℃"), ["°C"]);
        assert_eq!(Symbols::drawn("摄氏度", |c| c.chars().count() == 1), ["℃", "°C"]);
        assert!(Symbols::drawn("摄氏度", |c| c != "C" && c != "℃").is_empty());
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::grouped::Packed;
use super::rules::{Keyed, PhraseRules};
use crate::data::{CodeTable, DataError};
use crate::text::code_point_count;
use std::cell::OnceCell;
use std::ops::Range;

/// A set of UTF-16 units.
#[derive(Clone)]
pub struct CharSet(Vec<u64>);

impl CharSet {
    pub fn of(chars: &[u16]) -> Self {
        let mut bits = vec![0u64; 1024];
        for &c in chars {
            bits[c as usize >> 6] |= 1 << (c & 63);
        }
        CharSet(bits)
    }

    #[inline]
    pub fn contains(&self, c: u16) -> bool {
        self.0[c as usize >> 6] & (1 << (c & 63)) != 0
    }

    /// The units in it, ascending.
    pub fn chars(&self) -> impl Iterator<Item = u16> + '_ {
        (0..=u16::MAX).filter(|&c| self.contains(c))
    }
}

// each character's entry of its longest code, the first of equals, by the character: places, as the table has the codes
#[derive(Default)]
struct Reverse {
    codes: Vec<(u32, u32)>,
    construct: Vec<(u32, u32)>,
}

// [text]'s one character, a lone surrogate too; None for none or more
fn one_char(text: &[u16]) -> Option<u32> {
    match *text {
        [c] => Some(u32::from(c)),
        [_, _] if code_point_count(text) == 1 => char::decode_utf16(text.iter().copied()).next()?.ok().map(u32::from),
        _ => None,
    }
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// A wildcard scan stops here (`TableDictionary.MAX_MATCHES`): nobody pages through more.
pub const MAX_MATCHES: usize = 10_000;

/// A [CodeTable] read as its header says (键码, 码长, 组词规则, the 构词 marker, 规避字符).
pub struct TableDictionary<'a> {
    table: CodeTable<'a>,
    pub keys: CharSet,
    pub max_length: usize,
    pub rules: PhraseRules,
    sorted_keys: Vec<u16>,
    construct: Option<u16>,
    /// The pinyin-entry marker (五笔拼音's `@`); None where the table names one but has no such entries.
    pub pinyin_marker: Option<u16>,
    /// The keys of the longest pinyin entry; 0 with none.
    spelt_length: usize,
    ignored: CharSet,
    // built on first use, as libime does
    reverse: OnceCell<Reverse>,
    /// For a wildcard on keys of several letters, made at the first.
    pub(super) packed: OnceCell<Packed>,
}

/// `singleOrNull` of a string: its one UTF-16 unit.
fn single(s: Option<&str>) -> Option<u16> {
    let u = utf16(s?);
    if u.len() == 1 { Some(u[0]) } else { None }
}

impl<'a> TableDictionary<'a> {
    pub fn new(table: CodeTable<'a>) -> Result<Self, DataError> {
        let key_chars = table.header("键码").map(utf16).filter(|k| !k.is_empty());
        let Some(key_chars) = key_chars else { return Err(DataError("no 键码".into())) };
        let length = table.header("码长");
        let max_length = length.and_then(|l| l.parse::<i32>().ok()).filter(|&l| l > 0);
        let Some(max_length) = max_length else {
            return Err(DataError(format!("码长 \"{}\"", length.unwrap_or("null"))));
        };
        let rules = PhraseRules::new(&table.rules)?;
        let mut sorted_keys = key_chars.clone();
        sorted_keys.sort();
        sorted_keys.dedup();
        let construct = single(table.header("构词"));
        let pinyin_marker = single(table.header("拼音")).filter(|&m| !table.prefix_range(&[m]).is_empty());
        let spelt_length = pinyin_marker.map_or(0, |m| {
            let told = table.header("拼音长度").and_then(|l| l.parse().ok()).filter(|&l| l > 0);
            let read = || table.prefix_range(&[m]).map(|i| table.code_length(i) - 1).max().unwrap_or(0);
            told.unwrap_or_else(read)
        });
        let ignored = CharSet::of(&table.header("规避字符").map(utf16).unwrap_or_default());
        Ok(TableDictionary {
            keys: CharSet::of(&key_chars),
            max_length: max_length as usize,
            rules,
            sorted_keys,
            construct,
            pinyin_marker,
            spelt_length,
            ignored,
            table,
            reverse: OnceCell::new(),
            packed: OnceCell::new(),
        })
    }

    pub fn table(&self) -> &CodeTable<'a> {
        &self.table
    }

    fn reverse(&self) -> &Reverse {
        self.reverse.get_or_init(|| {
            let mut r = Reverse::default();
            let t = &self.table;
            for i in 0..t.size() {
                // most entries are words: their texts are not made
                let n = t.text_length(i);
                // an empty code (a malformed table) has no first key: reading one would read the next entry's
                if !(1..=2).contains(&n) || t.code_length(i) == 0 {
                    continue;
                }
                let first = t.code_key(i, 0);
                let to = if Some(first) == self.construct {
                    &mut r.construct
                } else if self.keys.contains(first) && !self.ignored.contains(first) {
                    &mut r.codes
                } else {
                    continue;
                };
                let text = [t.text_char(i, 0), if n == 2 { t.text_char(i, 1) } else { 0 }];
                to.extend(one_char(&text[..n]).map(|c| (c, i as u32)));
            }
            for list in [&mut r.codes, &mut r.construct] {
                list.sort_unstable_by_key(|&(c, i)| (c, std::cmp::Reverse(t.code_length(i as usize)), i));
                list.dedup_by_key(|&mut (c, _)| c);
                list.shrink_to_fit();
            }
            r
        })
    }

    pub fn code(&self, index: usize) -> Vec<u16> {
        self.table.code(index)
    }

    /// The keys entry [index] is typed by: a pinyin entry's have no marker.
    pub fn keys_of(&self, index: usize) -> Vec<u16> {
        self.code(index).split_off(usize::from(self.is_pinyin(index)))
    }

    /// The most keys a code or a pinyin entry is typed by.
    pub fn longest(&self) -> usize {
        self.max_length.max(self.spelt_length)
    }

    pub fn text(&self, index: usize) -> Vec<u16> {
        self.table.text(index)
    }

    pub fn code_length(&self, index: usize) -> usize {
        self.table.code_length(index)
    }

    pub fn code_key(&self, index: usize, at: usize) -> u16 {
        self.table.code_key(index, at)
    }

    pub fn size(&self) -> usize {
        self.table.size()
    }

    /// `match`: the entries [pattern] leads to in table order, codes starting with it, or with a [wildcard] those
    /// it spells whole; a wildcard scan stops at [MAX_MATCHES].
    pub fn matches(&self, pattern: &[u16], wildcard: Option<u16>) -> Vec<usize> {
        let cut = wildcard.and_then(|w| pattern.iter().position(|&c| c == w));
        let Some(cut) = cut else { return self.table.prefix_range(pattern).collect() };
        let mut out = Vec::new();
        if pattern.len() > self.max_length {
            return out;
        }
        let w = wildcard.unwrap_or_default();
        for range in self.wildcard_ranges(pattern, cut) {
            for i in range {
                if out.len() == MAX_MATCHES {
                    return out;
                }
                if self.spells(i, pattern, w, true) {
                    out.push(i);
                }
            }
        }
        out
    }

    pub fn prefix_range(&self, prefix: &[u16]) -> Range<usize> {
        self.table.prefix_range(prefix)
    }

    /// The keys, sorted.
    pub fn sorted_keys(&self) -> &[u16] {
        &self.sorted_keys
    }

    /// `firstOf`: the first entry under [prefix].
    pub fn first_of(&self, prefix: &[u16]) -> Option<usize> {
        let r = self.table.prefix_range(prefix);
        if r.is_empty() { None } else { Some(r.start) }
    }

    /// `hasMatch`: whether some code, or pinyin entry, starts with [pattern] (a wildcard too).
    pub fn has_match(&self, pattern: &[u16], wildcard: Option<u16>) -> bool {
        let cut = wildcard.and_then(|w| pattern.iter().position(|&c| c == w));
        if let Some(m) = self.pinyin_marker {
            let mut p = vec![m];
            p.extend_from_slice(pattern);
            if !self.table.prefix_range(&p).is_empty() {
                return true;
            }
        }
        let Some(cut) = cut else { return !self.table.prefix_range(pattern).is_empty() };
        if pattern.len() > self.max_length {
            return false;
        }
        let w = wildcard.unwrap_or_default();
        self.wildcard_ranges(pattern, cut).into_iter().any(|mut r| r.any(|i| self.spells(i, pattern, w, false)))
    }

    // the code ranges a wildcard pattern can be among; a leading wildcard is each key in turn
    fn wildcard_ranges(&self, pattern: &[u16], cut: usize) -> Vec<Range<usize>> {
        if cut > 0 {
            return vec![self.table.prefix_range(&pattern[..cut])];
        }
        let next = pattern[1..].iter().position(|&c| c == pattern[0]).map_or(pattern.len(), |p| p + 1);
        let rest = &pattern[1..next];
        self.sorted_keys
            .iter()
            .map(|&k| {
                let mut p = vec![k];
                p.extend_from_slice(rest);
                self.table.prefix_range(&p)
            })
            .filter(|r| !r.is_empty())
            .collect()
    }

    fn spells(&self, i: usize, pattern: &[u16], wildcard: u16, whole: bool) -> bool {
        let code = self.table.codes().units(i);
        if if whole { code.len() != pattern.len() } else { code.len() < pattern.len() } {
            return false;
        }
        pattern.iter().enumerate().all(|(at, &p)| {
            let key = code.at(at);
            if p == wildcard { self.keys.contains(key) } else { key == p }
        })
    }

    /// `matchPinyin`: the pinyin entries spelt [pinyin] whole, or also those it starts if [prefix], in table order.
    pub fn match_pinyin(&self, pinyin: &[u16], prefix: bool) -> Vec<usize> {
        let Some(m) = self.pinyin_marker else { return Vec::new() };
        let mut p = vec![m];
        p.extend_from_slice(pinyin);
        let range = self.table.prefix_range(&p);
        if prefix {
            return range.collect();
        }
        range.filter(|&i| self.table.code_length(i) == pinyin.len() + 1).collect()
    }

    /// The pinyin entries spelt [pinyin] whole.
    pub fn spelt(&self, pinyin: &[u16]) -> Range<usize> {
        self.pinyin_marker.map_or(0..0, |m| self.table.exact_range(&[&[m], pinyin].concat()))
    }

    /// The pinyin entries whose spelling starts with [pinyin].
    pub fn spelt_from(&self, pinyin: &[u16]) -> Range<usize> {
        self.pinyin_marker.map_or(0..0, |m| self.table.prefix_range(&[&[m], pinyin].concat()))
    }

    /// Whether [match_pinyin](Self::match_pinyin) finds any.
    pub fn spells_pinyin(&self, pinyin: &[u16], prefix: bool) -> bool {
        let Some(m) = self.pinyin_marker else { return false };
        let mut p = vec![m];
        p.extend_from_slice(pinyin);
        self.table.prefix_range(&p).any(|i| prefix || self.table.code_length(i) == p.len())
    }

    pub fn is_pinyin(&self, index: usize) -> bool {
        // an empty code's first key would be the next entry's
        self.pinyin_marker.is_some_and(|m| self.table.code_length(index) > 0 && self.table.code_key(index, 0) == m)
    }

    pub fn contains(&self, code: &[u16], text: &[u16]) -> bool {
        self.index_of(code, text).is_some()
    }

    /// `indexOf`.
    pub fn index_of(&self, code: &[u16], text: &[u16]) -> Option<usize> {
        self.table.exact_range(code).find(|&i| self.table.text_is(i, text))
    }

    // [text]'s entry in [list], if one character
    fn entry_of(list: &[(u32, u32)], text: &[u16]) -> Option<usize> {
        let c = one_char(text)?;
        list.binary_search_by_key(&c, |&(c, _)| c).ok().map(|at| list[at].1 as usize)
    }

    /// `codeOf`: a character's longest code, or a word's by the 组词规则.
    pub fn code_of(&self, text: &[u16]) -> Option<Vec<u16>> {
        Self::entry_of(&self.reverse().codes, text).map(|i| self.code(i)).or_else(|| self.encode(text))
    }

    fn char_code(&self, char: &[u16]) -> Option<CharCode<'_>> {
        let r = self.reverse();
        if self.construct.is_some() {
            // past the marker
            Self::entry_of(&r.construct, char).map(|entry| CharCode { of: self, entry, from: 1 })
        } else {
            Self::entry_of(&r.codes, char).map(|entry| CharCode { of: self, entry, from: 0 })
        }
    }

    /// `encode`: [text]'s code by the 组词规则.
    pub fn encode(&self, text: &[u16]) -> Option<Vec<u16>> {
        self.rules.encode(text, &|c| self.char_code(c))
    }
}

// the entry's code past its first [from] keys
struct CharCode<'t> {
    of: &'t TableDictionary<'t>,
    entry: usize,
    from: usize,
}

impl Keyed for CharCode<'_> {
    fn length(&self) -> usize {
        self.of.code_length(self.entry) - self.from
    }

    fn key(&self, at: usize) -> u16 {
        self.of.code_key(self.entry, at + self.from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::code_table::tests::{table, table_of_units, utf16};
    use std::collections::HashMap;

    type Codes = HashMap<Vec<u16>, Vec<u16>>;

    // each character's code by every entry's text, made one by one: by the 构词 marker, else by the keys
    fn codes_by_map(d: &TableDictionary) -> (Codes, Codes) {
        let (mut codes, mut construct) = (Codes::new(), Codes::new());
        for i in (0..d.size()).filter(|&i| d.code_length(i) > 0) {
            let first = d.code_key(i, 0);
            let (map, from) = if Some(first) == d.construct {
                (&mut construct, 1)
            } else if d.keys.contains(first) && !d.ignored.contains(first) {
                (&mut codes, 0)
            } else {
                continue;
            };
            let (text, code) = (d.text(i), d.code(i)[from..].to_vec());
            if code_point_count(&text) == 1 && map.get(&text).is_none_or(|known: &Vec<u16>| known.len() < code.len()) {
                map.insert(text, code);
            }
        }
        (codes, construct)
    }

    #[test]
    fn a_characters_code_is_its_longest_the_first_of_equals() {
        let texts: [&[u16]; 9] = [
            &[0x4e00],
            &[0x4e01],
            &[0x4e00, 0x4e01],
            &[0xd840, 0xdc00],
            &[0xd840, 0xdc01],
            &[0xd840],
            &[0xdc00, 0xd840],
            &[],
            &[0x4e02, 0x4e01, 0x4e00],
        ];
        let mut seed = 7u32;
        let mut next = |n: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) % n
        };
        for round in 0..300 {
            let marker = if round % 2 == 0 { "header.构词=&\n" } else { "" };
            let meta = format!("header.键码=abc\nheader.规避字符=c\n{marker}header.码长=4\n");
            let entries: Vec<(Vec<u16>, Vec<u16>)> = (0..next(60))
                .map(|_| {
                    let code: String = (0..next(5)).map(|_| ['a', 'b', 'c', '&', 'x'][next(5) as usize]).collect();
                    (utf16(&code), texts[next(9) as usize].to_vec())
                })
                .collect();
            let bytes = table_of_units(&meta, entries.clone());
            let d = TableDictionary::new(CodeTable::owning(bytes, false).expect("the table")).expect("its dictionary");
            let (codes, construct) = codes_by_map(&d);
            for t in texts {
                assert_eq!(d.code_of(t), codes.get(t).cloned().or_else(|| d.encode(t)), "{t:x?} of {entries:?}");
                let of = if d.construct.is_some() { &construct } else { &codes };
                let read = |c: CharCode| (0..c.length()).map(|i| c.key(i)).collect::<Vec<_>>();
                assert_eq!(d.char_code(t).map(read), of.get(t).cloned(), "{t:x?} of {entries:?}");
            }
        }
    }

    #[test]
    fn an_empty_code_neither_panics_nor_borrows_the_next_entrys_key() {
        // sorted, the empty code comes first and its key would be the next entry's 构词/拼音 marker
        let meta = "header.键码=abc\nheader.构词=&\nheader.拼音=&\nheader.码长=4\n";
        let bytes = table(meta, &[("", "甲"), ("&ab", "乙"), ("ab", "丙")]);
        let t = TableDictionary::new(CodeTable::owning(bytes, false).expect("the table")).expect("its dictionary");
        assert!(!t.is_pinyin(0));
        assert_eq!(super::super::merged::entry_item(&t, 0).code, Vec::<u16>::new());
        assert_eq!(t.code_of(&utf16("丙")), Some(utf16("ab")));
        assert_eq!(t.code_of(&utf16("甲")), None, "no code to give");
    }
}

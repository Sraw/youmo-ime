// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::grouped::Packed;
use super::rules::{PhraseRules, code_point_count};
use crate::data::{CodeTable, DataError};
use std::cell::OnceCell;
use std::collections::HashMap;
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

struct Reverse {
    codes: HashMap<Vec<u16>, Vec<u16>>,
    construct: HashMap<Vec<u16>, Vec<u16>>,
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// A wildcard scan stops here (`TableDictionary.MAX_MATCHES`): nobody pages through more.
pub const MAX_MATCHES: usize = 10_000;

/// A [CodeTable] read as its header says (键码, 码长, 组词规则, the 构词 marker, 规避字符): `table/TableDictionary.kt`.
pub struct TableDictionary<'a> {
    table: CodeTable<'a>,
    pub keys: CharSet,
    pub max_length: usize,
    pub rules: PhraseRules,
    sorted_keys: Vec<u16>,
    construct: Option<u16>,
    /// The pinyin-entry marker (五笔拼音's `@`); None where the table names one but has no such entries.
    pub pinyin_marker: Option<u16>,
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
        let ignored = CharSet::of(&table.header("规避字符").map(utf16).unwrap_or_default());
        Ok(TableDictionary {
            keys: CharSet::of(&key_chars),
            max_length: max_length as usize,
            rules,
            sorted_keys,
            construct,
            pinyin_marker,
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
            let mut codes = HashMap::new();
            let mut construct = HashMap::new();
            let t = &self.table;
            for i in 0..t.size() {
                // an empty code (a malformed table) has no first key: reading one would read the next entry's
                if t.code_length(i) == 0 {
                    continue;
                }
                let first = t.code_key(i, 0);
                let (map, from) = if Some(first) == self.construct {
                    (&mut construct, 1)
                } else if self.keys.contains(first) && !self.ignored.contains(first) {
                    (&mut codes, 0)
                } else {
                    continue;
                };
                let text = t.text(i);
                let longer = map.get(&text).is_none_or(|known: &Vec<u16>| known.len() < t.code_length(i) - from);
                if longer && code_point_count(&text) == 1 {
                    map.insert(text, t.code(i)[from..].to_vec());
                }
            }
            Reverse { codes, construct }
        })
    }

    pub fn code(&self, index: usize) -> Vec<u16> {
        self.table.code(index)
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

    /// `codeOf`: a character's longest code, or a word's by the 组词规则.
    pub fn code_of(&self, text: &[u16]) -> Option<Vec<u16>> {
        self.reverse().codes.get(text).cloned().or_else(|| self.encode(text))
    }

    fn char_code(&self, char: &[u16]) -> Option<Vec<u16>> {
        let r = self.reverse();
        if self.construct.is_some() { r.construct.get(char).cloned() } else { r.codes.get(char).cloned() }
    }

    /// `encode`: [text]'s code by the 组词规则.
    pub fn encode(&self, text: &[u16]) -> Option<Vec<u16>> {
        self.rules.encode(text, &|c| self.char_code(c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::code_table::tests::{table, utf16};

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

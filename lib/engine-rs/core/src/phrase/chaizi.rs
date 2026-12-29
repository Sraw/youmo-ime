// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::keyed_lines::KeyedLines;
use super::kt_lines;
use crate::data::Bytes;
use std::collections::{BTreeMap, BTreeSet};

/// Characters by the pinyin of their parts (拆字, from kfcd/chaizi, CC BY 3.0): `niuniuniu` 犇 (`Chaizi.kt`). Full
/// pinyin offers them after [KEY](Self::KEY), like 搜狗's U mode. File lines: `<letters><TAB><character>...`,
/// commonest first.
#[derive(Clone, Debug)]
pub struct Chaizi {
    lines: KeyedLines,
}

impl Chaizi {
    /// No pinyin starts with it.
    pub const KEY: u16 = b'u' as u16;
    pub const MAX: usize = 8;

    pub fn empty() -> Self {
        Self::read("")
    }

    /// `read`: lines that do not parse, and `#` comments, are skipped.
    pub fn read(text: &str) -> Self {
        Self::open(Bytes::from(text.as_bytes().to_vec()))
    }

    /// [read](Self::read) over the file's bytes, kept and read in place.
    pub fn open(file: Bytes) -> Self {
        Chaizi { lines: KeyedLines::new(file, |line| Self::parse(line).is_some()) }
    }

    // a line's letters and characters, at least one
    fn parse(line: &str) -> Option<(&str, impl Iterator<Item = &str>)> {
        let (letters, rest) = line.split_once('\t')?;
        if letters.is_empty() || !letters.bytes().all(|c| c.is_ascii_lowercase()) {
            return None;
        }
        let mut found = rest.split(' ').filter(|s| !s.is_empty()).take(Self::MAX).peekable();
        found.peek()?;
        Some((letters, found))
    }

    pub fn of(&self, letters: &str) -> Vec<String> {
        let found = self.lines.get(letters).and_then(Self::parse);
        found.map(|(_, chars)| chars.map(str::to_string).collect()).unwrap_or_default()
    }

    /// Every character [of](Self::of) can give.
    pub fn every(&self) -> BTreeSet<String> {
        self.spellings().flat_map(|(_, chars)| chars.map(str::to_string).collect::<Vec<_>>()).collect()
    }

    pub fn size(&self) -> usize {
        self.lines.len()
    }

    /// Each spelling's characters, commonest first; the spellings sorted.
    pub(crate) fn spellings(&self) -> impl Iterator<Item = (&str, impl Iterator<Item = &str>)> {
        self.lines.sorted().filter_map(Self::parse)
    }

    /// The [index]th of [spellings](Self::spellings).
    pub(super) fn at(&self, index: usize) -> Option<(&str, impl Iterator<Item = &str>)> {
        Self::parse(self.lines.at(index)?)
    }

    /// `format`, the spellings sorted.
    pub fn format(chars: &BTreeMap<String, Vec<String>>, header: &str) -> String {
        let mut out = String::new();
        for line in kt_lines(header) {
            if !line.is_empty() {
                out.push_str("# ");
                out.push_str(line);
                out.push('\n');
            }
        }
        for (letters, found) in chars {
            if found.is_empty() {
                continue;
            }
            out.push_str(letters);
            out.push('\t');
            out.push_str(&found.iter().take(Self::MAX).cloned().collect::<Vec<_>>().join(" "));
            out.push('\n');
        }
        out
    }
}

/// Characters by their parts' pinyin ([`Chaizi`]), offered after [key](Self::key) (`PartsLookup.kt`).
pub trait PartsLookup {
    /// Full pinyin's [`Chaizi::KEY`]; 双拼's capital U, since u is a key of every scheme there.
    fn key(&self) -> u16 {
        Chaizi::KEY
    }

    /// Each with its reading hint: one syllable, or a polyphone's several (`xing/hang`).
    fn of(&self, letters: &str) -> Vec<(String, String)>;

    /// The one toneless reading a polyphone [text] is shown in after [before], of those [hint] lists; None if unknown.
    fn shown_in(&self, _text: &str, _before: &str, _hint: Option<&str>) -> Option<String> {
        None
    }

    /// The syllables [letters] are shown as when only their full-pinyin reading finds parts; None to show them as read.
    fn spelling(&self, _letters: &str) -> Option<Vec<String>> {
        None
    }

    /// What of the input after [key](Self::key) is looked up: letters, and 微软's `;`.
    fn read(&self, typed: &str) -> String {
        typed.chars().filter(|&c| c.is_ascii_lowercase() || c == ';').collect()
    }

    /// [spelling](Self::spelling) for [typed] when [text] is offered first, each syllable with where it ends in
    /// [typed] (UTF-16 units).
    fn spelt(&self, typed: &str, _text: &str) -> Option<Vec<(String, usize)>> {
        let mut at = 0;
        Some(
            self.spelling(typed)?
                .into_iter()
                .map(|s| {
                    at += super::len16(&s);
                    (s, at)
                })
                .collect(),
        )
    }
}

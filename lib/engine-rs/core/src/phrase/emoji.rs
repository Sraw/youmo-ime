// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::keyed_lines::KeyedLines;
use super::{distinct, kt_lines, len16};
use crate::data::Bytes;
use std::collections::{BTreeSet, HashMap};

/// The emoji (`engine/emoji.data`, `EmojiData.kt`): the panel's Unicode [groups](Self::groups) and the Chinese words
/// each stands for (CLDR keywords plus `lexicon/emoji.tsv`; [of](Self::of)); the panel searches them by pinyin
/// ([search](Self::search)). Lines: `@<id><TAB>emoji...` per group, `<word><TAB>emoji...[<TAB>pinyin]` per word.
#[derive(Clone, Debug)]
pub struct EmojiData {
    lines: KeyedLines,
}

// a word's line: the word, its emoji and its pinyin, each apart at spaces
struct WordLine<'a> {
    word: &'a str,
    emoji: &'a str,
    pinyin: &'a str,
}

fn items(field: &str) -> impl Iterator<Item = &str> {
    field.split(' ').filter(|s| !s.is_empty())
}

const EXACT: i32 = 0;
const START: i32 = 1;
const SHORT: i32 = 2;

impl EmojiData {
    pub const SEARCH_LIMIT: usize = 64;
    /// Unicode's groups except Component (skin tones, hair), in order.
    pub const GROUPS: [&'static str; 9] =
        ["smileys", "people", "nature", "food", "travel", "activities", "objects", "symbols", "flags"];
    /// Longer keywords are skipped.
    pub const MAX_WORD: usize = 8;
    pub const MAX_EMOJI: usize = 8;

    pub fn empty() -> Self {
        Self::read("")
    }

    /// The panel's emoji by group id ([GROUPS](Self::GROUPS)), each as the emoji keyboard types it.
    pub fn groups(&self) -> Vec<(String, Vec<String>)> {
        let groups = self.lines.all().filter_map(|(_, line)| {
            let mut fields = line.strip_prefix('@')?.split('\t');
            let id = fields.next()?;
            Some((id.to_string(), items(fields.next()?).map(str::to_string).collect()))
        });
        groups.collect()
    }

    /// `search`: emoji of words [query] spells: in full (`xiao`), a word's start (`xiaol`), or syllable starts
    /// (`dz`); in that order, fewer syllables first. Letters only.
    pub fn search(&self, query: &str, limit: usize) -> Vec<String> {
        let typed: String = query.to_lowercase().chars().filter(char::is_ascii_lowercase).collect();
        if typed.is_empty() {
            return Vec::new();
        }
        let mut syllables: Vec<&str> = Vec::new();
        let mut found: Vec<(i32, usize, &str)> = Vec::new();
        for w in self.lines.all().filter_map(|(_, line)| Self::parse(line)) {
            syllables.clear();
            syllables.extend(items(w.pinyin));
            if let Some(r) = Self::rank(typed.as_bytes(), &syllables, 0, 0, false) {
                found.push((r, syllables.len(), w.word));
            }
        }
        found.sort_by_key(|f| (f.0, f.1));
        distinct(found.iter().flat_map(|f| self.of(f.2))).into_iter().take(limit).collect()
    }

    // how [typed] from [at] spells [syllables] from [from]: EXACT, START or SHORT, the best; None for none.
    // [partly]: an earlier syllable typed in part
    fn rank(typed: &[u8], syllables: &[&str], from: usize, at: usize, partly: bool) -> Option<i32> {
        if from == syllables.len() {
            return None;
        }
        let syllable = syllables[from].as_bytes();
        let mut best: Option<i32> = None;
        for taken in (1..=syllable.len().min(typed.len() - at)).rev() {
            let rank = if typed[at..at + taken] != syllable[..taken] {
                None
            } else if at + taken < typed.len() {
                Self::rank(typed, syllables, from + 1, at + taken, partly || taken < syllable.len())
            } else if partly {
                Some(SHORT)
            } else if taken == syllable.len() && from + 1 == syllables.len() {
                Some(EXACT)
            } else {
                Some(START)
            };
            if let Some(r) = rank
                && best.is_none_or(|b| r < b)
            {
                best = Some(r);
            }
        }
        best
    }

    pub fn of(&self, word: &str) -> Vec<String> {
        let Some(line) = self.lines.get(word).and_then(Self::parse) else { return Vec::new() };
        distinct(items(line.emoji)).into_iter().take(Self::MAX_EMOJI).map(str::to_string).collect()
    }

    /// Every emoji [of](Self::of) can give.
    pub fn every(&self) -> BTreeSet<String> {
        self.lines.all().filter_map(|(_, l)| Self::parse(l)).flat_map(|l| self.of(l.word)).collect()
    }

    pub fn size(&self) -> usize {
        self.lines.len()
    }

    /// `read`: malformed lines and `#` comments are skipped.
    pub fn read(text: &str) -> Self {
        Self::open(Bytes::from(text.as_bytes().to_vec()))
    }

    /// [read](Self::read) over the file's bytes, kept and read in place.
    pub fn open(file: Bytes) -> Self {
        EmojiData { lines: KeyedLines::new(file, |line| Self::parse(line).is_some()) }
    }

    fn parse(line: &str) -> Option<WordLine<'_>> {
        // a comment's # is no word, a group's @ neither
        if line.starts_with(['#', '@']) {
            return None;
        }
        let mut fields = line.split('\t');
        let (word, emoji) = (fields.next()?, fields.next()?);
        let pinyin = fields.next().unwrap_or_default();
        let kept = !word.is_empty() && len16(word) <= Self::MAX_WORD && items(emoji).next().is_some();
        kept.then_some(WordLine { word, emoji, pinyin })
    }

    /// `format`: as [read](Self::read) takes them; word order is [search](Self::search)'s tie order.
    pub fn format(
        groups: &[(String, Vec<String>)],
        words: &[(String, Vec<String>)],
        header: &str,
        pinyin: &HashMap<String, Option<String>>,
    ) -> String {
        let mut out = String::new();
        for line in kt_lines(header) {
            if !line.is_empty() {
                out.push_str(&format!("# {line}\n"));
            }
        }
        for (id, emoji) in groups {
            out.push_str(&format!("@{id}\t{}\n", emoji.join(" ")));
        }
        for (word, emoji) in words {
            if emoji.is_empty() {
                continue;
            }
            out.push_str(&format!("{word}\t{}", emoji.join(" ")));
            if let Some(Some(p)) = pinyin.get(word) {
                out.push_str(&format!("\t{p}"));
            }
            out.push('\n');
        }
        out
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{distinct, kt_lines, len16};
use std::collections::HashMap;

/// The emoji (`engine/emoji.data`, `EmojiData.kt`): the panel's Unicode [groups](Self::groups) and the Chinese words
/// each stands for (CLDR keywords plus `lexicon/emoji.tsv`; [of](Self::of)); the panel searches them by pinyin
/// ([search](Self::search)). Lines: `@<id><TAB>emoji...` per group, `<word><TAB>emoji...[<TAB>pinyin]` per word.
#[derive(Clone, Debug, Default)]
pub struct EmojiData {
    /// By id ([GROUPS](Self::GROUPS)), each emoji as the emoji keyboard types it.
    pub groups: Vec<(String, Vec<String>)>,
    words: HashMap<String, Vec<String>>,
    // each word's syllables, in file order: what [search] scans
    pinyin: Vec<(String, Vec<String>)>,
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
        Self::default()
    }

    /// `search`: emoji of words [query] spells: in full (`xiao`), a word's start (`xiaol`), or syllable starts
    /// (`dz`); in that order, fewer syllables first. Letters only.
    pub fn search(&self, query: &str, limit: usize) -> Vec<String> {
        let typed: String = query.to_lowercase().chars().filter(char::is_ascii_lowercase).collect();
        if typed.is_empty() {
            return Vec::new();
        }
        let mut found: Vec<(i32, usize, &str)> = self
            .pinyin
            .iter()
            .filter_map(|(word, syllables)| {
                Self::rank(typed.as_bytes(), syllables, 0, 0, false).map(|r| (r, syllables.len(), word.as_str()))
            })
            .collect();
        found.sort_by_key(|f| (f.0, f.1));
        distinct(found.iter().flat_map(|f| self.of(f.2).iter().cloned())).into_iter().take(limit).collect()
    }

    // how [typed] from [at] spells [syllables] from [from]: EXACT, START or SHORT, the best; None for none.
    // [partly]: an earlier syllable typed in part
    fn rank(typed: &[u8], syllables: &[String], from: usize, at: usize, partly: bool) -> Option<i32> {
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

    pub fn of(&self, word: &str) -> &[String] {
        self.words.get(word).map_or(&[], Vec::as_slice)
    }

    pub fn size(&self) -> usize {
        self.words.len()
    }

    /// `read`: malformed lines and `#` comments are skipped.
    pub fn read(text: &str) -> Self {
        let mut data = Self::default();
        for line in kt_lines(text) {
            // a comment's # is no word
            if line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            let name = fields[0];
            if fields.len() < 2 || name.is_empty() {
                continue;
            }
            let emoji: Vec<String> = fields[1].split(' ').filter(|e| !e.is_empty()).map(str::to_string).collect();
            if let Some(id) = name.strip_prefix('@') {
                data.groups.push((id.to_string(), emoji));
            } else if len16(name) <= Self::MAX_WORD && !emoji.is_empty() {
                data.words.insert(name.to_string(), distinct(emoji).into_iter().take(Self::MAX_EMOJI).collect());
                let syllables: Vec<String> = fields
                    .get(2)
                    .map(|p| p.split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect())
                    .unwrap_or_default();
                if !syllables.is_empty() {
                    data.pinyin.push((name.to_string(), syllables));
                }
            }
        }
        data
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

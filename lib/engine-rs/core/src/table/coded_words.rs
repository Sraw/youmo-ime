// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::dictionary::TableDictionary;
use super::rules::code_point_count;
use std::collections::BTreeMap;

/// Texts of two characters or more under their table code (`CodedWords` of `table/SharedWords.kt`): the user's
/// words as a table types them, none the table has so. Codes in UTF-16 order, as Kotlin's TreeMap keeps them.
pub struct CodedWords {
    by_code: BTreeMap<Vec<u16>, Vec<Vec<u16>>>,
}

impl CodedWords {
    pub fn new<'t>(table: &TableDictionary, texts: impl IntoIterator<Item = &'t [u16]>) -> Self {
        let mut by_code: BTreeMap<Vec<u16>, Vec<Vec<u16>>> = BTreeMap::new();
        if !table.rules.is_empty() {
            for text in texts {
                if code_point_count(text) < 2 {
                    continue;
                }
                let Some(code) = table.encode(text).filter(|c| !table.contains(c, text)) else { continue };
                let list = by_code.entry(code).or_default();
                if !list.iter().any(|t| t == text) {
                    list.push(text.to_vec());
                }
            }
        }
        CodedWords { by_code }
    }

    /// `words`: (code, text) under codes starting with [prefix], by code.
    pub fn words(&self, prefix: &[u16]) -> Vec<(Vec<u16>, Vec<u16>)> {
        self.range(prefix).flat_map(|(code, list)| list.iter().map(move |t| (code.clone(), t.clone()))).collect()
    }

    pub fn leads_anywhere(&self, prefix: &[u16]) -> bool {
        self.range(prefix).next().is_some()
    }

    pub fn size(&self) -> usize {
        self.by_code.values().map(Vec::len).sum()
    }

    // codes from [prefix] to [prefix] U+FFFF, as the Kotlin subMap; none for no prefix
    fn range(&self, prefix: &[u16]) -> std::collections::btree_map::Range<'_, Vec<u16>, Vec<Vec<u16>>> {
        let mut upper = prefix.to_vec();
        if !prefix.is_empty() {
            upper.push(0xffff);
        }
        self.by_code.range(prefix.to_vec()..upper)
    }
}

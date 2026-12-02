// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The table's part of offering a word to remember (`TableSession.tableCode`); the offers themselves are
//! [`TableWordOffers`](crate::session::table_word_offers::TableWordOffers).

use super::dictionary::TableDictionary;
use super::options::TableOptions;
use super::saved::SavedPhrases;
use crate::text::Text;

/// `tableCode`: the whole code of [table] that [text] is offered under: none if a shorter code or the table has
/// it, it is saved, or [blocked] under the code or everywhere.
pub fn table_code(
    table: &TableDictionary,
    options: &TableOptions,
    saved: &SavedPhrases,
    blocked: &dyn Fn(&[u16], &[u16]) -> bool,
    text: &[u16],
) -> Option<Text> {
    if table.rules.is_empty() {
        return None;
    }
    let code = table.encode(text).filter(|c| c.len() == table.max_length)?;
    if in_table(table, &code, text) || saved.has_text(text) || blocked(&code, text) {
        return None;
    }
    keeps_prefixes(table, options, &code).then_some(code)
}

// under its code or a shorter one of it (a 简码)
fn in_table(table: &TableDictionary, code: &[u16], text: &[u16]) -> bool {
    (1..=code.len()).any(|n| table.contains(&code[..n], text))
}

// no shorter code of it is a lone one that commits itself first
fn keeps_prefixes(table: &TableDictionary, options: &TableOptions, code: &[u16]) -> bool {
    for n in 1..code.len() {
        let under = table.prefix_range(&code[..n]);
        // the table's code entries only: 五笔拼音's pinyin spellings lead elsewhere
        let longer = under.clone().any(|i| table.code_length(i) > n && !table.is_pinyin(i));
        if !longer && commits_alone(options, n) && one_text(table, under) {
            return false;
        }
    }
    true
}

fn one_text(table: &TableDictionary, under: std::ops::Range<usize>) -> bool {
    let mut first: Option<Text> = None;
    for i in under {
        let t = table.text(i);
        match &first {
            None => first = Some(t),
            Some(f) if *f != t => return false,
            _ => {}
        }
    }
    first.is_some()
}

fn commits_alone(options: &TableOptions, length: usize) -> bool {
    let l = options.auto_select_length;
    options.auto_select && (l < 0 || (1..=length as i32).contains(&l))
}

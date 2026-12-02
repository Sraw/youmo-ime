// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `AsideBlocks`: blocks for what pinyin lists beside its readings, by text in a reading: a parts character in its
//! own (its hint, toned), an emoji in its word's.

use crate::phrase::word_lists_entry;
use crate::text::{marks, u16s};
use crate::user::{Entry, UserModel};

/// `entry`: None where no reading is known.
pub fn entry(text: &[u16], hint: &str, stands_for: impl FnOnce() -> Option<Vec<Entry>>) -> Option<Entry> {
    if !hint.is_empty() {
        let text = String::from_utf16_lossy(text);
        let word = crate::phrase::kt_trim(&text);
        return word_lists_entry(&text, &toneless(hint)).map(|s| Entry::new(u16s(word), s));
    }
    stands_for().map(|words| Entry::of(text.to_vec(), &words))
}

/// `shown`: the reading a parts character is blocked in: for a polyphone hint (`xing/hang`), the one shown above it,
/// else the first.
pub fn shown(text: &[u16], hint: &str, shown: impl FnOnce(&[u16]) -> Option<String>) -> String {
    match hint.split_once('/') {
        None => hint.to_string(),
        Some((first, _)) => shown(text).unwrap_or_else(|| first.to_string()),
    }
}

/// `emoji`: [emoji] of [word] minus those [user] blocked in their word's reading ([words] of the item that reads it).
pub fn emoji(
    emoji: &dyn Fn(&str) -> Vec<String>,
    user: Option<&UserModel>,
    word: &str,
    words: impl Fn() -> Option<Vec<Entry>>,
) -> Vec<String> {
    let all = emoji(word);
    match user {
        None => all,
        Some(u) => all.into_iter().filter(|e| !u.blocks_sentence(&u16s(e), &words)).collect(),
    }
}

/// `Misreadings.toneless`: a toned reading as typed letters, syllables apart by `'`.
pub fn toneless(reading: &str) -> String {
    let decomposed = crate::reading::decompose(crate::phrase::kt_trim(reading)).replace("u\u{308}", "v");
    let plain: String = decomposed.chars().filter(|&c| !marks::is_non_spacing_diacritic(c as u32)).collect();
    plain.split(' ').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("'")
}

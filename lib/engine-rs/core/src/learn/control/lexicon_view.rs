// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! How a user dictionary page list is shown (`LexiconView`): as it comes or 「最近学到」 first; all, or only
//! 「很久没用」.

use crate::learn::state::LearnState;
use crate::runtime::{UserWord, UserWordKind};
use crate::text::Text;
use std::collections::HashMap;

/// Typing days, not calendar ones: time away from the keyboard makes no word old.
pub const UNUSED_DAYS: i32 = 60;

pub fn arrange(words: &[UserWord], recent_first: bool, unused_only: bool) -> Vec<UserWord> {
    let mut kept: Vec<UserWord> = words.iter().filter(|w| !unused_only || unused(w)).cloned().collect();
    if recent_first {
        // stable, as sortedByDescending
        kept.sort_by_key(|w| std::cmp::Reverse(w.order));
    }
    kept
}

/// Not a word whose last use is unknown (used before days were kept, added and never typed): the list is for
/// deleting.
pub fn unused(word: &UserWord) -> bool {
    word.idle != UserWord::NEVER && word.idle >= UNUSED_DAYS
}

/// [words] with last use (`last_used` local day, `idle` typing days; [UserWord::NEVER] if unknown) and
/// 「最近学到」's order (`dated`).
pub fn dated(state: &LearnState, words: &[UserWord]) -> Vec<UserWord> {
    // a user word typed whole is split into model words in its rows: its code's uses, gathered once (per-word scans
    // were too slow)
    let mut coded: Option<HashMap<&Text, i32>> = None;
    // learned words by when they became the user's: typing day first (a merge shifts another install's), then seq;
    // a table's remembered word has no seq, so it follows that day's own ones
    let mut learned: Vec<(&UserWord, (i32, i64))> = words
        .iter()
        .filter(|w| w.kind == UserWordKind::Learned)
        .filter_map(|w| since(state, w).map(|s| (w, s)))
        .collect();
    learned.sort_by_key(|(_, s)| *s);
    let mut ranks: HashMap<&UserWord, i64> = HashMap::new();
    for (rank, (w, _)) in learned.into_iter().enumerate() {
        ranks.insert(w, rank as i64 + 1);
    }
    words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let used = state.word_uses.get(&w.text).and_then(|uses| uses.values().map(|c| c.last_day()).max());
            let used = used.or_else(|| {
                let coded = coded.get_or_insert_with(|| {
                    let mut days = HashMap::new();
                    for (key, stat) in state.stats() {
                        let d = days.entry(&key.text).or_insert(i32::MIN);
                        *d = (*d).max(stat.uses.last_day());
                    }
                    days
                });
                coded.get(&w.text).copied()
            });
            // an empty count's last day is MIN: unknown; a table's word never typed since has the day it was
            // remembered
            let day = used.filter(|&d| d != i32::MIN).or_else(|| {
                if w.table.is_empty() {
                    None
                } else {
                    state.table_words.get(&(w.table.clone(), w.pinyin.clone(), w.text.clone())).copied()
                }
            });
            let order = if w.kind == UserWordKind::Learned { ranks.get(w).copied().unwrap_or(0) } else { i as i64 };
            let mut out = w.clone();
            out.last_used = last_used(state, &w.text, day);
            out.idle = day.map_or(UserWord::NEVER, |d| state.day.wrapping_sub(d));
            out.order = order;
            out
        })
        .collect()
}

fn since(state: &LearnState, w: &UserWord) -> Option<(i32, i64)> {
    if w.table.is_empty() {
        state.mine.get(&w.text).map(|m| (m.since, m.since_seq))
    } else {
        state.table_words.get(&(w.table.clone(), w.pinyin.clone(), w.text.clone())).map(|&d| (d, i64::MAX))
    }
}

fn last_used(state: &LearnState, text: &Text, day: Option<i32>) -> i32 {
    if let Some(d) = day.and_then(|d| state.dates.get(&d)) {
        return *d;
    }
    state.mine.get(text).map(|m| m.last_used_local_day).filter(|&d| d != i32::MIN && d > 0).unwrap_or(UserWord::NEVER)
}

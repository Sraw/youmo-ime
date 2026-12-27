// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! How a user dictionary page's list is shown: as it comes or 「最近学到」 first; all, or only 「很久没用」; searched.

use crate::learn::state::LearnState;
use crate::runtime::{UserWord, UserWordKind};
use crate::text::Text;
use std::cmp::Reverse;
use std::collections::HashMap;

/// Typing days, not calendar ones: time away from the keyboard makes no word old.
pub const UNUSED_DAYS: i32 = 60;

/// What a page asks for.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ask<'a> {
    pub query: &'a str,
    pub recent_first: bool,
    pub unused_only: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// Where the words are in the list the page was given, in the order shown.
    pub places: Vec<u32>,
    /// How many there are before the search.
    pub all: usize,
    /// False: the query has nothing to look for.
    pub searched: bool,
}

/// A page's words, told by their places.
#[derive(Clone, Debug, Default)]
pub struct WordPlaces {
    // each word's text and pinyin as a search reads them
    keys: Vec<(String, String)>,
    unused: Vec<bool>,
    // latest learned first
    recent: Vec<u32>,
}

impl WordPlaces {
    /// Each word's text, pinyin, [UserWord::order] and [UserWord::idle].
    pub fn new(words: impl IntoIterator<Item = (impl AsRef<str>, impl AsRef<str>, i64, i32)>) -> Self {
        let (mut out, mut orders) = (WordPlaces::default(), Vec::new());
        for (text, pinyin, order, idle) in words {
            out.keys.push((search_key(text.as_ref()), search_key(pinyin.as_ref())));
            out.unused.push(unused(idle));
            orders.push(order);
        }
        out.recent = (0..orders.len() as u32).collect();
        out.recent.sort_by_key(|&i| Reverse(orders[i as usize]));
        out
    }

    pub fn listed(&self, ask: Ask) -> Listed {
        let shown = |i: &u32| !ask.unused_only || self.unused[*i as usize];
        let mut places: Vec<u32> = if ask.recent_first {
            self.recent.iter().copied().filter(shown).collect()
        } else {
            (0..self.keys.len() as u32).filter(shown).collect()
        };
        let all = places.len();
        let key = search_key(ask.query);
        if !key.is_empty() {
            let of = |i: &u32| &self.keys[*i as usize];
            places.retain(|i| of(i).0.contains(&key) || of(i).1.contains(&key));
            // those starting with it first, each part in its order
            places.sort_by_key(|i| !(of(i).0.starts_with(&key) || of(i).1.starts_with(&key)));
        }
        Listed { places, all, searched: !key.is_empty() }
    }
}

// not a word whose last use is unknown (used before days were kept, added and never typed): the list is for deleting
fn unused(idle: i32) -> bool {
    idle != UserWord::NEVER && idle >= UNUSED_DAYS
}

// read as a key is: don't as dont, pinyin however spaced
fn search_key(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| !c.is_whitespace() && *c != '\'').collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: [(&str, &str, i64, i32); 6] = [
        ("汪小明", "wang xiao ming", 1, UNUSED_DAYS),
        ("Don't", "", 0, UserWord::NEVER),
        ("鲸喵屿", "jing miao yu", 3, UNUSED_DAYS - 1),
        ("小鲸", "xiao jing", 2, UNUSED_DAYS + 1),
        ("dot", "", 2, 0),
        ("ＷＡＮＧ", "", 5, 0),
    ];

    fn listed(query: &str, recent_first: bool, unused_only: bool) -> (Vec<u32>, usize) {
        let l = WordPlaces::new(WORDS).listed(Ask { query, recent_first, unused_only });
        assert_eq!(l.searched, query.chars().any(|c| c != ' ' && c != '\''), "{query:?}");
        (l.places, l.all)
    }

    #[test]
    fn as_they_come_latest_first_or_the_long_unused() {
        assert_eq!(listed("", false, false), (vec![0, 1, 2, 3, 4, 5], 6));
        // two learned at once stay as they came
        assert_eq!(listed("", true, false), (vec![5, 2, 3, 4, 0, 1], 6));
        assert_eq!(listed("", false, true), (vec![0, 3], 2));
        assert_eq!(listed("", true, true), (vec![3, 0], 2));
    }

    #[test]
    fn a_search_reads_the_text_and_the_pinyin_those_starting_with_it_first() {
        assert_eq!(listed("XIAO", false, false), (vec![3, 0], 6));
        assert_eq!(listed("xiao ji'ng", false, false), (vec![3], 6));
        assert_eq!(listed("jing", true, false), (vec![2, 3], 6));
        assert_eq!(listed("dont", false, false), (vec![1], 6));
        assert_eq!(listed("do", false, false), (vec![1, 4], 6));
        assert_eq!(listed("ｗａ", false, false), (vec![5], 6));
        assert_eq!(listed("wang", false, true), (vec![0], 2));
        assert_eq!(listed("没有", false, false), (vec![], 6));
        assert_eq!(listed(" ' ", false, false).1, 6);
    }

    #[test]
    fn an_empty_list_has_none() {
        let none = WordPlaces::new(Vec::<(String, String, i64, i32)>::new());
        assert_eq!(
            none.listed(Ask { query: "a", ..Ask::default() }),
            Listed { places: vec![], all: 0, searched: true }
        );
    }
}

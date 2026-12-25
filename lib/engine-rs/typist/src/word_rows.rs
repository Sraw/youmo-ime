// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A word page's list (手动添加的词, 自动学到的词, 屏蔽的词, 英文词库) as Android's `UserWordListFragment` shows it: what is
//! listed in what order, what each row says and the line over them. A page holds [WordRows] and draws by place.

use crate::english_words::EnglishRow;
use crate::menu::TABLES;
use crate::typist::{CutShort, WordKind, WordRow};
use std::collections::{HashMap, HashSet};
use youmo_engine::learn::clock::civil;
use youmo_engine::learn::control::lexicon_view::UNUSED_DAYS;

// what a row does not know of its word's uses
const UNKNOWN: i32 = i32::MIN;

/// What the page asks for: what is typed in its search field, and its two checks (blocked and English words have neither).
#[derive(Clone, Copy, Debug, Default)]
pub struct Ask<'a> {
    pub query: &'a str,
    pub recent_first: bool,
    pub unused_only: bool,
}

/// The [places] listed, in order, and what the line over them says.
#[derive(Clone, Debug, PartialEq)]
pub struct Listing {
    pub places: Vec<u32>,
    pub said: String,
}

pub struct WordRows {
    kind: WordKind,
    rows: Vec<WordRow>,
    // each row's text and pinyin as a search reads them
    keys: Vec<(String, String)>,
    // the places, latest learned first
    recent: Vec<u32>,
    // a word's lines of the tables that cannot type it
    cut_short: HashMap<String, String>,
    // 英文词库's alone: by place, whether the word is never corrected
    english: Option<Vec<bool>>,
}

impl WordRows {
    pub fn new(kind: WordKind, rows: Vec<WordRow>) -> WordRows {
        let keys = rows.iter().map(|w| (search_key(&w.text), search_key(&w.pinyin))).collect();
        let mut recent: Vec<u32> = (0..rows.len() as u32).collect();
        recent.sort_by_key(|&i| std::cmp::Reverse(rows[i as usize].order));
        WordRows { kind, rows, keys, recent, cut_short: HashMap::new(), english: None }
    }

    pub fn english(rows: Vec<EnglishRow>) -> WordRows {
        let never = rows.iter().map(|w| w.never_corrected).collect();
        let row = |w: EnglishRow| WordRow {
            text: w.text,
            pinyin: String::new(),
            count: w.count,
            last_used: UNKNOWN,
            idle: UNKNOWN,
            order: 0,
            table: String::new(),
        };
        let rows = WordRows::new(WordKind::Learned, rows.into_iter().map(row).collect());
        WordRows { english: Some(never), ..rows }
    }

    /// Whether 恢复自动改 is offered for the word at [place].
    pub fn never_corrected(&self, place: u32) -> bool {
        self.english.as_ref().and_then(|e| e.get(place as usize)).is_some_and(|&n| n)
    }

    pub fn kind(&self) -> WordKind {
        self.kind
    }

    pub fn row(&self, place: u32) -> Option<&WordRow> {
        self.rows.get(place as usize)
    }

    /// Those of [places] there are.
    pub fn picked(&self, places: &[u32]) -> Vec<WordRow> {
        places.iter().filter_map(|&p| self.row(p).cloned()).collect()
    }

    /// Where the words at [places] of [before], the list as it was, are in this one; those gone left out.
    pub fn followed(&self, before: &WordRows, places: &[u32]) -> Vec<u32> {
        let words: HashSet<_> = places.iter().filter_map(|&p| before.row(p)).map(WordRow::id).collect();
        (0u32..).zip(&self.rows).filter(|(_, w)| words.contains(&w.id())).map(|(i, _)| i).collect()
    }

    pub fn texts(&self) -> Vec<&str> {
        self.rows.iter().map(|w| w.text.as_str()).collect()
    }

    /// Android's `searchWords` over `LexiconView.arrange`.
    pub fn listed(&self, ask: Ask) -> Listing {
        let dated = self.kind != WordKind::Blocked && self.english.is_none();
        let shown = |&i: &u32| !(dated && ask.unused_only) || unused(&self.rows[i as usize]);
        let mut words: Vec<u32> = if dated && ask.recent_first {
            self.recent.iter().copied().filter(shown).collect()
        } else {
            (0..self.rows.len() as u32).filter(shown).collect()
        };
        let all = words.len();
        let key = search_key(ask.query);
        if !key.is_empty() {
            let of = |i: &u32| &self.keys[*i as usize];
            words.retain(|i| of(i).0.contains(&key) || of(i).1.contains(&key));
            // those starting with it first, each part in its order
            words.sort_by_key(|i| !(of(i).0.starts_with(&key) || of(i).1.starts_with(&key)));
        }
        let said = match () {
            _ if all == 0 && !self.rows.is_empty() => format!("没有很久没用的 · 共 {} 个", self.rows.len()),
            _ if all == 0 => "还没有词".to_string(),
            _ if key.is_empty() => format!("共 {all} 个"),
            _ => format!("找到 {} 个，共 {all} 个", words.len()),
        };
        Listing { places: words, said }
    }

    /// The lines under the word at [place]: its pinyin and uses, the tables that cannot type it, its [held] characters
    /// (those 生僻字屏蔽 holds back, not asked for a blocked word).
    pub fn detail(&self, place: u32, held: &[String]) -> String {
        let Some(w) = self.row(place) else { return String::new() };
        let mut lines = vec![if self.english.is_some() { self.corrected(place, w) } else { self.uses(w) }];
        lines.extend(self.cut_short.get(&w.text).cloned());
        if !held.is_empty() {
            lines.push(format!("含屏蔽的字：{}", held.join("、")));
        }
        lines.join("\n")
    }

    // whether it is still corrected first: an added word may never have been typed
    fn corrected(&self, place: u32, w: &WordRow) -> String {
        if self.never_corrected(place) { "不再自动改".into() } else { format!("打过 {} 次", times(w)) }
    }

    fn uses(&self, w: &WordRow) -> String {
        let said = if !w.table.is_empty() {
            let name = TABLES.iter().find(|t| t.0 == w.table).map_or(w.table.as_str(), |t| t.1);
            format!("{name} · {}", w.pinyin)
        } else if self.kind == WordKind::Learned {
            format!("{} · 打过 {} 次", w.pinyin, times(w))
        } else if self.kind == WordKind::Blocked && w.pinyin.is_empty() {
            let any_case = w.text == w.text.to_lowercase();
            (if any_case {
                "英文 · 全小写的词不分大小写屏蔽"
            } else {
                "英文 · 只屏蔽这样写的大小写"
            })
            .to_string()
        } else {
            w.pinyin.clone()
        };
        // a day, not a time: the record keeps no more
        if w.last_used == UNKNOWN { said } else { format!("{said} · 最近用于 {}", day(w.last_used)) }
    }

    /// Whether 编辑 is offered: not for a blocked word, nor a table's own, under the code its rules give it, nor English.
    pub fn editable(&self, place: u32) -> bool {
        self.english.is_none() && self.kind != WordKind::Blocked && self.row(place).is_some_and(|w| w.table.is_empty())
    }

    /// [found]: each word's input methods that commit another before its code ends ([crate::typist::Typist::same_codes]).
    pub fn set_cut_short(&mut self, found: Vec<CutShort>) {
        let line = |(im, word): (String, String)| {
            let name = TABLES.iter().find(|t| t.0 == im).map_or(im.as_str(), |t| t.1);
            format!("{name}：打不出，前面几码就上屏了 {word}")
        };
        self.cut_short = found
            .into_iter()
            .map(|(text, by)| (text, by.into_iter().map(line).collect::<Vec<_>>().join("\n")))
            .collect();
    }
}

fn times(w: &WordRow) -> i64 {
    w.count.round().max(1.0) as i64
}

fn unused(w: &WordRow) -> bool {
    w.idle != UNKNOWN && w.idle >= UNUSED_DAYS
}

// Android's `searchKey`: don't as dont, pinyin however spaced
fn search_key(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| !c.is_whitespace() && *c != '\'').collect()
}

fn day(local: i32) -> String {
    let (y, m, d) = civil(i64::from(local));
    format!("{y}年{m}月{d}日")
}

/// What the form's 词 says as it is typed: [held], its characters 生僻字屏蔽 holds back. Saving is not stopped.
pub fn held_said(held: &[String]) -> String {
    if held.is_empty() {
        return String::new();
    }
    format!("“{}” 是屏蔽的生僻字，加了也打不出", held.join("、"))
}

#[cfg(test)]
#[path = "word_rows_tests.rs"]
mod tests;

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::dictionary::TableDictionary;
use super::options::TableOptions;
use super::saved::SavedPhrases;
use crate::session::{Action, OfferedWord, Snapshot, WordOffer};
use crate::text::{Text, code_point_count, code_points};
use std::collections::HashSet;

/// Where a text splits into words, for an offer to remember it.
pub type Boundaries<'a> = &'a dyn Fn(&[u16]) -> Vec<usize>;

/// `TableWordOffers.MAX_WORDS`.
pub const MAX_WORDS: usize = 2;
/// `MAX_WHOLE`: a whole run is offered up to this long; longer ones are mostly half sentences.
pub const MAX_WHOLE: usize = 4;
// the run's end kept: the boundaries of the whole run up to here
const KEPT: usize = 8;

const FUNCTION_WORDS: &str =
    "的地得了着过是在我你您他她它们这那就也都和与跟吗呢吧啊呀哦嗯么个不没很太还又再才把被给对向从到";
const NO_START: &str = "的地得了着过是在我你他她它和与跟就也都把被给对向从到";
const NO_END_MORE: &str = "说要会能去来有啦嘛嘞滴";
const NUMERALS: &str = "一二三四五六七八九十百千万两零";

/// Characters typed one at a time offered as a word to remember (`table/TableWordOffers.kt`): offered, never learned
/// untapped, and not under a code where adding it would change what a shorter code types.
#[derive(Debug)]
pub struct TableWordOffers {
    // the run's last characters, each one code point
    chars: Vec<Text>,
    // the run's length, beyond what [chars] keeps
    count: usize,
    /// What is offered now; None once withdrawn.
    pub offer: Option<WordOffer>,
    seen: bool,
    glided: bool,
    next_id: i32,
    // seen and left: never again in this field
    given: HashSet<Text>,
}

impl Default for TableWordOffers {
    fn default() -> Self {
        TableWordOffers {
            chars: Vec::new(),
            count: 0,
            offer: None,
            seen: false,
            glided: false,
            next_id: 1,
            given: HashSet::new(),
        }
    }
}

impl TableWordOffers {
    /// `followed`: the run as [action] made [s]; whether it wrote.
    pub fn followed(&mut self, action: &Action, s: &Snapshot, verified: bool, composing: bool) -> bool {
        let glide = matches!(action, Action::Key { glided: true, .. });
        // a glided key starting the next code (顶字) commits a code it is no part of
        let glided_commit = self.glided || glide && !composing;
        let mut wrote = false;
        match action {
            Action::Context(c) => {
                if c.started {
                    self.new_field()
                } else {
                    self.end()
                }
            }
            Action::Reset | Action::CommitRaw => self.end(),
            _ if s.delete_before > 0 => self.end(),
            // the app's Backspace: the run's last character, while the field is as written
            Action::Backspace if !s.handled => {
                if verified {
                    self.deleted()
                } else {
                    self.end()
                }
            }
            _ if !s.commit.is_empty() => {
                wrote = true;
                if glided_commit { self.end() } else { self.committed(&s.commit) }
            }
            _ => self.withdraw(),
        }
        // the key itself went into the field after
        if matches!(action, Action::Key { .. }) && !s.handled {
            self.end();
        }
        self.glided = composing && (glide || self.glided && s.commit.is_empty());
        wrote
    }

    /// `committed`: one Han character goes on the run, anything else ends it.
    pub fn committed(&mut self, text: &[u16]) {
        self.withdraw();
        if !is_han(text) {
            return self.end();
        }
        self.chars.push(text.to_vec());
        self.count += 1;
        if self.chars.len() > KEPT {
            self.chars.remove(0);
        }
    }

    /// `deleted`: a Backspace took the run's last character.
    pub fn deleted(&mut self) {
        self.withdraw();
        if self.chars.pop().is_none() {
            return self.end();
        }
        self.count -= 1;
        if self.chars.is_empty() {
            self.count = 0;
        }
    }

    pub fn end(&mut self) {
        self.withdraw();
        self.chars.clear();
        self.count = 0;
    }

    /// `newField`.
    pub fn new_field(&mut self) {
        self.end();
        self.given.clear();
    }

    pub fn withdraw(&mut self) {
        let Some(o) = self.offer.take() else { return };
        if self.seen {
            self.given.extend(o.words.into_iter().map(|w| w.text));
        }
    }

    /// `shown`: the app's offer [id] stayed up long enough to read.
    pub fn shown(&mut self, id: i32) {
        if self.offer.as_ref().is_some_and(|o| o.id == id) {
            self.seen = true;
        }
    }

    /// `offer`: the words to offer after the last commit, made the [offer]; None for none.
    pub fn make_offer(
        &mut self,
        code_of: &dyn Fn(&[u16]) -> Option<Text>,
        boundaries: Option<Boundaries>,
    ) -> Option<WordOffer> {
        let words: Vec<OfferedWord> = self.picks(code_of, boundaries).into_iter().take(MAX_WORDS).collect();
        if words.is_empty() {
            return None;
        }
        let o = WordOffer { id: self.next_id, words };
        self.next_id += 1;
        self.offer = Some(o.clone());
        self.seen = false;
        Some(o)
    }

    fn picks(&self, code_of: &dyn Fn(&[u16]) -> Option<Text>, boundaries: Option<Boundaries>) -> Vec<OfferedWord> {
        if self.count < 2 {
            return Vec::new();
        }
        // none longer than [chars]: deleted back past what is kept, the run's start is unknown
        let mut lengths = Vec::new();
        if self.count <= MAX_WHOLE {
            lengths.push(self.count);
        }
        if self.count >= 3 {
            lengths.push(3);
        }
        lengths.push(2);
        lengths.dedup();
        let kept: Text = self.chars.concat();
        let starts: Option<HashSet<usize>> = boundaries.map(|b| b(&kept).into_iter().collect());
        let mut out = Vec::new();
        for n in lengths.into_iter().filter(|&n| n <= self.chars.len()) {
            let part = &self.chars[self.chars.len() - n..];
            let text: Text = part.concat();
            // a start inside the model's word (结束也's 束也) is half a word
            if starts.as_ref().is_some_and(|s| !s.contains(&(kept.len() - text.len()))) {
                continue;
            }
            if self.given.contains(&text) || !word_like(part) {
                continue;
            }
            if let Some(code) = code_of(&text) {
                out.push(OfferedWord { text, code });
            }
        }
        out
    }
}

fn in_set(set: &str, c: &[u16]) -> bool {
    set.encode_utf16().any(|u| c.len() == 1 && c[0] == u)
}

fn word_like(part: &[Text]) -> bool {
    let no_end = |c: &[u16]| in_set(FUNCTION_WORDS, c) || in_set(NO_END_MORE, c);
    if part.iter().all(|c| in_set(FUNCTION_WORDS, c)) {
        return false;
    }
    if in_set(NO_START, &part[0]) || no_end(&part[part.len() - 1]) {
        return false;
    }
    if part.iter().all(|c| *c == part[0]) {
        return false;
    }
    !part.iter().all(|c| in_set(NUMERALS, c))
}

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

/// `isHan`: one code point of the Han script (`Character.UnicodeScript.HAN`).
pub fn is_han(text: &[u16]) -> bool {
    if code_point_count(text) != 1 {
        return false;
    }
    let c = code_points(text).next().unwrap_or(0);
    HAN.iter().any(|&(a, b)| (a..=b).contains(&c))
}

// Java 17's UnicodeScript.HAN ranges
const HAN: [(u32, u32); 19] = [
    (0x2E80, 0x2E99),
    (0x2E9B, 0x2EF3),
    (0x2F00, 0x2FD5),
    (0x3005, 0x3005),
    (0x3007, 0x3007),
    (0x3021, 0x3029),
    (0x3038, 0x303B),
    (0x3400, 0x4DBF),
    (0x4E00, 0x9FFC),
    (0xF900, 0xFA6D),
    (0xFA70, 0xFAD9),
    (0x16FF0, 0x16FF1),
    (0x20000, 0x2A6DD),
    (0x2A700, 0x2B734),
    (0x2B740, 0x2B81D),
    (0x2B820, 0x2CEA1),
    (0x2CEB0, 0x2EBE0),
    (0x2F800, 0x2FA1D),
    (0x30000, 0x3134A),
];

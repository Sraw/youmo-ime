// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `TableWordOffers`: words offered to remember after characters typed one at a time, never learned untapped.
//! The table's own constructor (a word's code in the table) is the table session's; this is the one by closures.

use super::{Action, OfferedWord, Snapshot, WordOffer};
use crate::text::{Text, code_point_count, code_points};
use std::collections::HashSet;

/// `MAX_WORDS`.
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

/// Word starts of a text, 0 and its length included.
pub type Boundaries<'a> = &'a dyn Fn(&[u16]) -> Vec<usize>;

/// `TableWordOffers`: offered, never learned untapped; [code_of] the code a run's text is offered under (None:
/// not offered), [boundaries] None without a sentence model.
#[derive(Default)]
pub struct TableWordOffers {
    // the run's last characters, each one code point
    chars: Vec<Text>,
    // the run's length, beyond what [chars] keeps
    count: usize,
    /// What is offered now; None once withdrawn.
    pub offer: Option<WordOffer>,
    // told by the app once up long enough to read
    seen: bool,
    // the code being typed has a glided key: its commit is a glide's, which ends a run
    glided: bool,
    next_id: i32,
    // seen and left: never again in this field
    given: HashSet<Text>,
    // the whole run, to learn its words from as it ends
    run: Vec<Text>,
    /// A run just ended, two characters or more, till taken.
    pub ended: Option<Vec<Text>>,
}

/// A run's characters learned from at most: its end, past a run this long, is mostly a sentence.
const RUN: usize = 32;

fn in_set(set: &str, text: &[u16]) -> bool {
    text.len() == 1 && set.encode_utf16().any(|c| c == text[0])
}

fn no_end(text: &[u16]) -> bool {
    in_set(FUNCTION_WORDS, text) || in_set(NO_END_MORE, text)
}

/// `Character.UnicodeScript.of(c) == HAN`, as Java 21 has it.
pub fn is_han_script(c: u32) -> bool {
    const RANGES: [(u32, u32); 21] = [
        (0x2E80, 0x2E99),
        (0x2E9B, 0x2EF3),
        (0x2F00, 0x2FD5),
        (0x3005, 0x3005),
        (0x3007, 0x3007),
        (0x3021, 0x3029),
        (0x3038, 0x303B),
        (0x3400, 0x4DBF),
        (0x4E00, 0x9FFF),
        (0xF900, 0xFA6D),
        (0xFA70, 0xFAD9),
        (0x16FE2, 0x16FE3),
        (0x16FF0, 0x16FF1),
        (0x20000, 0x2A6DF),
        (0x2A700, 0x2B739),
        (0x2B740, 0x2B81D),
        (0x2B820, 0x2CEA1),
        (0x2CEB0, 0x2EBE0),
        (0x2F800, 0x2FA1D),
        (0x30000, 0x3134A),
        (0x31350, 0x323AF),
    ];
    RANGES.iter().any(|&(a, b)| (a..=b).contains(&c))
}

// `isHan`: one code point of the Han script
fn is_han(text: &[u16]) -> bool {
    code_point_count(text) == 1 && code_points(text).next().is_some_and(is_han_script)
}

impl TableWordOffers {
    pub fn new() -> Self {
        TableWordOffers { next_id: 1, ..TableWordOffers::default() }
    }

    /// `followed`: what [action] did ([s]) to the run; whether it wrote.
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
        if self.run.len() < RUN {
            self.run.push(text.to_vec());
        }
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
        if self.run.len() == self.count {
            self.run.pop();
        }
        self.count -= 1;
        if self.chars.is_empty() {
            self.count = 0;
        }
    }

    pub fn end(&mut self) {
        self.withdraw();
        let run = std::mem::take(&mut self.run);
        if run.len() >= 2 {
            self.ended = Some(run);
        }
        self.chars.clear();
        self.count = 0;
    }

    /// `newField`: what was left there may be offered here.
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
    pub fn offer(
        &mut self,
        boundaries: Option<Boundaries<'_>>,
        code_of: &mut dyn FnMut(&[u16]) -> Option<Text>,
    ) -> Option<WordOffer> {
        let mut words = self.picks(boundaries, code_of);
        words.truncate(MAX_WORDS);
        if words.is_empty() {
            return None;
        }
        let o = WordOffer { id: self.next_id, words };
        self.next_id += 1;
        self.offer = Some(o.clone());
        self.seen = false;
        Some(o)
    }

    fn picks(
        &self,
        boundaries: Option<Boundaries<'_>>,
        code_of: &mut dyn FnMut(&[u16]) -> Option<Text>,
    ) -> Vec<OfferedWord> {
        if self.count < 2 {
            return Vec::new();
        }
        // none longer than [chars]: deleted back past what is kept, the run's start is unknown
        let mut lengths = Vec::new();
        if self.count <= MAX_WHOLE {
            lengths.push(self.count);
        }
        if self.count >= 3 && !lengths.contains(&3) {
            lengths.push(3);
        }
        if !lengths.contains(&2) {
            lengths.push(2);
        }
        lengths.retain(|&n| n <= self.chars.len());
        let kept: Text = self.chars.concat();
        let starts: Option<HashSet<usize>> = boundaries.map(|b| b(&kept).into_iter().collect());
        let mut out = Vec::new();
        for n in lengths {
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

pub(super) fn word_like(part: &[Text]) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::u16s;

    #[test]
    fn han_is_the_script_not_the_block() {
        assert!(is_han(&u16s("〇")) && is_han(&u16s("々")) && is_han(&u16s("⺀")));
        assert!(!is_han(&u16s("〆")) && !is_han(&u16s("中文")) && !is_han(&u16s("a")));
    }

    #[test]
    fn a_run_of_characters_offers_its_words() {
        let mut o = TableWordOffers::new();
        for c in ["中", "国", "人", "民"] {
            o.committed(&u16s(c));
        }
        let made = o.offer(None, &mut |t| Some(t.to_vec())).expect("an offer");
        let texts: Vec<String> = made.words.iter().map(|w| String::from_utf16_lossy(&w.text)).collect();
        assert_eq!(texts, ["中国人民", "国人民"]);
        o.shown(made.id);
        o.end();
        assert!(o.offer(None, &mut |t| Some(t.to_vec())).is_none());
    }

    // @Uat("TBL-11g")
    #[test]
    fn a_long_run_offers_its_end_and_characters_deleted_leave_it() {
        // (why, typed, deleted after, typed then, offered); 汪小 is a word of the table's
        let nine = "汪小明".repeat(3);
        let rows = [
            ("a run of four whole, and its last three", "汪小明汪", 0, "", vec!["汪小明汪", "小明汪"]),
            ("past four, not whole", "汪小明汪小", 0, "", vec!["明汪小"]),
            ("nine: the last three and two", &nine, 0, "", vec!["汪小明", "小明"]),
            ("deleted back past what is kept, only what is typed since is known", &nine, 7, "明", vec!["小明"]),
            ("a character deleted is out of the run", "汪小工", 1, "明", vec!["汪小明", "小明"]),
            ("five deleted back to four, whole", "汪小明汪小", 1, "", vec!["汪小明汪", "小明汪"]),
            ("nothing left known, four typed since are whole", &nine, 8, "小明汪小", vec!["小明汪小", "明汪小"]),
            ("all of them deleted, a run begins anew", "汪小", 2, "小明", vec!["小明"]),
        ];
        let failed: Vec<String> = rows
            .iter()
            .filter_map(|(why, typed, deleted, then, offered)| {
                let mut o = TableWordOffers::new();
                let one = |o: &mut TableWordOffers, c: char| o.committed(&u16s(&c.to_string()));
                typed.chars().for_each(|c| one(&mut o, c));
                (0..*deleted).for_each(|_| o.deleted());
                then.chars().for_each(|c| one(&mut o, c));
                let made = o.offer(None, &mut |t| (t != u16s("汪小")).then(|| t.to_vec()));
                let words: Vec<String> =
                    made.iter().flat_map(|m| &m.words).map(|w| String::from_utf16_lossy(&w.text)).collect();
                (words != *offered).then(|| format!("{why}: {words:?}"))
            })
            .collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }

    #[test]
    fn half_of_a_word_the_model_knows_is_not_offered() {
        let mut o = TableWordOffers::new();
        ["结", "束", "明", "天"].iter().for_each(|c| o.committed(&u16s(c)));
        // 结束 明天: a word starts at 0 and 2
        let made = o.offer(Some(&|_| vec![0, 2, 4]), &mut |t| Some(t.to_vec())).expect("an offer");
        let words: Vec<String> = made.words.iter().map(|w| String::from_utf16_lossy(&w.text)).collect();
        assert_eq!(words, ["结束明天", "明天"]);
    }
}

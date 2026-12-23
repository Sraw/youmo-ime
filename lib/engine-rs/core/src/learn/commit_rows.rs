// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The rows one commit learns (`CommitRows`), from its picks as the session saw them; positions are the session
//! input's. Level 1: each pick after the word before it; level 2: the whole commit, or each run of its words between
//! characters with no reading; level 3: each word of a pick the
//! first shown sentence also has as a word, under its own keys. A row is learned once per commit: the first level to
//! give it says whether it was corrected.

use super::{Code, Row, Word, Words};
use crate::text::Text;
use crate::util::LinkedMap;
use std::collections::BTreeMap;

/// The first sentence shown at a pick: its words' texts and where each ends, from [from]; no text (empty) for one that
/// read as nothing, None for one whose place an earlier word's text is over.
#[derive(Clone, Debug)]
pub struct Shown {
    pub from: usize,
    pub texts: Vec<Option<Text>>,
    pub ends: Vec<usize>,
}

impl Shown {
    // whether it has a word start or end at both
    fn bounds(&self, start: usize, end: usize) -> bool {
        let at = |i: usize| i == self.from || self.ends.contains(&i);
        at(start) && at(end)
    }
}

/// A pick: [words] from [from], each ending at [ends]; [how] it was committed; [reference] the first candidate it
/// was picked from; [shown] the first sentence then; [own] the decoder's own first.
#[derive(Clone, Debug)]
pub struct Pick {
    pub from: usize,
    pub words: Vec<Word>,
    pub ends: Vec<usize>,
    pub how: u16,
    pub reference: Text,
    pub shown: Option<Shown>,
    pub own: bool,
    /// Keys read as their neighbours, by input position to the key meant: learned as that key.
    pub slips: BTreeMap<usize, u16>,
    /// Among its words is a character with no reading there (a custom phrase's): learned are the words beside it,
    /// each run of them as a whole commit is.
    pub in_parts: bool,
}

impl Pick {
    pub fn to(&self) -> usize {
        *self.ends.last().expect("a pick's words")
    }

    pub fn text(&self) -> Text {
        self.words.iter().flat_map(|w| w.text.iter().copied()).collect()
    }
}

/// The rows of [picks] after [prev] (empty for none): [code] gives the keys between positions read as the words;
/// [origin] a text's source.
pub fn build(
    prev: &[u16],
    picks: &[Pick],
    code: &dyn Fn(usize, usize, &[Word]) -> Code,
    origin: &dyn Fn(&Words) -> i32,
) -> Vec<Row> {
    if picks.is_empty() {
        return Vec::new();
    }
    let mut rows: LinkedMap<(Code, Text, Words), Row> = LinkedMap::new();
    // the first level to give a row says whether it was corrected; the others only add their level
    fn add(rows: &mut LinkedMap<(Code, Text, Words), Row>, row: Row) {
        let key = (row.code.clone(), row.prev.clone(), row.words.clone());
        let next = match rows.get(&key) {
            None => row,
            Some(had) => Row { flags: had.flags | (row.flags & Row::LEVELS), ..had.clone() },
        };
        rows.insert(key, next);
    }
    let mut prevs: Vec<Text> = Vec::new();
    for p in picks {
        let before = prev_after(prev, &picks[..prevs.len()]);
        prevs.push(before.clone());
        if p.in_parts {
            continue;
        }
        let words = Words::new(p.words.clone());
        let corrected = p.text() != p.reference && !p.reference.is_empty();
        let own = if corrected && p.own { Row::OWN_FIRST } else { 0 };
        let origin = origin(&words);
        add(
            &mut rows,
            Row {
                flags: Row::PICK | (if corrected { Row::CORRECTED } else { 0 }) | own,
                code: code(p.from, p.to(), &p.words),
                prev: before,
                words,
                how: p.how,
                origin,
                shown: p.reference.clone(),
            },
        );
    }
    let all = Words::new(picks.iter().flat_map(|p| p.words.iter().cloned()).collect());
    let any_corrected = rows.values().any(Row::corrected);
    let how = if picks.iter().any(|p| p.how == b'H' as u16) {
        b'H' as u16
    } else if picks.len() == 1 {
        picks[0].how
    } else {
        b'C' as u16
    };
    let shown = if picks.len() == 1 { picks[0].reference.clone() } else { Text::new() };
    if !picks.iter().any(|p| p.in_parts) {
        let origin_all = origin(&all);
        add(
            &mut rows,
            Row {
                flags: Row::WHOLE | if any_corrected { Row::CORRECTED } else { 0 },
                code: code(picks[0].from, picks[picks.len() - 1].to(), &all.list),
                prev: prev.to_vec(),
                words: all,
                how,
                origin: origin_all,
                shown,
            },
        );
    }
    for (k, p) in picks.iter().enumerate() {
        words(p, &prevs[k], code, origin, &mut |row| add(&mut rows, row));
    }
    // after the words: one alone keeps what its own row says of being corrected
    if picks.iter().any(|p| p.in_parts) {
        runs(prev, picks, how, code, origin, &mut |row| add(&mut rows, row));
    }
    rows.values().cloned().collect()
}

/// The word the next pick follows, as its level-1 row files it: [prev] before the first, else the last pick's last
/// word.
pub fn prev_after(prev: &[u16], picks: &[Pick]) -> Text {
    picks.last().and_then(|p| p.words.last()).map_or_else(|| prev.to_vec(), |w| w.text.clone())
}

// level 2 where a character has no reading: each stretch of words beside such, after the text before it
fn runs(
    prev: &[u16],
    picks: &[Pick],
    how: u16,
    code: &dyn Fn(usize, usize, &[Word]) -> Code,
    origin: &dyn Fn(&Words) -> i32,
    add: &mut dyn FnMut(Row),
) {
    let all: Vec<(&Word, usize, usize, bool)> = picks.iter().flat_map(placed).collect();
    let mut before = prev;
    for run in all.chunk_by(|a, b| a.0.reading.is_empty() == b.0.reading.is_empty()) {
        if !run[0].0.reading.is_empty() {
            let words = Words::new(run.iter().map(|w| w.0.clone()).collect());
            add(Row {
                flags: Row::WHOLE | if run.iter().any(|w| w.3) { Row::CORRECTED } else { 0 },
                code: code(run[0].1, run[run.len() - 1].2, &words.list),
                prev: before.to_vec(),
                origin: origin(&words),
                words,
                how,
                shown: Text::new(),
            });
        }
        before = &run[run.len() - 1].0.text;
    }
}

// [p]'s words, from and to where, and whether each was corrected to: with its pick, or alone where the pick is in parts
fn placed(p: &Pick) -> impl Iterator<Item = (&Word, usize, usize, bool)> {
    let picked = !p.in_parts && p.text() != p.reference && !p.reference.is_empty();
    p.words.iter().enumerate().map(move |(i, word)| {
        let (start, end) = (if i == 0 { p.from } else { p.ends[i - 1] }, p.ends[i]);
        let shown = p.shown.as_ref().filter(|s| p.in_parts && s.bounds(start, end));
        (
            word,
            start,
            end,
            picked || shown.is_some_and(|s| shown_between(s, start, end).is_some_and(|t| t != word.text)),
        )
    })
}

// level 3: [p]'s words the first shown sentence also has as words, after [prev]
fn words(
    p: &Pick,
    prev: &[u16],
    code: &dyn Fn(usize, usize, &[Word]) -> Code,
    origin: &dyn Fn(&Words) -> i32,
    add: &mut dyn FnMut(Row),
) {
    let Some(sentence) = &p.shown else { return };
    let mut word_prev = prev.to_vec();
    for (i, word) in p.words.iter().enumerate() {
        let start = if i == 0 { p.from } else { p.ends[i - 1] };
        let end = p.ends[i];
        if sentence.bounds(start, end) && !(p.in_parts && word.reading.is_empty()) {
            let there = shown_between(sentence, start, end);
            let words = Words::new(vec![word.clone()]);
            let flags = Row::WORD | if there.as_ref().is_some_and(|t| *t != word.text) { Row::CORRECTED } else { 0 };
            let origin = origin(&words);
            add(Row {
                flags,
                code: code(start, end, std::slice::from_ref(word)),
                prev: word_prev.clone(),
                words,
                how: p.how,
                origin,
                shown: there.unwrap_or_default(),
            });
        }
        word_prev = word.text.clone();
    }
}

// [shown]'s text from [start] to [end], both at its word ends; None where an earlier word's is over the start
fn shown_between(shown: &Shown, start: usize, end: usize) -> Option<Text> {
    let mut text = None;
    let mut from = shown.from;
    for (t, &to) in shown.texts.iter().zip(&shown.ends) {
        if from == start {
            text = Some(t.clone()?);
        } else if from > start && to <= end {
            text.get_or_insert_with(Text::new).extend(t.iter().flatten());
        }
        from = to;
    }
    text
}

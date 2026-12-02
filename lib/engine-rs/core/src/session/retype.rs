// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `Retype`: a commit typed again for those deleted before it, each deleted one taking the next of the commit's
//! units as its kind's matcher reads them, learned under its code where the word before is the same.

use crate::learn::commit_rows::Pick;
use crate::learn::imported::spelled;
use crate::learn::{Commit, Row, Word, Words};
use crate::pinyin::Kind;
use crate::pinyin::SyllableGraph;
use crate::pinyin::syllables;
use crate::text::{Text, all_han, code_point_count, lossy};
use std::collections::HashMap;

/// `Retype.Units`: a commit as units, a character each, with its syllable and the word before word starts.
#[derive(Clone, Debug, Default)]
pub struct Units {
    pub texts: Vec<Text>,
    pub syllables: Vec<i32>,
    pub word_before: HashMap<usize, Text>,
    pub whole: bool,
}

/// `Retype.Matcher`: how many units from a place a deleted commit's retyping takes.
pub type Matcher<'a> = Box<dyn Fn(&Units, usize) -> Option<usize> + 'a>;

/// `Retype.Match`: the rows added, how many deleted commits were typed again, whether the next waits.
#[derive(Clone, Debug, Default)]
pub struct Match {
    pub rows: Vec<Row>,
    pub typed_again: usize,
    pub goes_on: bool,
}

/// `Retype`.
pub struct Retype;

impl Retype {
    /// `match`: [units] typed again for [deleted], each by its matcher.
    pub fn matched<'a>(
        deleted: &[Commit],
        prev: &[u16],
        units: &Units,
        rows: &[Row],
        matcher_of: &dyn Fn(&Row) -> Option<Matcher<'a>>,
        origin: &dyn Fn(&Words) -> i32,
    ) -> Match {
        let mut out = Vec::new();
        let mut at = 0;
        let mut matched = 0;
        let mut last = prev.to_vec();
        for k in deleted {
            if at == units.texts.len() {
                return Match { rows: out, typed_again: matched, goes_on: units.whole };
            }
            let Some(whole) = k.rows.iter().find(|r| r.whole()) else { break };
            let n = matcher_of(whole).and_then(|m| m(units, at)).filter(|&n| n > 0 && at + n <= units.texts.len());
            let Some(n) = n else { break };
            let text: Text = units.texts[at..at + n].concat();
            let reading = if units.syllables.is_empty() { Text::new() } else { spelled(&units.syllables[at..at + n]) };
            let own = rows.iter().any(|r| {
                r.code == whole.code && r.prev == whole.prev && r.words.text == text && r.words.reading == reading
            });
            if units.word_before.get(&at).unwrap_or(&last) == &whole.prev && !own {
                out.push(row(whole, Words::new(vec![Word::new(text.clone(), reading)]), origin));
            }
            last = text;
            at += n;
            matched += 1;
        }
        Match { rows: out, typed_again: matched, goes_on: false }
    }

    /// `byReading`: pinyin's matcher over the deleted commit's keys; whole syllables not read by 简拼 in the middle
    /// nor slipped.
    pub fn by_reading(graph: SyllableGraph) -> Matcher<'static> {
        let whole = graph.has_other_readings() && graph.reads_whole(graph.start, graph.end());
        Box::new(move |units, from| go(&graph, whole, units, from, graph.start, from))
    }

    /// `syllables`: a pinyin commit's [picks] as units, as far as its words are Han read so.
    pub fn syllables(prev: &[u16], picks: &[Pick]) -> Units {
        let mut out = Units::default();
        let mut before = prev.to_vec();
        for w in picks.iter().flat_map(|p| p.words.iter()) {
            let Some(ids) = syllables_of(w) else { return out };
            out.word_before.insert(out.syllables.len(), before.clone());
            let mut c = 0;
            for _ in 0..ids.len() {
                let next = c + if (0xD800..0xDC00).contains(&w.text[c]) && c + 1 < w.text.len() { 2 } else { 1 };
                out.texts.push(w.text[c..next].to_vec());
                c = next;
            }
            out.syllables.extend(ids);
            before = w.text.clone();
        }
        out.whole = true;
        out
    }
}

fn go(graph: &SyllableGraph, whole: bool, units: &Units, from: usize, place: usize, k: usize) -> Option<usize> {
    if place == graph.end() {
        return (k - from > 0).then_some(k - from);
    }
    if k == units.syllables.len() {
        return None;
    }
    for e in graph.edges(place) {
        if graph.kind(e) == Kind::Raw || whole && graph.reads_otherwise(e) {
            continue;
        }
        let m = graph.matches(e);
        if m.syllables.contains(&units.syllables[k])
            && let Some(n) = go(graph, whole, units, from, graph.to(e), k + 1)
        {
            return Some(n);
        }
    }
    None
}

// corrected as against the first shown then, else what was committed; not WHOLE: no second use nor a pair
fn row(whole: &Row, words: Words, origin: &dyn Fn(&Words) -> i32) -> Row {
    let reference = if whole.shown.is_empty() { whole.words.text.clone() } else { whole.shown.clone() };
    let corrected = if words.text != reference { Row::CORRECTED } else { 0 };
    let origin = origin(&words);
    Row {
        flags: Row::PICK | corrected,
        code: whole.code.clone(),
        prev: whole.prev.clone(),
        words,
        how: Row::HOW_PICKED,
        origin,
        shown: reference,
    }
}

fn syllables_of(w: &Word) -> Option<Vec<i32>> {
    if w.reading.is_empty() || !all_han(&w.text) {
        return None;
    }
    let ids: Vec<i32> = w.reading.split(|&c| c == b' ' as u16).map(|p| syllables().id(&lossy(p))).collect();
    (ids.iter().all(|&i| i >= 0) && ids.len() == code_point_count(&w.text)).then_some(ids)
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The clipboard's search by letters (ime-core's `ClipboardSearch`): a Latin letter matches itself, any case; a Han character
//! any of its readings in full or its start, so `gongyuan`, `gy` and `gyuan` all find 公园. Anything else (digits, marks,
//! spaces) breaks a match: the search keys have letters only.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use youmo_engine::pinyin::syllables;

use crate::text::is_low_surrogate;

/// Results shown at most: a strip scrolled sideways, not a list to page through.
pub const LIMIT: usize = 64;

#[derive(Clone, Debug, Default)]
pub struct ClipboardSearch {
    readings: HashMap<u32, Vec<&'static str>>,
}

pub fn letters(query: &str) -> String {
    query.to_lowercase().chars().filter(char::is_ascii_lowercase).collect()
}

impl ClipboardSearch {
    /// Over the engine's character readings (syllable ids), spelled once here: a search asks per character. The capital
    /// "syllables" are Latin letters, never typed ([letters]); ü's lve and nve are also lue and nue, as often typed.
    pub fn of(char_syllables: &HashMap<u32, Vec<i32>>) -> Self {
        let spelled = |ids: &Vec<i32>| {
            // an id off the table (data built for another one) is one reading lost, not every character's
            let known = 0..syllables().count() as i32;
            let mut out: Vec<_> =
                ids.iter().filter(|id| known.contains(id)).map(|&id| syllables().spelling(id)).collect();
            for (spelling, typed) in [("lve", "lue"), ("nve", "nue")] {
                if out.contains(&spelling) {
                    out.push(typed);
                }
            }
            out
        };
        Self { readings: char_syllables.iter().map(|(&c, ids)| (c, spelled(ids))).collect() }
    }

    /// Where `query`'s letters first match in `text`; None for none or no letters.
    pub fn find(&self, text: &[u16], query: &str) -> Option<Range<usize>> {
        let typed = letters(query);
        if typed.is_empty() {
            return None;
        }
        let mut seek = Seek { readings: &self.readings, text, typed: &typed, failed: HashSet::new() };
        let mut start = 0;
        while start < text.len() {
            if let Some(end) = seek.end(start, 0) {
                return Some(start..end);
            }
            start += seek.char_at(start).1;
        }
        None
    }

    /// The first `limit` of `texts` (by index) `query` matches in, each with its match. Asked ahead of each, `goes_on` false
    /// stops a search a newer key made stale.
    pub fn search<'a>(
        &self,
        texts: impl IntoIterator<Item = &'a [u16]>,
        query: &str,
        limit: usize,
        mut goes_on: impl FnMut() -> bool,
    ) -> Vec<(usize, Range<usize>)> {
        let found = texts.into_iter().enumerate().take_while(|_| goes_on());
        found.filter_map(|(i, text)| Some((i, self.find(text, query)?))).take(limit).collect()
    }
}

struct Seek<'a> {
    readings: &'a HashMap<u32, Vec<&'static str>>,
    text: &'a [u16],
    typed: &'a str,
    /// The states that found no match: one fails the same from any start, so a long text is not walked again per start. A
    /// state of no letters yet is tried once, by its start, and not kept.
    failed: HashSet<(usize, usize)>,
}

impl Seek<'_> {
    /// Its code point and how many units it takes; an unpaired surrogate is none.
    fn char_at(&self, i: usize) -> (u32, usize) {
        let c = char::decode_utf16(self.text[i..].iter().copied().take(2)).next();
        c.and_then(Result::ok).map_or((0, 1), |c| (c.into(), c.len_utf16()))
    }

    /// The end of a match of what is typed from `q` on at `i`.
    fn end(&mut self, i: usize, q: usize) -> Option<usize> {
        let left = &self.typed[q..];
        if left.is_empty() {
            return Some(i);
        }
        if i >= self.text.len() || self.failed.contains(&(i, q)) {
            return None;
        }
        let (c, units) = self.char_at(i);
        let end = match u8::try_from(c) {
            Ok(c) if c.is_ascii() => {
                if left.as_bytes()[0] == c.to_ascii_lowercase() {
                    self.end(i + units, q + 1)
                } else {
                    None
                }
            }
            _ => self.readings.get(&c).and_then(|readings| {
                readings.iter().find_map(|reading| {
                    let same = reading.bytes().zip(left.bytes()).take_while(|(r, t)| r == t).count();
                    (1..=same).rev().find_map(|taken| self.end(i + units, q + taken))
                })
            }),
        };
        if end.is_none() && q > 0 {
            self.failed.insert((i, q));
        }
        end
    }
}

/// What a result shows of `text` with `found` in it: one line from up to `before` units ahead of the match (`…` for what is cut
/// off), `chars` at least while there are, and where the match is in it.
pub fn excerpt(text: &[u16], found: &Range<usize>, before: usize, chars: usize) -> (Vec<u16>, Range<usize>) {
    let mut from = found.start.saturating_sub(before);
    // not into a surrogate pair, at either end: half of one is drawn as a box
    if from > 0 && is_low_surrogate(text[from]) {
        from -= 1;
    }
    let mut end = text.len().min(found.end.max(from + chars));
    if end < text.len() && is_low_surrogate(text[end]) {
        end -= 1;
    }
    let lead: &[u16] = if from > 0 { &[0x2026] } else { &[] };
    // one for one: the match keeps its place
    let line = text[from..end].iter().map(|&c| match c {
        0x0A..=0x0D | 0x85 | 0x2028 | 0x2029 => b' '.into(),
        c => c,
    });
    let shown: Vec<u16> = lead.iter().copied().chain(line).collect();
    let first = lead.len() + found.start - from;
    let last = shown.len().min(first + found.len());
    (shown, first..last)
}

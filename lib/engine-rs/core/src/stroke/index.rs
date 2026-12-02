// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Mainland, StrokeKeys, Strokes, java_compare};
use std::collections::{HashSet, VecDeque};

/// 笔画's characters by a pattern of [`Strokes::KEYS`] and [`StrokeKeys::WILDCARD`]s (one stroke each), a prefix of
/// any order the table has: `StrokeIndex` of `engine/stroke/StrokeIndex.kt`. [mainland] says whether a
/// character's mainland order matches; one matched by another order alone goes after the likelier ones.
pub struct StrokeIndex<'s, 'a> {
    strokes: &'s Strokes<'a>,
    mainland: &'s dyn Mainland,
    rank_of: Vec<i32>,
}

/// In the sentence model's log10 units: a character matched by another order alone ranks as one ten times rarer.
pub const ALT_PENALTY: f32 = 1.0;
// past this many entries the ranked table is walked instead, stopping once a page is found
const SORTED_MAX: i64 = 4096;
const EXPANDED_MAX: usize = 3;

impl<'s, 'a> StrokeIndex<'s, 'a> {
    pub fn new(strokes: &'s Strokes<'a>, mainland: &'s dyn Mainland) -> Self {
        let order = strokes.order();
        let mut rank_of = vec![0; order.len()];
        for (i, &e) in order.iter().enumerate() {
            rank_of[e as usize] = i as i32;
        }
        StrokeIndex { strokes, mainland, rank_of }
    }

    pub fn strokes(&self) -> &'s Strokes<'a> {
        self.strokes
    }

    /// `chars`: the characters [pattern] starts, each once, made as they are gone through: the mainland's
    /// likeliest first, those of another order alone held back by [`ALT_PENALTY`].
    pub fn chars(&self, pattern: &[u16]) -> Chars<'_, 's, 'a> {
        let valid =
            !pattern.is_empty() && pattern.iter().all(|&p| p == StrokeKeys::WILDCARD || Strokes::KEYS.contains(&p));
        let source = if !valid {
            Source::Ranked(Vec::new(), 0)
        } else {
            match self.ranked(pattern) {
                Some(entries) => Source::Ranked(entries, 0),
                None => Source::Order(0),
            }
        };
        Chars {
            index: self,
            pattern: pattern.to_vec(),
            source,
            seen: HashSet::new(),
            held: VecDeque::new(),
            ready: VecDeque::new(),
            drained: false,
        }
    }

    /// `heldBack`: whether [text], one of [chars] of [pattern], matched only by an order not the mainland's.
    pub fn held_back(&self, text: &[u16], pattern: &[u16]) -> bool {
        text.len() == 1 && self.mainland.order_matches(text[0] as i32, pattern, false) == Some(false)
    }

    /// `whole`: up to [n] characters written in just [pattern]'s strokes (the mainland's order where known),
    /// likeliest first.
    pub fn whole(&self, pattern: &[u16], n: usize) -> Vec<Vec<u16>> {
        if pattern.is_empty() || n == 0 {
            return Vec::new();
        }
        let table = &self.strokes.table;
        // each entry's character once, the mainland's order where known
        let chars = |entries: &mut dyn Iterator<Item = usize>, limit: usize| -> Vec<Vec<u16>> {
            let mut seen = HashSet::new();
            entries
                .map(|e| table.text_char(e, 0))
                .filter(|&c| seen.insert(c))
                .filter(|&c| self.mainland.order_matches(c as i32, pattern, true).unwrap_or(true))
                .take(limit)
                .map(|c| vec![c])
                .collect()
        };
        let Some(prefixes) = expanded(pattern) else {
            // too many wildcards to spell out: the table in its likeliest-first order, till [n] are found
            let order = self.strokes.order();
            let mut entries = order
                .iter()
                .map(|&e| e as usize)
                .filter(|&e| self.strokes.entry_matches(e, pattern, StrokeKeys::WILDCARD, true));
            return chars(&mut entries, n);
        };
        // a code sorts before every longer one it starts: the whole ones lead the range
        let mut exact = prefixes
            .iter()
            .flat_map(|prefix| table.prefix_range(prefix).take_while(move |&e| table.code_length(e) == prefix.len()));
        let found = chars(&mut exact, usize::MAX);
        let scores: Vec<f32> = found.iter().map(|t| self.strokes.score_of(t)).collect();
        let mut at: Vec<usize> = (0..found.len()).collect();
        at.sort_by(|&x, &y| java_compare(scores[y], scores[x]));
        at.into_iter().take(n).map(|i| found[i].clone()).collect()
    }

    // the entries [pattern] starts in rank order, where few enough to sort; None: walk the ranked table instead
    fn ranked(&self, pattern: &[u16]) -> Option<Vec<i32>> {
        let ranges: Vec<_> = expanded(pattern)?.iter().map(|p| self.strokes.table.prefix_range(p)).collect();
        let total: i64 = ranges.iter().map(|r| r.len() as i64).sum();
        if total > SORTED_MAX {
            return None;
        }
        let mut keys: Vec<i64> =
            ranges.into_iter().flatten().map(|e| ((self.rank_of[e] as i64) << 32) | e as i64).collect();
        keys.sort();
        Some(keys.into_iter().map(|k| k as i32).collect())
    }
}

// [pattern] with each wildcard spelt out as every stroke, in the Kotlin flatMap's order; None past EXPANDED_MAX
fn expanded(pattern: &[u16]) -> Option<Vec<Vec<u16>>> {
    if pattern.iter().filter(|&&p| p == StrokeKeys::WILDCARD).count() > EXPANDED_MAX {
        return None;
    }
    let mut out = vec![Vec::new()];
    for &p in pattern {
        out = if p == StrokeKeys::WILDCARD {
            out.iter()
                .flat_map(|s| {
                    Strokes::KEYS.iter().map(move |&k| {
                        let mut t = s.clone();
                        t.push(k);
                        t
                    })
                })
                .collect()
        } else {
            out.into_iter()
                .map(|mut s| {
                    s.push(p);
                    s
                })
                .collect()
        };
    }
    Some(out)
}

enum Source {
    // the entries in rank order, and the next
    Ranked(Vec<i32>, usize),
    // the next place in the table's whole order
    Order(usize),
}

/// [`StrokeIndex::chars`]' characters, as the Kotlin sequence yields them.
pub struct Chars<'i, 's, 'a> {
    index: &'i StrokeIndex<'s, 'a>,
    pattern: Vec<u16>,
    source: Source,
    seen: HashSet<u16>,
    held: VecDeque<(u16, f32)>,
    // what one entry let go: the held ones it passes, then itself
    ready: VecDeque<u16>,
    drained: bool,
}

impl Chars<'_, '_, '_> {
    fn next_entry(&mut self) -> Option<usize> {
        let strokes = self.index.strokes;
        match &mut self.source {
            Source::Ranked(entries, at) => {
                let e = *entries.get(*at)?;
                *at += 1;
                Some(e as usize)
            }
            Source::Order(at) => {
                let order = strokes.order();
                while *at < order.len() {
                    let e = order[*at] as usize;
                    *at += 1;
                    if strokes.entry_matches(e, &self.pattern, StrokeKeys::WILDCARD, false) {
                        return Some(e);
                    }
                }
                None
            }
        }
    }
}

impl Iterator for Chars<'_, '_, '_> {
    type Item = Vec<u16>;

    fn next(&mut self) -> Option<Vec<u16>> {
        let strokes = self.index.strokes;
        while self.ready.is_empty() {
            let Some(e) = self.next_entry() else {
                if self.drained {
                    return None;
                }
                self.drained = true;
                self.ready.extend(self.held.drain(..).map(|(c, _)| c));
                continue;
            };
            let c = strokes.table.text_char(e, 0);
            if !self.seen.insert(c) {
                continue;
            }
            let text = [c];
            if self.index.held_back(&text, &self.pattern) {
                self.held.push_back((c, strokes.score_of(&text) - ALT_PENALTY));
            } else {
                if !self.held.is_empty() {
                    let score = strokes.score_of(&text);
                    while self.held.front().is_some_and(|h| h.1 >= score) {
                        self.ready.push_back(self.held.pop_front().unwrap().0);
                    }
                }
                self.ready.push_back(c);
            }
        }
        self.ready.pop_front().map(|c| vec![c])
    }
}

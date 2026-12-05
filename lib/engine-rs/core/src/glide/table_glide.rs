// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{GlideLayout, GlidePath, Weights};
use crate::english::run_end;
use crate::learn::imported::java_double_cmp;
use crate::session::GlideReading;
use crate::table::TableDictionary;
use crate::text::Text;
use std::rc::Rc;

/// `TableGlide.MAX_KEYS`: 五笔's four, 仓颉's five, longer for some phrases.
pub const MAX_KEYS: usize = 8;

/// What a table glide asks of the table's language and the user (`TableGlide`'s `score`, `version`, `learned`,
/// `blocked`); [blocked] is asked with the code, as a table blocks under a code.
pub trait TableGlideUser {
    fn score(&self, text: &[u16]) -> f32;
    fn version(&self) -> Option<Vec<i64>> {
        None
    }
    fn learned(&self, _text: &[u16]) -> bool {
        false
    }
    fn blocked(&self, _code: &[u16], _text: &[u16]) -> bool {
        false
    }
}

/// Table glide typing (`TableGlide`, 五笔 etc.): a code per glide, walking the table's entries in code order as a
/// trie. An uncounted entry whose likeliest split has a counted word keeps its score until the version changes.
pub struct TableGlide<'t> {
    dictionary: Rc<TableDictionary<'t>>,
    weights: Weights,
    // each entry's score as first asked, kept till the version changes; built at the first glide. Counted ones are
    // rescored each glide
    scores: Option<Vec<f32>>,
    counted: Vec<bool>,
    scored_for: Option<Vec<i64>>,
    /// `lastSteps`.
    pub last_steps: u32,
}

impl<'t> TableGlide<'t> {
    pub fn new(dictionary: Rc<TableDictionary<'t>>, weights: Weights) -> Self {
        TableGlide { dictionary, weights, scores: None, counted: Vec::new(), scored_for: None, last_steps: 0 }
    }

    /// `decode`.
    pub fn decode(
        &mut self,
        path: &[f32],
        layout: &GlideLayout,
        limit: usize,
        user: &dyn TableGlideUser,
    ) -> Vec<GlideReading> {
        let size = self.dictionary.size();
        if limit == 0 || size == 0 {
            return Vec::new();
        }
        let mut glide = GlidePath::new(path, layout, self.weights, MAX_KEYS);
        if glide.points == 0 {
            return Vec::new();
        }
        let now = user.version();
        match self.scores.as_mut() {
            None => {
                self.scores = Some(vec![f32::NAN; size]);
                self.counted = vec![false; size];
            }
            Some(known) if now != self.scored_for => known.fill(f32::NAN),
            Some(_) => {}
        }
        self.scored_for = now;
        // held apart from [self], which the search changes
        let dictionary = self.dictionary.clone();
        let mut search = Search { t: self, d: &dictionary, user, glide: &mut glide, found: Vec::new() };
        search.visit(0, 0, size);
        let mut found = search.found;
        self.last_steps = glide.steps;
        found.sort_by(|a, b| java_double_cmp(b.score as f64, a.score as f64));
        found.truncate(limit);
        found
    }
}

/// `TableGlide.Search`.
struct Search<'s, 't, 'l> {
    t: &'s mut TableGlide<'t>,
    d: &'s TableDictionary<'t>,
    user: &'s dyn TableGlideUser,
    glide: &'s mut GlidePath<'l>,
    found: Vec<GlideReading>,
}

impl Search<'_, '_, '_> {
    fn visit(&mut self, depth: usize, from: usize, to: usize) {
        let d = self.d;
        let mut pos = from;
        while pos < to && d.code_length(pos) == depth {
            pos += 1;
        }
        if depth > 0
            && pos > from
            && let Some(cost) = self.glide.cost(depth)
        {
            self.keep(from, pos, cost);
        }
        if depth >= MAX_KEYS {
            return;
        }
        while pos < to {
            let c = d.code_key(pos, depth);
            let end = run_end(pos, to, c, |i| d.code_key(i, depth));
            if self.glide.step(depth, c) {
                self.visit(depth + 1, pos, end);
            }
            pos = end;
        }
    }

    fn keep(&mut self, from: usize, to: usize, cost: f32) {
        let mut best = from;
        let mut best_score = f32::NEG_INFINITY;
        for i in from..to {
            let s = self.scored(i);
            if s > best_score {
                best_score = s;
                best = i;
            }
        }
        if best_score == f32::NEG_INFINITY {
            return;
        }
        let d = self.d;
        let reading =
            GlideReading { keys: d.code(best), word: d.text(best), score: best_score - cost, pinyin: Text::new() };
        self.found.push(reading);
    }

    fn scored(&mut self, i: usize) -> f32 {
        let d = self.d;
        let scores = self.t.scores.as_mut().expect("scores");
        let s = scores[i];
        if s.is_nan() {
            let text = d.text(i);
            let is_blocked = self.user.blocked(&d.code(i), &text);
            self.t.counted[i] = !is_blocked && self.user.learned(&text);
            let s = if is_blocked { f32::NEG_INFINITY } else { self.user.score(&text) };
            self.t.scores.as_mut().expect("scores")[i] = s;
            return s;
        }
        if self.t.counted[i] { self.user.score(&d.text(i)) } else { s }
    }
}

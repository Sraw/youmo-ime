// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::data::EnglishData;
use super::decoder::{EnglishScorer, MAX_KEYS, run_end};
use super::kotlin_insertion;
use crate::glide::{GlideLayout, GlidePath, Weights};

/// `GlideDecoder.Suggestion`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlideSuggestion {
    pub word: i32,
    pub lm: f32,
    pub cost: f32,
}

impl GlideSuggestion {
    #[inline]
    pub fn score(&self) -> f32 {
        self.lm - self.cost
    }
}

/// Glide typing for English (`GlideDecoder`): the decoder's key trie, each key held to the path by [GlidePath].
pub struct GlideDecoder<'d, 'a, S> {
    data: &'d EnglishData<'a>,
    score: S,
    weights: Weights,
    /// The last decode's steps along the path.
    pub last_steps: u32,
}

impl<'d, 'a, S: EnglishScorer> GlideDecoder<'d, 'a, S> {
    pub fn new(data: &'d EnglishData<'a>, score: S, weights: Weights) -> Self {
        GlideDecoder { data, score, weights, last_steps: 0 }
    }

    /// The [limit] best words for [path] (x, y pairs) over [layout] after [context].
    pub fn decode(&mut self, path: &[f32], layout: &GlideLayout, context: i64, limit: usize) -> Vec<GlideSuggestion> {
        if limit == 0 {
            return Vec::new();
        }
        let mut glide = GlidePath::new(path, layout, self.weights, MAX_KEYS);
        if glide.points == 0 {
            return Vec::new();
        }
        let mut best = Vec::new();
        self.visit(&mut glide, context, limit, &mut best, 0, 0, self.data.keyed());
        self.last_steps = glide.steps;
        best
    }

    fn visit(
        &self,
        glide: &mut GlidePath,
        context: i64,
        limit: usize,
        best: &mut Vec<GlideSuggestion>,
        depth: usize,
        from: usize,
        to: usize,
    ) {
        let data = self.data;
        let mut pos = from;
        while pos < to && data.key_length(pos) == depth {
            if depth > 0 {
                if let Some(cost) = glide.cost(depth) {
                    self.keep(best, limit, context, data.keyed_word(pos), cost);
                }
            }
            pos += 1;
        }
        if depth >= MAX_KEYS {
            return;
        }
        while pos < to {
            let c = data.key_char(pos, depth);
            let end = run_end(pos, to, c, |i| data.key_char(i, depth));
            if glide.step(depth, c) {
                self.visit(glide, context, limit, best, depth + 1, pos, end);
            }
            pos = end;
        }
    }

    // the [limit] best so far: a scribbled path fits thousands of prefixes
    fn keep(&self, best: &mut Vec<GlideSuggestion>, limit: usize, context: i64, word: i32, cost: f32) {
        let s = GlideSuggestion { word, lm: self.score.score(context, word), cost };
        if best.len() == limit && !outranks(&s, &best[best.len() - 1]) {
            return;
        }
        let at = kotlin_insertion(best.len(), |i| if outranks(&s, &best[i]) { 1 } else { -1 });
        best.insert(at, s);
        if best.len() > limit {
            best.pop();
        }
    }
}

fn outranks(s: &GlideSuggestion, b: &GlideSuggestion) -> bool {
    s.score() > b.score() || s.score() == b.score() && s.word < b.word
}

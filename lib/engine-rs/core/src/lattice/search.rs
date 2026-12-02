// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::WordScorer;
use super::arcs::{Lattice, SHORT, START_ONLY};
use super::decoder::{Candidate, DecoderParts};
use crate::data::{NO_WORD, Trigrams};
use crate::pinyin::SyllableGraph;
use std::collections::HashSet;

/// Appends a word of a sentence, read from one position to another, to its text.
pub(super) type SentenceText<'t> = dyn Fn(&SyllableGraph, i32, usize, usize, &mut Vec<u16>) + 't;

/// The decoder's search over a lattice (`BeamSearch`): per position up to `beam` word sequences, best first, each
/// its last word and a link to its predecessor's slot, fixed once its position is searched.
pub(super) struct BeamSearch {
    beam: usize,
    beam_size: Vec<usize>,
    state_score: Vec<f32>,
    state_word: Vec<i32>,
    state_prev: Vec<i32>,
    // -1 for the empty sequence at the start
    state_back: Vec<i32>,
    // each state's scorer context and trigrams, made once per beam: a kept beam's are kept with it
    contexts: Vec<i64>,
    runs: Vec<Trigrams>,
    looked: Vec<bool>,
    pub scored: usize,
}

/// Arc [a]'s scorer: no user counts over a short syllable, or (MULTI) when reading all the input alone.
pub(super) fn scoring<'d>(p: &DecoderParts<'d>, arcs: &Lattice, a: usize, whole_input: bool) -> &'d dyn WordScorer {
    if arcs.flags[a] & SHORT != 0 {
        p.uncounted.unwrap_or(p.scorer)
    } else if whole_input {
        p.whole.unwrap_or(p.scorer)
    } else {
        p.scorer
    }
}

impl BeamSearch {
    pub fn new(beam: usize) -> Self {
        BeamSearch {
            beam,
            beam_size: Vec::new(),
            state_score: Vec::new(),
            state_word: Vec::new(),
            state_prev: Vec::new(),
            state_back: Vec::new(),
            contexts: Vec::new(),
            runs: Vec::new(),
            looked: Vec::new(),
            scored: 0,
        }
    }

    pub fn clear_work(&mut self) {
        self.scored = 0;
    }

    /// Searches [arcs] of [graph] after [prev2], [prev]. [last] is the end of the last search, of [last_arcs] in
    /// the same context, or None: the beams before the first position it may differ at are kept.
    #[allow(clippy::too_many_arguments)]
    pub fn search(
        &mut self,
        p: &DecoderParts,
        arcs: &Lattice,
        last_arcs: &Lattice,
        graph: &SyllableGraph,
        prev2: i32,
        prev: i32,
        last: Option<usize>,
    ) {
        let n = graph.end();
        let need = (n + 1) * self.beam;
        if self.beam_size.len() < n + 1 {
            self.beam_size.resize(n + 1, 0);
            self.looked.resize(n + 1, false);
        }
        if self.state_score.len() < need {
            self.state_score.resize(need, 0.0);
            self.state_word.resize(need, 0);
            self.state_prev.resize(need, 0);
            self.state_back.resize(need, 0);
            self.contexts.resize(need, 0);
            self.runs.resize(need, Trigrams(0, 0));
        }
        let from = match last {
            Some(last) => arcs.same_until(last_arcs, graph.start, last.min(n)).max(graph.start),
            None => graph.start,
        };
        self.beam_size[from..=n].fill(0);
        self.looked[from..=n].fill(false);
        if from == graph.start {
            self.insert(graph.start, 0.0, prev, prev2, -1);
        }
        self.scored = 0;
        for at in graph.start..n {
            if self.beam_size[at] > 0 {
                self.extend(p, arcs, at, from, if at == graph.start { n } else { usize::MAX });
            }
        }
    }

    /// Extends sequences ending at [at] by arcs from there ending at [from] or later; one ending at [whole_end]
    /// reads all the input.
    fn extend(&mut self, p: &DecoderParts, arcs: &Lattice, at: usize, from: usize, whole_end: usize) {
        let beam = self.beam;
        let first = at * beam;
        let size = self.beam_size[at];
        let mut asked = 0;
        for a in arcs.first_ending_at(at, from)..arcs.start[at + 1] as usize {
            let to = arcs.to[a] as usize;
            if arcs.flags[a] & START_ONLY != 0 {
                continue;
            }
            if !self.looked[at] {
                for s in first..first + size {
                    self.contexts[s] = p.scorer.context(self.state_prev[s], self.state_word[s]);
                    self.runs[s] = p.scorer.trigrams(self.contexts[s]);
                }
                self.looked[at] = true;
            }
            let (word, scored, cost) = (arcs.word[a], arcs.scored[a], arcs.cost[a]);
            let scorer = scoring(p, arcs, a, to == whole_end);
            for s in first..first + size {
                let base = self.state_score[s] + cost;
                // scores only fall from here, and the states come best first
                if self.beam_size[to] == beam && base <= self.state_score[to * beam + beam - 1] {
                    break;
                }
                let lm = if word == NO_WORD { 0.0 } else { scorer.score_after(self.contexts[s], self.runs[s], scored) };
                let sw = self.state_word[s];
                self.insert(to, base + lm, word, sw, s as i32);
                asked += 1;
            }
        }
        self.scored += asked;
    }

    /// Unless the beam is full of better ones.
    #[inline]
    fn insert(&mut self, at: usize, score: f32, word: i32, prev: i32, back: i32) {
        let beam = self.beam;
        let offset = at * beam;
        let mut size = self.beam_size[at];
        if size == beam && score <= self.state_score[offset + beam - 1] {
            return;
        }
        // the same word from the same state by another reading of the same input: keep the best
        for s in offset..offset + size {
            if self.state_back[s] == back && self.state_word[s] == word {
                if score <= self.state_score[s] {
                    return;
                }
                for t in s..offset + size - 1 {
                    self.mv(t + 1, t);
                }
                size -= 1;
                break;
            }
        }
        let mut s = offset + size.min(beam - 1);
        while s > offset && self.state_score[s - 1] < score {
            self.mv(s - 1, s);
            s -= 1;
        }
        self.state_score[s] = score;
        self.state_word[s] = word;
        self.state_prev[s] = prev;
        self.state_back[s] = back;
        self.beam_size[at] = (size + 1).min(beam);
    }

    #[inline]
    fn mv(&mut self, from: usize, to: usize) {
        self.state_score[to] = self.state_score[from];
        self.state_word[to] = self.state_word[from];
        self.state_prev[to] = self.state_prev[from];
        self.state_back[to] = self.state_back[from];
    }

    /// Up to [limit] sequences reading all of [graph], best first, each text once; [text] appends a word from one
    /// position to another.
    pub fn sentences(&self, graph: &SyllableGraph, limit: usize, text: &SentenceText) -> Vec<Candidate> {
        let beam = self.beam;
        let end = graph.end();
        let mut out = Vec::new();
        let mut seen: HashSet<Vec<u16>> = HashSet::new();
        for last in end * beam..end * beam + self.beam_size[end] {
            if out.len() >= limit {
                break;
            }
            let mut path = Vec::new();
            let mut s = last;
            while self.state_back[s] >= 0 {
                path.push(s);
                s = self.state_back[s] as usize;
            }
            path.reverse();
            let mut chars = Vec::new();
            for &state in &path {
                let from = self.state_back[state] as usize / beam;
                text(graph, self.state_word[state], from, state / beam, &mut chars);
            }
            if seen.contains(&chars) {
                continue;
            }
            out.push(Candidate {
                text: String::from_utf16_lossy(&chars),
                end,
                score: self.state_score[last],
                words: path.iter().map(|&s| self.state_word[s]).collect(),
                ends: path.iter().map(|&s| s / beam).collect(),
            });
            seen.insert(chars);
        }
        out
    }
}

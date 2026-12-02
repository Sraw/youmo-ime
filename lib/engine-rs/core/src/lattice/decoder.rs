// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::arcs::{Arcs, START_ONLY};
use super::penalties::{LOOK_AHEAD, NASAL, RAW, TAP, is_short, of_kind, of_match};
use crate::data::{NO_WORD, PinyinData, Trigrams, WordScorer};
use crate::pinyin::{Kind, SyllableGraph, syllables};
use std::collections::HashSet;

/// `PinyinDecoder.DEFAULT_BEAM`: states kept per position.
pub const BEAM: usize = 16;
/// Words per reading past the input's start.
pub const WORDS_PER_READING: i32 = 16;
pub const DEFAULT_SENTENCES: usize = 5;
pub const DEFAULT_WORDS: usize = 64;
// children walked, not searched, up to this many per match
const WALKED_PER_MATCH: usize = 2;
const LOOK_AHEAD_WORDS: i32 = 16;
const EXTENSIONS_PER_READING: i32 = 4;

/// A reading: [text] as the user sees it, read up to [end], with the words it is made of and where each ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub text: String,
    pub end: usize,
    pub score: f32,
    pub words: Vec<i32>,
    pub ends: Vec<usize>,
}

/// [sentences] read the whole input; [words] are every word it may start with, best first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decoding {
    pub sentences: Vec<Candidate>,
    pub words: Vec<Candidate>,
}

/// `PinyinDecoder` for one decode from scratch: `LatticeBuilder`, `BeamSearch` and the first words. One thread
/// at a time, as the engine runs: the model's bigram cache and the look-ahead memo live in here.
pub struct Decoder<'d, 'a> {
    data: &'d PinyinData<'a>,
    scorer: WordScorer<'d, 'a>,
    nasals: [i32; 3],
    // look-ahead extensions per dictionary node, kept across decodes as the Kotlin decoder keeps them
    extensions: Vec<Option<Box<[i32]>>>,
    arcs: Arcs,
    beam_size: Vec<usize>,
    state_score: Vec<f32>,
    state_word: Vec<i32>,
    state_prev: Vec<i32>,
    state_back: Vec<i32>,
    contexts: Vec<i64>,
    runs: Vec<Trigrams>,
    looked: Vec<bool>,
    first_scores: Vec<f32>,
}

/// Bits that order as the floats do (`floatToIntBits`, NaN made canonical).
fn sortable(value: f32) -> i32 {
    let bits = if value.is_nan() { 0x7fc0_0000 } else { value.to_bits() as i32 };
    if bits < 0 { bits ^ i32::MAX } else { bits }
}

impl<'d, 'a> Decoder<'d, 'a> {
    pub fn new(data: &'d PinyinData<'a>) -> Self {
        let s = syllables();
        Decoder {
            data,
            scorer: WordScorer(&data.model),
            nasals: [s.id("m"), s.id("n"), s.id("ng")],
            extensions: vec![None; data.dictionary.node_count()],
            arcs: Arcs::default(),
            beam_size: Vec::new(),
            state_score: Vec::new(),
            state_word: Vec::new(),
            state_prev: Vec::new(),
            state_back: Vec::new(),
            contexts: Vec::new(),
            runs: Vec::new(),
            looked: Vec::new(),
            first_scores: Vec::new(),
        }
    }

    /// The best [DEFAULT_SENTENCES] sentences and [DEFAULT_WORDS] first words after the words [prev2], [prev].
    pub fn decode(&mut self, graph: &SyllableGraph, prev2: i32, prev: i32) -> Decoding {
        self.decode_with(graph, prev2, prev, DEFAULT_SENTENCES, DEFAULT_WORDS)
    }

    pub fn decode_with(
        &mut self,
        graph: &SyllableGraph,
        prev2: i32,
        prev: i32,
        sentences: usize,
        words: usize,
    ) -> Decoding {
        if graph.start == graph.end() {
            return Decoding::default();
        }
        self.build(graph);
        self.search(graph, prev2, prev);
        Decoding { sentences: self.sentences(graph, sentences), words: self.first_words(graph, prev2, prev, words) }
    }

    // LatticeBuilder

    fn build(&mut self, graph: &SyllableGraph) {
        let n = graph.end();
        self.arcs.clear(n);
        for at in 0..=n {
            self.arcs.start[at] = self.arcs.size() as u32;
            if graph.edges(at).is_empty() {
                continue;
            }
            let limit = if at == graph.start { i32::MAX } else { WORDS_PER_READING };
            self.collect(graph, at, 0, 0.0, false, limit);
            self.finish(graph, at);
        }
        self.arcs.start[n + 1] = self.arcs.size() as u32;
    }

    /// Where no word starts, what is typed goes on as it is, so every path reaches the end.
    fn finish(&mut self, graph: &SyllableGraph, at: usize) {
        let from = self.arcs.start[at] as usize;
        if (from..self.arcs.size()).all(|a| self.arcs.flags[a] & START_ONLY != 0) {
            for e in graph.edges(at) {
                self.arcs.add(graph.to(e), NO_WORD, RAW, NO_WORD, false);
            }
        }
        self.arcs.sort_by_end(from, graph.end());
    }

    fn collect(&mut self, graph: &SyllableGraph, at: usize, node: i32, cost: f32, short: bool, limit: i32) {
        for e in graph.edges(at) {
            if graph.kind(e) == Kind::Raw {
                continue;
            }
            self.collect_matches(graph, e, node, cost, short, limit);
        }
    }

    fn collect_matches(&mut self, graph: &SyllableGraph, e: usize, node: i32, cost: f32, short: bool, limit: i32) {
        let dict = &self.data.dictionary;
        let m = graph.matches(e);
        let count = m.len();
        let children = if node < 0 { 0 } else { dict.child_count(node) as usize };
        let walked = node >= 0 && count > 1 && children <= count * WALKED_PER_MATCH;
        let mut next = if walked { dict.first_child(node) } else { 0 };
        let children_end = next + children as i32;
        for i in 0..count {
            let syllable = m.syllables[i];
            let child = if node < 0 {
                -1
            } else if walked {
                next = dict.child_from(next, children_end, syllable);
                if next < children_end && dict.syllable(next) == syllable { next } else { -1 }
            } else {
                dict.child(node, syllable)
            };
            if child >= 0 {
                self.step(graph, e, i, child, cost, short, limit);
            }
        }
    }

    fn step(&mut self, graph: &SyllableGraph, e: usize, i: usize, child: i32, cost: f32, short: bool, limit: i32) {
        let m = graph.matches(e);
        let (syllable, flags) = (m.syllables[i], m.flags[i]);
        let kind = graph.kind(e);
        let to = graph.to(e);
        let edge_short = short || is_short(kind);
        let nasal = if kind == Kind::Syllable && self.nasals.contains(&syllable) { NASAL } else { 0.0 };
        // the Kotlin sum, the taps (none here) and slips (none) included
        let c = cost + of_kind(kind) + of_match(flags) + nasal + TAP * 0.0f32 + 0.0f32;
        let dict = &self.data.dictionary;
        let words = dict.word_count(child).min(limit);
        self.add_words(to, child, words, c, edge_short);
        let more = dict.child_count(child) > 0;
        if to == graph.end() {
            self.look_ahead(kind, to, child, c, words, edge_short);
        }
        if to < graph.end() && more {
            self.collect(graph, to, child, c, edge_short, limit);
        }
    }

    #[inline]
    fn add_words(&mut self, to: usize, node: i32, words: i32, cost: f32, short: bool) {
        let dict = &self.data.dictionary;
        let first = dict.words_of(node);
        for at in first..first + words {
            let word = dict.word_at(at);
            // the coarse list's cost and the tone's, both 0 here, as the Kotlin sum adds them
            self.arcs.add(to, word, cost + dict.weight_at(at) + 0.0f32 + 0.0f32, word, short);
        }
    }

    /// At the end of a syllable still being typed, a word is scored as the likeliest longer word it starts.
    fn look_ahead(&mut self, kind: Kind, to: usize, node: i32, cost: f32, words: i32, short: bool) {
        let dict = &self.data.dictionary;
        if kind != Kind::Initial && kind != Kind::Partial || dict.child_count(node) == 0 {
            return;
        }
        let longer = match self.extensions[node as usize].take() {
            Some(e) => e,
            None => self.extensions_of(node),
        };
        for w in 0..(words as usize).min(longer.len()) {
            if longer[w] != NO_WORD {
                let word = dict.word(node, w as i32);
                self.arcs.add(to, word, cost + dict.weight(node, w as i32) + LOOK_AHEAD + 0.0f32, longer[w], short);
            }
        }
        self.extensions[node as usize] = Some(longer);
    }

    fn extensions_of(&self, node: i32) -> Box<[i32]> {
        let dict = &self.data.dictionary;
        let vocab = &self.data.vocabulary;
        let n = dict.word_count(node).min(LOOK_AHEAD_WORDS) as usize;
        let mut out = vec![NO_WORD; n];
        let context = self.scorer.context(NO_WORD, NO_WORD);
        let trigrams = self.scorer.trigrams(context);
        let prefixes: Vec<Vec<u16>> = (0..n).map(|i| vocab.utf16(dict.word(node, i as i32) as usize)).collect();
        let mut best: Vec<f32> =
            (0..n).map(|i| self.scorer.score_after(context, trigrams, dict.word(node, i as i32))).collect();
        let first = dict.first_child(node);
        for next in first..first + dict.child_count(node) {
            for i in 0..dict.word_count(next).min(EXTENSIONS_PER_READING) {
                let word = dict.word(next, i);
                let score = self.scorer.score_after(context, trigrams, word);
                for w in 0..n {
                    if score > best[w] && vocab.starts_with(word as usize, &prefixes[w]) {
                        best[w] = score;
                        out[w] = word;
                    }
                }
            }
        }
        out.into_boxed_slice()
    }

    // BeamSearch

    fn search(&mut self, graph: &SyllableGraph, prev2: i32, prev: i32) {
        let n = graph.end();
        let need = (n + 1) * BEAM;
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
        let from = graph.start;
        self.beam_size[from..=n].fill(0);
        self.looked[from..=n].fill(false);
        self.insert(from, 0.0, prev, prev2, -1);
        for at in from..n {
            if self.beam_size[at] > 0 {
                self.extend(at, from);
            }
        }
    }

    fn extend(&mut self, at: usize, from: usize) {
        let first = at * BEAM;
        let size = self.beam_size[at];
        let arcs_from = self.arcs.first_ending_at(at, from);
        let arcs_until = self.arcs.start[at + 1] as usize;
        for a in arcs_from..arcs_until {
            if self.arcs.flags[a] & START_ONLY != 0 {
                continue;
            }
            // the states' contexts once per position, and only where an arc goes on from it
            if !self.looked[at] {
                for s in first..first + size {
                    self.contexts[s] = self.scorer.context(self.state_prev[s], self.state_word[s]);
                    self.runs[s] = self.scorer.trigrams(self.contexts[s]);
                }
                self.looked[at] = true;
            }
            let to = self.arcs.to[a] as usize;
            let (word, scored, cost) = (self.arcs.word[a], self.arcs.scored[a], self.arcs.cost[a]);
            for s in first..first + size {
                let base = self.state_score[s] + cost;
                // states are best first: none after this one gets in either
                if self.beam_size[to] == BEAM && base <= self.state_score[to * BEAM + BEAM - 1] {
                    break;
                }
                let lm =
                    if word == NO_WORD { 0.0 } else { self.scorer.score_after(self.contexts[s], self.runs[s], scored) };
                let sw = self.state_word[s];
                self.insert(to, base + lm, word, sw, s as i32);
            }
        }
    }

    #[inline]
    fn insert(&mut self, at: usize, score: f32, word: i32, prev: i32, back: i32) {
        let offset = at * BEAM;
        let mut size = self.beam_size[at];
        if size == BEAM && score <= self.state_score[offset + BEAM - 1] {
            return;
        }
        // one state per (back, word): the same word from the same state by another reading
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
        let mut s = offset + size.min(BEAM - 1);
        while s > offset && self.state_score[s - 1] < score {
            self.mv(s - 1, s);
            s -= 1;
        }
        self.state_score[s] = score;
        self.state_word[s] = word;
        self.state_prev[s] = prev;
        self.state_back[s] = back;
        self.beam_size[at] = (size + 1).min(BEAM);
    }

    #[inline]
    fn mv(&mut self, from: usize, to: usize) {
        self.state_score[to] = self.state_score[from];
        self.state_word[to] = self.state_word[from];
        self.state_prev[to] = self.state_prev[from];
        self.state_back[to] = self.state_back[from];
    }

    fn push_text(&self, graph: &SyllableGraph, word: i32, from: usize, to: usize, out: &mut Vec<u16>) {
        if word == NO_WORD {
            out.extend_from_slice(graph.text(from, to));
        } else {
            self.data.vocabulary.push_utf16(word as usize, out);
        }
    }

    /// `BeamSearch.sentences`: the end's states best first, each text once.
    fn sentences(&self, graph: &SyllableGraph, limit: usize) -> Vec<Candidate> {
        let end = graph.end();
        let mut out = Vec::new();
        let mut seen: HashSet<Vec<u16>> = HashSet::new();
        for last in end * BEAM..end * BEAM + self.beam_size[end] {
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
            let mut text = Vec::new();
            for &state in &path {
                self.push_text(
                    graph,
                    self.state_word[state],
                    self.state_back[state] as usize / BEAM,
                    state / BEAM,
                    &mut text,
                );
            }
            let words = path.iter().map(|&s| self.state_word[s]).collect();
            let ends = path.iter().map(|&s| s / BEAM).collect();
            if !seen.contains(&text) {
                out.push(Candidate {
                    text: String::from_utf16_lossy(&text),
                    end,
                    score: self.state_score[last],
                    words,
                    ends,
                });
                seen.insert(text);
            }
        }
        out
    }

    /// `PinyinDecoder.firstWords` and `rankedWords` from scratch: words reading the whole input first, then the
    /// rest, each by score; a word once.
    fn first_words(&mut self, graph: &SyllableGraph, prev2: i32, prev: i32, limit: usize) -> Vec<Candidate> {
        let from = self.arcs.start[graph.start] as usize;
        let until = self.arcs.start[graph.start + 1] as usize;
        let context = self.scorer.context(prev2, prev);
        let trigrams = self.scorer.trigrams(context);
        if self.first_scores.len() < until - from {
            self.first_scores.resize(until - from, 0.0);
        }
        // score then arc in one sortable value: best first, ties in arc order
        let mut order: Vec<i64> = Vec::with_capacity(until - from);
        for (i, a) in (from..until).enumerate() {
            let word = self.arcs.word[a];
            let score = if word == NO_WORD {
                f32::NEG_INFINITY
            } else {
                self.arcs.cost[a] + self.scorer.score_after(context, trigrams, self.arcs.scored[a])
            };
            self.first_scores[i] = score;
            order.push(((sortable(-score) as i64) << 32) | a as i64);
        }
        order.sort_unstable();
        let end = graph.end() as u32;
        let arc = |k: &i64| *k as i32 as usize;
        let whole = order.iter().filter(|k| self.arcs.to[arc(k)] == end);
        let part = order.iter().filter(|k| self.arcs.to[arc(k)] != end);
        let mut out = Vec::new();
        let mut seen: HashSet<i32> = HashSet::new();
        for k in whole.chain(part) {
            if out.len() >= limit {
                break;
            }
            let a = arc(k);
            let word = self.arcs.word[a];
            if word != NO_WORD && seen.insert(word) {
                let to = self.arcs.to[a] as usize;
                out.push(Candidate {
                    text: self.data.vocabulary.word(word as usize),
                    end: to,
                    score: self.first_scores[a - from],
                    words: vec![word],
                    ends: vec![to],
                });
            }
        }
        out
    }
}

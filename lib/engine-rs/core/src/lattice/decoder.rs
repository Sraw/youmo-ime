// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::arcs::{ALONE, Lattice, SLIPPED};
use super::builder::{ExtensionsSource, LatticeBuilder};
use super::search::{BeamSearch, scoring};
use super::{CoarseWords, Penalties, UserWords, WordScorer};
use crate::data::{NO_WORD, PinyinDictionary, Vocabulary};
use crate::pinyin::SyllableGraph;
use std::collections::{HashMap, HashSet};

/// `PinyinDecoder.DEFAULT_BEAM`: states kept per position.
pub const DEFAULT_BEAM: usize = 16;
/// Words per reading past the input's start.
pub const DEFAULT_WORDS_PER_READING: i32 = 16;
pub const DEFAULT_SENTENCES: usize = 5;
pub const DEFAULT_WORDS: usize = 64;
// user-typed lone-key words kept past the words asked for (rankedWords)
const TYPED_SLOTS: usize = 8;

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

/// Deterministic work counts of the last decode (`PinyinDecoder.Work`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    pub arcs: usize,
    pub steps: usize,
    pub scored: usize,
    pub first_scored: usize,
}

/// Text kept as typed, as it shows.
pub type AsTyped<'d> = &'d dyn Fn(&[u16]) -> Vec<u16>;
/// Whether a character (code point) read as a syllable may have a tone (1-5).
pub type ToneAllows<'d> = &'d dyn Fn(u32, i32, i32) -> bool;

/// What a decoder reads and how (`PinyinDecoder`'s parameters). Any change to the scores or to the user's words
/// needs a [Decoder::reset].
#[derive(Clone, Copy)]
pub struct DecoderParts<'d> {
    pub dictionary: &'d PinyinDictionary<'d>,
    pub vocabulary: &'d Vocabulary<'d>,
    pub scorer: &'d dyn WordScorer,
    pub penalties: Penalties,
    pub beam: usize,
    /// Per reading past the first word, most probable first; the first word gets them all.
    pub words_per_reading: i32,
    pub user: Option<&'d dyn UserWords>,
    /// Whether words reading all the input go first; else all by score (not on the nine keys).
    pub whole_first: bool,
    /// Dictionary words ranked [CoarseWords::PENALTY] lower.
    pub coarse: Option<&'d CoarseWords>,
    /// How text kept as typed shows: on the nine keys, `T9Segmenter.asTyped`.
    pub as_typed: Option<AsTyped<'d>>,
    /// Scores for a word reading the whole input alone, if not [scorer]'s.
    pub whole: Option<&'d dyn WordScorer>,
    /// Scores for a word over a syllable typed short, if not [scorer]'s.
    pub uncounted: Option<&'d dyn WordScorer>,
    /// Whether a character read as a syllable may have tone 1-5: (code point, syllable, tone).
    pub tone_allows: Option<ToneAllows<'d>>,
    /// Whether a word over the last key may end in a character, none but those read there; None: any may.
    pub last_fits: Option<&'d dyn Fn(u32) -> bool>,
    /// False: over keys alone each match is looked up as everywhere else (tests only).
    pub walks_typed: bool,
    /// Look-ahead shared with other decoders; None: the decoder's own.
    pub extensions: Option<&'d dyn ExtensionsSource>,
}

impl<'d> DecoderParts<'d> {
    pub fn new(
        dictionary: &'d PinyinDictionary<'d>,
        vocabulary: &'d Vocabulary<'d>,
        scorer: &'d dyn WordScorer,
    ) -> Self {
        DecoderParts {
            dictionary,
            vocabulary,
            scorer,
            penalties: Penalties::default(),
            beam: DEFAULT_BEAM,
            words_per_reading: DEFAULT_WORDS_PER_READING,
            user: None,
            whole_first: true,
            coarse: None,
            as_typed: None,
            whole: None,
            uncounted: None,
            tone_allows: None,
            last_fits: None,
            walks_typed: true,
            extensions: None,
        }
    }
}

/// Bits that order as the floats do (`floatToIntBits`, NaN made canonical).
fn sortable(value: f32) -> i32 {
    let bits = if value.is_nan() { 0x7fc0_0000 } else { value.to_bits() as i32 };
    if bits < 0 { bits ^ i32::MAX } else { bits }
}

/// A [Decoder]'s buffers and its last decode, without the parts it read them with.
pub struct DecoderState {
    lattice: LatticeBuilder,
    search: BeamSearch,
    last_end: Option<usize>,
    last_start: usize,
    last_prev2: i32,
    last_prev: i32,
    first_anew: usize,
    seen: HashSet<i32>,
    first_scores: Vec<f32>,
    first_scored: usize,
    first_ranked: Vec<i64>,
    ranked_graph: Option<u64>,
}

/// Reads a syllable graph as Chinese (`PinyinDecoder`): every dictionary word along every path is a lattice arc; a
/// beam search keeps the best word sequences ending at each position. Each decode builds on the last: beams before
/// the first position a changed arc ends at are kept. Reuses its buffers: one thread at a time.
pub struct Decoder<'d> {
    p: DecoderParts<'d>,
    lattice: LatticeBuilder,
    search: BeamSearch,
    // the beams came from these arcs, or from nothing
    last_end: Option<usize>,
    last_start: usize,
    last_prev2: i32,
    last_prev: i32,
    first_anew: usize,
    seen: HashSet<i32>,
    // firstWords' scores for the arcs from the start, for the next decode to keep shared arcs'
    first_scores: Vec<f32>,
    first_scored: usize,
    // those arcs as first_words ranked them, of the graph with id ranked_graph
    first_ranked: Vec<i64>,
    ranked_graph: Option<u64>,
}

impl<'d> Decoder<'d> {
    pub fn new(p: DecoderParts<'d>) -> Self {
        assert!(p.beam >= 1 && p.words_per_reading >= 1, "beam {}, words per reading {}", p.beam, p.words_per_reading);
        Decoder {
            lattice: LatticeBuilder::new(),
            search: BeamSearch::new(p.beam),
            p,
            last_end: None,
            last_start: 0,
            last_prev2: NO_WORD,
            last_prev: NO_WORD,
            first_anew: 0,
            seen: HashSet::new(),
            first_scores: Vec::new(),
            first_scored: 0,
            first_ranked: Vec::new(),
            ranked_graph: None,
        }
    }

    /// The decoder's state apart from its parts, to be taken up again over parts made anew
    /// ([with_state](Self::with_state)): a session's user model changes hands between calls.
    pub fn into_state(self) -> DecoderState {
        DecoderState {
            lattice: self.lattice,
            search: self.search,
            last_end: self.last_end,
            last_start: self.last_start,
            last_prev2: self.last_prev2,
            last_prev: self.last_prev,
            first_anew: self.first_anew,
            seen: self.seen,
            first_scores: self.first_scores,
            first_scored: self.first_scored,
            first_ranked: self.first_ranked,
            ranked_graph: self.ranked_graph,
        }
    }

    /// A decoder over [p] going on from [state], as if it had been over [p] all along.
    pub fn with_state(p: DecoderParts<'d>, state: DecoderState) -> Self {
        Decoder {
            p,
            lattice: state.lattice,
            search: state.search,
            last_end: state.last_end,
            last_start: state.last_start,
            last_prev2: state.last_prev2,
            last_prev: state.last_prev,
            first_anew: state.first_anew,
            seen: state.seen,
            first_scores: state.first_scores,
            first_scored: state.first_scored,
            first_ranked: state.first_ranked,
            ranked_graph: state.ranked_graph,
        }
    }

    pub fn parts(&self) -> &DecoderParts<'d> {
        &self.p
    }

    /// Positions the last decode collected from anew, and continued from the last decode's steps.
    pub fn collected(&self) -> (usize, usize) {
        (self.lattice.collected_anew, self.lattice.collected_on)
    }

    pub fn work(&self) -> Work {
        Work {
            arcs: self.lattice.arcs.size(),
            steps: self.lattice.steps,
            scored: self.search.scored,
            first_scored: self.first_anew,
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
            self.reset();
            self.lattice.clear_work();
            self.search.clear_work();
            self.first_anew = 0;
            return Decoding::default();
        }
        // the last decode is built on only in the same context
        let same = graph.start == self.last_start && prev2 == self.last_prev2 && prev == self.last_prev;
        let last = if same { self.last_end } else { None };
        let first_kept = if last.is_some() { self.first_scored } else { 0 };
        self.last_end = None;
        self.first_scored = 0;
        self.ranked_graph = None;
        let p = self.p;
        self.lattice.build(&p, graph);
        self.search.search(&p, &self.lattice.arcs, &self.lattice.last_arcs, graph, prev2, prev, last);
        self.last_end = Some(graph.end());
        self.last_start = graph.start;
        self.last_prev2 = prev2;
        self.last_prev = prev;
        let sentences = self.sentences(graph, sentences);
        let words = self.first_words(graph, prev2, prev, words, first_kept, last);
        Decoding { sentences, words }
    }

    /// Forgets the last decode so the next starts from scratch: needed when the scores or the user's words change.
    pub fn reset(&mut self) {
        self.last_end = None;
        self.lattice.reset();
    }

    fn decoded(&self, graph: &SyllableGraph) -> bool {
        self.last_end == Some(graph.end()) && self.last_start == graph.start
    }

    /// The first [words] starting words as [decode](Self::decode) gives them: continued from its ranking if the
    /// last decode was of [graph] in this context, else decoded again.
    pub fn words(&mut self, graph: &SyllableGraph, prev2: i32, prev: i32, words: usize) -> Vec<Candidate> {
        let ranked = self.ranked_graph == Some(graph.id())
            && self.last_end == Some(graph.end())
            && prev2 == self.last_prev2
            && prev == self.last_prev;
        if ranked {
            self.ranked_words(graph, words)
        } else {
            self.decode_with(graph, prev2, prev, DEFAULT_SENTENCES, words).words
        }
    }

    // arc [a] is a word ending at [to], not over a slipped key where [holds_slips]
    fn takes(arcs: &Lattice, a: usize, to: usize, holds_slips: bool) -> bool {
        arcs.to[a] as usize == to && arcs.word[a] != NO_WORD && !(holds_slips && arcs.flags[a] & SLIPPED != 0)
    }

    /// The last decode's words from the start of [graph] to [to] that [take] accepts, each once, scored by arc cost
    /// alone. [holds_slips]: none over a slipped key.
    pub fn start_words(
        &mut self,
        graph: &SyllableGraph,
        to: usize,
        take: &dyn Fn(i32) -> bool,
        holds_slips: bool,
    ) -> Vec<Candidate> {
        if !self.decoded(graph) {
            return Vec::new();
        }
        let mut out = Vec::new();
        self.seen.clear();
        let arcs = &self.lattice.arcs;
        for a in arcs.start[graph.start] as usize..arcs.start[graph.start + 1] as usize {
            let word = arcs.word[a];
            if !Self::takes(arcs, a, to, holds_slips) {
                continue;
            }
            if take(word) && self.seen.insert(word) {
                out.push(Candidate {
                    text: self.text(word),
                    end: to,
                    score: arcs.cost[a],
                    words: vec![word],
                    ends: vec![to],
                });
            }
        }
        out
    }

    /// Up to [limit] of the last decode's sentences, each text once.
    pub fn more_sentences(&self, graph: &SyllableGraph, limit: usize) -> Vec<Candidate> {
        if !self.decoded(graph) { Vec::new() } else { self.sentences(graph, limit) }
    }

    /// The last decode's words from [from] to [to], each once. [holds_alone]: none over a key read alone.
    pub fn arcs_between(
        &mut self,
        graph: &SyllableGraph,
        from: usize,
        to: usize,
        holds_slips: bool,
        holds_alone: bool,
    ) -> Vec<Candidate> {
        if !(graph.start..graph.end()).contains(&from) || !self.decoded(graph) {
            return Vec::new();
        }
        let mut out = Vec::new();
        self.seen.clear();
        let arcs = &self.lattice.arcs;
        for a in arcs.start[from] as usize..arcs.start[from + 1] as usize {
            let word = arcs.word[a];
            if !Self::takes(arcs, a, to, holds_slips) || holds_alone && arcs.flags[a] & ALONE != 0 {
                continue;
            }
            if self.seen.insert(word) {
                out.push(Candidate {
                    text: self.text(word),
                    end: to - from,
                    score: arcs.cost[a],
                    words: vec![word],
                    ends: vec![to],
                });
            }
        }
        out
    }

    fn sentences(&self, graph: &SyllableGraph, limit: usize) -> Vec<Candidate> {
        let p = &self.p;
        let text = |graph: &SyllableGraph, word: i32, from: usize, to: usize, out: &mut Vec<u16>| {
            if word == NO_WORD {
                if let Some(chosen) = graph.phrase_over(from, to) {
                    return out.extend_from_slice(chosen);
                }
                match p.as_typed {
                    Some(f) => out.extend(f(graph.text(from, to))),
                    None => out.extend_from_slice(graph.text(from, to)),
                }
            } else {
                push_text(p, word, out);
            }
        };
        self.search.sentences(graph, limit, &text)
    }

    fn text(&self, word: i32) -> String {
        let mut out = Vec::new();
        push_text(&self.p, word, &mut out);
        String::from_utf16_lossy(&out)
    }

    /// Starting words, each once, best first; with whole_first, whole-input ones first. Arcs from the start as in
    /// the last decode, of the [kept] it scored, keep their scores.
    fn first_words(
        &mut self,
        graph: &SyllableGraph,
        prev2: i32,
        prev: i32,
        limit: usize,
        kept: usize,
        last: Option<usize>,
    ) -> Vec<Candidate> {
        let p = self.p;
        let arcs = &self.lattice.arcs;
        let last_arcs = &self.lattice.last_arcs;
        let from = arcs.start[graph.start] as usize;
        let until = arcs.start[graph.start + 1] as usize;
        let context = p.scorer.context(prev2, prev);
        let trigrams = p.scorer.trigrams(context);
        // the arcs from the start are the last decode's and none reads to the end then or now: its scores and
        // order stand
        let last_or_end = last.map_or(0, |l| l.min(graph.end()));
        let untouched = kept == until - from
            && self.first_ranked.len() == kept
            && arcs.copied_at(graph.start)
            && last_arcs.start[graph.start] as usize == from
            && (kept == 0 || (arcs.to[until - 1] as usize) < last_or_end);
        if untouched {
            self.first_scored = kept;
            self.first_anew = 0;
            self.ranked_graph = Some(graph.id());
            return self.ranked_words(graph, limit);
        }
        if self.first_scores.len() < until - from {
            self.first_scores.resize(until - from, 0.0);
        }
        let mut same = 0;
        if kept > 0 {
            let last_from = last_arcs.start[graph.start] as usize;
            // with whole, an arc reading all the input then or now is rescored
            let same_until = if p.whole.is_none() { usize::MAX } else { last_or_end };
            while same < kept.min(until - from)
                && last_arcs.same(last_from + same, arcs, from + same)
                && (arcs.to[from + same] as usize) < same_until
            {
                same += 1;
            }
        }
        // score then arc in one sortable value: best first, ties in arc order
        let mut order: Vec<i64> = Vec::with_capacity(until - from);
        for (i, first_score) in self.first_scores[..until - from].iter_mut().enumerate() {
            let a = from + i;
            let word = arcs.word[a];
            if i >= same {
                *first_score = if word == NO_WORD {
                    f32::NEG_INFINITY
                } else {
                    let scorer = scoring(&p, arcs, a, arcs.to[a] as usize == graph.end());
                    arcs.cost[a] + scorer.score_after(context, trigrams, arcs.scored[a])
                };
            }
            order.push(((sortable(-*first_score) as i64) << 32) | a as i64);
        }
        self.first_scored = until - from;
        self.first_anew = until - from - same;
        order.sort_unstable();
        self.first_ranked = if !p.whole_first {
            order
        } else {
            let end = graph.end() as u32;
            let arc = |k: &&i64| **k as i32 as usize;
            let whole = order.iter().filter(|k| arcs.to[arc(k)] == end);
            let part = order.iter().filter(|k| arcs.to[arc(k)] != end);
            whole.chain(part).copied().collect()
        };
        self.ranked_graph = Some(graph.id());
        self.ranked_words(graph, limit)
    }

    /// The first [limit] words, each once, of the start arcs as first_words ranked them; where the graph reads keys
    /// alone and [limit] reaches [DEFAULT_WORDS], up to [TYPED_SLOTS] of the user's typed whole-input, slip-free
    /// words right after the first [DEFAULT_WORDS].
    fn ranked_words(&mut self, graph: &SyllableGraph, limit: usize) -> Vec<Candidate> {
        let mut seen = std::mem::take(&mut self.seen);
        seen.clear();
        let mut out: Vec<Candidate> = Vec::new();
        let mut next = 0;
        let mut kept = 0;
        self.rank_to(graph.start, limit.min(DEFAULT_WORDS), &mut next, kept, &mut out, &mut seen);
        let arcs = &self.lattice.arcs;
        if graph.has_abbreviations() && limit >= DEFAULT_WORDS {
            // past the ranked words, which rank_to continues: those taken here are seen and skipped there
            let mut at = next;
            while kept < TYPED_SLOTS && at < self.first_ranked.len() {
                let a = self.first_ranked[at] as i32 as usize;
                at += 1;
                let to = arcs.to[a] as usize;
                if self.p.whole_first && to != graph.end() {
                    break;
                }
                let word = arcs.word[a];
                let alone = word != NO_WORD && to == graph.end() && arcs.flags[a] & (ALONE | SLIPPED) == ALONE;
                if alone && self.p.user.is_some_and(|u| u.typed(word)) && seen.insert(word) {
                    out.push(self.ranked(graph.start, a));
                    kept += 1;
                }
            }
        }
        self.rank_to(graph.start, limit, &mut next, kept, &mut out, &mut seen);
        self.seen = seen;
        out
    }

    /// What the keys cost each of the best [n] starting words of the last decode, how likely the word is left out.
    pub fn first_costs(&self, n: usize) -> HashMap<i32, f32> {
        let arcs = &self.lattice.arcs;
        let mut costs = HashMap::with_capacity(n);
        for a in self.first_ranked.iter().map(|&k| k as i32 as usize) {
            if costs.len() >= n {
                break;
            }
            costs.entry(arcs.word[a]).or_insert(arcs.cost[a]);
        }
        costs
    }

    // ranked arcs from [next] on, each word once, till [n] past the [kept] typed ones
    fn rank_to(
        &self,
        start: usize,
        n: usize,
        next: &mut usize,
        kept: usize,
        out: &mut Vec<Candidate>,
        seen: &mut HashSet<i32>,
    ) {
        let arcs = &self.lattice.arcs;
        while out.len() - kept < n && *next < self.first_ranked.len() {
            let a = self.first_ranked[*next] as i32 as usize;
            *next += 1;
            let word = arcs.word[a];
            if word != NO_WORD && seen.insert(word) {
                out.push(self.ranked(start, a));
            }
        }
    }

    // start arc [a] as first_words scored it
    fn ranked(&self, start: usize, a: usize) -> Candidate {
        let arcs = &self.lattice.arcs;
        let (word, to) = (arcs.word[a], arcs.to[a] as usize);
        let score = self.first_scores[a - arcs.start[start] as usize];
        Candidate { text: self.text(word), end: to, score, words: vec![word], ends: vec![to] }
    }
}

fn push_text(p: &DecoderParts, word: i32, out: &mut Vec<u16>) {
    if (word as usize) < p.vocabulary.size() || p.user.is_none() {
        p.vocabulary.push_utf16(word as usize, out);
    } else if let Some(u) = p.user {
        out.extend(u.text(word));
    }
}

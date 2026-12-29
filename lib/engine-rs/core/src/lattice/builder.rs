// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::arcs::{Crossing, Crossings, Lattice, START_ONLY};
use super::coarse::CoarseWords;
use super::decoder::DecoderParts;
use super::path::Path;
use super::penalties::is_short;
use super::{StartWords, UserWords, WordScorer};
use crate::data::NO_WORD;
use crate::pinyin::flags::{ABBREV, SWAP_IN, SWAP_OUT, goes_on};
use crate::pinyin::{Kind, SyllableGraph, SyllableMatches, syllables};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

// children walked, not searched, up to this many per match
pub(crate) const WALKED_PER_MATCH: usize = 2;
// words at a node a longer word is looked for, and taken per longer reading
const LOOK_AHEAD_WORDS: i32 = 16;
const EXTENSIONS_PER_READING: i32 = 4;

fn nasals() -> &'static [i32; 3] {
    static N: OnceLock<[i32; 3]> = OnceLock::new();
    N.get_or_init(|| {
        let s = syllables();
        [s.id("m"), s.id("n"), s.id("ng")]
    })
}

/// Per dictionary node, the longer words its first words look ahead to, none till asked: one pool of them all and,
/// for the nodes asked, where each one's start. A long session asks some thousands of the dictionary's 340,000; all
/// 126,000 that have longer words would be 2 MB and 0.5 of words.
#[derive(Default)]
pub struct Extensions {
    // open addressing, a power of two, at most half full: the node, and 1 + where its words start in [pool], 0 for a
    // free slot; their number is the node's look-ahead words
    slots: Vec<(u32, u32)>,
    asked: usize,
    pool: Vec<i32>,
}

impl Extensions {
    const FIRST_SLOTS: usize = 256;

    // [node]'s slot, or the free one it would take
    #[inline]
    fn slot(&self, node: usize) -> usize {
        let mask = self.slots.len() - 1;
        // high bits of a Fibonacci hash: the nodes asked lie in runs
        let mut i = (((node as u32).wrapping_mul(0x9e37_79b9) as u64 * self.slots.len() as u64) >> 32) as usize;
        while self.slots[i].1 != 0 && self.slots[i].0 != node as u32 {
            i = (i + 1) & mask;
        }
        i
    }

    fn get(&self, node: usize, len: usize) -> Option<&[i32]> {
        if self.slots.is_empty() {
            return None;
        }
        let at = self.slots[self.slot(node)].1 as usize;
        (at > 0).then(|| &self.pool[at - 1..at - 1 + len])
    }

    // [node] not asked before
    fn put(&mut self, node: usize, longer: &[i32]) {
        if 2 * (self.asked + 1) > self.slots.len() {
            let size = (2 * self.slots.len()).max(Self::FIRST_SLOTS);
            for old in std::mem::replace(&mut self.slots, vec![(0, 0); size]) {
                if old.1 != 0 {
                    let i = self.slot(old.0 as usize);
                    self.slots[i] = old;
                }
            }
        }
        let i = self.slot(node);
        self.slots[i] = (node as u32, self.pool.len() as u32 + 1);
        self.asked += 1;
        self.pool.extend_from_slice(longer);
    }

    /// The bytes it holds now, for a test of its size.
    pub fn bytes(&self) -> usize {
        self.slots.capacity() * 8 + self.pool.capacity() * 4
    }
}

/// Where decoders sharing them keep their [Extensions] (`extensions`, Kotlin's `decoderExtensions`): asked at the
/// first look-ahead; a builder without keeps its own.
pub trait ExtensionsSource {
    fn extensions(&self) -> Rc<RefCell<Extensions>>;
}

/// The decoder's lattice (`LatticeBuilder`): every dictionary, user and merged word along every path of a graph
/// as an arc, built on the last graph's where the new one starts the same.
pub(super) struct LatticeBuilder {
    pub arcs: Lattice,
    pub last_arcs: Lattice,
    // look-ahead extensions per dictionary node, kept across decodes and score changes
    extensions: Extensions,
    // the graph [arcs] came from, with how far collecting from a position read edges and how far they went
    built_from: Option<SyllableGraph>,
    reach_read: usize,
    reach_to: usize,
    pub collected_anew: usize,
    pub collected_on: usize,
    pub steps: usize,
    crossings: Crossings,
    cross_from: usize,
    start_from: usize,
    // the graph's
    end: usize,
    path: Path,
    // a word's text for tone_cost and may_end, reused: asked per arc
    tone_text: std::cell::Cell<Vec<u16>>,
}

impl LatticeBuilder {
    pub fn new() -> Self {
        LatticeBuilder {
            arcs: Lattice::default(),
            last_arcs: Lattice::default(),
            extensions: Extensions::default(),
            built_from: None,
            reach_read: 0,
            reach_to: 0,
            collected_anew: 0,
            collected_on: 0,
            steps: 0,
            crossings: Crossings::default(),
            cross_from: usize::MAX,
            start_from: 0,
            end: 0,
            path: Path::default(),
            tone_text: std::cell::Cell::default(),
        }
    }

    /// Builds the next graph from scratch.
    pub fn reset(&mut self) {
        self.built_from = None;
    }

    pub fn clear_work(&mut self) {
        self.steps = 0;
    }

    /// Makes [arcs] those of [graph], the last ones becoming [last_arcs] and kept where [graph] did not change them.
    pub fn build(&mut self, p: &DecoderParts, graph: &SyllableGraph) {
        std::mem::swap(&mut self.arcs, &mut self.last_arcs);
        self.path.clear();
        self.arcs.mark(&self.path);
        let n = graph.end();
        let was = self.built_from.take().filter(|w| w.start == graph.start);
        let mut changed = was.as_ref().map_or(usize::MAX, |w| graph.same_until(w));
        // which words may end there is no part of the graph, and is asked again
        let last_asked = p.last_fits.is_some();
        if let Some(w) = was.as_ref().filter(|_| last_asked) {
            changed = changed.min(n).min(w.end());
        }
        let was_end = last_asked || was.as_ref().is_some_and(|w| changed == w.end());
        let is_end = !last_asked && changed == n;
        self.end = n;
        self.arcs.clear(n);
        self.collected_anew = 0;
        self.collected_on = 0;
        self.steps = 0;
        for at in 0..=n {
            self.arcs.start[at] = self.arcs.size() as u32;
            if !graph.starts_word(at) {
                continue;
            }
            match &was {
                None => self.collect_from(p, graph, at),
                Some(_) if self.last_arcs.read_before(at, changed, was_end, is_end) => {
                    self.arcs.copy_from(&self.last_arcs, at)
                }
                Some(_) if self.last_arcs.goes_on_from(at, changed) => self.collect_on(p, graph, at, changed),
                Some(_) => self.collect_from(p, graph, at),
            }
        }
        self.arcs.start[n + 1] = self.arcs.size() as u32;
        self.built_from = Some(graph.clone());
    }

    fn collect_from(&mut self, p: &DecoderParts, graph: &SyllableGraph, at: usize) {
        self.reach_read = at;
        self.reach_to = at;
        self.collected_anew += 1;
        // steps onto the last key and past it are kept: a following key changes the graph there. Not while a tone
        // is typed: a word's tones are asked of the whole path to it
        self.cross_from = if p.tone_allows.is_none() { graph.end() - 1 } else { usize::MAX };
        self.start_from = 0;
        self.crossings.clear();
        let user_root = p.user.map_or(-1, |u| u.root());
        let merged_root = p.user.and_then(|u| u.merged_words()).map_or(-1, |m| m.root());
        let limit = limit_from(p, graph, at);
        self.collect(p, graph, at, 0, user_root, merged_root, 0.0, false, limit);
        self.finish(p, graph, at);
    }

    fn finish(&mut self, p: &DecoderParts, graph: &SyllableGraph, at: usize) {
        // nothing in the dictionary starts here: keep what was typed so every path goes on
        let from = self.arcs.start[at] as usize;
        if graph.has_chosen() {
            self.keep_chosen(p, graph, at, from);
        }
        let raw = (from..self.arcs.size()).all(|a| self.arcs.flags[a] & START_ONLY != 0);
        if raw {
            for e in graph.edges(at).filter(|&e| graph.matches(e).fixing() & (SWAP_IN | SWAP_OUT) == 0) {
                self.arcs.add(graph.to(e), NO_WORD, p.penalties.raw, NO_WORD, false, false);
            }
        }
        if at == graph.start
            && let Some(user) = p.user
            && let Some(starts) = user.start_words()
        {
            self.collect_start(p, user, graph, at, starts, starts.root(), 0.0, false);
            if graph.has_chosen() {
                self.arcs.retain(from, |arcs, a| Self::agrees(p, graph, at, arcs, a));
            }
        }
        self.arcs.sort_by_end(from, graph.end());
        self.arcs.reached(at, self.reach_read, self.reach_to);
        // input kept as typed exists for want of any word: gone when one is found, so never built on
        let cross = if raw { usize::MAX } else { self.cross_from };
        self.arcs.crossed(at, cross, &self.crossings);
    }

    // the words from [at] that have the characters chosen, the chosen one itself among them however rare
    fn keep_chosen(&mut self, p: &DecoderParts, graph: &SyllableGraph, at: usize, from: usize) {
        self.arcs.retain(from, |arcs, a| Self::agrees(p, graph, at, arcs, a));
        if let Some((to, word)) = graph.chosen_from(at)
            && !(from..self.arcs.size()).any(|a| self.arcs.to[a] as usize == to)
        {
            self.arcs.add(to, word, p.penalties.raw, word, false, false);
        }
    }

    fn agrees(p: &DecoderParts, graph: &SyllableGraph, at: usize, arcs: &Lattice, a: usize) -> bool {
        if !graph.over_chosen(at, arcs.to[a] as usize) {
            return true;
        }
        let word = arcs.word[a];
        let mut text = Vec::new();
        if word == NO_WORD {
            text = graph.phrase_over(at, arcs.to[a] as usize).unwrap_or(&[]).to_vec();
        } else if (word as usize) < p.vocabulary.size() {
            p.vocabulary.push_utf16(word as usize, &mut text);
        } else if let Some(u) = p.user {
            text = u.text(word).to_vec();
        }
        graph.agrees(at, arcs.to[a] as usize, &text)
    }

    /// The arcs from [at] where the last decode's collecting read past [changed]: its arcs ending before
    /// [changed] are kept, and its steps onto [changed] or past are redone.
    fn collect_on(&mut self, p: &DecoderParts, graph: &SyllableGraph, at: usize, changed: usize) {
        debug_assert!(p.tone_allows.is_none(), "a word's tones are asked of the whole path to it");
        self.reach_read = self.last_arcs.read_from(at);
        self.reach_to = self.last_arcs.read_to(at);
        self.collected_on += 1;
        self.arcs.copy_ending_before(&self.last_arcs, at, changed);
        self.cross_from = changed;
        self.start_from = changed;
        self.crossings.clear();
        let limit = limit_from(p, graph, at);
        if let Some(steps) = self.last_arcs.crossings(at) {
            for c in steps.steps() {
                // one from [changed] or past is of a walk a step before it redoes
                if c.from >= changed {
                    continue;
                }
                let e = graph.edges(c.from).start + c.edge;
                if graph.to(e) >= changed {
                    self.read(graph, c.from, e);
                    self.path.counted(c.abbreviated);
                    self.arcs.mark(&self.path);
                    let child =
                        if c.node < 0 { -1 } else { p.dictionary.child(c.node, graph.matches(e).syllables[c.matched]) };
                    self.step(
                        p,
                        graph,
                        c.from,
                        e,
                        c.matched,
                        child,
                        c.node,
                        c.user_node,
                        c.merged_node,
                        c.cost,
                        c.short,
                        limit,
                    );
                }
            }
        }
        self.path.counted(0);
        self.arcs.mark(&self.path);
        self.finish(p, graph, at);
    }

    #[allow(clippy::too_many_arguments)]
    fn collect(
        &mut self,
        p: &DecoderParts,
        graph: &SyllableGraph,
        at: usize,
        node: i32,
        user_node: i32,
        merged_node: i32,
        cost: f32,
        short: bool,
        limit: i32,
    ) {
        for e in graph.edges(at) {
            self.read(graph, at, e);
            if graph.kind(e) == Kind::Raw || goes_on(self.path.fixed, graph.matches(e).fixing()).is_none() {
                continue;
            }
            // where every match reads only the user's typed words, walk the dictionary children with one below
            let typed_only = p.walks_typed && (self.path.alone > 0 || graph.is_abbreviation(e));
            if node >= 0 && merged_node < 0 && typed_only {
                self.collect_typed(p, graph, at, e, node, user_node, cost, short, limit);
            } else {
                self.collect_matches(p, graph, at, e, node, user_node, merged_node, cost, short, limit);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_matches(
        &mut self,
        p: &DecoderParts,
        graph: &SyllableGraph,
        at: usize,
        e: usize,
        node: i32,
        user_node: i32,
        merged_node: i32,
        cost: f32,
        short: bool,
        limit: i32,
    ) {
        let dict = p.dictionary;
        let count = graph.matches(e).len();
        // a lone key stands for a score of syllables and most non-root nodes have few children: walk both
        let children = if node < 0 { 0 } else { dict.child_count(node) as usize };
        let walked = node >= 0 && count > 1 && children <= count * WALKED_PER_MATCH;
        let mut next = if walked { dict.first_child(node) } else { 0 };
        let children_end = next + children as i32;
        for i in 0..count {
            let syllable = graph.matches(e).syllables[i];
            let child = if node < 0 {
                -1
            } else if walked {
                next = dict.child_from(next, children_end, syllable);
                if next < children_end && dict.syllable(next) == syllable { next } else { -1 }
            } else {
                dict.child(node, syllable)
            };
            self.step(p, graph, at, e, i, child, node, user_node, merged_node, cost, short, limit);
        }
    }

    /// Steps over edge [e] from [node] where only user-typed words are read and no merged dictionary is on the path.
    #[allow(clippy::too_many_arguments)]
    fn collect_typed(
        &mut self,
        p: &DecoderParts,
        graph: &SyllableGraph,
        at: usize,
        e: usize,
        node: i32,
        user_node: i32,
        cost: f32,
        short: bool,
        limit: i32,
    ) {
        let Some(user) = p.user else { return };
        let dict = p.dictionary;
        if user_node >= 0 && user.child_count(user_node) > 0 {
            for i in 0..graph.matches(e).len() {
                let child = dict.child(node, graph.matches(e).syllables[i]);
                self.step(p, graph, at, e, i, child, node, user_node, -1, cost, short, limit);
            }
            return;
        }
        let first = dict.first_child(node);
        let end = first + dict.child_count(node);
        let mut c = user.next_typed_below(first);
        while (first..end).contains(&c) {
            let i = graph.matches(e).index_of(dict.syllable(c));
            if i >= 0 {
                self.step(p, graph, at, e, i as usize, c, node, user_node, -1, cost, short, limit);
            }
            c = user.next_typed_below(c + 1);
        }
    }

    /// One step from [at] over match [i] of edge [e] to dictionary [child] (-1 for none): its words, and the walk on.
    #[allow(clippy::too_many_arguments)]
    fn step(
        &mut self,
        p: &DecoderParts,
        graph: &SyllableGraph,
        at: usize,
        e: usize,
        i: usize,
        child: i32,
        node: i32,
        user_node: i32,
        merged_node: i32,
        cost: f32,
        short: bool,
        limit: i32,
    ) {
        let dict = p.dictionary;
        let merged = p.user.and_then(|u| u.merged_words());
        let matches: &SyllableMatches = graph.matches(e);
        let (syllable, flags) = (matches.syllables[i], matches.flags[i]);
        let Some(fixed) = goes_on(self.path.fixed, flags) else { return };
        // over a key read alone, only user-typed or chosen words and the nodes to them
        let typed_only = self.path.alone > 0 || flags & ABBREV != 0;
        let child = if typed_only { typed_child(p, child) } else { child };
        let user_child = match p.user {
            Some(u) if user_node >= 0 => u.child(user_node, syllable),
            _ => -1,
        };
        let merged_child = match merged {
            Some(m) if merged_node >= 0 => {
                let c = m.child(merged_node, syllable);
                if typed_only { typed_merged_child(p, c) } else { c }
            }
            _ => -1,
        };
        if child < 0 && user_child < 0 && merged_child < 0 {
            return;
        }
        self.steps += 1;
        let kind = graph.kind(e);
        let to = graph.to(e);
        if to >= self.cross_from {
            self.crossings.add(Crossing {
                from: at,
                edge: e - graph.edges(at).start,
                matched: i,
                node,
                user_node,
                merged_node,
                cost,
                short,
                abbreviated: self.path.counts(),
            });
        }
        let edge_short = short || is_short(kind);
        let tone = if p.tone_allows.is_none() { 0 } else { graph.tone(e) };
        let c = cost
            + p.penalties.of_kind(kind)
            + p.penalties.of_match(flags)
            + nasal(p, kind, syllable)
            + p.penalties.tap * graph.against(e, i)
            + graph.slip_cost(e, i);
        let mut more = false;
        self.path.enter(syllable, tone, flags);
        let fixed = std::mem::replace(&mut self.path.fixed, fixed);
        self.arcs.mark(&self.path);
        // no word ends where its keys go on into the next syllable
        if self.path.fixed & SWAP_OUT != 0 {
            if to < graph.end() {
                self.collect(p, graph, to, child, user_child, merged_child, c, edge_short, limit);
            }
            self.path.fixed = fixed;
            self.path.leave(tone, flags);
            self.arcs.mark(&self.path);
            return;
        }
        if child >= 0 {
            let words = dict.word_count(child).min(limit);
            self.add_words(p, to, child, words, c, edge_short);
            more = dict.child_count(child) > 0;
            if to == graph.end() {
                self.look_ahead(p, kind, to, child, c, words, edge_short);
            }
        }
        if self.add_others(p, to, user_child, merged_child, c, edge_short, limit) {
            more = true;
        }
        if to < graph.end() && more {
            self.collect(p, graph, to, child, user_child, merged_child, c, edge_short, limit);
        }
        self.path.fixed = fixed;
        self.path.leave(tone, flags);
        self.arcs.mark(&self.path);
    }

    fn read(&mut self, graph: &SyllableGraph, at: usize, e: usize) {
        if at > self.reach_read {
            self.reach_read = at;
        }
        self.reach_to = self.reach_to.max(graph.to(e));
    }

    // user words at [user_node] and merged ones at [merged_node]; whether longer ones go on
    #[allow(clippy::too_many_arguments)]
    fn add_others(
        &mut self,
        p: &DecoderParts,
        to: usize,
        user_node: i32,
        merged_node: i32,
        cost: f32,
        short: bool,
        limit: i32,
    ) -> bool {
        let Some(user) = p.user else { return false };
        let mut more = false;
        if user_node >= 0 {
            for w in 0..user.word_count(user_node) {
                let word = user.word(user_node, w);
                if !user.blocked(word, -1) && self.typed_over(p, word) && self.may_end(p, to, word) {
                    let c = cost + coarseness(p, word) + self.tone_cost(p, word);
                    self.arcs.add(to, word, c, word, short, false);
                }
            }
            more = user.child_count(user_node) > 0;
        }
        if let Some(merged) = user.merged_words()
            && merged_node >= 0
        {
            self.add_merged_words(
                p,
                user,
                merged,
                to,
                merged_node,
                merged.word_count(merged_node).min(limit),
                cost,
                short,
            );
            more = more || merged.child_count(merged_node) > 0;
        }
        more
    }

    /// Imported-only words along every path from [node] of [starts] spelt from [at], the input's start only,
    /// marked so the search never continues from them.
    #[allow(clippy::too_many_arguments)]
    fn collect_start(
        &mut self,
        p: &DecoderParts,
        user: &dyn UserWords,
        graph: &SyllableGraph,
        at: usize,
        starts: &dyn StartWords,
        node: i32,
        cost: f32,
        short: bool,
    ) {
        for e in graph.edges(at) {
            self.read(graph, at, e);
            let kind = graph.kind(e);
            let Some(fixed) = goes_on(self.path.fixed, graph.matches(e).fixing()).filter(|_| kind != Kind::Raw) else {
                continue;
            };
            let to = graph.to(e);
            let edge_short = short || is_short(kind);
            for i in 0..graph.matches(e).len() {
                let (syllable, flags) = (graph.matches(e).syllables[i], graph.matches(e).flags[i]);
                let child = starts.child(node, syllable);
                if child < 0 {
                    continue;
                }
                let c = cost
                    + p.penalties.of_kind(kind)
                    + p.penalties.of_match(flags)
                    + nasal(p, kind, syllable)
                    + p.penalties.tap * graph.against(e, i)
                    + graph.slip_cost(e, i);
                self.path.count(flags, 1);
                let before = std::mem::replace(&mut self.path.fixed, fixed);
                self.arcs.mark(&self.path);
                let words = if fixed & SWAP_OUT != 0 { 0 } else { starts.word_count(child) };
                for w in 0..words {
                    let word = starts.word(child, w);
                    // when continuing, those ending before the restart point are there already
                    if to >= self.start_from
                        && user.start_only(word)
                        && !user.blocked(word, -1)
                        && self.typed_over(p, word)
                        && self.may_end(p, to, word)
                    {
                        self.arcs.add(to, word, c + p.penalties.imported, word, edge_short, true);
                    }
                }
                if to < graph.end() && starts.child_count(child) > 0 {
                    self.collect_start(p, user, graph, to, starts, child, c, edge_short);
                }
                self.path.fixed = before;
                self.path.count(flags, -1);
                self.arcs.mark(&self.path);
            }
        }
    }

    // the first [words] at [node], blocked ones left out
    fn add_words(&mut self, p: &DecoderParts, to: usize, node: i32, words: i32, cost: f32, short: bool) {
        let dict = p.dictionary;
        let first = dict.words_of(node);
        for at in first..first + words {
            let word = dict.word_at(at);
            // typed first: over a lone key most words are not, and blocked asks more
            if self.typed_over(p, word) && !p.user.is_some_and(|u| u.blocked(word, node)) && self.may_end(p, to, word) {
                let c = cost + dict.weight_at(at) + coarseness(p, word) + self.tone_cost(p, word);
                self.arcs.add(to, word, c, word, short, false);
            }
        }
    }

    // whether [word] is offered on the current path: over a lone key, only typed or chosen words
    #[inline]
    fn typed_over(&self, p: &DecoderParts, word: i32) -> bool {
        self.path.alone == 0 || p.user.is_some_and(|u| u.typed(word))
    }

    // whether [word], ending at [to], may stand there
    fn may_end(&self, p: &DecoderParts, to: usize, word: i32) -> bool {
        let Some(fits) = p.last_fits.filter(|_| to == self.end) else { return true };
        let last = |text: &[u16]| char::decode_utf16(text.iter().copied()).last().and_then(Result::ok);
        let c = if (word as usize) < p.vocabulary.size() {
            let mut text = self.tone_text.take();
            text.clear();
            p.vocabulary.push_utf16(word as usize, &mut text);
            let c = last(&text);
            self.tone_text.set(text);
            c
        } else {
            p.user.and_then(|u| last(&u.text(word)))
        };
        c.is_some_and(|c| fits(c.into()))
    }

    // a tone typed on the path that a character of [word] lacks
    fn tone_cost(&self, p: &DecoderParts, word: i32) -> f32 {
        let Some(allows) = p.tone_allows else { return 0.0 };
        if self.path.toned == 0 {
            return 0.0;
        }
        if (word as usize) < p.vocabulary.size() {
            let mut text = self.tone_text.take();
            text.clear();
            p.vocabulary.push_utf16(word as usize, &mut text);
            let cost = self.path.tone_cost(&text, allows, p.penalties.tone);
            self.tone_text.set(text);
            return cost;
        }
        match p.user {
            Some(u) => self.path.tone_cost(&u.text(word), allows, p.penalties.tone),
            None => 0.0,
        }
    }

    // the first [words] of a merged dictionary's at [node], best first, then past them the user's chosen ones
    #[allow(clippy::too_many_arguments)]
    fn add_merged_words(
        &mut self,
        p: &DecoderParts,
        user: &dyn UserWords,
        merged: &dyn StartWords,
        to: usize,
        node: i32,
        words: i32,
        cost: f32,
        short: bool,
    ) {
        for w in 0..words {
            let word = merged.word(node, w);
            if !user.blocked(word, -1) && self.typed_over(p, word) && self.may_end(p, to, word) {
                let c = cost + coarseness(p, word) + self.tone_cost(p, word);
                self.arcs.add(to, word, c, word, short, false);
            }
        }
        if words < merged.word_count(node) && user.any_merged_chosen() {
            for w in words..merged.word_count(node) {
                let word = merged.word(node, w);
                if user.chosen(word) && !user.blocked(word, -1) && self.may_end(p, to, word) {
                    let c = cost + coarseness(p, word) + self.tone_cost(p, word);
                    self.arcs.add(to, word, c, word, short, false);
                }
            }
        }
    }

    /// Rescores words at [node], reached by a partial syllable, as the likeliest longer word each starts.
    #[allow(clippy::too_many_arguments)]
    fn look_ahead(&mut self, p: &DecoderParts, kind: Kind, to: usize, node: i32, cost: f32, words: i32, short: bool) {
        // not over a lone key: a longer word never typed would raise the typed one that starts it
        if self.path.alone > 0 || p.last_fits.is_some() {
            return;
        }
        let dict = p.dictionary;
        if kind != Kind::Initial && kind != Kind::Partial || dict.child_count(node) == 0 {
            return;
        }
        let shared = p.extensions.map(|e| e.extensions());
        let n = dict.word_count(node).min(LOOK_AHEAD_WORDS) as usize;
        let mut held = [NO_WORD; LOOK_AHEAD_WORDS as usize];
        let mut read = |e: &mut Extensions| {
            if e.get(node as usize, n).is_none() {
                e.put(node as usize, &extensions_of(p, node));
            }
            held[..n].copy_from_slice(e.get(node as usize, n).expect("just put"));
        };
        match &shared {
            Some(s) => read(&mut s.borrow_mut()),
            None => read(&mut self.extensions),
        }
        let longer = &held[..n];
        for (w, &ahead) in longer.iter().enumerate().take(words.max(0) as usize) {
            let word = dict.word(node, w as i32);
            if ahead != NO_WORD && !p.user.is_some_and(|u| u.blocked(word, node)) {
                let c = cost + dict.weight(node, w as i32) + p.penalties.look_ahead + coarseness(p, word);
                self.arcs.add(to, word, c, ahead, short, false);
            }
        }
    }
}

fn limit_from(p: &DecoderParts, graph: &SyllableGraph, at: usize) -> i32 {
    if at == graph.start { i32::MAX } else { p.words_per_reading }
}

// [child] if a typed or chosen word is at or below it, else -1 (no user: none)
fn typed_child(p: &DecoderParts, child: i32) -> i32 {
    if child >= 0 && p.user.is_some_and(|u| u.typed_below(child)) { child } else { -1 }
}

fn typed_merged_child(p: &DecoderParts, child: i32) -> i32 {
    if child >= 0 && p.user.is_some_and(|u| u.merged_typed_below(child)) { child } else { -1 }
}

#[inline]
fn coarseness(p: &DecoderParts, word: i32) -> f32 {
    match p.coarse {
        Some(c) if c.unasked(word, p.user, p.vocabulary.size()) => CoarseWords::PENALTY,
        _ => 0.0,
    }
}

#[inline]
fn nasal(p: &DecoderParts, kind: Kind, syllable: i32) -> f32 {
    if kind == Kind::Syllable && nasals().contains(&syllable) { p.penalties.nasal } else { 0.0 }
}

/// Per first [LOOK_AHEAD_WORDS] words at [node], the likeliest word a syllable longer starting with it, or NO_WORD
/// if none beats the word itself. Once per node, words alone.
fn extensions_of(p: &DecoderParts, node: i32) -> Box<[i32]> {
    let dict = p.dictionary;
    let vocab = p.vocabulary;
    let scorer: &dyn WordScorer = p.scorer;
    let n = dict.word_count(node).min(LOOK_AHEAD_WORDS) as usize;
    let mut out = vec![NO_WORD; n];
    let context = scorer.context(NO_WORD, NO_WORD);
    let trigrams = scorer.trigrams(context);
    let prefixes: Vec<Vec<u16>> = (0..n).map(|i| vocab.utf16(dict.word(node, i as i32) as usize)).collect();
    let mut best: Vec<f32> = (0..n).map(|i| scorer.score_after(context, trigrams, dict.word(node, i as i32))).collect();
    let first = dict.first_child(node);
    for next in first..first + dict.child_count(node) {
        for i in 0..dict.word_count(next).min(EXTENSIONS_PER_READING) {
            let word = dict.word(next, i);
            let score = scorer.score_after(context, trigrams, word);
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

#[cfg(test)]
mod tests {
    use super::{Extensions, LatticeBuilder};

    #[test]
    fn extensions_hold_nothing_till_asked_then_what_was_asked() {
        assert_eq!(LatticeBuilder::new().extensions.bytes(), 0, "a builder sharing a table holds none of its own");
        let mut e = Extensions::default();
        assert_eq!(e.get(5, 3), None);
        e.put(5, &[1, 2, 3]);
        e.put(7, &[]);
        e.put(0, &[4]);
        assert_eq!(e.get(5, 3), Some(&[1, 2, 3][..]));
        assert_eq!(e.get(7, 0), Some(&[][..]), "asked, none ahead");
        assert_eq!(e.get(0, 1), Some(&[4][..]));
        assert_eq!(e.get(6, 3), None);
        // through several growths, nodes near and far apart
        let nodes = || (100..1100).chain((0..1000).map(|i| 340_000 - 256 * i));
        for (i, n) in nodes().enumerate() {
            assert_eq!(e.get(n, 1), None, "{n}");
            e.put(n, &[i as i32]);
        }
        for (i, n) in nodes().enumerate() {
            assert_eq!(e.get(n, 1), Some(&[i as i32][..]), "{n}");
        }
        assert_eq!(e.get(5, 3), Some(&[1, 2, 3][..]));
        assert!(e.bytes() < 64 << 10, "{}", e.bytes());
    }
}

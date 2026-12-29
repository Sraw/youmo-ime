// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::data::PinyinDictionary;
use crate::lattice::{StartWords, UserWords};
use crate::pinyin::flags::{ABBREV, FUZZY, NEIGHBOUR, SWAP_OUT, TYPO, goes_on};
use crate::pinyin::{Kind, Meant, SyllableGraph, SyllableMatches};

/// `Reading`: how a word reads along a syllable graph: each syllable shown, its end and id, and [slips], the
/// keys meant, empty exactly where the path has no slip edge.
#[derive(Clone, Debug)]
pub struct Reading {
    pub shown: Vec<Vec<u16>>,
    pub ends: Vec<usize>,
    pub syllables: Vec<i32>,
    pub exact: bool,
    pub slips: Meant,
    pub edges: Vec<usize>,
}

const MISREAD: i32 = FUZZY | TYPO | NEIGHBOUR;

/// `reading`: the syllables along [graph] from [from] to [to] spelling [word], exact readings first, or None.
pub fn reading(
    graph: &SyllableGraph,
    from: usize,
    to: usize,
    word: i32,
    dictionary: &PinyinDictionary,
    own: Option<&dyn UserWords>,
    show: &mut dyn FnMut(usize, i32) -> Vec<u16>,
) -> Option<Reading> {
    let trie = Spelt::new(word, dictionary, own);
    let mut w = Walk {
        graph,
        to,
        trie: &trie,
        ends: Vec::new(),
        syllables: Vec::new(),
        edges: Vec::new(),
        misread: 0,
        fixed: 0,
        // the decoder reads a lone key as an initial only in words typed before
        lone: own.is_some_and(|u| u.typed(word)),
    };
    // shown only once found: most steps are dead ends
    if !w.walk(from, trie.root()) {
        if w.lone {
            return None;
        }
        w.lone = true;
        if !w.walk(from, trie.root()) {
            return None;
        }
    }
    let slips = w.edges.iter().zip(&w.syllables).flat_map(|(&e, &s)| graph.meant(e, s)).collect();
    let shown = (0..w.edges.len()).map(|i| show(w.edges[i], w.syllables[i])).collect();
    Some(Reading { shown, ends: w.ends, syllables: w.syllables, exact: w.misread == 0, slips, edges: w.edges })
}

struct Walk<'a, 'd> {
    graph: &'a SyllableGraph,
    to: usize,
    trie: &'a Spelt<'a, 'd>,
    ends: Vec<usize>,
    syllables: Vec<i32>,
    edges: Vec<usize>,
    misread: i32,
    // [goes_on]'s
    fixed: i32,
    lone: bool,
}

impl Walk<'_, '_> {
    fn walk(&mut self, at: usize, node: i32) -> bool {
        if at == self.to {
            return !self.syllables.is_empty() && self.fixed & SWAP_OUT == 0 && self.trie.spells(node);
        }
        let graph = self.graph;
        for e in graph.edges(at) {
            if graph.kind(e) == Kind::Raw || graph.to(e) > self.to {
                continue;
            }
            let m = graph.matches(e);
            let steps = self.trie.steps(node, m);
            for k in (0..steps.len()).step_by(2) {
                let i = steps[k] as usize;
                let child = steps[k + 1];
                let off = if m.flags[i] & MISREAD != 0 { 1 } else { 0 };
                let Some(fixed) = goes_on(self.fixed, m.flags[i]) else { continue };
                if m.flags[i] & ABBREV != 0 && !self.lone {
                    continue;
                }
                let before = std::mem::replace(&mut self.fixed, fixed);
                self.ends.push(graph.to(e));
                self.syllables.push(m.syllables[i]);
                self.edges.push(e);
                self.misread += off;
                if self.walk(graph.to(e), child) {
                    return true;
                }
                self.ends.pop();
                self.syllables.pop();
                self.edges.pop();
                self.misread -= off;
                self.fixed = before;
            }
        }
        false
    }
}

// the trie [word] is in: user's start-only, a merged dictionary's, the user's, else the dictionary's
struct Spelt<'a, 'd> {
    word: i32,
    dictionary: &'a PinyinDictionary<'d>,
    own: Option<&'a dyn UserWords>,
    starts: Option<&'a dyn StartWords>,
}

impl<'a, 'd> Spelt<'a, 'd> {
    fn new(word: i32, dictionary: &'a PinyinDictionary<'d>, own: Option<&'a dyn UserWords>) -> Self {
        let starts = own.and_then(|u| {
            if u.start_only(word) {
                u.start_words()
            } else if u.is_merged(word) {
                u.merged_words()
            } else {
                None
            }
        });
        Spelt { word, dictionary, own, starts }
    }

    fn root(&self) -> i32 {
        match (self.starts, self.own) {
            (Some(s), _) => s.root(),
            (None, Some(u)) => u.root(),
            _ => PinyinDictionary::ROOT,
        }
    }

    /// `steps`: each index of [m] with a child at [node], then that child: exact readings first, ties in syllable
    /// order. Along the dictionary's children where they are few, else looked up.
    fn steps(&self, node: i32, m: &SyllableMatches) -> Vec<i32> {
        // a user's node may lie beyond the dictionary's nodes
        let children =
            if self.starts.is_some() || self.own.is_some() { i32::MAX } else { self.dictionary.child_count(node) };
        // one number with the decoder, so the two never read apart
        if children as i64 > (crate::lattice::WALKED_PER_MATCH * m.len()) as i64 {
            let mut out = Vec::with_capacity(2 * m.len());
            for i in m.by_flags() {
                let c = self.child(node, m.syllables[i]);
                if c < 0 {
                    continue;
                }
                out.push(i as i32);
                out.push(c);
            }
            return out;
        }
        let first = self.dictionary.first_child(node);
        let mut out: Vec<i32> = Vec::new();
        let mut mixed = false;
        for c in first..first + children {
            let i = m.index_of(self.dictionary.syllable(c));
            if i < 0 {
                continue;
            }
            if !out.is_empty() && m.flags[i as usize] != m.flags[out[0] as usize] {
                mixed = true;
            }
            out.push(i);
            out.push(c);
        }
        if !mixed {
            return out;
        }
        let mut order: Vec<usize> = (0..out.len() / 2).collect();
        order.sort_by_key(|&k| m.flags[out[2 * k] as usize]);
        (0..out.len()).map(|j| out[2 * order[j / 2] + j % 2]).collect()
    }

    fn child(&self, node: i32, syllable: i32) -> i32 {
        match (self.starts, self.own) {
            (Some(s), _) => s.child(node, syllable),
            (None, Some(u)) => u.child(node, syllable),
            _ => self.dictionary.child(node, syllable),
        }
    }

    fn spells(&self, node: i32) -> bool {
        match (self.starts, self.own) {
            (Some(s), _) => (0..s.word_count(node)).any(|i| s.word(node, i) == self.word),
            (None, Some(u)) => (0..u.word_count(node)).any(|i| u.word(node, i) == self.word),
            _ => (0..self.dictionary.word_count(node)).any(|i| self.dictionary.word(node, i) == self.word),
        }
    }
}

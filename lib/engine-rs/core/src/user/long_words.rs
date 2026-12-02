// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::pinyin::{Kind, SyllableGraph, flags, syllables};
use std::cmp::Ordering;

/// Syllables an entry has at least: 4 are mostly idioms, typed whole in a breath.
pub const MIN: usize = 5;
/// Syllables typed before one is offered.
pub const TYPED: i32 = 3;
// a key's bound per tree: a few hundred steps, whatever the input
pub const MAX_WALKED: i32 = 512;
// enough taken for the most used to be among them, those turned down (blocked, gone) not counted
const MAX_FOUND: i32 = 64;
// the first syllables packed beside an index into a long, sorted as primitives; ties then by all
const PACKED: u32 = 4;
const INDEX_BITS: u32 = 21;

/// An entry's syllables by its index (`LongWords.Keys`).
pub trait Keys {
    fn length(&self, index: i32) -> usize;

    fn syllable(&self, index: i32, at: usize) -> i32;
}

fn compare(a: i32, b: i32, keys: &dyn Keys) -> Ordering {
    let n = keys.length(a).min(keys.length(b));
    for at in 0..n {
        let c = keys.syllable(a, at).cmp(&keys.syllable(b, at));
        if c != Ordering::Equal {
            return c;
        }
    }
    keys.length(a).cmp(&keys.length(b))
}

// the packed sort leaves equal entries by index, the plain one as they came
fn sort(indices: &[i32], keys: &dyn Keys) -> Vec<i32> {
    let syllable_bits = 32 - (syllables().count() as u32).leading_zeros();
    debug_assert!(PACKED * syllable_bits + INDEX_BITS < 64);
    let mut out = indices.to_vec();
    if indices.iter().any(|&i| i >= 1 << INDEX_BITS) {
        out.sort_by(|&a, &b| compare(a, b, keys));
    } else {
        out.sort_by(|&a, &b| compare(a, b, keys).then(a.cmp(&b)));
    }
    out
}

/// Entries of [MIN] syllables or more, each by an index [Keys] reads, sorted by syllables (`LongWords`): the
/// sentences offered whole where the input reads their start. A start is a range of [order] and the next syllable a
/// narrower one by binary search.
#[derive(Clone, Debug, Default)]
pub struct LongWords {
    pub order: Vec<i32>,
}

struct Walk<'f> {
    walked: i32,
    offered: i32,
    least: i32,
    typed_only: bool,
    found: &'f mut dyn FnMut(i32) -> bool,
}

impl LongWords {
    pub fn of(indices: &[i32], keys: &dyn Keys) -> Self {
        LongWords { order: sort(indices, keys) }
    }

    pub fn size(&self) -> usize {
        self.order.len()
    }

    /// These and [added] (any order).
    pub fn with(&self, added: &[i32], keys: &dyn Keys) -> LongWords {
        if added.is_empty() {
            return self.clone();
        }
        let more = sort(added, keys);
        let mut out = Vec::with_capacity(self.order.len() + more.len());
        // each new one's place found by binary search, the runs between copied whole
        let mut from = 0;
        for &index in &more {
            let (mut lo, mut hi) = (from, self.order.len());
            while lo < hi {
                let mid = (lo + hi) >> 1;
                if compare(self.order[mid], index, keys) != Ordering::Greater { lo = mid + 1 } else { hi = mid }
            }
            out.extend_from_slice(&self.order[from..lo]);
            out.push(index);
            from = lo;
        }
        out.extend_from_slice(&self.order[from..]);
        LongWords { order: out }
    }

    /// Those [kept] says to keep.
    pub fn keeping(&self, kept: impl Fn(i32) -> bool) -> LongWords {
        LongWords { order: self.order.iter().copied().filter(|&i| kept(i)).collect() }
    }

    /// Each entry longer than [graph] whose start the whole input reads from its start, [least] syllables typed at
    /// least (one more where a key stood for an initial before the last): [found] with its index, which says whether
    /// it took it. Not over raw text or a slipped key, nor over an initial alone where [typed_only]. The steps and
    /// entries it took, its bound.
    pub fn find(
        &self,
        graph: &SyllableGraph,
        least: i32,
        typed_only: bool,
        keys: &dyn Keys,
        found: &mut dyn FnMut(i32) -> bool,
    ) -> i32 {
        let mut w = Walk { walked: 0, offered: 0, least, typed_only, found };
        if self.size() > 0 {
            self.walk(&mut w, graph, keys, graph.start, 0, self.size(), 0, 0);
        }
        w.walked
    }

    // [from, to) of [order]: the entries whose first [typed] syllables the input so far reads
    fn walk(
        &self,
        w: &mut Walk,
        graph: &SyllableGraph,
        keys: &dyn Keys,
        at: usize,
        from: usize,
        to: usize,
        typed: i32,
        initials: i32,
    ) {
        for e in graph.edges(at) {
            let kind = graph.kind(e);
            if !(kind != Kind::Raw && !graph.is_slip(e) && !(w.typed_only && kind == Kind::Initial)) {
                continue;
            }
            let matches = graph.matches(e);
            let next = graph.to(e);
            for i in 0..matches.len() {
                // past the bound below, every frame up the walk stops too
                if w.walked > MAX_WALKED {
                    return;
                }
                let f = matches.flags[i];
                let s = matches.syllables[i];
                let reads = f & flags::NEIGHBOUR == 0 && !(w.typed_only && f & flags::ABBREV != 0);
                let lo = if reads { self.first(keys, from, to, typed as usize, s) } else { to };
                let hi = if lo < to { self.first(keys, lo, to, typed as usize, s + 1) } else { lo };
                if lo == hi {
                    continue;
                }
                w.walked += 1;
                if w.walked > MAX_WALKED {
                    return;
                }
                let initial = kind == Kind::Initial || f & flags::ABBREV != 0;
                if next < graph.end() {
                    self.walk(w, graph, keys, next, lo, hi, typed + 1, initials + initial as i32);
                } else if typed + 1 >= w.least + if initials > 0 { 1 } else { 0 } {
                    self.below(w, keys, lo, hi, typed + 1);
                }
            }
        }
    }

    // the first of [from, to) whose syllable [at] is [s] or after; one that ends before [at] comes first
    fn first(&self, keys: &dyn Keys, from: usize, to: usize, at: usize, s: i32) -> usize {
        let (mut lo, mut hi) = (from, to);
        while lo < hi {
            let mid = (lo + hi) >> 1;
            let index = self.order[mid];
            let v = if at < keys.length(index) { keys.syllable(index, at) } else { -1 };
            if v < s { lo = mid + 1 } else { hi = mid }
        }
        lo
    }

    // the entries longer than [typed]: those the input reads whole are the decoder's
    fn below(&self, w: &mut Walk, keys: &dyn Keys, from: usize, to: usize, typed: i32) {
        let mut k = from;
        while k < to && w.walked < MAX_WALKED && w.offered < MAX_FOUND {
            let index = self.order[k];
            k += 1;
            w.walked += 1;
            if keys.length(index) > typed as usize && (w.found)(index) {
                w.offered += 1;
            }
        }
    }
}

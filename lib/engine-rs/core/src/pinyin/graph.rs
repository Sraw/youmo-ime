// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::SyllableMatches;
use super::flags::ABBREV;
use super::keys::{Slips, same_bits};
use std::cell::OnceCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// How an edge reads what it spans (`SyllableGraph.Kind`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Whole syllables, exactly, through a fuzzy pair or a typo.
    Syllable,
    /// An initial on its own (简拼): `zh` for any syllable starting with it.
    Initial,
    /// A syllable still being typed at the input's end or before a separator: `zho`.
    Partial,
    /// A whole syllable read as the start of a longer one: `xian` toward xiang.
    Extended,
    /// No pinyin (`i`, a digit): kept as typed.
    Raw,
    /// A lower-case letter of a Latin word as its letter syllable: `i` of iPhone.
    Letter,
}

/// Separates syllables where the user typed it: `xi'an`.
pub const SEPARATOR: u16 = b'\'' as u16;

// ZhuyinKeys' tone codes, 1 to 5
const FIRST_TONE: u16 = 0xF8B0;
const TONES: u16 = 5;

/// The zhuyin tone of code [c] (`ZhuyinKeys.toneOf`), 1 to 5; 0 for no tone code.
pub fn tone_of(c: u16) -> i32 {
    if (FIRST_TONE..FIRST_TONE + TONES).contains(&c) { (c - FIRST_TONE + 1) as i32 } else { 0 }
}

/// [SEPARATOR], or a zhuyin tone (`SyllableGraph.isSeparator`).
pub fn is_separator(c: u16) -> bool {
    c == SEPARATOR || tone_of(c) > 0
}

pub(crate) fn skip_separators(input: &[u16], at: usize) -> usize {
    let mut i = at;
    while i < input.len() && is_separator(input[i]) {
        i += 1;
    }
    i
}

/// An edge's syllables: a set of the segmenter's, or one made for this graph.
pub(crate) enum Matches {
    Shared(u32),
    Own(SyllableMatches),
    Static(&'static SyllableMatches),
}

/// Every reading of what was typed (`engine/pinyin/SyllableGraph.kt`): edges from each position, in the order
/// the segmenter found them, each to the position past it and any separators after. Positions are UTF-16
/// units, as the Kotlin engine's are.
#[derive(Clone)]
pub struct SyllableGraph {
    /// Clones share it; any other graph has its own.
    id: u64,
    pub input: Vec<u16>,
    pub start: usize,
    first_edge: Vec<u32>,
    edge_from: Vec<u32>,
    edge_to: Vec<u32>,
    edge_kind: Vec<Kind>,
    // below arena's length: a set of the segmenter's; at or past: own's
    edge_matches: Vec<u32>,
    arena: Arc<[SyllableMatches]>,
    own: Vec<SyllableMatches>,
    // per edge, per match: how far letters go against tap places
    edge_against: Option<Vec<Option<Box<[f32]>>>>,
    // per slipped edge: each match's cost and key
    edge_slips: Option<Vec<Option<Slips>>>,
    // false for 双拼: a Latin word's letters among its pairs need not spell it
    letters_typed: bool,
    abbreviations: OnceCell<bool>,
    slips_before: OnceCell<Vec<u32>>,
}

/// Builds a graph's edges (`GraphEdges`).
pub(crate) struct GraphEdges {
    input: Vec<u16>,
    arena: Arc<[SyllableMatches]>,
    first_edge: Vec<u32>,
    from: Vec<u32>,
    to: Vec<u32>,
    kind: Vec<Kind>,
    matches: Vec<u32>,
    own: Vec<SyllableMatches>,
    against: Vec<Option<Box<[f32]>>>,
    slips: Vec<Option<Slips>>,
    initials_alone: bool,
}

fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl GraphEdges {
    /// Where [walk] adds no edge, one unit is kept as typed, so every path goes on; [initials_alone] as
    /// [Segmenter::initials_alone](super::Segmenter::initials_alone).
    pub fn build(
        input: &[u16],
        arena: &Arc<[SyllableMatches]>,
        letters_typed: bool,
        initials_alone: bool,
        mut walk: impl FnMut(usize, &mut GraphEdges),
    ) -> SyllableGraph {
        let n = input.len();
        let mut edges = GraphEdges {
            input: input.to_vec(),
            arena: arena.clone(),
            first_edge: vec![0; n + 2],
            from: Vec::new(),
            to: Vec::new(),
            kind: Vec::new(),
            matches: Vec::new(),
            own: Vec::new(),
            against: Vec::new(),
            slips: Vec::new(),
            initials_alone,
        };
        let start = skip_separators(input, 0);
        let mut reachable = vec![false; n + 1];
        reachable[start] = true;
        for at in 0..=n {
            edges.first_edge[at] = edges.to.len() as u32;
            if at == n || !reachable[at] {
                continue;
            }
            let before = edges.to.len();
            walk(at, &mut edges);
            if edges.to.len() == before {
                edges.add(at, 1, Kind::Raw, Matches::Shared(0));
            }
            for e in before..edges.to.len() {
                reachable[edges.to[e] as usize] = true;
            }
        }
        edges.first_edge[n + 1] = edges.to.len() as u32;
        let against = edges.against.iter().any(Option::is_some).then_some(edges.against);
        let slips = edges.slips.iter().any(Option::is_some).then_some(edges.slips);
        SyllableGraph {
            id: next_id(),
            input: edges.input,
            start,
            first_edge: edges.first_edge,
            edge_from: edges.from,
            edge_to: edges.to,
            edge_kind: edges.kind,
            edge_matches: edges.matches,
            arena: edges.arena,
            own: edges.own,
            edge_against: against,
            edge_slips: slips,
            letters_typed,
            abbreviations: OnceCell::new(),
            slips_before: OnceCell::new(),
        }
    }

    /// An edge over [length] units at [at], past any following separators.
    pub fn add(&mut self, at: usize, length: usize, kind: Kind, m: Matches) {
        self.add_with(at, length, kind, m, None, None);
    }

    /// With [taps] per match as [SyllableGraph::against] and [slip] for keys read as neighbours.
    pub fn add_with(
        &mut self,
        at: usize,
        length: usize,
        kind: Kind,
        m: Matches,
        taps: Option<Box<[f32]>>,
        slip: Option<Slips>,
    ) {
        let end = skip_separators(&self.input, at + length);
        // 简拼 off: an initial alone only as the last syllable begun
        if !self.initials_alone && kind == Kind::Initial && end < self.input.len() {
            return;
        }
        self.from.push(at as u32);
        self.to.push(end as u32);
        self.kind.push(kind);
        let index = match m {
            Matches::Shared(i) => i,
            Matches::Own(m) => {
                self.own.push(m);
                (self.arena.len() + self.own.len() - 1) as u32
            }
            Matches::Static(m) => {
                self.own.push(m.clone());
                (self.arena.len() + self.own.len() - 1) as u32
            }
        };
        self.matches.push(index);
        self.against.push(taps);
        self.slips.push(slip);
    }
}

impl SyllableGraph {
    /// Equal for a graph and its clones only.
    pub fn id(&self) -> u64 {
        self.id
    }

    #[inline]
    pub fn end(&self) -> usize {
        self.input.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edge_to.len()
    }

    /// Empty for [end] and unreachable positions. Not sorted by target: an initial follows longer syllables.
    #[inline]
    pub fn edges(&self, at: usize) -> std::ops::Range<usize> {
        self.first_edge[at] as usize..self.first_edge[at + 1] as usize
    }

    #[inline]
    pub fn from(&self, e: usize) -> usize {
        self.edge_from[e] as usize
    }

    /// Past any separators after its text.
    #[inline]
    pub fn to(&self, e: usize) -> usize {
        self.edge_to[e] as usize
    }

    #[inline]
    pub fn kind(&self, e: usize) -> Kind {
        self.edge_kind[e]
    }

    #[inline]
    pub fn matches(&self, e: usize) -> &SyllableMatches {
        let i = self.edge_matches[e] as usize;
        if i < self.arena.len() { &self.arena[i] } else { &self.own[i - self.arena.len()] }
    }

    /// Summed over the edge's two-letter keys: 0 tapped on the letter's side, up to 1 at the far edge.
    #[inline]
    pub fn against(&self, e: usize, i: usize) -> f32 {
        match &self.edge_against {
            Some(a) => a[e].as_ref().map_or(0.0, |t| t[i]),
            None => 0.0,
        }
    }

    /// For a slipped edge (every match neighbour), costs and keys.
    pub fn slips(&self, e: usize) -> Option<&Slips> {
        self.edge_slips.as_ref().and_then(|s| s[e].as_ref())
    }

    #[inline]
    pub fn is_slip(&self, e: usize) -> bool {
        self.slips(e).is_some()
    }

    /// Log10; 0 for none.
    #[inline]
    pub fn slip_cost(&self, e: usize, i: usize) -> f32 {
        self.slips(e).map_or(0.0, |s| s.cost(i))
    }

    pub fn edge_text(&self, e: usize) -> &[u16] {
        self.text(self.from(e), self.to(e))
    }

    /// What was typed from [from] to [to], without the separators that end it.
    pub fn text(&self, from: usize, to: usize) -> &[u16] {
        let mut until = to;
        while until > from && is_separator(self.input[until - 1]) {
            until -= 1;
        }
        &self.input[from..until]
    }

    /// The zhuyin tone typed after [e], 1 to 5; 0 for none.
    pub fn tone(&self, e: usize) -> i32 {
        let mut at = self.to(e);
        while at > self.from(e) && is_separator(self.input[at - 1]) {
            let t = tone_of(self.input[at - 1]);
            if t > 0 {
                return t;
            }
            at -= 1;
        }
        0
    }

    /// 双拼's lone key read where it pairs with the next: the segmenter flags every match of such an edge.
    pub fn is_abbreviation(&self, e: usize) -> bool {
        let m = self.matches(e);
        !m.is_empty() && m.flags[0] & ABBREV != 0
    }

    pub fn has_abbreviations(&self) -> bool {
        *self.abbreviations.get_or_init(|| (0..self.edge_count()).any(|e| self.is_abbreviation(e)))
    }

    pub fn reads_otherwise(&self, e: usize) -> bool {
        self.is_abbreviation(e) || self.is_slip(e)
    }

    pub fn has_other_readings(&self) -> bool {
        self.has_abbreviations() || self.edge_slips.is_some()
    }

    pub fn has_slips(&self) -> bool {
        self.edge_slips.is_some()
    }

    /// Without abbreviated or slipped edges and what only they reach: the input in whole typed syllables.
    pub fn without_other_readings(&self) -> SyllableGraph {
        if self.has_other_readings() { self.drop_edges(|g, e| g.reads_otherwise(e)) } else { self.clone() }
    }

    /// Without slipped edges and what only they reach; lone keys kept.
    pub fn without_slips(&self) -> SyllableGraph {
        if self.has_slips() { self.drop_edges(|g, e| g.is_slip(e)) } else { self.clone() }
    }

    /// Whether a slipped edge lies within [from]..[to].
    pub fn reads_slip_within(&self, from: usize, to: usize) -> bool {
        if !self.has_slips() {
            return false;
        }
        let before = self.slips_before.get_or_init(|| {
            let mut n = vec![0u32; self.end() + 1];
            for at in 0..self.end() {
                n[at + 1] = n[at] + self.edges(at).filter(|&e| self.is_slip(e)).count() as u32;
            }
            n
        });
        before[to] > before[from]
    }

    fn drop_edges(&self, drop: impl Fn(&Self, usize) -> bool) -> SyllableGraph {
        let end = self.end();
        let mut reached = vec![false; end + 1];
        reached[self.start] = true;
        let mut kept = Vec::with_capacity(self.edge_count());
        let mut first = vec![0u32; end + 2];
        for at in 0..=end {
            first[at] = kept.len() as u32;
            if !reached[at] {
                continue;
            }
            for e in self.edges(at) {
                if drop(self, e) {
                    continue;
                }
                kept.push(e);
                reached[self.to(e)] = true;
            }
        }
        first[end + 1] = kept.len() as u32;
        SyllableGraph {
            id: next_id(),
            input: self.input.clone(),
            start: self.start,
            first_edge: first,
            edge_from: kept.iter().map(|&e| self.edge_from[e]).collect(),
            edge_to: kept.iter().map(|&e| self.edge_to[e]).collect(),
            edge_kind: kept.iter().map(|&e| self.edge_kind[e]).collect(),
            edge_matches: kept.iter().map(|&e| self.edge_matches[e]).collect(),
            arena: self.arena.clone(),
            own: self.own.clone(),
            edge_against: self.edge_against.as_ref().map(|a| kept.iter().map(|&e| a[e].clone()).collect()),
            // no slipped edge kept: none, or the graph still had other readings
            edge_slips: None,
            letters_typed: self.letters_typed,
            abbreviations: OnceCell::new(),
            slips_before: OnceCell::new(),
        }
    }

    /// Whether [from]..[to] reads as whole typed syllables (syllables or letters, no abbreviation or slip).
    pub fn reads_whole(&self, from: usize, to: usize) -> bool {
        if from >= to {
            return false;
        }
        let mut ok = vec![false; to + 1];
        ok[from] = true;
        for at in from..to {
            if !ok[at] {
                continue;
            }
            for e in self.edges(at) {
                if self.as_typed(e) && self.to(e) <= to {
                    ok[self.to(e)] = true;
                }
            }
        }
        ok[to]
    }

    fn as_typed(&self, e: usize) -> bool {
        let k = self.kind(e);
        (k == Kind::Syllable || k == Kind::Letter && self.letters_typed) && !self.reads_otherwise(e)
    }

    /// The first position whose edges or input differ from [other]'s: what is read before it is the same in both.
    pub fn same_until(&self, other: &SyllableGraph) -> usize {
        let ends = self.end().min(other.end());
        let mut at = 0;
        while at < ends && self.input[at] == other.input[at] {
            at += 1;
        }
        for p in 0..=at {
            if !self.same_edges(p, other) {
                return p;
            }
        }
        if at == ends && self.end() == other.end() { self.end() + 1 } else { at }
    }

    fn same_edges(&self, position: usize, other: &SyllableGraph) -> bool {
        let mine = self.edges(position);
        let theirs = other.edges(position);
        if mine.len() != theirs.len() {
            return false;
        }
        for (a, b) in mine.zip(theirs) {
            if self.edge_to[a] != other.edge_to[b]
                || self.edge_kind[a] != other.edge_kind[b]
                || self.matches(a) != other.matches(b)
            {
                return false;
            }
            let ta = self.edge_against.as_ref().and_then(|t| t[a].as_ref());
            let tb = other.edge_against.as_ref().and_then(|t| t[b].as_ref());
            let same_taps = match (ta, tb) {
                (None, None) => true,
                (Some(x), Some(y)) => x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| same_bits(*p, *q)),
                _ => false,
            };
            if !same_taps || self.slips(a) != other.slips(b) {
                return false;
            }
        }
        true
    }
}

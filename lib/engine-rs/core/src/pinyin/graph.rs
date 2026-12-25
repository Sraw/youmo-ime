// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::SyllableMatches;
use super::flags::{ABBREV, FIXED, SWAP_IN, SWAP_OUT};
use super::keys::{Meant, Slip, Slips, same_bits};
use crate::data::NO_WORD;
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
// [SyllableGraph::tone] of a syllable marked, no tone's number
const MARKED: i32 = TONES as i32 + 1;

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
    // characters chosen for syllables in the middle: every word over one has it there
    chosen: Arc<[Chosen]>,
    // an aux code follows the last syllable
    last_marked: bool,
}

/// A syllable held as shown: [from]..[to] without the separators after it, read as [kind] and one of [syllables]
/// (None: however it reads), and the character chosen for it.
#[derive(Clone, Debug)]
pub struct Hold {
    pub from: usize,
    pub to: usize,
    pub read: Option<(Kind, Arc<[i32]>)>,
    pub chosen: Option<(Vec<u16>, i32)>,
}

/// A character chosen from [from] to [to], with how many edges may lead there from each place and from there on to
/// each: bit k for k of them.
#[derive(Debug, PartialEq)]
struct Chosen {
    from: usize,
    to: usize,
    text: Vec<u16>,
    word: i32,
    before: Vec<u128>,
    after: Vec<u128>,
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
    // per position, how edges lead there: WHOLE, SWAPPED or both
    reached: Vec<u8>,
}

// a syllable ends there; one whose last key is the next one's first
const WHOLE: u8 = 1;
const SWAPPED: u8 = 2;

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
            reached: vec![0; n + 1],
        };
        let start = skip_separators(input, 0);
        edges.reached[start] = WHOLE;
        for at in 0..=n {
            edges.first_edge[at] = edges.to.len() as u32;
            if at == n || edges.reached[at] == 0 {
                continue;
            }
            let before = edges.to.len();
            walk(at, &mut edges);
            let starts = (before..edges.to.len()).any(|e| edges.fixing(e) & (SWAP_IN | SWAP_OUT) == 0);
            if !starts && edges.reached[at] & WHOLE != 0 {
                edges.add(at, 1, Kind::Raw, Matches::Shared(0));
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
            chosen: Arc::new([]),
            last_marked: false,
        }
    }

    // the shared matches are fixed by none
    fn fixing(&self, e: usize) -> i32 {
        (self.matches[e] as usize).checked_sub(self.arena.len()).map_or(0, |own| self.own[own].fixing())
    }

    /// Whether a syllable whose last key is the next one's first ends at [at].
    pub fn swapped_to(&self, at: usize) -> bool {
        self.reached[at] & SWAPPED != 0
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
        let fixing = if let Matches::Own(m) = &m { m.fixing() } else { 0 };
        // no syllable ends at [at]: only the second of two with keys swapped starts there
        if self.reached[at] == SWAPPED && fixing & SWAP_IN == 0 {
            return;
        }
        self.reached[end] |= if fixing & SWAP_OUT != 0 { SWAPPED } else { WHOLE };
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

    /// Whether a word may start at [at]: not where only a syllable whose last key is the next one's first ends.
    pub fn starts_word(&self, at: usize) -> bool {
        self.edges(at).any(|e| self.matches(e).fixing() & SWAP_IN == 0)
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

    /// The keys [edge] reads as [syllable] means at each place of the input it reads otherwise.
    pub fn meant(&self, edge: usize, syllable: i32) -> Meant {
        let i = self.matches(edge).syllables.iter().position(|&s| s == syllable);
        let Some((slips, i)) = self.slips(edge).zip(i) else { return Meant::new() };
        slips.meant(i, self.edge_text(edge)).into_iter().map(|(at, k)| (self.from(edge) + at, k)).collect()
    }

    /// Where in [edge], and how, a key is read as [syllable] other than as typed.
    pub fn slip(&self, edge: usize, syllable: i32) -> Option<(usize, Slip)> {
        let i = self.matches(edge).syllables.iter().position(|&s| s == syllable)?;
        self.slips(edge).map(|s| s.slip(i))
    }

    /// How [edge] reads [syllable] through a key pressed twice, left out or swapped (flags), and None if not so.
    pub fn fix(&self, edge: usize, syllable: i32) -> Option<i32> {
        let m = self.matches(edge);
        let i = m.syllables.iter().position(|&s| s == syllable)?;
        Some(m.flags[i]).filter(|f| f & FIXED != 0)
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

    /// The last syllable's character is one the decoder is to be asked of, as if a tone followed it.
    pub(crate) fn mark_last(&mut self) {
        self.last_marked = true;
    }

    /// The zhuyin tone typed after [e], 1 to 5, or [MARKED]; 0 for none.
    pub fn tone(&self, e: usize) -> i32 {
        if self.last_marked && self.to(e) == self.end() {
            return MARKED;
        }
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
        let mut reached = vec![0; end + 1];
        reached[self.start] = WHOLE;
        let mut kept = Vec::with_capacity(self.edge_count());
        let mut first = vec![0u32; end + 2];
        for at in 0..=end {
            first[at] = kept.len() as u32;
            if reached[at] == 0 {
                continue;
            }
            for e in self.edges(at) {
                let fixing = self.matches(e).fixing();
                let after = if fixing & SWAP_IN != 0 { SWAPPED } else { WHOLE };
                if reached[at] & after == 0 || drop(self, e) {
                    continue;
                }
                kept.push(e);
                reached[self.to(e)] |= if fixing & SWAP_OUT != 0 { SWAPPED } else { WHOLE };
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
            chosen: self.chosen.clone(),
            last_marked: self.last_marked,
        }
    }

    /// Only the readings with each of [holds] as it is held; None where that reads nothing to the end.
    pub fn held(&self, holds: &[Hold]) -> Option<SyllableGraph> {
        let end_of = |e: usize| self.from(e) + self.edge_text(e).len();
        let over = |e: usize| holds.iter().find(|h| self.from(e) < h.to && end_of(e) > h.from);
        let fits = |e: usize| match over(e) {
            None => true,
            Some(h) => {
                self.from(e) == h.from
                    && end_of(e) == h.to
                    && h.read.as_ref().is_none_or(|(kind, all)| {
                        self.kind(e) == *kind && self.matches(e).syllables.iter().any(|s| all.contains(s))
                    })
            }
        };
        let mut g = self.drop_edges(|_, e| !fits(e));
        g.narrow(self, holds);
        let end = g.end();
        (g.start == end || (0..g.edge_count()).any(|e| g.to(e) == end)).then_some(())?;
        g.chosen = holds
            .iter()
            .filter_map(|h| h.chosen.as_ref().map(|(text, word)| g.chosen_at(h, text.clone(), *word)))
            .collect();
        Some(g)
    }

    // each edge's matches cut to those held, tap places along with them, and slips, which drop_edges leaves in [was]
    fn narrow(&mut self, was: &SyllableGraph, holds: &[Hold]) {
        let mut slips: Vec<Option<Slips>> = Vec::new();
        for e in 0..self.edge_count() {
            let from = self.from(e);
            let old = was
                .edges(from)
                .find(|&o| {
                    was.to(o) == self.to(e)
                        && was.kind(o) == self.kind(e)
                        && was.edge_matches[o] == self.edge_matches[e]
                })
                .expect("an edge kept");
            let old_slips = was.slips(old);
            let read = holds.iter().find(|h| h.from == from).and_then(|h| h.read.as_ref());
            let Some((_, all)) = read else {
                slips.push(old_slips.cloned());
                continue;
            };
            let m = self.matches(e);
            let kept: Vec<usize> = (0..m.len()).filter(|&i| all.contains(&m.syllables[i])).collect();
            if kept.len() == m.len() {
                slips.push(old_slips.cloned());
                continue;
            }
            let cut = SyllableMatches {
                syllables: kept.iter().map(|&i| m.syllables[i]).collect(),
                flags: kept.iter().map(|&i| m.flags[i]).collect(),
            };
            slips.push(old_slips.map(|s| {
                let mut out = Slips::default();
                kept.iter().for_each(|&i| {
                    let (at, slip) = s.slip(i);
                    out.add(s.cost(i), at, slip);
                });
                out
            }));
            if let Some(Some(a)) = self.edge_against.as_mut().map(|a| &mut a[e]) {
                *a = kept.iter().map(|&i| a[i]).collect();
            }
            self.edge_matches[e] = (self.arena.len() + self.own.len()) as u32;
            self.own.push(cut);
        }
        self.edge_slips = slips.iter().any(|s| s.is_some()).then_some(slips);
    }

    fn chosen_at(&self, h: &Hold, text: Vec<u16>, word: i32) -> Chosen {
        let end = self.end();
        let mut before = vec![0u128; end + 1];
        let mut after = vec![0u128; end + 1];
        before[h.from] = 1;
        for at in (0..h.from).rev() {
            before[at] = self.edges(at).filter(|&e| self.to(e) <= h.from).fold(0, |m, e| m | before[self.to(e)] << 1);
        }
        let to = skip_separators(&self.input, h.to);
        after[to] = 1;
        for at in to..end {
            for e in self.edges(at) {
                after[self.to(e)] |= after[at] << 1;
            }
        }
        Chosen { from: h.from, to, text, word, before, after }
    }

    pub fn has_chosen(&self) -> bool {
        !self.chosen.is_empty()
    }

    /// The word of the character chosen from [at] on, and where it ends.
    pub fn chosen_from(&self, at: usize) -> Option<(usize, i32)> {
        self.chosen.iter().find(|c| c.from == at).map(|c| (c.to, c.word))
    }

    /// The character chosen over [from]..[to] that is no word: a phrase of the user's own.
    pub fn phrase_over(&self, from: usize, to: usize) -> Option<&[u16]> {
        self.chosen.iter().find(|c| c.from == from && c.to == to && c.word == NO_WORD).map(|c| &c.text[..])
    }

    /// Whether a character is chosen anywhere in [from]..[to].
    pub fn over_chosen(&self, from: usize, to: usize) -> bool {
        self.chosen.iter().any(|c| from < c.to && to > c.from)
    }

    /// Whether [text], a character a syllable, has over [from]..[to] each character chosen where its syllable is.
    pub fn agrees(&self, from: usize, to: usize, text: &[u16]) -> bool {
        self.chosen.iter().filter(|c| from < c.to && to > c.from).all(|c| {
            let characters: Vec<char> = char::decode_utf16(text.iter().copied()).filter_map(Result::ok).collect();
            let n = characters.len();
            let bit = |m: u128, k: usize| k < 128 && m >> k & 1 == 1;
            (0..n).any(|k| {
                bit(c.before[from], k)
                    && bit(c.after[to], n - 1 - k)
                    && characters[k].encode_utf16(&mut [0; 2])[..] == c.text[..]
            })
        })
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
        // the first character chosen that is not the same: a word before it may be over it too
        let same = |(a, b): &(&Chosen, &Chosen)| (a.from, a.to, a.word) == (b.from, b.to, b.word) && a.text == b.text;
        let n = self.chosen.iter().zip(other.chosen.iter()).take_while(same).count();
        let chosen = [&self.chosen, &other.chosen].iter().filter_map(|c| c.get(n)).map(|c| c.from).min();
        let ends = self.end().min(other.end()).min(chosen.unwrap_or(usize::MAX));
        let mut at = 0;
        while at < ends && self.input[at] == other.input[at] {
            at += 1;
        }
        for p in 0..=at {
            if !self.same_edges(p, other) {
                return p;
            }
        }
        if chosen.is_none() && at == ends && self.end() == other.end() { self.end() + 1 } else { at }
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

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 纠错 besides keys tapped off-centre: a key pressed twice, a key left out, two neighbouring keys swapped. Each edge
//! holds one of them; a word one at most ([`goes_on`](super::flags::goes_on)).

use super::flags::{FIXED, FUZZY, NEIGHBOUR, SWAP_IN, SWAP_OUT, TYPO};
use super::graph::{GraphEdges, Kind, Matches};
use super::keys::{Slip, Slips};
use super::spelling_index::keep_best;
use super::{SyllableMatches, Typed};
use std::collections::{BTreeMap, HashMap};

/// Which are read; none by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Corrections {
    pub twice: bool,
    pub missed: bool,
    pub swapped: bool,
}

impl Corrections {
    pub fn any(self) -> bool {
        self.twice || self.missed || self.swapped
    }
}

/// What each costs (log10): the least by halves that turns none of 2,090 sentences typed without a mistake wrong, with the
/// sentence model and without, but one with it on 拼音 14 keys: a key left out would have to cost -7, and read little.
#[derive(Clone, Copy)]
pub(super) struct Costs {
    pub twice: f32,
    pub missed: f32,
    pub swapped: f32,
    /// More for a key left out or two swapped where the keys spell as typed.
    pub legal: f32,
    /// More for a second press that is a syllable of its own: jiao o.
    pub alone: f32,
}

pub(super) const FULL: Costs = Costs { twice: -4.0, missed: -4.0, swapped: -4.5, legal: -1.0, alone: -3.0 };
// any two keys swapped are most often a syllable as well
pub(super) const SHUANGPIN: Costs = Costs { twice: -4.0, missed: -4.0, swapped: -6.0, legal: 0.0, alone: 0.0 };

/// What keys one short of a syllable's may be: each syllable, and the key left out before which place.
#[derive(Debug, Default)]
pub(super) struct Short {
    matches: SyllableMatches,
    left_out: Vec<(usize, u16)>,
}

pub(super) type Shorts = HashMap<Vec<u16>, Short>;

/// Every key string one key short of one of [all].
pub(super) fn one_short<'a>(all: impl Iterator<Item = (Vec<u16>, &'a SyllableMatches)>) -> Shorts {
    // sorted, as a syllable's first way is kept
    let mut all: Vec<(Vec<u16>, &SyllableMatches)> = all.collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    // flags and what was left out, by syllable
    type Kept = (BTreeMap<i32, i32>, HashMap<i32, (usize, u16)>);
    let mut out: HashMap<Vec<u16>, Kept> = HashMap::new();
    for (keys, m) in all {
        for i in 0..keys.len() {
            let mut short = keys.clone();
            let key = short.remove(i);
            let (to, left_out) = out.entry(short).or_default();
            for j in 0..m.len() {
                let s = m.syllables[j];
                if to.get(&s).is_none_or(|&f| m.flags[j] < f) {
                    left_out.insert(s, (i, key));
                }
                keep_best(to, s, m.flags[j]);
            }
        }
    }
    out.into_iter()
        .map(|(k, (m, left_out))| {
            let left_out = m.keys().map(|s| left_out[s]).collect();
            (k, Short { matches: SyllableMatches::of(&m), left_out })
        })
        .collect()
}

/// How a segmenter reads keys.
pub(super) struct Reads<'a> {
    pub on: Corrections,
    pub costs: Costs,
    pub key: &'a dyn Fn(u16) -> bool,
    pub exact: &'a dyn Fn(&[u16]) -> Option<&'a SyllableMatches>,
    pub short: &'a dyn Fn(&[u16]) -> Option<&'a Short>,
    /// Whether a key alone is a syllable.
    pub alone: &'a dyn Fn(u16) -> bool,
    /// 双拼: two keys a syllable.
    pub pairs: bool,
}

// each syllable's cheapest: cost, slip, flags
#[derive(Default)]
struct Best(BTreeMap<i32, (f32, usize, Slip, i32)>);

impl Best {
    fn put(&mut self, m: &SyllableMatches, i: usize, full: Option<&SyllableMatches>, cost: f32, at: usize, slip: Slip) {
        let s = m.syllables[i];
        if full.is_some_and(|f| f.index_of(s) >= 0) || m.flags[i] & TYPO != 0 {
            return;
        }
        if self.0.get(&s).is_none_or(|b| cost > b.0) {
            self.0.insert(s, (cost, at, slip, m.flags[i] & FUZZY | NEIGHBOUR | FIXED));
        }
    }

    fn put_all(&mut self, m: &SyllableMatches, full: Option<&SyllableMatches>, cost: f32, at: usize, slip: Slip) {
        (0..m.len()).for_each(|i| self.put(m, i, full, cost, at, slip));
    }

    fn edge(self, at: usize, length: usize, flags: i32, edges: &mut GraphEdges) {
        if self.0.is_empty() {
            return;
        }
        let mut slips = Slips::default();
        let mut m = SyllableMatches::default();
        for (s, (cost, place, slip, f)) in self.0 {
            slips.add(cost, place, slip);
            m.syllables.push(s);
            m.flags.push(f | flags);
        }
        edges.add_with(at, length, Kind::Syllable, Matches::Own(m), None, Some(slips));
    }
}

// a syllable's keys at most, one of them pressed twice
const MOST: usize = 7;

fn copy(keys: &[u16]) -> [u16; MOST] {
    let mut out = [0; MOST];
    out[..keys.len()].copy_from_slice(keys);
    out
}

/// Adds edges from [at] of what the keys spell with one of [Reads::on]; only keys typed by hand.
pub(super) fn corrected(input: &[u16], at: usize, typed: &Typed, r: &Reads, edges: &mut GraphEdges) {
    let Some(by_hand) = typed.by_hand.filter(|_| r.on.any()) else { return };
    let (on, c) = (r.on, &r.costs);
    let key = |i: usize| i < input.len() && by_hand[i] && (r.key)(input[i]);
    let most = if r.pairs { 3 } else { MOST };
    let run = (at..at + most + 1).take_while(|&i| key(i)).count();
    // 双拼's keys go by twos: past one too many or too few they would read as anything
    let even = !r.pairs || (0..at).rev().take_while(|&i| key(i)).count() % 2 == 0;
    for n in 1..=run.min(most) {
        let keys = &input[at..at + n];
        let full = (r.exact)(keys);
        let legal = if full.is_some() { c.legal } else { 0.0 };
        let mut best = Best::default();
        if on.twice && even && n > if r.pairs { 2 } else { 1 } {
            // of three alike the second stands for the third
            for i in (1..n).filter(|&i| keys[i] == keys[i - 1] && (i < 2 || keys[i - 2] != keys[i])) {
                let mut once = copy(keys);
                once.copy_within(i + 1..n, i);
                if let Some(m) = (r.exact)(&once[..n - 1]) {
                    let alone = (r.alone)(keys[i]) && (r.exact)(&keys[..i]).is_some();
                    best.put_all(m, full, c.twice + if alone { c.alone } else { 0.0 }, i, Slip::Twice);
                }
            }
        }
        // the last syllable is still being typed
        let goes_on = at + n < input.len() || typed.goes_on;
        let some_left = if r.pairs { n == 1 } else { (2..=5).contains(&n) };
        if on.missed
            && even
            && some_left
            && goes_on
            && let Some(s) = (r.short)(keys)
        {
            for (i, &(place, key)) in s.left_out.iter().enumerate() {
                best.put(&s.matches, i, full, c.missed + legal, place, Slip::Missed(key));
            }
        }
        let swaps = on.swapped && if r.pairs { n == 2 } else { n <= 6 };
        if swaps {
            for i in (1..n).filter(|&i| keys[i] != keys[i - 1]) {
                let mut other = copy(keys);
                other.swap(i, i - 1);
                if let Some(m) = (r.exact)(&other[..n]) {
                    best.put_all(m, full, c.swapped + legal, i - 1, Slip::Swapped);
                }
            }
        }
        best.edge(at, n, 0, edges);
        if !swaps {
            continue;
        }
        // over two syllables of a word: this one's last key is the one after it, that one's first the one before it
        if n < run && input[at + n] != keys[n - 1] {
            let mut other = copy(keys);
            other[n - 1] = input[at + n];
            if let Some(m) = (r.exact)(&other[..n]) {
                let mut best = Best::default();
                best.put_all(m, None, c.swapped, n - 1, Slip::Key(input[at + n]));
                best.edge(at, n, SWAP_OUT, edges);
            }
        }
        if edges.swapped_to(at) && key(at - 1) && input[at - 1] != keys[0] {
            let mut other = copy(keys);
            other[0] = input[at - 1];
            if let Some(m) = (r.exact)(&other[..n]) {
                let mut best = Best::default();
                best.put_all(m, None, 0.0, 0, Slip::Key(input[at - 1]));
                best.edge(at, n, SWAP_IN, edges);
            }
        }
    }
}

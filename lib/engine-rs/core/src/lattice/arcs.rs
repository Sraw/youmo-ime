// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::path::Path;
use crate::pinyin::flags::FIXED;
use std::rc::Rc;

// [Lattice::flags] bits
/// Over a syllable typed short (no user counts).
pub(super) const SHORT: i32 = 1;
/// A start-only word: never a path.
pub(super) const START_ONLY: i32 = 2;
/// Over a lone 双拼 key read as an initial.
pub(super) const ALONE: i32 = 4;
/// Over a key read as its neighbour.
pub(super) const SLIPPED: i32 = 8;
/// Over a key pressed twice, one left out or two swapped.
pub(super) const CORRECTED: i32 = 16;

/// Arcs grouped by start, each group in end order (`Lattice`), with what collecting each position read, so the
/// next build can keep what a key did not change.
#[derive(Default)]
pub(super) struct Lattice {
    pub start: Vec<u32>,
    pub to: Vec<u32>,
    /// NO_WORD for input kept as typed.
    pub word: Vec<i32>,
    /// The word the model scores: word, or a longer one it starts.
    pub scored: Vec<i32>,
    pub cost: Vec<f32>,
    pub flags: Vec<i32>,
    // per position: the furthest position collecting read edges of, and the furthest those went
    reach_read: Vec<u32>,
    reach_to: Vec<u32>,
    // per position: its arcs were copied from the last decode, so equal without comparing
    copied: Vec<bool>,
    // per position: its collecting's steps onto its cross_from or past, in order
    crossings: Vec<Option<Rc<Crossings>>>,
    cross_from: Vec<u32>,
    // whether arcs added now are over a mid-input 简拼 or a slip
    alone: bool,
    slipped: bool,
    corrected: bool,
    // twice an end, and one more over a correction
    ends: Vec<u32>,
    copy: Vec<(u32, i32, i32, f32, i32)>,
}

impl Lattice {
    pub fn size(&self) -> usize {
        self.to.len()
    }

    pub fn copied_at(&self, at: usize) -> bool {
        self.copied[at]
    }

    /// Of the arcs from [from] on, the first end before [end] that differs from [last]; [end] for none.
    pub fn same_until(&self, last: &Lattice, from: usize, end: usize) -> usize {
        let mut until = end;
        let mut at = from;
        while at < until {
            if self.copied[at] {
                at += 1;
                continue;
            }
            let (mut a, mut b) = (last.start[at] as usize, self.start[at] as usize);
            let (a_end, b_end) = (last.start[at + 1] as usize, self.start[at + 1] as usize);
            while a < a_end && b < b_end && last.same(a, self, b) {
                a += 1;
                b += 1;
            }
            // the groups differ from here; sorted by end, every arc ending before the first of these is in place
            for &to in last.to[a..a_end].iter().chain(&self.to[b..b_end]) {
                until = until.min(to as usize);
            }
            at += 1;
        }
        until
    }

    /// Marks arcs added from now on as [path] is: over a lone key, over a slip.
    #[inline]
    pub fn mark(&mut self, path: &Path) {
        self.alone = path.alone > 0;
        self.slipped = path.abbreviated > path.alone;
        self.corrected = path.fixed & FIXED != 0;
    }

    pub fn clear(&mut self, end: usize) {
        if self.start.len() < end + 2 {
            self.start = vec![0; end + 2];
            self.ends = vec![0; 2 * (end + 2)];
            self.reach_read = vec![0; end + 2];
            self.reach_to = vec![0; end + 2];
            self.copied = vec![false; end + 2];
            self.crossings = vec![None; end + 2];
            self.cross_from = vec![0; end + 2];
        }
        self.copied[..end + 2].fill(false);
        self.crossings[..end + 2].fill(None);
        self.to.clear();
        self.word.clear();
        self.scored.clear();
        self.cost.clear();
        self.flags.clear();
    }

    // corrected ones last of an end's: by then the beam there is most often full of better, and they are not scored
    fn order(to: u32, flags: i32) -> usize {
        2 * to as usize + usize::from(flags & CORRECTED != 0)
    }

    /// Stably orders the arcs from [first] on, none ending past [end], by end.
    pub fn sort_by_end(&mut self, first: usize, end: usize) {
        let size = self.size();
        let order = |a: usize| Self::order(self.to[a], self.flags[a]);
        if (first + 1..size).all(|a| order(a) >= order(a - 1)) {
            return;
        }
        self.copy.clear();
        for a in first..size {
            self.copy.push((self.to[a], self.word[a], self.scored[a], self.cost[a], self.flags[a]));
        }
        self.ends[..2 * (end + 1)].fill(0);
        for a in first..size {
            self.ends[Self::order(self.to[a], self.flags[a])] += 1;
        }
        let mut next = first as u32;
        for ends in &mut self.ends[..2 * (end + 1)] {
            let c = *ends;
            *ends = next;
            next += c;
        }
        for &(to, word, scored, cost, flags) in &self.copy {
            let slot = &mut self.ends[Self::order(to, flags)];
            let a = *slot as usize;
            *slot += 1;
            self.to[a] = to;
            self.word[a] = word;
            self.scored[a] = scored;
            self.cost[a] = cost;
            self.flags[a] = flags;
        }
    }

    /// Leaves out the arcs from [first] on that [keep] refuses.
    pub fn retain(&mut self, first: usize, keep: impl Fn(&Self, usize) -> bool) {
        let mut n = first;
        for a in first..self.size() {
            if keep(self, a) {
                self.to[n] = self.to[a];
                self.word[n] = self.word[a];
                self.scored[n] = self.scored[a];
                self.cost[n] = self.cost[a];
                self.flags[n] = self.flags[a];
                n += 1;
            }
        }
        self.to.truncate(n);
        self.word.truncate(n);
        self.scored.truncate(n);
        self.cost.truncate(n);
        self.flags.truncate(n);
    }

    #[inline]
    pub fn add(&mut self, to: usize, word: i32, cost: f32, scored: i32, short: bool, start_only: bool) {
        self.to.push(to as u32);
        self.word.push(word);
        self.scored.push(scored);
        self.cost.push(cost);
        self.flags.push(
            (if short { SHORT } else { 0 })
                | (if start_only { START_ONLY } else { 0 })
                | (if self.alone { ALONE } else { 0 })
                | (if self.slipped { SLIPPED } else { 0 })
                | (if self.corrected { CORRECTED } else { 0 }),
        );
    }

    pub fn reached(&mut self, at: usize, read: usize, to: usize) {
        self.reach_read[at] = read as u32;
        self.reach_to[at] = to as u32;
        self.copied[at] = false;
    }

    /// Whether the arcs from [at] were collected reading only edges before [changed]: then the new graph has them
    /// too. An edge to [changed] counts only if it is the end of both graphs or of neither.
    pub fn read_before(&self, at: usize, changed: usize, was_end: bool, is_end: bool) -> bool {
        // [at] first: past the last graph's end this lattice has nothing
        at < changed && {
            let (read, to) = (self.reach_read[at] as usize, self.reach_to[at] as usize);
            read < changed && (to < changed || to == changed && was_end == is_end)
        }
    }

    /// Adds [other]'s arcs from [at], with what collecting them read.
    pub fn copy_from(&mut self, other: &Lattice, at: usize) {
        let (from, until) = (other.start[at] as usize, other.start[at + 1] as usize);
        self.extend_from(other, from, until);
        self.reached(at, other.reach_read[at] as usize, other.reach_to[at] as usize);
        self.copied[at] = true;
        self.crossings[at] = other.crossings[at].clone();
        self.cross_from[at] = other.cross_from[at];
    }

    /// Adds [other]'s arcs from [at] ending before [end]: a prefix, as they are in end order.
    pub fn copy_ending_before(&mut self, other: &Lattice, at: usize, end: usize) {
        let from = other.start[at] as usize;
        let until = other.first_ending_at(at, end);
        self.extend_from(other, from, until);
    }

    fn extend_from(&mut self, other: &Lattice, from: usize, until: usize) {
        self.to.extend_from_slice(&other.to[from..until]);
        self.word.extend_from_slice(&other.word[from..until]);
        self.scored.extend_from_slice(&other.scored[from..until]);
        self.cost.extend_from_slice(&other.cost[from..until]);
        self.flags.extend_from_slice(&other.flags[from..until]);
    }

    /// The first arc from [at] ending at [end] or past.
    #[inline]
    pub fn first_ending_at(&self, at: usize, end: usize) -> usize {
        let (mut lo, mut hi) = (self.start[at] as usize, self.start[at + 1] as usize);
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if (self.to[mid] as usize) < end { lo = mid + 1 } else { hi = mid }
        }
        lo
    }

    pub fn read_from(&self, at: usize) -> usize {
        self.reach_read[at] as usize
    }

    pub fn read_to(&self, at: usize) -> usize {
        self.reach_to[at] as usize
    }

    /// Keeps a copy of the steps from [at] onto [from] or past.
    pub fn crossed(&mut self, at: usize, from: usize, steps: &Crossings) {
        self.cross_from[at] = from.min(u32::MAX as usize) as u32;
        self.crossings[at] = if from == usize::MAX { None } else { Some(Rc::new(steps.clone())) };
    }

    /// Collecting can continue from [at]'s kept steps after a change at [changed].
    pub fn goes_on_from(&self, at: usize, changed: usize) -> bool {
        at < changed && self.crossings[at].is_some() && (self.cross_from[at] as usize) <= changed
    }

    pub fn crossings(&self, at: usize) -> Option<Rc<Crossings>> {
        self.crossings[at].clone()
    }

    pub fn same(&self, arc: usize, other: &Lattice, other_arc: usize) -> bool {
        self.to[arc] == other.to[other_arc]
            && self.word[arc] == other.word[other_arc]
            && self.scored[arc] == other.scored[other_arc]
            && self.cost[arc] == other.cost[other_arc]
            && self.flags[arc] == other.flags[other_arc]
    }
}

/// [LatticeBuilder::collect] steps, each step's arguments (`Crossings`).
#[derive(Clone, Default)]
pub(super) struct Crossings {
    steps: Vec<Crossing>,
}

#[derive(Clone, Copy)]
pub(super) struct Crossing {
    pub from: usize,
    pub edge: usize,
    pub matched: usize,
    pub node: i32,
    pub user_node: i32,
    pub merged_node: i32,
    pub cost: f32,
    pub short: bool,
    pub abbreviated: i32,
}

impl Crossings {
    pub fn clear(&mut self) {
        self.steps.clear();
    }

    pub fn add(&mut self, step: Crossing) {
        self.steps.push(step);
    }

    pub fn steps(&self) -> &[Crossing] {
        &self.steps
    }
}

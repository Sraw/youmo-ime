// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

/// An arc reads only part of a syllable or an initial.
pub(super) const SHORT: i32 = 1;
/// An arc only the first words read, never a path (none are made yet: user words' kind).
pub(super) const START_ONLY: i32 = 2;

/// Words over the graph (`Lattice.Arcs`): arcs from each position, by where they end, as columns.
#[derive(Default)]
pub(super) struct Arcs {
    pub start: Vec<u32>,
    pub to: Vec<u32>,
    pub word: Vec<i32>,
    /// The word the model scores: [word] itself, or the longer word a look-ahead stands for.
    pub scored: Vec<i32>,
    pub cost: Vec<f32>,
    pub flags: Vec<i32>,
    ends: Vec<u32>,
    copy: Vec<(u32, i32, i32, f32, i32)>,
}

impl Arcs {
    pub fn clear(&mut self, end: usize) {
        if self.start.len() < end + 2 {
            self.start.resize(end + 2, 0);
            self.ends.resize(end + 2, 0);
        }
        self.to.clear();
        self.word.clear();
        self.scored.clear();
        self.cost.clear();
        self.flags.clear();
    }

    #[inline]
    pub fn add(&mut self, to: usize, word: i32, cost: f32, scored: i32, short: bool) {
        self.to.push(to as u32);
        self.word.push(word);
        self.scored.push(scored);
        self.cost.push(cost);
        self.flags.push(if short { SHORT } else { 0 });
    }

    pub fn size(&self) -> usize {
        self.to.len()
    }

    /// A stable counting sort of the arcs from [first] on by where they end.
    pub fn sort_by_end(&mut self, first: usize, end: usize) {
        let size = self.size();
        if (first + 1..size).all(|a| self.to[a] >= self.to[a - 1]) {
            return;
        }
        self.copy.clear();
        for a in first..size {
            self.copy.push((self.to[a], self.word[a], self.scored[a], self.cost[a], self.flags[a]));
        }
        self.ends[..=end].fill(0);
        for a in first..size {
            self.ends[self.to[a] as usize] += 1;
        }
        let mut next = first as u32;
        for q in 0..=end {
            let c = self.ends[q];
            self.ends[q] = next;
            next += c;
        }
        for &(to, word, scored, cost, flags) in &self.copy {
            let a = self.ends[to as usize] as usize;
            self.ends[to as usize] += 1;
            self.to[a] = to;
            self.word[a] = word;
            self.scored[a] = scored;
            self.cost[a] = cost;
            self.flags[a] = flags;
        }
    }

    /// The first arc from [at] that ends at [end] or later.
    #[inline]
    pub fn first_ending_at(&self, at: usize, end: usize) -> usize {
        let (mut lo, mut hi) = (self.start[at] as usize, self.start[at + 1] as usize);
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if (self.to[mid] as usize) < end { lo = mid + 1 } else { hi = mid }
        }
        lo
    }
}

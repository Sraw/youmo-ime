// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::lattice::StartWords;
use crate::learn::ImportedWords;
use std::cmp::Ordering;

/// The imported words (but those [skip] says) by syllables, packed for 100 000 (`ImportTrie`): places sorted by
/// syllables, nodes in arrays; rebuilt whole as words change, since they change in batches.
pub struct ImportTrie {
    base: i32,
    // a shorter reading before the longer ones it starts
    sorted: Vec<i32>,
    first_child_of: Vec<i32>,
    child_counts: Vec<i32>,
    syllable_of: Vec<i32>,
    word_from: Vec<i32>,
    word_counts: Vec<i32>,
}

fn compare(imports: &ImportedWords, a: i32, b: i32) -> Ordering {
    let (sa, sb) = (imports.syllables(a as usize), imports.syllables(b as usize));
    for i in 0..sa.len().min(sb.len()) {
        let c = sa[i].cmp(&sb[i]);
        if c != Ordering::Equal {
            return c;
        }
    }
    sa.len().cmp(&sb.len())
}

impl ImportTrie {
    pub fn new(imports: &ImportedWords, base: i32, skip: &dyn Fn(i32) -> bool) -> Self {
        let mut sorted: Vec<i32> = (0..imports.places() as i32).filter(|&p| imports.has(p) && !skip(p)).collect();
        // stable, as Kotlin's sortedWith
        sorted.sort_by(|&a, &b| compare(imports, a, b));
        let mut t = ImportTrie {
            base,
            sorted,
            first_child_of: Vec::new(),
            child_counts: Vec::new(),
            syllable_of: Vec::new(),
            word_from: Vec::new(),
            word_counts: Vec::new(),
        };
        t.build(imports);
        t
    }

    // breadth first: a node's children made together, so they are a run
    fn build(&mut self, imports: &ImportedWords) {
        let length = |p: i32| imports.syllables(p as usize).len();
        let syllable = |p: i32, at: usize| imports.syllables(p as usize)[at];
        let mut syllables = 1;
        for &p in &self.sorted {
            syllables += length(p);
        }
        let mut first_child_of = vec![0; syllables];
        let mut child_counts = vec![0; syllables];
        let mut syllable_of = vec![0; syllables];
        let mut word_from = vec![0; syllables];
        let mut word_counts = vec![0; syllables];
        let mut lo = vec![0usize; syllables];
        let mut hi = vec![0usize; syllables];
        let mut depth_of = vec![0usize; syllables];
        let mut nodes = 1;
        hi[0] = self.sorted.len();
        let mut node = 0;
        while node < nodes {
            let depth = depth_of[node];
            let mut i = lo[node];
            while i < hi[node] && length(self.sorted[i]) == depth {
                i += 1;
            }
            word_from[node] = lo[node] as i32;
            word_counts[node] = (i - lo[node]) as i32;
            first_child_of[node] = nodes as i32;
            while i < hi[node] {
                let s = syllable(self.sorted[i], depth);
                let mut j = i;
                while j < hi[node] && syllable(self.sorted[j], depth) == s {
                    j += 1;
                }
                syllable_of[nodes] = s;
                lo[nodes] = i;
                hi[nodes] = j;
                depth_of[nodes] = depth + 1;
                nodes += 1;
                i = j;
            }
            child_counts[node] = nodes as i32 - first_child_of[node];
            node += 1;
        }
        // sized for every syllable, used only up to `nodes`: give the rest back, as Kotlin's copyOf does
        for v in [&mut first_child_of, &mut child_counts, &mut syllable_of, &mut word_from, &mut word_counts] {
            v.truncate(nodes);
            v.shrink_to_fit();
        }
        self.first_child_of = first_child_of;
        self.child_counts = child_counts;
        self.syllable_of = syllable_of;
        self.word_from = word_from;
        self.word_counts = word_counts;
    }
}

impl StartWords for ImportTrie {
    fn child(&self, node: i32, syllable: i32) -> i32 {
        let mut low = self.first_child_of[node as usize];
        let mut high = low + self.child_counts[node as usize] - 1;
        while low <= high {
            let mid = ((low + high) as u32 >> 1) as i32;
            let s = self.syllable_of[mid as usize];
            if s < syllable {
                low = mid + 1;
            } else if s > syllable {
                high = mid - 1;
            } else {
                return mid;
            }
        }
        -1
    }

    fn first_child(&self, node: i32) -> i32 {
        self.first_child_of[node as usize]
    }

    fn child_count(&self, node: i32) -> i32 {
        self.child_counts[node as usize]
    }

    fn syllable(&self, node: i32) -> i32 {
        self.syllable_of[node as usize]
    }

    fn word_count(&self, node: i32) -> i32 {
        self.word_counts[node as usize]
    }

    fn word(&self, node: i32, index: i32) -> i32 {
        self.base + self.sorted[(self.word_from[node as usize] + index) as usize]
    }
}

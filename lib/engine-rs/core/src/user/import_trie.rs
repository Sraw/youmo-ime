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
        self.syllable_of.push(0);
        // each node's words in `sorted`, and its depth; grown with the nodes: room for every syllable was 13 MB
        let mut runs: Vec<(u32, u32, u32)> = vec![(0, self.sorted.len() as u32, 0)];
        let mut node = 0;
        while node < runs.len() {
            let (lo, hi, depth) = runs[node];
            let (lo, hi) = (lo as usize, hi as usize);
            let mut i = lo;
            while i < hi && length(self.sorted[i]) == depth as usize {
                i += 1;
            }
            self.word_from.push(lo as i32);
            self.word_counts.push((i - lo) as i32);
            let first_child = runs.len();
            self.first_child_of.push(first_child as i32);
            while i < hi {
                let s = syllable(self.sorted[i], depth as usize);
                let mut j = i;
                while j < hi && syllable(self.sorted[j], depth as usize) == s {
                    j += 1;
                }
                self.syllable_of.push(s);
                runs.push((i as u32, j as u32, depth + 1));
                i = j;
            }
            self.child_counts.push((runs.len() - first_child) as i32);
            node += 1;
        }
        drop(runs);
        for v in [
            &mut self.first_child_of,
            &mut self.child_counts,
            &mut self.syllable_of,
            &mut self.word_from,
            &mut self.word_counts,
        ] {
            v.shrink_to_fit();
        }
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

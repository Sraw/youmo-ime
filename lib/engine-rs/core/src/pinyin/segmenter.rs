// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::graph::{Kind, SEPARATOR, SyllableGraph, skip_separators};
use super::spelling_index::SpellingIndex;

const VOWELS: &[u16] = &[b'a' as u16, b'e' as u16, b'i' as u16, b'o' as u16, b'u' as u16, b'v' as u16];

/// Full pinyin's segmenter (`engine/pinyin/PinyinSegmenter.kt`) without fuzzy pairs, slips onto neighbour keys or
/// Latin words: every syllable, initial and syllable still being typed from each reachable position.
pub struct PinyinSegmenter {
    index: SpellingIndex,
}

impl Default for PinyinSegmenter {
    fn default() -> Self {
        Self::new()
    }
}

struct Edges<'g> {
    input: &'g [u16],
    to: Vec<u32>,
    kind: Vec<Kind>,
    matches: Vec<u32>,
}

impl Edges<'_> {
    fn add(&mut self, at: usize, length: usize, kind: Kind, m: u32) {
        self.to.push(skip_separators(self.input, at + length) as u32);
        self.kind.push(kind);
        self.matches.push(m);
    }
}

impl PinyinSegmenter {
    /// `PinyinSegmenter()`: typos read (zhagn as zhang).
    pub fn new() -> Self {
        Self::with_typos(true)
    }

    pub fn with_typos(typos: bool) -> Self {
        PinyinSegmenter { index: SpellingIndex::new(typos) }
    }

    pub fn segment(&self, input: &str) -> SyllableGraph<'_> {
        self.segment_utf16(&input.encode_utf16().collect::<Vec<_>>())
    }

    /// `GraphEdges.build`: where no edge starts at a reachable position, one unit is kept as typed.
    pub fn segment_utf16(&self, input: &[u16]) -> SyllableGraph<'_> {
        let n = input.len();
        let mut edges = Edges { input, to: Vec::new(), kind: Vec::new(), matches: Vec::new() };
        let mut first_edge = vec![0u32; n + 2];
        let start = skip_separators(input, 0);
        let mut reachable = vec![false; n + 1];
        reachable[start] = true;
        for at in 0..=n {
            first_edge[at] = edges.to.len() as u32;
            if at == n || !reachable[at] {
                continue;
            }
            let before = edges.to.len();
            self.walk(input, at, &mut edges);
            if edges.to.len() == before {
                edges.add(at, 1, Kind::Raw, 0);
            }
            for e in before..edges.to.len() {
                reachable[edges.to[e] as usize] = true;
            }
        }
        first_edge[n + 1] = edges.to.len() as u32;
        SyllableGraph {
            input: input.to_vec(),
            start,
            first_edge,
            edge_to: edges.to,
            edge_kind: edges.kind,
            edge_matches: edges.matches,
            arena: &self.index.arena,
        }
    }

    fn walk(&self, input: &[u16], at: usize, edges: &mut Edges) {
        let index = &self.index;
        let mut node = SpellingIndex::ROOT;
        let mut longest_syllable = 0;
        let mut initial = 0;
        let mut initial_matches = 0u32;
        let mut shorter = 0u32;
        let mut shorter_length = 0;
        let mut length = 0;
        while at + length < input.len() {
            let c = input[at + length];
            node = if c < 0x80 { index.child(node, c as u8) } else { -1 };
            if node < 0 {
                break;
            }
            length += 1;
            let full = index.matches(node);
            if full != 0 {
                edges.add(at, length, Kind::Syllable, full);
                longest_syllable = length;
            }
            let alone = index.initial(node);
            let more = index.extensions(node);
            if alone != 0 {
                shorter = initial_matches;
                shorter_length = initial;
                initial = length;
                initial_matches = alone;
            } else if more != 0 && may_go_on(input, at + length, full == 0) {
                let kind = if full != 0 && index.of(full).any_whole() { Kind::Extended } else { Kind::Partial };
                edges.add(at, length, kind, more);
            }
        }
        if initial_matches != 0 && (longest_syllable <= initial || before_consonant(input, at, initial)) {
            edges.add(at, initial, Kind::Initial, initial_matches);
            if shorter != 0 && longest_syllable <= initial && !starts_syllable(input, at + initial) {
                edges.add(at, shorter_length, Kind::Initial, shorter);
            }
        }
    }
}

/// What precedes a vowel starts a syllable, not an initial alone.
fn starts_syllable(input: &[u16], at: usize) -> bool {
    at < input.len() && VOWELS.contains(&input[at])
}

fn before_consonant(input: &[u16], at: usize, length: usize) -> bool {
    !VOWELS.contains(&input[at]) && !VOWELS.contains(&input[at + length])
}

/// Text ending at [at] may still grow: at the input's end, or before a separator if [unfinished].
fn may_go_on(input: &[u16], at: usize, unfinished: bool) -> bool {
    at == input.len() || unfinished && input[at] == SEPARATOR
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pinyin::syllables;

    fn edges(g: &SyllableGraph, at: usize) -> Vec<String> {
        g.edges(at)
            .map(|e| {
                let m = g.matches(e);
                let first = m.syllables.first().map(|&s| syllables().spelling(s)).unwrap_or("-");
                format!("{:?}>{}:{}+{}", g.kind(e), g.to(e), first, m.len().saturating_sub(1))
            })
            .collect()
    }

    #[test]
    fn reads_syllables_initials_and_partials() {
        let s = PinyinSegmenter::new();
        let g = s.segment("xian");
        assert!(edges(&g, 0).iter().any(|e| e.starts_with("Syllable>4:xian")));
        assert!(edges(&g, 0).iter().any(|e| e.starts_with("Syllable>2:xi")));
        assert!(edges(&g, 0).iter().any(|e| e.starts_with("Extended>4")));
        let g = s.segment("zh");
        assert!(edges(&g, 0).iter().any(|e| e.starts_with("Initial>2")));
        let g = s.segment("xi'an");
        assert_eq!(g.to(g.edges(0).start), 3);
        let g = s.segment("i1");
        assert_eq!(edges(&g, 0), ["Raw>1:-+0"]);
        assert_eq!(g.text(0, 1), [b'i' as u16]);
    }
}

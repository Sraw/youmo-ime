// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

/// How an edge reads what it spans (`SyllableGraph.Kind`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Whole syllables, exactly or through a typo.
    Syllable,
    /// An initial on its own (简拼): `zh` for any syllable starting with it.
    Initial,
    /// A syllable still being typed at the input's end or before a separator: `zho`.
    Partial,
    /// A whole syllable read as the start of a longer one: `xian` toward xiang.
    Extended,
    /// No pinyin (`i`, a digit): kept as typed.
    Raw,
}

/// Separates syllables where the user typed it: `xi'an`.
pub const SEPARATOR: u16 = b'\'' as u16;

pub(crate) fn skip_separators(input: &[u16], at: usize) -> usize {
    let mut i = at;
    while i < input.len() && input[i] == SEPARATOR {
        i += 1;
    }
    i
}

/// Every reading of what was typed (`engine/pinyin/SyllableGraph.kt`): edges from each position, in the order
/// the segmenter found them, each to the position past it and any separators after. Positions are UTF-16
/// units, as the Kotlin engine's are. [matches](Self::matches) names a set in the segmenter's arena.
pub struct SyllableGraph<'s> {
    pub input: Vec<u16>,
    pub start: usize,
    pub(crate) first_edge: Vec<u32>,
    pub(crate) edge_to: Vec<u32>,
    pub(crate) edge_kind: Vec<Kind>,
    pub(crate) edge_matches: Vec<u32>,
    pub(crate) arena: &'s [super::SyllableMatches],
}

impl<'s> SyllableGraph<'s> {
    #[inline]
    pub fn end(&self) -> usize {
        self.input.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edge_to.len()
    }

    #[inline]
    pub fn edges(&self, at: usize) -> std::ops::Range<usize> {
        self.first_edge[at] as usize..self.first_edge[at + 1] as usize
    }

    #[inline]
    pub fn to(&self, e: usize) -> usize {
        self.edge_to[e] as usize
    }

    #[inline]
    pub fn kind(&self, e: usize) -> Kind {
        self.edge_kind[e]
    }

    #[inline]
    pub fn matches(&self, e: usize) -> &'s super::SyllableMatches {
        &self.arena[self.edge_matches[e] as usize]
    }

    /// What was typed from [from] to [to], without the separators that end it.
    pub fn text(&self, from: usize, to: usize) -> &[u16] {
        let mut until = to;
        while until > from && self.input[until - 1] == SEPARATOR {
            until -= 1;
        }
        &self.input[from..until]
    }
}

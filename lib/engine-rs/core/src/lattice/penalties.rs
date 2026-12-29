// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::pinyin::Kind;
use crate::pinyin::flags::{ABBREV, FUZZY, NEIGHBOUR, TYPO};

/// Log10 costs, per syllable, of reading input other than as whole standard syllables (`Penalties`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Penalties {
    pub fuzzy: f32,
    /// A common slip: `zhagn` for zhang.
    pub typo: f32,
    /// Extra cost of a key slipped onto its neighbour, on top of the tap-position cost.
    pub neighbour: f32,
    /// An initial standing for its syllable (简拼).
    pub initial: f32,
    /// On top of [initial]: 双拼's key read as an initial alone where it and the next make a syllable.
    pub abbrev: f32,
    /// A syllable still being typed at the end: `zho` for zhong.
    pub partial: f32,
    /// A whole syllable read as the start of a longer one: `xian` for xiang.
    pub extended: f32,
    /// A word via a syllable still being typed, scored as the likelier longer word it starts.
    pub look_ahead: f32,
    /// Input kept as typed: no pinyin at all.
    pub raw: f32,
    /// A Latin word's letter typed in lower case.
    pub letter: f32,
    /// A nasal alone (m, n, ng) read whole.
    pub nasal: f32,
    /// An imported-only word, below the model's unknown word.
    pub imported: f32,
    /// A grouped key's letter read where the tap fell on its other letter's side, at the far edge.
    pub tap: f32,
    /// A character lacking the tone typed after it on the zhuyin keyboards.
    pub tone: f32,
}

impl Default for Penalties {
    fn default() -> Self {
        Penalties {
            fuzzy: -1.0,
            typo: -1.5,
            neighbour: 0.0,
            initial: -1.0,
            abbrev: -2.0,
            partial: -1.0,
            extended: -2.0,
            look_ahead: -0.5,
            raw: -10.0,
            letter: 0.0,
            nasal: -2.0,
            imported: -2.0,
            tap: -1.0,
            tone: -4.0,
        }
    }
}

/// 模糊音和精确的一起排: a fuzzy reading ranks among the exact ones, behind an equal one. At no cost at all sentences come
/// out worse, typed exactly or fuzzily (docs/pinyin.md has the numbers).
pub const FUZZY_EVEN: f32 = -0.25;

impl Penalties {
    pub(super) fn of_kind(&self, kind: Kind) -> f32 {
        match kind {
            Kind::Syllable => 0.0,
            Kind::Initial => self.initial,
            Kind::Partial => self.partial,
            Kind::Extended => self.extended,
            Kind::Raw => self.raw,
            Kind::Letter => self.letter,
        }
    }

    /// In the Kotlin sum's order, so the float comes out the same.
    pub(super) fn of_match(&self, flags: i32) -> f32 {
        let mut p = 0f32;
        if flags & FUZZY != 0 {
            p += self.fuzzy;
        }
        if flags & TYPO != 0 {
            p += self.typo;
        }
        if flags & NEIGHBOUR != 0 {
            p += self.neighbour;
        }
        if flags & ABBREV != 0 {
            p += self.abbrev;
        }
        p
    }
}

/// An initial, a partial, or a whole syllable read as the start of a longer one: no user counts over it.
pub(super) fn is_short(kind: Kind) -> bool {
    matches!(kind, Kind::Initial | Kind::Partial | Kind::Extended)
}

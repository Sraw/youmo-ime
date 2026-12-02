// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::pinyin::Kind;
use crate::pinyin::flags::{ABBREV, FUZZY, NEIGHBOUR, TYPO};

// `Penalties()`, log10 added to a word's cost
pub(super) const FUZZY_COST: f32 = -1.0;
pub(super) const TYPO_COST: f32 = -1.5;
pub(super) const NEIGHBOUR_COST: f32 = 0.0;
pub(super) const INITIAL: f32 = -1.0;
pub(super) const ABBREV_COST: f32 = -2.0;
pub(super) const PARTIAL: f32 = -1.0;
pub(super) const EXTENDED: f32 = -2.0;
pub(super) const LOOK_AHEAD: f32 = -0.5;
pub(super) const RAW: f32 = -10.0;
pub(super) const NASAL: f32 = -2.0;
pub(super) const TAP: f32 = -1.0;

pub(super) fn of_kind(kind: Kind) -> f32 {
    match kind {
        Kind::Syllable => 0.0,
        Kind::Initial => INITIAL,
        Kind::Partial => PARTIAL,
        Kind::Extended => EXTENDED,
        Kind::Raw => RAW,
    }
}

/// In the Kotlin sum's order, so the float comes out the same.
pub(super) fn of_match(flags: i32) -> f32 {
    let mut p = 0f32;
    if flags & FUZZY != 0 {
        p += FUZZY_COST;
    }
    if flags & TYPO != 0 {
        p += TYPO_COST;
    }
    if flags & NEIGHBOUR != 0 {
        p += NEIGHBOUR_COST;
    }
    if flags & ABBREV != 0 {
        p += ABBREV_COST;
    }
    p
}

/// Read words of these are short of what was typed: an arc over them is not a whole reading.
pub(super) fn is_short(kind: Kind) -> bool {
    matches!(kind, Kind::Initial | Kind::Partial | Kind::Extended)
}

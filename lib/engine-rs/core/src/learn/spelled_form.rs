// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::record::kinds;

/// How a code spells a word of its keyboard (`SpelledForm`), told by key count alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpelledForm {
    Full,
    Initials,
    Part,
}

impl SpelledForm {
    /// How [keys] under [kind] spell [reading]; None for one syllable, a kind without readings, fewer keys.
    pub fn of(kind: &[u16], keys: &[u16], reading: &[u16]) -> Option<SpelledForm> {
        if kinds::by_text(kind) || kinds::is_zhuyin(kind) || reading.is_empty() {
            return None;
        }
        let syllables = reading.split(|&c| c == b' ' as u16);
        let (n, letters) = syllables.fold((0, 0), |(n, l), s| (n + 1, l + s.len()));
        let typed = keys.iter().filter(|&&c| c != b'\'' as u16).count();
        Self::of_counts(kinds::is_shuangpin(kind), typed, n, letters)
    }

    pub fn of_counts(shuangpin: bool, n: usize, syllables: usize, letters: usize) -> Option<SpelledForm> {
        if syllables < 2 || n < syllables {
            return None;
        }
        let full = if shuangpin { 2 * syllables } else { letters };
        Some(if n == full {
            SpelledForm::Full
        } else if n == syllables {
            SpelledForm::Initials
        } else {
            SpelledForm::Part
        })
    }

    /// The first key a code of [reading] is filed under: on nine-key and grouped keyboards the reading's first
    /// letter (so 连按 and digits find each other); else the code's first key.
    pub fn filed_under(keyboard: &[u16], keys: &[u16], reading: &[u16]) -> Option<u16> {
        if kinds::is_nine_keys(keyboard) || kinds::is_grouped(keyboard) {
            reading.first().copied()
        } else {
            keys.iter().copied().find(|&c| c != b'\'' as u16)
        }
    }
}

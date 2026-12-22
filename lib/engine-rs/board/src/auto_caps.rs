// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Shift at a sentence start (ime-core's `AutoCaps`) and the nine keys' English Shift (`NineKeyShift`).

use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

/// Where a field asks for capitals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapsMode {
    Words,
    Sentences,
    Characters,
}

/// Android's `TextUtils.getCapsMode`, for a platform with none of its own: a field of `mode` wants a capital after
/// `before`.
pub fn wanted(mode: CapsMode, before: &str) -> bool {
    if mode == CapsMode::Characters {
        return true;
    }
    let quote = |c: char| c == '"' || c == '\'';
    let word = before.trim_end_matches(|c: char| quote(c) || c.general_category() == GeneralCategory::OpenPunctuation);
    let end = word.trim_end_matches([' ', '\t']);
    if end.is_empty() || end.ends_with('\n') {
        return true;
    }
    if mode == CapsMode::Words || word.len() == end.len() {
        return word.len() != end.len();
    }
    let end = end.trim_end_matches(|c: char| quote(c) || c.general_category() == GeneralCategory::ClosePunctuation);
    // not after an abbreviation's: a word with another period in it
    let letter = |c: char| c.general_category_group() == GeneralCategoryGroup::Letter;
    end.ends_with(['?', '!']) || end.strip_suffix('.').is_some_and(|s| !s.trim_end_matches(letter).ends_with('.'))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Caps {
    #[default]
    None,
    Once,
    Lock,
}

/// Shift-once on at a sentence start, off where the cursor no longer is at one; the user's Shift or caps lock left alone.
#[derive(Default)]
pub struct AutoCaps {
    // Shift-once is on because of a sentence start, not the user
    turned_on: bool,
}

impl AutoCaps {
    /// `wants`: the field says so and the user has auto caps on.
    pub fn next(&mut self, current: Caps, wants: bool) -> Caps {
        if current == Caps::None && wants {
            self.turned_on = true;
            Caps::Once
        } else if current == Caps::Once && self.turned_on && !wants {
            self.turned_on = false;
            Caps::None
        } else {
            current
        }
    }

    /// A letter used it up, or the user pressed it.
    pub fn changed(&mut self) {
        self.turned_on = false;
    }
}

/// As the full keyboard's: once a capital, twice quickly or held caps lock; on at a sentence start.
#[derive(Default)]
pub struct NineKeyShift {
    caps: Caps,
    auto_caps: AutoCaps,
}

impl NineKeyShift {
    pub fn caps(&self) -> Caps {
        self.caps
    }

    pub fn upper(&self) -> bool {
        self.caps != Caps::None
    }

    /// `lock`: twice quickly or held.
    pub fn pressed(&mut self, lock: bool) {
        self.auto_caps.changed();
        self.caps = match (lock, self.caps) {
            (true, Caps::Lock) => Caps::None,
            (true, _) => Caps::Lock,
            (false, Caps::None) => Caps::Once,
            (false, _) => Caps::None,
        };
    }

    /// Whether Shift changed.
    pub fn auto(&mut self, wants: bool) -> bool {
        let was = self.caps;
        self.caps = self.auto_caps.next(was, wants);
        self.caps != was
    }

    /// Whether it is a capital; Shift-once used up.
    pub fn typed(&mut self) -> bool {
        let upper = self.upper();
        if self.caps == Caps::Once {
            self.reset();
        }
        upper
    }

    /// As the keys attach afresh.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::{CapsMode, wanted};

    // @Uat("EN-09")
    #[test]
    fn a_sentences_start_wants_a_capital_where_the_field_asks_for_one() {
        let at = |before: &str| wanted(CapsMode::Sentences, before);
        for before in ["", "  ", "Hi.\n", "Hi. ", "Why? ", "\"Go!\" ", "Hi. (", "\""] {
            assert!(at(before), "{before:?}");
        }
        for before in ["Hi", "Hi ", "Hi.", "e.g. ", "Hi, "] {
            assert!(!at(before), "{before:?}");
        }
        assert!(wanted(CapsMode::Words, "Hi ") && !wanted(CapsMode::Words, "Hi"));
        assert!(wanted(CapsMode::Characters, "Hi"));
    }
}

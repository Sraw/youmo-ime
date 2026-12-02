// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::scorer::DEFAULT_WEIGHT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counts {
    Full,
    /// None: the model alone, user words scored as the model's words they are.
    None,
    /// Only words not reading the whole input alone: a word typed by itself is ranked as the model ranks it.
    Multi,
}

/// How learning reaches the pinyin decoder's scores (`LearningUse`): the app runs [DEFAULT](LearningUse::DEFAULT).
/// Each scorer is a [UserScorer](super::UserScorer) of the weight given here, under the layer prior if any; with no
/// user model, the model's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LearningUse {
    pub counts: Counts,
    /// No counts over a syllable typed short (简拼): what is typed in full never moves it.
    pub short_guard: bool,
}

impl LearningUse {
    pub const DEFAULT: LearningUse = LearningUse { counts: Counts::Multi, short_guard: true };

    /// The main scorer's weight.
    pub fn weight(&self) -> f32 {
        if self.counts == Counts::None { 0.0 } else { DEFAULT_WEIGHT }
    }

    /// The weight of the scorer for words reading the whole input alone, if one.
    pub fn whole(&self, has_user: bool) -> Option<f32> {
        (self.counts == Counts::Multi && has_user).then_some(0.0)
    }

    /// The weight of the scorer over a syllable typed short, if one.
    pub fn uncounted(&self, has_user: bool) -> Option<f32> {
        (self.short_guard && self.counts != Counts::None && has_user).then_some(0.0)
    }
}

impl Default for LearningUse {
    fn default() -> Self {
        Self::DEFAULT
    }
}

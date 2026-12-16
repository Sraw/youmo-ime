// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::UserModel;
use crate::data::{NgramModel, Trigrams, java_min0};
use crate::lattice::WordScorer;

// the best of 0.03, 0.1 and 0.3 under `youmo-eval learn` on held-out text, near the best on retyped text
pub const DEFAULT_WEIGHT: f32 = 0.1;

// how much of a merged dictionary's log10 spread a score keeps: rime-frost's rarest go 1.5 below the unknown word
pub const MERGED_SPAN: f32 = 0.25;

/// [model]'s scores with [user]'s counts added (`UserScorer`): log10(P_model + weight · P_user), capped at 0. A
/// pack-scored unknown word takes the pack's score; a user word whose text the model has is that model word.
pub struct UserScorer<'s, 'm, 'd> {
    model: &'s NgramModel<'m>,
    user: &'s UserModel<'d>,
    weight: f32,
    unknown_score: f32,
}

impl<'s, 'm, 'd> UserScorer<'s, 'm, 'd> {
    pub fn new(model: &'s NgramModel<'m>, user: &'s UserModel<'d>, weight: f32) -> Self {
        let unknown_score = model.score1(model.vocabulary_size);
        UserScorer { model, user, weight, unknown_score }
    }
}

impl WordScorer for UserScorer<'_, '_, '_> {
    fn context(&self, prev2: i32, prev: i32) -> i64 {
        let bigram = self.model.context(self.user.model_word_of(prev2), self.user.model_word_of(prev));
        ((prev as i64) << 32) | (bigram & 0xffff_ffff)
    }

    fn trigrams(&self, context: i64) -> Trigrams {
        self.model.trigrams(context)
    }

    fn score_after(&self, context: i64, trigrams: Trigrams, word: i32) -> f32 {
        let prev = (context >> 32) as i32;
        let model_context = ((self.user.model_word_of(prev) as i64) << 32) | (context & 0xffff_ffff);
        let same = self.user.model_word_of(word);
        let mut base = self.model.score_after(model_context, trigrams, same);
        if same >= self.model.vocabulary_size {
            let packed = self.user.score(word);
            if !packed.is_nan() {
                base += packed - self.unknown_score;
            }
            // a merged word not yet the user's goes below the unknown word as its dictionary ranks it
            let merged = self.user.merged_score(word);
            if !merged.is_nan() {
                base += MERGED_SPAN * merged;
            }
        }
        base = java_min0(base);
        // weight 0: the model's score as it is, not through 10^x and back
        if self.weight == 0.0 {
            return base;
        }
        let p = self.user.decoder_probability(prev, word);
        if p == 0.0 {
            return base;
        }
        // Kotlin's Float pow and log10 go through double
        let raised = 10f64.powf(base as f64) as f32;
        java_min0(((raised + self.weight * p) as f64).log10() as f32)
    }
}

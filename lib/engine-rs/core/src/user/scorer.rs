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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::NO_WORD;
    use crate::lattice::ModelScores;
    use crate::user::fixture::{Words, entry, imports, words};
    use crate::user::model::UNSEEN;

    fn base(w: &Words, text: &str, reading: &str) -> i32 {
        let id = w.model().known_id(&entry(text, reading));
        assert!(0 <= id && id < w.data.vocabulary.size() as i32, "{text}");
        id
    }

    fn typed(m: &mut UserModel, text: &str, reading: &str) -> i32 {
        let word = entry(text, reading);
        let id = m.id_as_typed(&word);
        m.set_count(id, 1.0, Some(&word));
        id
    }

    #[test]
    fn a_word_typed_gains_its_share_and_the_others_score_as_the_model_says() {
        let w = words();
        let (plain, mut m) = (ModelScores(&w.data.model), w.model());
        let (ni, hao) = (base(&w, "你", "ni"), typed(&mut m, "好", "hao"));
        let scorer = UserScorer::new(&w.data.model, &m, 0.5);
        for prev in [NO_WORD, ni] {
            assert_eq!(scorer.score(NO_WORD, prev, ni), plain.score(NO_WORD, prev, ni));
        }
        let share = |base: f32, of: f64| ((10f64.powf(base as f64) + 0.5 * of).log10()) as f32;
        let want = share(-2.5, 1.0 / (1.0 + UNSEEN as f64));
        assert!((scorer.score(NO_WORD, NO_WORD, hao) - want).abs() < 1e-6);
        // a word of the user's own: the unknown word's score and its share
        let ni_hao = typed(&mut m, "拟好", "ni hao");
        let scorer = UserScorer::new(&w.data.model, &m, 0.5);
        let want = share(-7.0, 1.0 / (2.0 + UNSEEN as f64));
        assert!((scorer.score(NO_WORD, NO_WORD, ni_hao) - want).abs() < 1e-6);
        // a log probability still, however much the counts weigh
        assert_eq!(UserScorer::new(&w.data.model, &m, 100.0).score(NO_WORD, NO_WORD, hao), 0.0);
    }

    #[test]
    fn a_packs_word_takes_its_score_in_place_of_the_unknown_words_under_the_same_backoff() {
        let w = words();
        let (plain, mut m) = (ModelScores(&w.data.model), w.model());
        let model_words = w.data.model.vocabulary_size;
        let ni = base(&w, "你", "ni");
        let packed = m.list_scored(&entry("拟好", "ni hao"), -4.0, 1, model_words);
        let likeliest = m.list_scored(&entry("拟吗", "ni ma"), 0.0, 1, model_words);
        // the model's own keep their scores
        assert_eq!(m.list_scored(&entry("你", "ni"), -1.0, 1, model_words), ni);
        let scorer = UserScorer::new(&w.data.model, &m, DEFAULT_WEIGHT);
        assert!((scorer.score(NO_WORD, NO_WORD, packed) + 4.0).abs() < 1e-6);
        // after 你: the unknown word's score there, moved by as much
        assert_eq!(plain.score(NO_WORD, ni, packed), -7.5);
        assert!((scorer.score(NO_WORD, ni, packed) + 4.5).abs() < 1e-6);
        assert_eq!(scorer.score(NO_WORD, NO_WORD, ni), -2.0);
        assert_eq!(scorer.score(NO_WORD, NO_WORD, likeliest), 0.0);
    }

    #[test]
    fn a_word_at_a_new_reading_is_the_models_word_of_its_text_only_while_the_users_choice() {
        let w = words();
        let mut m = w.model();
        let (ni, hao, ma) = (base(&w, "你", "ni"), base(&w, "好", "hao"), base(&w, "吗", "ma"));
        let scores = |m: &UserModel, word: i32| {
            let s = UserScorer::new(&w.data.model, m, 0.0);
            // alone, and as the word before 好, and before 好 吗
            [s.score(NO_WORD, NO_WORD, word), s.score(NO_WORD, word, hao), s.score(word, hao, ma)]
        };
        let model = scores(&m, ni);
        assert_eq!(model, [-2.0, -0.5, -0.1]);
        // only listed, as an import is: the unknown word, which nothing is seen after
        let nin = m.list(&entry("你", "nin"));
        let unknown = scores(&m, nin);
        assert_eq!(unknown, [-7.0, -2.5, -1.0]);
        m.own(&entry("你", "nin"));
        assert_eq!(scores(&m, nin), model);
        let nian = m.own(&entry("你", "nian"));
        assert_eq!(scores(&m, nian), model);
        // added by hand, then taken off
        let ning = m.list_by_hand(&entry("你", "ning"));
        assert_eq!(scores(&m, ning), model);
        m.unlist_by_hand(&entry("你", "ning"));
        assert_eq!(scores(&m, ning), unknown);
        // taken off while typed too: theirs still
        let nie = m.list_by_hand(&entry("你", "nie"));
        m.own(&entry("你", "nie"));
        m.unlist_by_hand(&entry("你", "nie"));
        assert_eq!(scores(&m, nie), model);
        // an imported one till it is typed
        m.attach_imports(&imports(&[("你", "niao")]));
        let niao = m.known(&entry("你", "niao"));
        assert_eq!(scores(&m, niao), unknown);
        m.own(&entry("你", "niao"));
        assert_eq!(scores(&m, niao), model);
        // a text the model lacks stays the unknown word
        let ni_ma = m.list_by_hand(&entry("你吗", "ni ma"));
        assert_eq!(scores(&m, ni_ma), unknown);
    }

    // the counts are of the word as typed, not of the model's word it scores as
    #[test]
    fn what_follows_a_word_at_a_new_reading_gains_its_share() {
        let w = words();
        let mut m = w.model();
        let nin = m.list_by_hand(&entry("你", "nin"));
        let hao = typed(&mut m, "好", "hao");
        m.set_count(nin, 1.0, None);
        m.set_pair(nin, hao, 1.0, false);
        let scorer = UserScorer::new(&w.data.model, &m, DEFAULT_WEIGHT);
        let alone = 1.0 / (2.0 + UNSEEN);
        let follows = DEFAULT_WEIGHT * (1.0 + 2.0 * alone) / (1.0 + 2.0);
        let want = (10f32.powf(-0.5) + follows).log10();
        assert!((scorer.score(NO_WORD, nin, hao) - want).abs() < 1e-6);
    }
}

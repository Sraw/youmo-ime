// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The decoder (`engine/lattice`): every dictionary, user and merged word along every path of a
//! [`SyllableGraph`](crate::pinyin::SyllableGraph) as a lattice arc, a beam search over them, the sentences and
//! the first words. Each decode builds on the last one's where the input only grew or changed at its end.

mod arcs;
mod builder;
mod coarse;
mod decoder;
mod path;
mod penalties;
mod predictor;
mod prior;
mod search;
mod text_words;
mod user;

pub(crate) use builder::WALKED_PER_MATCH;
pub use builder::{Extensions, ExtensionsSource};
pub use coarse::CoarseWords;
pub use decoder::{
    AsTyped, Candidate, DEFAULT_BEAM, DEFAULT_SENTENCES, DEFAULT_WORDS, DEFAULT_WORDS_PER_READING, Decoder,
    DecoderParts, DecoderState, Decoding, ToneAllows, Work,
};
pub use penalties::{FUZZY_EVEN, Penalties};
pub use predictor::{
    CharReadings, DEFAULT_LIMIT as PREDICTOR_LIMIT, Predictor, USER_WEIGHT as PREDICTOR_USER_WEIGHT, char_readings_of,
};
pub use prior::{LayerPrior, PackLayers, PriorScorer};
pub use text_words::{MAX_WORD, ModelScores, TextWords, TextWordsScratch, previous, spaces_as_commas};
pub use user::{StartWords, UserWords};

use crate::data::Trigrams;

/// log10 P(word | prev2 prev) over vocabulary ids (`WordScorer`); either context may be NO_WORD. Scores are log
/// probabilities, never above 0: the decoder prunes on that.
pub trait WordScorer {
    /// (prev2, prev) prepared for [score_after](Self::score_after).
    fn context(&self, prev2: i32, prev: i32) -> i64 {
        ((prev2 as i64) << 32) | (prev as i64 & 0xffff_ffff)
    }

    /// What [score_after](Self::score_after) looks up of [context] per word, once per context.
    fn trigrams(&self, _context: i64) -> Trigrams {
        Trigrams(0, 0)
    }

    /// The score of [word] after a [context] this scorer made, [trigrams] its own of it.
    fn score_after(&self, context: i64, trigrams: Trigrams, word: i32) -> f32;

    /// `score(prev2, prev, word)`: one word's score, its context looked up for it alone.
    fn score(&self, prev2: i32, prev: i32, word: i32) -> f32 {
        let context = self.context(prev2, prev);
        self.score_after(context, self.trigrams(context), word)
    }
}

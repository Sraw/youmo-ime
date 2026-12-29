// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's words and habits (`engine/user`): the lexicon the decoder reads beside the dictionary ([UserModel], the
//! lattice's [UserWords](crate::lattice::UserWords)), the counts learning gives it ([HabitCounts]) and the scores they
//! make ([UserScorer]).

pub mod backup_lists;
mod bits;
pub mod char_gate;
pub mod continuations;
mod counts;
pub mod dictionary_compiler;
pub mod dictionary_file;
pub mod dictionary_format;
#[cfg(feature = "golden")]
pub mod dump;
#[cfg(test)]
mod fixture;
pub mod habit_counts;
pub mod history_lines;
pub mod import_files;
mod import_trie;
pub mod imports;
pub mod learning_use;
pub mod long_completions;
pub mod long_words;
pub mod model;
#[cfg(test)]
mod model_tests;
pub mod rare_choice;
pub mod rare_edits;
pub mod rare_grid;
pub mod scorer;
pub mod source_text;
mod syllable_trie;
mod typed_nodes;
pub mod word_list_files;
pub mod word_lists;
pub mod word_pack;

pub use bits::BitSet;
pub use char_gate::{CharGate, HeldWords};
pub use continuations::Continuations;
pub use dictionary_file::DictionaryFile;
pub use habit_counts::HabitCounts;
pub use learning_use::LearningUse;
pub use model::UserModel;
pub use rare_choice::RareChoice;
pub use rare_edits::RareEdits;
pub use rare_grid::RareGrid;
pub use scorer::UserScorer;
pub use word_lists::WordLists;
pub use word_pack::{SourceError, WordPack};

use crate::pinyin::syllables;
use crate::text::Text;

/// A word as the user model has it (`UserModel.Entry`): its text and syllables, so it means the same after the
/// dictionary is rebuilt with other ids.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Entry {
    pub text: Text,
    pub syllables: Vec<i32>,
}

impl Entry {
    /// Panics on empty text or syllables, or a syllable not of the table, as Kotlin's `require`.
    pub fn new(text: Text, syllables: Vec<i32>) -> Self {
        Self::try_new(text, syllables).expect("an entry of text and known syllables")
    }

    pub fn try_new(text: Text, syllables_of: Vec<i32>) -> Option<Self> {
        let count = syllables().count() as i32;
        (!text.is_empty() && !syllables_of.is_empty() && syllables_of.iter().all(|s| (0..count).contains(s)))
            .then_some(Entry { text, syllables: syllables_of })
    }

    /// A sentence of [words] as one entry: blocked whole.
    pub fn of(text: Text, words: &[Entry]) -> Self {
        Entry::new(text, words.iter().flat_map(|e| e.syllables.iter().copied()).collect())
    }

    /// Syllables space-separated, as the record files it.
    pub fn spelled(&self) -> Text {
        crate::learn::imported::spelled(&self.syllables)
    }

    /// Syllables `'`-separated, as the lists show it.
    pub fn apostrophed(&self) -> Text {
        self.spelled().into_iter().map(|c| if c == b' ' as u16 { b'\'' as u16 } else { c }).collect()
    }
}

/// `(first shl 32) or second`: a pair's key, a unigram's under [NO_WORD](crate::data::NO_WORD).
pub(crate) fn key(first: i32, second: i32) -> i64 {
    ((first as i64) << 32) | (second as u32 as i64)
}

pub(crate) fn first(key: i64) -> i32 {
    (key >> 32) as i32
}

pub(crate) fn second(key: i64) -> i32 {
    key as i32
}

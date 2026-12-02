// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::data::{NgramModel, PinyinDictionary, Vocabulary};
use crate::lattice::{CharReadings, PREDICTOR_USER_WEIGHT, Predictor};
use crate::learn::{Code, Habits, Off};
use crate::rerank::SentencePicker;
use crate::session::predictions::ModelWords;
use crate::text::Text;
use crate::user::{Entry, UserModel};
use std::collections::HashSet;
use std::sync::Arc;

/// What a table's 联想 predicts with (`Predictor(model, vocabulary, dictionary, user)`): made per use, as the
/// Rust predictor is.
pub struct TablePredictor<'d> {
    pub model: &'d NgramModel<'d>,
    pub vocabulary: &'d Vocabulary<'d>,
    pub dictionary: Option<&'d PinyinDictionary<'d>>,
    pub user: Option<&'d UserModel<'d>>,
    pub char_readings: &'d CharReadings,
}

impl<'d> TablePredictor<'d> {
    /// The predictor, [after] what it predicted after last.
    pub fn make(&self, after: Text) -> Predictor<'d, 'd> {
        Predictor {
            model: self.model,
            vocabulary: self.vocabulary,
            dictionary: self.dictionary,
            user: self.user,
            user_weight: PREDICTOR_USER_WEIGHT,
            coarse: None,
            char_readings: self.char_readings,
            after,
        }
    }
}

/// A hook on a text.
pub type OfText<'d, R> = Box<dyn Fn(&[u16]) -> R + 'd>;
/// A hook on a word, giving texts (emoji, phrases).
pub type OfWord<'d> = Box<dyn Fn(&str) -> Vec<String> + 'd>;
/// Told a blocked word.
pub type BlockHook<'d> = Box<dyn Fn(&Entry) + 'd>;
/// The texts a code shows no more.
pub type UnderCode<'d> = Box<dyn Fn(&Code) -> HashSet<Text> + 'd>;

/// What a table shares with the other Chinese input methods (`table/TableLanguage.kt`): the word model ranking
/// 重码, the user model, 联想, and the sentence models.
pub struct TableLanguage<'d> {
    pub words: &'d ModelWords<'d>,
    pub user: Option<&'d UserModel<'d>>,
    /// A text's reading, None where the model has no word of it.
    pub reading: OfText<'d, Option<Vec<i32>>>,
    pub predictor: Option<TablePredictor<'d>>,
    pub reranker: Option<Box<dyn SentencePicker + 'd>>,
    pub block: Option<BlockHook<'d>>,
    /// Told a forgotten prediction's text.
    pub forgotten: OfText<'d, ()>,
    pub emoji: OfWord<'d>,
    pub phrases: OfWord<'d>,
    /// The record what is put in is written to.
    pub habits: Arc<dyn Habits>,
    pub kind: Text,
    /// The texts a code shows no more, whatever [habits] are.
    pub blocked_under: UnderCode<'d>,
    /// Whether 生僻字屏蔽 holds a text back.
    pub held: OfText<'d, bool>,
    /// Traditional to simplified, for what is learned.
    pub simplify: OfText<'d, Text>,
}

impl<'d> TableLanguage<'d> {
    /// The language with nothing but [words]: as `TableLanguage(words)`.
    pub fn of(words: &'d ModelWords<'d>) -> Self {
        TableLanguage {
            words,
            user: None,
            reading: Box::new(|_| None),
            predictor: None,
            reranker: None,
            block: None,
            forgotten: Box::new(|_| {}),
            emoji: Box::new(|_| Vec::new()),
            phrases: Box::new(|_| Vec::new()),
            habits: Arc::new(Off),
            kind: Text::new(),
            blocked_under: Box::new(|_| HashSet::new()),
            held: Box::new(|_| false),
            simplify: Box::new(|t| t.to_vec()),
        }
    }

    /// `entryOf`: the word [text] is learned as: by its reading, or for the user's own ([theirs]) the reading they
    /// typed most; None: nothing learned.
    pub fn entry_of(&self, text: &[u16], theirs: bool) -> Option<Entry> {
        if let Some(r) = (self.reading)(text) {
            return Some(Entry::new(text.to_vec(), r));
        }
        if theirs { self.user.and_then(|u| u.new_entry_of(text)) } else { None }
    }
}

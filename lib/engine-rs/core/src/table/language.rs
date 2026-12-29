// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::data::{NO_WORD, NgramModel, PinyinDictionary, Vocabulary};
use crate::lattice::{CharReadings, CoarseWords, PREDICTOR_USER_WEIGHT, Predictor, TextWordsScratch};
use crate::learn::{Code, Habits, Off};
use crate::rerank::SentencePicker;
use crate::session::UserSide;
use crate::session::predictions::ModelWords;
use crate::text::Text;
use crate::user::scorer::DEFAULT_WEIGHT;
use crate::user::{Entry, UserModel, UserScorer, habit_counts};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

/// What a table's 联想 predicts with (`Predictor(model, vocabulary, dictionary, user, coarse)`): made per use, as
/// the Rust predictor is, over the user's model as the table reads it then.
pub struct TablePredictor<'d> {
    pub model: &'d NgramModel<'d>,
    pub vocabulary: &'d Vocabulary<'d>,
    pub dictionary: Option<&'d PinyinDictionary<'d>>,
    /// The coarse words, which hold back predictions only.
    pub coarse: Option<CoarseWords>,
    pub char_readings: Rc<CharReadings>,
}

impl<'d> TablePredictor<'d> {
    /// The predictor over [user], [after] what it predicted after last.
    pub fn make<'a>(&'a self, after: Text, user: Option<&'a UserModel<'d>>) -> Predictor<'a, 'd> {
        Predictor {
            model: self.model,
            vocabulary: self.vocabulary,
            dictionary: self.dictionary,
            user,
            user_weight: PREDICTOR_USER_WEIGHT,
            coarse: self.coarse.as_ref(),
            char_readings: &self.char_readings,
            after,
        }
    }
}

/// The user's model a table reads (`TableLanguage.user`).
pub enum TableUser<'d> {
    None,
    /// One the caller holds, learned into apart.
    Held(&'d UserModel<'d>),
    /// The engine's, lent for each read, what the record learned applied first, as Kotlin's listener applies it at
    /// once; between reads it is home, where the lookup's pinyin borrows it and a block reaches it.
    Lent(Rc<RefCell<Option<UserSide<'d>>>>),
}

impl<'d> TableUser<'d> {
    /// [f] with the model as it is now; nothing may borrow a lent one again inside.
    pub fn with<T>(&self, f: impl FnOnce(Option<&UserModel<'d>>) -> T) -> T {
        match self {
            TableUser::None => f(None),
            TableUser::Held(u) => f(Some(u)),
            TableUser::Lent(home) => {
                let mut side = home.borrow_mut();
                if let Some(s) = side.as_mut() {
                    s.sync();
                }
                f(side.as_ref().map(|s| &s.model))
            }
        }
    }
}

/// A hook on a text.
pub type OfText<'d, R> = Box<dyn Fn(&[u16]) -> R + 'd>;
/// A text's reading as the user's model reads it, None where the model has no word of it.
pub type ReadingOf<'d> = Box<dyn Fn(&[u16], Option<&UserModel<'d>>) -> Option<Vec<i32>> + 'd>;
/// A hook on a word, giving texts (emoji, phrases).
pub type OfWord<'d> = Box<dyn Fn(&str) -> Vec<String> + 'd>;
/// Told a blocked word.
pub type BlockHook<'d> = Box<dyn Fn(&Entry) + 'd>;
/// The texts a code shows no more.
pub type UnderCode<'d> = Box<dyn Fn(&Code) -> HashSet<Text> + 'd>;

/// What a table shares with the other Chinese input methods: the word model ranking
/// 重码, the user model, 联想, and the sentence models.
pub struct TableLanguage<'d> {
    pub words: &'d ModelWords<'d>,
    pub user: TableUser<'d>,
    /// [words] weighed with the user's words too, as the engine makes them (`TextWords` over pinyin's user scorer);
    /// else by the model alone.
    pub scored_by_user: bool,
    pub reading: ReadingOf<'d>,
    pub predictor: Option<TablePredictor<'d>>,
    pub reranker: Option<Box<dyn SentencePicker + 'd>>,
    pub block: Option<BlockHook<'d>>,
    /// The words a sentence never puts in unasked.
    pub coarse: Option<CoarseWords>,
    /// Told a forgotten prediction's text.
    pub forgotten: OfText<'d, ()>,
    pub emoji: OfWord<'d>,
    /// 符号候选: the symbols a word names.
    pub symbols: OfWord<'d>,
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
    /// A word's pinyin, spaced: what a word learned unpicked is the user's under.
    pub pinyin: OfText<'d, Option<Text>>,
}

impl<'d> TableLanguage<'d> {
    /// The language with nothing but [words]: as `TableLanguage(words)`.
    pub fn of(words: &'d ModelWords<'d>) -> Self {
        TableLanguage {
            words,
            user: TableUser::None,
            scored_by_user: false,
            reading: Box::new(|_, _| None),
            predictor: None,
            reranker: None,
            block: None,
            coarse: None,
            forgotten: Box::new(|_| {}),
            emoji: Box::new(|_| Vec::new()),
            symbols: Box::new(|_| Vec::new()),
            phrases: Box::new(|_| Vec::new()),
            habits: Arc::new(Off),
            kind: Text::new(),
            blocked_under: Box::new(|_| HashSet::new()),
            held: Box::new(|_| false),
            simplify: Box::new(|t| t.to_vec()),
            pinyin: Box::new(|_| None),
        }
    }

    /// `entryOf`: the word [text] is learned as: by its reading, or for the user's own ([theirs]) the reading they
    /// typed most; None: nothing learned.
    pub fn entry_of(&self, text: &[u16], theirs: bool) -> Option<Entry> {
        self.user.with(|user| {
            if let Some(r) = (self.reading)(text, user) {
                return Some(Entry::new(text.to_vec(), r));
            }
            if theirs { user.and_then(|u| u.new_entry_of(text)) } else { None }
        })
    }

    /// [text] as the one list of blocked words has it: by its reading, the user's own or the dictionary's, else by its
    /// characters'; None for one that cannot be read.
    pub fn blocked_entry(&self, text: &[u16]) -> Option<Entry> {
        self.entry_of(text, true).or_else(|| habit_counts::entry(text, &(self.pinyin)(text)?))
    }

    /// `words.logProb(text, prev2, prev)` of each of [texts].
    pub fn log_probs(&self, texts: &[Text], prev2: i32, prev: i32) -> Vec<f32> {
        let mut scratch = TextWordsScratch::default();
        if !self.scored_by_user {
            return texts.iter().map(|t| self.words.log_prob_in(t, prev2, prev, &mut scratch)).collect();
        }
        self.user.with(|user| match user {
            Some(u) => {
                let words = self.words.with_scorer(UserScorer::new(self.words.model(), u, DEFAULT_WEIGHT));
                texts.iter().map(|t| words.log_prob_in(t, prev2, prev, &mut scratch)).collect()
            }
            None => texts.iter().map(|t| self.words.log_prob_in(t, prev2, prev, &mut scratch)).collect(),
        })
    }

    /// What the model holds each of [texts] to be worth whatever goes before: near [log_probs](Self::log_probs), and
    /// a fraction of its work.
    pub fn log_probs_alone(&self, texts: &[Text]) -> Vec<f32> {
        let mut scratch = TextWordsScratch::default();
        let alone = |t: &Text| match self.words.id(t) {
            NO_WORD => self.words.log_prob_in(t, NO_WORD, NO_WORD, &mut scratch),
            id => self.words.model().score1(id),
        };
        texts.iter().map(alone).collect()
    }

    /// `words.logProb(text, before)`.
    pub fn log_prob_after(&self, text: &[u16], before: &[u16]) -> f32 {
        let (prev2, prev) = crate::lattice::previous(&self.words.last_two(before));
        self.log_probs(&[text.to_vec()], prev2, prev)[0]
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's words (`UserLexicon.kt`, with `UserAdditions.kt`): the hand-added and blocked lists, the decoder's
//! user model made from them and the record, and the habits-off model. A model lives in its [Home] and is lent to
//! the session typing for each call, since one model serves every pinyin session as Kotlin's shared object does.

use super::assets::EngineAssets;
use super::learner::{Learner, prediction_off};
use super::{UserWord, UserWordKind};
use crate::english::EnglishBlocks;
use crate::phrase::{CommonWordBook, CommonWords, CustomPhrases, PhraseBook};
use crate::platform::UserFiles;
use crate::session::UserSide;
use crate::text::{Text, u16s};
use crate::user::{Entry, UserModel, WordLists, word_lists};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

/// Where a user model lives while no session holds it.
pub type Home<'d> = Rc<RefCell<Option<UserSide<'d>>>>;

/// `Engines.Additions`: what the user added to pinyin as libime kept it, read at need.
#[derive(Clone, Debug, Default)]
pub struct Additions {
    pub phrases: String,
    pub dictionaries: String,
    pub common_words: String,
    pub rare_chars: String,
}

/// `UserLexicon`.
pub struct Lexicon<'d> {
    assets: Rc<EngineAssets<'d>>,
    lists: WordLists,
    additions: Option<Additions>,
    /// The installed model ([Lexicon::user]); None while not made.
    pub main: Home<'d>,
    main_made: bool,
    /// The habits-off model ([Lexicon::fresh_user]).
    pub fresh: Home<'d>,
    fresh_made: bool,
    blocked_texts: Option<HashSet<Text>>,
    files: Option<Arc<dyn UserFiles>>,
    english_blocks: Option<Rc<RefCell<EnglishBlocks>>>,
    // the one book every session shares while habits are on, read at first need
    phrases: RefCell<Option<PhraseBook>>,
    common_words: RefCell<Option<CommonWordBook>>,
}

impl<'d> Lexicon<'d> {
    pub fn new(assets: Rc<EngineAssets<'d>>, files: Option<Arc<dyn UserFiles>>, additions: Option<Additions>) -> Self {
        Lexicon {
            assets,
            files: files.clone(),
            english_blocks: None,
            lists: WordLists::new(files, Arc::new(|_| {})),
            additions,
            main: Rc::default(),
            main_made: false,
            fresh: Rc::default(),
            fresh_made: false,
            blocked_texts: None,
            phrases: RefCell::default(),
            common_words: RefCell::default(),
        }
    }

    /// `englishBlocks`: English's blocked words, read at first need.
    pub fn english_blocks(&mut self) -> Rc<RefCell<EnglishBlocks>> {
        let files = self.files.clone();
        self.english_blocks
            .get_or_insert_with(|| Rc::new(RefCell::new(EnglishBlocks::new(files, Arc::new(|_| {})))))
            .clone()
    }

    fn model(&self) -> UserModel<'d> {
        let data = self.assets.pinyin;
        UserModel::new(&data.dictionary, &data.vocabulary, Some(self.assets.index), None, false)
    }

    /// `user`: the installed model, made from the lists and the record at first need; its home.
    pub fn user(&mut self, learner: &mut Learner) -> Home<'d> {
        if !self.main_made {
            let mut model = self.model();
            self.lists.apply_to(&mut model);
            learner.attach(&mut model);
            let side = UserSide::learning(model, learner.log());
            learner.chain_listener();
            *self.main.borrow_mut() = Some(side);
            self.main_made = true;
        }
        self.main.clone()
    }

    /// `freshUser`: as installed plus blocks; nothing of the record in it.
    pub fn fresh_user(&mut self, learner: &mut Learner) -> Home<'d> {
        if !self.fresh_made {
            let mut model = self.model();
            for e in self.lists.blocked_words() {
                model.block(&e);
            }
            *self.fresh.borrow_mut() = Some(UserSide::plain(model));
            self.fresh_made = true;
        }
        if let Some(side) = self.fresh.borrow_mut().as_mut() {
            side.model.set_predictions_off(prediction_off(learner.log()));
        }
        self.fresh.clone()
    }

    pub fn main_made(&self) -> bool {
        self.main_made
    }

    /// `dropUser`: remade at next need.
    pub fn drop_user(&mut self) {
        self.main_made = false;
        self.fresh_made = false;
        *self.main.borrow_mut() = None;
        *self.fresh.borrow_mut() = None;
        // a session still holding one keeps it till it is dropped, as Kotlin's would
        self.main = Rc::default();
        self.fresh = Rc::default();
    }

    /// `addedTexts`: hand-added words' texts in list order.
    pub fn added_texts(&self) -> Vec<Text> {
        let mut out: Vec<Text> = Vec::new();
        for e in self.lists.added_words() {
            if !out.contains(&e.text) {
                out.push(e.text.clone());
            }
        }
        out
    }

    fn blocked_texts(&mut self) -> &HashSet<Text> {
        let lists = &self.lists;
        self.blocked_texts.get_or_insert_with(|| lists.blocked_words().into_iter().map(|e| e.text).collect())
    }

    /// `isBlocked`: any reading.
    pub fn is_blocked(&mut self, text: &[u16]) -> bool {
        self.blocked_texts().contains(text)
    }

    /// `withheld`: blocked, or (生僻字屏蔽, not yet ported) held back.
    pub fn withheld(&mut self, text: &[u16]) -> bool {
        self.is_blocked(text)
    }

    /// The lists' part of `blockAll`: how many were new; the models are the caller's.
    pub fn list_blocked(&mut self, entries: &[Entry]) -> usize {
        self.blocked_texts = None;
        self.lists.block_all(entries).len()
    }

    /// `blockAll` on whichever models are home: the lent one is blocked by its session.
    pub fn block_homes(&self, entries: &[Entry]) {
        for home in [&self.main, &self.fresh] {
            if let Some(side) = home.borrow_mut().as_mut() {
                for e in entries {
                    side.model.block(e);
                }
            }
        }
    }

    /// `addWord`: false if [text] does not read as [pinyin].
    pub fn add_word(&mut self, text: &str, pinyin: &str) -> bool {
        let Some(entry) = word_lists::entry(text, pinyin) else { return false };
        self.add(&[entry]);
        true
    }

    /// `add`: how many were new; unblocked first, as the user asks for them.
    pub fn add(&mut self, entries: &[Entry]) -> usize {
        self.unblock(entries);
        let new = self.lists.add_all(entries);
        if let Some(side) = self.main.borrow_mut().as_mut() {
            for e in &new {
                side.model.list_by_hand(e);
            }
        }
        new.len()
    }

    /// `blockWord`: the lists and models; false if it does not read so.
    pub fn block_word(&mut self, text: &str, pinyin: &str, learner: &mut Learner) -> bool {
        let Some(entry) = word_lists::entry(text, pinyin) else { return false };
        self.block_all(&[entry], learner);
        true
    }

    /// `blockAll`: the lists, both models, and the texts unpinned everywhere.
    pub fn block_all(&mut self, entries: &[Entry], learner: &mut Learner) -> usize {
        let new = self.list_blocked(entries);
        self.user(learner);
        self.block_homes(entries);
        let mut texts: Vec<Text> = Vec::new();
        for e in entries {
            if !texts.contains(&e.text) {
                texts.push(e.text.clone());
            }
        }
        learner.unpin_everywhere(&texts);
        new
    }

    /// `unblock`: sessions kept.
    pub fn unblock(&mut self, entries: &[Entry]) {
        self.blocked_texts = None;
        for e in self.lists.unblock_all(entries) {
            for home in [&self.main, &self.fresh] {
                if let Some(side) = home.borrow_mut().as_mut() {
                    side.model.unblock(&e);
                }
            }
        }
    }

    /// `unAdd`: off the added words as a long press deletes it, out of the model at once.
    pub fn un_add(&mut self, text: &[u16]) {
        let entries: Vec<Entry> = self.lists.added_words().into_iter().filter(|e| e.text == text).collect();
        if entries.is_empty() {
            return;
        }
        self.lists.remove_all(&entries);
        if let Some(side) = self.main.borrow_mut().as_mut() {
            for e in &entries {
                side.model.unlist(e);
            }
        }
    }

    /// `addedOf`.
    pub fn added_of(&self, text: &[u16]) -> Vec<Entry> {
        self.lists.added_words().into_iter().filter(|e| e.text == text).collect()
    }

    /// `blockedOf`.
    pub fn blocked_of(&self, text: &[u16]) -> Vec<Entry> {
        self.lists.blocked_words().into_iter().filter(|e| e.text == text).collect()
    }

    /// `addedPlaces`: with their list positions, for [Lexicon::re_add].
    pub fn added_places(&self, entries: &[Entry]) -> Vec<(usize, Entry)> {
        let all = self.lists.added_words();
        entries.iter().filter_map(|e| all.iter().position(|a| a == e).map(|i| (i, e.clone()))).collect()
    }

    /// `reAdd`: back where they were, sessions kept.
    pub fn re_add(&mut self, entries: &[(usize, Entry)]) {
        let back = self.lists.put_back(entries);
        if let Some(side) = self.main.borrow_mut().as_mut() {
            for e in &back {
                side.model.list_by_hand(e);
            }
        }
    }

    /// `userWords`: added, then learned (the model's own words, most used first), then blocked.
    pub fn user_words(&mut self, kind: UserWordKind, learner: &mut Learner) -> Vec<UserWord> {
        let word = |e: &Entry, kind: UserWordKind| UserWord::new(e.text.clone(), e.spelled(), kind);
        match kind {
            UserWordKind::Added => {
                let always = self.lists.voice_always();
                self.lists
                    .added_words()
                    .iter()
                    .map(|e| {
                        let mut w = word(e, kind);
                        w.voice_always = always.iter().any(|a| u16s(a) == e.text);
                        w
                    })
                    .collect()
            }
            UserWordKind::Learned => {
                let home = self.user(learner);
                let mut own = home.borrow().as_ref().map(|s| s.model.own_words()).unwrap_or_default();
                own.sort_by(|a, b| crate::phrase::java_compare(b.1, a.1));
                own.iter()
                    .map(|(e, count)| {
                        let mut w = word(e, kind);
                        w.count = *count;
                        w
                    })
                    .collect()
            }
            UserWordKind::Blocked => {
                let mut words: Vec<UserWord> = self.lists.blocked_words().iter().map(|e| word(e, kind)).collect();
                let english = self.english_blocks().borrow().blocked();
                words.extend(english.into_iter().map(|t| UserWord::new(t, Text::new(), kind)));
                words
            }
        }
    }

    /// `userWordCounts`.
    pub fn user_word_counts(&mut self, learner: &mut Learner) -> HashMap<UserWordKind, usize> {
        let learned = self.user_words(UserWordKind::Learned, learner).len();
        HashMap::from([
            (UserWordKind::Added, self.lists.added_words().len()),
            (UserWordKind::Learned, learned),
            (UserWordKind::Blocked, self.lists.blocked_words().len() + self.english_blocks().borrow().blocked().len()),
        ])
    }

    /// `setVoiceAlways`.
    pub fn set_voice_always(&mut self, text: &str, on: bool) -> bool {
        self.lists.set_voice_always(text, on)
    }

    /// `voiceAlways`: the added words voice always puts in.
    pub fn voice_always(&self) -> Vec<String> {
        self.lists.voice_always()
    }

    /// `putVoiceAlways`.
    pub fn put_voice_always(&mut self, texts: &[String], merge: bool) {
        self.lists.put_voice_always(texts, merge);
    }

    /// `clearLists`: 「全部清空」.
    pub fn clear_lists(&mut self) {
        self.lists.clear();
        self.blocked_texts = None;
        self.drop_user();
    }

    /// `phraseBook`: the user's custom phrases over the built-ins, one book for every session, so a phrase
    /// deleted in one is gone from all; while habits are off a fresh one each, built-ins alone.
    pub fn phrases(&self, habits: bool) -> PhraseBook {
        let book =
            |text: &str| PhraseBook::new(CustomPhrases::parse(text), CustomPhrases::built_in(), Box::new(|_| Ok(())));
        if !habits {
            return book("");
        }
        let text = self.additions.as_ref().map_or("", |a| a.phrases.as_str());
        self.phrases.borrow_mut().get_or_insert_with(|| book(text)).clone()
    }

    /// `commonWords`: read once, one book for every session, as the phrases are.
    pub fn common_words(&self) -> CommonWordBook {
        let text = self.additions.as_ref().map_or("", |a| a.common_words.as_str());
        let read = || CommonWordBook::new(CommonWords::parse(text, &|_| HashMap::new()).words, Box::new(|_| Ok(())));
        self.common_words.borrow_mut().get_or_insert_with(read).clone()
    }
}

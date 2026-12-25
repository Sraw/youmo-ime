// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's words (`UserLexicon.kt`, with `UserAdditions.kt`): the hand-added and blocked lists, the decoder's
//! user model made from them and the record, and the habits-off model. A model lives in its [Home] and is lent to
//! the session typing for each call, since one model serves every pinyin session as Kotlin's shared object does.

use super::assets::EngineAssets;
use super::learner::{Learner, prediction_off};
use super::tables::Indexes;
use super::{UserWord, UserWordKind};
use crate::english::EnglishBlocks;
use crate::phrase::{CommonWordBook, CommonWords, CustomPhrases, PhraseBook};
use crate::platform::UserFiles;
use crate::session::UserSide;
use crate::text::{Text, lossy, u16s};
use crate::user::dictionary_file::DictionaryFile;
use crate::user::imports::word_text;
use crate::user::{CharGate, Entry, HeldWords, RareChoice, UserModel, WordLists, word_list_files, word_lists};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

/// Where a user model lives while no session holds it.
pub type Home<'d> = Rc<RefCell<Option<UserSide<'d>>>>;

/// Where an edit the keyboard made is written back (`savePhrases`, `saveCommonWords`); an Err refuses it, the book
/// keeping no change, and is told.
pub type Save<T> = Rc<dyn Fn(&T) -> std::io::Result<()>>;

/// `Engines.Additions`: what the user added to pinyin as libime kept it, read at need.
#[derive(Clone, Default)]
pub struct Additions {
    pub phrases: String,
    pub dictionaries: String,
    pub save_phrases: Option<Save<CustomPhrases>>,
    pub common_words: String,
    pub save_common_words: Option<Save<CommonWords>>,
    pub rare_chars: String,
    /// The enabled dictionaries merged with the base (`dictionary`): opened once per additions, never read through.
    pub dictionary: Option<MergedRef>,
    /// Where tables keep their index of the merged file's words (`indexes`); None for none kept.
    pub indexes: Option<Arc<dyn UserFiles>>,
    /// The app makes them: only opened here, none written there.
    pub indexes_made: bool,
    /// `dictionaryStale`: compiled against another base, its words the base now has left to the base.
    pub dictionary_stale: bool,
    /// `dictionaryPending`: some enabled dictionaries not merged yet, so a removed word forgets no learning.
    pub dictionary_pending: Option<Rc<dyn Fn() -> bool>>,
    /// Told the merged file did not open, for the owner to make it again (`mergedUnreadable`).
    pub merged_unreadable: Option<Rc<dyn Fn()>>,
    /// The additions did not read: which dictionaries the user has is unknown.
    pub unread: bool,
}

/// The merged dictionaries' file as the additions name it, taken only with [stamp] (`MergedDictionary.current`'s).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergedRef {
    pub path: String,
    pub stamp: String,
}

impl std::fmt::Debug for Additions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Additions")
            .field("phrases", &self.phrases)
            .field("dictionaries", &self.dictionaries)
            .field("common_words", &self.common_words)
            .field("rare_chars", &self.rare_chars)
            .field("dictionary", &self.dictionary)
            .field("dictionary_stale", &self.dictionary_stale)
            .field("unread", &self.unread)
            .finish_non_exhaustive()
    }
}

type Written<T> = Box<dyn FnMut(&T) -> std::io::Result<()>>;

// [save] told its refusal, then refusing too
fn told<T: 'static>(save: Option<Save<T>>, on_error: super::learner::OnError) -> Written<T> {
    Box::new(move |t| match &save {
        Some(s) => s(t).inspect_err(|e| on_error(std::io::Error::new(e.kind(), e.to_string()))),
        None => Ok(()),
    })
}

/// `UserLexicon`.
pub struct Lexicon<'d> {
    on_error: super::learner::OnError,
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
    // 生僻字屏蔽's held words and the choice they were made of
    held: Option<(String, RareChoice, Arc<HeldWords>)>,
    // models made so far: which one English's Latin words are listed in
    made: u64,
    latin: Vec<Entry>,
    latin_in: Option<u64>,
    // texts add() listed since the model was made, in order: each table codes them alone
    listed_since: Vec<Text>,
    // the merged file opened for these additions (None: not yet asked), and whether that failed
    merged: Option<Option<Arc<DictionaryFile<'d>>>>,
    merged_failed: bool,
    // each merged file opened and its bytes, for a table's index built on another thread
    opened: Vec<(std::sync::Weak<DictionaryFile<'d>>, &'d crate::data::Bytes)>,
}

fn keep_stroke_words(assets: &EngineAssets, additions: Option<&Additions>) {
    if let Some(shelf) = assets.shelf() {
        let kept = additions.filter(|a| !a.indexes_made);
        shelf.keep_stroke_words(kept.and_then(|a| a.indexes.as_deref()));
    }
}

impl<'d> Lexicon<'d> {
    /// [on_error]: told an edit the additions' save refused, and a list not read or written.
    pub fn new(
        assets: Rc<EngineAssets<'d>>,
        files: Option<Arc<dyn UserFiles>>,
        additions: Option<Additions>,
        on_error: super::learner::OnError,
    ) -> Self {
        keep_stroke_words(&assets, additions.as_ref());
        Lexicon {
            on_error: on_error.clone(),
            assets,
            files: files.clone(),
            english_blocks: None,
            lists: WordLists::new(files, on_error),
            additions,
            main: Rc::default(),
            main_made: false,
            fresh: Rc::default(),
            fresh_made: false,
            blocked_texts: None,
            phrases: RefCell::default(),
            common_words: RefCell::default(),
            held: None,
            made: 0,
            latin: Vec::new(),
            latin_in: None,
            listed_since: Vec::new(),
            merged: None,
            merged_failed: false,
            opened: Vec::new(),
        }
    }

    pub fn on_error(&self) -> super::learner::OnError {
        self.on_error.clone()
    }

    /// The bytes [file] was opened from, while some model holds it.
    pub fn merged_bytes(&self, file: &Arc<DictionaryFile<'d>>) -> Option<&'d crate::data::Bytes> {
        let mine = Arc::downgrade(file);
        self.opened.iter().find(|(f, _)| f.ptr_eq(&mine)).map(|(_, b)| *b)
    }

    /// `UserAdditions.dictionary`: None for none, or none that opened (told once per additions).
    pub fn dictionary(&mut self) -> Option<Arc<DictionaryFile<'d>>> {
        if let Some(m) = &self.merged {
            return m.clone();
        }
        let wanted = self.additions.as_ref().and_then(|a| a.dictionary.clone());
        self.merged_failed = false;
        let opened = match wanted.map(|r| self.open_merged(&r)) {
            None => None,
            Some(Ok(Some(file))) => Some(file),
            // being made again: its words unknown till the next reload
            Some(Ok(None)) => {
                self.merged_failed = true;
                None
            }
            Some(Err(e)) => {
                self.merged_failed = true;
                (self.on_error)(e);
                if let Some(told) = self.additions.as_ref().and_then(|a| a.merged_unreadable.clone()) {
                    told();
                }
                None
            }
        };
        self.merged = Some(opened.clone());
        opened
    }

    // the file at [r], None if its stamp is another's
    fn open_merged(&mut self, r: &MergedRef) -> std::io::Result<Option<Arc<DictionaryFile<'d>>>> {
        let files = self.assets.merged_files().ok_or_else(|| std::io::Error::other("no merged dictionaries mapped"))?;
        let bytes = files.map(&r.path)?;
        // the same mapping a model still holds was read through when opened: a reload does not check it again
        let held = self.opened.iter().filter(|(_, b)| std::ptr::eq(*b, bytes)).find_map(|(f, _)| f.upgrade());
        if let Some(file) = held {
            return Ok((file.stamp == r.stamp).then_some(file));
        }
        let file = DictionaryFile::open(bytes, true)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{}: {e}", r.path)))?;
        if file.stamp != r.stamp {
            return Ok(None);
        }
        let file = Arc::new(file);
        self.opened.retain(|(f, _)| f.strong_count() > 0);
        self.opened.push((Arc::downgrade(&file), bytes));
        Ok(Some(file))
    }

    /// `UserAdditions.unknown`: the user's dictionary words unknown: unread, not opened, or still being made.
    pub fn dictionary_unknown(&mut self) -> bool {
        self.dictionary();
        let a = self.additions.as_ref();
        self.merged_failed || a.is_some_and(|a| a.unread || a.dictionary_pending.as_ref().is_some_and(|p| p()))
    }

    /// `UserAdditions.stale`.
    pub fn dictionary_stale(&self) -> bool {
        self.additions.as_ref().is_some_and(|a| a.dictionary_stale)
    }

    /// `UserAdditions.indexes`.
    pub fn indexes(&self) -> Option<Indexes> {
        let a = self.additions.as_ref()?;
        Some(Indexes { dir: a.indexes.clone()?, made: a.indexes_made })
    }

    /// `englishBlocks`: English's blocked words, read at first need.
    pub fn english_blocks(&mut self) -> Rc<RefCell<EnglishBlocks>> {
        let (files, on_error) = (self.files.clone(), self.on_error.clone());
        self.english_blocks.get_or_insert_with(|| Rc::new(RefCell::new(EnglishBlocks::new(files, on_error)))).clone()
    }

    fn model(&mut self) -> UserModel<'d> {
        let data = self.assets.pinyin;
        let merged = self.dictionary();
        UserModel::new(&data.dictionary, &data.vocabulary, Some(self.assets.index), merged, self.dictionary_stale())
    }

    /// `user`: the installed model, made from the lists and the record at first need; its home.
    pub fn user(&mut self, learner: &mut Learner) -> Home<'d> {
        if !self.main_made {
            self.listed_since.clear();
            let mut model = self.model();
            self.lists.apply_to(&mut model);
            learner.attach(&mut model);
            let side = UserSide::learning(model, learner.log());
            learner.chain_listener();
            *self.main.borrow_mut() = Some(side);
            self.main_made = true;
            self.made += 1;
        }
        let held = self.held();
        if let Some(side) = self.main.borrow_mut().as_mut() {
            // read as Kotlin's, whose listener changes it at once
            side.sync();
            side.model.set_held(held);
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
        let held = self.held();
        if let Some(side) = self.fresh.borrow_mut().as_mut() {
            side.model.set_predictions_off(prediction_off(learner.log()));
            side.model.set_held(held);
        }
        self.fresh.clone()
    }

    /// Models made so far: a new one is another model.
    pub fn made(&self) -> u64 {
        self.made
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

    /// `listedSince`: tables index into it, so only add() and user() change it.
    pub fn listed_since(&self) -> &[Text] {
        &self.listed_since
    }

    /// `addedChanges`.
    pub fn added_changes(&self) -> i32 {
        self.lists.added_changes
    }

    /// `addedTexts`: hand-added words' texts in list order.
    pub fn added_texts(&self) -> Vec<Text> {
        let mut seen = HashSet::new();
        self.lists.added_words().into_iter().map(|e| e.text).filter(|t| seen.insert(t.clone())).collect()
    }

    fn blocked_texts(&mut self) -> &HashSet<Text> {
        let lists = &self.lists;
        self.blocked_texts.get_or_insert_with(|| lists.blocked_words().into_iter().map(|e| e.text).collect())
    }

    /// `isBlockedWord`: a word blocked, for a table; not a single character, which blocked under one reading would
    /// vanish from tables under all.
    pub fn is_blocked_word(&mut self, text: &[u16]) -> bool {
        crate::text::code_point_count(text) >= 2 && word_lists::is_wordly(&lossy(text)) && self.is_blocked(text)
    }

    /// `isBlocked`: any reading.
    pub fn is_blocked(&mut self, text: &[u16]) -> bool {
        self.blocked_texts().contains(text)
    }

    /// `UserAdditions.drop` with [additions] the ones read next: the phrases, common words and merged file read
    /// again, 生僻字屏蔽's held words remade if its choice changed; then `reloadDictionaries`: the user's words
    /// reread if the dictionaries differ.
    pub fn reload(&mut self, additions: Additions) {
        let before = self.additions.as_ref().map(|a| a.dictionaries.clone()).unwrap_or_default();
        let changed = additions.dictionaries != before;
        keep_stroke_words(&self.assets, Some(&additions));
        self.additions = Some(additions);
        *self.phrases.borrow_mut() = None;
        *self.common_words.borrow_mut() = None;
        self.merged = None;
        if (self.main_made || self.fresh_made) && changed {
            self.drop_user();
        }
    }

    /// `withheld`: blocked, or with a character 生僻字屏蔽 holds back.
    pub fn withheld(&mut self, text: &[u16]) -> bool {
        self.is_blocked(text) || self.gate().holds(text)
    }

    /// `held`: the dictionary words 生僻字屏蔽 holds back as chosen; remade only when the choice changes.
    pub fn held(&mut self) -> Arc<HeldWords> {
        let text = self.additions.as_ref().map_or("", |a| a.rare_chars.as_str());
        // asked per key: the choice parsed again only when its text changes
        if let Some((t, _, held)) = &self.held
            && t == text
        {
            return held.clone();
        }
        let text = text.to_string();
        let choice = RareChoice::parse(&text);
        if let Some((t, c, held)) = &mut self.held
            && *c == choice
        {
            *t = text;
            return held.clone();
        }
        let gate =
            if choice.on && !choice.newer { choice.gate(self.assets.char_levels().as_ref()) } else { CharGate::none() };
        let held = if gate.none { HeldWords::none() } else { HeldWords::of(gate, &self.assets.pinyin.vocabulary) };
        self.held = Some((text, choice, held.clone()));
        held
    }

    /// `gate`: for texts without a word id; shared with the held words, not copied per ask.
    pub fn gate(&mut self) -> Gate {
        Gate(self.held())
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
        // one reading left blocked would keep the word out of the tables and 笔画
        let texts: HashSet<&Text> = entries.iter().map(|e| &e.text).collect();
        let blocked: Vec<Entry> = self.lists.blocked_words().into_iter().filter(|e| texts.contains(&e.text)).collect();
        self.unblock(&blocked);
        let new = self.lists.add_all(entries);
        if let Some(side) = self.main.borrow_mut().as_mut() {
            for e in &new {
                let listings = side.model.listings;
                side.model.list_by_hand(e);
                // listed now: the tables code it alone
                if side.model.listings > listings {
                    self.listed_since.push(e.text.clone());
                }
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

    /// [block_all](Self::block_all) of [e]'s text however it reads: blocked where no reading is shown.
    pub fn block_text(&mut self, e: &Entry, learner: &mut Learner) {
        let home = self.user(learner);
        let entries = home.borrow().as_ref().map_or_else(|| vec![e.clone()], |side| side.model.however_read(e));
        self.block_all(&entries, learner);
    }

    /// `blockAll`: the lists, both models, and the texts unpinned everywhere.
    pub fn block_all(&mut self, entries: &[Entry], learner: &mut Learner) -> usize {
        let new = self.block_listed(entries, learner);
        Self::unpin(entries, learner);
        new
    }

    /// The lists and both models' part of [block_all](Self::block_all).
    pub fn block_listed(&mut self, entries: &[Entry], learner: &mut Learner) -> usize {
        let new = self.list_blocked(entries);
        self.user(learner);
        self.block_homes(entries);
        new
    }

    /// The texts of [entries] unpinned everywhere.
    pub fn unpin(entries: &[Entry], learner: &mut Learner) {
        let mut seen: HashSet<&Text> = HashSet::new();
        let texts: Vec<Text> = entries.iter().filter(|e| seen.insert(&e.text)).map(|e| e.text.clone()).collect();
        learner.unpin_everywhere(&texts);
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

    /// `unAdd`: off the added words as a long press deletes it, out of the model at once; but [spared], which the
    /// record's forget of its text took out of the model.
    pub fn un_add(&mut self, text: &[u16], spared: &[Entry]) {
        let (stays, entries): (Vec<Entry>, Vec<Entry>) =
            self.added_of(text).into_iter().partition(|e| spared.contains(e));
        self.un_add_all(&entries);
        if let Some(side) = self.main.borrow_mut().as_mut() {
            for e in &stays {
                side.model.list_by_hand(e);
            }
        }
    }

    /// Off the added words and out of the model, nothing forgotten.
    pub fn un_add_all(&mut self, entries: &[Entry]) {
        if entries.is_empty() {
            return;
        }
        self.lists.remove_all(entries);
        if let Some(side) = self.main.borrow_mut().as_mut() {
            for e in entries {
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

    /// `addedPlaces`: those of [entries] and of [texts] however read, with their list positions, for [Lexicon::re_add].
    pub fn added_places(&self, entries: &[Entry], texts: &[Text]) -> Vec<(usize, Entry)> {
        let (entries, texts): (HashSet<&Entry>, HashSet<&Text>) = (entries.iter().collect(), texts.iter().collect());
        let all = self.lists.added_words().into_iter().enumerate();
        all.filter(|(_, e)| entries.contains(e) || texts.contains(&e.text)).collect()
    }

    /// `reAdd`: back where they were, sessions kept; those that were not there.
    pub fn re_add(&mut self, entries: &[(usize, Entry)]) -> Vec<Entry> {
        let back = self.lists.put_back(entries);
        if let Some(side) = self.main.borrow_mut().as_mut() {
            for e in &back {
                side.model.list_by_hand(e);
            }
        }
        back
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
                let mut words: Vec<UserWord> = own
                    .iter()
                    .map(|(e, count)| {
                        let mut w = word(e, kind);
                        w.count = *count;
                        w
                    })
                    .collect();
                words.extend(table_words(learner).into_iter().map(|(im, code, text)| {
                    let mut w = UserWord::new(text, code, kind);
                    w.table = im;
                    w
                }));
                words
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
        let home = self.user(learner);
        let own = home.borrow().as_ref().map_or(0, |s| s.model.own_words().len());
        let learned = own + table_words(learner).len();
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

    /// The lists' [only_kept](WordLists::only_kept).
    pub fn set_only_kept(&mut self, on: bool) {
        self.lists.only_kept = on;
        self.english_blocks().borrow_mut().only_kept = on;
    }

    /// Writes of the lists the disk did not take, so far.
    pub fn refused(&mut self) -> usize {
        self.lists.refused() + self.english_blocks().borrow().refused()
    }

    /// Whether every list of the user's read.
    pub fn lists_read(&mut self) -> bool {
        self.lists.read_whole() && self.english_blocks().borrow().read_whole()
    }

    /// Writes again what the disk refused of the lists; whether all is written.
    pub fn save_lists(&mut self) -> bool {
        // both tried
        let english = self.english_blocks().borrow_mut().save();
        self.lists.save() && english
    }

    /// `clearLists`: 「全部清空」. Whether none of the lists' words is left on the disk.
    pub fn clear_lists(&mut self) -> bool {
        let lists = self.lists.clear();
        let english = self.english_blocks().borrow_mut().clear();
        self.blocked_texts = None;
        self.drop_user();
        lists && english
    }

    /// `phraseBook`: the user's custom phrases over the built-ins, one book for every session, so a phrase
    /// deleted in one is gone from all; while habits are off a fresh one each, built-ins alone.
    pub fn phrases(&self, habits: bool) -> PhraseBook {
        if !habits {
            return PhraseBook::new(CustomPhrases::parse(""), CustomPhrases::built_in(), Box::new(|_| Ok(())));
        }
        let text = self.additions.as_ref().map_or("", |a| a.phrases.as_str());
        let save = told(self.additions.as_ref().and_then(|a| a.save_phrases.clone()), self.on_error.clone());
        let book = || PhraseBook::new(CustomPhrases::parse(text), CustomPhrases::built_in(), save);
        self.phrases.borrow_mut().get_or_insert_with(book).clone()
    }

    /// `commonWords`: read once, one book for every session, as the phrases are.
    pub fn common_words(&self) -> CommonWordBook {
        let text = self.additions.as_ref().map_or("", |a| a.common_words.as_str());
        let save = told(self.additions.as_ref().and_then(|a| a.save_common_words.clone()), self.on_error.clone());
        let read = || CommonWordBook::new(CommonWords::parse(text, &|_| HashMap::new()).words, save);
        self.common_words.borrow_mut().get_or_insert_with(read).clone()
    }
}

impl<'d> Lexicon<'d> {
    /// `removeWords`: an added word becomes untypeable, a learned one forgotten (a table's from every table too), a
    /// blocked one offered again; sessions are the caller's to drop.
    pub fn remove_words(&mut self, words: &[UserWord], learner: &mut Learner) {
        let of = |kind: UserWordKind| -> Vec<Entry> {
            words.iter().filter(|w| w.kind == kind).filter_map(entry_of).collect()
        };
        if words.iter().any(|w| w.kind == UserWordKind::Added) {
            self.remove_added(&of(UserWordKind::Added), learner);
        }
        // one copy of the user's words: a table's goes as the text, from every input, not learned back
        let learned: BTreeSet<Text> =
            words.iter().filter(|w| w.kind == UserWordKind::Learned).map(|w| w.text.clone()).collect();
        forgotten(&learned.into_iter().collect::<Vec<_>>(), learner);
        if words.iter().any(|w| w.kind == UserWordKind::Blocked) {
            self.unblock(&of(UserWordKind::Blocked));
        }
        let english: Vec<Text> = words
            .iter()
            .filter(|w| w.kind == UserWordKind::Blocked && w.pinyin.is_empty())
            .map(|w| w.text.clone())
            .collect();
        self.english_blocks().borrow_mut().unblock(&english);
    }

    /// `removeAdded`: off the added words, untypeable once the model is remade; one no dictionary has is forgotten
    /// first, as it would return from the record as the user's own word.
    fn remove_added(&mut self, entries: &[Entry], learner: &mut Learner) {
        let listed_them = self.main_made;
        let removed = self.lists.remove_all(entries);
        if removed.is_empty() {
            return;
        }
        if let Some(side) = self.main.borrow_mut().as_mut() {
            for e in &removed {
                side.model.unlist_by_hand(e);
            }
        }
        // forgotten in the record as a text, so only those listed at no other reading: its forget unlists every one
        if let Some((back, texts)) = self.self_made(&removed) {
            let mut gone: Vec<Text> = Vec::new();
            for e in back {
                if texts.contains(&e.text) && !gone.contains(&e.text) {
                    gone.push(e.text);
                }
            }
            forgotten(&gone, learner);
        }
        if listed_them {
            self.drop_user();
        }
    }

    /// `selfMade`: of [removed], those neither base nor merged dictionaries have, and the texts no reading anywhere
    /// has; None while the merged dictionaries' words are unknown.
    fn self_made(&mut self, removed: &[Entry]) -> Option<(Vec<Entry>, HashSet<Text>)> {
        let data = self.assets.pinyin;
        let base = UserModel::new(&data.dictionary, &data.vocabulary, None, None, false);
        let mut left: HashSet<&Entry> = removed.iter().filter(|e| !base.knows(e)).collect();
        if left.is_empty() {
            return Some((Vec::new(), HashSet::new()));
        }
        let asked: BTreeSet<Text> = left.iter().map(|e| e.text.clone()).collect();
        let read = word_text::readings(&data.dictionary, &data.vocabulary, &asked, true);
        let mut texts: HashSet<Text> = asked.into_iter().filter(|t| !read.contains_key(t)).collect();
        for e in self.lists.added_words() {
            texts.remove(&e.text);
        }
        // a merged dictionary's word stays; its text is no word of the user's
        if let Some(file) = self.dictionary() {
            left.retain(|e| file.find_entry(e) < 0);
            texts.retain(|t| !file.has_text(t));
        }
        if self.dictionary_unknown() {
            return None;
        }
        Some((removed.iter().filter(|e| left.contains(e)).cloned().collect(), texts))
    }

    /// `reBlock`: undoes an unblock.
    pub fn re_block(&mut self, entries: &[Entry], learner: &mut Learner) {
        if !entries.is_empty() {
            self.block_all(entries, learner);
        }
    }

    /// Adds and blocks (text, pinyin) at once, as a restore or 退回恢复前 merges them; English's have no pinyin. The
    /// lists alone: the record is written whole beside them, and unpinning or unblocking here would change it again.
    pub fn add_listed(&mut self, added: &[(String, String)], blocked: &[(String, String)]) {
        let add: Vec<Entry> = added.iter().filter_map(|(t, p)| word_lists::entry(t, p)).collect();
        let block: Vec<Entry> = blocked.iter().filter_map(|(t, p)| word_lists::blocked_entry(t, p)).collect();
        let english: Vec<Text> = blocked.iter().filter(|(_, p)| p.is_empty()).map(|(t, _)| u16s(t)).collect();
        self.english_blocks().borrow_mut().block(&english);
        self.lists.add_all(&add);
        self.list_blocked(&block);
        self.drop_user();
    }

    /// Takes the [added] words a restore brought off their list, forgetting nothing: 退回恢复前 has put the record back
    /// whole, with what the user had learned of them before.
    pub fn unlist(&mut self, added: &[UserWord]) {
        let entries: Vec<Entry> = added.iter().filter_map(entry_of).collect();
        if !self.lists.remove_all(&entries).is_empty() {
            self.drop_user();
        }
    }

    /// `listLatin`: English's learned [texts] listed spelt by letters for 中英混输, those no longer given unlisted; a
    /// remade model lists all again. [texts] in the order given, as the model numbers what it lists.
    pub fn list_latin(&mut self, texts: &[Text], learner: &mut Learner) {
        let home = self.user(learner);
        let mut home = home.borrow_mut();
        let Some(side) = home.as_mut() else { return };
        let was = if self.latin_in == Some(self.made) { std::mem::take(&mut self.latin) } else { Vec::new() };
        let entries: Vec<Entry> = texts.iter().map(|t| latin_entry(t)).collect();
        let given: HashSet<&Entry> = entries.iter().collect();
        for e in was.iter().filter(|e| !given.contains(e)) {
            side.model.unlist(e);
        }
        let was: HashSet<Entry> = was.into_iter().collect();
        let mut latin = Vec::new();
        for e in entries {
            let listed = was.contains(&e);
            if listed || !side.model.knows(&e) || side.model.pinned_alone(&e) {
                if !listed {
                    side.model.list_latin(&e);
                }
                latin.push(e);
            }
        }
        self.latin = latin;
        self.latin_in = Some(self.made);
    }

    /// `exportWords`: the user's words as an import reads them back.
    pub fn export_words(&mut self, learner: &mut Learner) -> Vec<String> {
        let mut out = Vec::new();
        for kind in [UserWordKind::Added, UserWordKind::Learned, UserWordKind::Blocked] {
            for w in self.user_words(kind, learner) {
                let line = format!("{} {}", lossy(&w.text), lossy(&apostrophed(&w.pinyin)));
                out.push(match kind {
                    // English's, no reading: marked so, since letters alone would read as pinyin
                    UserWordKind::Blocked if w.pinyin.is_empty() => {
                        format!("{}{}", word_list_files::ENGLISH_BLOCK_MARK, lossy(&w.text))
                    }
                    UserWordKind::Blocked => format!("!{line}"),
                    UserWordKind::Learned => format!(
                        "{} {line} {}",
                        word_list_files::LEARNED_MARK,
                        crate::user::source_text::java_float_string(w.count)
                    ),
                    UserWordKind::Added => line,
                });
            }
        }
        out
    }

    /// The lists themselves, for an import.
    pub fn lists(&mut self) -> &mut WordLists {
        &mut self.lists
    }

    pub fn assets(&self) -> &Rc<EngineAssets<'d>> {
        &self.assets
    }
}

/// `entryOf`: as its list keeps it, one syllable a space read back as it was.
pub fn entry_of(w: &UserWord) -> Option<Entry> {
    let (text, pinyin) = (lossy(&w.text), lossy(&apostrophed(&w.pinyin)));
    if w.kind == UserWordKind::Blocked {
        word_lists::blocked_entry(&text, &pinyin)
    } else {
        word_text::entry(&text, &pinyin)
    }
}

/// `Syllables.apostrophed`.
pub fn apostrophed(spaced: &[u16]) -> Text {
    spaced.iter().map(|&c| if c == b' ' as u16 { b'\'' as u16 } else { c }).collect()
}

/// `Syllables.spaced`.
pub fn spaced(apostrophed: &[u16]) -> Text {
    apostrophed.iter().map(|&c| if c == b'\'' as u16 { b' ' as u16 } else { c }).collect()
}

// a Latin word as 中英混输 lists it: a syllable a letter
fn latin_entry(text: &[u16]) -> Entry {
    let lower = |c: u16| if (b'A' as u16..=b'Z' as u16).contains(&c) { c + 32 } else { c };
    let syllables = text.iter().map(|&c| crate::pinyin::letter_syllable(lower(c))).collect();
    Entry { text: text.to_vec(), syllables }
}

// `forgotten`: forgotten in the record, which takes each out of the model
fn forgotten(texts: &[Text], learner: &mut Learner) {
    if texts.is_empty() {
        return;
    }
    let habits = learner.habits();
    crate::learn::Habits::delete_all(&*habits, texts);
}

// `tableWords`: the words tables remembered, as (im, code, text)
fn table_words(learner: &mut Learner) -> Vec<(Text, Text, Text)> {
    let log = learner.log();
    let l = super::learner::locked(&log);
    l.state().table_words.iter().map(|(k, _)| k.clone()).collect()
}

/// 生僻字屏蔽's gate as [Lexicon::gate] lends it: the held words' own.
#[derive(Clone)]
pub struct Gate(Arc<HeldWords>);

impl std::ops::Deref for Gate {
    type Target = CharGate;

    fn deref(&self) -> &CharGate {
        &self.0.gate
    }
}

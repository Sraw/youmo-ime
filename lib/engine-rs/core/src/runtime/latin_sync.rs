// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! English's learned words outside its dictionary typed in 全拼's and 双拼's 中英混输 like the dictionary's Latin words
//! (`LatinSync.kt`): resynced when English's words change, not per pinyin commit.

use super::engines::Engines;
use crate::data::NO_WORD;
use crate::english::EnglishData;
use crate::pinyin::{LatinSource, NineKeyLetters, UserLatinWords};
use crate::text::{Text, lossy};
use std::cell::RefCell;
use std::collections::HashMap;

/// `LatinSync.words`: the spellings the segmenters read, lower case, set anew by [LatinSync]. The owner keeps it
/// beside the data and hands it in ([super::assets::EngineAssets::with_user_latin]), as sessions borrow it as long.
#[derive(Default)]
pub struct UserLatin(RefCell<UserLatinWords>);

impl UserLatin {
    fn set(&self, spellings: Vec<String>) {
        self.0.borrow_mut().set(spellings);
    }
}

impl LatinSource for UserLatin {
    fn for_each_at(&self, input: &[u16], at: usize, visit: &mut dyn FnMut(usize)) {
        self.0.borrow().for_each_at(input, at, visit);
    }

    fn for_each_at_keys(&self, input: &[u16], at: usize, keys: &NineKeyLetters, visit: &mut dyn FnMut(usize)) {
        self.0.borrow().for_each_at_keys(input, at, keys, visit);
    }
}

/// `LatinSync`: what was synced at, and English's data asked once per word.
#[derive(Default)]
pub struct LatinSync {
    // the record's writing, English's version, typing day and the model synced at; None: nothing listed
    at: Option<(i64, i64, i32, u64)>,
    lacks: HashMap<Text, bool>,
}

// letters alone, two or more: what the segmenter spells
fn is_latin(word: &[u16]) -> bool {
    word.len() >= 2
        && word.iter().all(|&c| (b'a' as u16..=b'z' as u16).contains(&c) || (b'A' as u16..=b'Z' as u16).contains(&c))
}

fn lower(word: &[u16]) -> Text {
    word.iter().map(|&c| if (b'A' as u16..=b'Z' as u16).contains(&c) { c + 32 } else { c }).collect()
}

impl LatinSync {
    // `englishHas`'s complement, asked once per word
    fn lacks(&mut self, english: Option<&EnglishData>, word: &[u16]) -> bool {
        *self.lacks.entry(word.to_vec()).or_insert_with(|| english.is_none_or(|d| d.id(word) == NO_WORD))
    }
}

impl Engines<'_> {
    /// `syncLatin`: the user's English words listed while 中英混输 and the habits are on, else none.
    pub(super) fn sync_latin(&mut self) {
        let on = self.settings().latin_words && self.parts.learner.borrow().use_habits;
        let Some(words) = self.parts.assets.user_latin() else { return };
        let mut lexicon = self.parts.lexicon.borrow_mut();
        let mut learner = self.parts.learner.borrow_mut();
        let sync = &mut self.upkeep.latin;
        if !on {
            // none listed, as none is spelled
            if sync.at.take().is_some() {
                lexicon.list_latin(&[], &mut learner);
            }
            words.set(Vec::new());
            return;
        }
        lexicon.user(&mut learner);
        let at = {
            let log = learner.log();
            let log = log.lock().expect("the learning log");
            (log.rewrites(), log.state().english_version, log.state().day, lexicon.made())
        };
        if sync.at == Some(at) {
            return;
        }
        sync.at = Some(at);
        let user = learner.english_user();
        let added = user.added_words();
        let mut typed = user.words();
        // in order, so the pick between spellings and the listing are the same each run
        typed.sort();
        let english = self.parts.assets.english();
        // one spelling of a word learned two ways (github, GitHub): the added one, else the more used
        let mut groups: Vec<(Text, Text)> = Vec::new();
        for w in typed {
            if !is_latin(&w) || !(added.contains(&w) || sync.lacks(english, &w)) {
                continue;
            }
            let key = lower(&w);
            let rank = |x: &Text| (added.contains(x), user.count(x));
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some(slot) => {
                    let (a, b) = (rank(&slot.1), rank(&w));
                    // the first of equals kept, as Kotlin's maxWith
                    if a.0.cmp(&b.0).then_with(|| crate::phrase::java_compare(a.1, b.1)).is_lt() {
                        slot.1 = w;
                    }
                }
                None => groups.push((key, w)),
            }
        }
        let listed: Vec<Text> = groups.iter().map(|(_, w)| w.clone()).collect();
        lexicon.list_latin(&listed, &mut learner);
        words.set(groups.iter().map(|(k, _)| lossy(k)).collect());
    }
}

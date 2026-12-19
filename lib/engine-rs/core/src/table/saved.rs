// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::dictionary::TableDictionary;
use super::merged::Coded;
use crate::learn::{Commit, LearnLog, LearnRecord};
use crate::text::Text;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// `SavedPhrases.Tapped`: a tap's word and the commit that typed it.
#[derive(Clone, Debug, PartialEq)]
pub struct Tapped {
    pub text: Text,
    pub code: Text,
    pub commit: Option<Commit>,
    /// The tap made it the user's word: 撤销 takes that back too.
    pub made: bool,
}

/// Saved words by code, in code order, so the codes a prefix starts are a range.
pub type ByCode = BTreeMap<Text, Vec<Text>>;

/// The words [im]'s table remembered, as the record keeps them (`table/SavedPhrases.kt`): those the table lacks, in
/// saved order; reread as the record's table words change. Without a [log] (habits off) nothing is saved.
pub struct SavedPhrases<'d> {
    table: Rc<TableDictionary<'d>>,
    im: Text,
    log: Option<Arc<Mutex<LearnLog>>>,
    // the last [Tapped]: the notice's 撤销 may reach it, from any session of the table
    tapped: RefCell<Option<Tapped>>,
    // by the record's id and table words' version
    read: RefCell<(u64, i64, Rc<ByCode>)>,
}

fn lock(log: &Mutex<LearnLog>) -> std::sync::MutexGuard<'_, LearnLog> {
    log.lock().unwrap_or_else(|e| e.into_inner())
}

impl<'d> SavedPhrases<'d> {
    pub fn new(table: Rc<TableDictionary<'d>>, im: Text, log: Option<Arc<Mutex<LearnLog>>>) -> Self {
        SavedPhrases { table, im, log, tapped: RefCell::new(None), read: RefCell::new((u64::MAX, -1, Rc::default())) }
    }

    /// `Staged::seen` for this table, kept with the record: whether [text] is to be learned now. Never without one.
    pub fn staged_seen(&self, text: &[u16], before: &[u16], after: &[u16]) -> bool {
        self.log.as_ref().is_some_and(|log| lock(log).staged().seen(&self.im, text, before, after))
    }

    /// The last [Tapped].
    pub fn tapped(&self) -> Option<Tapped> {
        self.tapped.borrow().clone()
    }

    pub fn set_tapped(&self, tapped: Option<Tapped>) {
        *self.tapped.borrow_mut() = tapped;
    }

    /// `saved()`: the map as the record now has it.
    pub fn by_code(&self) -> Rc<ByCode> {
        let Some(log) = &self.log else { return Rc::default() };
        let l = lock(log);
        let s = l.state();
        let mut read = self.read.borrow_mut();
        if read.0 == s.id && read.1 == s.table_words_version {
            return read.2.clone();
        }
        let mut saved = ByCode::new();
        for (im, code, text) in s.table_words.keys() {
            if *im != self.im || code.is_empty() || text.is_empty() {
                continue;
            }
            if self.table.index_of(code, text).is_none() {
                saved.entry(code.clone()).or_default().push(text.clone());
            }
        }
        *read = (s.id, s.table_words_version, Rc::new(saved));
        read.2.clone()
    }

    /// `isSaved`.
    pub fn is_saved(&self, code: &[u16], text: &[u16]) -> bool {
        is_saved(&self.by_code(), code, text)
    }

    /// `saved(code)`: those under [code] exactly.
    pub fn saved(&self, code: &[u16]) -> Vec<Coded> {
        self.by_code().get(code).map(|l| l.iter().map(|t| (code.to_vec(), t.clone())).collect()).unwrap_or_default()
    }

    /// `all`: every one, in code order.
    pub fn all(&self) -> Vec<Coded> {
        self.by_code().iter().flat_map(|(c, l)| l.iter().map(|t| (c.clone(), t.clone()))).collect()
    }

    /// `hasText`: [text] saved under any code.
    pub fn has_text(&self, text: &[u16]) -> bool {
        self.by_code().values().any(|l| l.iter().any(|t| t == text))
    }

    /// `leadsAnywhere`.
    pub fn leads_anywhere(&self, prefix: &[u16]) -> bool {
        let saved = self.by_code();
        if prefix.is_empty() {
            return !saved.is_empty();
        }
        saved.range(prefix.to_vec()..).next().is_some_and(|(c, _)| c.starts_with(prefix) && !past(c, prefix))
    }

    /// `forget`: whether a row was dropped.
    pub fn forget(&self, code: &[u16], text: &[u16]) -> bool {
        let Some(log) = &self.log else { return false };
        let mut l = lock(log);
        let key = (self.im.clone(), code.to_vec(), text.to_vec());
        let Some(&since) = l.state().table_words.get(&key) else { return false };
        let row = LearnRecord::TableWordRow { im: self.im.clone(), code: code.to_vec(), text: text.to_vec(), since };
        l.drop_table_words(&[row]);
        true
    }

    /// `remember`: [text] the user's word, in every input method, read [reading]; with none, saved under [code] in
    /// this table alone. Whether it was made so now; None with no record.
    pub fn remember(&self, code: &[u16], text: &[u16], reading: Option<&[u16]>) -> Option<bool> {
        let mut l = lock(self.log.as_ref()?);
        let Some(reading) = reading else {
            l.remember_table_word(&self.im, code, text);
            return Some(true);
        };
        let made = !l.state().mine.contains_key(text);
        l.make_mine(text, reading);
        Some(made)
    }

    /// What [remember] did for [tapped] taken back.
    pub fn unremember(&self, tapped: &Tapped) {
        self.forget(&tapped.code, &tapped.text);
        if let (true, Some(log)) = (tapped.made, &self.log) {
            lock(log).unmake_mine(&tapped.text);
        }
    }
}

/// `isSaved` of a map read before.
pub fn is_saved(saved: &ByCode, code: &[u16], text: &[u16]) -> bool {
    saved.get(code).is_some_and(|l| l.iter().any(|t| t == text))
}

// Kotlin's subMap ends before prefix + '￿': a code going on with that unit is out
fn past(code: &[u16], prefix: &[u16]) -> bool {
    code.len() > prefix.len() && code[prefix.len()] == 0xFFFF
}

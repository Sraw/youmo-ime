// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::dictionary::TableDictionary;
use super::merged::Coded;
use crate::learn::LearnLog;
use crate::text::Text;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// Saved words by code, in code order, so the codes a prefix starts are a range.
pub type ByCode = BTreeMap<Text, Vec<Text>>;

/// The words [im]'s table remembered, as the record keeps them (`table/SavedPhrases.kt`): those the table lacks, in
/// saved order; reread as the record's table words change. Without a [log] (habits off) nothing is saved.
pub struct SavedPhrases<'d> {
    table: Rc<TableDictionary<'d>>,
    im: Text,
    log: Option<Arc<Mutex<LearnLog>>>,
    // by the record's id and table words' version
    read: RefCell<(u64, i64, Rc<ByCode>)>,
}

fn lock(log: &Mutex<LearnLog>) -> std::sync::MutexGuard<'_, LearnLog> {
    log.lock().unwrap_or_else(|e| e.into_inner())
}

impl<'d> SavedPhrases<'d> {
    pub fn new(table: Rc<TableDictionary<'d>>, im: Text, log: Option<Arc<Mutex<LearnLog>>>) -> Self {
        SavedPhrases { table, im, log, read: RefCell::new((u64::MAX, -1, Rc::default())) }
    }

    /// `Staged::seen` for this table, kept with the record: whether [text] is to be learned now. Never without one.
    pub fn staged_seen(&self, text: &[u16], before: &[u16], after: &[u16]) -> bool {
        self.log.as_ref().is_some_and(|log| lock(log).staged().seen(&self.im, text, before, after))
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

    /// [text] saved under [code] in this table, as 0.7.3 kept its words; false with no record.
    #[cfg(test)]
    pub fn remember(&self, code: &[u16], text: &[u16]) -> bool {
        self.log.as_ref().is_some_and(|log| {
            lock(log).remember_table_word(&self.im, code, text);
            true
        })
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

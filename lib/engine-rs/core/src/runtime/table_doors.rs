// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The doors that ask the tables outside their sessions (`Engines.tableKeys`, `tableKeyboard`,
//! `LexiconFacade.sameCodes`).

use super::engines::Engines;
use super::factory::table_options;
use super::load_error::LoadError;
use super::tables::{Shared, same_code};
use crate::learn::Habits;
use crate::learn::record::{Code, kinds};
use crate::table::{KeyLabels, TableRoots};
use crate::text::{Text, u16s};
use std::collections::BTreeSet;

/// A text and the (im, table word) each table types for it.
pub type SameCodes = (Text, Vec<(String, Text)>);

/// `TableKeyboard`: what a table's keyboard shows.
#[derive(Clone, Debug, PartialEq)]
pub struct TableKeyboard {
    pub im: String,
    /// The non-letter keys it reads.
    pub keys: BTreeSet<u16>,
    pub looking_up: bool,
    pub labels: KeyLabels,
    pub roots: Option<&'static TableRoots>,
    /// Whether it has a 拼 key; 五笔 and 五笔拼音 have ⇧ there.
    pub look_up_key: bool,
}

// Java's Character.isLetter for the keys a table names, all in the BMP
fn is_letter(c: u16) -> bool {
    char::from_u32(u32::from(c)).is_some_and(char::is_alphabetic)
}

impl<'d> Engines<'d> {
    /// `tableKeys`: non-letter keys table [im] reads now; none for other input methods or a table with no session
    /// yet, whose table is not read here.
    pub fn table_keys(&mut self, im: &str) -> BTreeSet<u16> {
        let Some((table, method)) = self.settings().table_method_of(im) else { return BTreeSet::new() };
        let options = (method.options)();
        let Some(session) = self.desk.sessions.get(im) else { return BTreeSet::new() };
        let Some(t) = self.parts.assets.shelf().and_then(|s| s.table(table).ok().flatten()) else {
            return BTreeSet::new();
        };
        let mut keys: Vec<u16> = t.keys.chars().collect();
        keys.extend(options.matching_key);
        keys.extend(options.pinyin_key);
        keys.push(crate::pinyin::SEPARATOR);
        keys.extend(options.selection_keys.iter().copied());
        keys.into_iter().filter(|&c| !is_letter(c) && session.reads(c)).collect()
    }

    /// `tableKeyboard`: what table [im]'s keyboard shows; None for other input methods. Code keys only once its
    /// session is made.
    pub fn table_keyboard(&mut self, im: &str) -> Option<TableKeyboard> {
        let (table, method) = self.settings().table_method_of(im)?;
        let on = self.parts.tables.look_up_mode(table).get();
        let options = table_options(method, self.settings());
        let mut keys = BTreeSet::new();
        if self.desk.sessions.contains_key(im)
            && let Some(t) = self.parts.assets.shelf().and_then(|s| s.table(table).ok().flatten())
        {
            keys.extend(t.keys.chars().chain(options.matching_key).filter(|&c| !is_letter(c)));
        }
        Some(TableKeyboard {
            im: im.to_string(),
            keys,
            looking_up: on && options.look_up_key,
            labels: options.key_labels,
            roots: options.roots,
            look_up_key: options.look_up_key,
        })
    }

    /// `sameCodes`: words of [texts] that tables among [ims] cannot type, with the table words committed first; in
    /// [texts]' order as first found, each with (im, word) in [ims]' order. A table that auto-selects and does not
    /// read fails it all, as Kotlin's throws.
    pub fn same_codes(&mut self, texts: &[Text], ims: &[&str]) -> Result<Vec<SameCodes>, LoadError> {
        let mut out: Vec<SameCodes> = Vec::new();
        let Some(shelf) = self.parts.assets.shelf() else { return Ok(out) };
        let blocks = self.parts.learner.borrow_mut().habits();
        let gate = self.parts.lexicon.borrow_mut().gate();
        // the version typed now: the other's codes are not what the user types
        for &listed in ims {
            let Some((im, method)) = self.settings().table_method_of(listed) else { continue };
            let options = table_options(method, self.settings());
            let kind = kinds::table(&u16s(im));
            // Kotlin reads the table only past this
            if !options.auto_select || options.auto_select_length == 0 {
                continue;
            }
            let Some(t) = self.parts.tables.table(im, shelf, &mut self.parts.learner.borrow_mut())? else {
                continue;
            };
            let shared = Shared::new(t.clone(), self.parts.clone(), false);
            let hidden = |code: &[u16], text: &[u16]| {
                gate.holds(text) || blocks.blocked_under(&Code::new(kind.clone(), code.to_vec())).contains(text)
            };
            for (text, word) in same_code(&t, &shared, &options, texts, &hidden) {
                match out.iter_mut().find(|(t, _)| *t == text) {
                    Some((_, l)) => l.push((listed.to_string(), word)),
                    None => out.push((text, vec![(listed.to_string(), word)])),
                }
            }
        }
        Ok(out)
    }
}

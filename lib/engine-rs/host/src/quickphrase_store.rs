// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `QuickPhraseStore.kt`: what each change makes of the user's quick phrases' files.

use std::borrow::Cow;
use std::collections::HashMap;
use youmo_engine::text::picked::{NOT_TEXT, damaged_utf8, picked_text};

use crate::quickphrase_book::{QuickPhraseEntry, QuickPhraseMine, files};

/// Each use and change rewrites the whole file, which a million short lines (8 MB) would make seconds a tap.
pub const MAX_ENTRIES: usize = 5000;

/// `mine.mb` as read and `mine.used`. A change that says nothing is to be written leaves them as they were.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuickPhraseStore {
    pub mine: QuickPhraseMine,
    pub used: HashMap<QuickPhraseEntry, i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removed {
    pub entry: QuickPhraseEntry,
    pub index: usize,
    pub used_at: Option<i64>,
}

/// `keyless`: added with an all-Chinese key, now their note. `changed`: something is to be written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    pub changed: bool,
    pub added: usize,
    pub duplicates: usize,
    pub too_long: usize,
    pub bad_key: usize,
    pub keyless: usize,
    pub over_limit: usize,
}

impl QuickPhraseStore {
    /// None where a file is not there.
    pub fn read(mine: Option<&[u8]>, used: Option<&str>) -> Self {
        Self {
            mine: mine.map(files::read_mine).unwrap_or_default(),
            used: used.map(files::parse_used).unwrap_or_default(),
        }
    }

    /// False for a duplicate; if `old` is gone meanwhile (deleted from the keyboard), `new` is added.
    pub fn put(&mut self, old: Option<&QuickPhraseEntry>, new: QuickPhraseEntry, now: i64) -> bool {
        let at = old.and_then(|e| self.index_of(e));
        if self.mine.entries.iter().enumerate().any(|(i, e)| Some(i) != at && e.same_as(&new)) {
            return false;
        }
        self.used.insert(new.unfiled(), now);
        match at {
            Some(at) => self.mine.entries[at] = new,
            None => self.mine.entries.push(new),
        }
        true
    }

    pub fn remove(&mut self, entry: &QuickPhraseEntry) -> Option<Removed> {
        let index = self.index_of(entry)?;
        let entry = self.mine.entries.remove(index);
        let used_at = self.used.get(&entry.unfiled()).copied();
        Some(Removed { entry, index, used_at })
    }

    /// False where one the same was added meanwhile, which is kept; its folder deleted meanwhile is made again.
    pub fn restore(&mut self, removed: Removed) -> bool {
        let Removed { entry, index, used_at } = removed;
        if self.mine.entries.iter().any(|e| e.same_as(&entry)) {
            return false;
        }
        if let Some(at) = used_at {
            self.used.insert(entry.unfiled(), at);
        }
        self.mine.entries.insert(index.min(self.mine.entries.len()), entry);
        true
    }

    /// `mine.used` alone to write.
    pub fn mark_used(&mut self, entry: &QuickPhraseEntry, at: i64) -> bool {
        let there = self.index_of(entry).is_some();
        if there {
            self.used.insert(entry.unfiled(), at);
        }
        there
    }

    /// A name that can be one ([files::valid_folder]).
    pub fn add_folder(&mut self, name: &str) -> bool {
        let new = self.folder(name).is_none();
        if new {
            self.mine.folders.push(name.into());
        }
        new
    }

    /// `new` as for [Self::add_folder].
    pub fn rename_folder(&mut self, old: &str, new: &str) -> bool {
        let Some(at) = self.folder(old).filter(|_| new == old || self.folder(new).is_none()) else { return false };
        self.mine.folders[at] = new.into();
        self.refile(old, new);
        true
    }

    /// Its entries are kept out of any folder; how many, None if absent.
    pub fn delete_folder(&mut self, name: &str) -> Option<usize> {
        self.mine.folders.remove(self.folder(name)?);
        Some(self.refile(name, ""))
    }

    /// An error, [NOT_TEXT], for a file that is no text.
    pub fn import(&mut self, bytes: &[u8]) -> Result<Imported, String> {
        let text = match damaged_utf8(bytes) {
            true if bytes.contains(&0) => return Err(NOT_TEXT.into()),
            // the lines that are UTF-8, as fcitx reads a table
            true => Cow::Borrowed(bytes),
            false => Cow::Owned(picked_text(bytes)?.into_bytes()),
        };
        let file = files::parse(&text);
        let size = self.mine.entries.len();
        let mut merged = files::merge(&self.mine.entries, &file.entries, &self.mine.folders, &file.folders);
        let all = merged.entries.len();
        // a list already past the limit (older) is kept whole, nothing added
        merged.entries.truncate(size.max(MAX_ENTRIES));
        let added = &merged.entries[size..];
        let imported = Imported {
            changed: !added.is_empty() || merged.folders != self.mine.folders,
            added: added.len(),
            duplicates: merged.duplicates,
            too_long: merged.too_long,
            bad_key: merged.bad_key,
            keyless: added.iter().filter(|e| e.keyless()).count(),
            over_limit: all - merged.entries.len(),
        };
        if imported.changed {
            self.mine = QuickPhraseMine { entries: merged.entries, folders: merged.folders };
        }
        Ok(imported)
    }

    pub fn mine_text(&self) -> String {
        files::format_mine(&self.mine.entries, &self.mine.folders)
    }

    /// A changed or deleted one leaves no line.
    pub fn used_text(&self) -> String {
        files::format_used(&self.used, &self.mine.entries)
    }

    // folder aside: the keyboard's entry, from a read before the page moved it, still finds it
    fn index_of(&self, entry: &QuickPhraseEntry) -> Option<usize> {
        self.mine.entries.iter().position(|e| e.unfiled() == entry.unfiled())
    }

    fn folder(&self, name: &str) -> Option<usize> {
        self.mine.folders.iter().position(|f| f == name)
    }

    fn refile(&mut self, from: &str, to: &str) -> usize {
        let there = self.mine.entries.iter_mut().filter(|e| e.folder == from);
        there.map(|e| e.folder = to.into()).count()
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's quick phrase files for the settings page and the host's loading (engine-binding's `QuickPhraseFiles`):
//! `quickphrase_book`'s reading, writing, order and checks.

use crate::host::{RsQuickPhraseEntry, RsQuickPhraseUsed};
use crate::text::Utf16;
use std::collections::HashMap;
use youmo_host::quickphrase_book::{QuickPhraseBook, QuickPhraseEntry, files};
use youmo_host::quickphrase_table::QuickPhraseTable;

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsQuickPhraseMine {
    pub entries: Vec<RsQuickPhraseEntry>,
    pub folders: Vec<String>,
}

fn entries(v: Vec<RsQuickPhraseEntry>) -> Vec<QuickPhraseEntry> {
    v.into_iter().map(Into::into).collect()
}

fn told(v: Vec<QuickPhraseEntry>) -> Vec<RsQuickPhraseEntry> {
    v.into_iter().map(Into::into).collect()
}

/// `mine.mb` read: deduplicated, over-long ones dropped, grouped by folder.
#[uniffi::export]
pub fn quick_phrase_read_mine(bytes: Vec<u8>) -> RsQuickPhraseMine {
    let mine = files::read_mine(&bytes);
    RsQuickPhraseMine { entries: told(mine.entries), folders: mine.folders }
}

#[uniffi::export]
pub fn quick_phrase_parse_used(text: String) -> Vec<RsQuickPhraseUsed> {
    files::parse_used(&text).into_iter().map(|(e, at)| RsQuickPhraseUsed { entry: e.into(), at }).collect()
}

/// [mine] as the list shows it: last used first, never used ones in the file's order.
#[uniffi::export]
pub fn quick_phrase_ordered(mine: Vec<RsQuickPhraseEntry>, used: Vec<RsQuickPhraseUsed>) -> Vec<RsQuickPhraseEntry> {
    let used: HashMap<QuickPhraseEntry, i64> = used.into_iter().map(|u| (u.entry.into(), u.at)).collect();
    told(QuickPhraseBook::new(QuickPhraseTable::default(), entries(mine), used).mine())
}

#[uniffi::export]
pub fn quick_phrase_format_mine(entries: Vec<RsQuickPhraseEntry>, folders: Vec<String>) -> String {
    files::format_mine(&self::entries(entries), &folders)
}

// A field's text may hold a lone surrogate (pasted broken text): read as U+FFFD, which no check takes for a key's or a
// space, so each answers as it would for the text as typed.

/// A note or folder name as it is kept: one line, trimmed.
#[uniffi::export]
pub fn quick_phrase_note(raw: Utf16) -> String {
    files::note(&raw.lossy())
}

#[uniffi::export]
pub fn quick_phrase_valid_key(key: Utf16) -> bool {
    files::valid_key(&key.lossy())
}

#[uniffi::export]
pub fn quick_phrase_valid_note(note: Utf16) -> bool {
    files::valid_note(&note.lossy())
}

#[uniffi::export]
pub fn quick_phrase_valid_folder(name: Utf16) -> bool {
    files::valid_folder(&name.lossy())
}

#[uniffi::export]
pub fn quick_phrase_reserved_folder(name: Utf16) -> bool {
    files::reserved_folder(&name.lossy())
}

#[uniffi::export]
pub fn quick_phrase_reserved_folders() -> Vec<String> {
    files::RESERVED_FOLDERS.iter().map(|s| s.to_string()).collect()
}

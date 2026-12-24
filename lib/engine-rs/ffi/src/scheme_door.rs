// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 我的双拼方案 (`board`'s `scheme_page`) for Android: this only converts.

use std::collections::HashMap;
use youmo_board::scheme_page as page;

/// The scheme typed with: [stored] its setting's value, [scheme] its name to the boards, [missing] the name of the one
/// chosen where it does not read, [notice] what to say then.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsSchemeInUse {
    pub stored: String,
    pub scheme: String,
    pub semicolon: bool,
    pub missing: Option<String>,
    pub notice: Option<String>,
}

/// A choice of 双拼方案: [own], the user's; [reads] false: its file is broken.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsSchemeRow {
    pub stored: String,
    pub name: String,
    pub own: bool,
    pub in_use: bool,
    pub reads: bool,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsSchemeKey {
    pub key: String,
    pub initials: String,
    pub finals: String,
}

/// 键位图: the letter rows, and how a syllable with no initial is typed.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsSchemeMap {
    pub rows: Vec<Vec<RsSchemeKey>>,
    pub zero: String,
}

/// A scheme by its setting's value, and its name or what is said of it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsSchemeNamed {
    pub stored: String,
    pub said: String,
}

/// A file before it is imported; [error]: why it cannot be, the rest empty. [twin_same_keys]: [twin] has its keys too.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsSchemeLook {
    pub error: Option<String>,
    pub name: String,
    pub map: RsSchemeMap,
    pub notes: Vec<String>,
    pub same_as: Option<RsSchemeNamed>,
    pub twin: Option<RsSchemeNamed>,
    pub twin_same_keys: bool,
}

/// A change's outcome: [error] what to say, else the scheme's [id], and [notes], what of its text went unused.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsSchemeKept {
    pub error: Option<String>,
    pub id: String,
    pub notes: Vec<String>,
}

fn map_of(m: page::KeyMap) -> RsSchemeMap {
    let key = |k: page::MapKey| RsSchemeKey { key: k.key, initials: k.initials, finals: k.finals };
    RsSchemeMap { rows: m.rows.into_iter().map(|r| r.into_iter().map(key).collect()).collect(), zero: m.zero }
}

fn named((stored, said): (String, String)) -> RsSchemeNamed {
    RsSchemeNamed { stored, said }
}

fn kept(k: page::Kept) -> RsSchemeKept {
    match k {
        Ok(d) => RsSchemeKept { error: None, id: d.id, notes: d.notes },
        Err(e) => RsSchemeKept { error: Some(e), id: String::new(), notes: Vec::new() },
    }
}

/// The scheme the setting names, read for this process: before a board is made, and again where its file may have
/// changed.
#[uniffi::export]
pub fn scheme_in_use(user_dir: String, stored: String) -> RsSchemeInUse {
    let s = page::in_use(&user_dir, &stored);
    RsSchemeInUse { stored: s.stored, scheme: s.scheme, semicolon: s.semicolon, missing: s.missing, notice: s.notice }
}

#[uniffi::export]
pub fn scheme_rows(user_dir: String, stored: String) -> Vec<RsSchemeRow> {
    let row =
        |r: page::Row| RsSchemeRow { stored: r.stored, name: r.name, own: r.own, in_use: r.in_use, reads: r.reads };
    page::rows(&user_dir, &stored).into_iter().map(row).collect()
}

/// Empty for one never here; a deleted one says so.
#[uniffi::export]
pub fn scheme_name(user_dir: String, stored: String) -> String {
    page::name_of(&user_dir, &stored)
}

#[uniffi::export]
pub fn scheme_ready_made(user_dir: String) -> Vec<RsSchemeNamed> {
    page::ready(&user_dir).into_iter().map(named).collect()
}

#[uniffi::export]
pub fn scheme_add_ready(user_dir: String, id: String) -> RsSchemeKept {
    kept(page::add_ready(&user_dir, &id))
}

#[uniffi::export]
pub fn scheme_map(user_dir: String, stored: String) -> Option<RsSchemeMap> {
    page::map(&user_dir, &stored).map(map_of)
}

/// [bytes], a file's of the name [file], or a pasted text's.
#[uniffi::export]
pub fn scheme_look(user_dir: String, bytes: Vec<u8>, file: String) -> RsSchemeLook {
    let l = page::look(&user_dir, &bytes, &file);
    RsSchemeLook {
        error: l.error,
        name: l.name,
        map: map_of(l.map),
        notes: l.notes,
        same_as: l.same_as.map(named),
        twin: l.twin.map(named),
        twin_same_keys: l.twin_same_keys,
    }
}

/// [over]: the user's scheme it replaces, empty for a new one.
#[uniffi::export]
pub fn scheme_keep(user_dir: String, bytes: Vec<u8>, name: String, over: String) -> RsSchemeKept {
    kept(page::keep(&user_dir, &bytes, &name, &over))
}

#[uniffi::export]
pub fn scheme_rename(user_dir: String, id: String, name: String) -> RsSchemeKept {
    kept(page::rename(&user_dir, &id, &name))
}

#[uniffi::export]
pub fn scheme_delete(user_dir: String, id: String) -> RsSchemeKept {
    kept(page::delete(&user_dir, &id))
}

/// What is shared, saved and edited; None where it does not read.
#[uniffi::export]
pub fn scheme_text(user_dir: String, id: String) -> Option<String> {
    page::text(&user_dir, &id)
}

#[uniffi::export]
pub fn scheme_file_name(user_dir: String, id: String) -> String {
    page::file_name(&user_dir, &id)
}

/// A layout's `{sp-hint:q}` by its name, for the scheme typed with: the boards' texts take them.
#[uniffi::export]
pub fn scheme_key_hints(scheme: String) -> HashMap<String, String> {
    page::key_hints(&scheme).into_iter().collect()
}

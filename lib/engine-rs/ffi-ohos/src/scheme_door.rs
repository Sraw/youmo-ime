// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 我的双拼方案 (`board`'s `scheme_page`) for HarmonyOS: this only converts.

use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::Uint8Array;
use std::collections::HashMap;
use youmo_board::scheme_page as page;

/// The scheme typed with: [stored] its setting's value, [scheme] its name to the boards, [missing] the name of the one
/// chosen where it does not read, [notice] what to say then.
#[napi(object)]
pub struct SchemeInUse {
    pub stored: String,
    pub scheme: String,
    pub semicolon: bool,
    pub missing: Option<String>,
    pub notice: Option<String>,
}

/// A choice of 双拼方案: [own], the user's; [reads] false: its file is broken.
#[napi(object)]
pub struct SchemeRow {
    pub stored: String,
    pub name: String,
    pub own: bool,
    pub in_use: bool,
    pub reads: bool,
}

#[napi(object)]
pub struct SchemeKey {
    pub key: String,
    pub initials: String,
    pub finals: String,
}

/// 键位图: the letter rows, and how a syllable with no initial is typed.
#[napi(object)]
pub struct SchemeMap {
    pub rows: Vec<Vec<SchemeKey>>,
    pub zero: String,
}

/// A scheme by its setting's value, and its name or what is said of it.
#[napi(object)]
pub struct SchemeNamed {
    pub stored: String,
    pub said: String,
}

/// A file before it is imported; [error]: why it cannot be, the rest empty.
#[napi(object)]
pub struct SchemeLook {
    pub error: Option<String>,
    pub name: String,
    pub map: SchemeMap,
    pub notes: Vec<String>,
    pub same_as: Option<SchemeNamed>,
    pub twin: Option<SchemeNamed>,
}

/// A change's outcome: [error] what to say, else the scheme's [id], and [notes], what of its text went unused.
#[napi(object)]
pub struct SchemeKept {
    pub error: Option<String>,
    pub id: String,
    pub notes: Vec<String>,
}

fn map_of(m: page::KeyMap) -> SchemeMap {
    let key = |k: page::MapKey| SchemeKey { key: k.key, initials: k.initials, finals: k.finals };
    SchemeMap { rows: m.rows.into_iter().map(|r| r.into_iter().map(key).collect()).collect(), zero: m.zero }
}

fn named((stored, said): (String, String)) -> SchemeNamed {
    SchemeNamed { stored, said }
}

fn kept(k: page::Kept) -> SchemeKept {
    match k {
        Ok(d) => SchemeKept { error: None, id: d.id, notes: d.notes },
        Err(e) => SchemeKept { error: Some(e), id: String::new(), notes: Vec::new() },
    }
}

/// The scheme the setting names, read for this process: before a board is made, and again where its file may have
/// changed.
#[napi(catch_unwind)]
pub fn scheme_in_use(user_dir: String, stored: String) -> SchemeInUse {
    let s = page::in_use(&user_dir, &stored);
    SchemeInUse { stored: s.stored, scheme: s.scheme, semicolon: s.semicolon, missing: s.missing, notice: s.notice }
}

#[napi(catch_unwind)]
pub fn scheme_rows(user_dir: String, stored: String) -> Vec<SchemeRow> {
    let row = |r: page::Row| SchemeRow { stored: r.stored, name: r.name, own: r.own, in_use: r.in_use, reads: r.reads };
    page::rows(&user_dir, &stored).into_iter().map(row).collect()
}

/// Empty for one never here; a deleted one says so.
#[napi(catch_unwind)]
pub fn scheme_name(user_dir: String, stored: String) -> String {
    page::name_of(&user_dir, &stored)
}

#[napi(catch_unwind)]
pub fn scheme_ready_made(user_dir: String) -> Vec<SchemeNamed> {
    page::ready(&user_dir).into_iter().map(named).collect()
}

#[napi(catch_unwind)]
pub fn scheme_add_ready(user_dir: String, id: String) -> SchemeKept {
    kept(page::add_ready(&user_dir, &id))
}

#[napi(catch_unwind)]
pub fn scheme_map(user_dir: String, stored: String) -> Option<SchemeMap> {
    page::map(&user_dir, &stored).map(map_of)
}

/// [bytes], a file's of the name [file], or a pasted text's.
#[napi(catch_unwind)]
pub fn scheme_look(user_dir: String, bytes: Uint8Array, file: String) -> SchemeLook {
    let l = page::look(&user_dir, &bytes, &file);
    SchemeLook {
        error: l.error,
        name: l.name,
        map: map_of(l.map),
        notes: l.notes,
        same_as: l.same_as.map(named),
        twin: l.twin.map(named),
    }
}

/// [over]: the user's scheme it replaces, empty for a new one.
#[napi(catch_unwind)]
pub fn scheme_keep(user_dir: String, bytes: Uint8Array, name: String, over: String) -> SchemeKept {
    kept(page::keep(&user_dir, &bytes, &name, &over))
}

#[napi(catch_unwind)]
pub fn scheme_rename(user_dir: String, id: String, name: String) -> SchemeKept {
    kept(page::rename(&user_dir, &id, &name))
}

#[napi(catch_unwind)]
pub fn scheme_delete(user_dir: String, id: String) -> SchemeKept {
    kept(page::delete(&user_dir, &id))
}

/// What is shared, saved and edited; None where it does not read.
#[napi(catch_unwind)]
pub fn scheme_text(user_dir: String, id: String) -> Option<String> {
    page::text(&user_dir, &id)
}

#[napi(catch_unwind)]
pub fn scheme_file_name(user_dir: String, id: String) -> String {
    page::file_name(&user_dir, &id)
}

/// A layout's `{sp-hint:q}` by its name, for the scheme typed with: the boards' texts take them.
#[napi(catch_unwind)]
pub fn scheme_key_hints(scheme: String) -> HashMap<String, String> {
    page::board_name(&scheme).map_or_else(HashMap::new, |s| page::key_hints(s).into_iter().collect())
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 0.5's `popup_overrides` and `t9_symbols` as `key_lists` (ime-core's `KeyListsMigration`); pure, so it can run again on
//! the old keys and agree.

use youmo_scene::keys::{DefaultList, FUNCTION, Form, KeyId, KeyboardVariant, key_defaults};
use youmo_scene::kt::{OBuild, OMap, is_whitespace, len16};
use youmo_scene::skin::text::lines;

use crate::key_lists::{First, HEADER, HEADER_1, KeyLists, MAX_ITEMS, UserList, rejects, trimmed};

/// `text` `@1` first; what could not be kept, a line each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Migrated {
    pub text: String,
    pub lost: Vec<String>,
}

// 0.5's characters of the keys that are on every keyboard now, or on 注音九键's
const BY_CHARACTER: [(&str, &str); 5] =
    [(",", "fn/comma"), (".", "fn/period"), ("?", "zy9/question"), ("!", "zy9/exclam"), ("~", "zy9/tilde")];

pub fn migrate(popup_overrides: &str, t9_symbols: &str) -> Migrated {
    let mut lists = OBuild::new();
    let lost = from_characters(&popups(popup_overrides), &mut lists);
    for (digit, symbols) in nine_symbols(t9_symbols) {
        // what the user set (the old defaults, 1's full width and as is, are none: its default is the punctuation's list now)
        lists.put(KeyId(format!("t9/{digit}")), UserList::set(symbols, First::Default));
    }
    let mut kept = lists.done();
    kept.retain(|(id, list)| !same(list, default_of(id, &KeyboardVariant::new(Form::Nine)).as_ref()));
    // `@1`'s: made `@2`'s by `upgrade`; its own first line dropped whichever it is
    let stored = KeyLists::new(kept).serialize();
    Migrated { text: format!("{HEADER_1}{}", stored.find('\n').map_or("", |at| &stored[at..])), lost }
}

/// 0.5's long presses, a line per key: its label, then its items, apart by whitespace (full-width too); a later line
/// wins.
fn popups(text: &str) -> OBuild<String, Vec<String>> {
    let mut table = OBuild::new();
    for line in lines(text) {
        let mut tokens = line.split_whitespace().map(String::from);
        if let Some(label) = tokens.next() {
            table.put(label, tokens.collect());
        }
    }
    table
}

fn from_characters(popups: &OBuild<String, Vec<String>>, lists: &mut OBuild<KeyId, UserList>) -> Vec<String> {
    let mut lost = Vec::new();
    for (label, items) in popups.entries() {
        // a 0.5 list: the first item the first, as it was there
        let list = || if items.is_empty() { UserList::off() } else { UserList::set(items.clone(), First::Default) };
        match label.as_bytes() {
            [b'a'..=b'z'] => lists.put(KeyId(format!("full/{label}")), list()),
            // Shift showed the lower case's in capitals: the same said twice; another list of its own is lost
            [b'A'..=b'Z'] => {
                if popups.get(&label.to_lowercase()).map(|l| upper(l)).as_ref() != Some(items) {
                    lost.push(format!("L2 {label} {}", items.join(" ")));
                }
            }
            _ => match BY_CHARACTER.iter().find(|(c, _)| c == label) {
                Some((_, id)) => lists.put(KeyId(id.to_string()), list()),
                None => lost.push(format!("L1 {label} {}", items.join(" "))),
            },
        }
    }
    lost
}

// the capitals Shift showed of a lower case list: "ß" has none of its length
fn upper(items: &[String]) -> Vec<String> {
    distinct(items.iter().map(|s| Some(s.to_uppercase()).filter(|u| len16(u) == len16(s)).unwrap_or_else(|| s.clone())))
}

fn distinct(items: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    items.filter(|i| seen.insert(i.clone())).collect()
}

/// `nine` for 九键's row, else as 拼音's keyboard has it, the one 0.5 showed; only the keys `migrate` makes.
fn default_of(id: &KeyId, nine: &KeyboardVariant) -> Option<DefaultList> {
    let no_first = |text| key_defaults::preset(text, false).map(|l| DefaultList::new(l.row, l.symbols, None));
    match (id.form(), id.key()) {
        (FUNCTION, key) => key_defaults::function(key),
        ("full", key) => key_defaults::preset(key, false),
        ("t9", key) => match key.as_bytes() {
            [d @ b'1'..=b'9'] => Some(key_defaults::nine(char::from(*d), nine)),
            _ => None,
        },
        // function keys: their symbols, no first
        ("zy9", "question") => no_first("?"),
        ("zy9", "exclam") => no_first("!"),
        ("zy9", "tilde") => key_defaults::preset("~", false),
        _ => None,
    }
}

/// `migrate`'s `@1` `text` as `@2`'s, any other as it is, so it can run again and agree: a first other than `*` is not
/// read (a beta's stored `@1` loses it). 九键's digits' `set` is its row as the editor shows it, then its symbols not in
/// it; first written as none `!`, the list's first `*`, else the item.
pub fn upgrade(text: &str, nine_letters: &[(char, String)]) -> String {
    if !KeyLists::is_version_1(text) {
        return text.into();
    }
    let body = trimmed(text).split_once('\n').map_or("", |t| t.1);
    let Some(old) = KeyLists::parse(&format!("{HEADER}\n{body}"), false) else { return text.into() };
    let nine = KeyboardVariant { nine_letters: nine_letters.to_vec(), ..KeyboardVariant::new(Form::Nine) };
    let upgrade = |(id, l): &(KeyId, UserList)| (id.clone(), if l.off { l.clone() } else { upgraded(id, l, &nine) });
    KeyLists::new(old.lists().iter().map(upgrade)).serialize()
}

fn upgraded(id: &KeyId, list: &UserList, nine: &KeyboardVariant) -> UserList {
    let default = default_of(id, nine);
    let row: Vec<&String> = default.iter().flat_map(|d| &d.row).map(|i| &i.text).collect();
    let symbols: Vec<&String> = list.items.iter().filter(|i| !row.contains(i)).collect();
    let items: Vec<String> = row.iter().chain(&symbols).take(MAX_ITEMS).map(|i| i.to_string()).collect();
    // migrate's lists all have their default's first: its default's if in its row, none where it has none, else the first
    // symbol
    let first = match default.as_ref().map(|d| d.first.as_ref()) {
        Some(None) => None,
        Some(Some(f)) if row.contains(&&f.text) => Some(&f.text).filter(|f| items.contains(f)),
        _ => symbols.first().copied(),
    };
    // off as the editor stores it, not an empty set that only `parse` reads as off
    if items.is_empty() {
        return UserList::off();
    }
    let first = First::to_store(first.map(String::as_str), &items);
    UserList::set(items, first)
}

fn same(list: &UserList, default: Option<&DefaultList>) -> bool {
    match default {
        None => list.off,
        Some(d) => !list.off && list.first == First::Default && d.symbols.iter().map(|i| &i.text).eq(&list.items),
    }
}

/// Lines of keys 1 to 9 set otherwise than [NINE_DEFAULTS], kept as that version kept them; a later line wins.
fn nine_symbols(text: &str) -> OMap<char, Vec<String>> {
    let mut edited: OMap<char, Vec<String>> = Vec::new();
    for line in lines(text) {
        let mut parts = line.split(' ').filter(|p| !p.is_empty());
        let Some([digit @ b'1'..=b'9']) = parts.next().map(str::as_bytes) else { continue };
        let mut kept = distinct(parts.filter(|s| nine_allowed(s)).map(String::from));
        kept.truncate(NINE_MAX);
        edited.retain(|(d, _)| *d != char::from(*digit));
        if kept != NINE_DEFAULTS[usize::from(digit - b'1')] {
            edited.push((char::from(*digit), kept));
        }
    }
    edited
}

fn nine_allowed(symbol: &str) -> bool {
    if symbol.chars().any(is_whitespace) || rejects(symbol) {
        return false;
    }
    let mut chars = symbol.chars();
    match (chars.next(), chars.next()) {
        // İ and K (the kelvin sign) are i and k in lower case
        (Some(c), None) => !c.is_ascii_digit() && !c.to_lowercase().next().is_some_and(|l| l.is_ascii_lowercase()),
        _ => true,
    }
}

const NINE_MAX: usize = 10;

const NINE_DEFAULTS: [&[&str]; 9] = [
    &["…", "：", "；", "~", ".", "-", "@", "、", "“", "”"],
    &["@", "!", "\""],
    &["+", "-"],
    &["=", "/"],
    &["#", "(", ")"],
    &["\\", "~"],
    &["*"],
    &["?"],
    &[":", "'"],
];

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A layout's letter groups as the engine reads a grouped keyboard (ime-core's `SceneGroups`): exactly the built-in groups in
//! any order is the built-in [NineKeyLetters] (codes and learning unchanged); another grouping of a to z is one of its own.

use youmo_engine::pinyin::NineKeyLetters;
use youmo_scene::kt::{OMap, oget};
use youmo_scene::layout::model::{Cell, Fragment, Key, Layout, Part};

/// One key's group, as `rows` (`pq rs`) says where a tap falls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// Tells two keys of the same letters apart.
    pub id: String,
    pub letters: String,
    pub written: String,
    /// Two letters or more, its `lean=` not off; whether the engine places taps is its keyboard's.
    pub leans: bool,
}

/// An included fragment's where it is included; a key's own letters, whatever its condition.
pub fn of(layout: &Layout, fragments: &OMap<String, Fragment>) -> Vec<Group> {
    let rows = layout.parts.iter().flat_map(|part| match part {
        Part::Row(row) => std::slice::from_ref(row),
        Part::Include(i) => oget(fragments, i.src.as_str()).map_or(&[][..], |f| &f.rows),
    });
    let group = |k: &Key| {
        let l = k.letters.as_ref()?;
        Some(Group { id: k.id.clone(), letters: l.group(), written: l.rows.join(" "), leans: k.leans() })
    };
    let keys = rows.flat_map(|row| &row.cells).filter_map(|cell| if let Cell::Key(k) = cell { Some(k) } else { None });
    keys.filter_map(group).collect()
}

/// None where they make none; pure: not in use till the session says so.
pub fn letters(groups: &[&str]) -> Option<NineKeyLetters> {
    NineKeyLetters::fits(groups).then(|| NineKeyLetters::custom(groups))
}

/// The groups that lean; `groups` a layout's, None (or other groups than the keyboard's): the 14 and 18 keys' two-letter
/// ones (the engine does not place 双拼's 18-key taps).
pub fn leaning(expected: &NineKeyLetters, groups: Option<&[Group]>) -> Vec<String> {
    match groups.filter(|g| mismatch(g, expected).is_none()) {
        Some(groups) => groups.iter().filter(|g| g.leans).map(|g| g.letters.clone()).collect(),
        None if built_in(expected) => expected.tag().split(',').filter(|g| g.len() >= 2).map(String::from).collect(),
        None => vec![],
    }
}

fn built_in(letters: &NineKeyLetters) -> bool {
    letters == NineKeyLetters::g14() || letters == NineKeyLetters::g18()
}

/// Why a layout goes by whole, the built-in keyboard drawn and typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Its groups make no keyboard.
    NoKeyboard,
    /// They make another than the one wanted.
    Another,
    /// They lack a key 双拼's scheme types, or are too few for it.
    LacksKey,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Taken {
    /// Its codes, record and wiring as they always were.
    BuiltIn,
    /// Typed as the input method's own keyboard, of the groups as written.
    Own(NineKeyLetters),
    Refused(Refused),
}

/// Whose keyboard a layout's own groups would be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typist {
    Pinyin,
    /// `semicolon`: its scheme types `;`.
    Shuangpin {
        semicolon: bool,
    },
}

impl Typist {
    fn types_on(self, letters: &NineKeyLetters) -> bool {
        match self {
            Typist::Pinyin => true,
            Typist::Shuangpin { semicolon } => letters.types_shuangpin(semicolon),
        }
    }
}

pub fn taken(groups: &[Group], expected: &NineKeyLetters, typist: Typist) -> Taken {
    match mismatch(groups, expected) {
        None => Taken::BuiltIn,
        Some(Mismatch::Made(made)) if built_in(&made) => Taken::Refused(Refused::Another),
        Some(Mismatch::Made(made)) if !typist.types_on(&made) => Taken::Refused(Refused::LacksKey),
        Some(Mismatch::Made(_)) => {
            Taken::Own(NineKeyLetters::custom(&groups.iter().map(|g| g.written.as_str()).collect::<Vec<_>>()))
        }
        Some(Mismatch::NoKeyboard) => Taken::Refused(Refused::NoKeyboard),
    }
}

enum Mismatch {
    NoKeyboard,
    Made(NineKeyLetters),
}

// None where they are its groups in any order
fn mismatch(groups: &[Group], expected: &NineKeyLetters) -> Option<Mismatch> {
    match letters(&groups.iter().map(|g| g.letters.as_str()).collect::<Vec<_>>()) {
        Some(made) if made == *expected => None,
        Some(made) => Some(Mismatch::Made(made)),
        None => Some(Mismatch::NoKeyboard),
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a layout's action does and what a long press's item or a swipe's first types (ime-core's `SceneAction` and
//! `KeyOutput`).

use youmo_scene::keys::{Commit, Item};
use youmo_scene::layout::reader;

/// A layout action (the layout reader's `ACTION_PATTERNS`) as what it does; `Placeholder`s map by the keyboard's own
/// table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneAction {
    Key(String),
    Sym(String),
    Layout(String),
    /// `None` (`picker:`): the one shown last.
    Picker(Option<String>),
    Commit(String),
    Code(u32),
    /// Typed, or its candidate picked while typing.
    Keypad(i32),
    Caps {
        lock: bool,
    },
    Shortcut(String),
    EmojiSearch {
        on: bool,
    },
    Command(String),
    Placeholder(String),
    /// A key's `letters=` with no `send=`: its code by where the finger fell, as the engine reads the groups.
    Group(String),
}

impl SceneAction {
    /// None for anything outside the vocabulary (the reader lets none through).
    pub fn of(raw: &str) -> Option<Self> {
        if one_char(raw) {
            return Some(Self::Key(raw.into()));
        }
        let Some((kind, arg)) = raw.split_once(':').filter(|(kind, arg)| is_kind(kind) && !arg.contains(LINE_ENDS))
        else {
            return Some(if raw == "caps" { Self::Caps { lock: false } } else { Self::Command(raw.into()) });
        };
        let some = |arg: &str| (!arg.is_empty()).then(|| arg.to_string());
        match kind {
            "sym" => Some(Self::Sym(arg.into())),
            "layout" => some(arg).map(Self::Layout),
            "picker" => Some(Self::Picker(some(arg))),
            "commit" => Some(Self::Commit(arg.into())),
            "code" => reader::code_point(raw).map(Self::Code),
            "keypad" => arg.parse().ok().filter(|d| (0..=9).contains(d)).map(Self::Keypad),
            "caps" => (arg == "lock").then_some(Self::Caps { lock: true }),
            "shortcut" => Some(Self::Shortcut(arg.into())),
            "emoji-search" => ["on", "off"].contains(&arg).then_some(Self::EmojiSearch { on: arg == "on" }),
            "action" => Some(Self::Placeholder(arg.into())),
            _ => None,
        }
    }
}

// what a Kotlin regex's `.` leaves out
const LINE_ENDS: [char; 5] = ['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'];

fn is_kind(head: &str) -> bool {
    !head.is_empty() && head.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
}

fn one_char(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some() && chars.next().is_none()
}

/// One way, whatever popup chose it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyOutput {
    /// One code point typed as a key, through the keyboard's own reading (九键 letters, 注音 symbols).
    Press(String),
    /// An as-is item, or one of several code points.
    Text(String),
    /// Its candidate picked while typing, else the digit.
    Keypad(char),
    /// A layout's `<item send=…>`.
    Action(SceneAction),
}

impl KeyOutput {
    /// None for an action no build reads.
    pub fn of(item: &Item) -> Option<Self> {
        match &item.commit {
            Commit::AsKey if one_char(&item.text) => Some(Self::Press(item.text.clone())),
            Commit::AsKey | Commit::AsIs => Some(Self::Text(item.text.clone())),
            Commit::Keypad(digit) => Some(Self::Keypad(*digit)),
            Commit::Action(send) => SceneAction::of(send).map(Self::Action),
        }
    }
}

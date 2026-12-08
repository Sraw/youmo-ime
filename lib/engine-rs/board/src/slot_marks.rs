// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a key's swipe slots draw on it (ime-core's `SceneMarks`).

use youmo_engine::phrase::Now;
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::icons::SHORT_TEXT;
use youmo_scene::keys::slot_defaults::icon;
use youmo_scene::kt::{OMap, oget};

use crate::mark_text;
use crate::shortcut::{KeyCommand, KeyShortcut, typed};
use crate::swipe_slots::SwipeSlot;

/// As a swipe's text is ([mark_text]): two characters as seen and 「…」; typed and said whole.
pub fn symbol(first: &str) -> MarkContent {
    MarkContent::Symbol(mark_text::of(first))
}

/// `now` asked of a text of variables alone: marks are made at each state, some 30-70 slots.
pub fn content(shortcut: &KeyShortcut, now: &dyn Fn() -> Now) -> MarkContent {
    let text = match shortcut {
        KeyShortcut::Command(command) => return MarkContent::Icon(icon(command.key())),
        KeyShortcut::Text { text, variables: true } => &typed(text, true, &now()),
        KeyShortcut::Text { text, .. } => text,
        KeyShortcut::None => "",
    };
    if text.is_empty() {
        return MarkContent::Empty;
    }
    // at most two characters as seen, the rest an ellipsis: the bubble shows it whole
    MarkContent::text(mark_text::of(text), mark_text::shorter(text), None)
}

/// A slot's 显示为 ([SwipeSlot::label]) or an `as_text` command's name in `command_texts` (the app's language), each
/// drawn whole as a name is; a label cut as a text slot's where that has no room, then the text's sign or the command's
/// icon, also where the language names no such command. Nothing for [SwipeSlot::First]: the key's corner is its.
pub fn of(slot: &SwipeSlot, command_texts: &OMap<KeyCommand, String>, now: &dyn Fn() -> Now) -> MarkContent {
    match slot {
        SwipeSlot::Text { label: Some(label), .. } => named(label, SHORT_TEXT.into()),
        SwipeSlot::Command { command, as_text: true, label } => {
            let icon = icon(command.key());
            // a command this language doesn't name (English's strokes) can't be ticked here, so its icon, the label kept
            // for another
            match (oget(command_texts, command).filter(|name| !name.is_empty()), label) {
                (None, _) => MarkContent::Icon(icon),
                (_, Some(label)) => named(label, icon),
                (Some(name), None) => MarkContent::text(name, None, Some(icon)),
            }
        }
        _ => content(&slot.shortcut(), now),
    }
}

fn named(label: &str, sign: String) -> MarkContent {
    let text = mark_text::line(label);
    let shorter = Some(mark_text::of(&text)).filter(|s| *s != text).or_else(|| mark_text::shorter(&text));
    MarkContent::Text { text, shorter, sign, named: true }
}

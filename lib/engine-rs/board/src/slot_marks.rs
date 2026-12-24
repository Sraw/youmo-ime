// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a key's swipe slots draw on it (ime-core's `SceneMarks`).

use youmo_engine::phrase::{Now, TextVariables};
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
    let text: &str = match shortcut {
        KeyShortcut::Command(command) => return MarkContent::Icon(icon(command.key())),
        KeyShortcut::Text { text, variables: true } => &typed(text, true, &now()),
        KeyShortcut::Text { text, .. } => text,
        KeyShortcut::Press(c) => return symbol(&c.to_string()),
        KeyShortcut::None => "",
    };
    if text.is_empty() {
        return MarkContent::Empty;
    }
    // whitespace alone is its signs, which a line would drop
    if mark_text::line(text).is_empty() {
        return MarkContent::text(mark_text::of(text), mark_text::shorter(text), None);
    }
    // whole, as a name is: squeezed, then two characters and 「…」, then one, where the key has no room
    named(text, SHORT_TEXT.into())
}

/// A slot's 显示为 ([SwipeSlot::label], its variables filled in as the text's are) or an `as_text` command's name in
/// `command_texts` (the app's language), each drawn whole as a name is; a label cut as a text slot's where that has no
/// room, then the text's sign or the command's icon, also where the language names no such command. Nothing for
/// [SwipeSlot::First]: the key's corner is its.
pub fn of(slot: &SwipeSlot, command_texts: &OMap<KeyCommand, String>, now: &dyn Fn() -> Now) -> MarkContent {
    match slot {
        SwipeSlot::Text { label: Some(label), variables, .. } => {
            let fills_in = *variables && TextVariables::fills_in(label);
            named(&if fills_in { typed(label, true, &now()) } else { label.clone() }, SHORT_TEXT.into())
        }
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

// a text's own (its sign the text's) steps down to one character and 「…」 before the sign, as 0.7.2's cut text did; a
// command's name goes to its icon after two
fn named(label: &str, sign: String) -> MarkContent {
    let text = mark_text::line(label);
    let (two, one) = (Some(mark_text::of(&text)).filter(|s| *s != text), mark_text::shorter(&text));
    let (shorter, shortest) = match two {
        Some(two) => (Some(two), one.filter(|_| sign == SHORT_TEXT)),
        None => (one, None),
    };
    MarkContent::Text { text, shorter, shortest, sign, named: true }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_slots::now_of;

    const NOW: i64 = 20261114090500;

    fn named_text(text: &str, shorter: &str, shortest: Option<&str>) -> MarkContent {
        let shortest = shortest.map(String::from);
        MarkContent::Text {
            text: text.into(),
            shorter: Some(shorter.into()),
            shortest,
            sign: SHORT_TEXT.into(),
            named: true,
        }
    }

    #[test]
    fn a_text_is_drawn_whole_then_two_characters_then_one_where_it_has_no_room() {
        let text = |t: &str| content(&KeyShortcut::Text { text: t.into(), variables: false }, &|| now_of(NOW));
        assert_eq!(text("我的邮箱是"), named_text("我的邮箱是", "我的…", Some("我…")));
        assert_eq!(text("你好"), named_text("你好", "你…", None));
        // whitespace alone stays its signs
        assert_eq!(text("\n"), MarkContent::text("↵", None, None));
    }

    #[test]
    fn a_label_of_variables_is_drawn_filled_in_where_ticked() {
        let slot = SwipeSlot::text("早上好".into(), true, Some("${fullhour}:$minute".into()));
        assert!(matches!(slot, SwipeSlot::Text { variables: true, .. }));
        assert!(matches!(
            SwipeSlot::text("早上好".into(), true, Some("早".into())),
            SwipeSlot::Text { variables: false, .. }
        ));
        assert_eq!(of(&slot, &OMap::new(), &|| now_of(NOW)), named_text("09:05", "09…", Some("0…")));
        let unticked = SwipeSlot::text("早上好".into(), false, Some("$minute".into()));
        let MarkContent::Text { text, .. } = of(&unticked, &OMap::new(), &|| now_of(NOW)) else { panic!() };
        assert_eq!(text, "$minute");
    }
}

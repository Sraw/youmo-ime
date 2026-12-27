// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a tap runs of the layout words a shell has no key of its own for (Android's `SceneKeyDef.COMMANDS` and its
//! `code:`): HarmonyOS's and iPhone's keyboards ask here.

use youmo_engine::runtime::keyboard::LOOKUP;

use crate::key_output::SceneAction;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutTap {
    /// By the shells' names, as the long press of a function key and a swipe run it.
    Command(&'static str),
    /// A character to the engine, whatever Shift is; `plain`: what goes in where no engine takes it, empty for the
    /// engine's own keys (a table's 拼), which are private to it.
    Code { key: char, plain: String },
}

/// None: another action, the shell's own.
pub fn of(action: &str) -> Option<LayoutTap> {
    match SceneAction::of(action)? {
        SceneAction::Code(code) => code_tap(char::from_u32(code)?),
        SceneAction::Command(name) => match name.as_str() {
            "ime-picker" => Some(LayoutTap::Command("choose_input_method")),
            "quickphrase" => Some(LayoutTap::Command("quick_input")),
            "unicode" => Some(LayoutTap::Command("unicode")),
            "newline" => Some(LayoutTap::Command("newline")),
            "lookup" => code_tap(char::from_u32(LOOKUP as u32)?),
            _ => None,
        },
        _ => None,
    }
}

/// The items of a key's `<menu>` a shell of its own popups lists: the words shown (Android's zh-CN names) and the
/// `command:` each picks. An action done nowhere there is left out.
pub fn menu(actions: &[String]) -> Vec<(&'static str, &'static str)> {
    let item = |a: &String| match a.as_str() {
        "newline" => Some(("换行", "command:newline")),
        "picker:" => Some(("表情", "command:emoji")),
        _ => None,
    };
    actions.iter().filter_map(item).collect()
}

fn code_tap(key: char) -> Option<LayoutTap> {
    let private = matches!(key as u32, 0xE000..=0xF8FF | 0xF0000..);
    Some(LayoutTap::Code { key, plain: if private { String::new() } else { key.to_string() } })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_menu_is_newline_under_the_finger_then_emoji() {
        let items = menu(&["newline", "picker:", "lookup"].map(String::from));
        assert_eq!(items, [("换行", "command:newline"), ("表情", "command:emoji")]);
    }

    // @Uat("ST-720")
    #[test]
    fn a_tap_runs_what_the_layout_format_says() {
        let code = |key: char, plain: &str| Some(LayoutTap::Code { key, plain: plain.into() });
        let rows = [
            ("ime-picker", Some(LayoutTap::Command("choose_input_method"))),
            ("quickphrase", Some(LayoutTap::Command("quick_input"))),
            ("unicode", Some(LayoutTap::Command("unicode"))),
            ("newline", Some(LayoutTap::Command("newline"))),
            ("code:U+00E9", code('é', "é")),
            ("code:U+0061", code('a', "a")),
            ("code:U+1F600", code('😀', "😀")),
            // the engine's own keys would be boxes in the field
            ("code:U+F0104", code('\u{F0104}', "")),
            ("lookup", code('\u{F0104}', "")),
            ("code:U+D800", None),
            ("lang", None),
            ("panel-lock", None),
            ("shortcut:copy", None),
            ("commit:é", None),
            ("a", None),
        ];
        for (action, does) in rows {
            assert_eq!(of(action), does, "{action}");
        }
    }
}

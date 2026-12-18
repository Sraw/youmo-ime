// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the field is and what the keyboard's keys do in it (ime-core's `EditorTraits`, `EditorKeyPolicy`,
//! `ContextReads`).

use std::fmt;

use crate::text::{length_of_first, length_of_last};

/// The platform's field description, read once a field starts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorTraits {
    /// A terminal, a game: keys must go as raw key events.
    pub is_raw_key_input: bool,
    /// Browsers use the arrows there to accept an address-bar suggestion.
    pub is_uri: bool,
    pub is_email: bool,
    pub is_password: bool,
    pub is_number: bool,
    /// `None` for any other field.
    pub number: Option<NumberKind>,
    pub is_search: bool,
    /// Not read, not even to step over an emoji, but by the address bar.
    pub is_sensitive: bool,
    pub accepts_delete_surrounding: bool,
    pub no_enter_action: bool,
    pub custom_action_id: Option<i32>,
    /// `None` when unspecified or none.
    pub ime_action: Option<i32>,
    pub sends: bool,
    pub is_multi_line: bool,
    /// The field shows lines (the space's slide moves among them).
    pub shows_lines: bool,
    pub is_short_message: bool,
    /// A text field not asking for an address's, a mail's or a password's letters.
    pub is_plain_text: bool,
}

/// Not whether a number is signed or decimal, nor a PIN: what a field declares is often not what it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberKind {
    Number,
    Phone,
    /// A date, a time or both.
    DateTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReturnAction {
    SendEnter,
    PerformEditorAction(i32),
}

impl fmt::Display for ReturnAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReturnAction::SendEnter => write!(f, "SendEnter"),
            ReturnAction::PerformEditorAction(id) => write!(f, "PerformEditorAction(actionId={id})"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrowAction {
    SendKey,
    MoveCursor(i32),
}

impl fmt::Display for ArrowAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArrowAction::SendKey => write!(f, "SendKey"),
            ArrowAction::MoveCursor(p) => write!(f, "MoveCursor(position={p})"),
        }
    }
}

pub fn on_return(traits: &EditorTraits) -> ReturnAction {
    if traits.is_raw_key_input || traits.no_enter_action {
        return ReturnAction::SendEnter;
    }
    // a label the editor chose for itself beats the generic action
    match traits.custom_action_id.or(traits.ime_action) {
        Some(id) => ReturnAction::PerformEditorAction(id),
        None => ReturnAction::SendEnter,
    }
}

/// Long-press Return's 换行: a line break of the keyboard's own where the field takes lines (Android sends Shift+Enter,
/// which Chrome does not take for a web chat's Send as it does a committed '\n'), so a chat's Send is not run; elsewhere
/// (a single line, a terminal) [on_return]'s, as tapping Return. A text field whose Return sends is a chat too: QQ with
/// 回车发送 on drops the multi-line flag from its chat box, which takes Shift+Enter as a line break all the same.
pub fn newline_commits(traits: &EditorTraits) -> bool {
    (traits.is_multi_line || traits.sends && traits.is_plain_text) && !traits.is_raw_key_input
}

/// How Return sends under 回车直接发送 where [on_return] would type a new line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReturnSend {
    /// The field's own action, declared but kept off Return (`actionSend|flagNoEnterAction`, Android's SMS apps).
    Action(i32),
    /// Return as a hardware keyboard's: apps that declare no action send on that key, as with a keyboard attached.
    Key,
}

/// Android's `IME_ACTION_SEND`.
pub const ACTION_SEND: i32 = 4;

/// Apps whose chat box declares no send yet sends on [ReturnSend::Action] (Telegram's editor-action listener takes
/// SEND whatever it declared).
const SEND_BY_ACTION: &[&str] =
    &["org.telegram.messenger", "org.telegram.messenger.web", "org.telegram.messenger.beta"];

/// Apps whose chat box declares nothing (Return a new line) and sends on a keyboard's Return.
const SEND_BY_KEY: &[&str] = &["com.tencent.mm", "com.tencent.mobileqq"];

/// 回车直接发送: how Return sends in a chat whose Return types a new line, of the app [package]; `None` keeps
/// [on_return]'s. Only a box of several lines of plain text that says it is a chat (a send kept off Return, a short
/// message's) or is a known app's; never a terminal's, a password's, a search's or a number's. The keyboard's 换行
/// ([newline_commits]) still breaks the line there.
pub fn return_sends(traits: &EditorTraits, package: &str) -> Option<ReturnSend> {
    let lines = traits.is_multi_line && traits.is_plain_text;
    if !lines
        || traits.is_raw_key_input
        || traits.is_search
        || traits.is_number
        || on_return(traits) != ReturnAction::SendEnter
    {
        return None;
    }
    if traits.sends {
        return Some(ReturnSend::Action(traits.custom_action_id.unwrap_or(ACTION_SEND)));
    }
    if SEND_BY_ACTION.contains(&package) {
        Some(ReturnSend::Action(ACTION_SEND))
    } else if SEND_BY_KEY.contains(&package) || traits.is_short_message {
        Some(ReturnSend::Key)
    } else {
        None
    }
}

/// An arrow moves a collapsed cursor one code point, never splitting a surrogate pair; on a selection it collapses to
/// that side. Where the text tells nothing the move is one unit. -1 or past the end is ignored by the editor.
pub fn on_arrow(
    traits: &EditorTraits,
    direction: Direction,
    start: i32,
    end: i32,
    text_before: impl FnOnce(i32) -> Option<Vec<u16>>,
    text_after: impl FnOnce(i32) -> Option<Vec<u16>>,
) -> ArrowAction {
    if traits.is_sensitive || traits.is_raw_key_input || traits.is_uri {
        return ArrowAction::SendKey;
    }
    let offset = if start == end {
        // two units hold a surrogate pair
        let units = match direction {
            Direction::Left => text_before(2).and_then(|t| length_of_last(&t, 1)),
            Direction::Right => text_after(2).and_then(|t| length_of_first(&t, 1)),
        };
        units.filter(|&u| u > 0).map_or(1, |u| u as i32)
    } else {
        0
    };
    ArrowAction::MoveCursor(match direction {
        Direction::Left => start - offset,
        Direction::Right => end + offset,
    })
}

/// Which read of the field's text is the last asked: an answer to an older one is dropped.
#[derive(Debug, Default)]
pub struct ContextReads {
    asked: i32,
}

impl ContextReads {
    pub fn ask(&mut self) -> i32 {
        self.asked = self.asked.wrapping_add(1);
        self.asked
    }

    /// Still the last asked, in the field it was asked in.
    pub fn is_latest(&self, read: i32) -> bool {
        read == self.asked
    }

    pub fn forget(&mut self) {
        self.asked = self.asked.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newline_is_text_only_where_the_field_takes_lines() {
        let plain = EditorTraits { is_plain_text: true, ..Default::default() };
        let chat = EditorTraits { is_multi_line: true, ime_action: Some(4), ..Default::default() };
        // QQ's chat box with 回车发送 on: inputType 0x80001 (no multi-line flag), imeOptions 0x4000004 (Send)
        let qq = EditorTraits { sends: true, ime_action: Some(4), ..plain.clone() };
        let rows = [
            ("multi-line chat", chat.clone(), true),
            ("one-line chat that sends", qq.clone(), true),
            ("one-line search", EditorTraits { ime_action: Some(3), is_search: true, ..plain.clone() }, false),
            ("one-line done", EditorTraits { ime_action: Some(6), ..plain.clone() }, false),
            // a mail's or an address's letters are not plain text even where Return sends
            ("email that sends", EditorTraits { sends: true, is_email: true, ..Default::default() }, false),
            ("terminal that sends", EditorTraits { sends: true, is_raw_key_input: true, ..plain.clone() }, false),
            (
                "multi-line terminal",
                EditorTraits { is_multi_line: true, is_raw_key_input: true, ..Default::default() },
                false,
            ),
        ];
        for (name, traits, newline) in rows {
            assert_eq!(newline_commits(&traits), newline, "{name}");
        }
        // a tap on Return still sends where holding it breaks the line
        assert_eq!(on_return(&chat), ReturnAction::PerformEditorAction(4));
        assert_eq!(on_return(&qq), ReturnAction::PerformEditorAction(4));
    }

    #[test]
    fn return_sends_only_in_a_chat_whose_return_is_a_new_line() {
        let lines = EditorTraits { is_multi_line: true, is_plain_text: true, ..Default::default() };
        // the SMS apps: actionSend|flagNoEnterAction
        let sms = EditorTraits {
            sends: true,
            ime_action: Some(4),
            no_enter_action: true,
            is_short_message: true,
            ..lines.clone()
        };
        assert_eq!(return_sends(&sms, "com.google.android.apps.messaging"), Some(ReturnSend::Action(4)));
        let labelled = EditorTraits { sends: true, custom_action_id: Some(4), no_enter_action: true, ..lines.clone() };
        assert_eq!(return_sends(&labelled, "any"), Some(ReturnSend::Action(4)));
        assert_eq!(return_sends(&lines, "com.tencent.mm"), Some(ReturnSend::Key));
        assert_eq!(return_sends(&lines, "com.tencent.mobileqq"), Some(ReturnSend::Key));
        assert_eq!(return_sends(&lines, "org.telegram.messenger"), Some(ReturnSend::Action(4)));
        assert_eq!(
            return_sends(&EditorTraits { is_short_message: true, ..lines.clone() }, "any"),
            Some(ReturnSend::Key)
        );
        // a note's lines in an app not known: Return stays a new line
        assert_eq!(return_sends(&lines, "com.example.notes"), None);
        // Return already sends (QQ with its own 回车发送), searches, or is no field of text lines
        let qq = EditorTraits { sends: true, ime_action: Some(4), is_plain_text: true, ..Default::default() };
        let rows = [
            ("sends already", EditorTraits { ime_action: Some(4), ..lines.clone() }),
            ("one line that sends", qq),
            ("one line", EditorTraits { is_plain_text: true, ..Default::default() }),
            ("terminal", EditorTraits { is_raw_key_input: true, ..lines.clone() }),
            ("password", EditorTraits { is_multi_line: true, is_password: true, ..Default::default() }),
            ("search", EditorTraits { is_search: true, no_enter_action: true, ime_action: Some(3), ..lines.clone() }),
            ("email", EditorTraits { is_multi_line: true, is_email: true, ..Default::default() }),
        ];
        for (name, traits) in rows {
            assert_eq!(return_sends(&traits, "com.tencent.mm"), None, "{name}");
        }
    }
}

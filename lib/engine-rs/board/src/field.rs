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
    /// `TYPE_TEXT_FLAG_NO_SUGGESTIONS`, read only to tell QQ's chat box from its other boxes.
    pub no_suggestions: bool,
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

/// How Return sends under 回车键直接发送 where [on_return] would type a new line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReturnSend {
    /// The field's own send, declared but kept off Return (`actionSend|flagNoEnterAction`, Android's SMS apps), or
    /// [is_qq_chat]'s, which takes it undeclared: sure to send, so the key shows Send.
    Action(i32),
    /// Return as a hardware keyboard's: an app that sends on that key sends, any other types a new line, so the key
    /// keeps its Return.
    Key,
}

/// Android's `IME_ACTION_SEND`.
pub const ACTION_SEND: i32 = 4;
/// Android's `IME_ACTION_DONE`.
const ACTION_DONE: i32 = 6;

/// Apps whose chat box declares nothing (Return a new line), told the hardware keyboard's Return. Not Telegram: its
/// boxes take no such key without its own 回车发送, which declares Send.
const SEND_BY_KEY: &[&str] = &["com.tencent.mm"];

const QQ: &str = "com.tencent.mobileqq";

/// QQ's chat box as 9.3.75 declares it with its own 回车发送 off: a hardware Return only types a line there, Send's action
/// sends. The two others looked at (a Qzone post, a favourites note) lack no-suggestions; there Send might publish, or
/// do nothing and lose the new line.
fn is_qq_chat(traits: &EditorTraits) -> bool {
    traits.no_suggestions && traits.no_enter_action && traits.ime_action == Some(ACTION_DONE)
}

/// 回车键直接发送: how Return sends in a box of several lines of plain text whose Return types a new line, of the app
/// [package]; `None` keeps [on_return]'s. A send the field declares or QQ's chat box takes, else a hardware Return in a
/// known chat app's box or a short message's; never a terminal's. The keyboard's 换行 ([newline_commits]) still breaks the line there.
pub fn return_sends(traits: &EditorTraits, package: &str) -> Option<ReturnSend> {
    // plain text is no number, password, mail or address; a terminal's is checked as well, never to send there
    let lines = traits.is_multi_line && traits.is_plain_text;
    if !lines || traits.is_raw_key_input || traits.is_search || on_return(traits) != ReturnAction::SendEnter {
        return None;
    }
    if traits.sends {
        Some(ReturnSend::Action(traits.custom_action_id.unwrap_or(ACTION_SEND)))
    } else if package == QQ {
        is_qq_chat(traits).then_some(ReturnSend::Action(ACTION_SEND))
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
        assert_eq!(
            return_sends(&EditorTraits { is_short_message: true, ..lines.clone() }, "any"),
            Some(ReturnSend::Key)
        );
        // a note's lines in an app not known, Telegram's too: Return stays a new line
        assert_eq!(return_sends(&lines, "com.example.notes"), None);
        assert_eq!(return_sends(&lines, "org.telegram.messenger"), None);
        // never tried on a phone
        assert_eq!(return_sends(&lines, "com.tencent.tim"), None);
        assert_eq!(return_sends(&lines, "com.tencent.minihd.qq"), None);
        // Return already sends (QQ with its own 回车发送), searches, or is no box of text lines
        let qq = EditorTraits { sends: true, ime_action: Some(4), is_plain_text: true, ..Default::default() };
        let rows = [
            ("sends already", EditorTraits { ime_action: Some(4), ..lines.clone() }),
            ("one line that sends", qq),
            ("one line", EditorTraits { is_plain_text: true, ..Default::default() }),
            // a terminal reporting lines of text still gets its raw Return
            ("terminal", EditorTraits { is_raw_key_input: true, ..lines.clone() }),
            ("search", EditorTraits { is_search: true, no_enter_action: true, ime_action: Some(3), ..lines.clone() }),
        ];
        for (name, traits) in rows {
            assert_eq!(return_sends(&traits, "com.tencent.mm"), None, "{name}");
        }
    }

    // the boxes' traits as QQ 9.3.75 declared them on a phone (inputType, imeOptions)
    // @Uat("KB-470")
    #[test]
    fn return_sends_by_action_in_qqs_chat_box_alone() {
        let qq = "com.tencent.mobileqq";
        // 0xa0001, 0x44000006
        let chat = EditorTraits {
            is_multi_line: true,
            shows_lines: true,
            is_plain_text: true,
            no_suggestions: true,
            no_enter_action: true,
            ime_action: Some(6),
            ..Default::default()
        };
        assert_eq!(return_sends(&chat, qq), Some(ReturnSend::Action(4)));
        // 0x20001, 0x48000006
        assert_eq!(return_sends(&EditorTraits { no_suggestions: false, ..chat.clone() }, qq), None, "a Qzone post");
        // 0x2c0a1, 0x12000001
        let note = EditorTraits { no_suggestions: false, no_enter_action: false, ime_action: None, ..chat.clone() };
        assert_eq!(return_sends(&note, qq), None, "a favourites note");
        assert_eq!(return_sends(&EditorTraits { ime_action: None, ..chat.clone() }, qq), None, "not as measured");
        // 0x80001, 0x4000004: QQ's own 回车发送 on, sent by the field's own Return, once
        let own = EditorTraits {
            is_plain_text: true,
            no_suggestions: true,
            sends: true,
            ime_action: Some(4),
            ..Default::default()
        };
        assert_eq!(return_sends(&own, qq), None);
        assert_eq!(on_return(&own), ReturnAction::PerformEditorAction(4));
        assert_eq!(return_sends(&chat, "com.example.notes"), None, "another app's box");
        // long press still breaks the line
        assert!(newline_commits(&chat));
    }
}

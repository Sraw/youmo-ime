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
    /// `EditorInfo.contentMimeTypes` names some (pictures), read only to tell WeChat's and Telegram's chat boxes from
    /// their other boxes.
    pub takes_content: bool,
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
    /// a known chat box's, which takes it undeclared ([marked_as_chat]): sure to send, so the key shows Send.
    Action(i32),
    /// Return as a hardware keyboard's: an app that sends on that key sends, any other types a new line, so the key
    /// keeps its Return.
    Key,
}

/// Android's `IME_ACTION_SEND`.
pub const ACTION_SEND: i32 = 4;
/// Android's `IME_ACTION_DONE`.
const ACTION_DONE: i32 = 6;

/// Whether a box of [package] marks itself as the chat, for the apps whose chat box takes Send's action undeclared while
/// a hardware Return only types a line there; `None` for any other app. As QQ 9.3.75, WeChat 8.0.80 and Telegram 13.4.6
/// declare their boxes: in the others (a Moments post, a bio) Send might publish, or do nothing and lose the new line.
fn marked_as_chat(traits: &EditorTraits, package: &str) -> Option<bool> {
    match package {
        "com.tencent.mobileqq" => Some(traits.no_suggestions),
        "com.tencent.mm" | "org.telegram.messenger" => Some(traits.takes_content),
        _ => None,
    }
}

/// Apps that are a terminal, where the platform does not say so of the field but names its app (HarmonyOS; Android's
/// field of no input class says it itself, whatever the app). Each name is of the app's page in AppGallery or of its own
/// sources' `app.json5` (specs/pitfalls.md, Terminals, says which).
const TERMINAL_APPS: [&str; 9] = [
    "app.hackeris.hish",
    "com.leantty.app",
    "com.nashaofu.shell360",
    "com.rssh.app",
    "dev.hackeris.hish",
    "dev.sshairy.sshairy",
    "je.jia.termony",
    "org.electerm.electerm",
    "top.rwecho.cortexterminal",
];

/// Whether a box of [package] is a terminal's own: of plain text and with no placeholder, which its boxes for a host's
/// name or a search have.
pub fn terminal_box(package: &str, plain_text: bool, placeholder: &str) -> bool {
    plain_text && placeholder.is_empty() && TERMINAL_APPS.contains(&package)
}

/// 回车键直接发送: how Return sends in a box of several lines of plain text whose Return types a new line, of the app
/// [package]; `None` keeps [on_return]'s. A send the field declares or a known chat box takes, else a hardware Return in
/// a short message's box; never a terminal's. The keyboard's 换行 ([newline_commits]) still breaks the line there.
pub fn return_sends(traits: &EditorTraits, package: &str) -> Option<ReturnSend> {
    // plain text is no number, password, mail or address; a terminal's is checked as well, never to send there
    let lines = traits.is_multi_line && traits.is_plain_text;
    if !lines || traits.is_raw_key_input || traits.is_search || on_return(traits) != ReturnAction::SendEnter {
        return None;
    }
    if traits.sends {
        return Some(ReturnSend::Action(traits.custom_action_id.unwrap_or(ACTION_SEND)));
    }
    match marked_as_chat(traits, package) {
        Some(marked) => (marked && traits.no_enter_action && traits.ime_action == Some(ACTION_DONE))
            .then_some(ReturnSend::Action(ACTION_SEND)),
        None => traits.is_short_message.then_some(ReturnSend::Key),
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

    // @Uat("TM-14")
    #[test]
    fn a_terminals_own_box_is_told_by_its_app() {
        let named = |package, plain, placeholder| terminal_box(package, plain, placeholder);
        assert!(TERMINAL_APPS.iter().all(|app| named(app, true, "")));
        assert!(!named("je.jia.termony", false, ""), "a password's or a number's");
        assert!(!named("je.jia.termony", true, "主机"), "its box for a host");
        assert!(!named("com.tencent.wechat", true, "") && !named("", true, ""));
    }

    // @Uat("KB-370")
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

    // @Uat("KB-470")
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
        assert_eq!(
            return_sends(&EditorTraits { is_short_message: true, ..lines.clone() }, "any"),
            Some(ReturnSend::Key)
        );
        // a note's lines in an app not known: Return stays a new line
        assert_eq!(return_sends(&lines, "com.example.notes"), None);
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
            let short = EditorTraits { is_short_message: true, ..traits };
            assert_eq!(return_sends(&short, "any"), None, "{name}");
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

    // the boxes' traits as WeChat 8.0.80 and Telegram 13.4.6 declared them on a phone (inputType, imeOptions, the number
    // of contentMimeTypes)
    // @Uat("KB-470")
    #[test]
    fn return_sends_by_action_in_wechats_and_telegrams_boxes_that_take_content() {
        let (wechat, telegram) = ("com.tencent.mm", "org.telegram.messenger");
        let chat = EditorTraits {
            is_multi_line: true,
            shows_lines: true,
            is_plain_text: true,
            no_enter_action: true,
            ime_action: Some(6),
            takes_content: true,
            ..Default::default()
        };
        let no_content = EditorTraits { takes_content: false, ..chat.clone() };
        let note = EditorTraits { no_enter_action: false, ime_action: None, ..no_content.clone() };
        let send = Some(ReturnSend::Action(4));
        let rows = [
            ("WeChat's chat: 0x224001, 0x40000006, 3", wechat, &chat, send),
            ("a Moments post: 0x224001, 0x40000006, 0", wechat, &no_content, None),
            ("a Moments comment: 0x224001, 0x40000006, 0", wechat, &no_content, None),
            ("a favourites note: 0x2c001, 0x2000001", wechat, &note, None),
            ("Telegram's chat: 0x224001, 0x50000006, 5", telegram, &chat, send),
            ("a caption while picking a picture: 0x224001, 0x50000006, 0", telegram, &no_content, None),
            ("a box after the picture was opened: 0x224001, 0x54000006, 5", telegram, &chat, send),
            ("a bio: 0x2ac001, 0x44000006, 0", telegram, &no_content, None),
            ("a new channel's description: 0x22c001, 0x44000006, 0", telegram, &no_content, None),
            ("the same box in an app not known", "com.example.notes", &chat, None),
            ("another Telegram, never tried", "org.telegram.messenger.web", &chat, None),
        ];
        for (name, package, traits, sends) in rows {
            assert_eq!(return_sends(traits, package), sends, "{name}");
            assert_eq!(on_return(traits), ReturnAction::SendEnter, "{name}");
            // long press breaks the line in all of them
            assert!(newline_commits(traits), "{name}");
        }
        for package in [wechat, telegram] {
            let no_done = EditorTraits { ime_action: None, ..chat.clone() };
            assert_eq!(return_sends(&no_done, package), None, "{package}: not as measured");
            // a hardware Return only types a line there
            let short = EditorTraits { is_short_message: true, ..no_content.clone() };
            assert_eq!(return_sends(&short, package), None, "{package}: a short message's box");
        }
        // content is no mark of QQ's chat box
        assert_eq!(return_sends(&chat, "com.tencent.mobileqq"), None);
    }
}

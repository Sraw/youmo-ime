// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The end by field (`VoiceEnd`): a chat drops 「。」 (keeps ? and !), a one-line field takes no end mark, elsewhere as
//! said; traits unset make every field one line.

use crate::jtext::{Text, among, code_points, digit, ends_with, is_ws, trim_end, trim_end_by, u16s};
use crate::marks;
use youmo_engine::text::is_letter_or_digit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// One message at a time, 「。」 not wanted at its end.
    Chat,
    /// A search, an address, a field of one line: no end mark.
    Line,
    Other,
}

/// 语音输入 → 句末句号; a one-line field ends as [Mode::Auto] has it whichever.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// By the field, and a short reply or a number alone ends with no 「。」.
    Auto,
    /// As said, in a chat too.
    Keep,
    /// No closing mark at the end of any field, "etc." too.
    Drop,
}

impl Mode {
    const ALL: [Mode; 3] = [Mode::Auto, Mode::Keep, Mode::Drop];

    /// The setting's stored value; Auto for any other.
    pub fn by_name(name: &str) -> Self {
        Self::ALL.into_iter().find(|m| m.name() == name).unwrap_or(Mode::Auto)
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Auto => "Auto",
            Mode::Keep => "Keep",
            Mode::Drop => "Drop",
        }
    }
}

/// What of a field's traits the end reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldTraits {
    pub is_search: bool,
    pub is_uri: bool,
    pub is_email: bool,
    pub sends: bool,
    pub is_short_message: bool,
    pub is_multi_line: bool,
}

/// Their message boxes declare neither a send action nor a short message (WeChat, QQ): multi-line fields there are chats.
const CHAT_APPS: [&str; 14] = [
    "com.tencent.mm",
    "com.tencent.mobileqq",
    "com.tencent.tim",
    "com.tencent.wework",
    "org.telegram.messenger",
    "org.telegram.messenger.web",
    "org.thunderdog.challegram",
    "tw.nekomimi.nekogram",
    "com.whatsapp",
    "jp.naver.line.android",
    "com.alibaba.android.rimet",
    "com.ss.android.lark",
    "com.discord",
    "com.google.android.apps.messaging",
];

pub fn field(traits: &FieldTraits, package_name: Option<&str>) -> Field {
    let chat_app = package_name.is_some_and(|p| CHAT_APPS.contains(&p));
    // first: a chat app's search box is a search, whatever it says of its lines
    if traits.is_search || traits.is_uri || traits.is_email {
        Field::Line
    } else if traits.sends || traits.is_short_message || (traits.is_multi_line && chat_app) {
        Field::Chat
    } else if !traits.is_multi_line {
        Field::Line
    } else {
        Field::Other
    }
}

/// [whole]: [text] is all the talk typed; false when its start went in as it was said.
pub fn apply(text: &[u16], field: Field, mode: Mode, whole: bool) -> Text {
    if field == Field::Line {
        trim_end_by(text, |c| among(c, marks::ENDING) || is_ws(c)).to_vec()
    } else if mode == Mode::Keep {
        text.to_vec()
    } else if mode == Mode::Drop {
        drop_closing(text)
    } else if field == Field::Chat {
        let d = drop_closing(text);
        if whole { unended(&d) } else { d }
    } else if whole {
        unended(text)
    } else {
        text.to_vec()
    }
}

// a short reply or a number alone is not a sentence: 好的 and 2026, not 好的。 and 2026。
const UNENDED: &str = "。；.;";
const SHORT: usize = 5;
const INNER_STOPS: &str = "。！？；!?;";

/// [text] without the 。 ； . or ; ending it when it is one sentence of five characters or fewer, or digits only.
pub fn unended(text: &[u16]) -> Text {
    // points written as an ellipsis are meant: "OK..."
    if ends_with(trim_end(text), &u16s("..")) {
        return text.to_vec();
    }
    let end = trim_end_by(text, |c| among(c, UNENDED) || is_ws(c));
    if end.len() == trim_end(text).len() {
        return text.to_vec();
    }
    // 「好的。我来了。」 is two sentences, not a short reply ("U.S." too, not 3.5)
    if (0..end.len()).any(|i| among(end[i], INNER_STOPS) || (end[i] == u16::from(b'.') && !decimal_point_at(end, i))) {
        return text.to_vec();
    }
    let said: Vec<u32> = code_points(end).filter(|&c| is_letter_or_digit(c)).collect();
    if said.len() <= SHORT || said.iter().all(|&c| (0x30..=0x39).contains(&c) || (0xFF10..=0xFF19).contains(&c)) {
        end.to_vec()
    } else {
        text.to_vec()
    }
}

// as said where nothing is dropped, its spaces too
fn drop_closing(text: &[u16]) -> Text {
    let trimmed = trim_end(text);
    let mut end = trimmed;
    // up to an ellipsis written as points, which is meant: "等等...。" -> "等等..."
    while !end.is_empty() && among(end[end.len() - 1], marks::CLOSING) && !ends_in_ellipsis(end) {
        end = &end[..end.len() - 1];
    }
    if end.len() == trimmed.len() { text.to_vec() } else { trim_end(end).to_vec() }
}

fn decimal_point_at(s: &[u16], i: usize) -> bool {
    i > 0 && digit(s[i - 1]) && s.get(i + 1).is_some_and(|&c| digit(c))
}

fn ends_in_ellipsis(s: &[u16]) -> bool {
    ends_with(s, &u16s("..")) || ends_with(s, &u16s("。。"))
}

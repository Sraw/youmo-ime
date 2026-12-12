// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Key events the platform hands the keyboard to pass on (ime-core's `ForwardedKeys`, `StickyMetaState`).

use std::fmt;

pub const KEYCODE_UNKNOWN: i32 = 0;
/// Android's `KeyCharacterMap.PICKER_DIALOG_INPUT`, replayed without its character.
pub const PICKER_DIALOG_INPUT: i32 = 0xEF01;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Forwarded {
    SendKey {
        key_code: i32,
        up: bool,
    },
    /// No key code for it: type the character once, on key down.
    CommitChar(Vec<u16>),
    /// A key up with no key code, or no character.
    Ignore,
}

impl fmt::Display for Forwarded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Forwarded::SendKey { key_code, up } => write!(f, "SendKey(keyCode={key_code}, up={up})"),
            Forwarded::CommitChar(t) => write!(f, "CommitChar(text={})", String::from_utf16_lossy(t)),
            Forwarded::Ignore => write!(f, "Ignore"),
        }
    }
}

/// `unicode` must be a code point when positive, as Android's `KeyEvent.getUnicodeChar` gives.
pub fn decide(key_code: i32, up: bool, unicode: i32) -> Forwarded {
    if key_code != KEYCODE_UNKNOWN {
        Forwarded::SendKey { key_code, up }
    } else if !up && unicode > 0 {
        let c = char::from_u32(unicode as u32);
        Forwarded::CommitChar(c.map_or_else(|| vec![unicode as u16], |c| c.encode_utf16(&mut [0; 2]).to_vec()))
    } else {
        Forwarded::Ignore
    }
}

pub fn opens_character_picker(unicode_char: i32) -> bool {
    unicode_char == PICKER_DIALOG_INPUT
}

/// Releasing a sticky modifier clears exactly its meta bits, not those still held or latched.
#[derive(Debug, Default)]
pub struct StickyMetaState {
    last: i32,
}

impl StickyMetaState {
    pub fn on_modifier_down(&mut self, meta_state: i32) {
        self.last = meta_state;
    }

    /// The meta bits to clear in the editor.
    pub fn on_modifier_up(&mut self, meta_state: i32) -> i32 {
        let released = self.last & !meta_state;
        self.last = meta_state;
        released
    }
}

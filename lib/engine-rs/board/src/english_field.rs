// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The fields English treats as code, on every platform: a password (shown or not), a URL, an email, a
//! terminal. There it suggests no words, corrects nothing and puts no capital at a sentence start; every other field
//! goes by the user's settings, whatever the app asks (no suggestions, no capitals, a number's class).

use crate::auto_caps::CapsMode;

/// fcitx's bits, the host's `Capability::NO_WORD_HINTS`: password, email, URL, a terminal and NoSpellCheck, which
/// Android sets for a shown password alone (Password would turn the input method off) and the typist for a field its
/// platform calls code.
pub const CODE_FIELD: i64 = 1 << 3 | 1 << 7 | 1 << 12 | 1 << 17 | 1 << 42;

pub fn is_code(capabilities: i64) -> bool {
    capabilities & CODE_FIELD != 0
}

/// The capitals a sentence start gets with 句首自动大写 on: none in a code field, else the app's mode, sentences where
/// it asks none.
pub fn caps_mode(code: bool, asked: Option<CapsMode>) -> Option<CapsMode> {
    if code { None } else { Some(asked.unwrap_or(CapsMode::Sentences)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("TM-12", "EN-42", "EN-41")
    #[test]
    fn a_password_a_url_an_email_or_a_terminal_is_code() {
        for (bit, code) in [
            (1 << 3, true),
            (1 << 7, true),
            (1 << 12, true),
            (1 << 17, true),
            (1 << 42, true),
            (1 << 36, false),
            (0, false),
        ] {
            assert_eq!(code, is_code(bit | 1 << 1), "{bit:#x}");
        }
    }

    // @Uat("EN-42", "EN-10", "EN-41")
    #[test]
    fn a_field_asking_no_capitals_gets_a_sentences_start_a_code_field_none() {
        assert_eq!(Some(CapsMode::Sentences), caps_mode(false, None));
        for asked in [CapsMode::Words, CapsMode::Sentences, CapsMode::Characters] {
            assert_eq!(Some(asked), caps_mode(false, Some(asked)), "{asked:?}");
            assert_eq!(None, caps_mode(true, Some(asked)), "{asked:?}");
        }
        assert_eq!(None, caps_mode(true, None));
    }
}

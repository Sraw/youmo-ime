// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the letters' keys are besides letters (ime-core's `AddressKeys`, `ShiftSeparator` and `semicolonKey`).

use youmo_engine::runtime::im;

use crate::field::EditorTraits;
use crate::im_keyboards::types_semicolon;

/// An address field's: its scroll lists show the address's marks; the input method stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressKeys {
    None,
    Url,
    Email,
}

impl AddressKeys {
    pub fn of(traits: &EditorTraits) -> Self {
        match (traits.is_uri, traits.is_email) {
            (true, _) => Self::Url,
            (false, true) => Self::Email,
            (false, false) => Self::None,
        }
    }
}

/// 分词, as the 14 keys' sends it.
pub const SEPARATOR: &str = "'";

/// Whether a table's code `keys` are the letters and 分词 (整句连打); 二笔's `'` is a code among others.
pub fn table_separates(keys: &str) -> bool {
    keys == SEPARATOR
}

/// Whether the full keyboard's Shift is 分词: while pinyin or 双拼 is typed, or a table of [table_separates]; Shift again once nothing is. Not English, other tables or 注音. Another input method's answer (`answered`)
/// is none of the `shown` one's typing (a switch tells both at once).
pub fn shift_separates(shown: &str, answered: &str, composing: bool, keys: &str) -> bool {
    composing && answered == shown && ([im::PINYIN, im::SHUANGPIN].contains(&shown) || table_separates(keys))
}

// the first wanted first, by the layouts' names
const EXTRA_KEYS: [(char, &str); 2] = [(';', "semicolon"), ('*', "star")];

/// The key beside the letters for one of a table's code `keys` no letter types, by the layouts' name (`table-extra`): a
/// swipe that types it is no code. None where the table has none, or a key of the keyboard is set to press it
/// (`pressed`). 分词, in Shift's place as pinyin has it, stays whatever is pressed, but not where the letters are
/// `written` on: a stroke may start at Shift with the character half read.
pub fn table_extra(keys: &str, pressed: &str, written: bool) -> Option<&'static str> {
    let shown = EXTRA_KEYS.iter().find(|(c, _)| keys.contains(*c) && !pressed.contains(*c)).map(|(_, name)| *name);
    shown.or((table_separates(keys) && !written).then_some("apostrophe"))
}

/// Whether `im` types a final on `;`: 双拼 under 微软's `scheme`. Its key is shown but where one is set to press it, as
/// [table_extra]'s.
pub fn semicolon_key(ime: &str, scheme: &str) -> bool {
    ime == im::SHUANGPIN && types_semicolon(scheme)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_typed_in_sentences_has_separator_in_shifts_place_while_typed() {
        let separates = |im: &str, composing, keys: &str| shift_separates(im, im, composing, keys);
        assert!(separates(im::WUBI, true, "'") && separates(im::WUBI_PINYIN, true, "'"));
        assert!(!separates(im::WUBI, true, "") && !separates(im::WUBI, false, "'"));
        assert!(!shift_separates(im::PINYIN, im::WUBI, true, ""));
        assert_eq!([table_extra("'", "", false), table_extra("'", "'", false)], [Some("apostrophe"); 2]);
        // written on, Shift stays; 二笔's key is no Shift's
        assert_eq!([table_extra("'", "", true), table_extra(";'", "", true)], [None, Some("semicolon")]);
        // 二笔's `'` is its own
        assert_eq!(
            [table_extra(";'", "", false), table_extra(";'", ";", false), table_extra("", "", false)],
            [Some("semicolon"), None, None]
        );
        assert!(!separates(im::ERBI, true, ";'"));
    }
}

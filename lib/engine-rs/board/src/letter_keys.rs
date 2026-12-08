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

/// Whether the full keyboard's Shift is 分词: while pinyin or 双拼 is typed; Shift again once nothing is. Not English,
/// tables or 注音. Another input method's answer (`answered`) is none of the `shown` one's typing (a switch tells both at
/// once).
pub fn shift_separates(shown: &str, answered: &str, composing: bool) -> bool {
    composing && answered == shown && [im::PINYIN, im::SHUANGPIN].contains(&shown)
}

/// Whether the letters show a `;` key: in 双拼 whose `scheme` types a final on it (微软).
pub fn semicolon_key(ime: &str, scheme: &str) -> bool {
    ime == im::SHUANGPIN && types_semicolon(scheme)
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Half-typed input when a key does something other than typing (ime-core's `PendingInputPolicy`): a symbol, a quick
//! phrase, unicode. The host is reset after either way.

use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};
use youmo_engine::runtime::im;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// As Space would.
    SelectFirstCandidate,
    /// Exactly as typed.
    FinishComposing,
    /// Its letters (Enter's), not a candidate.
    CommitAsTyped,
    None,
}

/// Chinese takes the first candidate (no preedit: predictions, not taken); others keep the preedit. In an `address`
/// field what is typed is meant (`xiaoming@`, not 小明@).
pub fn resolve(language_code: &str, has_preedit: bool, address: bool) -> Resolution {
    match (language_code.starts_with("zh"), has_preedit) {
        (false, _) => Resolution::FinishComposing,
        (true, true) if address => Resolution::CommitAsTyped,
        (true, true) => Resolution::SelectFirstCandidate,
        (true, false) => Resolution::None,
    }
}

/// In an `address` field, as the address keys are (a digit would pick, `_` be ——); letters, space and keys the input
/// method `reads` as its own go through.
pub fn types_as_is(key: &str, address: bool, reads: impl FnOnce(char) -> bool) -> bool {
    let mut chars = key.chars();
    let (true, Some(c), None) = (address, chars.next(), chars.next()) else { return false };
    let space = matches!(c.general_category_group(), GeneralCategoryGroup::Separator)
        && !matches!(c, '\u{A0}' | '\u{2007}' | '\u{202F}');
    let goes_through = space
        || c.is_control()
        || c.general_category_group() == GeneralCategoryGroup::Letter
        || c.general_category() == GeneralCategory::PrivateUse;
    !goes_through && !reads(c)
}

/// Whether [im] types with the mark or digit [key], in [types_as_is]: the nine keys' digits, a 双拼 scheme's ;
/// ([semicolon]: it types on one) and, while [composing], the divider, the strokes' wildcard and a table's own
/// [table_keys]. Android's is `InputMethodCatalog.readsAsKey`, which knows its grouped keyboards' codes and the user's
/// own schemes' keys too.
pub fn reads_as_key(key: char, im: &str, semicolon: bool, composing: bool, table_keys: &str) -> bool {
    match key {
        '0'..='9' if im == im::T9 => true,
        ';' if semicolon && im == im::SHUANGPIN => true,
        _ if im::is_table(im) => composing && table_keys.contains(key),
        _ => composing && (key == '\'' || key == '*' && im == im::STROKE),
    }
}

/// Whether an address's field takes a swipe's or a long press's `key` as it is, after the code as typed: a letter, a digit
/// and what [types_as_is] says, but the U that begins 拆字.
pub fn picked_as_is(key: &str) -> bool {
    let mut chars = key.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else { return false };
    c != 'U' && (c.is_ascii_alphanumeric() || types_as_is(key, true, |_| false))
}

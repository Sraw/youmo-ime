// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
//! 快速输入's list: the phrases one to a row in place of the keys, as the clipboard's panel lists its entries.

/// Opens as 快速输入 is entered with nothing typed, the list chosen; once gone back to the keys for a keyword it stays
/// away till 快速输入 ends, so the keyword's letters are not taken from under the finger.
pub fn opens(list: bool, entered: bool, typed_empty: bool) -> bool {
    list && entered && typed_empty
}

/// Gives the keys back: 快速输入 ended (a phrase picked, or left), or letters came from a hardware keyboard.
pub fn closes(quick: bool, typed_empty: bool) -> bool {
    !quick || !typed_empty
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_on_entering_with_the_list_chosen_and_nothing_typed() {
        assert!(opens(true, true, true));
        assert!(!opens(false, true, true));
        assert!(!opens(true, false, true));
        assert!(!opens(true, true, false));
    }

    #[test]
    fn closes_when_quick_input_ends_or_letters_come() {
        assert!(!closes(true, true));
        assert!(closes(false, true));
        assert!(closes(true, false));
    }
}

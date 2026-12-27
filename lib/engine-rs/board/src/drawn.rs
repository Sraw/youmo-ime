// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a scene is told of the input method its letters are drawn for (`Input.ime` and `Input.composing`), by the board
//! shown as the platforms name it. Android's `TextBoardState.input` says the same of the 26 keys.

use crate::letter_keys::shift_separates;
use youmo_engine::runtime::im;

pub const STROKE: &str = "Stroke";
pub const ENGLISH_NINE: &str = "EnglishNine";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawn {
    /// Of 双拼 only one typing on `;` ([letter_keys::semicolon_key](crate::letter_keys::semicolon_key)) is one to the keys.
    pub ime: &'static str,
    /// Asked of only where a key changes by it: elsewhere (English's word) each key typed would make the same scene anew.
    pub composing: bool,
}

/// [typed]: a code is; [written]: on these keys, by hand: Shift is no 分词, nor 笔画's * and 、 通配 and 分词, as a tap puts
/// what is written in first.
pub fn drawn(im: &str, board: &str, semicolon: bool, typed: bool, written: bool) -> Drawn {
    let table = im::is_table(im);
    let ime = match board {
        _ if table => "table",
        STROKE => "stroke",
        _ if im == im::ENGLISH || board == ENGLISH_NINE => "english",
        _ if semicolon => "shuangpin",
        _ => "pinyin",
    };
    let composing = match board {
        _ if table => typed,
        STROKE => typed && !written,
        ENGLISH_NINE => typed,
        _ => shift_separates(im, im, typed && !written, ""),
    };
    Drawn { ime, composing }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_changes_the_keys_of_what_types_one() {
        let ime = |im, board| drawn(im, board, false, true, false);
        assert_eq!(Drawn { ime: "pinyin", composing: true }, ime(im::PINYIN, "Nine"));
        assert_eq!(Drawn { ime: "table", composing: true }, ime(im::WUBI, "Text"));
        assert_eq!(Drawn { ime: "stroke", composing: true }, ime(im::STROKE, STROKE));
        // 快速输入 over 笔画
        assert_eq!("pinyin", ime(im::STROKE, "Text").ime);
        assert_eq!(Drawn { ime: "english", composing: false }, ime(im::ENGLISH, "Text"));
        assert_eq!(Drawn { ime: "english", composing: true }, ime(im::ENGLISH, ENGLISH_NINE));
    }

    #[test]
    fn only_the_scheme_on_the_semicolon_is_shuangpin_to_the_keys() {
        assert_eq!("pinyin", drawn(im::SHUANGPIN, "Text", false, false, false).ime);
        assert_eq!("shuangpin", drawn(im::SHUANGPIN, "Text", true, false, false).ime);
    }

    #[test]
    fn letters_written_on_keep_shift_but_a_table_its_keys() {
        assert!(!drawn(im::PINYIN, "Text", false, true, true).composing);
        assert!(!drawn(im::STROKE, STROKE, false, true, true).composing);
        assert!(drawn(im::WUBI, "Text", false, true, true).composing);
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The whole phrases 联想 learns (`Phrases`): letters only, [MIN] to [MAX] of them, not numerals alone.

use crate::text::{code_point_count, code_points, is_letter};

pub const MIN: usize = 3;
pub const MAX: usize = 12;
pub const NUMERALS: &str = "〇零幺一二两三四五六七八九十百千万亿壹贰叁肆伍陆柒捌玖拾佰仟萬億兩";

pub fn learnable(text: &[u16]) -> bool {
    if !(MIN..=MAX).contains(&code_point_count(text)) {
        return false;
    }
    let mut numerals = true;
    for c in code_points(text) {
        if !is_letter(c) {
            return false;
        }
        if numerals && (c > 0xFFFF || !NUMERALS.encode_utf16().any(|n| n as u32 == c)) {
            numerals = false;
        }
    }
    !numerals
}

#[cfg(test)]
mod tests {
    use super::learnable;
    use crate::text::u16s;

    // @Uat("PY-108")
    #[test]
    fn a_phrase_is_three_to_twelve_letters_not_a_number_nor_with_punctuation() {
        let rows = [
            ("你好呀", true),
            ("abc", true),
            ("你好呀亲爱的你好呀亲爱的", true),
            ("你好呀亲爱的你好呀亲爱的呀", false),
            ("你好", false),
            ("", false),
            ("我在3楼", false),
            ("好的，谢谢", false),
            ("好的 谢谢", false),
            ("好的😀呀", false),
            ("幺三八零零", false),
            ("贰仟伍佰", false),
            ("壹萬億", false),
            // a word of numerals alone goes with them
            ("三三两两", false),
            ("三个人", true),
            ("贰仟伍佰元", true),
        ];
        for (text, learned) in rows {
            assert_eq!(learnable(&u16s(text)), learned, "{text}");
        }
    }
}

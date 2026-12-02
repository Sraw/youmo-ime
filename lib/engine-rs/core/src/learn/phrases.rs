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

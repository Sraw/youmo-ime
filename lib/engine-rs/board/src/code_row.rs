// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The code typed above the candidate bar (ime-core's `CodeRow` and `CodeRowHeight`). Its height is tall ([STRIP_DP]) only
//! with the syllable strip, thin ([THIN_DP]) otherwise so full keyboards, tables and English lose nothing; the jump between
//! the two is accepted. Floating over the app, the keyboard gives it nothing ([keyboard_dp]) and the strip sizes itself
//! ([strip_dp]).

use crate::im_keyboards::Layout;

/// In code points, on one line: aux before the preedit, aux below after it, the cursor drawn as a character of its own.
/// `cursor` None for none, no character of the preedit; on the aux before, the start, after or past the end, the end.
pub fn tap_at(offset: usize, cursor: Option<usize>, aux: usize, preedit: &[u16]) -> usize {
    let typed = if cursor.is_some_and(|c| c < offset) { offset - 1 } else { offset };
    let before = &preedit[..typed.saturating_sub(aux).min(preedit.len())];
    char::decode_utf16(before.iter().copied()).count()
}

/// None where `x` is in sight with `margin` already.
pub fn scroll_for(x: i32, margin: i32, scroll: i32, seen: i32) -> Option<i32> {
    let to = if x - margin < scroll {
        x - margin
    } else if x + margin > scroll + seen {
        x + margin - seen
    } else {
        return None;
    };
    Some(to.max(0))
}

pub const THIN_DP: i32 = 18;
pub const STRIP_DP: i32 = 32;

/// The thin row floating looked like a slit.
pub const FLOAT_DP: i32 = 24;

/// The 14 and 18 keys, and 双拼's and 注音's nine keys; pinyin's nine keys show syllables in the column.
pub fn shows_strip(layout: Layout) -> bool {
    use Layout::{Pinyin14, Pinyin18, Shuangpin14, Shuangpin18, ShuangpinNine, ZhuyinNine};
    matches!(layout, Pinyin14 | Pinyin18 | Shuangpin14 | Shuangpin18 | ShuangpinNine | ZhuyinNine)
}

/// None when it `floats` over the app.
pub fn keyboard_dp(layout: Layout, floats: bool) -> i32 {
    match (floats, shows_strip(layout)) {
        (true, _) => 0,
        (false, true) => STRIP_DP,
        (false, false) => THIN_DP,
    }
}

pub fn strip_dp(layout: Layout) -> i32 {
    if shows_strip(layout) { STRIP_DP } else { FLOAT_DP }
}

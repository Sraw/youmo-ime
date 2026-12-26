// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The code typed above the candidate bar (ime-core's `CodeRowHeight`). Its height is tall ([STRIP_DP]) only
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

/// A tap at unit `at` of the code shown in the app's field, `length` units long: whether the syllable there is listed,
/// as a tap in the row does. The field tells no tap past the end from one at it, so the end is the whole code's.
pub fn field_tap_lists(at: i32, length: i32) -> bool {
    at < length
}

/// Whether the row shows the code though the field has it, where the field can neither mark a syllable nor hold its
/// cursor amid the code (HarmonyOS's preview text): while one is `listed` or the `cursor` (-1: at the end) is amid it.
pub fn beside_field(listed: i32, cursor: i32) -> bool {
    listed >= 0 || cursor >= 0
}

/// The cursor's margin in the row scrolled to it.
pub const REVEAL_DP: i32 = 32;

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

/// The 14 and 18 keys, 乱序17's, and 双拼's and 注音's nine keys; pinyin's and the tables' nine keys show syllables or letters in the column.
pub fn shows_strip(layout: Layout) -> bool {
    use Layout::{
        Pinyin14, Pinyin18, Shuangpin14, Shuangpin17, Shuangpin18, ShuangpinNine, Table14, Table18, ZhuyinNine,
    };
    matches!(
        layout,
        Pinyin14 | Pinyin18 | Shuangpin14 | Shuangpin18 | Shuangpin17 | ShuangpinNine | ZhuyinNine | Table14 | Table18
    )
}

/// The keyboards with the syllables beside the code: 双拼's nine keys have them in their column, 注音's have none.
pub fn holds_syllables(layout: Layout) -> bool {
    shows_strip(layout) && !matches!(layout, Layout::ShuangpinNine | Layout::ZhuyinNine)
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

/// The row grown for editing, tapped or held: it stays so while the cursor is amid the code and goes back once the
/// cursor is at the end again (typing on there, a pick, a commit) or there is no code.
pub fn enlarged(was: bool, touched: bool, code_empty: bool, cursor: i32) -> bool {
    !code_empty && (touched || was && cursor >= 0)
}

/// The toolbar takes the height of the code row over it too: nothing in the row, and nothing but the toolbar in the bar.
pub fn toolbar_fills(on: bool, row_in_keyboard: bool, row_empty: bool, toolbar_shown: bool) -> bool {
    on && row_in_keyboard && row_empty && toolbar_shown
}

/// The row's height grown, and its text's size times the normal one's.
pub const ENLARGED_DP: i32 = 44;
pub const ENLARGED_TEXT: f32 = 1.6;

/// Code points each side of the cursor the magnifier shows.
pub const MAGNIFIED: usize = 4;

/// What the magnifier over a finger held on the row shows: up to [MAGNIFIED] code points before the cursor at code
/// point `cursor` (past the end: the end) and after it.
pub fn magnified(code: &[u16], cursor: usize) -> (String, String) {
    let all: Vec<char> = char::decode_utf16(code.iter().copied()).map(|c| c.unwrap_or('\u{fffd}')).collect();
    let at = cursor.min(all.len());
    (all[at.saturating_sub(MAGNIFIED)..at].iter().collect(), all[at..(at + MAGNIFIED).min(all.len())].iter().collect())
}

/// The magnifier's top: `gap` above the row where the window has room down from `room_top`, else as far below it,
/// over the candidates (an input method draws nowhere outside its window).
pub fn magnifier_top(row_top: i32, row_bottom: i32, height: i32, gap: i32, room_top: i32) -> i32 {
    let above = row_top - gap - height;
    if above >= room_top { above } else { row_bottom + gap }
}

/// The magnifier's left, centred on the finger at `x` and kept inside `0..width`.
pub fn magnifier_left(x: i32, own: i32, width: i32) -> i32 {
    (x - own / 2).min(width - own).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("PY-354")
    #[test]
    fn the_row_grows_when_touched_and_stays_so_while_the_cursor_is_amid_the_code() {
        assert!(enlarged(false, true, false, -1));
        assert!(enlarged(true, false, false, 3));
        assert!(!enlarged(true, false, false, -1));
        assert!(!enlarged(true, true, true, 2));
        assert!(!enlarged(false, false, false, 2));
    }

    // @Uat("PY-430")
    #[test]
    fn a_tap_in_the_fields_code_lists_its_syllable_but_at_the_end() {
        assert!(field_tap_lists(0, 6) && field_tap_lists(5, 6));
        assert!(!field_tap_lists(6, 6));
        assert!(!beside_field(-1, -1));
        assert!(beside_field(1, -1) && beside_field(-1, 0));
    }

    // @Uat("ST-570")
    #[test]
    fn the_toolbar_fills_the_row_only_while_it_is_empty_in_the_keyboard_and_the_toolbar_is_shown() {
        assert!(toolbar_fills(true, true, true, true));
        for (on, inside, empty, toolbar) in
            [(false, true, true, true), (true, false, true, true), (true, true, false, true), (true, true, true, false)]
        {
            assert!(!toolbar_fills(on, inside, empty, toolbar), "{on} {inside} {empty} {toolbar}");
        }
    }

    // @Uat("PY-355")
    #[test]
    fn the_magnifier_shows_a_few_each_side_of_the_cursor() {
        let code: Vec<u16> = "你好zai jian".encode_utf16().collect();
        assert_eq!(magnified(&code, 2), ("你好".into(), "zai ".into()));
        assert_eq!(magnified(&code, 10), ("jian".into(), String::new()));
        assert_eq!(magnified(&code, 99), ("jian".into(), String::new()));
        let wide: Vec<u16> = "a😀b".encode_utf16().collect();
        assert_eq!(magnified(&wide, 2), ("a😀".into(), "b".into()));
    }

    // @Uat("PY-355")
    #[test]
    fn the_magnifier_goes_above_the_row_where_there_is_room_and_else_below_it() {
        assert_eq!(magnifier_top(200, 230, 80, 8, 0), 112);
        assert_eq!(magnifier_top(50, 80, 80, 8, 0), 88);
        assert_eq!(
            [magnifier_left(10, 100, 400), magnifier_left(200, 100, 400), magnifier_left(390, 100, 400)],
            [0, 150, 300]
        );
    }
}

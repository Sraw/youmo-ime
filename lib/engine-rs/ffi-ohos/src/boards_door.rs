//! [boards](crate::boards) through N-API.
use crate::boards::{self, BoardSent};
use napi_derive_ohos::napi;
use std::collections::HashMap;
use youmo_board::im_keyboards::spells_words;
use youmo_board::letter_board::{Face, LetterBoard as Board, Now};

/// A key as drawn: its send=, label and letters=.
#[napi(object)]
pub struct BoardKey {
    pub id: String,
    pub send: String,
    pub label: String,
    pub letters: String,
}

impl BoardKey {
    fn face(&self) -> Face<'_> {
        Face { id: &self.id, send: &self.send, label: &self.label, letters: &self.letters }
    }
}

/// The typing as a press finds it.
#[napi(object)]
pub struct BoardNow {
    pub time: f64,
    pub composing: bool,
    pub marks: HashMap<String, String>,
    /// The env's marks' `nineOne`.
    pub nine_one: Vec<String>,
    pub upper: bool,
    pub spells: bool,
}

/// One letter keyboard's keys.
#[napi]
pub struct LetterBoard(Board);

#[napi]
impl LetterBoard {
    /// Null for a keyboard whose keys type themselves. [layout]: the user's drawn for it; [nine_letters] `t9_letters`.
    #[napi(catch_unwind)]
    pub fn of(
        kind: String,
        scheme: String,
        multi_tap_ms: f64,
        layout: Option<String>,
        nine_letters: String,
    ) -> Option<LetterBoard> {
        boards::board(&kind, &scheme, multi_tap_ms as i64, layout.as_deref(), &nine_letters).map(LetterBoard)
    }

    /// The marks the table typed reads ([TableBoard]'s keys).
    #[napi(catch_unwind)]
    pub fn set_table_keys(&mut self, keys: String) {
        self.0.set_table_keys(&keys);
    }

    /// Null: not a key of these. [x], [y]: where on the key, 0 to 1.
    #[napi(catch_unwind)]
    pub fn press(&mut self, key: BoardKey, x: f64, y: f64, now: BoardNow) -> Option<BoardSent> {
        let marks: Vec<_> = now.marks.into_iter().collect();
        let told = Now {
            time: now.time as i64,
            composing: now.composing,
            marks: &marks,
            nine_one: &now.nine_one,
            upper: now.upper,
            spells: now.spells,
        };
        boards::press(&mut self.0, key.face(), (x, y), told)
    }

    /// A long press's or a swipe's character; null: as any keyboard's.
    #[napi(catch_unwind)]
    pub fn picked(&mut self, text: String, spells: bool) -> Option<BoardSent> {
        boards::picked(&mut self.0, &text, Now { spells, ..Now::default() })
    }

    #[napi(catch_unwind)]
    pub fn peek(&self, send: String, time: f64) -> Option<String> {
        self.0.peek(&send, time as i64)
    }

    /// Each key's character for the taps' neighbours ([LetterBoard::typing_mark]), empty for one that types no letter.
    #[napi(catch_unwind)]
    pub fn typing_chars(&self, keys: Vec<BoardKey>) -> Vec<String> {
        keys.iter().map(|k| self.0.typing_mark(k.face())).collect()
    }

    #[napi(catch_unwind)]
    pub fn reset(&mut self) {
        self.0.reset();
    }
}

/// The code row's dp in the keyboard over the keyboard [shown] (boardShown's).
#[napi(catch_unwind)]
pub fn code_strip_dp(shown: String) -> i32 {
    boards::code_strip_dp(&shown)
}

/// The dp of the code's strip over the app where the syllables are beside the code, over the keyboard [shown]
/// (boardShown's); 0 where they are not in the row.
#[napi(catch_unwind)]
pub fn syllable_strip_dp(shown: String) -> i32 {
    boards::syllable_strip_dp(&shown)
}

/// `code_row::tap_at`: a tap at UTF-16 [offset] of the row (aux, then the code with its cursor drawn); [cursor] -1 for
/// none. The code point the cursor goes before, for `moveCursor`.
#[napi(catch_unwind)]
pub fn code_tap_at(offset: u32, cursor: i32, aux: u32, preedit: String) -> u32 {
    let units: Vec<u16> = preedit.encode_utf16().collect();
    youmo_board::code_row::tap_at(offset as usize, usize::try_from(cursor).ok(), aux as usize, &units) as u32
}

/// `code_row::enlarged`: [cursor] -1 at the code's end.
#[napi(catch_unwind)]
pub fn code_row_enlarged(was: bool, touched: bool, empty: bool, cursor: i32) -> bool {
    youmo_board::code_row::enlarged(was, touched, empty, cursor)
}

/// The row's height grown (vp) and its text's size times the normal one's.
#[napi(catch_unwind)]
pub fn code_row_enlarged_size() -> Vec<f64> {
    use youmo_board::code_row::{ENLARGED_DP, ENLARGED_TEXT};
    vec![f64::from(ENLARGED_DP), f64::from(ENLARGED_TEXT)]
}

/// `code_row::toolbar_fills`.
#[napi(catch_unwind)]
pub fn toolbar_fills(on: bool, row_in_keyboard: bool, row_empty: bool, toolbar_shown: bool) -> bool {
    youmo_board::code_row::toolbar_fills(on, row_in_keyboard, row_empty, toolbar_shown)
}

/// `code_row::magnified`: what is before the cursor at code point [cursor] and after it.
#[napi(catch_unwind)]
pub fn code_magnified(code: String, cursor: u32) -> Vec<String> {
    let units: Vec<u16> = code.encode_utf16().collect();
    let (before, after) = youmo_board::code_row::magnified(&units, cursor as usize);
    vec![before, after]
}

/// `code_row::magnifier_left` and `magnifier_top` (vp): the magnifier's [own] width and height over a [row] from its top
/// to its bottom.
#[napi(catch_unwind)]
pub fn code_magnifier_at(x: f64, own: Vec<f64>, row: Vec<f64>, room_top: f64, width: f64, gap: f64) -> Vec<f64> {
    use youmo_board::code_row::{magnifier_left, magnifier_top};
    let at = |v: &[f64], i: usize| v.get(i).copied().unwrap_or(0.0) as i32;
    let left = magnifier_left(x as i32, at(&own, 0), width as i32);
    let top = magnifier_top(at(&row, 0), at(&row, 1), at(&own, 1), gap as i32, room_top as i32);
    vec![f64::from(left), f64::from(top)]
}

/// The keyboard shown for [im], by the engine's name of 双拼's [scheme].
#[napi(catch_unwind)]
pub fn board_shown(
    im: String,
    pinyin: String,
    shuangpin: String,
    english: String,
    table: String,
    scheme: String,
    password: bool,
) -> String {
    boards::shown(&im, [&pinyin, &shuangpin, &english, &table], &scheme, password)
}

/// The keyboard [letters] (boardShown's) gives way to while 快速输入 is open; itself where its keys type the keywords.
#[napi(catch_unwind)]
pub fn quick_input_letters(letters: String) -> String {
    boards::in_quick_input(&letters)
}

/// The letters of 2–9 as `t9_letters` [text] has them, for the nine keys' faces.
#[napi(catch_unwind)]
pub fn nine_letters(text: String) -> Vec<String> {
    boards::nine_letters(&text)
}

#[napi(catch_unwind)]
pub fn board_choices(im: String, scheme: String) -> Vec<String> {
    boards::choices(&im, &scheme)
}

/// The keyboard stored for 双拼 once [scheme] no longer offers the one chosen; null while it does.
#[napi(catch_unwind)]
pub fn board_fallback(chosen: String, scheme: String) -> Option<String> {
    boards::fallback(&chosen, &scheme)
}

/// Whether English's nine keys guess the word.
#[napi(catch_unwind)]
pub fn nine_spells(predictive: bool, suggests: bool, password: bool, address: bool) -> bool {
    spells_words(predictive, suggests, password || address)
}

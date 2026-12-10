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

    /// Null: not a key of these. [x], [y]: where on the key, 0 to 1.
    #[napi(catch_unwind)]
    pub fn press(&mut self, key: BoardKey, x: f64, y: f64, now: BoardNow) -> Option<BoardSent> {
        let marks: Vec<_> = now.marks.into_iter().collect();
        boards::press(&mut self.0, key.face(), (x, y), told(&marks, now.time, now.composing, now.upper, now.spells))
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

    /// Each key's character for the taps' neighbours, empty for one that types no letter.
    #[napi(catch_unwind)]
    pub fn typing_chars(&self, keys: Vec<BoardKey>) -> Vec<String> {
        keys.iter().map(|k| self.0.typing_char(k.face()).map(String::from).unwrap_or_default()).collect()
    }

    #[napi(catch_unwind)]
    pub fn reset(&mut self) {
        self.0.reset();
    }
}

fn told(marks: &[(String, String)], time: f64, composing: bool, upper: bool, spells: bool) -> Now<'_> {
    Now { time: time as i64, composing, marks, upper, spells }
}

/// The code row's dp in the keyboard over the keyboard [shown] (boardShown's).
#[napi(catch_unwind)]
pub fn code_strip_dp(shown: String) -> i32 {
    boards::code_strip_dp(&shown)
}

/// The keyboard shown for [im], by the engine's name of 双拼's [scheme].
#[napi(catch_unwind)]
pub fn board_shown(
    im: String,
    pinyin: String,
    shuangpin: String,
    english: String,
    scheme: String,
    password: bool,
) -> String {
    boards::shown(&im, [&pinyin, &shuangpin, &english], &scheme, password)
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

/// Whether English's nine keys guess the word. HarmonyOS's fields have no mark for "no suggestions".
#[napi(catch_unwind)]
pub fn nine_spells(predictive: bool, suggests: bool, password: bool, address: bool) -> bool {
    spells_words(predictive, suggests, password, address, false)
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A keyboard's events as a session's actions (`Keyboard.kt`, with `EngineEvent`): the addon's event numbers, the
//! private-use codes the host sends, and what each does to the session typing.

use super::EngineSession;
use super::im::{self, TableBoard};
use crate::handwriting::session::NO_PIECE;
use crate::pinyin::{CHAIZI, NineKeyLetters, ZhuyinKeys};
use crate::session::{Action, Context, Snapshot};
use crate::stroke::{FilterAct, StrokeKeys, Strokes};
use crate::text::{Text, code_point_count, offset_by_code_points};

/// `EngineEvent`: the androidengine addon's events, numbered as androidengine_public.h.
pub mod event {
    /// Argument: the code point.
    pub const CHAR: i32 = 0;
    pub const BACKSPACE: i32 = 1;
    pub const ENTER: i32 = 2;
    pub const ESCAPE: i32 = 3;
    pub const PAGE_UP: i32 = 4;
    pub const PAGE_DOWN: i32 = 5;
    /// Argument: index among all candidates.
    pub const PICK: i32 = 6;
    /// Cursor moved or input method left: input ends; with [RESET_DROP], what is shown is dropped.
    pub const RESET: i32 = 7;
    pub const RESET_DROP: i32 = 1;
    /// The input method left for another by a host short of memory: what it alone holds is let go after.
    pub const RESET_LEAVE: i32 = 2;
    /// Argument: fcitx keysym.
    pub const OTHER: i32 = 8;
    pub const FORGET: i32 = 9;
    pub const PIN: i32 = 11;
    pub const UNPIN: i32 = 12;
    pub const BLOCK: i32 = 13;
    /// Argument: the character the cursor goes before, in code points.
    pub const CURSOR: i32 = 14;
    /// What the app typed itself: a screen key where English suggests nothing, a character Chinese passed on.
    pub const TYPED: i32 = 15;
    /// A keypad character: never a session key.
    pub const KEYPAD: i32 = 16;
    /// A hardware non-letter sent to 双拼 alone; taken as [CHAR].
    pub const HARD_CHAR: i32 = 17;
    /// The bar's ×: 联想 put away.
    pub const DROP_PREDICTIONS: i32 = 18;
    /// Argument: index among all candidates.
    pub const DEMOTE: i32 = 19;
    /// Argument: index among all candidates.
    pub const UNDEMOTE: i32 = 20;
    /// What is typed goes in for the user, before text typed past the engine. Argument: the first candidate's index
    /// among all.
    pub const COMMIT_FIRST: i32 = 21;
    pub const TAP: i32 = 22;
}

const DIGITS: i32 = 10;
const ALPHABET: i32 = 26;
const REPLACEMENT: u16 = 0xFFFD;

// X keysyms, as androidengine passes non-character keys
const KEY_HOME: i32 = 0xff50;
const KEY_LEFT: i32 = 0xff51;
const KEY_RIGHT: i32 = 0xff53;
const KEY_END: i32 = 0xff57;
const KEY_KP_HOME: i32 = 0xff95;
const KEY_KP_LEFT: i32 = 0xff96;
const KEY_KP_RIGHT: i32 = 0xff98;
const KEY_KP_END: i32 = 0xff9c;

/// A half-open range of code points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Codes(pub i32, pub i32);

impl Codes {
    pub fn has(self, c: i32) -> bool {
        (self.0..self.1).contains(&c)
    }
}

/// `SYLLABLES`: the nine keys' offered syllables (U+E000 on).
pub const SYLLABLES: Codes = Codes(0xE000, 0xE000 + Action::SYLLABLE_IDS * Action::SYLLABLE_MAX as i32);
/// `LETTERS`: a letter typed as itself on the nine keys.
pub const LETTERS: Codes = Codes(0xF0000, 0xF0000 + 2 * ALPHABET);
/// `INK`: handwriting's reading as the payload.
pub const INK: i32 = 0xF0100;
/// `GLIDE`: a glide as the payload.
pub const GLIDE: i32 = 0xF0101;
/// `RECALL`: show what a context offers.
pub const RECALL: i32 = 0xF0102;
/// `AGAIN`: reread after learning changed under the input.
pub const AGAIN: i32 = 0xF0103;
/// `LOOKUP`: a table's 拼 key.
pub const LOOKUP: i32 = 0xF0104;
/// `STROKES`: a stroke drawn while composing (笔画筛选).
pub const STROKES: Codes = Codes(0xF0110, 0xF0110 + Strokes::KEYS.len() as i32);
/// 展开候选's bar: a stroke to filter by (笔画 too, where [STROKES] are typed), in [`Strokes::KEYS`]' order.
pub const FILTER_STROKES: Codes = Codes(0xF0120, 0xF0120 + Strokes::KEYS.len() as i32);
/// 展开候选's bar: a tone to filter by, 1–4.
pub const FILTER_TONES: Codes = Codes(0xF0128, 0xF012C);
/// 展开候选's bar: lone characters only.
pub const FILTER_SINGLES_ON: i32 = 0xF012C;
/// 展开候选's bar: every candidate again.
pub const FILTER_SINGLES_OFF: i32 = 0xF012D;
/// 展开候选's bar's ×: the strokes and tones dropped.
pub const FILTER_CLEAR: i32 = 0xF012E;
/// The candidate bar's 形: into an aux code (辅助码), or out of it.
pub const FILTER_AUX: i32 = 0xF012F;
/// `NINE_DIGITS`: English's nine keys.
pub const NINE_DIGITS: Codes = Codes(0xF0040, 0xF0040 + 2 * DIGITS);
/// `NINE_LETTERS`: a letter a nine key's long press pins into English's word.
pub const NINE_LETTERS: Codes = Codes(0xF0060, 0xF0060 + 2 * ALPHABET);
/// `PINYIN_NINE`: pinyin's nine keys' digits.
pub const PINYIN_NINE: Codes = Codes(0xF0400, 0xF0400 + DIGITS);
/// `PINYIN_18`: pinyin's 18 keys.
pub const PINYIN_18: Codes = Codes(0xF0410, 0xF0410 + ALPHABET);
/// `SHUANGPIN_14`: 双拼's 14 keys.
pub const SHUANGPIN_14: Codes = Codes(0xF0430, 0xF0430 + ALPHABET);
const ZHUYIN_GROUPS: i32 = 11;
const ZHUYIN_TONES: i32 = 5;
const ZHUYIN_SYMBOLS: i32 = 37;
/// `ZHUYIN_NINE`: 注音九键's keys.
pub const ZHUYIN_NINE: Codes = Codes(0xF0450, 0xF0450 + ZHUYIN_GROUPS + 1 + ZHUYIN_TONES + ZHUYIN_SYMBOLS);
/// `ZHUYIN_FULL`: 大千's keys.
pub const ZHUYIN_FULL: Codes = Codes(0xF0490, 0xF0490 + ZHUYIN_SYMBOLS + ZHUYIN_TONES);
/// `STROKE_KEYS`: 笔画's keys.
pub const STROKE_KEYS: Codes = Codes(0xF04C0, 0xF04C0 + StrokeKeys::CHARS.len() as i32);
/// 双拼's keys on a layout's own groups, by their place: apart from [CUSTOM_BLOCK]'s, pinyin's.
pub const SHUANGPIN_OWN: Codes = Codes(0xF04E0, 0xF04E0 + CUSTOM_MAX);
/// `STROKE_ZERO`: 笔画's screen 0.
pub const STROKE_ZERO: i32 = 0xF04C8;
/// `CHAIZI_SESSIONS`: the keyed sessions a key list's U enters 拆字 on, with the input method each is a keyboard of.
pub const CHAIZI_KEYBOARDS: [(&str, &str); 8] = [
    (im::T9, im::PINYIN),
    (im::PINYIN_KEYS, im::PINYIN),
    (im::PINYIN_KEYS18, im::PINYIN),
    (im::PINYIN_KEYS_OWN, im::PINYIN),
    (im::SHUANGPIN_KEYS18, im::SHUANGPIN),
    (im::SHUANGPIN_KEYS14, im::SHUANGPIN),
    (im::SHUANGPIN_NINE, im::SHUANGPIN),
    (im::SHUANGPIN_KEYS_OWN, im::SHUANGPIN),
];
/// `CHAIZI_U`: a grouped keyboard's U.
pub const CHAIZI_U: Codes = Codes(0xF04D0, 0xF04D0 + CHAIZI_KEYBOARDS.len() as i32);
/// `TAP_STEPS`: places across a key.
pub const TAP_STEPS: i32 = 17;
/// `TAPS`: the 14 keys' taps.
pub const TAPS: Codes = Codes(0xF0200, 0xF0200 + ALPHABET * TAP_STEPS);
/// `TAPS_18`: pinyin's 18 keys' taps.
pub const TAPS_18: Codes = Codes(0xF0500, 0xF0500 + ALPHABET * TAP_STEPS);
/// `TAP_ROWS`: places down a key.
pub const TAP_ROWS: i32 = 9;
const CUSTOM_MAX: i32 = 30;
/// `PLACES`: a layout's own keyboard's taps.
pub const PLACES: Codes = Codes(0xF1000, 0xF1000 + CUSTOM_MAX * TAP_STEPS * TAP_ROWS);
/// [PLACES] of 双拼, apart as [SHUANGPIN_OWN] is.
pub const SHUANGPIN_PLACES: Codes = Codes(0xF2200, 0xF2200 + CUSTOM_MAX * TAP_STEPS * TAP_ROWS);
/// [TAPS] of 双拼's 14 keys, apart as [SHUANGPIN_14] is.
pub const SHUANGPIN_TAPS: Codes = Codes(0xF3400, 0xF3400 + ALPHABET * TAP_STEPS);
/// [TAPS_18] of 双拼.
pub const SHUANGPIN_TAPS_18: Codes = Codes(0xF3600, 0xF3600 + ALPHABET * TAP_STEPS);
/// [TAPS] of 双拼's nine keys' digits.
pub const SHUANGPIN_TAPS_NINE: Codes = Codes(0xF3800, 0xF3800 + NINE_SP_KEYS * TAP_STEPS);
// 2 to 9: 微软's ; is one letter alone
const NINE_SP_KEYS: i32 = 8;

/// A table's 18 keys' taps, 14 keys' and nine keys' (2 to 9), and those of a layout's own groups: apart from pinyin's and
/// 双拼's, so a key typed before the input method changed is not read by the next.
pub const TABLE_TAPS_18: Codes = Codes(0xF0700, 0xF0700 + ALPHABET * TAP_STEPS);
pub const TABLE_TAPS_14: Codes = Codes(0xF0900, 0xF0900 + ALPHABET * TAP_STEPS);
pub const TABLE_TAPS_NINE: Codes = Codes(0xF0B00, 0xF0B00 + NINE_DIGIT_KEYS * TAP_STEPS);
pub const TABLE_PLACES: Codes = Codes(0xF4000, 0xF4000 + CUSTOM_MAX * TAP_STEPS * TAP_ROWS);
const NINE_DIGIT_KEYS: i32 = 8;
const FIRST_DIGIT: i32 = '2' as i32;
const ASCII: i32 = 0x80;
const TABLE_BOARDS: i32 = TableBoard::ALL.len() as i32;
/// What a table's keyboard of several letters a key types as itself, a board after another: a held key's letter, a mark,
/// 1. As a character alone it would be the full keyboard's, another session's.
pub const TABLE_AS_ITSELF: Codes = Codes(0xF5200, 0xF5200 + TABLE_BOARDS * ASCII);
/// The 拼 key of a table's keyboard of several letters a key, by board: [LOOKUP] is the one typed on last.
pub const TABLE_LOOKUP: Codes = Codes(0xF5400, 0xF5400 + TABLE_BOARDS);

/// `NineKeyLetters.G18_BLOCK`, `G14_BLOCK`, `NINE_SP_BLOCK`, `CUSTOM_BLOCK`: the grouped keyboards' code blocks.
pub const G18_FIRST: i32 = 0xF8C0;
pub const G14_FIRST: i32 = 0xF8DA;
pub const NINE_SP_FIRST: i32 = 0xF8F4;
pub const CUSTOM_BLOCK: Codes = Codes(0xF840, 0xF840 + CUSTOM_MAX);
const LETTERS_IN_BLOCK: i32 = 26;

/// `CHAIZI_SHOWN`: 拆字's marker as the field gets it.
pub const CHAIZI_SHOWN: u16 = b'U' as u16;

/// `syllableKey`: the character for index [index] of list [id].
pub fn syllable_key(index: i32, id: i32) -> u16 {
    assert!((0..Action::SYLLABLE_MAX as i32).contains(&index) && (0..Action::SYLLABLE_IDS).contains(&id));
    (SYLLABLES.0 + id * Action::SYLLABLE_MAX as i32 + index) as u16
}

/// `letterKey`.
pub fn letter_key(letter: u16, again: bool) -> i32 {
    LETTERS.0 + if again { ALPHABET } else { 0 } + (letter as i32 - 'a' as i32)
}

/// `pinyinNineKey`.
pub fn pinyin_nine_key(digit: u16) -> i32 {
    PINYIN_NINE.0 + (digit as i32 - '0' as i32)
}

/// `strokeKey`.
pub fn stroke_key(stroke: u16) -> i32 {
    STROKES.0 + Strokes::KEYS.iter().position(|&k| k == stroke).expect("a stroke") as i32
}

/// The bar's [act] as a key.
pub fn filter_key(act: FilterAct) -> i32 {
    match act {
        FilterAct::Stroke(c) => FILTER_STROKES.0 + Strokes::KEYS.iter().position(|&k| k == c).expect("a stroke") as i32,
        FilterAct::Tone(t) => FILTER_TONES.0 + t - 1,
        FilterAct::Singles(true) => FILTER_SINGLES_ON,
        FilterAct::Singles(false) => FILTER_SINGLES_OFF,
        FilterAct::Clear => FILTER_CLEAR,
        FilterAct::Aux => FILTER_AUX,
    }
}

/// The bar's act [c] is, None for another key.
pub fn filter_act(c: i32) -> Option<FilterAct> {
    Some(match c {
        _ if FILTER_STROKES.has(c) => FilterAct::Stroke(Strokes::KEYS[(c - FILTER_STROKES.0) as usize]),
        _ if FILTER_TONES.has(c) => FilterAct::Tone(c - FILTER_TONES.0 + 1),
        FILTER_SINGLES_ON => FilterAct::Singles(true),
        FILTER_SINGLES_OFF => FilterAct::Singles(false),
        FILTER_CLEAR => FilterAct::Clear,
        FILTER_AUX => FilterAct::Aux,
        _ => return None,
    })
}

/// `chaiziSession`: the session [code_point] of [CHAIZI_U] is for.
pub fn chaizi_session(code_point: i32) -> &'static str {
    CHAIZI_KEYBOARDS[(code_point - CHAIZI_U.0) as usize].0
}

/// `chaiziIm`: the input method whose keyboard sends [code_point] of [CHAIZI_U].
pub fn chaizi_im(code_point: i32) -> &'static str {
    CHAIZI_KEYBOARDS[(code_point - CHAIZI_U.0) as usize].1
}

/// `keyedChar`: the session-input key a keyed code stands for; None for any other.
pub fn keyed_char(c: i32) -> Option<u16> {
    let at = |r: Codes| (c - r.0) as usize;
    Some(match c {
        _ if PINYIN_NINE.has(c) => b'0' as u16 + at(PINYIN_NINE) as u16,
        _ if PINYIN_18.has(c) => (G18_FIRST + at(PINYIN_18) as i32) as u16,
        _ if SHUANGPIN_14.has(c) => (G14_FIRST + at(SHUANGPIN_14) as i32) as u16,
        _ if SHUANGPIN_OWN.has(c) => (CUSTOM_BLOCK.0 + at(SHUANGPIN_OWN) as i32) as u16,
        _ if ZHUYIN_NINE.has(c) => ZhuyinKeys::nine_char(at(ZHUYIN_NINE)),
        _ if ZHUYIN_FULL.has(c) => full_char(at(ZHUYIN_FULL)),
        _ if STROKE_KEYS.has(c) => StrokeKeys::CHARS[at(STROKE_KEYS)],
        STROKE_ZERO => b'0' as u16,
        _ if CHAIZI_U.has(c) => CHAIZI,
        _ => return None,
    })
}

// `ZhuyinKeys.FIRST`: ㄅ's code, the symbols in Unicode's order from it
const ZHUYIN_FIRST: u16 = 0xF880;

// `ZhuyinKeys.fullChar`: 大千's code [n]: a symbol, then the tones
fn full_char(n: usize) -> u16 {
    let symbols = ZHUYIN_SYMBOLS as usize;
    if n < symbols { ZHUYIN_FIRST + n as u16 } else { ZhuyinKeys::tone_code((n - symbols + 1) as i32) }
}

/// Each block of places across a key alone, with its keyboard's first code.
const TAPS_ACROSS: [(Codes, i32); 8] = [
    (TAPS, G14_FIRST),
    (TAPS_18, G18_FIRST),
    (SHUANGPIN_TAPS, G14_FIRST),
    (SHUANGPIN_TAPS_18, G18_FIRST),
    (SHUANGPIN_TAPS_NINE, NINE_SP_FIRST),
    (TABLE_TAPS_14, G14_FIRST),
    (TABLE_TAPS_18, G18_FIRST),
    (TABLE_TAPS_NINE, FIRST_DIGIT),
];

/// Each block of places both ways, a layout's own keyboard's.
const TAPS_PLACED: [Codes; 3] = [PLACES, SHUANGPIN_PLACES, TABLE_PLACES];

/// The table's board of several letters a key [c] is a code of; None for any other.
pub fn table_board_of(c: i32) -> Option<TableBoard> {
    let of = |first: i32| Some(TableBoard::ALL[first as usize]);
    match c {
        _ if TABLE_TAPS_18.has(c) => Some(TableBoard::Keys18),
        _ if TABLE_TAPS_14.has(c) => Some(TableBoard::Keys14),
        _ if TABLE_TAPS_NINE.has(c) => Some(TableBoard::Nine),
        _ if TABLE_PLACES.has(c) => Some(TableBoard::Own),
        _ if TABLE_AS_ITSELF.has(c) => of((c - TABLE_AS_ITSELF.0) / ASCII),
        _ if TABLE_LOOKUP.has(c) => of(c - TABLE_LOOKUP.0),
        _ => None,
    }
}

/// A tap on table [board]'s key [code], its [NineKeyLetters] code, at ([x], [y]), 0 to 1 from the top left; [y] is a
/// layout's own keys' alone.
pub fn table_tap(board: TableBoard, code: u16, x: f32, y: f32) -> i32 {
    let step = |at: f32, steps: i32| (at.clamp(0.0, 1.0) * (steps - 1) as f32).round() as i32;
    let across = step(x, TAP_STEPS);
    let on = |block: Codes, first: i32| block.0 + (i32::from(code) - first) * TAP_STEPS + across;
    match board {
        TableBoard::Keys18 => on(TABLE_TAPS_18, G18_FIRST),
        TableBoard::Keys14 => on(TABLE_TAPS_14, G14_FIRST),
        TableBoard::Nine => on(TABLE_TAPS_NINE, FIRST_DIGIT),
        TableBoard::Own => {
            let key = (i32::from(code) - CUSTOM_BLOCK.0) * TAP_STEPS + across;
            TABLE_PLACES.0 + key * TAP_ROWS + step(y, TAP_ROWS)
        }
    }
}

/// The code of ASCII [c] typed as itself on table [board].
pub fn table_as_itself(board: TableBoard, c: u8) -> i32 {
    TABLE_AS_ITSELF.0 + board as i32 * ASCII + i32::from(c & 0x7F)
}

/// The code of table [board]'s 拼 key.
pub fn table_look_up(board: TableBoard) -> i32 {
    TABLE_LOOKUP.0 + board as i32
}

// the character [TABLE_AS_ITSELF]'s [c] types
fn as_itself(c: i32) -> Option<u16> {
    TABLE_AS_ITSELF.has(c).then(|| ((c - TABLE_AS_ITSELF.0) % ASCII) as u16)
}

/// `isTap`.
pub fn is_tap(c: i32) -> bool {
    TAPS_PLACED.iter().any(|b| b.has(c)) || TAPS_ACROSS.iter().any(|(b, _)| b.has(c))
}

/// `untapped`: a tap's code and place.
pub fn untapped(c: i32) -> (u16, f32) {
    let steps = (TAP_STEPS - 1) as f32;
    if let Some((block, first)) = TAPS_ACROSS.into_iter().find(|(b, _)| b.has(c)) {
        let n = c - block.0;
        return ((first + n / TAP_STEPS) as u16, (n % TAP_STEPS) as f32 / steps);
    }
    let n = c - TAPS_PLACED.iter().find(|b| b.has(c)).expect("a tap").0;
    let across = (n / TAP_ROWS) % TAP_STEPS;
    let place = crate::pinyin::place(across as f32 / steps, (n % TAP_ROWS) as f32 / (TAP_ROWS - 1) as f32);
    ((CUSTOM_BLOCK.0 + n / (TAP_ROWS * TAP_STEPS)) as u16, place)
}

/// `tapKey` across alone: the 14 keys' codes; Java's `roundToInt` of the clamped place.
pub fn tap_key(code: u16, at: f32) -> i32 {
    let step = (at.clamp(0.0, 1.0) * (TAP_STEPS - 1) as f32).round() as i32;
    TAPS.0 + (code as i32 - G14_FIRST) * TAP_STEPS + step
}

/// `NineKeyLetters.ofCode`: the grouped keyboard [c] is a code of; [own] the layout's own in use.
pub fn keyboard_of_code(c: i32, own: Option<&NineKeyLetters>) -> Option<&NineKeyLetters> {
    if c > 0xFFFF {
        return None;
    }
    if CUSTOM_BLOCK.has(c) {
        return own.filter(|k| k.is_code(c as u16));
    }
    [NineKeyLetters::g14(), NineKeyLetters::g18(), NineKeyLetters::nine_sp()].into_iter().find(|k| k.is_code(c as u16))
}

/// `tappedCode`: a tap's code; None for any other.
pub fn tapped_code(c: i32) -> Option<u16> {
    is_tap(c).then(|| untapped(c).0)
}

/// `typedLetter`: the letter [c] types for a temporary mode (quick phrase, Unicode) that reads only letters: a tap
/// its half's letter, a grouped code its key's first letter, pinyin's nine-key code (and 笔画's 0) its digit; None
/// for others. [own] is the layout's own grouped keyboard in use (`NineKeyLetters.current`).
pub fn typed_letter(c: i32, own: Option<&NineKeyLetters>) -> Option<u16> {
    if PINYIN_NINE.has(c) || c == STROKE_ZERO {
        return keyed_char(c);
    }
    if TABLE_TAPS_NINE.has(c) {
        return Some(untapped(c).0);
    }
    if let Some(itself) = as_itself(c) {
        return Some(itself);
    }
    let internal = keyed_char(c).map_or(c, i32::from);
    // a code alone has no side: its key's first letter
    if !is_tap(internal) {
        return keyboard_of_code(internal, own).and_then(|k| k.letters(internal as u16).first().copied());
    }
    let (code, place) = untapped(internal);
    let letters = keyboard_of_code(i32::from(code), own)?;
    let group = letters.letters(code);
    if !letters.is_own() && !letters.weighs(code) {
        return group.first().copied();
    }
    // the letter the tap went least against, the first of ties; NaN last, as Kotlin's minBy orders floats
    (0..group.len())
        .min_by(|&a, &b| letters.against(code, a, place).total_cmp(&letters.against(code, b, place)))
        .map(|i| group[i])
}

/// Whether [c] is a code of one of the built-in grouped blocks (`G14_BLOCK`, `G18_BLOCK`).
pub fn in_block(c: i32, first: i32) -> bool {
    (first..first + LETTERS_IN_BLOCK).contains(&c)
}

/// `Keyboard.IDLE`.
pub fn idle() -> Snapshot {
    Snapshot::new(Text::new(), Text::new(), Vec::new(), 0, false, false, false, false)
}

/// What a keyboard keeps between events (`Keyboard`): the last snapshot shown; the session itself is passed in.
#[derive(Clone, Debug)]
pub struct Keyboard {
    shown: Snapshot,
    /// The text before the cursor with what the key passed on put in, for what the app typed for it ([event::TYPED]).
    passed: Option<Text>,
    /// 重输 is Escape and syllables come as [SYLLABLES].
    nine_keys: bool,
}

impl Keyboard {
    pub fn new(nine_keys: bool) -> Self {
        Keyboard { shown: idle(), passed: None, nine_keys }
    }

    pub fn showing(&self) -> &Snapshot {
        &self.shown
    }

    /// `first`: the shown page's start among all candidates.
    pub fn first(&self) -> i32 {
        self.shown.first
    }

    pub fn composing(&self) -> bool {
        !self.shown.preedit.is_empty() && !self.shown.predicting
    }

    /// `onEvent`: [payload] is what the host's key carries.
    pub fn on_event(
        &mut self,
        s: &mut dyn EngineSession,
        event: i32,
        arg: i32,
        learning: bool,
        payload: Option<&Action>,
    ) -> Snapshot {
        s.set_learning(learning);
        let passed = self.passed.take();
        let before = (learning && matches!(event, event::CHAR | event::KEYPAD)).then(|| s.before_cursor());
        self.shown = match event {
            event::CHAR if arg == CHAIZI as i32 => self.raw_marker(s),
            event::CHAR => self.char(s, arg, payload),
            event::KEYPAD => self.keypad(s, arg),
            event::BACKSPACE => s.apply(&Action::Backspace),
            event::ENTER | event::PAGE_UP | event::PAGE_DOWN | event::CURSOR | event::TAP | event::OTHER => {
                self.while_composing(s, event, arg)
            }
            event::ESCAPE => {
                if self.composing() || self.shown.predicting {
                    s.apply(&Action::Reset)
                } else if self.nine_keys {
                    Snapshot { handled: true, ..idle() }
                } else {
                    self.pass_on(s)
                }
            }
            event::PICK
            | event::FORGET
            | event::PIN
            | event::UNPIN
            | event::BLOCK
            | event::DEMOTE
            | event::UNDEMOTE => match Self::at_shown(s, arg, payload) {
                Some(at) => s.apply(&Self::pressed(event, at)),
                None => self.again(true),
            },
            event::COMMIT_FIRST => Snapshot { picked: true, ..s.commit_first(arg) },
            event::RESET => Snapshot { handled: false, ..Self::reset(s, arg) },
            event::TYPED => self.typed(s, arg, passed),
            event::DROP_PREDICTIONS => {
                if self.shown.predicting {
                    s.apply(&Action::DropPredictions)
                } else {
                    self.again(false)
                }
            }
            _ => self.pass_on(s),
        };
        self.passed = before.filter(|_| !self.shown.handled).map(|b| {
            let left = code_point_count(&b).saturating_sub(self.shown.delete_before.max(0) as usize);
            let mut b = b[..offset_by_code_points(&b, 0, left)].to_vec();
            b.extend_from_slice(&self.shown.commit);
            b
        });
        self.shown.clone()
    }

    /// Whether a hardware key's [event] finds anything to do: something typed, or a character that starts something.
    pub fn would_take(&self, s: &dyn EngineSession, event: i32, arg: i32) -> bool {
        if self.composing() {
            return true;
        }
        let c = u16::try_from(arg).unwrap_or(REPLACEMENT);
        match event {
            event::ESCAPE => self.shown.predicting,
            // as [keypad] and [char] go
            event::KEYPAD if !s.takes_every_character() && (0..DIGITS).contains(&(arg - '0' as i32)) => false,
            event::CHAR | event::KEYPAD => s.starts(c) || s.takes_every_character(),
            _ => false,
        }
    }

    /// `context`: [before] the cursor, moved where the engine did not. Whether the session offers candidates now.
    pub fn context(&mut self, s: &mut dyn EngineSession, c: &Context, learning: bool) -> bool {
        if !self.shown.preedit.is_empty() || !self.shown.candidates.is_empty() {
            return false;
        }
        if !learning {
            s.written_after(&c.wrote);
        }
        s.set_learning(learning);
        self.passed = None;
        let mut c = c.clone();
        c.host = true;
        self.shown = s.apply(&Action::Context(c));
        !self.shown.candidates.is_empty()
    }

    // the host's own characters, None for others
    fn host_char(&mut self, s: &mut dyn EngineSession, c: i32, payload: Option<&Action>) -> Option<Snapshot> {
        Some(match c {
            INK => match payload {
                Some(a @ Action::Ink { .. }) => s.apply(a),
                _ => s.apply(&Action::Ink { piece: NO_PIECE, reading: None }),
            },
            GLIDE => match payload {
                Some(a @ Action::Glide { .. }) => s.apply(a),
                _ => s.apply(&Action::Glide { glide: None, readings: None }),
            },
            RECALL => self.again(true),
            AGAIN => s.reread().unwrap_or_else(|| self.again(true)),
            _ if STROKES.has(c) => {
                Snapshot { handled: true, ..s.apply(&Action::Stroke(Strokes::KEYS[(c - STROKES.0) as usize])) }
            }
            _ if let Some(act) = filter_act(c) => {
                // none filters here (English): what was shown stays
                let shown = s.filter(act).unwrap_or_else(|| self.shown.clone());
                Snapshot { handled: true, commit: Text::new(), delete_before: 0, ..shown }
            }
            _ if c == LOOKUP || TABLE_LOOKUP.has(c) => s.apply(&Action::LookUp),
            _ => return None,
        })
    }

    fn raw_marker(&mut self, s: &mut dyn EngineSession) -> Snapshot {
        if self.composing() { Self::ended(s, CHAIZI) } else { self.pass_on(s) }
    }

    // grouped keyboards' codes are their sessions' keys; an unread digit or 拆字's U ends the input and goes in after
    fn keyed(&mut self, s: &mut dyn EngineSession, c: i32, k: u16, payload: Option<&Action>) -> Snapshot {
        // 笔画's 重输 is its session's key, which would first put in what is written over the keys
        if k == StrokeKeys::CLEAR && s.inking() {
            return s.apply(&Action::Reset);
        }
        let out = if c == STROKE_ZERO { Self::ended(s, k) } else { self.char(s, k as i32, payload) };
        if out.handled {
            return out;
        }
        let with = |extra: u16, out: Snapshot| {
            let mut commit = out.commit.clone();
            commit.push(extra);
            Snapshot { commit, handled: true, ..out }
        };
        if PINYIN_NINE.has(c) || c == STROKE_ZERO {
            with(k, out)
        } else if CHAIZI_U.has(c) {
            with(CHAIZI_SHOWN, out)
        } else {
            out
        }
    }

    // [TABLE_AS_ITSELF]'s, which the app cannot be left to type; a held key's letter is a code's only while one is typed
    fn itself(&mut self, s: &mut dyn EngineSession, c: u16, payload: Option<&Action>) -> Snapshot {
        let letter = (b'a' as u16..=b'z' as u16).contains(&c);
        let out = if letter && !self.composing() { self.pass_on(s) } else { self.char(s, i32::from(c), payload) };
        if out.handled {
            return out;
        }
        let mut commit = out.commit.clone();
        commit.push(c);
        Snapshot { commit, handled: true, ..out }
    }

    fn char(&mut self, s: &mut dyn EngineSession, c: i32, payload: Option<&Action>) -> Snapshot {
        if let Some(out) = self.host_char(s, c, payload) {
            return out;
        }
        let touch = match payload {
            Some(Action::Key { touch, .. }) => touch.clone(),
            _ => None,
        };
        if is_tap(c) {
            let (code, at) = untapped(c);
            return s.apply(&Action::Key { char: code, glided: false, at, touch, caps_lock: false });
        }
        if let Some(ch) = as_itself(c) {
            return self.itself(s, ch, payload);
        }
        if let Some(k) = keyed_char(c) {
            return self.keyed(s, c, k, payload);
        }
        if NINE_DIGITS.has(c) {
            let n = c - NINE_DIGITS.0;
            return s.apply(&Action::NineKey { digit: (b'0' as i32 + n % DIGITS) as u16, upper: n >= DIGITS, touch });
        }
        if NINE_LETTERS.has(c) {
            let n = c - NINE_LETTERS.0;
            let first = if n >= ALPHABET { b'A' } else { b'a' } as i32;
            return s.apply(&Action::NineKey { digit: (first + n % ALPHABET) as u16, upper: false, touch: None });
        }
        if LETTERS.has(c) && self.nine_keys {
            let n = c - LETTERS.0;
            let letter = (b'a' as i32 + n % ALPHABET) as u16;
            return s.apply(&Action::Letter { letter, again: n >= ALPHABET, glided: false });
        }
        let ch = if (0..=0xFFFF).contains(&c) { c as u16 } else { REPLACEMENT };
        if SYLLABLES.has(ch as i32) && (self.nine_keys || !self.shown.syllables.is_empty()) {
            let n = ch as i32 - SYLLABLES.0;
            let max = Action::SYLLABLE_MAX as i32;
            let picked = s.apply(&Action::Syllable { index: n % max, of: n / max });
            return Snapshot { picked: true, ..picked };
        }
        if self.locked(s, payload) {
            return self.pass_on(s);
        }
        if s.reads(ch) || s.takes_every_character() {
            return s.apply(&Action::Key { char: ch, glided: false, at: f32::NAN, touch, caps_lock: false });
        }
        let digit = digit_value(ch).filter(|_| !self.nine_keys);
        match digit {
            _ if self.composing() && ch == b' ' as u16 => Self::select(s, 0),
            Some(d) if self.composing() => Self::select(s, (d + DIGITS - 1) % DIGITS),
            _ => Self::ended(s, ch),
        }
    }

    // a capital under Caps Lock is meant as itself: the app types it, never 双拼's U
    fn locked(&self, s: &dyn EngineSession, payload: Option<&Action>) -> bool {
        !s.takes_every_character() && !self.composing() && matches!(payload, Some(Action::Key { caps_lock: true, .. }))
    }

    // ending input keeps what is written on the keys (InkOver, outermost); a drop does not
    fn reset(s: &mut dyn EngineSession, arg: i32) -> Snapshot {
        if arg != event::RESET_DROP
            && let Some(out) = s.end_input()
        {
            return out;
        }
        s.apply(&Action::Reset)
    }

    // told as a pick, never a key to type again
    fn select(s: &mut dyn EngineSession, index: i32) -> Snapshot {
        Snapshot { picked: true, ..s.apply(&Action::Select(index)) }
    }

    // the app types the key after the session's commit, unless something is still composing
    fn ended(s: &mut dyn EngineSession, c: u16) -> Snapshot {
        let out = s.apply(&Action::key(c));
        if out.preedit.is_empty() { Snapshot { handled: false, ..out } } else { out }
    }

    // a keypad digit is never a session key: picks the numbered candidate while composing, else the app's
    fn keypad(&mut self, s: &mut dyn EngineSession, c: i32) -> Snapshot {
        let digit = c - '0' as i32;
        let english = s.takes_every_character();
        let picks = !english || self.composing() && s.picks_by_digit();
        if !picks || !(0..DIGITS).contains(&digit) {
            return self.char(s, c, None);
        }
        if self.composing() { Self::select(s, (digit + DIGITS - 1) % DIGITS) } else { self.pass_on(s) }
    }

    // keys the session takes while composing, the app's otherwise
    fn while_composing(&mut self, s: &mut dyn EngineSession, event: i32, arg: i32) -> Snapshot {
        let composing = self.composing();
        if composing && event == event::OTHER {
            if s.takes_every_character() {
                return s.apply(&Action::CommitRaw);
            }
            return step(arg).map(|a| s.apply(&a)).filter(|o| o.handled).unwrap_or_else(|| self.again(true));
        }
        if composing {
            let action = match event {
                event::ENTER => Action::CommitRaw,
                event::PAGE_UP => Action::PreviousPage,
                event::PAGE_DOWN => Action::NextPage,
                event::CURSOR => Action::Cursor(utf16_offset(&self.shown.preedit, arg) as i32),
                event::TAP => Action::Tap(utf16_offset(&self.shown.preedit, arg) as i32),
                _ => panic!("event {event} is not one taken while composing"),
            };
            return s.apply(&action);
        }
        if event == event::CURSOR || event == event::TAP {
            let out = self.again(false);
            s.passed_on();
            return out;
        }
        self.pass_on(s)
    }

    // what the app typed itself: where English suggests nothing, and in Chinese after the key was passed on ([passed])
    fn typed(&mut self, s: &mut dyn EngineSession, c: i32, passed: Option<Text>) -> Snapshot {
        if !s.takes_every_character()
            && !self.composing()
            && let Some(c) = char::from_u32(c as u32).filter(|&c| c != '\0')
        {
            if s.learning() {
                let mut before = passed.unwrap_or_else(|| s.before_cursor());
                before.extend_from_slice(c.encode_utf16(&mut [0; 2]));
                s.rank_after(&before);
            }
            return self.again(false);
        }
        let committed = if self.composing() { Some(self.while_composing(s, event::ENTER, 0)) } else { None };
        if !s.takes_every_character() || !(0..=0xFFFF).contains(&c) {
            let passed = self.pass_on(s);
            return match committed {
                Some(it) => Snapshot { commit: it.commit, delete_before: it.delete_before, ..passed },
                None => passed,
            };
        }
        s.passed_on();
        let text: Text = if c == 0 { Text::new() } else { vec![c as u16] };
        s.typed(&text);
        committed.unwrap_or_else(idle)
    }

    // the index of the text the host showed at [index] (`Action.Shown`), if it moved since; None where it is gone
    fn at_shown(s: &mut dyn EngineSession, index: i32, payload: Option<&Action>) -> Option<i32> {
        let Some(Action::Shown(text)) = payload else { return Some(index) };
        if s.candidates(index, 1).first().is_some_and(|c| &c.text == text) {
            return Some(index);
        }
        // as far past it as the host fetched
        s.candidates(0, index.saturating_add(Action::SHOWN_CHUNK))
            .iter()
            .position(|c| &c.text == text)
            .map(|i| i as i32)
    }

    fn pressed(event: i32, index: i32) -> Action {
        match event {
            event::PICK => Action::Pick(index),
            event::FORGET => Action::Forget(index),
            event::PIN => Action::Pin(index),
            event::BLOCK => Action::Block(index),
            event::DEMOTE => Action::Demote { index, on: true },
            event::UNDEMOTE => Action::Demote { index, on: false },
            _ => Action::Unpin(index),
        }
    }

    // the last snapshot again with its commit and deletion done
    fn again(&self, handled: bool) -> Snapshot {
        Snapshot { commit: Text::new(), delete_before: 0, handled, ..self.shown.clone() }
    }

    /// `passOn`: the key is the app's; a prediction offer goes away.
    fn pass_on(&mut self, s: &mut dyn EngineSession) -> Snapshot {
        s.passed_on();
        if self.shown.predicting || s.takes_every_character() {
            Snapshot { handled: false, ..s.apply(&Action::Reset) }
        } else {
            idle()
        }
    }
}

// `Char.digitToIntOrNull`: any Unicode decimal digit, its value; the BMP's run in tens from their zero
fn digit_value(c: u16) -> Option<i32> {
    let is = |x: u16| crate::text::is_digit(x as u32);
    if !is(c) {
        return None;
    }
    let mut zero = c;
    while zero > 0 && is(zero - 1) && (c - zero) < 9 {
        zero -= 1;
    }
    Some(((c - zero) % 10) as i32)
}

fn step(key_sym: i32) -> Option<Action> {
    match key_sym {
        KEY_LEFT | KEY_KP_LEFT => Some(Action::Step(-1)),
        KEY_RIGHT | KEY_KP_RIGHT => Some(Action::Step(1)),
        KEY_HOME | KEY_KP_HOME => Some(Action::Step(i32::MIN)),
        KEY_END | KEY_KP_END => Some(Action::Step(i32::MAX)),
        _ => None,
    }
}

// [code_points] into [text] in UTF-16 units, capped at its end
fn utf16_offset(text: &[u16], code_points: i32) -> usize {
    offset_by_code_points(text, 0, code_point_count(text).min(code_points.max(0) as usize))
}

#[cfg(test)]
mod tests {
    use super::*;

    // KeyboardTapsTest, EnginesImKeyboardsTest and KeyboardCustomTest's typedLetter cases
    #[test]
    fn a_temporary_mode_gets_the_letter_of_the_half_tapped() {
        // GroupedCodes.kt's g14Code: the code by its key's first letter
        let g14 = |c: char| (G14_FIRST + (c as i32 - 'a' as i32)) as u16;
        let g18 = |c: char| NineKeyLetters::g18().key(c as u16);
        let tap18 = |code: u16, at: f32| TAPS_18.0 + (code as i32 - G18_FIRST) * TAP_STEPS + (at * 16.0).round() as i32;
        let letter = |c: i32| typed_letter(c, None).map(|l| char::from_u32(l as u32).unwrap());
        let rows = [
            (tap_key(g14('b'), 0.75), 'n'),
            (tap_key(g14('b'), 0.25), 'b'),
            (tap_key(g14('b'), 0.5), 'b'),
            (tap_key(g14('q'), 1.0), 'w'),
            (g14('b') as i32, 'b'),
            (g14('u') as i32, 'u'),
            (tap_key(g14('l'), 0.9), 'l'),
            (tap18(g18('b'), 0.75), 'n'),
            (tap18(g18('b'), 0.25), 'b'),
            (tap18(g18('w'), 1.0), 'e'),
            (0xF8C1, 'b'),
            (0xF8C8, 'i'),
            (0xF8CB, 'l'),
            (NINE_SP_FIRST, 'a'),
            (NINE_SP_FIRST + 3, 'j'),
            (pinyin_nine_key(b'6' as u16), '6'),
            (STROKE_ZERO, '0'),
            (
                PINYIN_18.0 + (g18('n') as i32 - G18_FIRST),
                char::from_u32(NineKeyLetters::g18().letters(g18('n'))[0] as u32).unwrap(),
            ),
        ];
        for (c, want) in rows {
            assert_eq!(letter(c), Some(want), "{c:x}");
        }
        for c in [g14('v') as i32, 0xF8C2, 0xF8FD, '⒈' as i32, 0x249C, 'b' as i32, letter_key(b'b' as u16, false), INK]
        {
            assert_eq!(letter(c), None, "{c:x}");
        }
        assert_eq!(tapped_code(tap_key(g14('b'), 0.75)), Some(g14('b')));
        assert_eq!(tapped_code(g14('b') as i32), None);
    }

    // @Uat("SP-126")
    #[test]
    fn shuangpins_taps_are_read_as_pinyins_of_the_same_place() {
        for (own, pinyins) in [(SHUANGPIN_TAPS, TAPS), (SHUANGPIN_TAPS_18, TAPS_18)] {
            assert_eq!(own.1 - own.0, pinyins.1 - pinyins.0);
            for n in 0..own.1 - own.0 {
                assert!(is_tap(own.0 + n));
                assert_eq!(untapped(own.0 + n), untapped(pinyins.0 + n));
                assert_eq!(typed_letter(own.0 + n, None), typed_letter(pinyins.0 + n, None));
            }
        }
        // WXYZ, the last of the nine keys'
        let on = |step| SHUANGPIN_TAPS_NINE.0 + 7 * TAP_STEPS + step;
        assert_eq!(on(16) + 1, SHUANGPIN_TAPS_NINE.1);
        assert_eq!(untapped(on(4)), ((NINE_SP_FIRST + 7) as u16, 0.25));
        for (step, letter) in [(0, b'w'), (6, b'x'), (10, b'y'), (16, b'z')] {
            assert_eq!(typed_letter(on(step), None), Some(letter.into()));
        }
    }

    #[test]
    fn a_temporary_mode_gets_the_letter_tapped_on_a_layouts_own_keys() {
        let own = NineKeyLetters::custom(&["abc", "def", "ghi", "jkl", "mno", "pq rs", "tuv", "wxyz"]);
        let code = |g: usize| own.codes[g];
        let place = |code: u16, x: f32, y: f32| {
            let across = (x * (TAP_STEPS - 1) as f32).round() as i32;
            let down = (y * (TAP_ROWS - 1) as f32).round() as i32;
            PLACES.0 + ((code as i32 - CUSTOM_BLOCK.0) * TAP_STEPS + across) * TAP_ROWS + down
        };
        let letter = |c: i32| typed_letter(c, Some(&own)).map(|l| char::from_u32(l as u32).unwrap());
        assert_eq!(letter(place(code(5), 0.0, 0.0)), Some('p'));
        assert_eq!(letter(place(code(5), 1.0, 0.0)), Some('q'));
        assert_eq!(letter(place(code(5), 0.1, 1.0)), Some('r'));
        assert_eq!(letter(place(code(5), 0.9, 0.9)), Some('s'));
        assert_eq!(letter(place(code(0), 1.0, 0.5)), Some('c'));
        assert_eq!(letter(code(7) as i32), Some('w'));
        // not the layout in use: nothing
        assert_eq!(typed_letter(place(code(5), 0.0, 0.0), None), None);
    }

    #[test]
    fn taps_round_trip_their_code() {
        let code = G14_FIRST as u16 + 3;
        let (back, at) = untapped(tap_key(code, 1.0));
        assert_eq!((back, at), (code, 1.0));
        assert_eq!(keyed_char(pinyin_nine_key(b'5' as u16)), Some(b'5' as u16));
        assert_eq!(utf16_offset(&[0xD83D, 0xDE00, b'a' as u16], 1), 2);
        assert_eq!(utf16_offset(&[0xD83D, 0xDE00, b'a' as u16], 9), 3);
        assert_eq!(utf16_offset(&[b'a' as u16], -1), 0);
    }

    // a hundred candidates `c0`..`c99`, asked from the host's side alone
    struct Listed;

    impl crate::session::Session for Listed {
        fn apply(&mut self, _: &Action) -> Snapshot {
            unreachable!()
        }
        fn reads(&self, _: u16) -> bool {
            false
        }
        fn learning(&self) -> bool {
            false
        }
        fn set_learning(&mut self, _: bool) {}
        fn candidates(&mut self, from: i32, count: i32) -> Vec<crate::session::Choice> {
            if from < 0 {
                return Vec::new();
            }
            (from..(from + count.max(0)).min(100))
                .map(|i| crate::session::Choice { text: text(i), ..Default::default() })
                .collect()
        }
        fn offers(&mut self, _: i32) -> crate::session::Offers {
            crate::session::Offers::NONE
        }
    }

    impl EngineSession for Listed {}

    fn text(i: i32) -> Text {
        crate::text::u16s(&format!("c{i}"))
    }

    // `KeyboardTest`'s Shown cases: the shown text found where it moved, within the chunk the host fetched past it
    #[test]
    fn a_shown_text_is_found_where_it_moved_within_the_chunk() {
        let at = |index: i32, shown: i32| Keyboard::at_shown(&mut Listed, index, Some(&Action::Shown(text(shown))));
        assert_eq!(at(3, 3), Some(3));
        assert_eq!(at(3, 7), Some(7));
        assert_eq!(at(5, 0), Some(0));
        // past index + 32 the host never had it: gone
        assert_eq!(at(1, 32), Some(32));
        assert_eq!(at(1, 33), None);
        assert_eq!(at(2, 100), None);
        // no text: the index as sent; a negative one with a text looks from the start, not panicking
        assert_eq!(Keyboard::at_shown(&mut Listed, 4, None), Some(4));
        assert_eq!(at(-1, 0), Some(0));
    }

    // leaves every key to the app, its last answer's edits asked for with it
    struct Leaving {
        known: Text,
        commit: Text,
        delete_before: i32,
        ranked: Vec<Text>,
    }

    impl crate::session::Session for Leaving {
        fn apply(&mut self, _: &Action) -> Snapshot {
            Snapshot { handled: false, commit: self.commit.clone(), delete_before: self.delete_before, ..idle() }
        }
        fn reads(&self, _: u16) -> bool {
            false
        }
        fn learning(&self) -> bool {
            true
        }
        fn set_learning(&mut self, _: bool) {}
        fn candidates(&mut self, _: i32, _: i32) -> Vec<crate::session::Choice> {
            Vec::new()
        }
        fn offers(&mut self, _: i32) -> crate::session::Offers {
            crate::session::Offers::NONE
        }
        fn before_cursor(&self) -> Text {
            self.known.clone()
        }
        fn rank_after(&mut self, before: &[u16]) {
            self.ranked.push(before.to_vec());
        }
    }

    impl EngineSession for Leaving {}

    // @Uat("PY-433")
    #[test]
    fn what_the_app_typed_follows_what_its_key_changed() {
        let u = crate::text::u16s;
        for (commit, delete_before, moved, want) in [
            ("", 0, false, "我😀，"),
            ("好", 0, false, "我😀好，"),
            ("好", 1, false, "我好，"),
            ("好", 1, true, "别处，"),
        ] {
            let mut s = Leaving { known: u("我😀"), commit: u(commit), delete_before, ranked: Vec::new() };
            let mut k = Keyboard::new(false);
            k.on_event(&mut s, event::CHAR, ',' as i32, true, None);
            if moved {
                s.known = u("别处");
                k.context(&mut s, &Context::of(u("别处")), true);
            }
            k.on_event(&mut s, event::TYPED, '，' as i32, true, None);
            assert_eq!(s.ranked, [u(want)], "{commit:?} in, {delete_before} deleted, moved: {moved}");
        }
    }
}

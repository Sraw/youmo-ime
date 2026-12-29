// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the keys of the letter keyboards past the full one send: the 14 and 18 keys, the nine keys of pinyin, 双拼 and
//! English, and the two zhuyin ones. A code goes to the input method's engine session, which the code itself names.

use youmo_engine::pinyin::{GROUP_SYMBOLS, NineKeyLetters, ZhuyinKeys};
use youmo_engine::runtime::im::{self, TableBoard};
use youmo_engine::runtime::keyboard as codes;
use youmo_scene::keys::nine_one;
use youmo_scene::kt::OMap;
use youmo_scene::layout::model::{Fragment, Layout as KeysLayout};

use crate::im_keyboards::Layout;
use crate::letter_keys::table_separates;
use crate::multi_tap::MultiTap;
use crate::scene_groups::{self, Group, Taken, Typist};

/// English's 连按 where the setting is off (ms).
pub const ENGLISH_TAP_MS: i64 = 600;
/// What follows a stacked key's character in [LetterBoard::typing_mark].
const STACKED: char = '|';
// 拼 as a layout writes it: whichever keyboard typed last
const LOOK_UP: &str = "code:U+F0104";
const TONES: &str = "ˉˊˇˋ˙";

/// A key as drawn.
#[derive(Clone, Copy, Debug, Default)]
pub struct Face<'a> {
    pub id: &'a str,
    /// The layout's send=.
    pub send: &'a str,
    pub label: &'a str,
    /// Its letters= in one row; empty for none.
    pub letters: &'a str,
}

/// The typing as a press finds it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Now<'a> {
    /// The touch's, ms.
    pub time: i64,
    pub composing: bool,
    /// Each punctuation key's mark as typed now.
    pub marks: &'a [(String, String)],
    /// 1's as the env's marks have them (`MarkSettings::nine_one`), typed where the key was drawn with them.
    pub nine_one: &'a [String],
    /// Shift, English's.
    pub upper: bool,
    /// English guesses the word from the digits ([spells_words](crate::im_keyboards::spells_words)).
    pub spells: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sent {
    /// The engine's key by its character.
    Key(char),
    /// Past the engine, `replacing` before the cursor taken back first.
    Commit { text: String, replacing: String },
}

impl Sent {
    fn code(c: i32) -> Option<Sent> {
        char::from_u32(c as u32).map(Sent::Key)
    }

    fn text(text: impl Into<String>) -> Sent {
        Sent::Commit { text: text.into(), replacing: String::new() }
    }
}

fn chaizi_code(kind: Layout, own: bool) -> Option<i32> {
    let session = match kind {
        Layout::Pinyin14 | Layout::Pinyin18 if own => im::PINYIN_KEYS_OWN,
        Layout::Shuangpin14 | Layout::Shuangpin18 if own => im::SHUANGPIN_KEYS_OWN,
        Layout::Pinyin14 => im::PINYIN_KEYS,
        Layout::Pinyin18 => im::PINYIN_KEYS18,
        Layout::Shuangpin18 => im::SHUANGPIN_KEYS18,
        Layout::Shuangpin14 => im::SHUANGPIN_KEYS14,
        Layout::ShuangpinNine => im::SHUANGPIN_NINE,
        _ => im::T9,
    };
    let at = codes::CHAIZI_KEYBOARDS.iter().position(|(s, _)| *s == session)?;
    Some(codes::CHAIZI_U.0 + at as i32)
}

/// What the 拆字 command types on `im_name`'s keyboard `kind` (`own`: a layout of its own groups), nothing typed before
/// it: a long press's U, or u where full pinyin's whole keyboard opens it. None where nothing does, `on` the setting's.
pub fn chaizi_key(im_name: &str, kind: Layout, own: bool, on: bool) -> Option<i32> {
    if !on {
        return None;
    }
    match (im_name, kind) {
        (im::PINYIN, Layout::Text) => Some('u' as i32),
        (im::SHUANGPIN, Layout::Text | Layout::Shuangpin17) => Some('U' as i32),
        (im::PINYIN, Layout::Pinyin14 | Layout::Pinyin18 | Layout::PinyinNine)
        | (im::SHUANGPIN, Layout::Shuangpin14 | Layout::Shuangpin18 | Layout::ShuangpinNine) => chaizi_code(kind, own),
        _ => None,
    }
}

/// [chaizi_key] where the keyboard (`kind`, its [Layout]'s name) reads a long press's letter itself
/// ([LetterBoard::picked]): that letter.
pub fn chaizi_pick(im_name: &str, kind: &str, on: bool) -> Option<&'static str> {
    let kind = Layout::ALL.into_iter().find(|l| format!("{l:?}") == kind)?;
    let key = chaizi_key(im_name, kind, false, on)?;
    Some(if key == 'u' as i32 { "u" } else { "U" })
}

/// What the nine keys' 1 types, as it is drawn (`label`): `nine_one`, or ，。？！ as `marks` map them (no column of them
/// beside it, a theme's picture or a layout's own label).
pub fn ones_marks(label: &str, nine_one: &[String], marks: &[(String, String)]) -> Vec<String> {
    // 分词: typed before the frame that takes it off the key
    if !nine_one.is_empty() && (label == nine_one.concat() || ["分词", "万能"].iter().any(|t| label.starts_with(t)))
    {
        return nine_one.to_vec();
    }
    nine_one::MARKS.map(|m| marks.iter().find(|(k, _)| k == m).map_or(m, |(_, v)| v).to_string()).to_vec()
}

/// One letter keyboard in use.
pub struct LetterBoard {
    kind: Layout,
    // 双拼's scheme types `;`
    semicolon: bool,
    groups: Vec<Group>,
    letters: NineKeyLetters,
    own: Option<Vec<String>>,
    // the marks the table typed has in its codes: 二笔's `;`
    table_keys: String,
    leaning: Vec<String>,
    tap: MultiTap,
    // the run's first letter was a capital
    run_upper: bool,
    started: bool,
}

/// The characters of [LetterBoard::typing_mark]s written one after another, each with whether its letters are stacked.
pub fn marked(marks: &str) -> Vec<(char, bool)> {
    let mut out: Vec<(char, bool)> = Vec::new();
    for c in marks.chars() {
        match out.last_mut() {
            Some((_, stacked)) if c == STACKED => *stacked = true,
            _ => out.push((c, false)),
        }
    }
    out
}

impl LetterBoard {
    /// None for a keyboard with no rules here (the full one, 乱序17's, 笔画's). `drawn` and `fragments`: the layout
    /// drawn, whose groups a grouped one goes by; [Refused](Taken::Refused) ones are typed as the built-in, which is then
    /// to be drawn ([LetterBoard::refused]).
    pub fn new(
        kind: Layout,
        semicolon: bool,
        multi_tap_ms: i64,
        drawn: Option<(&KeysLayout, &OMap<String, Fragment>)>,
    ) -> Option<(LetterBoard, bool)> {
        Self::of(kind, semicolon, multi_tap_ms, drawn.map(|(l, f)| scene_groups::of(l, f)).unwrap_or_default())
    }

    /// [LetterBoard::new] of the drawn layout's `groups`, none where it was not read.
    pub fn of(kind: Layout, semicolon: bool, multi_tap_ms: i64, groups: Vec<Group>) -> Option<(LetterBoard, bool)> {
        let built_in = match kind {
            Layout::Pinyin14 | Layout::Shuangpin14 | Layout::Table14 => NineKeyLetters::g14(),
            Layout::Pinyin18 | Layout::Shuangpin18 | Layout::Table18 => NineKeyLetters::g18(),
            Layout::ShuangpinNine => NineKeyLetters::nine_sp(),
            Layout::PinyinNine | Layout::EnglishNine | Layout::TableNine => NineKeyLetters::standard(),
            Layout::ZhuyinNine => ZhuyinKeys::nine(),
            Layout::ZhuyinFull => ZhuyinKeys::dachen(),
            Layout::Text | Layout::Shuangpin17 | Layout::Stroke => return None,
        };
        let tap_ms = if kind == Layout::EnglishNine && multi_tap_ms <= 0 { ENGLISH_TAP_MS } else { multi_tap_ms };
        let mut board = LetterBoard {
            kind,
            semicolon,
            groups: Vec::new(),
            letters: built_in.clone(),
            own: None,
            table_keys: String::new(),
            leaning: Vec::new(),
            tap: MultiTap::new(tap_ms),
            run_upper: false,
            started: false,
        };
        let mut refused = false;
        if board.grouped() {
            let written: Vec<&str> = groups.iter().map(|g| g.written.as_str()).collect();
            let shuangpins = matches!(kind, Layout::Shuangpin14 | Layout::Shuangpin18);
            // whether a table has its keys was asked as the layout was chosen (`table_keys`)
            let typist = if shuangpins { Typist::Shuangpin { semicolon } } else { Typist::Pinyin };
            match scene_groups::taken(&groups, built_in, typist) {
                Taken::BuiltIn => board.letters = NineKeyLetters::custom(&written),
                Taken::Own(letters) => {
                    board.own = Some(written.iter().map(|w| w.to_string()).collect());
                    board.letters = letters;
                }
                Taken::Refused(_) => refused = true,
            }
            board.leaning = scene_groups::leaning(&board.letters, (!refused).then_some(groups.as_slice()));
            board.groups = groups;
        }
        Some((board, refused))
    }

    /// The nine keys' letters of `t9_letters` (pinyin's, English's and the tables'; the others keep their own).
    pub fn set_nine_letters(&mut self, letters: &NineKeyLetters) {
        if matches!(self.kind, Layout::PinyinNine | Layout::EnglishNine | Layout::TableNine) {
            self.letters = letters.clone();
        }
    }

    /// The marks the table typed reads (its `TableKeyboard::keys`), sent as its own.
    pub fn set_table_keys(&mut self, keys: &str) {
        // 分词 is typed as pinyin's is
        self.table_keys = if table_separates(keys) { String::new() } else { keys.into() };
    }

    fn grouped(&self) -> bool {
        use Layout::{Pinyin14, Pinyin18, Shuangpin14, Shuangpin18, Table14, Table18};
        matches!(self.kind, Pinyin14 | Pinyin18 | Shuangpin14 | Shuangpin18 | Table14 | Table18)
    }

    /// A table's: its session of these keys.
    fn table(&self) -> Option<TableBoard> {
        match self.kind {
            Layout::Table14 | Layout::Table18 if self.own.is_some() => Some(TableBoard::Own),
            Layout::Table18 => Some(TableBoard::Keys18),
            Layout::Table14 => Some(TableBoard::Keys14),
            Layout::TableNine => Some(TableBoard::Nine),
            _ => None,
        }
    }

    // what a table's key types past its groups: 拼, and a mark or letter as itself, which alone would be the 26 keys'
    fn table_mark(&self, send: &str) -> Option<Sent> {
        let board = self.table()?;
        if send == LOOK_UP {
            return Sent::code(codes::table_look_up(board));
        }
        let mut chars = send.chars();
        let c = chars.next().filter(|c| chars.next().is_none() && self.table_keys.contains(*c))?;
        Sent::code(codes::table_as_itself(board, u8::try_from(c).ok()?))
    }

    /// A layout's own groups as written, for the engine to read their codes by.
    pub fn own(&self) -> Option<&[String]> {
        self.own.as_deref()
    }

    /// The next press is a key of its own: the cursor moved, what was typed is gone, Shift pressed.
    pub fn reset(&mut self) {
        self.tap.reset();
    }

    /// The last press typed a letter that uses Shift-once up.
    pub fn started(&self) -> bool {
        self.started
    }

    /// A tap `at` (across, down) its key, 0 to 1; none where no touch made it. None: not a key of these, the keyboard's
    /// own to act on.
    pub fn press(&mut self, key: Face, at: Option<(f32, f32)>, now: Now) -> Option<Sent> {
        self.started = false;
        if let Some(sent) = self.table_mark(key.send) {
            self.tap.reset();
            return Some(sent);
        }
        match self.kind {
            _ if self.grouped() => self.group_code(key).and_then(|c| self.tapped(c, at)),
            Layout::ZhuyinNine | Layout::ZhuyinFull => self.zhuyin(key, now.composing),
            _ => self.nine(key, at, now),
        }
    }

    /// A long press's or a swipe's one character, read as a key. None: as any keyboard's.
    pub fn picked(&mut self, c: char, now: Now) -> Option<Sent> {
        self.started = false;
        if matches!(self.kind, Layout::ZhuyinNine | Layout::ZhuyinFull) {
            // a letter is no symbol's
            let past = c.is_ascii_alphanumeric().then(|| Sent::text(c));
            return self.zhuyin_code(c).and_then(Sent::code).or(past);
        }
        self.tap.reset();
        if let Some(board) = self.table()
            && (c.is_ascii_lowercase() || self.table_keys.contains(c))
        {
            // into the code while one is typed, the engine's to say
            return Sent::code(codes::table_as_itself(board, u8::try_from(c).ok()?));
        }
        if !c.is_ascii_alphanumeric() {
            return None;
        }
        if self.kind == Layout::EnglishNine {
            self.started = c.is_ascii_alphabetic();
            let pinned = now.spells && self.started;
            return if pinned { Sent::code(nine_letter(c)) } else { Some(Sent::text(c)) };
        }
        // the capital alone: the list's u is the letter; a table has no 拆字
        let chaizi = if c == 'U' && self.table().is_none() { self.chaizi_u() } else { None };
        // an ASCII letter sent as a key would be the hardware keyboard's
        chaizi.or_else(|| Some(Sent::text(c)))
    }

    /// 连按's letter the digit would type now, for its bubble.
    pub fn peek(&self, send: &str, time: i64) -> Option<String> {
        if !matches!(self.kind, Layout::PinyinNine | Layout::EnglishNine) {
            return None;
        }
        let digit = digit_of(send).filter(|d| ('2'..='9').contains(d))?;
        let c = self.tap.peek(digit as u16, self.letters.letters(digit as u16), time)?;
        let c = char::from_u32(u32::from(c))?;
        // pinyin's keys are drawn in capitals
        let upper = self.kind != Layout::EnglishNine || self.run_upper;
        Some(if upper { c.to_ascii_uppercase() } else { c }.to_string())
    }

    /// What a typing key's taps are filed by for the slips between neighbours; None for another
    /// key.
    pub fn typing_char(&self, key: Face) -> Option<char> {
        let c = match self.kind {
            _ if self.grouped() => self.group_code(key)?,
            Layout::ZhuyinNine | Layout::ZhuyinFull => {
                let code = if key.send == "action:zhuyin" { self.zhuyin_key(key.label)? } else { return None };
                codes::keyed_char(code)?
            }
            _ => {
                let digit = digit_of(key.send).filter(|d| ('2'..='9').contains(d))?;
                if self.kind == Layout::ShuangpinNine { nine_sp_code(digit) } else { digit as u16 }
            }
        };
        char::from_u32(u32::from(c))
    }

    /// [LetterBoard::typing_char] as the phones keep it with the key drawn: [STACKED] after it where its letters are
    /// stacked; empty for None.
    pub fn typing_mark(&self, key: Face) -> String {
        self.typing_char(key).map_or_else(String::new, |c| {
            let mark = self.stacked(c).then_some(STACKED);
            [c].into_iter().chain(mark).collect()
        })
    }

    /// Whether the key `c` ([LetterBoard::typing_char]) is read by where down it a tap fell (its letters stacked).
    pub fn stacked(&self, c: char) -> bool {
        self.grouped() && self.own.is_none() && self.letters.rows_of(c as u32 as u16).len() > 1
    }

    // a layout's own: its place among the groups (a letter may be on more than one key); a key not found by id (one of a
    // when=), its group's first place
    fn group_code(&self, key: Face) -> Option<u16> {
        let first = key.letters.encode_utf16().next()?;
        if self.own.is_none() {
            return Some(self.letters.key(first)).filter(|c| self.letters.is_code(*c));
        }
        let by_id = self.groups.iter().position(|g| g.id == key.id && g.letters == key.letters);
        let place = by_id.or_else(|| self.groups.iter().position(|g| g.letters == key.letters))?;
        Some(codes::CUSTOM_BLOCK.0 as u16 + place as u16)
    }

    /// A built-in group the layout stacks goes by `down`: the engine reads a built-in code's place along its letters, so
    /// the top one is first.
    fn tapped(&self, c: u16, at: Option<(f32, f32)>) -> Option<Sent> {
        let code = i32::from(c);
        let own = self.own.is_some();
        let wire = match self.kind {
            Layout::Shuangpin14 | Layout::Shuangpin18 if own => codes::SHUANGPIN_OWN.0 + code - codes::CUSTOM_BLOCK.0,
            _ if own => code,
            Layout::Pinyin18 => codes::PINYIN_18.0 + code - codes::G18_FIRST,
            Layout::Shuangpin14 => codes::SHUANGPIN_14.0 + code - codes::G14_FIRST,
            _ => code,
        };
        let pinyins = matches!(self.kind, Layout::Pinyin14 | Layout::Pinyin18);
        let group = String::from_utf16_lossy(self.letters.letters(c));
        // a one-letter key weighs nothing itself, but where it was tapped weighs a key it slipped from
        let leans = self.leaning.contains(&group) || (!self.leaning.is_empty() && !self.letters.weighs(c));
        let at = at.filter(|(x, y)| leans && !x.is_nan() && !y.is_nan());
        if let Some(board) = self.table() {
            let (x, y) = at.unwrap_or((0.5, 0.5));
            let along = if !own && self.letters.rows_of(c).len() > 1 { y } else { x };
            return Sent::code(codes::table_tap(board, c, along, y));
        }
        let Some((x, y)) = at else { return Sent::code(wire) };
        if own {
            let (across, down) = (step(x, codes::TAP_STEPS), step(y, codes::TAP_ROWS));
            let n = (code - codes::CUSTOM_BLOCK.0) * codes::TAP_STEPS + across;
            let block = if pinyins { codes::PLACES } else { codes::SHUANGPIN_PLACES };
            return Sent::code(block.0 + n * codes::TAP_ROWS + down);
        }
        let along = step(if self.letters.rows_of(c).len() > 1 { y } else { x }, codes::TAP_STEPS);
        let (first, block) = match self.kind {
            Layout::Pinyin18 => (codes::TAPS_18, codes::G18_FIRST),
            Layout::Shuangpin18 => (codes::SHUANGPIN_TAPS_18, codes::G18_FIRST),
            Layout::Shuangpin14 => (codes::SHUANGPIN_TAPS, codes::G14_FIRST),
            _ => (codes::TAPS, codes::G14_FIRST),
        };
        Sent::code(first.0 + (code - block) * codes::TAP_STEPS + along)
    }

    /// The list's U: the session's 拆字 key.
    fn chaizi_u(&self) -> Option<Sent> {
        Sent::code(chaizi_code(self.kind, self.own.is_some())?)
    }

    fn nine(&mut self, key: Face, at: Option<(f32, f32)>, now: Now) -> Option<Sent> {
        let Some(digit) = digit_of(key.send) else {
            self.tap.reset();
            return None;
        };
        if digit == '1' && !now.composing {
            return Some(self.one(key.label, now));
        }
        match self.kind {
            Layout::EnglishNine => self.english(digit, now),
            Layout::TableNine => {
                self.tap.reset();
                let typed = |x| Sent::code(codes::table_tap(TableBoard::Nine, digit as u16, x, 0.5));
                match digit {
                    // any letter; 自然码's '
                    '1' => Sent::code(codes::table_as_itself(TableBoard::Nine, b'1')),
                    '2'..='9' if !self.letters.letters(digit as u16).is_empty() => {
                        typed(at.map(|(x, _)| x).filter(|x| !x.is_nan()).unwrap_or(0.5))
                    }
                    // a digit as a key would pick its numbered candidate
                    _ if now.composing => Some(Sent::text(digit)),
                    _ => Some(Sent::Key(digit)),
                }
            }
            Layout::ShuangpinNine => {
                self.tap.reset();
                Some(match digit {
                    // ing after an initial, the separator elsewhere
                    '1' if self.semicolon => return Sent::code(codes::NINE_SP_FIRST + 8),
                    // 双拼 separates with ', a digit being no key of it
                    '1' => Sent::Key('\''),
                    '2'..='9' => {
                        let code = i32::from(nine_sp_code(digit));
                        let first = codes::SHUANGPIN_TAPS_NINE.0 + (code - codes::NINE_SP_FIRST) * codes::TAP_STEPS;
                        return Sent::code(
                            at.filter(|(x, _)| !x.is_nan()).map_or(code, |(x, _)| first + step(x, codes::TAP_STEPS)),
                        );
                    }
                    _ => Sent::Key(digit),
                })
            }
            _ => {
                // a key the user left with no letters (t9_letters) ends the input as 0 does
                if !('2'..='9').contains(&digit) || self.letters.letters(digit as u16).is_empty() {
                    self.tap.reset();
                    // a digit sent as itself would pick its numbered candidate
                    return if now.composing {
                        Sent::code(codes::pinyin_nine_key(digit as u16))
                    } else {
                        Some(Sent::Key(digit))
                    };
                }
                let letters = self.letters.letters(digit as u16);
                match self.tap.press(digit as u16, letters, now.time) {
                    Some(letter) => Sent::code(codes::letter_key(letter, true)),
                    None => Sent::code(codes::pinyin_nine_key(digit as u16)),
                }
            }
        }
    }

    fn english(&mut self, digit: char, now: Now) -> Option<Sent> {
        if !('2'..='9').contains(&digit) || self.letters.letters(digit as u16).is_empty() {
            self.tap.reset();
            return Some(Sent::Key(if digit == '1' { '\'' } else { digit }));
        }
        if now.spells {
            self.tap.reset();
            self.start(now.upper);
            return Sent::code(nine_key(digit, now.upper));
        }
        let run: Vec<u16> = self.letters.letters(digit as u16).to_vec();
        let next = self.tap.press(digit as u16, &run, now.time);
        if next.is_none() {
            self.start(now.upper);
        }
        let upper = self.run_upper;
        Some(self.cycled(next.unwrap_or(run[0]), next.is_some(), |c| {
            if upper { c.to_ascii_uppercase() } else { c }.to_string()
        }))
    }

    fn start(&mut self, upper: bool) {
        self.run_upper = upper;
        self.started = true;
    }

    // 1's marks, the first until pressed again soon
    fn one(&mut self, label: &str, now: Now) -> Sent {
        let going = self.tap.marks.len() as u16;
        if going < 2 {
            // nothing to go round to: each press types its own
            self.tap.reset();
        }
        let next = self.tap.press(b'1'.into(), &(0..going).collect::<Vec<_>>(), now.time);
        if next.is_none() {
            self.tap.marks = ones_marks(label, now.nine_one, now.marks);
        }
        let mark = self.tap.marks[usize::from(next.unwrap_or(0))].clone();
        self.replacing(mark, next.is_some())
    }

    // what the run's last press committed goes ([MultiTap::typed]), not the letter before mapped anew
    fn cycled(&mut self, c: u16, again: bool, text: impl Fn(char) -> String) -> Sent {
        self.replacing(text(char::from_u32(u32::from(c)).unwrap_or_default()), again)
    }

    fn replacing(&mut self, text: String, again: bool) -> Sent {
        let last = std::mem::replace(&mut self.tap.typed, text.clone());
        Sent::Commit { text, replacing: if again { last } else { String::new() } }
    }

    fn zhuyin(&self, key: Face, composing: bool) -> Option<Sent> {
        let action = key.send.strip_prefix("action:")?;
        if let Some(tone) = action.strip_prefix("tone-") {
            return self
                .zhuyin_code(TONES.chars().nth(tone.parse::<usize>().ok()?.checked_sub(1)?)?)
                .and_then(Sent::code);
        }
        match action {
            "zhuyin" => self.zhuyin_key(key.label).and_then(Sent::code),
            "zhuyin-slot" if self.kind == Layout::ZhuyinNine => {
                // 分词 while typing, the comma else
                if composing {
                    Sent::code(codes::ZHUYIN_NINE.0 + GROUP_SYMBOLS.len() as i32)
                } else {
                    Some(Sent::Key(','))
                }
            }
            _ => None,
        }
    }

    // 注音九键: the group's
    fn zhuyin_key(&self, label: &str) -> Option<i32> {
        if self.kind == Layout::ZhuyinNine {
            return GROUP_SYMBOLS.iter().position(|g| *g == label).map(|g| codes::ZHUYIN_NINE.0 + g as i32);
        }
        let mut chars = label.chars();
        chars.next().filter(|_| chars.next().is_none()).and_then(|c| self.zhuyin_code(c))
    }

    // a symbol's or a tone mark's
    fn zhuyin_code(&self, c: char) -> Option<i32> {
        let tones = TONES.chars().count() as i32;
        let first_symbol = i32::from(ZhuyinKeys::symbol_code('ㄅ' as u32 as u16)?);
        let symbol = ZhuyinKeys::symbol_code(u16::try_from(u32::from(c)).ok()?).map(|s| i32::from(s) - first_symbol);
        let tone = TONES.chars().position(|m| m == c).map(|t| t as i32);
        if self.kind == Layout::ZhuyinNine {
            let bare = codes::ZHUYIN_NINE.0 + GROUP_SYMBOLS.len() as i32;
            return tone.map(|t| bare + 1 + t).or_else(|| symbol.map(|s| bare + 1 + tones + s));
        }
        let symbols = codes::ZHUYIN_FULL.1 - codes::ZHUYIN_FULL.0 - tones;
        tone.map(|t| codes::ZHUYIN_FULL.0 + symbols + t).or_else(|| symbol.map(|s| codes::ZHUYIN_FULL.0 + s))
    }
}

fn digit_of(send: &str) -> Option<char> {
    let mut chars = send.chars();
    chars.next().filter(|c| c.is_ascii_digit() && chars.next().is_none())
}

// the nearest of [steps] places
fn step(v: f32, steps: i32) -> i32 {
    (v.clamp(0.0, 1.0) * (steps - 1) as f32 + 0.5).floor() as i32
}

fn nine_sp_code(digit: char) -> u16 {
    codes::NINE_SP_FIRST as u16 + (digit as u16 - u16::from(b'2'))
}

fn nine_key(digit: char, upper: bool) -> i32 {
    codes::NINE_DIGITS.0 + if upper { 10 } else { 0 } + (digit as i32 - '0' as i32)
}

// [c] an ASCII letter
fn nine_letter(c: char) -> i32 {
    let first = if c.is_ascii_uppercase() { 26 - 'A' as i32 } else { -('a' as i32) };
    codes::NINE_LETTERS.0 + first + c as i32
}

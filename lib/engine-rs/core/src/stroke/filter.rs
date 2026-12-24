// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::Strokes;
use super::aux_code::{AuxKeys, AuxTable, KEPT_LETTERS};
use super::unicode::{is_ideographic, is_letter_or_digit};
use crate::reading::{ReadingTable, ToneMark, WordReading};
use std::collections::HashSet;
use std::rc::Rc;

/// The candidates of the input method 笔画筛选 filters, as its session lists them now.
pub trait CandidateSource {
    /// `Session.candidates(from, count)`'s texts: fewer at the end of the list.
    fn candidates(&mut self, from: usize, count: usize) -> Vec<Vec<u16>>;

    /// `Session.reading_of`: the [index]th's words as read now, for its tones; None where it has no reading.
    fn reading_of(&mut self, _index: usize) -> Option<Vec<WordReading>> {
        None
    }
}

/// Whether a character (a code point) is written in an order starting with some strokes: [`Strokes`].
pub trait StrokeStarts {
    fn starts_with(&self, c: i32, strokes: &[u16]) -> bool;
}

impl StrokeStarts for Strokes<'_> {
    fn starts_with(&self, c: i32, strokes: &[u16]) -> bool {
        Strokes::starts_with(self, c, strokes)
    }
}

/// How a filter's strokes, tones or aux letters go against a candidate's characters, each filter by its own: 首字, all
/// the first character's (one tone, the last chosen); 逐字, the nth the nth character's; 任意字, the strokes or letters
/// all one character's, whichever it is, the tones characters' in a row from any.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StrokeMode {
    #[default]
    Head,
    PerChar,
    Any,
}

impl StrokeMode {
    pub const ALL: [StrokeMode; 3] = [StrokeMode::Head, StrokeMode::PerChar, StrokeMode::Any];

    pub fn key(self) -> &'static str {
        match self {
            StrokeMode::Head => "Head",
            StrokeMode::PerChar => "PerChar",
            StrokeMode::Any => "Any",
        }
    }

    /// Anything unknown is [default].
    pub fn of(key: &str, default: Self) -> Self {
        Self::ALL.into_iter().find(|m| m.key() == key).unwrap_or(default)
    }
}

/// The tones 展开候选's bar filters by, ˉ ˊ ˇ ˋ: no neutral one.
pub const TONES: std::ops::RangeInclusive<i32> = 1..=4;
const TONES_SHOWN: [char; 4] = ['ˉ', 'ˊ', 'ˇ', 'ˋ'];
/// Before the aux code typed, after what else is chosen.
pub const AUX_SHOWN: char = '·';
/// A character without a code among the letters of those with one.
pub const NO_CODE: &str = "-";

// what was chosen, in turn, so backspace takes back the last
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chosen {
    Stroke,
    Tone,
}

// what a pick used up, held while [picks] of them stand
struct Used {
    picks: usize,
    drawn: Vec<u16>,
    tones: Vec<i32>,
    chosen: Vec<Chosen>,
    aux: Vec<Vec<u16>>,
}

// a candidate kept as far as it reaches: one of fewer characters than the strokes, tones or aux letters a character each goes
// after those of enough
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tier {
    Whole,
    Short,
}

/// The tones a character is read with, a bit each by [`ToneMark`]'s number; 0 for none known.
pub type CharTones<'s> = Box<dyn Fn(i32) -> u8 + 's>;

/// 笔画筛选, `StrokeFilter` of `engine/stroke/StrokeFilter.kt`: each stroke drawn keeps the candidates whose
/// first character starts so (its order in [strokes], the one `stroke.data` has, as 笔画 types it), in
/// the source's order; an emoji or mark goes as the candidate before it went. The first [look_ahead] are looked
/// through, asked a chunk at a time. The first kept stays first and the first [singles] lone characters come
/// right after it. This is the filter's list; [`StrokeFilterSession`](super::StrokeFilterSession) is the session around
/// it.
///
/// 展开候选's bar filters by more, all of it at once: tones (a character's by its reading now; a lone character by every
/// tone of its syllable, a neutral one by any), lone characters only, and each filter by its own [`StrokeMode`].
/// Kotlin's has none of these.
pub struct StrokeFilter<'s, 'a> {
    strokes: Option<&'s (dyn StrokeStarts + 'a)>,
    look_ahead: usize,
    singles: usize,
    mode: StrokeMode,
    // the list is one syllable's characters: 首字, whatever was set
    listed: bool,
    tone_table: Option<&'s dyn ReadingTable>,
    tone_mode: StrokeMode,
    // where no reading was typed: a character's tones, a bit each, 0 for one without a reading
    char_tones: Option<CharTones<'s>>,
    drawn: Vec<u16>,
    tones: Vec<i32>,
    singles_only: bool,
    chosen: Vec<Chosen>,
    used: Vec<Used>,
    // 辅助码: the table, whether its code is being typed, and each place's letters (a grouped key's all)
    aux: Option<Rc<AuxTable>>,
    aux_on: bool,
    aux_typed: Vec<Vec<u16>>,
    aux_keys: AuxKeys,
    aux_mode: StrokeMode,
    // each kept: its place in the source's list, and its text; [short]'s come after all of [kept]
    kept: Vec<(usize, Vec<u16>)>,
    short: Vec<(usize, Vec<u16>)>,
    scanned: usize,
    done: bool,
    last_kept: Option<Tier>,
    // the order shown, as indices into [kept]: the first and its marks, the lone characters moved up, then the rest
    order: Vec<usize>,
    moved: HashSet<usize>,
    rest_from: usize,
}

/// `LOOK_AHEAD`.
pub const LOOK_AHEAD: usize = 2000;
/// How far lone characters only look: past the look-ahead, as a table's one key lists over 20 000 (二笔 z 23 280,
/// about 5 ms on the emulator), short of an imported table's hundreds of thousands.
pub const SINGLES_LOOK_AHEAD: usize = 30_000;
/// `SINGLES`: how many lone characters come right after the first kept, unless set otherwise.
pub const SINGLES: usize = 2;
const CHUNK: usize = 32;

impl<'s, 'a> StrokeFilter<'s, 'a> {
    pub fn new(strokes: Option<&'s (dyn StrokeStarts + 'a)>, look_ahead: usize, singles: usize) -> Self {
        StrokeFilter {
            strokes,
            look_ahead,
            singles,
            mode: StrokeMode::Head,
            listed: false,
            tone_table: None,
            tone_mode: StrokeMode::PerChar,
            char_tones: None,
            drawn: Vec::new(),
            tones: Vec::new(),
            singles_only: false,
            chosen: Vec::new(),
            used: Vec::new(),
            aux: None,
            aux_on: false,
            aux_typed: Vec::new(),
            aux_keys: AuxKeys::default(),
            aux_mode: StrokeMode::Head,
            kept: Vec::new(),
            short: Vec::new(),
            scanned: 0,
            done: false,
            last_kept: None,
            order: Vec::new(),
            moved: HashSet::new(),
            rest_from: 0,
        }
    }

    pub fn set_listed(&mut self, on: bool) {
        self.listed = on;
    }

    // one syllable's characters listed: each of them is a first
    fn way(&self, mode: StrokeMode) -> StrokeMode {
        if self.listed { StrokeMode::Head } else { mode }
    }

    /// The strokes' way.
    pub fn with_mode(mut self, mode: StrokeMode) -> Self {
        self.mode = mode;
        self
    }

    /// Tones read by [table]; without one a tone chosen does nothing.
    pub fn with_tones(mut self, table: Option<&'s dyn ReadingTable>, mode: StrokeMode) -> Self {
        self.tone_table = table;
        self.tone_mode = mode;
        self
    }

    /// A candidate the source has no reading of goes by its characters' [tones].
    pub fn with_char_tones(mut self, tones: CharTones<'s>) -> Self {
        self.char_tones = Some(tones);
        self
    }

    pub fn filtering(&self) -> bool {
        !self.drawn.is_empty() || !self.tones.is_empty() || self.singles_only || !self.aux_typed.is_empty()
    }

    /// The keys an aux code is typed on, and its way.
    pub fn set_aux_keys(&mut self, keys: AuxKeys, mode: StrokeMode) {
        self.aux_keys = keys;
        self.aux_mode = mode;
    }

    pub fn aux_keys(&self) -> &AuxKeys {
        &self.aux_keys
    }

    /// Whether an aux code's letters go a character each.
    pub fn aux_per_char(&self) -> bool {
        self.way(self.aux_mode) == StrokeMode::PerChar
    }

    /// The aux code's table, None for none: a table gone ends the code being typed.
    pub fn set_aux_table(&mut self, table: Option<Rc<AuxTable>>) {
        if table.is_none() && self.aux_on {
            self.aux_off();
        }
        self.aux = table;
    }

    pub fn aux_table(&self) -> Option<&Rc<AuxTable>> {
        self.aux.as_ref()
    }

    /// Whether an aux code is being typed (after 形).
    pub fn aux_on(&self) -> bool {
        self.aux_on
    }

    /// Whether a letter of an aux code has been typed.
    pub fn aux_typed(&self) -> bool {
        !self.aux_typed.is_empty()
    }

    /// 形: into the aux code, or out of it with its letters dropped; nothing without a table.
    pub fn toggle_aux(&mut self) {
        if self.aux_on {
            self.aux_off();
            self.used.iter_mut().for_each(|u| u.aux.clear());
        } else if self.aux.is_some() {
            self.aux_on = true;
        }
    }

    /// Out of the aux code, its letters dropped.
    pub fn aux_off(&mut self) {
        self.aux_on = false;
        if !self.aux_typed.is_empty() {
            self.aux_typed.clear();
            self.clear_kept();
        }
    }

    /// The next place of the aux code, any of [keys]: whether it was taken, none past the table's longest code, or
    /// where each character has its own, past the longest candidate kept of [source]'s.
    pub fn aux_letter(&mut self, keys: Vec<u16>, source: &mut dyn CandidateSource) -> bool {
        let typed = self.aux_typed.len();
        let room = if !self.aux_per_char() {
            typed < self.aux.as_ref().map_or(0, |t| t.longest())
        } else {
            // the first always: nothing is kept yet
            typed == 0 || (0..).map_while(|i| self.in_order(source, i).map(ideographs)).any(|chars| chars > typed)
        };
        if !self.aux_on || !room {
            return false;
        }
        self.aux_typed.push(keys);
        self.clear_kept();
        true
    }

    /// The aux codes over [text]'s characters, one each, from 形 on (before a letter too); none where it has none. 首字:
    /// all its first character's over that one. 逐字: each character's letter ([NO_CODE] for one without), a lone one's
    /// every first letter. 任意字: a lone one's codes, a code of each character, or that of the one the letters typed fit.
    pub fn aux_over(&self, text: &[u16]) -> Vec<String> {
        let (Some(t), true, false) = (&self.aux, self.aux_on, text.is_empty()) else { return Vec::new() };
        let chars = code_points(text);
        let code =
            |&c: &i32| t.code_of(c as u32, &self.aux_typed, &self.aux_keys).map(|code| self.aux_keys.shown(code));
        let or_none = |c: Option<String>| c.unwrap_or_else(|| NO_CODE.into());
        let each: Vec<String> = match self.way(self.aux_mode) {
            StrokeMode::PerChar if chars.len() > 1 => {
                let each: Vec<Option<String>> =
                    chars.iter().enumerate().map(|(n, &c)| self.letter_of(t, c, n)).collect();
                if each.iter().all(Option::is_none) { Vec::new() } else { each.into_iter().map(or_none).collect() }
            }
            StrokeMode::Any if chars.len() > 1 && self.aux_typed.is_empty() => {
                let each: Vec<Option<String>> = chars.iter().map(code).collect();
                if each.iter().all(Option::is_none) { Vec::new() } else { each.into_iter().map(or_none).collect() }
            }
            StrokeMode::Any if chars.len() > 1 => {
                let fits = chars.iter().position(|c| code(c).is_some());
                let over = |(n, c)| if Some(n) == fits { code(c).unwrap_or_default() } else { String::new() };
                chars.iter().enumerate().map(over).collect()
            }
            mode => {
                let most = if mode == StrokeMode::PerChar { 1 } else { KEPT_LETTERS };
                let codes = t.hint(chars[0] as u32, &self.aux_keys, most);
                std::iter::once(codes).chain(chars[1..].iter().map(|_| String::new())).collect()
            }
        };
        if each.iter().all(String::is_empty) { Vec::new() } else { each }
    }

    /// [aux_over](Self::aux_over) as a candidate's hint, empty for none.
    pub fn aux_hint(&self, text: &[u16]) -> String {
        self.aux_over(text).join(" ").trim().to_string()
    }

    // the first letter of [c]'s code as shown, of the one its place, the [n]th, was typed by where it was
    fn letter_of(&self, t: &AuxTable, c: i32, n: usize) -> Option<String> {
        let typed = self.aux_typed.get(n).map_or(&[][..], std::slice::from_ref);
        let code = |typed| t.code_of(c as u32, typed, &self.aux_keys);
        code(typed).or_else(|| code(&[])).map(|code| self.aux_keys.shown(&code[..1]))
    }

    // what was typed of the aux code as shown: a nine key's letter as the first candidate kept has it, else a key's first
    fn aux_shown(&self) -> String {
        let guessed = matches!(self.aux_keys, AuxKeys::Nine(_));
        let chars = self.kept.first().or(self.short.first()).filter(|_| guessed).map(|(_, text)| code_points(text));
        let letters: Vec<u8> = match (&self.aux, chars) {
            (Some(t), Some(chars)) if self.aux_per_char() => {
                let of = |(n, k): (usize, &Vec<u16>)| {
                    let code = t.code_of(*chars.get(n)? as u32, std::slice::from_ref(k), &self.aux_keys)?;
                    code.first().copied()
                };
                self.aux_typed.iter().enumerate().filter_map(|(n, k)| of((n, k)).or_else(|| first_of(k))).collect()
            }
            (Some(t), Some(chars)) => {
                let reach = if self.way(self.aux_mode) == StrokeMode::Any { chars.len() } else { 1 };
                let mut codes = chars[..reach].iter().map(|&c| t.code_of(c as u32, &self.aux_typed, &self.aux_keys));
                let code = codes.find_map(|c| c).unwrap_or_default();
                let of = |(n, k): (usize, &Vec<u16>)| code.get(n).copied().or_else(|| first_of(k));
                self.aux_typed.iter().enumerate().filter_map(of).collect()
            }
            _ => self.aux_typed.iter().filter_map(|k| first_of(k)).collect(),
        };
        self.aux_keys.shown(&letters)
    }

    /// Whether it has strokes' data to filter by.
    pub fn has_strokes(&self) -> bool {
        self.strokes.is_some()
    }

    /// A stroke drawn ([`Strokes::KEYS`]; any other, or no strokes' data, does nothing): the list is made anew.
    pub fn stroke(&mut self, c: u16) {
        if Strokes::KEYS.contains(&c) && self.strokes.is_some() {
            self.drawn.push(c);
            self.chosen.push(Chosen::Stroke);
            self.clear_kept();
        }
    }

    /// A tone chosen ([TONES]; any other, or no table to read tones by, does nothing): the list is made anew.
    pub fn tone(&mut self, tone: i32) {
        if TONES.contains(&tone) && self.tone_table.is_some() {
            if self.way(self.tone_mode) == StrokeMode::Head {
                self.tones.clear();
                self.chosen.retain(|&c| c != Chosen::Tone);
            }
            self.tones.push(tone);
            self.chosen.push(Chosen::Tone);
            self.clear_kept();
        }
    }

    /// Lone characters only, or every candidate again.
    pub fn set_singles_only(&mut self, on: bool) {
        if self.singles_only != on {
            self.singles_only = on;
            self.clear_kept();
        }
    }

    pub fn singles_only(&self) -> bool {
        self.singles_only
    }

    /// Whether a stroke or tone is chosen, or an aux code is being typed, which backspace would take back.
    pub fn chose(&self) -> bool {
        !self.chosen.is_empty() || self.aux_on
    }

    /// Backspace: the aux code's last letter, the aux code itself once it has none, else the last stroke or tone.
    pub fn erase(&mut self) {
        if self.aux_on {
            if self.aux_typed.pop().is_some() {
                self.clear_kept();
            } else {
                self.aux_on = false;
            }
            return;
        }
        match self.chosen.pop() {
            Some(Chosen::Tone) => {
                self.tones.pop();
            }
            _ => {
                self.drawn.pop();
            }
        }
        self.clear_kept();
    }

    /// The strokes, tones and aux code dropped (`end`); lone characters only stays as it is.
    pub fn end(&mut self) {
        self.aux_on = false;
        self.aux_typed.clear();
        self.clear_chosen();
        self.used.clear();
    }

    /// The start of the input picked, [chars] characters of it, [picks] picks standing now: 逐字, a stroke, a tone and an
    /// aux letter a character go with it, the rest stay for what is left; 首字 and 任意字, all go, for good.
    pub fn picked(&mut self, chars: usize, picks: usize) {
        let mut aux = Vec::new();
        if self.aux_per_char() {
            aux.extend(self.aux_typed.drain(..chars.min(self.aux_typed.len())));
        }
        if !self.aux_per_char() || self.aux_typed.is_empty() {
            self.aux_off();
        }
        let each = |mode: StrokeMode, n: usize| if mode == StrokeMode::PerChar { chars.min(n) } else { n };
        let strokes = each(self.way(self.mode), self.drawn.len());
        let tones = each(self.way(self.tone_mode), self.tones.len());
        let mut used = Used {
            picks,
            drawn: self.drawn.drain(..strokes).collect(),
            tones: self.tones.drain(..tones).collect(),
            chosen: Vec::new(),
            aux,
        };
        let (mut strokes, mut tones) = (strokes, tones);
        self.chosen.retain(|&c| {
            let left = if c == Chosen::Stroke { &mut strokes } else { &mut tones };
            if *left == 0 {
                return true;
            }
            *left -= 1;
            used.chosen.push(c);
            false
        });
        if self.way(self.mode) != StrokeMode::PerChar {
            used.drawn.clear();
            used.chosen.retain(|&c| c != Chosen::Stroke);
        }
        if self.way(self.tone_mode) != StrokeMode::PerChar {
            used.tones.clear();
            used.chosen.retain(|&c| c != Chosen::Tone);
        }
        // one a pick: a pick made again in a pick's place replaces what that one had used
        self.used.retain(|u| u.picks != picks);
        if picks > 0 && !(used.chosen.is_empty() && used.aux.is_empty()) {
            let at = self.used.partition_point(|u| u.picks < picks);
            self.used.insert(at, used);
        }
        self.clear_kept();
    }

    /// What the pick that made [picks] picks used returns no more: it was made again.
    pub fn unpicked(&mut self, picks: usize) {
        self.used.retain(|u| u.picks != picks);
    }

    /// [picks] picks stand now: what those taken back had used is chosen again, before the rest.
    pub fn picks_stand(&mut self, picks: usize) {
        while self.used.last().is_some_and(|u| u.picks > picks) {
            let mut used = self.used.pop().expect("one used");
            used.drawn.append(&mut self.drawn);
            used.tones.append(&mut self.tones);
            used.chosen.append(&mut self.chosen);
            (self.drawn, self.tones, self.chosen) = (used.drawn, used.tones, used.chosen);
            if !used.aux.is_empty() && self.aux.is_some() {
                used.aux.append(&mut self.aux_typed);
                self.aux_typed = used.aux;
                self.aux_on = true;
            }
            self.clear_kept();
        }
    }

    /// [end], what picks used up kept to return as they are taken back.
    pub fn end_keeping_used(&mut self) {
        let used = std::mem::take(&mut self.used);
        self.end();
        self.used = used;
    }

    /// What picks used up returns no more.
    pub fn forget_used(&mut self) {
        self.used.clear();
    }

    /// The bar's ×: the strokes and tones dropped, the aux code kept (it has its own way out).
    pub fn clear_chosen(&mut self) {
        self.drawn.clear();
        self.tones.clear();
        self.chosen.clear();
        self.used.retain_mut(|u| {
            u.drawn.clear();
            u.tones.clear();
            u.chosen.clear();
            !u.aux.is_empty()
        });
        self.clear_kept();
    }

    /// How the strokes, tones and aux code chosen are shown after what is typed, empty for none; a grouped key's
    /// place by its first letter, a nine key's by the first candidate's looked at so far.
    pub fn shown(&self) -> String {
        let mut out = Strokes::shown(&self.drawn);
        out.extend(self.tones.iter().map(|&t| TONES_SHOWN[(t - 1) as usize]));
        if self.aux_on {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push(AUX_SHOWN);
            out.push_str(&self.aux_shown());
        }
        out
    }

    /// `refilter`'s part here: the list made anew for the strokes drawn, the source asked again.
    pub fn refilter(&mut self) {
        self.clear_kept();
    }

    /// How many of the source's candidates were looked through (`scanned`).
    pub fn scanned(&self) -> usize {
        self.scanned
    }

    /// The strokes drawn.
    pub fn drawn(&self) -> &[u16] {
        &self.drawn
    }

    fn clear_kept(&mut self) {
        self.kept.clear();
        self.short.clear();
        self.scanned = 0;
        self.done = false;
        self.last_kept = None;
        self.order.clear();
        self.moved.clear();
        self.rest_from = 0;
    }

    /// `keptAt`: the [i]th shown, and its place in the source's list.
    pub fn kept_at(&mut self, source: &mut dyn CandidateSource, i: usize) -> Option<(usize, &[u16])> {
        let k = if !self.lifts() {
            self.in_order(source, i)?;
            i
        } else {
            while self.order.len() <= i && self.extend(source) {}
            *self.order.get(i)?
        };
        let (at, text) = self.entry(k);
        Some((*at, text))
    }

    /// How many are kept, once the look-ahead is gone through; None before (`total`).
    pub fn total(&self) -> Option<usize> {
        self.done.then_some(self.kept.len() + self.short.len())
    }

    // lone characters lifted ahead: none asked for, all of them lone already, or a character's stroke, tone or letter
    // past the first, which a lone character never reaches
    fn lifts(&self) -> bool {
        let row = if self.way(self.tone_mode) == StrokeMode::Any { self.tones.len() } else { 0 };
        self.singles > 0 && !self.singles_only && self.per_char().max(row) <= 1
    }

    // how many characters the strokes, tones and aux letters reach into a candidate
    fn per_char(&self) -> usize {
        let each = |mode: StrokeMode, n: usize| if mode == StrokeMode::PerChar { n } else { 0 };
        each(self.way(self.mode), self.drawn.len())
            .max(each(self.way(self.tone_mode), self.tones.len()))
            .max(each(self.way(self.aux_mode), self.aux_typed.len()))
    }

    fn entry(&self, k: usize) -> &(usize, Vec<u16>) {
        if k < self.kept.len() { &self.kept[k] } else { &self.short[k - self.kept.len()] }
    }

    fn extend(&mut self, source: &mut dyn CandidateSource) -> bool {
        if self.order.is_empty() {
            if self.in_order(source, 0).is_none() {
                return false;
            }
            self.rest_from = self.group(source, 0, false);
            let (mut at, mut found) = (self.rest_from, 0);
            while found < self.singles {
                let Some(alone) = self.in_order(source, at).map(alone) else { break };
                if alone {
                    self.group(source, at, true);
                    found += 1;
                }
                at += 1;
            }
            return true;
        }
        loop {
            if self.in_order(source, self.rest_from).is_none() {
                return false;
            }
            let at = self.rest_from;
            self.rest_from += 1;
            if !self.moved.contains(&at) {
                self.order.push(at);
                return true;
            }
        }
    }

    // [at] and the marks right after it into the order ([moved]: lifted ahead of the rest); the place after them
    fn group(&mut self, source: &mut dyn CandidateSource, at: usize, moved: bool) -> usize {
        let take = |s: &mut Self, k: usize| {
            s.order.push(k);
            if moved {
                s.moved.insert(k);
            }
        };
        take(self, at);
        let mut next = at + 1;
        while self.in_order(source, next).is_some_and(mark) {
            take(self, next);
            next += 1;
        }
        next
    }

    // the [i]th kept in the source's order, looking further through the source as needed; the short ones once
    // the look-ahead is gone through
    fn in_order(&mut self, source: &mut dyn CandidateSource, i: usize) -> Option<&[u16]> {
        // lone characters only look further: the session's lone characters come after its words, past the
        // look-ahead where the words are many, and are told apart without a lookup
        let look_ahead = if self.singles_only { SINGLES_LOOK_AHEAD.max(self.look_ahead) } else { self.look_ahead };
        while self.kept.len() <= i && !self.done {
            let asked = CHUNK.min(look_ahead.saturating_sub(self.scanned));
            let chunk = if asked == 0 { Vec::new() } else { source.candidates(self.scanned, asked) };
            let got = chunk.len();
            for text in chunk {
                let tier = self.tier(&text, self.scanned, source);
                match tier {
                    Some(Tier::Whole) => self.kept.push((self.scanned, text)),
                    Some(Tier::Short) => self.short.push((self.scanned, text)),
                    None => {}
                }
                self.last_kept = tier;
                self.scanned += 1;
            }
            if got < asked || asked == 0 {
                self.done = true;
            }
        }
        if i < self.kept.len() {
            return Some(self.kept[i].1.as_slice());
        }
        if !self.done {
            return None;
        }
        self.short.get(i - self.kept.len()).map(|k| k.1.as_slice())
    }

    fn tier(&self, text: &[u16], at: usize, source: &mut dyn CandidateSource) -> Option<Tier> {
        if text.is_empty() {
            return None;
        }
        if self.singles_only && !alone(text) {
            return None;
        }
        // an emoji, a mark: it follows the word it is offered after, but has no tone to keep it by
        if mark(text) {
            return if self.tones.is_empty() { self.last_kept } else { None };
        }
        let chars = code_points(text);
        if !self.drawn.is_empty() && !self.strokes_fit(&chars) {
            return None;
        }
        // the aux code's look-up before a tone's, which reads the candidate's readings
        if !self.aux_typed.is_empty() && !self.aux_fits(&chars) {
            return None;
        }
        if !self.tones.is_empty() && !self.toned(&chars, at, source) {
            return None;
        }
        Some(if chars.len() < self.per_char() { Tier::Short } else { Tier::Whole })
    }

    fn aux_fits(&self, chars: &[i32]) -> bool {
        let Some(t) = &self.aux else { return false };
        match self.way(self.aux_mode) {
            StrokeMode::Head => t.fits(chars[0] as u32, &self.aux_typed),
            StrokeMode::PerChar => {
                chars.iter().zip(&self.aux_typed).all(|(&c, k)| t.fits(c as u32, std::slice::from_ref(k)))
            }
            StrokeMode::Any => chars.iter().any(|&c| t.fits(c as u32, &self.aux_typed)),
        }
    }

    fn strokes_fit(&self, chars: &[i32]) -> bool {
        match self.way(self.mode) {
            StrokeMode::Head => self.starts_with(chars[0], &self.drawn),
            StrokeMode::PerChar => chars.iter().zip(&self.drawn).all(|(&c, &d)| self.starts_with(c, &[d])),
            StrokeMode::Any => chars.iter().any(|&c| self.starts_with(c, &self.drawn)),
        }
    }

    fn starts_with(&self, c: i32, strokes: &[u16]) -> bool {
        self.strokes.is_some_and(|s| s.starts_with(c, strokes))
    }

    fn toned(&self, chars: &[i32], at: usize, source: &mut dyn CandidateSource) -> bool {
        match (source.reading_of(at), &self.char_tones) {
            (Some(words), _) => self.tones_fit(chars, words),
            (None, Some(tones_of)) => self.char_tones_fit(chars, tones_of),
            (None, None) => false,
        }
    }

    // [tones_fit] by the tones each character may have; one without a reading fits none, as one without strokes
    fn char_tones_fit(&self, chars: &[i32], tones_of: &CharTones<'s>) -> bool {
        if !chars.iter().any(|&c| is_ideographic(c)) {
            return false;
        }
        const ANY: u8 = 1 << ToneMark::NEUTRAL;
        let has = |c: i32, tone: i32| tones_of(c) & (1 << tone) != 0;
        let fits = |k: usize, tone: i32| {
            chars.get(k).is_none_or(|&c| !is_ideographic(c) || tones_of(c) & (ANY | 1 << tone) != 0)
        };
        let from = |at: usize| self.tones.iter().enumerate().all(|(k, &tone)| fits(at + k, tone));
        let met = |at: usize| {
            chars.len() == 1 || self.tones.iter().zip(&chars[at..]).any(|(&tone, &c)| is_ideographic(c) && has(c, tone))
        };
        match self.way(self.tone_mode) {
            StrokeMode::Any => (0..(chars.len() + 1).saturating_sub(self.tones.len())).any(|at| from(at) && met(at)),
            _ => from(0),
        }
    }

    // each tone a character's as read now; a lone character's any of its syllable's, a neutral or unknown one any, but
    // 任意字 one of a word's is met by a reading: every word of a neutral character would be kept else
    fn tones_fit(&self, chars: &[i32], words: Vec<WordReading>) -> bool {
        let Some(table) = self.tone_table else { return true };
        let lone = chars.len() == 1;
        let mut read: Vec<(i32, i32, i32)> = Vec::new();
        for w in &words {
            let tones = table.tones(&w.text, &w.syllables, w.word).unwrap_or_default();
            for (k, c) in w.text.chars().enumerate() {
                let syllable = w.syllables.get(k).copied().unwrap_or(-1);
                read.push((c as i32, syllable, tones.get(k).copied().unwrap_or(ToneMark::NONE)));
            }
        }
        let fits = |k: usize, tone: i32| {
            let Some(&(c, syllable, usual)) = read.get(k) else { return true };
            if usual == ToneMark::NONE || usual == ToneMark::NEUTRAL || usual == tone {
                return true;
            }
            lone && syllable >= 0 && table.allows(c, syllable, tone)
        };
        let from = |at: usize| self.tones.iter().enumerate().all(|(k, &tone)| fits(at + k, tone));
        let met = |at: usize| lone || self.tones.iter().zip(&read[at..]).any(|(&tone, &(_, _, usual))| usual == tone);
        match self.way(self.tone_mode) {
            StrokeMode::Any => (0..(read.len() + 1).saturating_sub(self.tones.len())).any(|at| from(at) && met(at)),
            _ => from(0),
        }
    }
}

fn first_of(key: &[u16]) -> Option<u8> {
    key.first().map(|&c| c as u8)
}

// a mark or an emoji: no letter, digit or ideograph (〇 is no letter to Java, but an ideograph)
fn mark(text: &[u16]) -> bool {
    let first = code_point_at(text, 0);
    !is_letter_or_digit(first) && !is_ideographic(first)
}

/// How many characters of [text] are ideographs; 0 for a mark or an emoji.
fn ideographs(text: &[u16]) -> usize {
    code_points(text).into_iter().filter(|&c| is_ideographic(c)).count()
}

// one character, an ideograph
fn alone(text: &[u16]) -> bool {
    if text.is_empty() {
        return false;
    }
    let first = code_point_at(text, 0);
    (if first >= 0x10000 { 2 } else { 1 }) == text.len() && is_ideographic(first)
}

fn code_points(text: &[u16]) -> Vec<i32> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let c = code_point_at(text, at);
        at += if c >= 0x10000 { 2 } else { 1 };
        out.push(c);
    }
    out
}

/// `String.codePointAt`: a surrogate pair as one code point, a lone surrogate as itself.
fn code_point_at(text: &[u16], at: usize) -> i32 {
    let c = text[at];
    if (0xD800..0xDC00).contains(&c) && at + 1 < text.len() && (0xDC00..0xE000).contains(&text[at + 1]) {
        return 0x10000 + ((c as i32 - 0xD800) << 10) + (text[at + 1] as i32 - 0xDC00);
    }
    c as i32
}

#[cfg(test)]
mod tests;

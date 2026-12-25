// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Reading, ReadingTable, ToneMark, Zhuyin};
use crate::data::{PinyinData, PinyinDictionary, WordIndex};
use crate::lattice::{CharReadings, char_readings_of};
use crate::pinyin::syllables;
use crate::text::{is_ideographic, is_letter};
use std::cell::OnceCell;
use std::rc::Rc;

/// What 候选词注音 shows per candidate character: nothing, toned pinyin, or zhuyin (`ReadingStyle`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadingStyle {
    Off,
    Pinyin,
    Zhuyin,
}

impl ReadingStyle {
    pub fn key(self) -> &'static str {
        match self {
            ReadingStyle::Off => "Off",
            ReadingStyle::Pinyin => "Pinyin",
            ReadingStyle::Zhuyin => "Zhuyin",
        }
    }

    /// `of`: anything unknown is [Off](Self::Off).
    pub fn of(key: Option<&str>) -> Self {
        [ReadingStyle::Off, ReadingStyle::Pinyin, ReadingStyle::Zhuyin]
            .into_iter()
            .find(|s| Some(s.key()) == key)
            .unwrap_or(ReadingStyle::Off)
    }
}

/// A candidate word as its session read it; [word] is its pinyin-data id, -1 if none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordReading {
    pub text: String,
    pub word: i32,
    pub syllables: Vec<i32>,
}

/// Between a character's readings (xíng/háng), as hints also write them.
const SEPARATOR: char = '/';
/// Between readings on a held candidate's compact line ([`CandidateReadings::line_of`]).
const LINE_SEPARATOR: &str = " / ";
/// After them when there are more than shown: hé/hè….
/// `MORE`: what is left unread.
pub const MORE: char = '…';
const MAX_SHOWN: usize = 2;
// the longest word looked for in a candidate's text, in UTF-16 units
const MAX_WORD: usize = 8;
const ASCII: u32 = 0x7f;
const ERHUA_PINYIN: &str = "r";
const ERHUA_ZHUYIN: &str = "ㄦ";
// readings of a word tried at most: 7 characters of 3 readings each (Predictor's)
const MAX_READINGS: usize = 2187;
// words whose final 儿 means child or son, read ér: every word one of these ends (小女儿)
const CHILD_ENDS: [&str; 11] = ["女儿", "婴儿", "幼儿", "孤儿", "男儿", "胎儿", "宠儿", "患儿", "健儿", "弃儿", "育儿"];
// and these whole, names spelt with it too (打小儿 and 多少儿 are 儿化)
const CHILD: [&str; 41] = [
    "少儿",
    "新生儿",
    "早产儿",
    "混血儿",
    "低能儿",
    "娇儿",
    "妻儿",
    "生儿",
    "孩儿",
    "小儿",
    "黄口小儿",
    "孙儿",
    "侄儿",
    "吾儿",
    "爱儿",
    "病儿",
    "痴儿",
    "产儿",
    "初生儿",
    "亲生儿",
    "双生儿",
    "孪生儿",
    "幸运儿",
    "弄潮儿",
    "畸形儿",
    "流浪儿",
    "巨大儿",
    "外孙儿",
    "残疾儿",
    "聋哑儿",
    "低体重儿",
    "缺陷儿",
    "治疗小儿",
    "乞儿",
    "徒儿",
    "麒麟儿",
    "好大儿",
    "香奈儿",
    "安琪儿",
    "笛卡儿",
    "帖木儿",
];

fn is_high(u: u16) -> bool {
    (0xD800..0xDC00).contains(&u)
}

fn is_low(u: u16) -> bool {
    (0xDC00..0xE000).contains(&u)
}

fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

// Kotlin's Char.isLetter: a surrogate half is none
fn letter_unit(c: char) -> bool {
    (c as u32) < 0x10000 && is_letter(c as u32)
}

/// Each code point's reading of a candidate in a style, empty where not Han or unread (`CandidateReadings.kt`).
/// A character whose tone is unknown (囖 lo) is toneless in pinyin and empty in zhuyin, where toneless would
/// read as tone 1. A candidate whose session knows its words goes by them; others by text, longest model words
/// first, each read the likeliest way.
pub struct CandidateReadings<'d> {
    data: &'d PinyinData<'d>,
    index: &'d WordIndex<'d, 'd>,
    table: &'d dyn ReadingTable,
    // traditional to simplified per character, the dictionary's (說 as 说)
    simplify: Box<dyn Fn(&str) -> String + 'd>,
    char_readings: Rc<OnceCell<Rc<CharReadings>>>,
}

impl<'d> CandidateReadings<'d> {
    pub fn new(
        data: &'d PinyinData<'d>,
        index: &'d WordIndex<'d, 'd>,
        table: &'d dyn ReadingTable,
        simplify: Box<dyn Fn(&str) -> String + 'd>,
    ) -> Self {
        CandidateReadings { data, index, table, simplify, char_readings: Rc::default() }
    }

    /// The characters' readings kept in [held], which others of the same data read by too, not in a copy of its own.
    pub fn with_char_readings(mut self, held: Rc<OnceCell<Rc<CharReadings>>>) -> Self {
        self.char_readings = held;
        self
    }

    fn char_readings(&self) -> &CharReadings {
        self.char_readings.get_or_init(|| Rc::new(char_readings_of(&self.data.dictionary, &self.data.vocabulary)))
    }

    fn unread() -> i32 {
        syllables().id("A")
    }

    /// `Predictor.reading` without a user: the dictionary's highest-weight reading of [word]; None if none.
    fn reading(&self, word: i32) -> Option<Vec<i32>> {
        if word < 0 || word as usize >= self.data.vocabulary.size() {
            return None;
        }
        let text = self.data.vocabulary.word(word as usize);
        let mut options: Vec<&[i32]> = Vec::new();
        for c in text.chars() {
            options.push(self.char_readings().get(&(c as u32))?);
        }
        struct Walk<'w> {
            dictionary: &'w PinyinDictionary<'w>,
            options: Vec<&'w [i32]>,
            word: i32,
            path: Vec<i32>,
            tried: usize,
            best: Option<Vec<i32>>,
            best_weight: f32,
        }
        fn visit(w: &mut Walk, depth: usize, node: i32) {
            if w.tried >= MAX_READINGS {
                return;
            }
            if depth == w.path.len() {
                w.tried += 1;
                for k in 0..w.dictionary.word_count(node) {
                    if w.dictionary.word(node, k) == w.word && w.dictionary.weight(node, k) > w.best_weight {
                        w.best_weight = w.dictionary.weight(node, k);
                        w.best = Some(w.path.clone());
                    }
                }
                return;
            }
            for i in 0..w.options[depth].len() {
                let s = w.options[depth][i];
                let child = w.dictionary.child(node, s);
                if child < 0 {
                    continue;
                }
                w.path[depth] = s;
                visit(w, depth + 1, child);
            }
        }
        let n = options.len();
        let mut walk = Walk {
            dictionary: &self.data.dictionary,
            options,
            word,
            path: vec![0; n],
            tried: 0,
            best: None,
            best_weight: f32::NEG_INFINITY,
        };
        visit(&mut walk, 0, PinyinDictionary::ROOT);
        walk.best
    }

    /// `of`: empty if nothing of [text] is shown; [words] when the session knows them.
    pub fn of(&self, text: &str, style: ReadingStyle, words: Option<&[WordReading]>) -> Vec<String> {
        if style == ReadingStyle::Off || !text.chars().any(|c| is_ideographic(c as u32) || c.len_utf16() == 2) {
            return Vec::new();
        }
        let given = words.filter(|w| w.iter().map(|w| w.text.as_str()).collect::<String>() == text);
        let read = match given {
            Some(w) => w.to_vec(),
            None => {
                let s = (self.simplify)(text);
                self.by_text(if len16(&s) == len16(text) { &s } else { text })
            }
        };
        let mut out: Vec<String> = Vec::new();
        for w in &read {
            let tones = self.table.tones(&w.text, &w.syllables, w.word);
            for (i, c) in w.text.chars().enumerate() {
                out.push(match &tones {
                    Some(t) if is_ideographic(c as u32) && w.syllables[i] != Self::unread() => {
                        Self::written(w.syllables[i], t[i], style)
                    }
                    _ => String::new(),
                });
            }
            if Self::erhua(w) {
                let last = out.len() - 1;
                out[last] = (if style == ReadingStyle::Zhuyin { ERHUA_ZHUYIN } else { ERHUA_PINYIN }).to_string();
            }
        }
        if out.iter().all(String::is_empty) { Vec::new() } else { out }
    }

    /// `readFrom`: the code point whose [`CharReadings`](super::CharReadings) apply: its own, else its simplified
    /// one's (還 还).
    pub fn read_from(&self, code_point: i32) -> i32 {
        if !self.data.char_readings.of(code_point, true).is_empty() {
            return code_point;
        }
        let Some(c) = char::from_u32(code_point as u32) else { return code_point };
        let s = (self.simplify)(&c.to_string());
        let mut chars = s.chars();
        match (chars.next(), chars.next()) {
            (Some(one), None) => one as i32,
            _ => code_point,
        }
    }

    /// The tones of [code_point]'s common readings, a bit each ([`ToneMark`]'s number); 0 where it has none.
    pub fn tones_of(&self, code_point: i32) -> u8 {
        let readings = self.data.char_readings.of(self.read_from(code_point), false);
        readings.iter().fold(0, |bits, r| bits | 1 << r.tone)
    }

    /// `ordered`: [code_point]'s readings, first the one it has in the longest dictionary word ending with
    /// [before] plus it (银 then 行: háng).
    pub fn ordered(&self, code_point: i32, before: &str, card: bool) -> Vec<Reading> {
        let all = self.data.char_readings.of(self.read_from(code_point), card);
        if all.len() < 2 || before.is_empty() {
            return all;
        }
        let Some(c) = char::from_u32(code_point as u32) else { return all };
        let joined = format!("{before}{c}");
        let s = (self.simplify)(&joined);
        let text: Vec<u16> = (if len16(&s) == len16(&joined) { s } else { joined }).encode_utf16().collect();
        let before_len = len16(before);
        let mut from = text.len().saturating_sub(MAX_WORD);
        if from > 0 && is_low(text[from]) {
            from += 1;
        }
        while from < before_len {
            let id = self.index.find(&text[from..]);
            let read = if id >= 0 { self.reading(id) } else { None };
            let piece = String::from_utf16_lossy(&text[from..]);
            if let Some(syllables) = read.filter(|s| s.len() == piece.chars().count()) {
                let tones = self.table.tones(&piece, &syllables, id);
                if let Some(r) =
                    tones.map(|t| Reading { syllable: syllables[syllables.len() - 1], tone: t[t.len() - 1] })
                    && let Some(at) = all.iter().position(|a| *a == r)
                {
                    let mut out = vec![r];
                    out.extend(all.iter().enumerate().filter(|(k, _)| *k != at).map(|(_, a)| *a));
                    return out;
                }
            }
            from += if is_high(text[from]) { 2 } else { 1 };
        }
        all
    }

    /// `allOf`: one character with all its readings ([ordered](Self::ordered)): the first two joined by `/`,
    /// then `…` if more; otherwise as [of](Self::of).
    pub fn all_of(&self, text: &str, style: ReadingStyle, before: &str) -> Vec<String> {
        let mut chars = text.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else { return self.of(text, style, None) };
        if style == ReadingStyle::Off || !is_ideographic(c as u32) {
            return self.of(text, style, None);
        }
        let all = self.ordered(c as i32, before, false);
        if all.len() < 2 {
            return self.of(text, style, None);
        }
        let shown: Vec<String> = all.iter().take(MAX_SHOWN).map(|r| Self::written(r.syllable, r.tone, style)).collect();
        if shown.iter().any(String::is_empty) {
            return self.of(text, style, None);
        }
        let more = if all.len() > MAX_SHOWN { MORE.to_string() } else { String::new() };
        vec![shown.join(&SEPARATOR.to_string()) + &more]
    }

    /// `lineOf`: a held candidate's compact line for one character read [first]: then its other readings, two in
    /// all, `…` if more (háng / xíng…); empty where [first] is.
    pub fn line_of(&self, text: &str, first: &str, style: ReadingStyle) -> String {
        let Some(c) = text.chars().next() else { return String::new() };
        if first.is_empty() {
            return String::new();
        }
        let mut rest: Vec<String> = Vec::new();
        for r in self.ordered(c as i32, "", false) {
            let w = Self::written(r.syllable, r.tone, style);
            if !w.is_empty() && w != first && !rest.contains(&w) {
                rest.push(w);
            }
        }
        let mut shown = vec![first.to_string()];
        shown.extend(rest.iter().take(MAX_SHOWN - 1).cloned());
        let more = if rest.len() > MAX_SHOWN - 1 { MORE.to_string() } else { String::new() };
        shown.join(LINE_SEPARATOR) + &more
    }

    /// `ofHint`: a pinyin [hint] of [text] as one reading per character in [style]: the hint's tones where
    /// given, else the tones they have in [text], toneless where unknown (empty in zhuyin); empty if [text] is
    /// not all Han or [hint] is not one syllable a character. A several-readings hint (`le/liao`) is drawn as
    /// one, the one [ordered](Self::ordered) puts first after [before].
    pub fn of_hint(&self, text: &str, hint: &str, style: ReadingStyle, before: &str) -> Vec<String> {
        if crate::phrase::kt_is_blank(hint) || !text.chars().all(|c| is_ideographic(c as u32)) {
            return Vec::new();
        }
        let trimmed = crate::phrase::kt_trim(hint);
        let several: Vec<&str> = trimmed.split(SEPARATOR).collect();
        if several.len() > 1 {
            return self.one_written(text, &several, style, before);
        }
        let parts: Vec<&str> = trimmed.split(' ').collect();
        if parts.len() != text.chars().count() || parts.iter().any(|p| p.is_empty() || !p.chars().all(letter_unit)) {
            return Vec::new();
        }
        let toned = parts.iter().any(|p| p.encode_utf16().any(|u| u as u32 > ASCII));
        let parsed: Vec<Option<(String, i32)>> =
            parts.iter().map(|p| if toned { ToneMark::parse(p) } else { None }).collect();
        let ids: Vec<i32> = parts
            .iter()
            .zip(&parsed)
            .map(|(p, q)| syllables().id(if toned { q.as_ref().map_or("", |q| q.0.as_str()) } else { p }))
            .collect();
        let parts: Vec<String> = parts.iter().map(|p| p.to_string()).collect();
        if style == ReadingStyle::Pinyin || ids.iter().any(|&i| i < 0) {
            return if toned || ids.iter().any(|&i| i < 0) { parts } else { self.of_syllables(text, &parts, &ids) };
        }
        // zhuyin: each syllable's symbols in the hint's tone or the character's
        let known = if toned { None } else { self.table.tones(text, &ids, -1) };
        ids.iter()
            .enumerate()
            .map(|(i, &id)| {
                let tone = if toned {
                    parsed[i].as_ref().map_or(ToneMark::NONE, |q| q.1)
                } else {
                    known.as_ref().map_or(ToneMark::NONE, |k| k[i])
                };
                Self::written(id, tone, style)
            })
            .collect()
    }

    /// `oneOf`: the one reading a several-readings hint of one character is drawn as: [ordered](Self::ordered)'s
    /// first among those [hint] lists; None if none applies.
    pub fn one_of(&self, text: &str, before: &str, hint: Option<&str>) -> Option<Reading> {
        let mut chars = text.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else { return None };
        let all = self.ordered(c as i32, before, false);
        let Some(hint) = hint else { return all.first().copied() };
        let listed: Vec<i32> = crate::phrase::kt_trim(hint)
            .split(SEPARATOR)
            .filter_map(|p| ToneMark::parse(p).map(|q| syllables().id(&q.0)).filter(|&i| i >= 0))
            .collect();
        all.into_iter().find(|r| listed.contains(&r.syllable))
    }

    // [one_of] of [several] in [style]; the hint's first if the data has none; nothing where [style] cannot write
    // the chosen one, since it is blocked in that one (PartsLookup.shownIn) and another would contradict it
    fn one_written(&self, text: &str, several: &[&str], style: ReadingStyle, before: &str) -> Vec<String> {
        if text.chars().count() != 1 || several.iter().any(|p| p.is_empty() || !p.chars().all(letter_unit)) {
            return Vec::new();
        }
        match self.one_of(text, before, Some(&several.join(&SEPARATOR.to_string()))) {
            None => self.of_hint(text, several[0], style, ""),
            Some(one) => {
                let w = Self::written(one.syllable, one.tone, style);
                if w.is_empty() { Vec::new() } else { vec![w] }
            }
        }
    }

    // [parts], toneless syllables of [text], with their tones in it where known
    fn of_syllables(&self, text: &str, parts: &[String], ids: &[i32]) -> Vec<String> {
        let word = WordReading { text: text.to_string(), word: -1, syllables: ids.to_vec() };
        let read = self.of(text, ReadingStyle::Pinyin, Some(std::slice::from_ref(&word)));
        parts.iter().enumerate().map(|(i, p)| read.get(i).filter(|r| !r.is_empty()).unwrap_or(p).clone()).collect()
    }

    // a word-final 儿 read er is 儿化 (哪儿 nǎ r; ㄦ without ˙), unless it means child (女儿 nǚ ér)
    fn erhua(w: &WordReading) -> bool {
        len16(&w.text) > 1
            && w.text.ends_with('儿')
            && w.syllables.last().is_some_and(|&s| s == syllables().id("er") || s == syllables().id("r"))
            && !CHILD.contains(&w.text.as_str())
            // 孙女儿 is 孙女 with 儿化
            && (w.text == "孙女儿" || !CHILD_ENDS.iter().any(|e| w.text.ends_with(e)))
    }

    // the one place a reading is written: in zhuyin none for an unknown tone, which would read as tone 1
    fn written(syllable: i32, tone: i32, style: ReadingStyle) -> String {
        match style {
            ReadingStyle::Zhuyin if tone == ToneMark::NONE => String::new(),
            ReadingStyle::Zhuyin => {
                Zhuyin::of(syllable).map_or(String::new(), |z| ToneMark::zhuyin(&String::from_utf16_lossy(z), tone))
            }
            _ => ToneMark::pinyin(syllables().spelling(syllable), tone),
        }
    }

    /// [text] as model words, longest first; a character no word starts with alone.
    fn by_text(&self, text: &str) -> Vec<WordReading> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut out = Vec::new();
        let mut at = 0;
        while at < units.len() {
            let mut found: Option<WordReading> = None;
            let mut end = units.len().min(at + MAX_WORD);
            while end > at && found.is_none() {
                // never split a surrogate pair
                if end == units.len() || !is_low(units[end]) {
                    let id = self.index.find(&units[at..end]);
                    let read = if id >= 0 { self.reading(id) } else { None };
                    let piece = String::from_utf16_lossy(&units[at..end]);
                    if let Some(s) = read.filter(|s| s.len() == piece.chars().count()) {
                        found = Some(WordReading { text: piece, word: id, syllables: s });
                    }
                }
                end -= 1;
            }
            let one = found.unwrap_or_else(|| {
                let n = if is_high(units[at]) && at + 1 < units.len() { 2 } else { 1 };
                let c = String::from_utf16_lossy(&units[at..at + n]);
                let cp = c.chars().next().map_or(0, |c| c as i32);
                // a dictionary-only character: its first reading with a known tone (囖 luó, not toneless lo),
                // else the first; with none, a syllable no character has, so it stays unmarked
                let all = self.char_readings().get(&(cp as u32));
                let toned = all.and_then(|all| {
                    all.iter()
                        .copied()
                        .find(|&s| self.table.tones(&c, &[s], -1).is_some_and(|t| t[0] != ToneMark::NONE))
                });
                let s = toned.or_else(|| all.and_then(|a| a.first().copied())).unwrap_or_else(Self::unread);
                WordReading { text: c, word: -1, syllables: vec![s] }
            });
            at += len16(&one.text);
            out.push(one);
        }
        out
    }
}

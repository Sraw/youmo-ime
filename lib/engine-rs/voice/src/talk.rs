// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What one talk types and when (`VoiceTalk`): tap to talk types the settled part as it is said, so the composing text
//! is only the changing tail; holding types all at the end. The writing goes over all it gives out, never over the heard
//! text it keeps, which the raw text is matched against.

use crate::jtext::{
    Text, among, ascii_digit, equals_ignore_case, is_ideographic, is_ws, letter_or_digit, starts_with, starts_with_at,
    take, trim_end, trim_end_by, u16s,
};
use crate::live::Heard;
use crate::marks;
use crate::numbers::{self, Kind};
use crate::spaces;
use crate::text;
use crate::writing::VoiceWriting;
use std::sync::Arc;

// what a number is said in, but its 万, 亿, 点 and 分之, which stay or are matched as characters
const SAID_DIGITS: &str = "零〇一二两三四五六七八九十百千幺";
// what the polish writes inside a number in digits
const IN_NUMBERS: &str = ".:%/";
// what is said inside a number beside its digits
const SAID_IN_NUMBERS: &str = "万亿点分之比";
const KINDS: [Kind; 6] = [Kind::Value, Kind::Digits, Kind::Time, Kind::Percent, Kind::Model, Kind::Ratio];
const PERCENT: &str = "百分之";
const UNITS: &str = "万亿";
// a pause's mark left at the end goes for the stop; a colon, a question's or an exclamation's was meant
const PAUSE_ENDS: &str = "，,、；;";
const ENDED: &str = "。.？?！!…：:”\"";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub typed: Text,
    pub composing: Text,
}

#[derive(Clone, Debug)]
pub struct VoiceTalk {
    as_it_goes: bool,
    writing: Arc<VoiceWriting>,
    // the start of the heard text (before the clean-up) typed, or taken by the app, so far
    typed: Text,
    last: Text,
    last_raw: bool,
    // the polish failed once: its raw text is out of step with the polished part typed, so nothing more goes as said
    halted: bool,
    // where each kept left the field's text, mid-word maybe: no said is matched across one
    kept_at: Vec<usize>,
    // 标点换成空格
    spaces: bool,
    /// The talk is not "nothing heard", whatever comes after.
    pub typed_any: bool,
}

impl VoiceTalk {
    pub fn new(as_it_goes: bool, writing: VoiceWriting) -> Self {
        VoiceTalk {
            as_it_goes,
            writing: Arc::new(writing),
            typed: Text::new(),
            last: Text::new(),
            last_raw: false,
            halted: false,
            kept_at: Vec::new(),
            spaces: false,
            typed_any: false,
        }
    }

    /// A press let go of at once goes on with no finger: what is settled is typed as it is said from here.
    pub fn goes_on(&mut self) {
        self.as_it_goes = true;
    }

    /// 标点换成空格: what it gives out has a space for each run of marks, none at its end.
    pub fn spaced(mut self, on: bool) -> Self {
        self.spaces = on;
        self
    }

    // the marks spaced before the writing: what the user's writing puts in (an address's dots) stays
    fn out(&self, text: &[u16], before: &[u16]) -> Text {
        if !self.spaces {
            return self.writing.write(&marks::one_each(text), before);
        }
        self.writing.write(&spaces::spaced(text, before), before)
    }

    /// [typing] false: nothing typed now (the field composes the engine's text), what settled is typed later.
    pub fn heard(&mut self, heard: &Heard, typing: bool) -> Step {
        self.last = heard.whole.clone();
        self.last_raw = heard.fallback;
        if heard.fallback {
            self.halted = true;
        }
        let types = self.as_it_goes && !self.halted && typing;
        if !types || !self.newly_settled(heard) {
            let composing = if self.typed.is_empty() {
                self.shown(heard)
            } else {
                self.rest(Some(&heard.whole), heard.fallback).unwrap_or_default()
            };
            return Step { typed: Text::new(), composing };
        }
        let part = heard.whole[self.typed.len()..heard.settled].to_vec();
        let before = std::mem::replace(&mut self.typed, heard.whole[..heard.settled].to_vec());
        // a sound alone between two marks (「嗯，」) types nothing, as it would alone
        let typed =
            cleaned(&part, &before).map(|t| self.out(marks::after_mark(&t, &before), &before)).unwrap_or_default();
        if !typed.is_empty() {
            self.typed_any = true;
        }
        Step { typed, composing: self.rest(Some(&heard.whole), false).unwrap_or_default() }
    }

    /// The whole heard text as the card shows it: as the field will have it.
    pub fn shown(&self, heard: &Heard) -> Text {
        let whole = &heard.whole;
        let fits = self.kept_at.last().is_some_and(|&l| l <= whole.len() && starts_with(whole, take(&self.typed, l)));
        if !fits {
            return self.out(&heard.text, &[]);
        }
        let mut out = Text::new();
        let mut before = Text::new();
        let mut from = 0;
        for cut in self.kept_at.iter().copied().chain(std::iter::once(whole.len())) {
            let piece = cleaned(&whole[from..cut], &before).unwrap_or_default();
            out.extend(self.out(marks::after_mark(&piece, &before), &before));
            before.extend_from_slice(&piece);
            from = cut;
        }
        out
    }

    fn newly_settled(&self, heard: &Heard) -> bool {
        heard.settled > self.typed.len() && starts_with(&heard.whole, &self.typed)
    }

    /// The whole heard text as last told.
    pub fn last(&self) -> &[u16] {
        &self.last
    }

    /// Left in the field as text (input restarted, the cursor unknown): all heard counts as typed.
    pub fn kept(&mut self) {
        self.typed = self.last.clone();
        if self.last.len() > self.kept_at.last().copied().unwrap_or(0) {
            self.kept_at.push(self.last.len());
        }
        if !self.last.is_empty() {
            self.typed_any = true;
        }
    }

    /// Taken from the field by the app (a chat sent): not typed again; what comes next is a new utterance.
    pub fn consumed(&mut self) {
        if !self.last.is_empty() {
            self.typed_any = true;
        }
        self.typed.clear();
        self.kept_at.clear();
        self.last.clear();
        self.last_raw = false;
        self.halted = false;
    }

    /// [raw]: the recognizer's text (the polish failed): what was typed found in it as a subsequence, marks aside.
    pub fn rest(&self, whole: Option<&[u16]>, raw: bool) -> Option<Text> {
        let whole = whole?;
        let found = if raw { self.after_typed_in(whole) } else { None };
        let from = found.unwrap_or_else(|| self.same_prefix(whole));
        // what is in the field before it: a number there counts for 「数字后」, a said is not matched across it
        let before = if found.is_some() { &self.typed[..] } else { take(&self.typed, from) };
        let rest = cleaned(&whole[from..], before)?;
        // all that was typed stays in the field, what differs from it here too
        let rest = marks::after_mark(&rest, &self.typed);
        (!rest.is_empty()).then(|| self.out(rest, before))
    }

    // the settled part changed after all (it should not): what differs is typed, not dropped
    fn same_prefix(&self, whole: &[u16]) -> usize {
        let most = self.typed.len().min(whole.len());
        let mut same = 0;
        while same < most && self.typed[same] == whole[same] {
            same += 1;
        }
        same
    }

    // what was typed found in raw in order, its marks skipped, raw's unmatched skipped; a number written in digits
    // (3, 50%, 8:05) matches the run raw said it in (三, 百分之五十)
    fn after_typed_in(&self, raw: &[u16]) -> Option<usize> {
        let typed = &self.typed;
        let percent = u16s(PERCENT);
        let (mut i, mut j) = (0, 0);
        while j < typed.len() {
            if !letter_or_digit(typed[j]) {
                j += 1;
            } else if i == raw.len() {
                return None;
            } else if ascii_digit(typed[j]) && (among(raw[i], SAID_DIGITS) || starts_with_at(raw, &percent, i)) {
                if let Some((said, wrote)) = number_written(&raw[i..], &typed[j..]) {
                    i += said;
                    j += wrote;
                    continue;
                }
                let from = j;
                while j < typed.len() && (ascii_digit(typed[j]) || among(typed[j], IN_NUMBERS)) {
                    j += 1;
                }
                // 「5万」: the number's 万 written as a character, matched as one
                let clock = typed[from..j].contains(&u16::from(b':'));
                let unit_written = typed.get(j).is_some_and(|&c| among(c, UNITS));
                i = after_said_number(raw, i, clock, unit_written);
            } else if equals_ignore_case(typed[j], raw[i]) {
                i += 1;
                j += 1;
            } else {
                i += 1;
            }
        }
        while i < raw.len() && !letter_or_digit(raw[i]) {
            i += 1;
        }
        Some(i)
    }

    /// The talk ended before the recognizer was done.
    pub fn rest_now(&self) -> Option<Text> {
        self.rest(Some(&self.last), self.last_raw)
    }

    /// Tapped to end: what shows, the recognizer not waited for, ended with a stop where it has none.
    pub fn rest_shown(&self) -> Option<Text> {
        let rest = self.rest_now()?;
        if self.spaces {
            return Some(rest);
        }
        let end = trim_end_by(trim_end(&rest), |c| among(c, PAUSE_ENDS));
        let &tail = end.last()?;
        if among(tail, ENDED) {
            return Some(rest);
        }
        let english = tail < 0x80 && letter_or_digit(tail) && !self.last.iter().any(|&c| is_ideographic(u32::from(c)));
        let mut out = end.to_vec();
        out.extend(u16s(if english { "." } else { "。" }));
        Some(out)
    }
}

// two English words left and heard after it keep their space, which the clean-up of a text's start drops
fn cleaned(text: &[u16], before: &[u16]) -> Option<Text> {
    let out = text::clean(text)?;
    let ascii = |c: Option<&u16>| c.is_some_and(|&c| c < 0x80 && !is_ws(c));
    let apart = text.first().is_some_and(|&c| is_ws(c)) && ascii(before.last()) && ascii(out.first());
    Some(if apart { [&[0x20][..], &out].concat() } else { out })
}

// how much of [raw] was said for the number [typed] starts with, and its length there: the longest run some kind writes so
fn number_written(raw: &[u16], typed: &[u16]) -> Option<(usize, usize)> {
    let digits = typed.iter().take_while(|&&c| ascii_digit(c) || among(c, IN_NUMBERS)).count();
    // a sentence's mark after it, not the number's
    let digits = trim_end_by(&typed[..digits], |c| among(c, ".:")).len();
    let wrote = digits + typed[digits..].iter().take_while(|&&c| among(c, UNITS)).count();
    let most = raw.iter().take_while(|&&c| among(c, SAID_DIGITS) || among(c, SAID_IN_NUMBERS)).count();
    (1..=most)
        .rev()
        .find(|&said| KINDS.iter().any(|&kind| numbers::written(&raw[..said], kind) == typed[..wrote]))
        .map(|said| (said, wrote))
}

fn said_digit_at(raw: &[u16], at: usize) -> bool {
    raw.get(at).is_some_and(|&c| among(c, SAID_DIGITS))
}

fn in_said_number(raw: &[u16], at: usize, unit_written: bool) -> bool {
    let c = raw[at];
    among(c, SAID_DIGITS)
        || (c == u16s("点")[0] && said_digit_at(raw, at + 1))
        || (among(c, UNITS) && (!unit_written || said_digit_at(raw, at + 1)))
}

// the number said at from: 百分之 before, 点 between digits, a clock's 分 after, 万/亿 but a final one when unit_written
fn after_said_number(raw: &[u16], from: usize, clock: bool, unit_written: bool) -> usize {
    let percent = u16s(PERCENT);
    let mut i = if starts_with_at(raw, &percent, from) { from + percent.len() } else { from };
    while i < raw.len() && in_said_number(raw, i, unit_written) {
        i += 1;
    }
    if clock && raw.get(i) == Some(&u16s("分")[0]) {
        i += 1;
    }
    i
}

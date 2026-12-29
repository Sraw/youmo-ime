// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What one talk shows and types as recognition streams (`VoiceLive`): the closed segments, then the one being said,
//! joined, polished, then cleaned. Rules come after the tagger, which was trained on the recognizer's text.

use crate::jtext::{
    Text, among, is_ws, letter_or_digit, region_matches, starts_with, take, trim, trim_end, trim_end_by, trim_start_by,
};
use crate::marks::{self, restored};
use crate::polish::{Tagger, VoicePolishStream};
use crate::said;
use crate::text;

const MARKS: &str = marks::JOINING;
const ASCII_ENDS: &str = ",.?!;:";
pub const ENDS: &str = marks::LIVE_ENDS;

/// Where the talk was when a [Heard] was made; a restart leaves out that much, not what came after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub said: Text,
    pub hearing: Text,
    pub hearing_raw: Text,
    pub closed: usize,
}

/// [whole]: the text before clean; [settled]: how many of its units stay whatever is said next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub whole: Text,
    pub settled: usize,
    /// The polish failed and [whole] is the raw text.
    pub fallback: bool,
    pub utterance: i32,
    pub up_to: Option<Mark>,
    pub text: Text,
}

impl Heard {
    pub fn new(whole: Text, settled: usize, fallback: bool, utterance: i32, up_to: Option<Mark>) -> Self {
        let text = text::clean(&whole).unwrap_or_default();
        Heard { whole, settled, fallback, utterance, up_to, text }
    }
}

/// The polish's model is the caller's [Tagger]: none from it, the call answers none, and the live text is to be put
/// back as it was before the call (it is [Clone]) and the call made again once the labels came.
#[derive(Clone, Debug)]
pub struct VoiceLive {
    pub polish: Option<VoicePolishStream>,
    said: Text,
    hearing: Text,
    // the last closed ended where FunTalk holds the rest for a seam: what follows is said anew
    held_after: bool,
    hearing_raw: Text,
    closed_count: usize,
    // where each closed segment ended in said, for the polish to tell a sentence said again from a stutter
    ends: Vec<i32>,
    closed_kept: Vec<bool>,
    // each as heard: what went is looked for in it, not in what the numbers' rules made of it
    closed_raw: Vec<Text>,
    // what of the segment being said went with the last utterance: left out as it goes on
    gone: Text,
    // the last closed ended before what showed did: what went may reach past it
    closed_in_part: bool,
    // what was cut between what went and what is heard after it, and whether that goes on in the same segment
    seam: Text,
    goes_on: bool,
    /// Tells a [Heard] from before a restart apart.
    pub utterance: i32,
}

fn is_mark(c: u16) -> bool {
    among(c, MARKS)
}

fn is_mark_or_ws(c: u16) -> bool {
    is_mark(c) || is_ws(c)
}

fn is_ascii_word(c: u16) -> bool {
    c < 0x80 && letter_or_digit(c)
}

impl VoiceLive {
    pub fn new(polish: Option<VoicePolishStream>) -> Self {
        VoiceLive {
            polish,
            said: Text::new(),
            hearing: Text::new(),
            held_after: false,
            hearing_raw: Text::new(),
            closed_count: 0,
            ends: Vec::new(),
            closed_kept: Vec::new(),
            closed_raw: Vec::new(),
            gone: Text::new(),
            closed_in_part: false,
            seam: Text::new(),
            goes_on: false,
            utterance: 0,
        }
    }

    pub fn mark(&self) -> Mark {
        Mark {
            said: self.said.clone(),
            hearing: self.hearing.clone(),
            hearing_raw: self.hearing_raw.clone(),
            closed: self.closed_count,
        }
    }

    /// What was said up to [up_to] was taken: what follows is a new utterance, nothing joined to it nor typed again.
    pub fn restart(&mut self, to: i32, up_to: Option<&Mark>) {
        if to <= self.utterance {
            return;
        }
        self.utterance = to;
        (self.seam, self.goes_on) = (Text::new(), false);
        let Some(up_to) = up_to else { return };
        // a later segment may have taken the mark that ended them (join)
        let base = trim_end_by(&up_to.said, is_mark);
        let mut rest: Text = if starts_with(&self.said, base) { self.said[base.len()..].to_vec() } else { Text::new() };
        if self.closed_count > up_to.closed {
            // the segment being said then has closed since: what follows it, if it went into said at all
            if self.closed_kept[up_to.closed] && !up_to.hearing.is_empty() {
                let since = up_to.closed..;
                let kept = self.closed_raw[since.clone()].iter().zip(&self.closed_kept[since]).filter(|(_, k)| **k);
                let heard = kept.fold(Text::new(), |all, (one, _)| segments(&all, one));
                rest = went_on(&up_to.hearing_raw, &after(&up_to.hearing_raw, &heard), false);
            }
            if self.closed_in_part && trim_start_by(&rest, is_mark_or_ws).is_empty() {
                self.gone = past(&up_to.hearing_raw, &self.closed_raw[up_to.closed..].concat());
                self.hearing = self.rewritten(&self.hearing_raw.clone(), true);
            }
        } else {
            self.gone = up_to.hearing_raw.clone();
            self.hearing = self.rewritten(&self.hearing_raw.clone(), true);
        }
        let was = self.said.len() as i32;
        self.said = trim_start_by(&rest, is_mark_or_ws).to_vec();
        if !self.said.is_empty() {
            self.cut_at(&rest, !up_to.hearing.is_empty());
        }
        let shift = was - self.said.len() as i32;
        // what is left is said's end: the closed segments in it keep their ends
        self.ends = self.ends.iter().map(|e| e - shift).filter(|&e| e > 0).collect();
        self.held_after = false;
    }

    /// What of [raw] did not go, its numbers as the rules write them.
    fn rewritten(&mut self, raw: &[u16], more: bool) -> Text {
        let text = self.fresh(raw);
        if text.len() < raw.len() {
            went_on(&self.gone, &text, more)
        } else {
            said::segment_in_chinese(&self.said, &text, more)
        }
    }

    fn fresh(&mut self, text: &[u16]) -> Text {
        if self.gone.is_empty() {
            return text.to_vec();
        }
        let rest = after(&self.gone, text);
        // nothing like it: all of it another's words
        self.cut_at(&rest, rest.len() < text.len());
        trim_start_by(&rest, is_mark_or_ws).to_vec()
    }

    fn cut_at(&mut self, rest: &[u16], goes_on: bool) {
        let text = trim_start_by(rest, is_mark_or_ws);
        self.seam = rest[..rest.len() - text.len()].to_vec();
        self.goes_on = goes_on && !text.is_empty();
    }

    /// [text], heard since the last restart, behind [left], what stayed in the field: with the mark or the space said
    /// between them, the mark not beside one [left] ends in.
    pub fn behind(&self, left: &[u16], text: &[u16]) -> Text {
        if left.is_empty() || text.is_empty() {
            return join(left, text);
        }
        let seam = if is_mark(left[left.len() - 1]) { trim_start_by(&self.seam, is_mark) } else { &self.seam[..] };
        let before = [left, seam].concat();
        if self.goes_on { [&before[..], text].concat() } else { join(&before, text) }
    }

    /// As typed with no polish: the seam, which only the polish reads, as Fun-ASR's 。 again.
    pub fn raw(&self) -> Text {
        restored(&self.marked())
    }

    fn marked(&self) -> Text {
        segments(&self.said, &self.hearing)
    }

    pub fn heard(&mut self, raw: &[u16], tagger: &mut dyn Tagger) -> Option<Heard> {
        self.hearing_raw = trim(raw).to_vec();
        self.hearing = self.rewritten(trim(raw), true);
        self.shown(tagger)
    }

    /// A segment of a sound only (「嗯。」) is left out. [held]: FunTalk holds what follows, so the end mark stays.
    pub fn closed(&mut self, raw: &[u16], held: bool, tagger: &mut dyn Tagger) -> Option<Heard> {
        self.close(raw, held, false, tagger)
    }

    /// [closed] where some of what shows is unclosed yet (the enhanced voice's held end, its next blocks).
    pub fn closed_in_part(&mut self, raw: &[u16], held: bool, tagger: &mut dyn Tagger) -> Option<Heard> {
        self.close(raw, held, true, tagger)
    }

    fn close(&mut self, raw: &[u16], held: bool, more: bool, tagger: &mut dyn Tagger) -> Option<Heard> {
        self.hearing.clear();
        self.hearing_raw.clear();
        let text = self.rewritten(trim(raw), more);
        self.closed_raw.push(trim(raw).to_vec());
        // all of it went with the last utterance, and what went reaches past it
        self.gone = if more && text.is_empty() { past(&self.gone, trim(raw)) } else { Text::new() };
        self.closed_in_part = more;
        self.closed_count += 1;
        let kept = text::clean(&text).is_some();
        self.closed_kept.push(kept);
        if kept {
            // 下午3点, 45: the hour as it was heard
            let before = self.closed_raw.iter().nth_back(1).map_or(&[][..], |raw| raw);
            if let Some(said) = said::digits_go_on(&self.said, before, &text) {
                self.said = said;
                self.ends.last_mut().into_iter().for_each(|e| *e = self.said.len() as i32);
            }
            self.said = segments(&self.said, &text);
            self.ends.push(self.said.len() as i32);
        }
        // a held tail closed as a noise: the end before it is the said end again, not followed by more
        self.held_after = kept && held;
        self.shown(tagger)
    }

    /// Before clean.
    pub fn finished(&mut self, tagger: &mut dyn Tagger) -> Option<Text> {
        let marked = self.marked();
        match self.polish.as_mut() {
            Some(p) => p.finish(&marked, &self.ends, tagger),
            None => Some(restored(&marked)),
        }
    }

    /// The outer none: the tagger's labels are not here yet; the inner: nothing worth typing.
    pub fn finish(&mut self, tagger: &mut dyn Tagger) -> Option<Option<Text>> {
        Some(text::clean(&self.finished(tagger)?))
    }

    fn shown(&mut self, tagger: &mut dyn Tagger) -> Option<Heard> {
        let text = self.marked();
        // the closed segments but their end marks (the next may bring its own); the one being said may change anywhere
        let stable = trim_end_by(&self.said, is_mark_or_ws).to_vec();
        let whole = match self.polish.as_mut() {
            Some(p) => {
                let (polished, rest) = p.update(&text, &self.ends, tagger)?;
                [polished, rest].concat()
            }
            None => restored(&text),
        };
        // after a held end the mark is followed by what is said next, settled once a character of it is
        let next = take(trim_start_by(&self.hearing, is_ws), 1).to_vec();
        let next = if self.held_after && !next.is_empty() && !is_mark(next[0]) { Some(next) } else { None };
        let up_to = match next {
            None => stable,
            Some(n) => [trim_end(&self.said), &n[..]].concat(),
        };
        let fixed = match self.polish.as_ref() {
            Some(p) => p.frozen_prefix(&up_to),
            None => restored(&up_to),
        };
        let settled = settled(&whole, &fixed);
        Some(Heard::new(whole, settled, false, self.utterance, Some(self.mark())))
    }
}

/// Up to its last mark with a non-mark character after it; 0 if none.
pub fn settled_end(fixed: &[u16]) -> usize {
    for i in (1..fixed.len()).rev() {
        let c = fixed[i];
        if is_mark_or_ws(c) {
            continue;
        }
        if among(fixed[i - 1], ENDS) {
            return i;
        }
    }
    0
}

/// 0 if [whole] does not start with that much of [fixed]: nothing typed beats the wrong thing.
pub fn settled(whole: &[u16], fixed: &[u16]) -> usize {
    let end = settled_end(fixed);
    if region_matches(whole, 0, fixed, end) { end } else { 0 }
}

/// A mark at a pause is the tagger's; two English words or numbers keep a space (「2026」「11」).
pub fn join(before: &[u16], after: &[u16]) -> Text {
    if before.is_empty() {
        return after.to_vec();
    }
    if after.is_empty() {
        return before.to_vec();
    }
    let last = before[before.len() - 1];
    let first = after[0];
    // the next segment may start with the mark that ends this one (，， and ，。 otherwise)
    if is_mark(first) {
        return [trim_end_by(before, is_mark), after].concat();
    }
    // an English sentence's mark: 「OK.」 and 「Thanks」 not 「OK.Thanks」, which reads as one word
    let word_before_mark = before.len() >= 2 && is_ascii_word(before[before.len() - 2]);
    let space = [0x20u16];
    if among(last, ASCII_ENDS) && word_before_mark && is_ascii_word(first) {
        return [before, &space[..], after].concat();
    }
    if is_mark(last) {
        return [before, after].concat();
    }
    if is_ascii_word(last) && is_ascii_word(first) {
        return [before, &space[..], after].concat();
    }
    [before, after].concat()
}

/// [join]ed, two numbers kept two where they are surely two: 我排第十, then 三天后到, is no 第十三天.
fn segments(before: &[u16], after: &[u16]) -> Text {
    let mark: &[u16] = if said::two_numbers(before, after) { &[0xFF0C] } else { &[] };
    join(&[before, mark].concat(), after)
}

// [text], the rest of a segment whose start [gone] went: digits right after its own are of one number
fn went_on(gone: &[u16], text: &[u16], more: bool) -> Text {
    said::segment_in_chinese(&gone[gone.len().saturating_sub(1)..], text, more)
}

// what of [gone] was said after [text], which went with it
fn past(gone: &[u16], text: &[u16]) -> Text {
    trim_start_by(&gone[start_like(gone, text).unwrap_or(0)..], is_mark_or_ws).to_vec()
}

// how long the start of [gone] is that [text] says another way, its end mark aside; none like it.
fn start_like(gone: &[u16], text: &[u16]) -> Option<usize> {
    let text = trim_end_by(text, is_mark_or_ws);
    if text.is_empty() {
        return Some(0);
    }
    let (end, off) = closest(text, gone, true);
    (off * 2 <= text.len() as i32).then_some(end)
}

// [text] after the start closest to [prefix] by edit distance, its marks kept; nothing like [prefix]: all kept
fn after(prefix: &[u16], text: &[u16]) -> Text {
    if prefix.is_empty() {
        return text.to_vec();
    }
    // the recognizer took back some of what was sent and has nothing new: nothing to type
    if starts_with(prefix, text) {
        return Text::new();
    }
    let (end, off) = closest(prefix, text, false);
    if off * 2 <= prefix.len() as i32 {
        return text[end..].to_vec();
    }
    // shorter than what was sent, and like its start: some of it written another way
    let went = text.len() < prefix.len() && start_like(prefix, text).is_some();
    if went { Text::new() } else { text.to_vec() }
}

// where the start of [text] closest to [prefix] ends, and how far off it is; [through]: of two as close the longer even
// if it ends on a changed character
fn closest(prefix: &[u16], text: &[u16], through: bool) -> (usize, i32) {
    let n = text.len();
    // last: the row before prefix's last character, to tell an end on a changed character
    let mut last: Vec<i32> = (0..=n as i32).collect();
    let mut row = vec![0i32; n + 1];
    for i in 1..=prefix.len() {
        row[0] = i as i32;
        for j in 1..=n {
            let change = last[j - 1] + i32::from(prefix[i - 1] != text[j - 1]);
            row[j] = change.min(last[j] + 1).min(row[j - 1] + 1);
        }
        if i < prefix.len() {
            std::mem::swap(&mut last, &mut row);
        }
    }
    let p_last = prefix[prefix.len() - 1];
    let mut end = 0;
    for j in 1..=n {
        let changed = !through && p_last != text[j - 1] && row[j] == last[j - 1] + 1;
        if row[j] < row[end] || (row[j] == row[end] && !changed) {
            end = j;
        }
    }
    (end, row[end])
}

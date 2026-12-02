// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::unicode::{is_ideographic, is_letter_or_digit};
use super::{Mainland, Strokes};
use std::collections::HashSet;

/// The candidates of the input method 笔画筛选 filters, as its session lists them now.
pub trait CandidateSource {
    /// `Session.candidates(from, count)`'s texts: fewer at the end of the list.
    fn candidates(&mut self, from: usize, count: usize) -> Vec<Vec<u16>>;
}

/// 笔画筛选, `StrokeFilter` of `engine/stroke/StrokeFilter.kt`: each stroke drawn keeps the candidates whose
/// first character starts so (the mainland order where [mainland] knows it, else [`Strokes::starts_with`]), in
/// the source's order; an emoji or mark goes as the candidate before it went. The first [look_ahead] are looked
/// through, asked a chunk at a time. The first kept stays first and the first [singles] lone characters come
/// right after it. This is the filter's list; [`StrokeFilterSession`](super::StrokeFilterSession) is the session around it.
pub struct StrokeFilter<'s, 'a> {
    strokes: &'s Strokes<'a>,
    mainland: &'s dyn Mainland,
    look_ahead: usize,
    singles: usize,
    drawn: Vec<u16>,
    // each kept: its place in the source's list, and its text
    kept: Vec<(usize, Vec<u16>)>,
    scanned: usize,
    done: bool,
    last_kept: bool,
    // the order shown, as indices into [kept]: the first and its marks, the lone characters moved up, then the rest
    order: Vec<usize>,
    moved: HashSet<usize>,
    rest_from: usize,
}

/// `LOOK_AHEAD`.
pub const LOOK_AHEAD: usize = 2000;
/// `SINGLES`: how many lone characters come right after the first kept, unless set otherwise.
pub const SINGLES: usize = 2;
const CHUNK: usize = 32;

impl<'s, 'a> StrokeFilter<'s, 'a> {
    pub fn new(strokes: &'s Strokes<'a>, mainland: &'s dyn Mainland, look_ahead: usize, singles: usize) -> Self {
        StrokeFilter {
            strokes,
            mainland,
            look_ahead,
            singles,
            drawn: Vec::new(),
            kept: Vec::new(),
            scanned: 0,
            done: false,
            last_kept: false,
            order: Vec::new(),
            moved: HashSet::new(),
            rest_from: 0,
        }
    }

    pub fn filtering(&self) -> bool {
        !self.drawn.is_empty()
    }

    /// A stroke drawn ([`Strokes::KEYS`]; any other does nothing): the list is made anew.
    pub fn stroke(&mut self, c: u16) {
        if Strokes::KEYS.contains(&c) {
            self.drawn.push(c);
            self.clear_kept();
        }
    }

    /// Backspace: the last stroke taken back.
    pub fn erase(&mut self) {
        self.drawn.pop();
        self.clear_kept();
    }

    /// The strokes dropped (`end`).
    pub fn end(&mut self) {
        self.drawn.clear();
        self.clear_kept();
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
        self.scanned = 0;
        self.done = false;
        self.last_kept = false;
        self.order.clear();
        self.moved.clear();
        self.rest_from = 0;
    }

    /// `keptAt`: the [i]th shown, and its place in the source's list.
    pub fn kept_at(&mut self, source: &mut dyn CandidateSource, i: usize) -> Option<(usize, &[u16])> {
        let k = if self.singles == 0 {
            self.in_order(source, i)?;
            i
        } else {
            while self.order.len() <= i && self.extend(source) {}
            *self.order.get(i)?
        };
        let (at, text) = &self.kept[k];
        Some((*at, text))
    }

    /// How many are kept, once the look-ahead is gone through; None before (`total`).
    pub fn total(&self) -> Option<usize> {
        self.done.then_some(self.kept.len())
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

    // the [i]th kept in the source's order, looking further through the source as needed
    fn in_order(&mut self, source: &mut dyn CandidateSource, i: usize) -> Option<&[u16]> {
        while self.kept.len() <= i && !self.done {
            let asked = CHUNK.min(self.look_ahead.saturating_sub(self.scanned));
            let chunk = if asked == 0 { Vec::new() } else { source.candidates(self.scanned, asked) };
            let got = chunk.len();
            for text in chunk {
                let keep = self.keeps(&text);
                if keep {
                    self.kept.push((self.scanned, text));
                }
                self.last_kept = keep;
                self.scanned += 1;
            }
            if got < asked || asked == 0 {
                self.done = true;
            }
        }
        self.kept.get(i).map(|k| k.1.as_slice())
    }

    fn keeps(&self, text: &[u16]) -> bool {
        if text.is_empty() {
            return false;
        }
        // an emoji, a mark: it follows the word it is offered after
        if mark(text) {
            return self.last_kept;
        }
        let first = code_point_at(text, 0);
        // the mainland's order alone where known: rime-stroke's others are mostly Taiwan's
        if let Some(fits) = self.mainland.order_starts_with(first, &self.drawn) {
            return fits;
        }
        first <= 0xFFFF && self.strokes.starts_with(first as u16, &self.drawn)
    }
}

// a mark or an emoji: no letter, digit or ideograph (〇 is no letter to Java, but an ideograph)
fn mark(text: &[u16]) -> bool {
    let first = code_point_at(text, 0);
    !is_letter_or_digit(first) && !is_ideographic(first)
}

// one character, an ideograph
fn alone(text: &[u16]) -> bool {
    if text.is_empty() {
        return false;
    }
    let first = code_point_at(text, 0);
    (if first >= 0x10000 { 2 } else { 1 }) == text.len() && is_ideographic(first)
}

/// `String.codePointAt`: a surrogate pair as one code point, a lone surrogate as itself.
fn code_point_at(text: &[u16], at: usize) -> i32 {
    let c = text[at];
    if (0xD800..0xDC00).contains(&c) && at + 1 < text.len() && (0xDC00..0xE000).contains(&text[at + 1]) {
        return 0x10000 + ((c as i32 - 0xD800) << 10) + (text[at + 1] as i32 - 0xDC00);
    }
    c as i32
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::model::{Scorer, SentenceModel};
use crate::text::Text;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::{Rc, Weak};

/// `SentencePicker`.
pub trait SentencePicker {
    /// Index in `readings` to put first, 0 to keep the order; `scores` are the decoder's log10, `context` the text
    /// before.
    fn pick(&mut self, context: &[u16], readings: &[Text], scores: &[f32]) -> usize;

    /// Reads `context` before the first key; the picks are the same either way.
    fn prewarm(&mut self, _context: &[u16]) {}
}

/// The model's log-probability weight against the decoder's, both in nats.
pub const WEIGHT: f32 = 0.4;
/// How many of the decoder's best readings are compared.
pub const LIMIT: usize = 5;
// ln 10 rounded to float, as bits so no libm takes part in a score
const LN_10: f32 = f32::from_bits(0x4013_5d8e);

/// `Reranker.kt`: reorders the decoder's best readings by adding a [`SentenceModel`]'s score (with the text before)
/// to the decoder's. Every reading is scored to the end, so a pick depends on (context, readings, scores) alone.
/// The Kotlin one's read ahead on an executor is the owner's call here between keys: [`Reading::read_ahead`].
pub struct Reranker<'m, 'a> {
    reading: Rc<RefCell<Reading<'m, 'a>>>,
    weight: f32,
    limit: usize,
}

/// A reranker's scorer and what its [`SentencePicker::prewarm`] left to read ahead, which the owner reads between
/// keys, a step at a time ([`Reading::read_ahead`]).
pub struct Reading<'m, 'a> {
    scorer: Scorer<'m, 'a>,
    // read ahead, not at the prewarm: the context asked, then the one whose next chain is still to read
    ahead: bool,
    asked: Option<Text>,
    next: Option<Text>,
}

impl Reading<'_, '_> {
    /// `readAhead`: the context the last prewarm asked for, then the chain its tail moves to next, till [stop] says
    /// so between steps; whether some is left. Changes the time, never a score.
    pub fn read_ahead(&mut self, stop: &mut dyn FnMut() -> bool) -> bool {
        if let Some(c) = self.asked.take() {
            self.scorer.prewarm(&c);
            self.next = Some(c);
            if stop() {
                return true;
            }
        }
        let Some(c) = self.next.clone() else { return false };
        let mut stopped = false;
        self.scorer.read_next(&c, || {
            stopped = stop();
            stopped
        });
        if !stopped {
            self.next = None;
        }
        stopped
    }

    /// `stopReading`: nothing left to read ahead; the next pick reads what it needs.
    pub fn stop_reading(&mut self) {
        self.asked = None;
        self.next = None;
    }
}

impl<'m, 'a> Reranker<'m, 'a> {
    pub fn new(model: &'m SentenceModel<'a>, weight: f32, limit: usize) -> Self {
        Self::reading(model, weight, limit, false)
    }

    /// `Reranker(ahead = …)`: a prewarm reads nothing then, leaving it to the owner's [`Reading::read_ahead`] through
    /// the handle, which does not keep the reranker.
    pub fn ahead(model: &'m SentenceModel<'a>, weight: f32, limit: usize) -> (Self, Weak<RefCell<Reading<'m, 'a>>>) {
        let r = Self::reading(model, weight, limit, true);
        let handle = Rc::downgrade(&r.reading);
        (r, handle)
    }

    fn reading(model: &'m SentenceModel<'a>, weight: f32, limit: usize, ahead: bool) -> Self {
        let reading = Reading { scorer: model.scorer(ahead), ahead, asked: None, next: None };
        Reranker { reading: Rc::new(RefCell::new(reading)), weight, limit }
    }

    /// `combined`: the first `limit` readings' combined scores, decoder's and model's, in nats.
    pub fn combined(&mut self, context: &[u16], readings: &[Text], scores: &[f32]) -> Vec<f32> {
        let compared = &readings[..readings.len().min(self.limit)];
        let model = {
            let mut r = self.reading.borrow_mut();
            r.asked = None;
            r.scorer.score(context, compared, true)
        };
        (0..compared.len()).map(|i| scores[i] * LN_10 + self.weight * model[i]).collect()
    }

    /// `first`: the first of the highest.
    pub fn first(combined: &[f32]) -> usize {
        let mut best = 0;
        let mut best_score = f32::NEG_INFINITY;
        for (i, &c) in combined.iter().enumerate() {
            if c > best_score {
                best = i;
                best_score = c;
            }
        }
        best
    }
}

impl SentencePicker for Reranker<'_, '_> {
    fn pick(&mut self, context: &[u16], readings: &[Text], scores: &[f32]) -> usize {
        if readings.len() < 2 { 0 } else { Self::first(&self.combined(context, readings, scores)) }
    }

    fn prewarm(&mut self, context: &[u16]) {
        let mut r = self.reading.borrow_mut();
        if r.ahead {
            r.asked = Some(context.to_vec());
        } else {
            r.scorer.prewarm(context);
        }
    }
}

/// `LargeHandle`: a large model's picker, read when first needed.
pub trait LargeHandle {
    /// The picker, read now if not yet; none if it cannot be read.
    fn get(&mut self) -> Option<&mut dyn SentencePicker>;

    /// The picker if already read, without reading.
    fn loaded(&mut self) -> Option<&mut dyn SentencePicker>;
}

/// A picker at hand, or none that can be read.
impl<P: SentencePicker> LargeHandle for Option<P> {
    fn get(&mut self) -> Option<&mut dyn SentencePicker> {
        self.as_mut().map(|p| p as &mut dyn SentencePicker)
    }

    fn loaded(&mut self) -> Option<&mut dyn SentencePicker> {
        self.get()
    }
}

/// Java's `Float.compare`: -0 below +0, NaN above everything and equal to itself.
fn java_compare(a: f32, b: f32) -> Ordering {
    if a < b {
        return Ordering::Less;
    }
    if a > b {
        return Ordering::Greater;
    }
    let bits = |x: f32| if x.is_nan() { 0x7fc0_0000 } else { x.to_bits() as i32 };
    bits(a).cmp(&bits(b))
}

/// `GatedPicker`: `small`'s pick, unless its margin between its first two is under `margin` (and, if `disagreeing`,
/// its first is not the decoder's); then the `large` model decides among `small`'s first `sub`, kept in the
/// decoder's order. Where `large` gives none, `small`'s pick stands.
pub struct GatedPicker<'m, 'a, L: LargeHandle> {
    small: Reranker<'m, 'a>,
    large: L,
    margin: f32,
    sub: usize,
    disagreeing: bool,
    escalated: u64,
}

/// Full pinyin and 双拼 (grouped too): under this margin in nats, [`LIMIT`]'s first [`SUB`] go to the large model.
pub const MARGIN: f32 = f32::from_bits(0x3f98_fb50);
pub const SUB: usize = 2;
/// The nine keys, 14/18 keys and 注音, where the large model helps only against the decoder's first.
pub const NINE_MARGIN: f32 = f32::from_bits(0x3dc5_4800);
pub const NINE_SUB: usize = 5;

impl<'m, 'a, L: LargeHandle> GatedPicker<'m, 'a, L> {
    pub fn new(small: Reranker<'m, 'a>, large: L, margin: f32, sub: usize, disagreeing: bool) -> Self {
        assert!(sub >= 1 && !margin.is_nan(), "sub {sub}, margin {margin}");
        GatedPicker { small, large, margin, sub, disagreeing, escalated: 0 }
    }

    /// `of`: the gate of a pinyin session at 高档; `nine_keys` for one on the grouped keys.
    pub fn of(small: Reranker<'m, 'a>, large: L, nine_keys: bool) -> Self {
        if nine_keys {
            Self::new(small, large, NINE_MARGIN, NINE_SUB, true)
        } else {
            Self::new(small, large, MARGIN, SUB, false)
        }
    }

    /// `escalations`: keys `large` decided.
    pub fn escalations(&self) -> u64 {
        self.escalated
    }
}

impl<L: LargeHandle> SentencePicker for GatedPicker<'_, '_, L> {
    fn pick(&mut self, context: &[u16], readings: &[Text], scores: &[f32]) -> usize {
        if readings.len() < 2 {
            return 0;
        }
        let c = self.small.combined(context, readings, scores);
        let top = Reranker::first(&c);
        let mut second = f32::NEG_INFINITY;
        for (i, &v) in c.iter().enumerate() {
            if i != top && v > second {
                second = v;
            }
        }
        if c[top] - second >= self.margin || self.disagreeing && top == 0 {
            return top;
        }
        let Some(picker) = self.large.get() else { return top };
        self.escalated += 1;
        let mut compared: Vec<usize> = (0..c.len()).collect();
        compared.sort_by(|&a, &b| java_compare(c[b], c[a]).then(a.cmp(&b)));
        compared.truncate(self.sub);
        compared.sort_unstable();
        let readings: Vec<Text> = compared.iter().map(|&i| readings[i].clone()).collect();
        let scores: Vec<f32> = compared.iter().map(|&i| scores[i]).collect();
        compared[picker.pick(context, &readings, &scores)]
    }

    fn prewarm(&mut self, context: &[u16]) {
        self.small.prewarm(context);
        // a model not yet read is not read for this: prewarming saves time only
        if let Some(large) = self.large.loaded() {
            large.prewarm(context);
        }
    }
}

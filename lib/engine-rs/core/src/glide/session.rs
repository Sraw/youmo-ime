// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::learn::Commit;
use crate::reading::WordReading;
use crate::session::{
    Action, BlockScope, Choice, Context, GlidePath, GlideReading, HandedBack, Offer, Offers, Session, Snapshot, Why,
};
use crate::text::{Text, code_point_count, offset_back_by_code_points, take_last};

/// `GlideSession.READINGS`.
pub const READINGS: usize = 3;
/// `GlideSession.NINE_KEYS_READINGS`: nine keys read far more per path (3-4 letters a key); 你好 ranks about sixth.
pub const NINE_KEYS_READINGS: usize = 7;
const SEARCHED: i32 = 50;
const MAX_BACKSPACES: i32 = 64;

/// A glide's readings ([GlidePath], how many): `GlideSession`'s `read`.
pub type Read<'d> = Box<dyn FnMut(&GlidePath, usize) -> Vec<GlideReading> + 'd>;

/// A word the session held back, committed anyway (`heldBack`): told the inner session itself, whose first candidate
/// is Kotlin's `first`, read only if needed.
pub type HeldBack<'d, S> = Box<dyn FnMut(&mut S, &GlideReading) + 'd>;

/// `blockOther`: where another reading's word can be blocked, None where it cannot; with `true`, blocks it.
pub type BlockOther<'d> = Box<dyn FnMut(&GlideReading, bool) -> Option<BlockScope> + 'd>;

/// `blocked`: words never typed by a glide (生僻字屏蔽).
pub type Withheld<'d> = Box<dyn Fn(&[u16]) -> bool + 'd>;

/// Glide on a Chinese input method's [session] (`GlideSession`): types the likeliest reading, or takes it back if it
/// shows no candidates (a table's 空码). A glide starting the input also offers the other readings' words after the
/// first candidate; picking one types and picks its reading so it is learned like any pick. They appear on the first
/// page only.
pub struct GlideSession<'d, S: Session> {
    pub session: S,
    between: Action,
    blocked: Withheld<'d>,
    typed: Box<dyn Fn(u16) -> Action + 'd>,
    readings: usize,
    held_back: HeldBack<'d, S>,
    block_other: Option<BlockOther<'d>>,
    read: Read<'d>,
    others: Vec<GlideReading>,
    // the input the glide typed: once it changes the others no longer apply
    glided: Text,
    last: Option<Last>,
    written: Text,
}

/// `Action.Key(c, glided = true)`, the default `typed`.
pub fn glided_key(c: u16) -> Action {
    Action::Key { char: c, glided: true, at: f32::NAN, touch: None, caps_lock: false }
}

// what later actions read of the last snapshot settled; the whole one only while others are offered, which
// unchanged() answers with: a copy of every key's snapshot cost more than the rest of the wrapper
struct Last {
    typing: bool,
    // the cursor moved back into the input
    moved: bool,
    candidates: bool,
    first: i32,
    whole: Option<Snapshot>,
}

fn typing(s: &Snapshot) -> bool {
    !s.preedit.is_empty() && !s.predicting
}

fn with_index(action: &Action, index: i32) -> Action {
    match action {
        Action::Pick(_) => Action::Pick(index),
        Action::Select(_) => Action::Select(index),
        Action::Forget(_) => Action::Forget(index),
        Action::Pin(_) => Action::Pin(index),
        Action::Unpin(_) => Action::Unpin(index),
        Action::Demote { on, .. } => Action::Demote { index, on: *on },
        Action::Block(_) => Action::Block(index),
        other => other.clone(),
    }
}

impl<'d, S: Session> GlideSession<'d, S> {
    /// The Kotlin constructor's defaults: nothing blocked, keys typed as glided keys, [READINGS], nothing told of a
    /// held word, no other reading blocked.
    pub fn new(session: S, between: Action, read: Read<'d>) -> Self {
        GlideSession {
            session,
            between,
            blocked: Box::new(|_| false),
            typed: Box::new(glided_key),
            readings: READINGS,
            held_back: Box::new(|_, _| {}),
            block_other: None,
            read,
            others: Vec::new(),
            glided: Text::new(),
            last: None,
            written: Text::new(),
        }
    }

    pub fn blocked(mut self, blocked: Withheld<'d>) -> Self {
        self.blocked = blocked;
        self
    }

    pub fn typed(mut self, typed: Box<dyn Fn(u16) -> Action + 'd>) -> Self {
        self.typed = typed;
        self
    }

    pub fn readings(mut self, readings: usize) -> Self {
        self.readings = readings;
        self
    }

    pub fn held_back(mut self, held_back: HeldBack<'d, S>) -> Self {
        self.held_back = held_back;
        self
    }

    pub fn block_other(mut self, block_other: BlockOther<'d>) -> Self {
        self.block_other = Some(block_other);
        self
    }

    /// `read(g)`: reads [g] before the key is sent, so a path the decoders fail on loses the glide alone.
    pub fn read_glide(&mut self, g: GlidePath) -> Action {
        let readings = (self.read)(&g, self.readings);
        Action::Glide { glide: Some(g), readings: Some(readings) }
    }

    fn composing(&self) -> bool {
        self.last.as_ref().is_some_and(|l| l.typing)
    }

    fn wrote(&mut self, action: &Action, s: &Snapshot) {
        let mut before = match action {
            Action::Reset => Text::new(),
            Action::Context(c) => c.before.clone(),
            // in code points, as Snapshot.deleteBefore (an emoji past the BMP)
            _ => {
                let w = &self.written;
                let n = (s.delete_before.max(0) as usize).min(code_point_count(w));
                w[..offset_back_by_code_points(w, w.len(), n)].to_vec()
            }
        };
        before.extend_from_slice(&s.commit);
        self.written = take_last(&before, Context::HOST_CHARS);
    }

    fn other(&self, index: i32) -> Option<usize> {
        (index >= 1 && (index as usize) <= self.others.len()).then(|| index as usize - 1)
    }

    fn inner(&self, index: i32) -> i32 {
        let k = self.others.len() as i32;
        if index > k { index - k } else { index }
    }

    fn picked(&mut self, action: &Action, index: i32) -> Snapshot {
        match self.other(index) {
            Some(at) => self.pick_other(at),
            None => self.session.apply(&with_index(action, self.inner(index))),
        }
    }

    fn pressed(&mut self, action: &Action, index: i32) -> Snapshot {
        if self.other(index).is_some() {
            self.unchanged()
        } else {
            self.session.apply(&with_index(action, self.inner(index)))
        }
    }

    fn settled(&mut self, s: Snapshot) -> Snapshot {
        if s.preedit != self.glided || s.predicting || s.candidates.is_empty() {
            self.others.clear();
        }
        // the first page may now contain one: not offered twice
        if s.first == 0 && !self.others.is_empty() {
            self.others.retain(|o| !s.candidates.contains(&o.word));
        }
        self.last = Some(Last {
            typing: typing(&s),
            moved: s.cursor >= 0,
            candidates: !s.candidates.is_empty(),
            first: s.first,
            whole: (!self.others.is_empty()).then(|| s.clone()),
        });
        s
    }

    fn glide(&mut self, action: &Action) -> Snapshot {
        let Action::Glide { glide, readings } = action else { unreachable!("a glide") };
        let readings = match (readings, glide) {
            (Some(r), _) => r.clone(),
            (None, Some(g)) => (self.read)(g, self.readings),
            (None, None) => Vec::new(),
        };
        self.others.clear();
        let Some(best) = readings.first() else { return self.session.apply(action) };
        let mut commit = Text::new();
        // what shows no candidates is taken back: a table's 空码 would run on into the glide's code, and a lone u of
        // 笔画查字 would commit as typed
        let before = if !self.composing() {
            None
        } else if self.last.as_ref().is_none_or(|l| !l.candidates) {
            self.taken_back()
        } else if !self.session.has_room(best.keys.len()) {
            return self.session.apply(&Action::Step(0));
        } else {
            let s = self.session.apply(&self.between);
            commit.extend_from_slice(&s.commit);
            Some(s)
        };
        let fresh = before.as_ref().is_none_or(|b| b.preedit.is_empty() || b.predicting);
        let mut s = before;
        for &c in &best.keys {
            let next = self.session.apply(&(self.typed)(c));
            commit.extend_from_slice(&next.commit);
            s = Some(next);
        }
        let Some(mut shown) = s else { return self.session.apply(action) };
        shown.commit = commit;
        shown.handled = true;
        if fresh {
            self.glided = shown.preedit.clone();
            let mut others: Vec<GlideReading> = Vec::new();
            for r in readings.into_iter().skip(1) {
                if !(self.blocked)(&r.word) && !others.iter().any(|o| o.word == r.word) {
                    others.push(r);
                }
            }
            self.others = others;
        }
        shown
    }

    fn pick_other(&mut self, at: usize) -> Snapshot {
        let reading = self.others[at].clone();
        self.others.clear();
        // the input taken back, not Reset: that drops what was committed before too, which the word follows
        self.taken_back();
        let mut commit = Text::new();
        let mut last = None;
        for &c in &reading.keys {
            let s = self.session.apply(&(self.typed)(c));
            commit.extend_from_slice(&s.commit);
            last = Some(s);
        }
        // a table's lone full code commits itself, learned, its 联想 offered
        if let Some(s) = last.filter(|_| commit == reading.word) {
            return self.session.tapped(Snapshot { commit, handled: true, ..s });
        }
        let found = self.session.candidates(0, SEARCHED).iter().position(|c| c.text == reading.word);
        if let Some(at) = found {
            return self.session.apply(&Action::Pick(at as i32));
        }
        // held back by the session: committed as shown and told to the session as context; not learned, but recorded
        (self.held_back)(&mut self.session, &reading);
        let mut before = self.written.clone();
        before.extend_from_slice(&reading.word);
        let mut s = self.session.apply(&Action::Context(Context::of(before)));
        s.commit = reading.word;
        s.handled = true;
        s
    }

    // the last backspace's snapshot; None where the last one settled was not typing
    fn taken_back(&mut self) -> Option<Snapshot> {
        let mut shown = None;
        let mut more = self.composing();
        // or Backspace would leave what is after the cursor
        if more && self.last.as_ref().is_some_and(|l| l.moved) {
            self.session.apply(&Action::Step(i32::MAX));
        }
        let mut left = MAX_BACKSPACES;
        while more && left > 0 {
            left -= 1;
            let s = self.session.apply(&Action::Backspace);
            more = typing(&s);
            shown = Some(s);
        }
        shown
    }

    fn other_scope(&mut self, at: usize) -> Option<BlockScope> {
        let reading = &self.others[at];
        self.block_other.as_mut().and_then(|b| b(reading, false))
    }

    fn block_other_reading(&mut self, at: usize) -> Snapshot {
        if !self.session.learning() {
            return self.unchanged();
        }
        let reading = self.others[at].clone();
        let Some(block) = self.block_other.as_mut() else { return self.unchanged() };
        if block(&reading, true).is_none() {
            return self.unchanged();
        }
        // gone for good from this glide's others: undoing the block shows it from the next glide
        self.others.remove(at);
        self.unchanged()
    }

    // only reached with others offered, so after a snapshot was settled
    fn unchanged(&self) -> Snapshot {
        let mut s = self.last.as_ref().and_then(|l| l.whole.clone()).expect("a snapshot settled with others");
        s.commit = Text::new();
        s.delete_before = 0;
        s.handled = true;
        s
    }

    fn shown(&self, mut s: Snapshot) -> Snapshot {
        if self.others.is_empty() || s.candidates.is_empty() {
            return s;
        }
        let k = self.others.len() as i32;
        s.total = if s.total < 0 { s.total } else { s.total.wrapping_add(k) };
        if s.first > 0 {
            s.first += k;
            return s;
        }
        let words: Vec<Text> = self.others.iter().map(|o| o.word.clone()).collect();
        let rest = s.candidates.split_off(1);
        s.candidates.extend(words.iter().cloned());
        s.candidates.extend(rest);
        if !s.hints.is_empty() {
            let rest = s.hints.split_off(1);
            s.hints.extend(words.iter().map(|_| Text::new()));
            s.hints.extend(rest);
        }
        // a table's selection keys pick [session]'s own: none on the others
        if !s.labels.is_empty() {
            let rest = s.labels.split_off(1);
            s.labels.extend(std::iter::repeat_n(b' ' as u16, k as usize));
            s.labels.extend(rest);
        }
        s
    }
}

impl<S: Session> Session for GlideSession<'_, S> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        let s = match action {
            Action::Glide { .. } => self.glide(action),
            Action::Pick(i) => self.picked(action, *i),
            Action::Select(i) => {
                if self.last.as_ref().is_none_or(|l| l.first != 0) {
                    self.session.apply(action)
                } else {
                    self.picked(action, *i)
                }
            }
            Action::Forget(i) | Action::Pin(i) | Action::Unpin(i) | Action::Demote { index: i, .. } => {
                self.pressed(action, *i)
            }
            Action::Block(i) => match self.other(*i) {
                Some(at) => self.block_other_reading(at),
                None => self.pressed(action, *i),
            },
            _ => self.session.apply(action),
        };
        self.wrote(action, &s);
        let s = self.settled(s);
        self.shown(s)
    }

    fn aux_by_key(&mut self, on: bool) -> Option<Snapshot> {
        self.session.aux_by_key(on)
    }

    fn codes_over(&self, text: &[u16], hint: &[u16]) -> Vec<Text> {
        self.session.codes_over(text, hint)
    }

    fn reads(&self, c: u16) -> bool {
        self.session.reads(c)
    }

    fn ends_input(&self, c: u16) -> bool {
        self.session.ends_input(c)
    }

    fn tops(&self, c: u16) -> bool {
        self.session.tops(c)
    }

    fn takes_every_character(&self) -> bool {
        self.session.takes_every_character()
    }

    fn picks_by_digit(&self) -> bool {
        self.session.picks_by_digit()
    }

    fn has_room(&self, keys: usize) -> bool {
        self.session.has_room(keys)
    }

    fn learning(&self) -> bool {
        self.session.learning()
    }

    fn written_after(&mut self, wrote: &[u16]) {
        self.session.written_after(wrote);
    }

    fn set_learning(&mut self, on: bool) {
        self.session.set_learning(on);
    }

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        if self.others.is_empty() {
            return self.session.candidates(from, count);
        }
        let mut all = Vec::new();
        let k = self.others.len() as i32;
        let end = from.wrapping_add(count);
        if from == 0 && count > 0 {
            all.extend(self.session.candidates(0, 1));
        }
        for i in from.max(1)..end.min(k + 1) {
            all.push(Choice { text: self.others[i as usize - 1].word.clone(), ..Choice::default() });
        }
        let rest = from.max(k + 1);
        if end > rest {
            all.extend(self.session.candidates(rest - k, end - rest));
        }
        all
    }

    fn offers(&mut self, index: i32) -> Offers {
        let Some(at) = self.other(index) else { return self.session.offers(self.inner(index)) };
        if self.session.learning() && self.other_scope(at).is_some() { Offers::of(Offer::Block) } else { Offers::NONE }
    }

    fn why(&mut self, index: i32) -> Option<Why> {
        if self.other(index).is_some() { None } else { self.session.why(self.inner(index)) }
    }

    fn typed_reading(&mut self, index: i32) -> Option<Vec<WordReading>> {
        if self.other(index).is_some() { None } else { self.session.typed_reading(self.inner(index)) }
    }

    fn reading_of(&mut self, index: i32) -> Option<Vec<WordReading>> {
        if self.other(index).is_some() { None } else { self.session.reading_of(self.inner(index)) }
    }

    fn looked_up(&mut self, index: i32) -> Option<Text> {
        if self.other(index).is_some() { None } else { self.session.looked_up(self.inner(index)) }
    }

    fn template(&mut self, index: i32) -> Option<String> {
        if self.other(index).is_some() { None } else { self.session.template(self.inner(index)) }
    }

    fn block_scope(&mut self, index: i32) -> Option<BlockScope> {
        match self.other(index) {
            Some(at) => self.other_scope(at),
            None => self.session.block_scope(self.inner(index)),
        }
    }

    fn reread(&mut self) -> Option<Snapshot> {
        let s = self.session.reread()?;
        let s = self.settled(s);
        Some(self.shown(s))
    }

    fn rereads(&self) -> bool {
        self.session.rereads()
    }

    fn unseen(&mut self, on: bool) {
        self.session.unseen(on);
    }

    fn passed_on(&mut self) {
        self.session.passed_on();
    }

    fn last_commit(&self) -> Option<Commit> {
        self.session.last_commit()
    }

    fn picks_held(&self) -> usize {
        self.session.picks_held()
    }

    fn keys_held(&self) -> usize {
        self.session.keys_held()
    }

    fn piece_held(&self) -> Option<usize> {
        self.session.piece_held()
    }

    fn typed(&mut self, text: &[u16]) {
        self.session.typed(text);
    }

    fn before_cursor(&self) -> Text {
        self.session.before_cursor()
    }

    fn rank_after(&mut self, before: &[u16]) {
        self.session.rank_after(before);
    }

    fn hand_back(&mut self) -> HandedBack {
        self.session.hand_back()
    }
}

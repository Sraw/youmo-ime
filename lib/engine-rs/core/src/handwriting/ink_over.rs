// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::session::{HandwritingSession, NO_PIECE};
use crate::learn::Commit;
use crate::reading::WordReading;
use crate::session::{Action, BlockScope, Choice, Context, HandedBack, Offers, Session, Snapshot, Why};
use crate::text::{Text, code_point_count, offset_by_code_points, take_last};

// far more than anyone types at once; the loop also ends where a pick changes nothing
const MAX_PICKS: usize = 64;

/// Lends the handwriting what it reads by for one call (true) and takes it back (false): an engine whose sessions
/// share one user model hands it to whichever session is called.
pub type Lend<'d> = Box<dyn FnMut(&mut HandwritingSession<'d>, bool) + 'd>;

// [f] on [h], with what [lend] lends it for the call
fn lent<'d, T>(
    lend: &mut Option<Lend<'d>>,
    h: &mut HandwritingSession<'d>,
    f: impl FnOnce(&mut HandwritingSession<'d>) -> T,
) -> T {
    // a panic in [f] still hands the model back
    struct Back<'a, 'd> {
        lend: &'a mut Option<Lend<'d>>,
        h: &'a mut HandwritingSession<'d>,
    }
    impl Drop for Back<'_, '_> {
        fn drop(&mut self) {
            if let Some(l) = self.lend.as_mut() {
                l(self.h, false);
            }
        }
    }
    if let Some(l) = lend.as_mut() {
        l(h, true);
    }
    let back = Back { lend, h };
    f(&mut *back.h)
}

/// `InkOver`: a Chinese input method's [session](Self::session) written on over its keys (the toolbar's 手写): an
/// Ink action goes to its own [HandwritingSession], which takes every action while it shows anything. A letter puts
/// its best sentence in and types into the session; a first stroke while the session has input puts that in first,
/// as space would.
pub struct InkOver<'d, S: Session> {
    pub session: S,
    make: Box<dyn FnMut() -> HandwritingSession<'d> + 'd>,
    made: Option<HandwritingSession<'d>>,
    lend: Option<Lend<'d>>,
    inner: Option<Snapshot>,
    inked: Option<Snapshot>,
    written: Text,
    inner_wrote: bool,
    // the last action was the handwriting's: a reread is its, though it shows nothing now
    last_ink: bool,
}

impl<'d, S: Session> InkOver<'d, S> {
    pub fn new(session: S, make: Box<dyn FnMut() -> HandwritingSession<'d> + 'd>) -> Self {
        InkOver {
            session,
            make,
            made: None,
            lend: None,
            inner: None,
            inked: None,
            written: Text::new(),
            inner_wrote: false,
            last_ink: false,
        }
    }

    /// What the handwriting reads by, lent for each of its calls.
    pub fn with_lend(mut self, lend: Lend<'d>) -> Self {
        self.lend = Some(lend);
        self
    }

    /// `handwriting`: the handwriting session, made at first need with the session's learning and the text before.
    pub fn handwriting(&mut self) -> &mut HandwritingSession<'d> {
        if self.made.is_none() {
            let mut h = (self.make)();
            h.set_learning(self.session.learning());
            let c = self.context();
            lent(&mut self.lend, &mut h, |h| h.apply(&c));
            self.made = Some(h);
        }
        self.made.as_mut().expect("made")
    }

    // [action] to the handwriting if made
    fn made_apply(&mut self, action: &Action) -> Option<Snapshot> {
        let h = self.made.as_mut()?;
        Some(lent(&mut self.lend, h, |h| h.apply(action)))
    }

    // [action] to the handwriting, made at first need
    fn hw_apply(&mut self, action: &Action) -> Snapshot {
        self.handwriting();
        self.made_apply(action).expect("made")
    }

    /// `handwritingMade`.
    pub fn handwriting_made(&self) -> Option<&HandwritingSession<'d>> {
        self.made.as_ref()
    }

    /// [handwriting_made](Self::handwriting_made), to change: its owner takes the user's model back.
    pub fn handwriting_made_mut(&mut self) -> Option<&mut HandwritingSession<'d>> {
        self.made.as_mut()
    }

    /// `inking`: the handwriting shows anything.
    pub fn inking(&self) -> bool {
        self.inked.as_ref().is_some_and(|s| !s.preedit.is_empty() || !s.candidates.is_empty())
    }

    fn typing(&self) -> bool {
        !self.inking() && self.inner.as_ref().is_some_and(|s| !s.preedit.is_empty() && !s.predicting)
    }

    fn context(&self) -> Action {
        Action::Context(Context::of(self.written.clone()))
    }

    fn both(&mut self, action: &Action) -> Snapshot {
        self.written = match action {
            Action::Context(c) => take_last(&c.before, Context::HOST_CHARS),
            _ => Text::new(),
        };
        self.made_apply(action);
        self.inked = None;
        let s = self.inner_apply(action);
        self.inner_wrote = false;
        s
    }

    /// `endInput`: what is written is put in as shown, then a reset for the session.
    pub fn end_input(&mut self) -> Snapshot {
        let put = self.inking().then(|| self.ink_apply(&Action::CommitRaw));
        let after = self.both(&Action::Reset);
        match put {
            Some(put) => then(&put, after),
            None => after,
        }
    }

    fn ink(&mut self, action: &Action, piece: i32) -> Snapshot {
        // a reading of a piece already ended (the pad's word came late) is dropped: the session keeps its input, else
        // 中's late reading would put a hardware n's first candidate in
        if !self.inking() && piece != NO_PIECE && piece <= self.handwriting().ended() {
            let dropped = self.hw_apply(action);
            return self.still(dropped);
        }
        let put = self.typing().then(|| self.put_typed());
        if !self.inking() {
            if self.inner.as_ref().is_some_and(|s| s.predicting) {
                let c = self.context();
                self.inner_apply(&c);
            }
            if self.inner_wrote {
                let c = self.context();
                self.made_apply(&c);
            }
            self.inner_wrote = false;
        }
        let written = self.ink_apply(action);
        match put {
            Some(put) => then(&put, written),
            None => written,
        }
    }

    fn still(&self, dropped: Snapshot) -> Snapshot {
        match &self.inner {
            Some(s) => Snapshot { commit: Text::new(), delete_before: 0, picked: false, ..s.clone() },
            None => dropped,
        }
    }

    fn letter(&mut self, action: &Action) -> Snapshot {
        let put = self.ink_apply(&Action::CommitRaw);
        let after = self.inner_apply(action);
        then(&put, after)
    }

    fn put_typed(&mut self) -> Snapshot {
        let put = self.put_all(&Action::Select(0));
        if self.typing() { self.put_raw(&put) } else { put }
    }

    // [first] picked, then the first of what each pick leaves, till one takes nothing
    fn put_all(&mut self, first: &Action) -> Snapshot {
        self.unfilter();
        self.session.unseen(true);
        let mut put = self.inner_apply(first);
        let mut picks = 1;
        while self.typing() && picks < MAX_PICKS {
            self.unfilter();
            let before = self.inner.as_ref().map(|s| s.preedit.clone());
            let next = self.inner_apply(&Action::Pick(0));
            put = then(&put, next);
            picks += 1;
            if self.inner.as_ref().map(|s| s.preedit.clone()) == before {
                break;
            }
        }
        self.session.unseen(false);
        put
    }

    // strokes left for the rest that keep none of it hold up no picked text
    fn unfilter(&mut self) {
        if let Some(s) = self.session.unfilter_rest() {
            self.inner = Some(s);
        }
    }

    fn put_raw(&mut self, put: &Snapshot) -> Snapshot {
        let raw = self.inner_apply(&Action::CommitRaw);
        then(put, raw)
    }

    /// What is typed put in before something else goes in: the [index]th candidate, then the first of what is left.
    /// What was picked always goes in. The rest that nothing reads goes in with it as typed, but for 笔画, whose session
    /// drops it as before a key; nothing picked and none listed: nothing.
    pub fn commit_first(&mut self, index: i32) -> Snapshot {
        if !self.typing() {
            return self.apply(&Action::Pick(index));
        }
        let put = self.put_all(&Action::Pick(index));
        if self.typing() && self.session.picks_held() > 0 { self.put_raw(&put) } else { put }
    }

    fn types_letter(&self, action: &Action) -> bool {
        match action {
            Action::Key { char, .. } => self.session.reads(*char),
            Action::Letter { .. } | Action::NineKey { .. } | Action::Syllable { .. } => true,
            _ => false,
        }
    }

    fn inner_apply(&mut self, action: &Action) -> Snapshot {
        let s = self.session.apply(action);
        self.last_ink = false;
        self.inner = Some(s.clone());
        if !s.commit.is_empty() || s.delete_before > 0 {
            self.inner_wrote = true;
        }
        self.wrote(&s);
        // tell the handwriting at once, so its journal knows the text after its sentence is not its own
        if !s.commit.is_empty() {
            let c = self.context();
            if let Some(i) = self.made_apply(&c) {
                self.inked = Some(i);
            }
        }
        if s.handled {
            return s;
        }
        // the handwriting hears what the app does itself too, to take back a sentence it put in (FieldJournal)
        match action {
            Action::Backspace => {
                self.erased();
                if let Some(i) = self.made_apply(action) {
                    self.inked = Some(i);
                }
            }
            Action::Key { .. } => {
                self.written = Text::new();
                self.told_passed_on();
            }
            _ => {}
        }
        s
    }

    fn told_passed_on(&mut self) {
        if let Some(h) = self.made.as_mut() {
            lent(&mut self.lend, h, |h| h.passed_on());
        }
    }

    // the app's Backspace: a character off the text before
    fn erased(&mut self) {
        let n = code_point_count(&self.written).saturating_sub(1);
        self.written.truncate(offset_by_code_points(&self.written, 0, n));
    }

    /// 展开候选's bar's [act], the session's under it: none while the handwriting shows its own candidates.
    pub fn filter(&mut self, act: crate::stroke::FilterAct) -> Option<Snapshot>
    where
        S: crate::runtime::EngineSession,
    {
        if self.inking() {
            return None;
        }
        let s = self.session.filter(act)?;
        self.last_ink = false;
        self.inner = Some(s.clone());
        Some(s)
    }

    fn ink_apply(&mut self, action: &Action) -> Snapshot {
        let s = self.hw_apply(action);
        self.inked = Some(s.clone());
        self.last_ink = true;
        self.wrote(&s);
        if !s.commit.is_empty() {
            let c = self.context();
            self.inner = Some(self.session.apply(&c));
        }
        if s.handled {
            return s;
        }
        match action {
            Action::Backspace => {
                self.erased();
                let c = self.context();
                self.inner = Some(self.session.apply(&c));
            }
            Action::Key { .. } => {
                self.written = Text::new();
                self.session.passed_on();
            }
            _ => {}
        }
        s
    }

    fn wrote(&mut self, s: &Snapshot) {
        if s.delete_before == 0 && s.commit.is_empty() {
            return;
        }
        let n = code_point_count(&self.written);
        let kept = n - (s.delete_before.max(0) as usize).min(n);
        let mut all = self.written[..offset_by_code_points(&self.written, 0, kept)].to_vec();
        all.extend_from_slice(&s.commit);
        self.written = take_last(&all, Context::HOST_CHARS);
    }

    // [f] on what is shown: the handwriting while it shows anything
    fn shown<T>(&mut self, f: impl FnOnce(&mut dyn Session) -> T) -> T {
        if self.inking()
            && let Some(h) = self.made.as_mut()
        {
            return lent(&mut self.lend, h, |h| f(h));
        }
        f(&mut self.session)
    }
}

// [after]'s deletes come off [first]'s text first, then off the text before it
fn then(first: &Snapshot, after: Snapshot) -> Snapshot {
    let n = code_point_count(&first.commit);
    let cut = (after.delete_before.max(0) as usize).min(n);
    let mut commit = first.commit[..offset_by_code_points(&first.commit, 0, n - cut)].to_vec();
    commit.extend_from_slice(&after.commit);
    let delete_before = first.delete_before + after.delete_before - cut as i32;
    Snapshot { commit, delete_before, ..after }
}

impl<S: Session> Session for InkOver<'_, S> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        let s = match action {
            Action::Context(_) | Action::Reset => self.both(action),
            Action::Ink { piece, .. } => self.ink(action, *piece),
            _ if !self.inking() => self.inner_apply(action),
            _ if self.types_letter(action) => self.letter(action),
            _ => self.ink_apply(action),
        };
        Snapshot { inking: self.inking(), ..s }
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
        !self.inking() && self.session.takes_every_character()
    }

    fn picks_by_digit(&self) -> bool {
        !self.inking() && self.session.picks_by_digit()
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
        if let Some(h) = self.made.as_mut() {
            h.set_learning(on);
        }
    }

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        self.shown(|s| s.candidates(from, count))
    }

    fn offers(&mut self, index: i32) -> Offers {
        self.shown(|s| s.offers(index))
    }

    fn why(&mut self, index: i32) -> Option<Why> {
        self.shown(|s| s.why(index))
    }

    fn reading_of(&mut self, index: i32) -> Option<Vec<WordReading>> {
        self.shown(|s| s.reading_of(index))
    }

    fn looked_up(&mut self, index: i32) -> Option<Text> {
        self.shown(|s| s.looked_up(index))
    }

    fn template(&mut self, index: i32) -> Option<String> {
        self.shown(|s| s.template(index))
    }

    fn codes_over(&self, text: &[u16], hint: &[u16]) -> Vec<Text> {
        if self.inking() { Vec::new() } else { self.session.codes_over(text, hint) }
    }

    fn block_scope(&mut self, index: i32) -> Option<BlockScope> {
        self.shown(|s| s.block_scope(index))
    }

    fn reread(&mut self) -> Option<Snapshot> {
        if !(self.inking() || self.last_ink) {
            return self.session.reread();
        }
        let h = self.made.as_mut()?;
        let s = lent(&mut self.lend, h, |h| h.reread());
        if let Some(s) = &s {
            self.inked = Some(s.clone());
        }
        Some(Snapshot { inking: self.inking(), ..s? })
    }

    fn rereads(&self) -> bool {
        self.inking() || self.last_ink || self.session.rereads()
    }

    fn passed_on(&mut self) {
        self.written = Text::new();
        self.session.passed_on();
        self.told_passed_on();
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
        self.written.clone()
    }

    fn rank_after(&mut self, before: &[u16]) {
        self.written = take_last(before, Context::HOST_CHARS);
        self.session.rank_after(before);
        if let Some(h) = self.made.as_mut() {
            lent(&mut self.lend, h, |h| h.rank_after(before));
        }
    }

    fn hand_back(&mut self) -> HandedBack {
        self.session.hand_back()
    }
}

#[cfg(test)]
mod tests {
    use super::{Lend, lent};
    use crate::data::{PinyinData, WordIndex};
    use crate::handwriting::{HandwritingParts, HandwritingSession};
    use std::cell::RefCell;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::rc::Rc;

    // else the model lent to the handwriting is never taken back, and the other sessions type without it
    #[test]
    fn a_panic_in_a_lent_call_still_takes_the_model_back() {
        let buf = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data"))
            .expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
        let mut h = HandwritingSession::new(HandwritingParts::new(&data, &index), None);
        let told = Rc::new(RefCell::new(Vec::new()));
        let t = told.clone();
        let mut lend: Option<Lend> = Some(Box::new(move |_, on| t.borrow_mut().push(on)));
        assert_eq!(lent(&mut lend, &mut h, |_| 7), 7);
        let panicked = catch_unwind(AssertUnwindSafe(|| lent(&mut lend, &mut h, |_| -> i32 { panic!("a stroke") })));
        assert!(panicked.is_err());
        assert_eq!(*told.borrow(), [true, false, true, false]);
    }
}

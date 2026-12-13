// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `StrokeFilter` as a session: 笔画筛选 over another input method's session.

use super::Strokes;
use super::filter::{CandidateSource, StrokeFilter, TONES};
use crate::learn::Commit;
use crate::reading::WordReading;
use crate::session::{Action, BlockScope, Choice, HandedBack, Offers, Pager, Session, Snapshot, Why};
use crate::text::{Text, u16s};

/// `StrokeFilter.SEPARATOR`: between the session's preedit and the strokes drawn.
pub const SEPARATOR: u16 = b' ' as u16;

/// What 展开候选's bar asks of the filter: a stroke (`h s p n z`) or tone (1–4) to filter by too, lone characters
/// only or not, or every stroke and tone dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterAct {
    Stroke(u16),
    Tone(i32),
    Singles(bool),
    Clear,
}

/// `StrokeFilter`, the session: while [session] shows something typed, each stroke drawn ([Action::Stroke]) keeps
/// its candidates as [StrokeFilter] lists them. Backspace takes the last stroke back; a pick, or a key ending the
/// input, goes to [session] with the strokes' first candidate; any other action drops the strokes and is
/// [session]'s. [filter] None (no strokes' data): a stroke does nothing.
pub struct StrokeFilterSession<'s, 'a, S: Session> {
    pub session: S,
    filter: Option<StrokeFilter<'s, 'a>>,
    // [Action::Stroke] is the filter's; else the session's own (笔画 types by it), and only the bar's filter
    key_strokes: bool,
    // the source's candidates as asked, by their place: the kept ones' hints
    choices: Vec<Choice>,
    // what [session] showed last: what is filtered, and shown again as the last stroke goes
    under: Option<Snapshot>,
    pager: Pager,
}

// [session]'s candidates as the list asks for them, each kept by its place
struct Source<'x, S: Session> {
    session: &'x mut S,
    choices: &'x mut Vec<Choice>,
}

impl<S: Session> CandidateSource for Source<'_, S> {
    fn candidates(&mut self, from: usize, count: usize) -> Vec<Vec<u16>> {
        let got = self.session.candidates(from as i32, count as i32);
        self.choices.truncate(from);
        let texts = got.iter().map(|c| c.text.clone()).collect();
        self.choices.extend(got);
        texts
    }

    fn reading_of(&mut self, index: usize) -> Option<Vec<WordReading>> {
        self.session.reading_of(index as i32)
    }
}

// one kept: its place in [session]'s list, and the choice it was
struct Kept {
    index: usize,
    choice: Choice,
}

fn nothing() -> Snapshot {
    Snapshot::new(Text::new(), Text::new(), Vec::new(), 0, false, false, true, false)
}

fn typing(s: &Snapshot) -> bool {
    !s.preedit.is_empty() && !s.predicting
}

impl<'s, 'a, S: Session> StrokeFilterSession<'s, 'a, S> {
    pub fn new(session: S, filter: Option<StrokeFilter<'s, 'a>>, page_size: usize) -> Self {
        StrokeFilterSession {
            session,
            filter,
            key_strokes: true,
            choices: Vec::new(),
            under: None,
            pager: Pager::new(page_size as i32),
        }
    }

    /// [Action::Stroke] left to the session: only [FilterAct::Stroke] filters by strokes.
    pub fn without_key_strokes(mut self) -> Self {
        self.key_strokes = false;
        self
    }

    /// 展开候选's bar: nothing while nothing is typed, nor without a filter (no strokes' data).
    pub fn filter_act(&mut self, act: FilterAct) -> Snapshot {
        let s = self.filtered_by(act);
        self.told(s)
    }

    fn filtered_by(&mut self, act: FilterAct) -> Snapshot {
        let typed = self.under.as_ref().is_some_and(typing);
        let Some(f) = self.filter.as_mut().filter(|_| typed) else { return self.unchanged() };
        match act {
            FilterAct::Stroke(c) if Strokes::KEYS.contains(&c) => f.stroke(c),
            FilterAct::Tone(t) if TONES.contains(&t) => f.tone(t),
            FilterAct::Singles(on) => f.set_singles_only(on),
            FilterAct::Clear => f.end(),
            _ => return self.unchanged(),
        }
        if self.filtering() {
            return self.refilter(false);
        }
        self.end();
        self.unchanged()
    }

    /// Whether only lone characters are listed now.
    pub fn singles_only(&self) -> bool {
        self.filter.as_ref().is_some_and(|f| f.singles_only())
    }

    /// `filtering`: strokes are drawn.
    pub fn filtering(&self) -> bool {
        self.filter.as_ref().is_some_and(|f| f.filtering())
    }

    fn kept_at(&mut self, i: i32) -> Option<Kept> {
        let i = usize::try_from(i).ok()?;
        let filter = self.filter.as_mut()?;
        let mut source = Source { session: &mut self.session, choices: &mut self.choices };
        let (index, _) = filter.kept_at(&mut source, i)?;
        Some(Kept { index, choice: self.choices[index].clone() })
    }

    fn has(&mut self, i: i32) -> bool {
        self.kept_at(i).is_some()
    }

    fn shown(&mut self, s: Snapshot) -> Snapshot {
        // lone characters only lasts as long as the input: what is typed next starts with every candidate, after a
        // commit too (a table's 顶字 commits and types on in one snapshot)
        if (!typing(&s) || !s.commit.is_empty())
            && let Some(f) = self.filter.as_mut()
        {
            f.set_singles_only(false);
        }
        self.under = Some(s.clone());
        s
    }

    // [s] as the filter lists it while lone characters only stays on, what [s] wrote kept
    fn listed(&mut self, s: Snapshot) -> Snapshot {
        let s = self.shown(s);
        if !self.filtering() {
            return s;
        }
        Snapshot { commit: s.commit, delete_before: s.delete_before, ..self.refilter(false) }
    }

    fn stroke(&mut self, c: u16) -> Snapshot {
        // nothing typed: no stroke to filter by, as the keyboard draws none then
        let typed = self.under.as_ref().is_some_and(typing);
        if !typed || !Strokes::KEYS.contains(&c) || !self.filter.as_ref().is_some_and(StrokeFilter::has_strokes) {
            return self.unchanged();
        }
        self.filter.as_mut().expect("a filter").stroke(c);
        self.refilter(false)
    }

    fn erase(&mut self) -> Snapshot {
        // only lone characters on: backspace is the session's, as with nothing chosen
        if !self.filter.as_ref().is_some_and(|f| f.chose()) {
            return self.passed(&Action::Backspace);
        }
        if let Some(f) = self.filter.as_mut() {
            f.erase();
        }
        if self.filtering() {
            return self.refilter(false);
        }
        self.end();
        self.unchanged()
    }

    fn passed(&mut self, action: &Action) -> Snapshot {
        self.end();
        let s = self.session.apply(action);
        self.listed(s)
    }

    // a key ending [session]'s input commits the strokes' first candidate, then goes on; one reading only the start
    // leaves the rest typed and the key unsent
    fn left(&mut self, key: &Action) -> Snapshot {
        if !self.has(0) {
            return self.passed(key);
        }
        let picked = self.pick(0);
        if typing(&picked) {
            return Snapshot { handled: true, ..picked };
        }
        let s = self.session.apply(key);
        let next = self.shown(s);
        let mut commit = picked.commit;
        commit.extend_from_slice(&next.commit);
        Snapshot { commit, delete_before: picked.delete_before + next.delete_before, ..next }
    }

    fn pick(&mut self, index: i32) -> Snapshot {
        let Some(k) = self.at(index) else {
            return if self.has(index) { self.refilter(true) } else { self.snapshot() };
        };
        self.end();
        let s = self.session.apply(&Action::Pick(k));
        self.listed(s)
    }

    fn pressed(&mut self, index: i32, action: impl FnOnce(i32) -> Action) -> Snapshot {
        let Some(k) = self.at(index) else { return self.snapshot() };
        let s = self.session.apply(&action(k));
        self.after(s)
    }

    // where the [i]th shown is in [session]'s list now: the list may have moved under the strokes
    fn at(&mut self, i: i32) -> Option<i32> {
        let k = self.kept_at(i)?;
        let index = k.index as i32;
        if self.session.candidates(index, 1).first().is_some_and(|c| c.text == k.choice.text) {
            return Some(index);
        }
        let scanned = self.filter.as_ref().map_or(0, |f| f.scanned()) as i32;
        self.session.candidates(0, scanned).iter().position(|c| c.text == k.choice.text).map(|p| p as i32)
    }

    fn after(&mut self, s: Snapshot) -> Snapshot {
        let s = self.shown(s);
        if typing(&s) {
            return self.refilter(true);
        }
        self.end();
        s
    }

    // no page to turn to: the key is the app's where nothing is kept
    fn turn(&mut self, to: i32) -> Snapshot {
        let mut pager = self.pager.clone();
        let turned = pager.turn_by(to, |i| self.has(i));
        self.pager = pager;
        if turned {
            return self.snapshot();
        }
        let handled = self.has(0);
        Snapshot { handled, ..self.snapshot() }
    }

    fn refilter(&mut self, keep_page: bool) -> Snapshot {
        let page = self.pager.page();
        if let Some(f) = self.filter.as_mut() {
            f.refilter();
        }
        if keep_page {
            let mut pager = self.pager.clone();
            pager.keep_by(page, |i| self.has(i));
            self.pager = pager;
        } else {
            self.pager.reset();
        }
        self.snapshot()
    }

    fn applied(&mut self, action: &Action) -> Snapshot {
        if let Action::Stroke(c) = action
            && self.key_strokes
        {
            return self.stroke(*c);
        }
        if !self.filtering() {
            let s = self.session.apply(action);
            return self.shown(s);
        }
        match action {
            Action::Backspace => self.erase(),
            Action::Select(i) => {
                let at = self.pager.at(*i);
                if at >= 0 { self.pick(at) } else { self.snapshot() }
            }
            Action::Pick(i) => self.pick(*i),
            Action::Forget(i) => self.pressed(*i, Action::Forget),
            Action::Pin(i) => self.pressed(*i, Action::Pin),
            Action::Unpin(i) => self.pressed(*i, Action::Unpin),
            Action::Demote { index, on } => {
                let on = *on;
                self.pressed(*index, |index| Action::Demote { index, on })
            }
            Action::Block(i) => self.pressed(*i, Action::Block),
            Action::NextPage => self.turn(self.pager.page() + 1),
            Action::PreviousPage => self.turn(self.pager.page() - 1),
            // the filtered list's first, not the one [session] would take from its own list
            Action::Key { char, .. } if self.session.ends_input(*char) || self.session.tops(*char) => self.left(action),
            _ => self.passed(action),
        }
    }

    fn told(&self, s: Snapshot) -> Snapshot {
        Snapshot { singles_only: self.singles_only(), ..s }
    }

    fn end(&mut self) {
        if let Some(f) = self.filter.as_mut() {
            f.end();
        }
        self.pager.reset();
    }

    fn unchanged(&self) -> Snapshot {
        match &self.under {
            Some(s) => Snapshot { commit: Text::new(), delete_before: 0, handled: true, ..s.clone() },
            None => nothing(),
        }
    }

    fn snapshot(&mut self) -> Snapshot {
        let Some(s) = self.under.clone() else { return nothing() };
        let (from, size) = (self.pager.from(), self.pager.size);
        let shown: Vec<Kept> = (from..from + size).filter_map(|i| self.kept_at(i)).collect();
        let hints: Vec<Text> = shown.iter().map(|k| k.choice.hint.clone()).collect();
        let mut preedit = s.preedit.clone();
        let chosen = self.filter.as_ref().map(|f| f.shown()).unwrap_or_default();
        if !chosen.is_empty() {
            preedit.push(SEPARATOR);
            preedit.extend(u16s(&chosen));
        }
        let has_next = self.has(from + size);
        let mut out = Snapshot::new(
            Text::new(),
            preedit,
            shown.into_iter().map(|k| k.choice.text).collect(),
            self.pager.page(),
            self.pager.has_previous(),
            has_next,
            true,
            false,
        );
        out.hints = if hints.iter().any(|h| !h.is_empty()) { hints } else { Vec::new() };
        out.total = self.filter.as_ref().and_then(|f| f.total()).map_or(-1, |n| n as i32);
        out.first = from;
        out.actionable = s.actionable;
        out.syllables = s.syllables;
        out.syllables_id = s.syllables_id;
        out.syllables_said = s.syllables_said;
        out.preedit_marks = s.preedit_marks;
        out.cursor = s.cursor;
        out
    }
}

impl<S: Session> Session for StrokeFilterSession<'_, '_, S> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        let s = self.applied(action);
        self.told(s)
    }

    fn reads(&self, c: u16) -> bool {
        self.session.reads(c)
    }

    fn ends_input(&self, c: u16) -> bool {
        self.session.ends_input(c)
    }

    fn takes_every_character(&self) -> bool {
        self.session.takes_every_character()
    }

    fn picks_by_digit(&self) -> bool {
        self.session.picks_by_digit()
    }

    fn learning(&self) -> bool {
        self.session.learning()
    }

    fn set_learning(&mut self, on: bool) {
        self.session.set_learning(on);
    }

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        if !self.filtering() {
            return self.session.candidates(from, count);
        }
        // an Int's wrap as Kotlin's; the kept end at the first missing one, so a count from the door costs no more
        (from.max(0)..from.wrapping_add(count)).map_while(|i| self.kept_at(i)).map(|k| k.choice).collect()
    }

    fn offers(&mut self, index: i32) -> Offers {
        if !self.filtering() {
            return self.session.offers(index);
        }
        self.at(index).map_or(Offers::NONE, |k| self.session.offers(k))
    }

    fn why(&mut self, index: i32) -> Option<Why> {
        if !self.filtering() {
            return self.session.why(index);
        }
        self.at(index).and_then(|k| self.session.why(k))
    }

    fn reading_of(&mut self, index: i32) -> Option<Vec<WordReading>> {
        if !self.filtering() {
            return self.session.reading_of(index);
        }
        self.at(index).and_then(|k| self.session.reading_of(k))
    }

    fn looked_up(&mut self, index: i32) -> Option<Text> {
        if !self.filtering() {
            return self.session.looked_up(index);
        }
        self.at(index).and_then(|k| self.session.looked_up(k))
    }

    fn block_scope(&mut self, index: i32) -> Option<BlockScope> {
        if !self.filtering() {
            return self.session.block_scope(index);
        }
        self.at(index).and_then(|k| self.session.block_scope(k))
    }

    fn reread(&mut self) -> Option<Snapshot> {
        let s = self.session.reread()?;
        let s = if self.filtering() { self.after(s) } else { self.shown(s) };
        Some(self.told(s))
    }

    fn rereads(&self) -> bool {
        self.session.rereads()
    }

    fn passed_on(&mut self) {
        self.end();
        if let Some(f) = self.filter.as_mut() {
            f.set_singles_only(false);
        }
        self.session.passed_on();
    }

    fn last_commit(&self) -> Option<Commit> {
        self.session.last_commit()
    }

    fn typed(&mut self, text: &[u16]) {
        self.session.typed(text);
    }

    fn hand_back(&mut self) -> HandedBack {
        self.session.hand_back()
    }
}

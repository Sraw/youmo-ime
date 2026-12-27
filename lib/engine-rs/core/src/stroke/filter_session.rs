// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `StrokeFilter` as a session: 笔画筛选 over another input method's session.

use super::Strokes;
use super::aux_code::{AuxKeys, AuxTable};
use super::filter::{CandidateSource, StrokeFilter, StrokeMode, TONES};
use crate::learn::Commit;
use crate::pinyin::NineKeyLetters;
use crate::reading::WordReading;
use crate::session::{Action, BlockScope, Choice, HandedBack, Offers, Pager, Session, Snapshot, Why};
use crate::text::{Text, u16s};
use std::rc::Rc;

/// The hardware key that starts and ends an aux code, as 形 does.
pub const AUX_KEY: u16 = b'`' as u16;

/// Where an aux code's table comes from, asked as each input starts: None for none (no scheme, or not read).
pub type AuxSource<'s> = Box<dyn FnMut() -> Option<Rc<AuxTable>> + 's>;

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
    /// 形: into the aux code, or out of it.
    Aux,
}

/// `StrokeFilter`, the session: while [session] shows something typed, each stroke drawn ([Action::Stroke]) keeps
/// its candidates as [StrokeFilter] lists them. Backspace takes the last stroke back; a pick, or a key ending the
/// input, goes to [session] with the strokes' first candidate, and where it reads only the start the strokes and
/// tones of the characters after it stay; any other action drops the strokes and is [session]'s. [filter] None:
/// nothing filters; without strokes' data a stroke does nothing, tones and 单 still filter.
pub struct StrokeFilterSession<'s, 'a, S: Session> {
    pub session: S,
    filter: Option<StrokeFilter<'s, 'a>>,
    // strokes filter, those drawn on the keys and the bar's; else [Action::Stroke] is the session's own (笔画 types by it)
    strokes: bool,
    // the source's candidates as asked, by their place: the kept ones' hints
    choices: Vec<Choice>,
    // what [session] showed last: what is filtered, and shown again as the last stroke goes
    under: Option<Snapshot>,
    pager: Pager,
    aux_source: Option<AuxSource<'s>>,
    // the session was told 形 is lit
    lit: bool,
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
        self.session.typed_reading(index as i32)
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
            strokes: true,
            choices: Vec::new(),
            under: None,
            pager: Pager::new(page_size as i32),
            aux_source: None,
            lit: false,
        }
    }

    /// 辅助码 over this input method's candidates, its table from [source], typed on [keys], for the first character or
    /// a letter each.
    pub fn with_aux(mut self, source: AuxSource<'s>, keys: AuxKeys, mode: StrokeMode) -> Self {
        self.aux_source = Some(source);
        if let Some(f) = self.filter.as_mut() {
            f.set_aux_keys(keys, mode);
        }
        self
    }

    /// No stroke filters: [Action::Stroke] is left to the session.
    pub fn without_strokes(mut self) -> Self {
        self.strokes = false;
        self
    }

    /// 展开候选's bar: nothing while nothing is typed, nor without a filter.
    pub fn filter_act(&mut self, act: FilterAct) -> Snapshot {
        let s = self.filtered_by(act);
        self.told(s)
    }

    fn filtered_by(&mut self, act: FilterAct) -> Snapshot {
        let typed = self.under.as_ref().is_some_and(typing) && (self.strokes || !matches!(act, FilterAct::Stroke(_)));
        let Some(f) = self.filter.as_mut().filter(|_| typed) else { return self.unchanged() };
        match act {
            FilterAct::Stroke(c) if Strokes::KEYS.contains(&c) => f.stroke(c),
            FilterAct::Tone(t) if TONES.contains(&t) => f.tone(t),
            FilterAct::Singles(on) => f.set_singles_only(on),
            FilterAct::Clear => f.clear_chosen(),
            FilterAct::Aux => f.toggle_aux(),
            _ => return self.unchanged(),
        }
        self.again()
    }

    // the list as the filter has it now, from its first page
    fn again(&mut self) -> Snapshot {
        if self.filtering() {
            return self.refilter(false);
        }
        self.pager.reset();
        self.unchanged()
    }

    /// Whether an aux code is being typed.
    pub fn aux_on(&self) -> bool {
        self.filter.as_ref().is_some_and(StrokeFilter::aux_on)
    }

    // 形 would start an aux code: something typed, and a table to read it by
    fn aux_offered(&self) -> bool {
        self.under.as_ref().is_some_and(typing) && self.filter.as_ref().is_some_and(|f| f.aux_table().is_some())
    }

    // an aux code's letters: a–z by [keys] (a capital as its small one), a grouped key's all; None for any other key
    fn aux_keys(c: u16, keys: &AuxKeys) -> Option<Vec<u16>> {
        match c {
            _ if let AuxKeys::Nine(nine) = keys
                && nine.is_code(c) =>
            {
                keys.nine_letters(c)
            }
            _ if (b'a' as u16..=b'z' as u16).contains(&c) => Some(keys.letters(c)),
            _ if (b'A' as u16..=b'Z' as u16).contains(&c) => Some(keys.letters(c + 32)),
            _ => [NineKeyLetters::g14(), NineKeyLetters::g18()]
                .into_iter()
                .find(|k| k.is_code(c))
                .map(|k| k.letters(c).to_vec()),
        }
    }

    // a key while the aux code is typed: a letter goes into it (none past its longest, the key taken all the same)
    fn aux_key(&mut self, c: u16) -> Option<Snapshot> {
        let keys = Self::aux_keys(c, self.filter.as_ref()?.aux_keys())?;
        self.aux_place(keys)
    }

    fn aux_place(&mut self, keys: Vec<u16>) -> Option<Snapshot> {
        let f = self.filter.as_mut()?;
        let mut source = Source { session: &mut self.session, choices: &mut self.choices };
        if !f.aux_letter(keys, &mut source) {
            return Some(if self.filtering() { self.snapshot() } else { self.unchanged() });
        }
        Some(self.again())
    }

    /// Whether only lone characters are listed now.
    pub fn singles_only(&self) -> bool {
        self.filter.as_ref().is_some_and(|f| f.singles_only())
    }

    /// `filtering`: strokes drawn, a tone, 单 or an aux code typed.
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
        let ended = !typing(&s) || !s.commit.is_empty();
        if ended && let Some(f) = self.filter.as_mut() {
            f.set_singles_only(false);
            f.aux_off();
            f.forget_used();
        }
        let picks = self.session.picks_held();
        if let Some(f) = self.filter.as_mut() {
            f.picks_stand(picks);
            f.set_listed(s.syllable_listed >= 0);
        }
        // the imported table read again as an input starts, where it changed
        let starts = typing(&s) && (ended || !self.under.as_ref().is_some_and(typing));
        if starts && let (Some(source), Some(f)) = (self.aux_source.as_mut(), self.filter.as_mut()) {
            f.set_aux_table(source());
        }
        self.under = Some(s.clone());
        self.decorated(s)
    }

    // [s] as the filter lists it while anything is still chosen, what [s] wrote kept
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
            let s = self.session.apply(&Action::Backspace);
            return self.listed(s);
        }
        if let Some(f) = self.filter.as_mut() {
            f.erase();
        }
        self.again()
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
            // the session's own first is the one turned away: an aux code lets no key commit it, a stroke or tone not
            // the next code
            let topped = matches!(key, Action::Key { char, .. } if self.session.tops(*char));
            if topped || self.filter.as_ref().is_some_and(StrokeFilter::aux_typed) {
                return Snapshot { handled: true, ..self.snapshot() };
            }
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
            if self.has(index) {
                return self.refilter(true);
            }
            if !self.session.candidates(0, 1).is_empty() {
                return self.snapshot();
            }
            // nothing listed that the filter could have kept: the session's own to put in
            let s = self.session.apply(&Action::Pick(index));
            if !typing(&s) {
                self.end();
            }
            return self.listed(s);
        };
        // by character, as the filter matched them; an emoji's or a phrase's never count: it reads all that is left
        let chars = self.kept_at(index).map_or(0, |k| char::decode_utf16(k.choice.text).count());
        let back = self.session.piece_held();
        let listed = self.under.as_ref().is_some_and(|u| u.syllable_listed >= 0);
        let s = self.session.pick_kept(k);
        if typing(&s) && listed {
            // the filter was for the syllable listed, no pick's
            if let Some(f) = self.filter.as_mut() {
                f.end_keeping_used();
            }
            self.pager.reset();
        } else if typing(&s) {
            // a pick gone back to and picked again: what it used is the new pick's, those after it keep theirs
            let picks = back.map_or_else(|| self.session.picks_held(), |k| k + 1);
            if let Some(f) = self.filter.as_mut() {
                f.picked(chars, picks);
            }
            self.pager.reset();
        } else {
            self.end();
        }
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
            && self.strokes
        {
            return self.stroke(*c);
        }
        if let Action::Key { char, .. } = action {
            if *char == AUX_KEY && (self.aux_offered() || self.aux_on()) {
                return self.filter_act(FilterAct::Aux);
            }
            if self.aux_on()
                && let Some(s) = self.aux_key(*char)
            {
                return s;
            }
        }
        // the nine keys' 连按选字母: a key pressed again is one more of the code's
        if let Action::Letter { letter, glided: false, .. } = action
            && self.aux_on()
            && let Some(keys) = self.filter.as_ref().and_then(|f| f.aux_keys().nine_letters(*letter))
            && let Some(s) = self.aux_place(keys)
        {
            return s;
        }
        if !self.filtering() {
            // an aux code begun, no letter yet: the session's list as it is
            if self.aux_on() {
                if *action == Action::Backspace {
                    return self.erase();
                }
                // a page turned or the long press's menu keeps the code, as with letters typed; the rest ends it alone
                if !Self::acts_on_the_list(action)
                    && let Some(f) = self.filter.as_mut()
                {
                    f.aux_off();
                }
            }
            // what a pick used up returns as Backspace takes the pick back, also after going back to it; a key typed
            // drops it as it drops a stroke
            let keeps = Self::acts_on_the_list(action)
                || matches!(
                    action,
                    Action::Backspace
                        | Action::Select(_)
                        | Action::Pick(_)
                        | Action::Cursor(_)
                        | Action::Tap(_)
                        | Action::Step(_)
                );
            if !keeps && let Some(f) = self.filter.as_mut() {
                f.forget_used();
            }
            let back = self.session.piece_held().filter(|_| matches!(action, Action::Select(_) | Action::Pick(_)));
            let s = self.session.apply(action);
            // picked again with no strokes: what the old pick used goes with it
            if let (Some(k), Some(f)) = (back, self.filter.as_mut()) {
                f.unpicked(k + 1);
            }
            return self.listed(s);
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
            // the cursor moved may go back to a pick, whose taking back returns what it used
            Action::Cursor(_) | Action::Tap(_) | Action::Step(_) => {
                if let Some(f) = self.filter.as_mut() {
                    f.end_keeping_used();
                }
                self.pager.reset();
                let s = self.session.apply(action);
                self.listed(s)
            }
            // its own reading taken lists a syllable tapped still, by the same strokes
            Action::Syllable { .. } => {
                let s = self.session.apply(action);
                if s.syllable_listed < 0 {
                    self.end();
                }
                self.pager.reset();
                self.listed(s)
            }
            _ => self.passed(action),
        }
    }

    // a page turned, or the long press's menu: what is typed stays as it is
    fn acts_on_the_list(action: &Action) -> bool {
        matches!(
            action,
            Action::NextPage
                | Action::PreviousPage
                | Action::Forget(_)
                | Action::Pin(_)
                | Action::Unpin(_)
                | Action::Demote { .. }
                | Action::Block(_)
        )
    }

    fn told(&mut self, s: Snapshot) -> Snapshot {
        let s = self.lit_told(s);
        Snapshot {
            singles_only: self.singles_only(),
            aux_code_offered: self.aux_offered(),
            aux_code_on: self.aux_on(),
            ..s
        }
    }

    // 形 lit or not is the session's to know, which may read a code off the keys itself; [s] as listed after
    fn lit_told(&mut self, s: Snapshot) -> Snapshot {
        if self.lit == self.aux_on() {
            return s;
        }
        self.lit = !self.lit;
        let Some(now) = self.session.aux_by_key(self.lit) else { return s };
        Snapshot { commit: s.commit, delete_before: s.delete_before, handled: s.handled, ..self.listed(now) }
    }

    fn end(&mut self) {
        if let Some(f) = self.filter.as_mut() {
            f.end();
        }
        self.pager.reset();
    }

    fn unchanged(&self) -> Snapshot {
        let Some(s) = &self.under else { return nothing() };
        self.decorated(Snapshot { commit: Text::new(), delete_before: 0, handled: true, ..s.clone() })
    }

    // [s] as the session listed it, with the aux code being typed after its preedit and its codes as hints
    fn decorated(&self, s: Snapshot) -> Snapshot {
        match self.filter.as_ref().filter(|f| f.aux_on()) {
            Some(f) => {
                let hints = Self::with_aux_hints(f, &s.candidates, s.hints.clone());
                Snapshot { preedit: Self::preedit_of(f, &s.preedit), hints, ..s }
            }
            None => s,
        }
    }

    fn preedit_of(f: &StrokeFilter, typed: &[u16]) -> Text {
        let mut preedit = typed.to_vec();
        let chosen = f.shown();
        if !chosen.is_empty() {
            preedit.push(SEPARATOR);
            preedit.extend(u16s(&chosen));
        }
        preedit
    }

    // each candidate's own hint, else its first character's aux codes while one is typed
    fn with_aux_hints(f: &StrokeFilter, texts: &[Text], hints: Vec<Text>) -> Vec<Text> {
        let mut out: Vec<Text> = texts
            .iter()
            .enumerate()
            .map(|(i, t)| match hints.get(i) {
                Some(h) if !h.is_empty() => h.clone(),
                _ => u16s(&f.aux_hint(t)),
            })
            .collect();
        if out.iter().all(Vec::is_empty) {
            out.clear();
        }
        out
    }

    fn snapshot(&mut self) -> Snapshot {
        let Some(s) = self.under.clone() else { return nothing() };
        let (from, size) = (self.pager.from(), self.pager.size);
        let shown: Vec<Kept> = (from..from + size).filter_map(|i| self.kept_at(i)).collect();
        let hints: Vec<Text> = shown.iter().map(|k| k.choice.hint.clone()).collect();
        let texts: Vec<Text> = shown.iter().map(|k| k.choice.text.clone()).collect();
        let (preedit, hints) = match self.filter.as_ref() {
            Some(f) => (Self::preedit_of(f, &s.preedit), Self::with_aux_hints(f, &texts, hints)),
            None => (s.preedit.clone(), hints),
        };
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
        out.hints = hints;
        out.total = self.filter.as_ref().and_then(|f| f.total()).map_or(-1, |n| n as i32);
        out.first = from;
        out.actionable = s.actionable;
        out.syllables = s.syllables;
        out.syllables_id = s.syllables_id;
        out.syllables_said = s.syllables_said;
        out.preedit_marks = s.preedit_marks;
        out.preedit_syllables = s.preedit_syllables;
        out.syllable_listed = s.syllable_listed;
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

    fn picks_held(&self) -> usize {
        self.session.picks_held()
    }

    fn keys_held(&self) -> usize {
        self.session.keys_held()
    }

    fn piece_held(&self) -> Option<usize> {
        self.session.piece_held()
    }

    fn unfilter_rest(&mut self) -> Option<Snapshot> {
        if self.session.picks_held() == 0 || !self.filtering() || self.has(0) {
            return None;
        }
        self.end();
        Some(self.filter_act(FilterAct::Singles(false)))
    }

    fn unseen(&mut self, on: bool) {
        self.session.unseen(on);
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
        let mut out: Vec<Choice> = if self.filtering() {
            // an Int's wrap as Kotlin's; the kept end at the first missing one, so a count from the door costs no more
            (from.max(0)..from.wrapping_add(count)).map_while(|i| self.kept_at(i)).map(|k| k.choice).collect()
        } else {
            self.session.candidates(from, count)
        };
        // the codes the page's have: the bar shows more than a page
        if let Some(f) = self.filter.as_ref().filter(|f| f.aux_on()) {
            for c in out.iter_mut().filter(|c| c.hint.is_empty()) {
                c.hint = u16s(&f.aux_hint(&c.text));
            }
        }
        out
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

    fn template(&mut self, index: i32) -> Option<String> {
        let at = if self.filtering() { self.at(index)? } else { index };
        self.session.template(at)
    }

    fn codes_over(&self, text: &[u16], hint: &[u16]) -> Vec<Text> {
        if !self.aux_on() {
            return self.session.codes_over(text, hint);
        }
        // a candidate's own hint is none of them
        let f = self.filter.as_ref().filter(|f| !hint.is_empty() && u16s(&f.aux_hint(text)) == hint);
        f.map_or_else(Vec::new, |f| f.aux_over(text).iter().map(|c| u16s(c)).collect())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::factory::NoSession;
    use crate::runtime::im;

    type Filtered = StrokeFilterSession<'static, 'static, NoSession>;

    #[test]
    fn an_aux_codes_letters_are_a_key_s_own_or_a_grouped_keys_all() {
        let aux_keys = |c| Filtered::aux_keys(c, &AuxKeys::Letters);
        let g14 = NineKeyLetters::g14();
        let jk = *g14.codes.iter().find(|&&c| g14.letters(c) == [b'j' as u16, b'k' as u16]).unwrap();
        assert_eq!(aux_keys(b'j' as u16), Some(vec![b'j' as u16]));
        assert_eq!(aux_keys(b'J' as u16), Some(vec![b'j' as u16]));
        assert_eq!(aux_keys(jk), Some(vec![b'j' as u16, b'k' as u16]));
        assert_eq!(aux_keys(b';' as u16), None);
        assert_eq!(aux_keys(b'1' as u16), None);
        let nine = AuxKeys::Nine(NineKeyLetters::of(&["abc", "def", "ghi", "jkl", "mno", "pqrs", "", "wxyz"]));
        assert_eq!(Filtered::aux_keys(b'5' as u16, &nine), Some("jkl".encode_utf16().collect()));
        assert_eq!(Filtered::aux_keys(b'8' as u16, &nine), None, "a key without letters");
        assert_eq!(Filtered::aux_keys(b'1' as u16, &nine), None, "分词");
        let j_twice = AuxKeys::Nine(NineKeyLetters::of(&["abj", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"]));
        assert_eq!(j_twice.nine_letters(b'j' as u16), Some("abjjkl".encode_utf16().collect()), "either key's");
        let sp = NineKeyLetters::nine_sp();
        assert_eq!(Filtered::aux_keys(sp.key(b';' as u16), &AuxKeys::Nine(sp.clone())), None, "分词 there");
    }

    #[test]
    fn aux_codes_are_typed_on_the_26_18_14_and_nine_keys_and_luan17s() {
        let luan17 = crate::runtime::settings::LUAN17;
        assert!(im::takes_aux_code(im::PINYIN, luan17) && im::takes_aux_code(im::PINYIN_KEYS18, "Ziranma"));
        assert!(im::takes_aux_code(im::SHUANGPIN, "Ziranma") && im::takes_aux_code(im::SHUANGPIN_KEYS14, "Ziranma"));
        assert!(im::takes_aux_code(im::SHUANGPIN, luan17) && !im::takes_aux_code(im::SHUANGPIN_KEYS18, luan17));
        assert!(im::takes_aux_code(im::T9, luan17) && im::takes_aux_code(im::SHUANGPIN_NINE, "Ziranma"));
        assert!(!im::takes_aux_code(im::SHUANGPIN_NINE, luan17) && !im::takes_aux_code(im::ZHUYIN_NINE, "Ziranma"));
        assert!(!im::takes_aux_code(im::PINYIN_KEYS_OWN, "") && !im::takes_aux_code(im::WUBI, ""));
    }
}

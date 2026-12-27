// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `StrokeLookup`: pinyin with a character looked up by strokes (笔画查字), a session over pinyin's.

use super::{Strokes, TextTo};
use crate::learn::Commit;
use crate::reading::WordReading;
use crate::session::{Action, BlockScope, Choice, Context, HandedBack, Offer, Offers, Pager, Session, Snapshot, Why};
use crate::text::{Text, u16s};
use std::collections::HashSet;

/// `StrokeLookup.KEY`.
pub const KEY: u16 = b'u' as u16;
/// `StrokeLookup.BLOCK_TABLE`: the record table strokes blocks are filed under.
pub const BLOCK_TABLE: &str = "strokes";
/// `StrokeLookup.DEFAULT_PAGE_SIZE`.
pub const DEFAULT_PAGE_SIZE: usize = 5;

/// A pick's text as what pinyin's input follows (`follow`).
pub type Follow<'d, S> = Box<dyn FnMut(&mut S, &[u16]) -> Snapshot + 'd>;
/// Blocks a text under strokes (`blockUnder`).
pub type BlockUnder<'d> = Box<dyn FnMut(&[u16], &[u16]) + 'd>;

/// `StrokeLookup`: [key] with nothing typed starts it (no pinyin starts with u; 双拼's is a capital U), then
/// `h s p n z` are strokes; each candidate shows its pinyin. A pick commits and pinyin goes on after it ([follow]).
/// Any other letter ends the lookup and is typed into pinyin with its keys ([retype]); any other key commits the
/// first candidate and is the app's. [strokes] None: [key] is pinyin's. A character found may be blocked under the
/// strokes alone ([block_under]).
pub struct StrokeLookup<'d, S: Session> {
    pub pinyin: S,
    pub strokes: Option<&'d Strokes<'d>>,
    pub reading: TextTo<'d, Text>,
    pub blocked: TextTo<'d, bool>,
    pub follow: Follow<'d, S>,
    pub retype: Follow<'d, S>,
    pub blocked_under: TextTo<'d, HashSet<Text>>,
    pub block_under: Option<BlockUnder<'d>>,
    pub key: u16,
    looking: bool,
    input: Text,
    cursor: usize,
    found: Found<'d>,
    pager: Pager,
    // only with pinyin showing nothing typed does the key start a lookup
    idle: bool,
}

/// The characters found, handed out as asked (`Found`): its size is known only once asked past the last. Taken
/// from [Strokes::find] as asked, and judged blocked then, as Kotlin's sequence.
struct Found<'d> {
    rest: Box<dyn Iterator<Item = Text> + 'd>,
    under: HashSet<Text>,
    list: Vec<Text>,
    done: bool,
}

impl Default for Found<'_> {
    fn default() -> Self {
        Found { rest: Box::new(std::iter::empty()), under: HashSet::new(), list: Vec::new(), done: false }
    }
}

type Blocked<'a> = &'a dyn Fn(&[u16]) -> bool;

impl<'d> Found<'d> {
    fn get(&mut self, i: usize, blocked: Blocked) -> Option<&Text> {
        while self.list.len() <= i && !self.done {
            match self.rest.next() {
                Some(t) => {
                    if !blocked(&t) && !self.under.contains(&t) {
                        self.list.push(t);
                    }
                }
                None => self.done = true,
            }
        }
        self.list.get(i)
    }

    fn has(&mut self, i: i32, blocked: Blocked) -> bool {
        usize::try_from(i).is_ok_and(|i| self.get(i, blocked).is_some())
    }

    fn at(&mut self, i: i32, blocked: Blocked) -> Option<Text> {
        usize::try_from(i).ok().and_then(|i| self.get(i, blocked).cloned())
    }

    fn size(&self) -> i32 {
        if self.done { self.list.len() as i32 } else { -1 }
    }

    fn page(&mut self, from: i32, count: i32, blocked: Blocked) -> Vec<Text> {
        // as the filter's candidates: Kotlin's wrap, the found end at the first missing one, and none below 0 walked
        (from.max(0)..from.wrapping_add(count)).map_while(|i| self.at(i, blocked)).collect()
    }
}

impl<'d, S: Session> StrokeLookup<'d, S> {
    /// The Kotlin constructor's defaults: a pick goes to pinyin as a context, a letter's keys typed one by one.
    pub fn new(pinyin: S, strokes: Option<&'d Strokes<'d>>, page_size: usize) -> Self {
        StrokeLookup {
            pinyin,
            strokes,
            reading: Box::new(|_| Text::new()),
            blocked: Box::new(|_| false),
            follow: Box::new(|p: &mut S, text: &[u16]| p.apply(&Action::Context(Context::of(text.to_vec())))),
            retype: Box::new(|p: &mut S, keys: &[u16]| {
                let mut commit = Text::new();
                let mut last = None;
                for &k in keys {
                    let s = p.apply(&Action::key(k));
                    commit.extend_from_slice(&s.commit);
                    last = Some(s);
                }
                Snapshot { commit, ..last.expect("keys") }
            }),
            blocked_under: Box::new(|_| HashSet::new()),
            block_under: None,
            key: KEY,
            looking: false,
            input: Text::new(),
            cursor: 0,
            found: Found::default(),
            pager: Pager::new(page_size as i32),
            idle: true,
        }
    }

    // 双拼's other keys hand the lookup back to it, as a letter does; never a space, which pinyin reads while the
    // 联想 from before the lookup still stand
    fn pinyin_key(&self, c: u16) -> bool {
        if (b'a' as u16..=b'z' as u16).contains(&c) {
            return true;
        }
        if self.key == KEY || c == self.key || c == b' ' as u16 {
            return false;
        }
        self.pinyin.reads(c)
    }

    fn pinyin_apply(&mut self, action: &Action) -> Snapshot {
        let s = self.pinyin.apply(action);
        self.idle = s.preedit.is_empty();
        s
    }

    fn while_looking(&mut self, action: &Action) -> Snapshot {
        match action {
            Action::Key { char, .. } => self.type_key(*char),
            Action::Backspace => {
                if self.input.is_empty() {
                    self.end(Text::new(), true)
                } else if self.cursor == 0 {
                    self.snapshot()
                } else {
                    self.cursor -= 1;
                    self.input.remove(self.cursor);
                    self.look_up()
                }
            }
            Action::Select(i) => self.select(*i),
            Action::Pick(i) => self.pick(*i),
            Action::NextPage => self.turn(self.pager.page() + 1),
            Action::PreviousPage => self.turn(self.pager.page() - 1),
            Action::CommitRaw => {
                let mut raw = vec![self.key];
                raw.extend_from_slice(&self.input);
                self.leave(raw, true)
            }
            Action::Reset | Action::Context(_) => {
                self.end(Text::new(), true);
                self.pinyin_apply(action)
            }
            // the preedit is the key, then a stroke a character
            Action::Cursor(at) | Action::Tap(at) => self.moved((*at).max(1) as i64 - 1),
            Action::Step(by) => self.moved(Action::step_to(*by, self.cursor, self.input.len()) as i64),
            Action::Block(i) => self.block(*i),
            _ => self.snapshot(),
        }
    }

    fn blockable(&mut self, index: i32) -> bool {
        self.learning() && self.block_under.is_some() && !self.input.is_empty() && self.found.has(index, &*self.blocked)
    }

    fn block(&mut self, index: i32) -> Snapshot {
        if !self.blockable(index) {
            return self.snapshot();
        }
        let text = self.found.at(index, &*self.blocked).expect("a character found");
        let input = self.input.clone();
        (self.block_under.as_mut().expect("a block"))(&input, &text);
        self.look_up()
    }

    fn type_key(&mut self, c: u16) -> Snapshot {
        if Strokes::KEYS.contains(&c) {
            self.input.insert(self.cursor, c);
            self.cursor += 1;
            return self.look_up();
        }
        if self.pinyin_key(c) {
            return self.back_to_pinyin(c);
        }
        let first = self.found.at(0, &*self.blocked).unwrap_or_else(|| {
            let mut raw = vec![self.key];
            raw.extend_from_slice(&self.input);
            raw
        });
        self.leave(first, false)
    }

    /// `toPinyin`: a letter ends the lookup, its keys and the letter typed into pinyin anew.
    fn back_to_pinyin(&mut self, c: u16) -> Snapshot {
        let after = self.input.len() - self.cursor;
        let mut keys = vec![self.key];
        keys.extend_from_slice(&self.input[..self.cursor]);
        keys.push(c);
        keys.extend_from_slice(&self.input[self.cursor..]);
        self.end(Text::new(), true);
        let typed = (self.retype)(&mut self.pinyin, &keys);
        // the pinyin's cursor right after the letter, before the strokes that were after the lookup's
        let s = if after > 0 && !typed.preedit.is_empty() {
            let stepped = self.pinyin.apply(&Action::Step(-(after as i32)));
            Snapshot { commit: typed.commit, ..stepped }
        } else {
            typed
        };
        self.idle = s.preedit.is_empty();
        s
    }

    fn look_up(&mut self) -> Snapshot {
        let under = (self.blocked_under)(&self.input);
        let rest: Box<dyn Iterator<Item = Text> + 'd> = match self.strokes {
            Some(s) => Box::new(s.find(&self.input)),
            None => Box::new(std::iter::empty()),
        };
        self.found = Found { rest, under, ..Found::default() };
        self.pager.reset();
        self.snapshot()
    }

    // 双拼's U alone is a word's start (U17, U 盘): the space or digit goes in after it
    fn select(&mut self, index: i32) -> Snapshot {
        if self.input.is_empty() && self.key != KEY {
            return self.leave(vec![self.key], false);
        }
        let at = self.pager.at(index);
        if at >= 0 { self.pick(at) } else { self.snapshot() }
    }

    fn pick(&mut self, index: i32) -> Snapshot {
        let Some(text) = self.found.at(index, &*self.blocked) else { return self.snapshot() };
        let after = (self.follow)(&mut self.pinyin, &text);
        self.idle = after.preedit.is_empty();
        self.end(text, true)
    }

    // ends the lookup with [text] committed: what is typed next does not run on from it
    fn leave(&mut self, text: Text, handled: bool) -> Snapshot {
        self.idle = self.pinyin.apply(&Action::Reset).preedit.is_empty();
        self.end(text, handled)
    }

    fn moved(&mut self, to: i64) -> Snapshot {
        if self.input.is_empty() {
            return self.snapshot();
        }
        self.cursor = to.clamp(0, self.input.len() as i64) as usize;
        self.snapshot()
    }

    fn turn(&mut self, to: i32) -> Snapshot {
        let (found, blocked) = (&mut self.found, &*self.blocked);
        self.pager.turn_by(to, |i| found.has(i, blocked));
        self.snapshot()
    }

    fn end(&mut self, commit: Text, handled: bool) -> Snapshot {
        self.looking = false;
        self.input.clear();
        self.cursor = 0;
        self.found = Found::default();
        self.pager.reset();
        Snapshot::new(commit, Text::new(), Vec::new(), 0, false, false, handled, false)
    }

    fn snapshot(&mut self) -> Snapshot {
        let (from, size) = (self.pager.from(), self.pager.size);
        let shown = self.found.page(from, size, &*self.blocked);
        let mut preedit = vec![self.key];
        preedit.extend(u16s(&Strokes::shown(&self.input)));
        let has_next = self.found.has(from + size, &*self.blocked);
        let hints = shown.iter().map(|t| (self.reading)(t)).collect();
        let mut s = Snapshot::new(
            Text::new(),
            preedit,
            shown,
            self.pager.page(),
            self.pager.has_previous(),
            has_next,
            true,
            false,
        );
        s.cursor = if self.cursor < self.input.len() { self.cursor as i32 + 1 } else { -1 };
        s.hints = hints;
        s.total = self.found.size();
        s.first = from;
        // a long press's 屏蔽 goes by the host's candidate actions, which a list not actionable has none of
        s.actionable = !s.candidates.is_empty();
        s
    }
}

impl<S: Session> Session for StrokeLookup<'_, S> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        if self.looking {
            return self.while_looking(action);
        }
        let starts = matches!(action, Action::Key { char, .. } if *char == self.key);
        if starts && self.idle && self.strokes.is_some() {
            self.looking = true;
            return self.look_up();
        }
        self.pinyin_apply(action)
    }

    fn aux_by_key(&mut self, on: bool) -> Option<Snapshot> {
        let s = self.pinyin.aux_by_key(on)?;
        (!self.looking).then_some(s)
    }

    fn codes_over(&self, text: &[u16], hint: &[u16]) -> Vec<Text> {
        if self.looking { Vec::new() } else { self.pinyin.codes_over(text, hint) }
    }

    fn reads(&self, c: u16) -> bool {
        if self.looking { self.pinyin_key(c) } else { c == self.key && self.idle || self.pinyin.reads(c) }
    }

    // pinyin's own answer while it has the keys
    fn ends_input(&self, c: u16) -> bool {
        if self.looking { !self.reads(c) } else { !(c == self.key && self.idle) && self.pinyin.ends_input(c) }
    }

    fn has_room(&self, keys: usize) -> bool {
        self.pinyin.has_room(keys)
    }

    fn learning(&self) -> bool {
        self.pinyin.learning()
    }

    fn set_learning(&mut self, on: bool) {
        self.pinyin.set_learning(on);
    }

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        if !self.looking {
            return self.pinyin.candidates(from, count);
        }
        let texts = self.found.page(from, count, &*self.blocked);
        texts.into_iter().map(|t| Choice { hint: (self.reading)(&t), text: t, ..Choice::default() }).collect()
    }

    fn offers(&mut self, index: i32) -> Offers {
        if !self.looking {
            return self.pinyin.offers(index);
        }
        if self.blockable(index) { Offers::of(Offer::Block) } else { Offers::NONE }
    }

    fn why(&mut self, index: i32) -> Option<Why> {
        if self.looking { None } else { self.pinyin.why(index) }
    }

    fn reading_of(&mut self, index: i32) -> Option<Vec<WordReading>> {
        if self.looking { None } else { self.pinyin.reading_of(index) }
    }

    fn looked_up(&mut self, index: i32) -> Option<Text> {
        if self.looking {
            self.found.at(index, &*self.blocked).map(|_| Text::new())
        } else {
            self.pinyin.looked_up(index)
        }
    }

    fn template(&mut self, index: i32) -> Option<String> {
        if self.looking { None } else { self.pinyin.template(index) }
    }

    fn block_scope(&mut self, index: i32) -> Option<BlockScope> {
        if !self.looking {
            return self.pinyin.block_scope(index);
        }
        self.found.has(index, &*self.blocked).then_some(BlockScope::UnderCode)
    }

    fn reread(&mut self) -> Option<Snapshot> {
        if self.looking { None } else { self.pinyin.reread() }
    }

    fn rereads(&self) -> bool {
        !self.looking && self.pinyin.rereads()
    }

    // forwarded: an empty default dropped pinyin's, so text before Enter stayed context
    fn passed_on(&mut self) {
        if self.looking {
            self.end(Text::new(), true);
        }
        self.idle = true;
        self.pinyin.passed_on();
    }

    fn last_commit(&self) -> Option<Commit> {
        self.pinyin.last_commit()
    }

    fn picks_held(&self) -> usize {
        self.pinyin.picks_held()
    }

    fn keys_held(&self) -> usize {
        if self.looking { self.input.len() } else { self.pinyin.keys_held() }
    }

    fn piece_held(&self) -> Option<usize> {
        self.pinyin.piece_held()
    }

    fn typed(&mut self, text: &[u16]) {
        self.pinyin.typed(text);
    }

    fn before_cursor(&self) -> Text {
        self.pinyin.before_cursor()
    }

    fn rank_after(&mut self, before: &[u16]) {
        self.pinyin.rank_after(before);
    }

    // a lookup's keys as typed; else pinyin's, after which the key starts a lookup again
    fn hand_back(&mut self) -> HandedBack {
        if self.looking {
            let was = self.learning();
            self.set_learning(false);
            let keys = self.apply(&Action::CommitRaw).commit;
            self.set_learning(was);
            return HandedBack { picked: Text::new(), record: None, keys };
        }
        let h = self.pinyin.hand_back();
        self.idle = true;
        h
    }
}

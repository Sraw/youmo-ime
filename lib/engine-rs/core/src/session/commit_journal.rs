// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `CommitJournal`: the field as the session wrote it, its last commits, what is left of each around the cursor,
//! and those deleted whole (taken back, waiting to be retyped). When in doubt nothing is taken back.

use super::Context;
use crate::learn::Commit;
use crate::learn::log::UNDOABLE;
use crate::text::marks::is_mark;
use crate::text::{Text, code_point_count, code_points};
use std::cell::RefCell;
use std::rc::Rc;

const HOST_CHARS: usize = Context::HOST_CHARS;

/// `CommitJournal.Entry`: [commit] None where nothing is to be taken back.
#[derive(Debug)]
pub struct Entry {
    pub text: Text,
    pub commit: Option<Commit>,
    order: i64,
    length: usize,
    countable: bool,
    left: usize,
    retype: bool,
}

impl Entry {
    fn shown(&self) -> Text {
        if self.left == self.length {
            return self.text.clone();
        }
        let mut at = 0;
        for _ in 0..self.left {
            at += if is_high(self.text[at]) && at + 1 < self.text.len() && is_low(self.text[at + 1]) { 2 } else { 1 };
        }
        self.text[..at].to_vec()
    }
}

fn is_high(c: u16) -> bool {
    (0xD800..0xDC00).contains(&c)
}

fn is_low(c: u16) -> bool {
    (0xDC00..0xE000).contains(&c)
}

type E = Rc<RefCell<Entry>>;

// the last Backspace's: a context right after it may show it deleted a selection instead
struct Charge {
    entry: E,
    removed: bool,
}

/// `CommitJournal`.
#[derive(Default)]
pub struct CommitJournal {
    entries: Vec<E>,
    written: i64,
    cursor: usize,
    head: Option<Text>,
    head_whole: bool,
    tail: Option<Text>,
    unverified: bool,
    selected: bool,
    charge: Option<Charge>,
    deleted: Vec<E>,
    deleting: Vec<E>,
}

impl CommitJournal {
    /// `KEPT`: as many as the record keeps to take back.
    pub const KEPT: usize = UNDOABLE;

    pub fn new() -> Self {
        Self::default()
    }

    /// `verified`.
    pub fn verified(&self) -> bool {
        !self.unverified
    }

    fn empty(&self) -> bool {
        self.entries.is_empty() && self.deleting.is_empty() && self.deleted.is_empty()
    }

    fn partly_before(&self) -> bool {
        self.cursor > 0 && {
            let e = self.entries[self.cursor - 1].borrow();
            e.left < e.length
        }
    }

    /// `pending`: commits deleted whole where the next commit goes, in write order.
    pub fn pending(&self) -> Vec<Commit> {
        if self.partly_before() {
            return Vec::new();
        }
        self.deleted.iter().filter_map(|e| e.borrow().commit.clone()).collect()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.cursor = 0;
        self.head = None;
        self.head_whole = false;
        self.tail = None;
        self.deleted.clear();
        self.deleting.clear();
        self.unverified = false;
        self.selected = false;
        self.charge = None;
    }

    pub fn unverify(&mut self) {
        self.unverified = true;
    }

    /// `settle`: takes back what was deleted whole since the last action, last written first.
    pub fn settle(&mut self, undo: &mut dyn FnMut(&Commit) -> bool) {
        self.charge = None;
        if self.deleting.is_empty() {
            return;
        }
        self.deleting.sort_by_key(|e| std::cmp::Reverse(e.borrow().order));
        let deleting = std::mem::take(&mut self.deleting);
        for e in deleting {
            let (commit, order, retype) = {
                let b = e.borrow();
                (b.commit.clone(), b.order, b.retype)
            };
            let taken = commit.is_some_and(|c| undo(&c));
            if !taken {
                self.deleted.retain(|d| d.borrow().order <= order);
            } else if retype {
                // in write order, forward-deleted ones after those before
                let at = self.deleted.iter().position(|d| d.borrow().order > order).unwrap_or(self.deleted.len());
                self.deleted.insert(at, e);
            }
        }
    }

    /// `committed`: [text] committed at the cursor as [commit], retyping the first [typed_again] of pending.
    pub fn committed(&mut self, text: &[u16], commit: Option<Commit>, typed_again: usize, goes_on: bool) {
        self.charge = None;
        let waiting: Vec<E> = if self.partly_before() {
            Vec::new()
        } else {
            self.deleted.iter().filter(|e| e.borrow().commit.is_some()).cloned().collect()
        };
        let rest = if goes_on && typed_again < waiting.len() { waiting[typed_again..].to_vec() } else { Vec::new() };
        self.deleted = rest;
        if text.is_empty() {
            return;
        }
        // over a selection: what it replaced is unknown
        if self.selected {
            self.clear();
        }
        // written after one's remains: that is the user's word now, not a slip to take back
        if self.partly_before() {
            self.entries[self.cursor - 1].borrow_mut().commit = None;
        }
        self.written += 1;
        let e = new_entry(text, commit, self.written);
        self.entries.insert(self.cursor, e);
        self.cursor += 1;
        while self.entries.len() > Self::KEPT {
            self.trim();
        }
    }

    /// `lastWhole`: the texts of the [n] entries right before the cursor, each whole.
    pub fn last_whole(&self, n: usize) -> Option<Vec<Text>> {
        if n < 1 || self.cursor < n || self.selected {
            return None;
        }
        let last = &self.entries[self.cursor - n..self.cursor];
        last.iter()
            .all(|e| e.borrow().left == e.borrow().length)
            .then(|| last.iter().map(|e| e.borrow().text.clone()).collect())
    }

    /// `merge`: the [n] entries before the cursor become one of [text] as [commit]; their commits.
    pub fn merge(&mut self, n: usize, text: &[u16], commit: Option<Commit>) -> Vec<Option<Commit>> {
        self.charge = None;
        let merged = self.entries[self.cursor - n..self.cursor].iter().map(|e| e.borrow().commit.clone()).collect();
        for _ in 0..n {
            self.cursor -= 1;
            self.entries.remove(self.cursor);
        }
        self.deleted.clear();
        self.written += 1;
        self.entries.insert(self.cursor, new_entry(text, commit, self.written));
        self.cursor += 1;
        merged
    }

    /// `forgo`: [commit], taken back elsewhere, is no longer taken back when its text is deleted.
    pub fn forgo(&mut self, commit: &Commit) {
        for e in &self.entries {
            let mut b = e.borrow_mut();
            if b.commit.as_ref() == Some(commit) {
                b.commit = None;
            }
        }
        self.deleted.retain(|e| e.borrow().commit.as_ref() != Some(commit));
    }

    // drop the entry farther from the cursor: with the cursor before all of them, dropping the front would lose the new commit
    fn trim(&mut self) {
        if self.cursor as i64 > (self.entries.len() - self.cursor) as i64 {
            if let Some(h) = self.head.take() {
                let mut all = h;
                all.extend(self.entries[0].borrow().shown());
                self.head_whole = self.head_whole && all.len() < HOST_CHARS;
                let from = all.len().saturating_sub(HOST_CHARS);
                self.head = Some(all[from..].to_vec());
            }
            self.entries.remove(0);
            self.cursor -= 1;
        } else {
            // the tail as far as the host reads: whole while shorter (follows)
            if let Some(t) = self.tail.take() {
                let mut all = self.entries.last().expect("an entry").borrow().shown();
                all.extend(t);
                all.truncate(HOST_CHARS);
                self.tail = Some(all);
            }
            self.entries.pop();
        }
    }

    /// `backspace`: a Backspace the app took: the character before the cursor goes if known, else all are dropped.
    pub fn backspace(&mut self) {
        self.charge = None;
        if self.unverified || self.cursor == 0 {
            return self.clear();
        }
        let e = self.entries[self.cursor - 1].clone();
        if !e.borrow().countable {
            // how much the editor takes is its to say: the next context does
            self.unverify();
            return;
        }
        let removed = {
            let mut b = e.borrow_mut();
            b.left -= 1;
            b.left == 0
        };
        if removed {
            self.cursor -= 1;
            self.entries.remove(self.cursor);
            self.deleting.push(e.clone());
        }
        self.charge = Some(Charge { entry: e, removed });
    }

    /// `context`: what the host read around the cursor.
    pub fn context(
        &mut self,
        before: &[u16],
        after: Option<&[u16]>,
        started: bool,
        cleared: bool,
        selected: bool,
        said: bool,
    ) {
        let charge = self.charge.take();
        if started {
            return self.known(before, after);
        }
        if cleared {
            return self.emptied();
        }
        // a selection's sides look like a cut: none yet
        self.selected = selected;
        if selected {
            return;
        }
        // an editor that would not say: nothing is read. One that said empty is an empty field, checked as any text
        if before.is_empty() && !said {
            return self.unverify();
        }
        if self.empty() {
            return self.known(before, after);
        }
        // as the Backspace left it; else, the sides of a selection that Backspace deleted
        let at = match self.place(before, after) {
            Some(at) => Some(at),
            None => charge.and_then(|c| self.place_uncharged(c, before, after)),
        };
        let Some((j, k)) = at else { return self.known(before, after) };
        if j != self.cursor || k != self.cursor {
            // an unverified field may hold unseen text: only where the cursor is
            if self.unverified {
                return self.known(before, after);
            }
            // the cursor moved: no deletion run continues there, unless this is one
            if j != self.cursor {
                self.deleted.clear();
                for e in &self.deleting {
                    e.borrow_mut().retype = false;
                }
            }
            for i in j..k {
                self.deleting.push(self.entries[i].clone());
            }
            self.entries.drain(j..k);
            self.cursor = j;
        }
        // what surrounds the commits, first read when the cursor is after them all
        if self.cursor == self.entries.len() {
            if self.tail.is_none() {
                self.tail = after.map(<[u16]>::to_vec);
            }
            let written = self.shown_before(self.cursor);
            if self.head.is_none() && before.ends_with(&written) {
                self.head = Some(before[..before.len() - written.len()].to_vec());
                self.head_whole = before.len() < HOST_CHARS;
            }
        }
        self.unverified = false;
    }

    // the field emptied (a chat sending): deleted one by one by Backspace if nothing written is left, else all sent
    fn emptied(&mut self) {
        if !self.entries.is_empty() {
            self.clear();
        }
        self.head = Some(Text::new());
        self.head_whole = true;
        self.tail = Some(Text::new());
        self.selected = false;
        self.unverified = false;
    }

    // all dropped: the field as the host read it is what the next commits go between
    fn known(&mut self, before: &[u16], after: Option<&[u16]>) {
        self.clear();
        self.head = Some(before.to_vec());
        self.head_whole = before.len() < HOST_CHARS;
        self.tail = after.map(<[u16]>::to_vec);
    }

    /// `own`: a context the engine gave itself, which it should have written; else the field is unknown.
    pub fn own(&mut self, before: &[u16]) {
        if !self.fits(before, self.cursor, false) {
            self.unverify();
        }
    }

    // [place] as if [charge]'s Backspace had not happened: kept if it places, else the Backspace stands
    fn place_uncharged(&mut self, charge: Charge, before: &[u16], after: Option<&[u16]>) -> Option<(usize, usize)> {
        let e = charge.entry;
        if charge.removed {
            if let Some(i) = self.deleting.iter().position(|d| Rc::ptr_eq(d, &e)) {
                self.deleting.remove(i);
            }
            self.entries.insert(self.cursor, e.clone());
            self.cursor += 1;
        }
        e.borrow_mut().left += 1;
        if let Some(at) = self.place(before, after) {
            return Some(at);
        }
        let gone = {
            let mut b = e.borrow_mut();
            b.left -= 1;
            b.left == 0
        };
        if gone {
            self.cursor -= 1;
            self.entries.remove(self.cursor);
            self.deleting.push(e);
        }
        None
    }

    // where [before]/[after] put the cursor: after entry j, entries from k on after it (j..k-1 deleted whole)
    fn place(&self, before: &[u16], after: Option<&[u16]>) -> Option<(usize, usize)> {
        if self.fits(before, self.cursor, true) && after.is_none_or(|a| self.follows(a, self.cursor)) {
            return Some((self.cursor, self.cursor));
        }
        let after = after?;
        if self.head.is_none() || self.tail.is_none() {
            return None;
        }
        for j in (0..=self.entries.len()).rev() {
            if !self.fits(before, j, true) {
                continue;
            }
            for k in j..=self.entries.len() {
                if self.follows(after, k) {
                    return Some((j, k));
                }
            }
        }
        None
    }

    // whether [before] ends with the head and the entries before [at]
    fn fits(&self, before: &[u16], at: usize, read: bool) -> bool {
        let mut written = self.head.clone().unwrap_or_default();
        written.extend(self.shown_before(at));
        if read && before.len() < HOST_CHARS && written.len() > before.len() {
            return false;
        }
        if read && self.head_whole && before.len() > written.len() {
            return false;
        }
        let n = before.len().min(written.len());
        before[before.len() - n..] == written[written.len() - n..]
    }

    fn shown_before(&self, at: usize) -> Text {
        let mut out = Text::new();
        for e in &self.entries[..at] {
            out.extend(e.borrow().shown());
        }
        out
    }

    // whether [after] is the entries from [at] then the tail, as far as both were read
    fn follows(&self, after: &[u16], at: usize) -> bool {
        let mut written = Text::new();
        for e in &self.entries[at..] {
            written.extend(e.borrow().shown());
        }
        written.extend(self.tail.clone().unwrap_or_default());
        let n = after.len().min(written.len());
        if after[..n] != written[..n] {
            return false;
        }
        // what was read in full is all there is
        let written_whole = self.tail.as_ref().is_some_and(|t| t.len() < HOST_CHARS);
        !(after.len() < HOST_CHARS && written.len() > after.len()) && !(written_whole && after.len() > written.len())
    }
}

fn new_entry(text: &[u16], commit: Option<Commit>, order: i64) -> E {
    let length = code_point_count(text);
    Rc::new(RefCell::new(Entry {
        text: text.to_vec(),
        commit,
        order,
        length,
        countable: countable(text),
        left: length,
        retype: true,
    }))
}

/// `countable`: whether each code point is its own character to Backspace.
pub fn countable(text: &[u16]) -> bool {
    !code_points(text).any(joins)
}

const ZWJ: u32 = 0x200D;

fn joins(c: u32) -> bool {
    is_mark(c)
        || c == ZWJ
        || (0xFE00..=0xFE0F).contains(&c)
        || (0x1F1E6..=0x1F1FF).contains(&c)
        || (0x1F3FB..=0x1F3FF).contains(&c)
        || (0xE0000..=0xE01EF).contains(&c)
}

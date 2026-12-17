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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{lossy, u16s};

    /// The journal of a field, the commits it took back by number, and whether the record takes one back.
    struct Field {
        journal: CommitJournal,
        undone: Vec<i64>,
        undoes: bool,
    }

    fn commit(seq: i64) -> Commit {
        Commit {
            seq,
            minute: 0,
            day: 0,
            local_day: 0,
            flags: 0,
            rows: Vec::new(),
            takes: Vec::new(),
            continued: Text::new(),
        }
    }

    impl Field {
        fn new() -> Self {
            Field { journal: CommitJournal::new(), undone: Vec::new(), undoes: true }
        }

        /// Its context the empty field it started as.
        fn started() -> Self {
            let mut f = Field::new();
            f.start("", Some(""));
            f
        }

        fn commit(&mut self, text: &str, seq: i64) {
            self.journal.committed(&u16s(text), Some(commit(seq)), 0, false);
        }

        // numbered from 1 in order
        fn write(&mut self, texts: &[&str]) {
            for (i, t) in texts.iter().enumerate() {
                self.commit(t, i as i64 + 1);
            }
        }

        fn settle(&mut self) {
            let (undone, undoes) = (&mut self.undone, self.undoes);
            self.journal.settle(&mut |c| {
                if undoes {
                    undone.push(c.seq);
                }
                undoes
            });
        }

        // a Backspace, as the session has it: what the last deleted, taken back first
        fn backspaces(&mut self, n: usize) {
            for _ in 0..n {
                self.settle();
                self.journal.backspace();
            }
        }

        fn tell(&mut self, before: &str, after: Option<&str>, [started, cleared, selected, said]: [bool; 4]) {
            let after = after.map(u16s);
            self.journal.context(&u16s(before), after.as_deref(), started, cleared, selected, said);
        }

        fn context(&mut self, before: &str, after: impl Into<Option<&'static str>>) {
            self.tell(before, after.into(), [false; 4]);
        }

        fn start(&mut self, before: &str, after: Option<&str>) {
            self.tell(before, after, [true, false, false, false]);
        }

        fn cleared(&mut self, before: &str, after: Option<&str>) {
            self.tell(before, after, [false, true, false, false]);
        }

        fn selected(&mut self, before: &str) {
            self.tell(before, Some(""), [false, false, true, false]);
        }

        // the editor said the field is empty
        fn said_empty(&mut self) {
            self.tell("", None, [false, false, false, true]);
        }

        fn pending(&self) -> Vec<i64> {
            self.journal.pending().iter().map(|c| c.seq).collect()
        }

        // the deletions since settled: those taken back so far
        #[track_caller]
        fn takes_back(&mut self, seqs: &[i64]) {
            self.settle();
            assert_eq!(self.undone, seqs);
        }
    }

    #[test]
    fn an_empty_field_the_editor_said_is_known_one_it_would_not_say_is_not() {
        let mut f = Field::new();
        f.write(&["打了"]);
        f.journal.unverify();
        f.context("", None);
        f.write(&["吗"]);
        f.backspaces(1);
        f.takes_back(&[]);
        f.journal.unverify();
        f.said_empty();
        f.write(&["吗"]);
        f.backspaces(1);
        // said empty again after the Backspace: as written, the deletion stands
        f.said_empty();
        f.takes_back(&[1]);
        assert_eq!(f.pending(), [1]);
    }

    #[test]
    fn commits_deleted_whole_are_taken_back_newest_first_and_wait_in_the_order_written() {
        let mut f = Field::new();
        f.write(&["打了", "吗"]);
        f.backspaces(1);
        assert!(f.undone.is_empty());
        f.backspaces(1);
        assert_eq!(f.undone, [2]);
        assert!(f.pending().is_empty());
        f.backspaces(1);
        f.takes_back(&[2, 1]);
        assert_eq!(f.pending(), [1, 2]);
    }

    #[test]
    fn a_commit_deleted_in_part_is_kept_and_nothing_waits() {
        let mut f = Field::new();
        f.write(&["你好"]);
        f.backspaces(1);
        f.takes_back(&[]);
        assert!(f.pending().is_empty());
    }

    #[test]
    fn a_backspace_takes_a_character_past_16_bits_whole() {
        let mut f = Field::new();
        f.write(&["𠮷"]);
        f.backspaces(1);
        f.takes_back(&[1]);
    }

    // how much of an emoji sequence a Backspace takes is the editor's: the next one, unchecked, drops all
    #[test]
    fn an_emoji_of_several_code_points_is_not_counted_down() {
        for (text, counted) in [("👍🏽", false), ("❤️", false), ("🇨🇳", false), ("😀你", true)] {
            assert_eq!(countable(&u16s(text)), counted, "{text}");
        }
        let mut f = Field::new();
        f.write(&["吗", "👍🏽"]);
        f.backspaces(3);
        f.takes_back(&[]);
    }

    #[test]
    fn one_the_record_does_not_take_back_ends_the_run() {
        let mut f = Field::new();
        f.write(&["打了", "吗"]);
        f.backspaces(1);
        f.takes_back(&[2]);
        f.undoes = false;
        f.backspaces(2);
        f.settle();
        // 吗 went before it: no longer where the next commit goes
        assert!(f.pending().is_empty());
    }

    #[test]
    fn deleting_past_what_was_written_drops_all() {
        let mut f = Field::new();
        f.write(&["吗"]);
        f.backspaces(2);
        f.takes_back(&[1]);
        assert!(f.pending().is_empty());
        f.commit("吧", 9);
        f.backspaces(1);
        f.takes_back(&[1, 9]);
    }

    // punctuation passed on, a panel's text
    #[test]
    fn a_backspace_after_text_not_written_here_drops_all_until_a_context_fits() {
        let mut f = Field::new();
        f.write(&["你好"]);
        f.journal.unverify();
        f.backspaces(3);
        f.takes_back(&[]);
        f.write(&["吗"]);
        f.journal.unverify();
        f.context("你吗", "");
        assert!(f.journal.verified());
        f.backspaces(1);
        f.takes_back(&[1]);
    }

    // a selection elsewhere deleted by the Backspace: 吗 is still there, 给 gone
    #[test]
    fn a_deletion_the_context_contradicts_is_not_taken_back() {
        let mut f = Field::new();
        f.write(&["打了", "吗"]);
        f.context("给打了吗", "");
        f.backspaces(1);
        f.context("打了吗", "");
        f.takes_back(&[]);
        f.backspaces(2);
        f.takes_back(&[]);
    }

    #[test]
    fn a_backspace_that_deleted_a_selection_takes_back_the_selected_not_the_last() {
        let mut f = Field::started();
        f.write(&["给", "打了", "吗"]);
        f.backspaces(1);
        f.context("给", "吗");
        f.takes_back(&[2]);
        assert_eq!(f.pending(), [2]);
        f.context("给", "吗");
        assert!(f.journal.verified());
    }

    #[test]
    fn a_context_that_agrees_with_a_backspace_takes_nothing_back_before_the_next_action() {
        let mut f = Field::new();
        f.write(&["打了", "吗"]);
        f.context("给打了吗", "");
        f.backspaces(1);
        f.context("给打了", "");
        assert!(f.undone.is_empty());
        f.takes_back(&[2]);
    }

    #[test]
    fn a_context_after_each_backspace_keeps_the_run_of_deletions() {
        let mut f = Field::new();
        f.start("给", Some(""));
        f.write(&["打了", "吗"]);
        for left in ["给打了", "给打", "给"] {
            f.backspaces(1);
            f.context(left, "");
        }
        f.takes_back(&[2, 1]);
        assert_eq!(f.pending(), [1, 2]);
    }

    #[test]
    fn a_commit_the_context_says_is_gone_is_taken_back() {
        let mut f = Field::new();
        f.write(&["打了", "吗", "吧"]);
        f.context("给打了吗吧", "后面");
        f.context("给打了", "吧后面");
        f.takes_back(&[2]);
        assert_eq!(f.pending(), [2]);
        // the rest at once: the last written first
        f.context("给", "后面");
        f.takes_back(&[2, 3, 1]);
    }

    #[test]
    fn a_field_started_or_cleared_is_anothers() {
        let mut f = Field::new();
        f.write(&["打了"]);
        f.start("打了", None);
        f.backspaces(2);
        f.takes_back(&[]);
        f.write(&["打了"]);
        f.cleared("打了", None);
        f.backspaces(2);
        f.takes_back(&[]);
    }

    #[test]
    fn a_context_that_disagrees_drops_all() {
        let mut f = Field::new();
        f.write(&["打了"]);
        f.context("给打了", None);
        f.backspaces(2);
        f.takes_back(&[1]);
        f.write(&["打了"]);
        f.context("别的", None);
        f.backspaces(2);
        f.takes_back(&[1]);
    }

    #[test]
    fn a_commit_deleted_with_the_cursor_put_back_after_it_is_taken_back() {
        let mut f = Field::new();
        f.context("给", "");
        f.write(&["打了", "吗"]);
        f.context("给打了", "吗");
        f.backspaces(2);
        f.context("给", "吗");
        f.takes_back(&[1]);
        assert_eq!(f.pending(), [1]);
        f.context("给", "吧");
        assert!(f.pending().is_empty());
    }

    #[test]
    fn with_the_text_after_never_read_whole_no_edit_among_the_commits_is_known() {
        let mut f = Field::new();
        f.write(&["打了", "吗"]);
        f.context("给打了", "吗");
        f.backspaces(2);
        f.takes_back(&[]);
    }

    // the cursor may have moved, or 打了吗 gone
    #[test]
    fn with_the_text_after_not_told_less_before_the_cursor_is_no_deletion() {
        let mut f = Field::started();
        f.write(&["给", "打了", "吗"]);
        f.context("给", None);
        f.takes_back(&[]);
    }

    #[test]
    fn what_was_deleted_before_the_cursor_moved_waits_for_nothing_typed_there() {
        let mut f = Field::started();
        f.write(&["给", "打了", "吗"]);
        f.backspaces(1);
        f.context("给", "打了");
        f.takes_back(&[3]);
        assert!(f.pending().is_empty());
    }

    #[test]
    fn what_is_not_yet_typed_again_waits_only_where_the_commit_went_on() {
        let mut f = Field::new();
        f.write(&["打了", "吗"]);
        f.backspaces(3);
        f.settle();
        f.journal.committed(&u16s("点了"), Some(commit(3)), 1, true);
        assert_eq!(f.pending(), [2]);
        f.journal.committed(&u16s("吧"), Some(commit(4)), 0, false);
        assert!(f.pending().is_empty());
    }

    // a glide's word held back, written here: agrees; one it did not write leaves it unsure
    #[test]
    fn the_engines_own_context_is_what_it_wrote() {
        let mut f = Field::new();
        f.write(&["打了"]);
        f.journal.own(&u16s("给打了"));
        assert!(f.journal.verified());
        f.journal.own(&u16s("给打了别的"));
        assert!(!f.journal.verified());
    }

    #[test]
    fn text_after_the_commits_not_written_here_is_no_deletion() {
        for more in ["https://x", "😀"] {
            let mut f = Field::started();
            f.write(&["给", "打了", "吗"]);
            f.context(&format!("给打了吗{more}"), "");
            f.takes_back(&[]);
            f.backspaces(3);
            f.takes_back(&[]);
        }
    }

    // an editor that would not say
    #[test]
    fn an_empty_context_is_not_known() {
        let mut f = Field::started();
        f.write(&["给", "打了", "吗"]);
        f.context("", "吗");
        f.takes_back(&[]);
        assert!(!f.journal.verified());
        f.backspaces(2);
        f.takes_back(&[]);
    }

    // 给打了 selected and deleted, the cursor at the start: something written is gone, not the cursor put back
    #[test]
    fn a_context_shorter_than_written_puts_no_cursor_among_the_commits() {
        let mut f = Field::started();
        f.write(&["给", "打了", "吗"]);
        f.context("吗", "");
        f.takes_back(&[]);
        f.backspaces(1);
        f.takes_back(&[]);
    }

    #[test]
    fn a_selection_deletes_nothing_until_a_backspace_does() {
        let mut f = Field::started();
        f.write(&["给", "打了", "吗"]);
        f.selected("给打了");
        f.settle();
        f.context("给打了吗", "");
        f.takes_back(&[]);
        assert!(f.journal.verified());
        f.selected("给打了");
        f.backspaces(1);
        f.context("给打了", "");
        f.takes_back(&[3]);
    }

    // the field may hold text never seen
    #[test]
    fn an_unverified_journal_reads_no_deletion_from_a_context() {
        let mut f = Field::started();
        f.write(&["给", "打了", "吗"]);
        f.journal.unverify();
        f.context("给打了", "");
        f.takes_back(&[]);
        f.backspaces(2);
        f.takes_back(&[]);
    }

    #[test]
    fn a_commit_over_a_selection_drops_all_before_it() {
        let mut f = Field::started();
        f.write(&["给", "打了"]);
        f.selected("给");
        f.commit("吗", 3);
        f.context("给吗", "");
        f.takes_back(&[]);
        f.backspaces(2);
        f.takes_back(&[3]);
    }

    #[test]
    fn a_field_emptied_by_backspace_takes_back_what_went() {
        let mut f = Field::new();
        f.cleared("你好", None);
        f.write(&["打了"]);
        f.backspaces(2);
        f.cleared("你好", Some(""));
        f.takes_back(&[1]);
        f.write(&["吗"]);
        // sent, as a chat does: 吗 stays learned
        f.cleared("你好吗", Some(""));
        f.takes_back(&[1]);
        f.backspaces(1);
        f.takes_back(&[1]);
    }

    // the second by a forward delete
    #[test]
    fn deletions_either_side_of_the_cursor_wait_in_the_order_written() {
        let mut f = Field::new();
        f.start("前", Some(""));
        f.write(&["给", "打了", "吗"]);
        f.context("前给", "打了吗");
        f.backspaces(1);
        f.context("前", "打了吗");
        f.settle();
        f.context("前", "吗");
        f.takes_back(&[1, 2]);
        assert_eq!(f.pending(), [1, 2]);
    }

    #[test]
    fn going_on_typing_after_part_of_a_word_was_deleted_keeps_that_word() {
        let mut f = Field::new();
        f.write(&["你好"]);
        f.backspaces(1);
        f.commit("吗", 2);
        f.backspaces(2);
        f.takes_back(&[2]);
    }

    // the host reads a long note's last characters alone: no shorter text than written
    #[test]
    fn a_context_read_as_far_as_the_host_reads_fits_the_commits() {
        let long = "长".repeat(HOST_CHARS);
        let mut f = Field::new();
        f.context(&long, "");
        f.write(&["打了", "吗"]);
        f.context(&("长".repeat(HOST_CHARS - 3) + "打了吗"), "");
        assert!(f.journal.verified());
        f.backspaces(3);
        f.takes_back(&[2, 1]);
    }

    #[test]
    fn the_commits_let_go_are_the_heads_text() {
        let all = CommitJournal::KEPT + 2;
        let mut f = Field::new();
        f.context("你", "");
        f.write(&vec!["字"; all]);
        f.context(&format!("你{}", "字".repeat(all)), "");
        assert!(f.journal.verified());
        f.backspaces(1);
        f.takes_back(&[all as i64]);
    }

    #[test]
    fn a_commit_before_all_those_kept_is_kept() {
        let kept = u16s(&"字".repeat(CommitJournal::KEPT));
        let mut f = Field::new();
        f.context("你", "");
        f.write(&vec!["字"; CommitJournal::KEPT]);
        f.journal.context(&u16s("你"), Some(&kept), false, false, false, false);
        f.commit("吗", 99);
        // the tail let go of, read as the host reads it: still the field
        f.journal.context(&u16s("你吗"), Some(&kept), false, false, false, false);
        assert!(f.journal.verified());
        // and the cursor put back before 吗, then after it
        let after = u16s(&format!("吗{}", lossy(&kept)));
        f.journal.context(&u16s("你"), Some(&after), false, false, false, false);
        f.journal.context(&u16s("你吗"), Some(&kept), false, false, false, false);
        f.backspaces(1);
        f.takes_back(&[99]);
    }

    #[test]
    fn as_many_commits_are_kept_as_the_record_can_take_back() {
        let mut f = Field::new();
        f.write(&vec!["字"; UNDOABLE + 2]);
        f.backspaces(UNDOABLE + 2);
        f.settle();
        assert_eq!(f.undone.len(), UNDOABLE);
        assert!(f.pending().is_empty());
    }
}

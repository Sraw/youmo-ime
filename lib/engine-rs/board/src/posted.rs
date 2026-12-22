// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What waits on the host or on the field (ime-core's `PostedCommit`, `LastPosted`, `KeptCommits`, `SettleWaiters`):
//! times rather than timers, so the platform wakes at `wake_at` and calls `tick`, and a replay decides alike.
//! Kotlin's callbacks into the service become parameters or returned items, since those reach back into the session.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use crate::commit_check::Told;
use crate::cursor::CursorTracker;
use crate::editor::Editor;
use crate::session::EditingSession;
use crate::text::code_points;

pub const NEVER: i64 = i64::MAX;

/// Deleted before a [PostedCommit]'s text; `in_code_points` false: UTF-16 units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deletion {
    pub count: i32,
    pub in_code_points: bool,
}

/// Text the app puts in over the engine (a paste, a long-press word, 九键's 1 again), asked for as a key is pressed
/// and put in once the host has committed: by then input may be in another field. `text` replaces `replacing` before
/// the cursor, if there.
pub struct PostedCommit {
    asked_in: Option<u64>,
    replacing: Vec<u16>,
    pub text: Vec<u16>,
    committed_at: Option<u32>,
}

impl PostedCommit {
    /// `asked_in`: the field it was asked in, one id per field the platform starts (None: no field).
    pub fn new(asked_in: Option<u64>, replacing: &[u16], text: &[u16]) -> Self {
        Self { asked_in, replacing: replacing.to_vec(), text: text.to_vec(), committed_at: None }
    }

    /// The field it was asked for in, restarted or not (the screen turned); not another, nor none.
    pub fn lands(&self, now: Option<u64>) -> bool {
        self.asked_in.is_some() && self.asked_in == now
    }

    /// `cursor` predicting where it left the cursor: what is asked next may take its place.
    pub fn committed(&mut self, cursor: &CursorTracker) {
        self.committed_at = Some(cursor.changes());
    }

    /// None: not there, refused, or the cursor moved. Read to know, deleted in code points as the host counts. A
    /// `sensitive` field is not read: it is there if `last` put it and the editor since reported just what `cursor`
    /// predicted, nothing `composing`. Not reported yet, `replacing` stays: 1 pressed again before the first ，
    /// reported types ，。. A `terminal` shows nothing before the cursor and tells of none: it is there if `last` put it: the
    /// platform forgets that ([LastPosted::forget]) with each key it sends or passes on.
    pub fn take_back(
        &self,
        sensitive: bool,
        terminal: bool,
        composing: bool,
        cursor: &CursorTracker,
        last: Option<&PostedCommit>,
        text_before: impl FnOnce(i32) -> Option<Vec<u16>>,
    ) -> Option<Deletion> {
        if self.replacing.is_empty() {
            return None;
        }
        let count = code_points(&self.replacing).count() as i32;
        let put_last = |last: &PostedCommit| last.text == self.replacing && last.committed_at == Some(cursor.changes());
        if terminal {
            return (!composing && last.is_some_and(put_last)).then_some(Deletion { count, in_code_points: true });
        }
        if !sensitive {
            if text_before(self.replacing.len() as i32)? != self.replacing {
                return None;
            }
            return Some(Deletion { count, in_code_points: true });
        }
        let last = last?;
        if composing || !cursor.settled() {
            return None;
        }
        if !put_last(last) {
            return None;
        }
        Some(Deletion { count: self.replacing.len() as i32, in_code_points: false })
    }
}

/// The platform's field, for [LastPosted::put_in].
pub trait PostedField {
    /// Before the cursor is not read.
    fn sensitive(&self) -> bool;
    /// Takes keys and text, holds none of it.
    fn terminal(&self) -> bool {
        false
    }
    fn composing(&self) -> bool;
    fn cursor(&self) -> &CursorTracker;
    fn text_before(&mut self, length: i32) -> Option<Vec<u16>>;
    fn delete(&mut self, deletion: Deletion);
    fn commit(&mut self, text: &[u16]);
}

/// [PostedCommit::take_back]'s `last`: [LastPosted::put_in] takes back, commits, records, in that order; forgotten
/// with its field and by each key sent since.
#[derive(Default)]
pub struct LastPosted {
    last: Option<PostedCommit>,
}

impl LastPosted {
    pub fn put_in(&mut self, asked: PostedCommit, field: &mut impl PostedField) {
        let (sensitive, terminal) = (field.sensitive(), field.terminal());
        let (composing, cursor) = (field.composing(), field.cursor().clone());
        if let Some(d) = self.take_back(&asked, sensitive, terminal, composing, &cursor, |n| field.text_before(n)) {
            field.delete(d);
        }
        field.commit(&asked.text);
        self.landed(asked, field.cursor());
    }

    /// [LastPosted::put_in]'s first step, for a platform that deletes and commits itself before [LastPosted::landed].
    pub fn take_back(
        &self,
        asked: &PostedCommit,
        sensitive: bool,
        terminal: bool,
        composing: bool,
        cursor: &CursorTracker,
        text_before: impl FnOnce(i32) -> Option<Vec<u16>>,
    ) -> Option<Deletion> {
        asked.take_back(sensitive, terminal, composing, cursor, self.last.as_ref(), text_before)
    }

    pub fn landed(&mut self, mut asked: PostedCommit, cursor: &CursorTracker) {
        asked.committed(cursor);
        self.last = Some(asked);
    }

    /// A paste into a password maybe: not kept past its field.
    pub fn forget(&mut self) {
        self.last = None;
    }
}

/// On the main thread: each judged at its time, what a field dropped said and written again where asked. Times on
/// the session's clock. The session's [crate::commit_check::CommitCheck::changed] is to be [KeptCommits::listener],
/// and what it heard is taken in by [KeptCommits::heard] after each session call the platform makes.
pub struct KeptCommits {
    /// Told as [KeptCommits::shown] changes.
    pub shown_changed: Option<Box<dyn FnMut()>>,
    inbox: Rc<RefCell<VecDeque<Told>>>,
    kept_shown: Vec<u16>,
    // one judge at a time, set again for the time a later commit has left; each with the order it was asked in,
    // which a looper keeps between those of one time
    judge_at: i64,
    judge_order: u64,
    write_at: i64,
    write_order: u64,
    asked: u64,
}

impl Default for KeptCommits {
    fn default() -> Self {
        Self {
            shown_changed: None,
            inbox: Rc::default(),
            kept_shown: Vec::new(),
            judge_at: NEVER,
            judge_order: 0,
            write_at: NEVER,
            write_order: 0,
            asked: 0,
        }
    }
}

// code units, its end
const KEPT_SHOWN: usize = 24;

impl KeptCommits {
    pub fn listener(&self) -> Box<dyn FnMut(Told)> {
        let inbox = self.inbox.clone();
        Box::new(move |told| inbox.borrow_mut().push_back(told))
    }

    /// The end of what was committed and did not go into the field (a WebView whose view lost the focus as the
    /// screen turned takes every write and drops it), "…" before it when cut: kept till tapped ([KeptCommits::write]),
    /// something else goes in, or the field or keyboard is left. None with nothing kept.
    pub fn shown(&self) -> Option<Vec<u16>> {
        let kept = &self.kept_shown;
        if kept.is_empty() {
            return None;
        }
        let mut from = kept.len().saturating_sub(KEPT_SHOWN);
        if from > 0 && crate::text::is_low_surrogate(kept[from]) {
            from += 1;
        }
        Some(if from > 0 { [&[0x2026], &kept[from..]].concat() } else { kept.clone() })
    }

    /// Ms on the session's clock the platform is to tick at; [NEVER] for none.
    pub fn wake_at(&self) -> i64 {
        self.judge_at.min(self.write_at)
    }

    /// Those due by `now_ms`, the earliest first and the first asked of a time; one asked during this tick waits for
    /// the next, as a looper's post runs after what is already queued (the editor's cursor reports).
    pub fn tick<E: Editor>(&mut self, now_ms: i64, session: &mut EditingSession<E>, started: bool) {
        let up_to = self.asked;
        loop {
            let judge_due = self.judge_at <= now_ms && self.judge_order <= up_to;
            let write_due = self.write_at <= now_ms && self.write_order <= up_to;
            let judge_first =
                self.judge_at < self.write_at || self.judge_at == self.write_at && self.judge_order < self.write_order;
            if judge_due && (!write_due || judge_first) {
                self.judge_at = NEVER;
                self.judge(session);
            } else if write_due {
                self.write_at = NEVER;
                if session.commits.to_write && !session.commits.is_waiting() {
                    self.write(session, started);
                }
            } else {
                return;
            }
        }
    }

    fn judge<E: Editor>(&mut self, session: &mut EditingSession<E>) {
        // set for a commit before the one waiting now: not this one's time yet
        let now = (session.clock)();
        if session.commits.wait_left(now) == 0 {
            session.judge_commit();
            self.heard(session);
        }
        self.changed(session);
    }

    /// Written first, synchronously: after it the order would be reversed, and that commit landing would not let it
    /// go.
    pub fn write_before_commit<E: Editor>(&mut self, session: &mut EditingSession<E>, started: bool) {
        if !session.commits.to_write || session.commits.is_waiting() {
            return;
        }
        self.write_at = NEVER;
        self.write(session, started);
    }

    /// What the session's commits told since last asked, in order.
    pub fn heard<E: Editor>(&mut self, session: &mut EditingSession<E>) {
        loop {
            let Some(told) = self.inbox.borrow_mut().pop_front() else { return };
            let now = (session.clock)();
            self.told(told, now);
        }
    }

    pub fn changed<E: Editor>(&mut self, session: &mut EditingSession<E>) {
        let now = (session.clock)();
        self.told(session.commits.told(), now);
    }

    fn told(&mut self, told: Told, now: i64) {
        // written once the session is done with what ended the wait (a cursor report, a deletion), not in the middle
        // of it
        if told.to_write && told.wait_until.is_none() {
            self.asked += 1;
            self.write_at = now;
            self.write_order = self.asked;
        }
        if let Some(until) = told.wait_until {
            if self.judge_at == NEVER {
                self.asked += 1;
                self.judge_at = until.max(now);
                self.judge_order = self.asked;
            }
        }
        if told.kept == self.kept_shown {
            return;
        }
        self.kept_shown = told.kept;
        if let Some(shown_changed) = &mut self.shown_changed {
            shown_changed();
        }
    }

    /// While a later commit waits, written once that one is judged: now, it would join it and be kept after it.
    /// `started`: between the field's finish and the next start the connection takes the text and drops it.
    pub fn write<E: Editor>(&mut self, session: &mut EditingSession<E>, started: bool) {
        if !started {
            return;
        }
        if !session.composing.is_empty() {
            // something composes by the time a wait ends: not written over it; the line stays, to tap again
            session.commits.to_write = false;
            return;
        }
        if session.commits.is_waiting() {
            session.commits.to_write = true;
            return;
        }
        let text = session.commits.take();
        self.heard(session);
        // the session's commit alone: the first try was already told as typed (the journal, the context)
        if !text.is_empty() {
            session.commit_text(&text, -1);
            self.heard(session);
        }
    }

    pub fn cancel(&mut self) {
        self.judge_at = NEVER;
        self.write_at = NEVER;
    }
}

/// Each taken once the selection settles or at its time-out. Kotlin runs blocks; here the platform takes the items
/// one at a time and runs them, so a block that adds or drops waiters is seen by the next as in Kotlin.
pub struct SettleWaiters<T> {
    waiters: Vec<Waiter<T>>,
    next: u64,
}

struct Waiter<T> {
    at: i64,
    id: u64,
    item: T,
}

impl<T> Default for SettleWaiters<T> {
    fn default() -> Self {
        Self { waiters: Vec::new(), next: 0 }
    }
}

impl<T> SettleWaiters<T> {
    /// Uptime ms the platform is to tick at; [NEVER] for none.
    pub fn wake_at(&self) -> i64 {
        self.waiters.iter().map(|w| w.at).min().unwrap_or(NEVER)
    }

    /// Some: `settled`, to run now.
    pub fn add(&mut self, now_ms: i64, timeout_ms: i64, settled: bool, item: T) -> Option<T> {
        if settled {
            return Some(item);
        }
        self.next += 1;
        self.waiters.push(Waiter { at: now_ms + timeout_ms, id: self.next, item });
        None
    }

    /// None run later.
    pub fn drop_all(&mut self) {
        self.waiters.clear();
    }

    /// Those waiting as the selection settles, to [SettleWaiters::take] and run in turn: one dropped meanwhile is not
    /// run, one added is not woken.
    pub fn woken(&self, settled: bool) -> Vec<u64> {
        if !settled {
            return Vec::new();
        }
        self.waiters.iter().map(|w| w.id).collect()
    }

    pub fn take(&mut self, id: u64) -> Option<T> {
        let i = self.waiters.iter().position(|w| w.id == id)?;
        Some(self.waiters.remove(i).item)
    }

    /// One timed out by `now_ms`, the earliest and the first added of a time, as a looper ran them; called till None.
    pub fn due(&mut self, now_ms: i64) -> Option<T> {
        let mut due: Option<usize> = None;
        for (i, w) in self.waiters.iter().enumerate() {
            if w.at <= now_ms && due.is_none_or(|d| w.at < self.waiters[d].at) {
                due = Some(i);
            }
        }
        Some(self.waiters.remove(due?).item)
    }
}

/// What the board sent the host and has no reply to yet, each with its `seq`. The host answers in the order it was
/// asked, so a reply that is not to the oldest is a broken contract, not a race to put up with. Where the platform
/// answers at once it never holds more than one.
pub struct Sent<T> {
    next: u64,
    waiting: VecDeque<(u64, T)>,
}

/// A reply to `got` while `oldest` (None: nothing) was the one owed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfOrder {
    pub got: u64,
    pub oldest: Option<u64>,
}

impl<T> Default for Sent<T> {
    fn default() -> Self {
        Self { next: 1, waiting: VecDeque::new() }
    }
}

impl<T> Sent<T> {
    /// The `seq` to send it with.
    pub fn send(&mut self, item: T) -> u64 {
        let seq = self.next;
        self.next += 1;
        self.waiting.push_back((seq, item));
        seq
    }

    /// What `seq` was sent for; it stays owed when out of order.
    pub fn answered(&mut self, seq: u64) -> Result<T, OutOfOrder> {
        let oldest = self.waiting.front().map(|w| w.0);
        if oldest != Some(seq) {
            return Err(OutOfOrder { got: seq, oldest });
        }
        Ok(self.waiting.pop_front().unwrap().1)
    }

    pub fn oldest(&self) -> Option<(u64, &T)> {
        self.waiting.front().map(|(seq, item)| (*seq, item))
    }

    pub fn len(&self) -> usize {
        self.waiting.len()
    }

    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    /// The field or the host went away: no reply is coming.
    pub fn clear(&mut self) {
        self.waiting.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("TM-13")
    #[test]
    fn a_terminals_letter_is_taken_back_where_nothing_came_after_it() {
        let units = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        let mut cursor = CursorTracker::default();
        cursor.predict(1, 1);
        let mut posted = LastPosted::default();
        posted.landed(PostedCommit::new(None, &[], &units("j")), &cursor);
        let again = PostedCommit::new(None, &units("j"), &units("k"));
        let back = |posted: &LastPosted, composing, cursor: &CursorTracker| {
            posted.take_back(&again, false, true, composing, cursor, |_| Some(Vec::new()))
        };
        assert_eq!(back(&posted, false, &cursor), Some(Deletion { count: 1, in_code_points: true }));
        assert_eq!(back(&posted, true, &cursor), None, "a word being typed");
        cursor.predict(2, 2);
        assert_eq!(back(&posted, false, &cursor), None, "something typed since");
        posted.forget();
        assert_eq!(back(&posted, false, &cursor), None, "nothing put in");
    }

    #[test]
    fn replies_are_taken_in_the_order_sent_and_one_out_of_order_stays_owed() {
        let mut sent = Sent::default();
        assert_eq!(sent.send('a'), 1);
        assert_eq!(sent.send('b'), 2);
        assert_eq!(sent.answered(2), Err(OutOfOrder { got: 2, oldest: Some(1) }));
        assert_eq!(sent.len(), 2);
        assert_eq!(sent.answered(1), Ok('a'));
        assert_eq!(sent.oldest(), Some((2, &'b')));
        assert_eq!(sent.answered(2), Ok('b'));
        assert_eq!(sent.answered(3), Err(OutOfOrder { got: 3, oldest: None }));
        assert!(sent.is_empty());
    }
}

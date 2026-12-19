// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::retype::Match;
use super::{Action, CommitJournal, Context};
use crate::learn::{Commit, Habits};
use crate::text::Text;

/// How the journal reaches the record: the habits it writes and the simplifier host text is compared through.
pub struct Record<'a> {
    pub habits: &'a dyn Habits,
    pub simplify: &'a dyn Fn(&[u16]) -> Text,
}

/// `FieldJournal`: a session's [CommitJournal] tied to the learning record, dropped once the record was rewritten
/// or learning stopped. The Kotlin one's `undone` hook is [undone] while [tells]: a table drains it after each
/// call that settles; its `cleared` hook, handwriting's, is [clears].
#[derive(Default)]
pub struct FieldJournal {
    pub journal: CommitJournal,
    // the record writing the journal goes with: another means its entries may no longer be the record's
    rewrites: i64,
    /// Whether commits taken back as their text was deleted are kept in [undone].
    pub tells: bool,
    /// `undone`: the commits taken back as their text was deleted, oldest first.
    pub undone: Vec<Commit>,
    /// How many times it dropped all: the Kotlin one's `cleared` hook, which handwriting reads by count.
    pub clears: u64,
}

impl FieldJournal {
    fn now(&mut self, r: &Record) -> &mut CommitJournal {
        let now = r.habits.rewrites();
        if now != self.rewrites || !r.habits.learns() {
            self.clear();
        }
        self.rewrites = now;
        &mut self.journal
    }

    pub fn clear(&mut self) {
        self.journal.clear();
        self.clears += 1;
    }

    pub fn pending(&mut self, r: &Record) -> Vec<Commit> {
        self.now(r).pending()
    }

    pub fn settle(&mut self, r: &Record) {
        let habits = r.habits;
        let tells = self.tells;
        let mut undone = Vec::new();
        self.now(r).settle(&mut |c| {
            let done = undo(habits, c);
            if done && tells {
                undone.push(c.clone());
            }
            done
        });
        self.undone.extend(undone);
    }

    /// `before`: a context checks the field; anything else settles deletions, a Reset leaving the field unknown.
    pub fn before(&mut self, r: &Record, action: &Action, learning: bool) {
        if let Action::Context(c) = action {
            return self.told(r, c, learning);
        }
        self.settle(r);
        if *action == Action::Reset {
            self.unverify();
        }
    }

    pub fn backspace(&mut self, r: &Record) {
        self.now(r).backspace();
    }

    pub fn unverify(&mut self) {
        self.journal.unverify();
    }

    pub fn passed_on(&mut self, r: &Record) {
        self.settle(r);
        self.unverify();
    }

    /// `told`: the host's context checks what was written; the engine's own is what it wrote.
    pub fn told(&mut self, r: &Record, c: &Context, learning: bool) {
        if !learning {
            return self.clear();
        }
        if !c.host {
            return self.own_context(r, &c.before);
        }
        // a cleared field is empty, not the remembered text
        let before = if c.cleared { Text::new() } else { (r.simplify)(&c.before) };
        let after = c.after.as_ref().map(|a| (r.simplify)(a));
        self.now(r).context(&before, after.as_deref(), c.started, c.cleared, c.selected, c.said);
    }

    pub fn own_context(&mut self, r: &Record, before: &[u16]) {
        let before = (r.simplify)(before);
        self.now(r).own(&before);
    }

    /// `followed`: committed by a session over this one; kept only when [learning].
    pub fn followed(&mut self, r: &Record, text: &[u16], learning: bool, commit: Option<Commit>) {
        self.settle(r);
        if learning {
            let text = (r.simplify)(text);
            self.now(r).committed(&text, commit, 0, false);
        } else {
            self.clear();
        }
    }

    /// `committed`: [again] what it retyped of pending.
    pub fn committed(
        &mut self,
        r: &Record,
        text: &[u16],
        commit: Option<Commit>,
        learning: bool,
        again: Option<&Match>,
    ) {
        if learning {
            let text = (r.simplify)(text);
            let (n, on) = again.map_or((0, false), |m| (m.typed_again, m.goes_on));
            self.journal.committed(&text, commit, n, on);
        } else {
            self.clear();
        }
    }

    pub fn last_whole(&mut self, r: &Record, n: usize) -> Option<Vec<Text>> {
        self.now(r).last_whole(n)
    }

    /// `merge`: the merged commits taken back, last first.
    pub fn merge(&mut self, r: &Record, n: usize, text: &[u16], commit: Option<Commit>) {
        let text = (r.simplify)(text);
        let merged = self.now(r).merge(n, &text, commit);
        for c in merged.iter().rev().flatten() {
            undo(r.habits, c);
        }
    }

    /// `takeBack`: [commit] taken back now, its text left in the field.
    pub fn take_back(&mut self, r: &Record, commit: &Commit) -> bool {
        self.now(r).forgo(commit);
        undo(r.habits, commit)
    }

    /// `own`: written by the session on its own, journaled as any commit.
    pub fn own(&mut self, r: &Record, text: &[u16], commit: Option<Commit>) {
        let text = (r.simplify)(text);
        self.now(r).committed(&text, commit, 0, false);
    }
}

fn undo(habits: &dyn Habits, c: &Commit) -> bool {
    habits.learns() && habits.undo(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learn::record::kinds;
    use crate::learn::{Code, LearnLog, LogHabits, LogOptions, Off, Row, Words, habits::lock};
    use crate::text::u16s;
    use std::sync::{Arc, Mutex};

    struct Noon;

    impl crate::learn::clock::LearnClock for Noon {
        fn now(&self) -> i64 {
            1_792_461_600_000
        }
        fn offset(&self, _at: i64) -> i32 {
            0
        }
    }

    /// The journal over a record in memory, told which commits it took back, and a simplifier of 說話 alone.
    struct Field {
        journal: FieldJournal,
        log: Arc<Mutex<LearnLog>>,
        habits: Box<dyn Habits>,
    }

    fn simplify(t: &[u16]) -> Text {
        u16s(&String::from_utf16_lossy(t).replace('說', "说").replace('話', "话"))
    }

    impl Field {
        fn new() -> Self {
            let log = Arc::new(Mutex::new(LearnLog::new(None, Arc::new(Noon), LogOptions::default())));
            lock(&log).open();
            let habits = Box::new(LogHabits::new(log.clone(), Arc::new(|why| panic!("{why}"))));
            let mut f = Field { journal: FieldJournal { tells: true, ..FieldJournal::default() }, log, habits };
            f.with(|j, r| j.settle(r));
            f
        }

        fn with<T>(&mut self, act: impl FnOnce(&mut FieldJournal, &Record) -> T) -> T {
            act(&mut self.journal, &Record { habits: &*self.habits, simplify: &simplify })
        }

        // in the record, not yet in the field
        fn recorded(&self, text: &str) -> Commit {
            let words = Words::of(u16s(text), u16s("hao"));
            let row = Row {
                flags: Row::PICK | Row::WHOLE,
                code: Code::new(u16s(kinds::FULL), u16s("hao")),
                prev: Text::new(),
                words,
                how: Row::HOW_FIRST,
                origin: Row::DICTIONARY,
                shown: Text::new(),
            };
            self.habits.record(vec![row], &[]).expect("a commit")
        }

        fn commit(&mut self, text: &str) -> Commit {
            let c = self.recorded(text);
            self.with(|j, r| j.committed(r, &u16s(text), Some(c.clone()), true, None));
            c
        }

        fn told(&mut self, before: &str, host: bool, learning: bool) {
            let c = Context { host, ..Context::of(u16s(before)) };
            self.with(|j, r| j.told(r, &c, learning));
        }

        // [n] Backspaces, then the next action
        #[track_caller]
        fn deleting(&mut self, n: usize, takes_back: &[&Commit]) {
            self.with(|j, r| {
                for _ in 0..n {
                    j.backspace(r);
                }
                j.settle(r);
            });
            assert_eq!(self.journal.undone.iter().collect::<Vec<_>>(), takes_back);
        }
    }

    #[test]
    fn a_commit_deleted_whole_is_taken_back_at_the_next_action_and_waits() {
        let mut f = Field::new();
        let c = f.commit("好");
        f.with(|j, r| j.backspace(r));
        assert!(f.journal.undone.is_empty());
        f.deleting(0, &[&c]);
        assert_eq!(f.with(|j, r| j.pending(r)), [c]);
    }

    #[test]
    fn learning_turned_off_after_a_backspace_takes_nothing_back() {
        let mut f = Field::new();
        f.commit("好");
        f.with(|j, r| j.backspace(r));
        f.habits = Box::new(Off);
        let clears = f.journal.clears;
        f.deleting(0, &[]);
        assert!(f.journal.clears > clears);
    }

    #[test]
    fn a_record_rewritten_after_a_backspace_takes_nothing_back() {
        let mut f = Field::new();
        f.commit("好");
        f.with(|j, r| j.backspace(r));
        lock(&f.log).rewritten();
        f.deleting(0, &[]);
    }

    // a commit looks for no rewrite: one just before it drops that commit with what was before it
    #[test]
    fn after_a_rewrite_the_second_commit_is_kept() {
        let mut f = Field::new();
        lock(&f.log).rewritten();
        f.commit("好");
        f.deleting(1, &[]);
        let d = f.commit("好");
        f.deleting(1, &[&d]);
    }

    #[test]
    fn a_passwords_context_keeps_nothing() {
        let mut f = Field::new();
        f.commit("好");
        f.told("好", true, false);
        f.deleting(1, &[]);
    }

    #[test]
    fn a_commit_where_nothing_is_learned_keeps_nothing() {
        let mut f = Field::new();
        f.commit("好");
        f.with(|j, r| j.committed(r, &u16s("的"), None, false, None));
        f.deleting(1, &[]);
        // nor with no record to learn into
        let mut f = Field { journal: FieldJournal::default(), habits: Box::new(Off), ..Field::new() };
        f.with(|j, r| j.committed(r, &u16s("好"), None, true, None));
        assert!(f.with(|j, r| j.last_whole(r, 1)).is_none());
    }

    // a glide's word held back
    #[test]
    fn a_word_the_engine_wrote_on_its_own_fits_its_own_context() {
        let mut f = Field::new();
        let c = f.commit("好");
        f.with(|j, r| j.own(r, &u16s("的"), None));
        f.told("好的", false, true);
        assert!(f.journal.journal.verified());
        f.deleting(2, &[&c]);
    }

    #[test]
    fn the_engines_own_context_of_what_it_never_wrote_leaves_the_field_unknown() {
        let mut f = Field::new();
        f.commit("好");
        f.told("好的", false, true);
        assert!(!f.journal.journal.verified());
        f.deleting(1, &[]);
    }

    #[test]
    fn a_key_passed_on_leaves_the_field_unknown() {
        let mut f = Field::new();
        f.commit("好");
        f.with(|j, r| j.passed_on(r));
        f.deleting(1, &[]);
    }

    // the host's read of a traditional field, and the engine's own
    #[test]
    fn a_traditional_field_is_compared_simplified() {
        for host in [true, false] {
            let mut f = Field::new();
            let c = f.commit("說話");
            f.told("說話", host, true);
            assert!(f.journal.journal.verified());
            f.deleting(2, &[&c]);
        }
    }

    // the cursor put back before 話
    #[test]
    fn traditional_text_after_the_cursor_is_compared_simplified() {
        let mut f = Field::new();
        let after = |t: &str| Some(u16s(t));
        let empty = Context { host: true, started: true, after: after("說"), ..Context::of(Text::new()) };
        f.with(|j, r| j.told(r, &empty, true));
        let c = f.commit("好");
        f.commit("話");
        let back = Context { host: true, after: after("話說"), ..Context::of(u16s("好")) };
        f.with(|j, r| j.told(r, &back, true));
        f.deleting(1, &[&c]);
    }

    #[test]
    fn a_word_written_by_a_session_over_this_one_is_taken_back_only_with_its_commit() {
        let mut f = Field::new();
        f.with(|j, r| j.followed(r, &u16s("好"), true, None));
        f.deleting(1, &[]);
        let c = f.recorded("好");
        f.with(|j, r| j.followed(r, &u16s("好"), true, Some(c.clone())));
        f.deleting(1, &[&c]);
    }
}

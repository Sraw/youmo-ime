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
/// or learning stopped; handwriting sees that by [clears](Self::clears).
#[derive(Default)]
pub struct FieldJournal {
    pub journal: CommitJournal,
    // the record writing the journal goes with: another means its entries may no longer be the record's
    rewrites: i64,
    /// How many times it dropped all.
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
        self.now(r).settle(&mut |all| if habits.learns() { habits.undo_all(all) } else { vec![false; all.len()] });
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
        // not known to be there still, where the app shows no text
        let before = if c.cleared { Text::new() } else { (r.simplify)(&c.before[c.read_to..]) };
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

    /// `own`: written by the session on its own, journaled as any commit.
    pub fn own(&mut self, r: &Record, text: &[u16], commit: Option<Commit>) {
        let text = (r.simplify)(text);
        self.now(r).committed(&text, commit, 0, false);
    }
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

    /// The journal over a record in memory, and a simplifier of 說話 alone.
    struct Field {
        journal: FieldJournal,
        log: Arc<Mutex<LearnLog>>,
        habits: Box<dyn Habits>,
    }

    fn code() -> Code {
        Code::new(u16s(kinds::FULL), u16s("hao"))
    }

    fn simplify(t: &[u16]) -> Text {
        u16s(&String::from_utf16_lossy(t).replace('說', "说").replace('話', "话"))
    }

    impl Field {
        fn new() -> Self {
            let log = Arc::new(Mutex::new(LearnLog::new(None, Arc::new(Noon), LogOptions::default())));
            lock(&log).open();
            let habits = Box::new(LogHabits::new(log.clone(), Arc::new(|why| panic!("{why}"))));
            let mut f = Field { journal: FieldJournal::default(), log, habits };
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
                code: code(),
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

        // how often the record has each of the texts these tests write
        fn recorded_uses(&self) -> Vec<(&'static str, i32)> {
            let record = LogHabits::new(self.log.clone(), Arc::new(|why| panic!("{why}")));
            let uses = |t| record.uses(&code(), &Words::of(u16s(t), u16s("hao")));
            ["好", "話", "說話"].map(|t| (t, uses(t))).to_vec()
        }

        // [n] Backspaces, then the next action: the texts the record lost
        #[track_caller]
        fn deleting(&mut self, n: usize, takes_back: &[&str]) {
            let before = self.recorded_uses();
            self.with(|j, r| {
                for _ in 0..n {
                    j.backspace(r);
                }
                j.settle(r);
            });
            let after = self.recorded_uses();
            let lost: Vec<&str> = before.iter().zip(&after).filter(|(b, a)| a.1 < b.1).map(|(b, _)| b.0).collect();
            assert_eq!(lost, takes_back);
        }
    }

    #[test]
    fn a_commit_deleted_whole_is_taken_back_at_the_next_action_and_waits() {
        let mut f = Field::new();
        let c = f.commit("好");
        f.with(|j, r| j.backspace(r));
        f.deleting(0, &["好"]);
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
        f.commit("好");
        f.deleting(1, &["好"]);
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
        let clears = f.journal.clears;
        f.deleting(0, &[]);
        assert!(f.journal.clears > clears);
    }

    // a glide's word held back
    #[test]
    fn a_word_the_engine_wrote_on_its_own_fits_its_own_context() {
        let mut f = Field::new();
        f.commit("好");
        f.with(|j, r| j.own(r, &u16s("的"), None));
        f.told("好的", false, true);
        assert!(f.journal.journal.verified());
        f.deleting(2, &["好"]);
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
            f.commit("說話");
            f.told("說話", host, true);
            assert!(f.journal.journal.verified());
            f.deleting(2, &["說話"]);
        }
    }

    // the cursor put back before 話
    #[test]
    fn traditional_text_after_the_cursor_is_compared_simplified() {
        let mut f = Field::new();
        let after = |t: &str| Some(u16s(t));
        let empty = Context { host: true, started: true, after: after("說"), ..Context::of(Text::new()) };
        f.with(|j, r| j.told(r, &empty, true));
        f.commit("好");
        f.commit("話");
        let back = Context { host: true, after: after("話說"), ..Context::of(u16s("好")) };
        f.with(|j, r| j.told(r, &back, true));
        f.deleting(1, &["好"]);
    }

    #[test]
    fn a_word_written_by_a_session_over_this_one_is_taken_back_only_with_its_commit() {
        let mut f = Field::new();
        f.with(|j, r| j.followed(r, &u16s("好"), true, None));
        f.deleting(1, &[]);
        let c = f.recorded("好");
        f.with(|j, r| j.followed(r, &u16s("好"), true, Some(c)));
        f.deleting(1, &["好"]);
    }
}

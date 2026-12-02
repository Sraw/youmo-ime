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

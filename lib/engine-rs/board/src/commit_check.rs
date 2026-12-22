// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Whether a commit went into the field, keeping what did not for the user to write again (ime-core's `CommitCheck`).
//! A WebView that lost focus with the keyboard still up takes every write and does nothing, telling no one. So a
//! commit has landed when the editor reports the cursor where it was to leave it; else at [CommitCheck::judge] the text
//! before the cursor is read again, and unchanged means nothing went in. Anything unclear counts as landed.
//!
//! Asked only of fields that say where their cursor is (one with no Editable reads back empty either way). The read
//! before a commit is a binder round trip to the app's main thread, so it is skipped where a landed commit left the
//! text known. A field that uses the text and restores its buffer in the same batch (a terminal) would look dropped,
//! so a read right after the commit tells it apart.
//!
//! Kotlin's clock is passed in as `now` (ms, the service handler's clock).

use crate::editor::Editor;
use crate::text::is_low_surrogate;

// commits no report has come after: the text before the cursor before the first, when, what they committed, the
// cursor they were to leave (-1 if not known) and whether a read right after showed it
struct Waiting {
    before: Vec<u16>,
    text: Vec<u16>,
    since: i64,
    at: i32,
    seen: bool,
}

struct Known {
    at: i32,
    text: Vec<u16>,
}

/// What [CommitCheck::changed] is told: `to_write`, the end of the wait (None: nothing waits) and the kept text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub to_write: bool,
    pub wait_until: Option<i64>,
    pub kept: Vec<u16>,
}

#[derive(Default)]
pub struct CommitCheck {
    on: bool,
    /// Told as [CommitCheck::kept] changes, as a commit starts to wait, and as a wait ends while `to_write`; with the
    /// state as it was then, since what listens cannot read it back while this is borrowed.
    pub changed: Option<Box<dyn FnMut(Told)>>,
    kept: Vec<u16>,
    /// Asked to write the kept text while a commit waited: written as that wait ends, to keep the typing order.
    pub to_write: bool,
    waiting: Option<Waiting>,
    known: Option<Known>,
    // read from the editor, not `known`: the commit after it is read right after too
    read: bool,
}

fn take_last(s: &[u16], n: usize) -> &[u16] {
    &s[s.len().saturating_sub(n)..]
}

impl CommitCheck {
    pub const READ: i32 = 32;

    pub const WAIT_MS: i64 = 800;

    /// A few sentences typed into a dead field, while a misjudged one is not given back more than this.
    pub const KEPT_MAX: usize = 256;

    pub fn on(&self) -> bool {
        self.on
    }

    /// False: nothing is read and nothing kept.
    pub fn set_on(&mut self, value: bool) {
        self.on = value;
        if !value {
            self.known = None;
            self.ended();
        }
    }

    pub fn kept(&self) -> &[u16] {
        &self.kept
    }

    fn set_kept(&mut self, value: Vec<u16>) {
        if self.kept == value {
            return;
        }
        self.kept = value;
        self.tell();
    }

    fn tell(&mut self) {
        if self.changed.is_none() {
            return;
        }
        let told = self.told();
        if let Some(changed) = &mut self.changed {
            changed(told);
        }
    }

    pub fn told(&self) -> Told {
        Told {
            to_write: self.to_write,
            wait_until: self.waiting.as_ref().map(|w| w.since + Self::WAIT_MS),
            kept: self.kept.clone(),
        }
    }

    pub fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }

    pub fn waiting_len(&self) -> usize {
        self.waiting.as_ref().map_or(0, |w| w.text.len())
    }

    /// Timed from the waiting commit itself: the service's timer may have been set for an earlier one.
    pub fn wait_left(&self, now: i64) -> i64 {
        self.waiting.as_ref().map_or(0, |w| (w.since + Self::WAIT_MS - now).max(0))
    }

    /// None where not checked; not read where it is known (the cursor at `at`, nothing composing: `plain`).
    pub fn before(&mut self, editor: &mut impl Editor, text: &[u16], at: i32, plain: bool) -> Option<Vec<u16>> {
        self.read = false;
        if !self.on || text.is_empty() || self.waiting.is_some() {
            return None;
        }
        if let Some(k) = &self.known {
            if plain && k.at == at {
                return Some(k.text.clone());
            }
        }
        self.read = true;
        editor.text_before_cursor(Self::READ)
    }

    /// `at`: the cursor after a plain insertion, -1 otherwise. A commit while another waits is judged with it.
    pub fn committed(&mut self, editor: &mut impl Editor, text: &[u16], before: Option<&[u16]>, at: i32, now: i64) {
        if !self.on || text.is_empty() {
            return;
        }
        if let Some(w) = &mut self.waiting {
            w.text.extend_from_slice(text);
            w.at = if w.at >= 0 { at } else { -1 };
            return;
        }
        self.known = None;
        // an editor that would not say what is before the cursor is not one to judge
        let Some(was) = before else { return };
        // where it was known, the field has shown before that it takes what is written: no read
        let seen = self.read && editor.text_before_cursor(Self::READ).is_some_and(|t| t != was);
        self.read = false;
        self.waiting = Some(Waiting { before: was.to_vec(), text: text.to_vec(), since: now, at, seen });
        self.tell();
    }

    /// What waited went in, and what was kept before is no longer asked for: the user typed on.
    pub fn reported(&mut self) {
        let Some(landed) = self.waiting.take() else { return };
        // an editor capping the read shorter than asked: not known there, read next time
        let whole =
            landed.before.len() as i64 >= i64::from(Self::READ).min(i64::from(landed.at) - landed.text.len() as i64);
        self.known = (landed.at >= 0 && whole).then(|| {
            let all = [landed.before, landed.text].concat();
            Known { at: landed.at, text: take_last(&all, Self::READ as usize).to_vec() }
        });
        if !self.to_write {
            self.set_kept(Vec::new());
        }
        self.ended();
    }

    /// Something other than this commit changed the field or cursor: what waits is not judged; the next commit waits
    /// on its own.
    pub fn moved(&mut self) {
        self.known = None;
        self.ended();
    }

    fn ended(&mut self) {
        self.waiting = None;
        if self.to_write {
            self.tell();
        }
    }

    /// The wait is up with no report: read again. True when nothing went in, the text now kept.
    pub fn judge(&mut self, editor: &mut impl Editor) -> bool {
        let Some(asked) = self.waiting.take() else { return false };
        self.known = None;
        // in the field right after the write: used, though the field may since have put its text back as it was
        if asked.seen {
            if !self.to_write {
                self.set_kept(Vec::new());
            }
            return false;
        }
        // the same text, and not already ending in what was committed (哈 after a row of 哈): nothing went in.
        // Unreadable now: nothing known of this commit
        let Some(now) = editor.text_before_cursor(Self::READ) else { return false };
        if now != asked.before || asked.before.ends_with(take_last(&asked.text, Self::READ as usize)) {
            if !self.to_write {
                self.set_kept(Vec::new());
            }
            return false;
        }
        self.keep(&asked.text);
        true
    }

    /// `text`, known not to have gone in, after what is kept.
    pub fn keep(&mut self, text: &[u16]) {
        let all = [self.kept.as_slice(), text].concat();
        let mut from = all.len().saturating_sub(Self::KEPT_MAX);
        if from > 0 && is_low_surrogate(all[from]) {
            from += 1;
        }
        self.set_kept(all[from..].to_vec());
    }

    /// The last [units] of what waits are asked for no longer.
    pub fn drop_last(&mut self, units: usize) {
        self.known = None;
        if let Some(w) = &mut self.waiting {
            w.text.truncate(w.text.len().saturating_sub(units));
        }
        self.waiting.take_if(|w| w.text.is_empty());
    }

    /// Whether what waits ends in the text before it: gone in, it reads as before from there on.
    pub fn ends_as_before(&self) -> bool {
        self.waiting.as_ref().is_some_and(|w| w.text.ends_with(&w.before))
    }

    /// Whether [now], the field's text, says that nothing of what waits went in; None where nothing waits.
    pub fn unchanged(&self, now: &[u16]) -> Option<bool> {
        self.waiting.as_ref().map(|w| {
            take_last(now, Self::READ as usize) == w.before
                && !w.before.ends_with(take_last(&w.text, Self::READ as usize))
        })
    }

    /// Whether [CommitCheck::before] would read the editor for a plain commit at `at`.
    pub fn asks(&self, at: i32) -> bool {
        self.on && self.waiting.is_none() && self.known.as_ref().is_none_or(|k| k.at != at)
    }

    /// No longer kept, unless that commit does not go in either.
    pub fn take(&mut self) -> Vec<u16> {
        let kept = self.kept.clone();
        self.to_write = false;
        self.set_kept(Vec::new());
        kept
    }

    pub fn forget(&mut self) {
        self.waiting = None;
        self.known = None;
        self.to_write = false;
        self.set_kept(Vec::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeEditor;

    // @Uat("LC-36")
    #[test]
    fn no_more_than_the_last_units_are_kept_and_no_pair_is_cut() {
        let units = |t: String| t.encode_utf16().collect::<Vec<u16>>();
        let mut deaf = FakeEditor::new(&[], 0, false);
        let mut check = CommitCheck::default();
        check.set_on(true);
        let typed = [units("😀".repeat(100)), units(format!("x{}", "😀".repeat(100)))];
        for text in &typed {
            let before = check.before(&mut deaf, text, 0, true);
            check.committed(&mut deaf, text, before.as_deref(), -1, 0);
            assert!(check.judge(&mut deaf));
        }
        let all = typed.concat();
        assert_eq!(check.told().kept, all[all.len() - (CommitCheck::KEPT_MAX - 1)..]);
    }
}

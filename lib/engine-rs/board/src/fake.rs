// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! An editor for tests (ime-core's testFixtures `FakeEditor`, held to it line by line by parity/editing): a
//! [FieldModel] recording its calls and who wrote what.

use crate::cursor::CursorRange;
use crate::editor::Editor;
use crate::field_model::FieldModel;

/// [FakeEditor::owners]: a code unit the app put there (the initial text too).
pub const APP: u8 = b'a';
/// [FakeEditor::owners]: a code unit the input method's calls put there.
pub const KEYBOARD: u8 = b'k';

/// The app's rewrite after each commit and composing text (an `InputFilter`); spans kept, cut to the new length.
pub type Rewriter = Box<dyn Fn(&[u16]) -> Vec<u16>>;

/// Whether a commit of this text fails.
pub type CommitFails = Box<dyn Fn(&[u16]) -> bool>;

pub struct FakeEditor {
    field: FieldModel,
    /// False models no connection: every call dropped, a read `None`, still recorded.
    pub available: bool,
    /// Reads answer, writes are dropped and still return true: a WebView that lost focus while the keyboard stayed up.
    pub drops_writes: bool,
    /// How much text before the cursor this editor reveals; `None` reveals none.
    pub reveal_limit: Option<i32>,
    owner: Vec<u8>,
    /// Every call made on this editor, in order, as Kotlin's `FakeEditor` words it.
    pub calls: Vec<Vec<u16>>,
    batch_depth: i32,
    max_batch_depth: i32,
    pub rewriter: Option<Rewriter>,
    /// Whether the editor gives its composing region at once.
    pub snapshots: bool,
    /// Whether a commit of this text fails, as a binder call too big for the editor's buffer.
    pub commit_fails: CommitFails,
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn call(name: &str, text: Option<&[u16]>, rest: &str) -> Vec<u16> {
    let mut c = units(name);
    c.push(u16::from(b'('));
    if let Some(t) = text {
        c.extend_from_slice(t);
    }
    c.extend(units(rest));
    c.push(u16::from(b')'));
    c
}

impl FakeEditor {
    pub fn new(initial: &[u16], cursor: i32, reselects_zero_after_insert: bool) -> Self {
        FakeEditor {
            field: FieldModel::new(initial, cursor, reselects_zero_after_insert),
            available: true,
            drops_writes: false,
            reveal_limit: Some(i32::MAX),
            owner: vec![APP; initial.len()],
            calls: Vec::new(),
            batch_depth: 0,
            max_batch_depth: 0,
            rewriter: None,
            snapshots: false,
            commit_fails: Box::new(|_| false),
        }
    }

    /// At the end of `initial`, as Kotlin's default.
    pub fn with_text(initial: &str) -> Self {
        let text = units(initial);
        let end = text.len() as i32;
        Self::new(&text, end, true)
    }

    pub fn text(&self) -> &[u16] {
        self.field.text()
    }

    /// Who put each code unit there, [APP] or [KEYBOARD].
    pub fn owners(&self) -> &[u8] {
        &self.owner
    }

    /// Anchor and focus, as set; `start > end` is possible.
    pub fn selection(&self) -> (i32, i32) {
        self.field.selection()
    }

    /// `(-1, -1)` when there is none; always `start <= end`.
    pub fn composing(&self) -> (i32, i32) {
        self.field.composing()
    }

    pub fn batch_depth(&self) -> i32 {
        self.batch_depth
    }

    pub fn max_batch_depth(&self) -> i32 {
        self.max_batch_depth
    }

    /// [FieldModel::set_text]; not recorded, as the rest the app does.
    pub fn app_sets_text(&mut self, text: &[u16]) {
        self.owner = vec![APP; text.len()];
        self.field.set_text(text);
    }

    /// [FieldModel::app_replace].
    pub fn app_replace(&mut self, from: i32, to: i32, text: &[u16]) {
        self.owner.splice(from as usize..to as usize, std::iter::repeat_n(APP, text.len()));
        self.field.app_replace(from, to, text);
    }

    /// The app's: the composing span dropped, the text kept.
    pub fn app_drop_span(&mut self) {
        self.field.finish_composing();
    }

    /// The user or the app moves the selection, which the keyboard then hears about.
    pub fn report_selection(&mut self, start: i32, end: i32) {
        self.field.select(start, end);
    }

    /// Owners are kept by position, so this fits a rewriter that only changes the tail.
    fn rewrite(&mut self) {
        let Some(r) = &self.rewriter else { return };
        let new = r(self.field.text());
        self.owner.truncate(new.len());
        self.owner.resize(new.len(), APP);
        self.field.rewrite(new);
    }

    fn put(&mut self, text: &[u16], new_cursor_position: i32, composing: bool) {
        let over = self.field.put(text, new_cursor_position, composing);
        self.owner.splice(over, std::iter::repeat_n(KEYBOARD, text.len()));
        self.rewrite();
    }
}

impl Editor for FakeEditor {
    fn is_available(&self) -> bool {
        self.available
    }

    fn commit_text(&mut self, text: &[u16], new_cursor_position: i32) -> bool {
        self.calls.push(call("commitText", Some(text), &format!(", {new_cursor_position}")));
        if !self.available || (self.commit_fails)(text) {
            return false;
        }
        if self.drops_writes {
            return true;
        }
        self.put(text, new_cursor_position, false);
        true
    }

    /// Styling spans are not modelled: only the text lands in the buffer.
    fn set_composing_text(&mut self, text: &[u16], new_cursor_position: i32) {
        self.calls.push(call("setComposingText", Some(text), &format!(", {new_cursor_position}")));
        if !self.available || self.drops_writes {
            return;
        }
        self.put(text, new_cursor_position, true);
    }

    fn set_selection(&mut self, start: i32, end: i32) {
        self.calls.push(call("setSelection", None, &format!("{start}, {end}")));
        if !self.available || self.drops_writes {
            return;
        }
        self.field.set_selection(start, end);
    }

    fn finish_composing_text(&mut self) {
        self.calls.push(call("finishComposingText", None, ""));
        if !self.available || self.drops_writes {
            return;
        }
        self.field.finish_composing();
    }

    fn set_composing_region(&mut self, start: i32, end: i32) {
        self.calls.push(call("setComposingRegion", None, &format!("{start}, {end}")));
        if !self.available || self.drops_writes {
            return;
        }
        self.field.set_composing_region(start, end);
    }

    fn text_before_cursor(&mut self, length: i32) -> Option<Vec<u16>> {
        self.calls.push(call("textBeforeCursor", None, &length.to_string()));
        if !self.available {
            return None;
        }
        let limit = self.reveal_limit?;
        Some(self.field.before_cursor(length.min(limit)).to_vec())
    }

    fn text_after_cursor(&mut self, length: i32) -> Option<Vec<u16>> {
        self.calls.push(call("textAfterCursor", None, &length.to_string()));
        if !self.available {
            return None;
        }
        let limit = self.reveal_limit?;
        Some(self.field.after_cursor(length.min(limit)).to_vec())
    }

    fn delete_surrounding_text(&mut self, before: i32, after: i32, in_code_points: bool) {
        self.calls.push(call(
            "deleteSurroundingText",
            None,
            &format!("{before}, {after}, inCodePoints={in_code_points}"),
        ));
        if !self.available || self.drops_writes {
            return;
        }
        if let Some([before, after]) = self.field.delete_around(before, after, in_code_points) {
            self.owner.drain(after);
            self.owner.drain(before);
        }
    }

    fn begin_batch(&mut self) {
        self.batch_depth += 1;
        self.max_batch_depth = self.max_batch_depth.max(self.batch_depth);
        self.calls.push(call("beginBatchEdit", None, ""));
    }

    fn end_batch(&mut self) {
        self.calls.push(call("endBatchEdit", None, ""));
        self.batch_depth -= 1;
    }

    fn composing_region(&mut self) -> Option<CursorRange> {
        if !self.snapshots {
            return None;
        }
        self.calls.push(call("composingRegion", None, ""));
        let (start, end) = self.field.composing();
        Some(CursorRange::new(start, end))
    }
}

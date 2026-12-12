// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! An editor for tests (ime-core's testFixtures `FakeEditor`, held to it line by line by parity/editing): AOSP's
//! `BaseInputConnection` over an `Editable`, recording its calls.

use crate::cursor::CursorRange;
use crate::editor::Editor;
use crate::text::{is_high_surrogate, is_low_surrogate};

/// [FakeEditor::owners]: a code unit the app put there (the initial text too).
pub const APP: u8 = b'a';
/// [FakeEditor::owners]: a code unit the input method's calls put there.
pub const KEYBOARD: u8 = b'k';

/// The app's rewrite after each commit and composing text (an `InputFilter`); spans kept, cut to the new length.
pub type Rewriter = Box<dyn Fn(&[u16]) -> Vec<u16>>;

/// Whether a commit of this text fails.
pub type CommitFails = Box<dyn Fn(&[u16]) -> bool>;

pub struct FakeEditor {
    /// `commit_text`/`set_composing_text` clamp the cursor into the old text and carry it; API 35 (not 29) then puts it
    /// back before the new text for a `new_cursor_position` of 0 at a collapsed cursor.
    reselects_zero_after_insert: bool,
    /// False models no connection: every call dropped, a read `None`, still recorded.
    pub available: bool,
    /// Reads answer, writes are dropped and still return true: a WebView that lost focus while the keyboard stayed up.
    pub drops_writes: bool,
    /// How much text before the cursor this editor reveals; `None` reveals none.
    pub reveal_limit: Option<i32>,
    buffer: Vec<u16>,
    owner: Vec<u8>,
    selection_start: i32,
    selection_end: i32,
    composing_start: i32,
    composing_end: i32,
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
            reselects_zero_after_insert,
            available: true,
            drops_writes: false,
            reveal_limit: Some(i32::MAX),
            buffer: initial.to_vec(),
            owner: vec![APP; initial.len()],
            selection_start: cursor,
            selection_end: cursor,
            composing_start: -1,
            composing_end: -1,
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
        &self.buffer
    }

    /// Who put each code unit there, [APP] or [KEYBOARD].
    pub fn owners(&self) -> &[u8] {
        &self.owner
    }

    /// Anchor and focus, as set; `start > end` is possible.
    pub fn selection(&self) -> (i32, i32) {
        (self.selection_start, self.selection_end)
    }

    /// `(-1, -1)` when there is none; always `start <= end`.
    pub fn composing(&self) -> (i32, i32) {
        (self.composing_start, self.composing_end)
    }

    pub fn batch_depth(&self) -> i32 {
        self.batch_depth
    }

    pub fn max_batch_depth(&self) -> i32 {
        self.max_batch_depth
    }

    fn len(&self) -> i32 {
        self.buffer.len() as i32
    }

    fn has_composing(&self) -> bool {
        self.composing_start >= 0 && self.composing_end >= 0
    }

    fn clear_composing(&mut self) {
        self.composing_start = -1;
        self.composing_end = -1;
    }

    fn replace(&mut self, from: i32, to: i32, text: &[u16], by: u8) {
        let (from, to) = (from as usize, to as usize);
        self.buffer.splice(from..to, text.iter().copied());
        self.owner.splice(from..to, std::iter::repeat_n(by, text.len()));
    }

    /// The app sets the whole text (as `TextView.setText`), cursor at its end, no composing span; not recorded.
    pub fn app_sets_text(&mut self, text: &[u16]) {
        self.buffer = text.to_vec();
        self.owner = vec![APP; text.len()];
        self.selection_start = text.len() as i32;
        self.selection_end = text.len() as i32;
        self.clear_composing();
    }

    /// The app's own edit of `from..to`, moving spans as an `Editable`'s `replace` does; not recorded.
    pub fn app_replace(&mut self, from: i32, to: i32, text: &[u16]) {
        let length = text.len() as i32;
        self.replace(from, to, text, APP);
        let moved = |p: i32| {
            if (from + 1..to).contains(&p) {
                from + (p - from) * length / (to - from)
            } else {
                shift(p, from, to, length)
            }
        };
        self.selection_start = moved(self.selection_start);
        self.selection_end = moved(self.selection_end);
        if !self.has_composing() {
            return;
        }
        let a = if self.composing_start < from {
            self.composing_start
        } else if self.composing_start <= to {
            from + length
        } else {
            self.composing_start - (to - from) + length
        };
        let b = if self.composing_end <= from {
            self.composing_end
        } else if self.composing_end < to {
            from
        } else {
            self.composing_end - (to - from) + length
        };
        if a < b {
            self.composing_start = a;
            self.composing_end = b;
        } else {
            self.clear_composing();
        }
    }

    /// The app's: the composing span dropped, the text kept.
    pub fn app_drop_span(&mut self) {
        self.clear_composing();
    }

    /// The user or the app moves the selection, which the keyboard then hears about.
    pub fn report_selection(&mut self, start: i32, end: i32) {
        self.selection_start = start;
        self.selection_end = end;
    }

    /// Owners are kept by position, so this fits a rewriter that only changes the tail.
    fn rewrite(&mut self) {
        let Some(r) = &self.rewriter else { return };
        let new = r(&self.buffer);
        let n = new.len();
        self.buffer = new;
        self.owner.truncate(n);
        self.owner.resize(n, APP);
        self.selection_start = self.selection_start.min(n as i32);
        self.selection_end = self.selection_end.min(n as i32);
        if self.has_composing() {
            self.composing_end = self.composing_end.min(n as i32);
            if self.composing_start >= self.composing_end {
                self.clear_composing();
            }
        }
    }

    /// `BaseInputConnection.replaceText`, shared by commit and composing text.
    fn replace_text(&mut self, text: &[u16], new_cursor_position: i32, composing: bool) {
        let (a, b) = if self.has_composing() {
            let r = (self.composing_start, self.composing_end);
            self.clear_composing();
            r
        } else {
            let (a, b) = (self.selection_start.max(0), self.selection_end.max(0));
            if b < a { (b, a) } else { (a, b) }
        };
        let c = (if new_cursor_position > 0 { new_cursor_position + b - 1 } else { new_cursor_position + a })
            .clamp(0, self.len());
        let length = text.len() as i32;
        let mut cursor = shift(c, a, b, length);
        self.replace(a, b, text, KEYBOARD);
        if self.reselects_zero_after_insert && new_cursor_position == 0 && a == b {
            cursor = c;
        }
        self.selection_start = cursor;
        self.selection_end = cursor;
        if composing && !text.is_empty() {
            self.composing_start = a;
            self.composing_end = a + length;
        }
    }

    fn code_points_backward(&self, from: i32, count: i32) -> Option<i32> {
        let mut i = from as usize;
        for _ in 0..count.max(0) {
            if i == 0 {
                return Some(0);
            }
            let c = self.buffer[i - 1];
            i -= if is_low_surrogate(c) {
                if i < 2 || !is_high_surrogate(self.buffer[i - 2]) {
                    return None;
                }
                2
            } else {
                if is_high_surrogate(c) {
                    return None;
                }
                1
            };
        }
        Some(i as i32)
    }

    fn code_points_forward(&self, from: i32, count: i32) -> Option<i32> {
        let mut i = from as usize;
        for _ in 0..count.max(0) {
            if i == self.buffer.len() {
                return Some(i as i32);
            }
            let c = self.buffer[i];
            i += if is_high_surrogate(c) {
                if i + 1 >= self.buffer.len() || !is_low_surrogate(self.buffer[i + 1]) {
                    return None;
                }
                2
            } else {
                if is_low_surrogate(c) {
                    return None;
                }
                1
            };
        }
        Some(i as i32)
    }
}

/// Where a cursor at `p` lands after `from..to` is replaced by `length` units, as `Editable` spans move.
fn shift(p: i32, from: i32, to: i32, length: i32) -> i32 {
    if p < from {
        p
    } else if p > to {
        p - (to - from) + length
    } else if p == from && from != to {
        // a point at the very start of a replaced range stays put
        p
    } else {
        from + length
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
        self.replace_text(text, new_cursor_position, false);
        self.rewrite();
        true
    }

    /// Styling spans are not modelled: only the text lands in the buffer.
    fn set_composing_text(&mut self, text: &[u16], new_cursor_position: i32) {
        self.calls.push(call("setComposingText", Some(text), &format!(", {new_cursor_position}")));
        if !self.available || self.drops_writes {
            return;
        }
        self.replace_text(text, new_cursor_position, true);
        self.rewrite();
    }

    /// Out-of-range positions are ignored, not clamped, as `BaseInputConnection` does.
    fn set_selection(&mut self, start: i32, end: i32) {
        self.calls.push(call("setSelection", None, &format!("{start}, {end}")));
        if !self.available || self.drops_writes {
            return;
        }
        let length = self.len();
        if !(0..=length).contains(&start) || !(0..=length).contains(&end) {
            return;
        }
        self.selection_start = start;
        self.selection_end = end;
    }

    fn finish_composing_text(&mut self) {
        self.calls.push(call("finishComposingText", None, ""));
        if !self.available || self.drops_writes {
            return;
        }
        self.clear_composing();
    }

    /// Clamped into the text and ordered; an empty region means none.
    fn set_composing_region(&mut self, start: i32, end: i32) {
        self.calls.push(call("setComposingRegion", None, &format!("{start}, {end}")));
        if !self.available || self.drops_writes {
            return;
        }
        let length = self.len();
        let a = start.min(end).clamp(0, length);
        let b = start.max(end).clamp(0, length);
        self.clear_composing();
        if a != b {
            self.composing_start = a;
            self.composing_end = b;
        }
    }

    fn text_before_cursor(&mut self, length: i32) -> Option<Vec<u16>> {
        self.calls.push(call("textBeforeCursor", None, &length.to_string()));
        if !self.available {
            return None;
        }
        let limit = self.reveal_limit?;
        let a = self.selection_start.min(self.selection_end);
        if a <= 0 {
            return Some(Vec::new());
        }
        let n = length.min(limit).min(a);
        Some(self.buffer[(a - n) as usize..a as usize].to_vec())
    }

    fn text_after_cursor(&mut self, length: i32) -> Option<Vec<u16>> {
        self.calls.push(call("textAfterCursor", None, &length.to_string()));
        if !self.available {
            return None;
        }
        let limit = self.reveal_limit?;
        let b = self.selection_start.max(self.selection_end);
        let n = length.min(limit).min(self.len() - b).max(0);
        Some(self.buffer[b as usize..(b + n) as usize].to_vec())
    }

    /// Deletes around the selection widened to the composing region, so composing text is never deleted.
    fn delete_surrounding_text(&mut self, before: i32, after: i32, in_code_points: bool) {
        self.calls.push(call(
            "deleteSurroundingText",
            None,
            &format!("{before}, {after}, inCodePoints={in_code_points}"),
        ));
        if !self.available || self.drops_writes {
            return;
        }
        let mut a = self.selection_start.min(self.selection_end);
        let mut b = self.selection_start.max(self.selection_end);
        if self.has_composing() {
            a = a.min(self.composing_start);
            b = b.max(self.composing_end);
        }
        let (start, end) = if in_code_points {
            // an unpaired surrogate in the way makes the real call delete nothing at all
            let Some(start) = self.code_points_backward(a, before) else { return };
            let Some(end) = self.code_points_forward(b, after) else { return };
            (start, end)
        } else {
            (if before > 0 { (a - before).max(0) } else { a }, if after > 0 { (b + after).min(self.len()) } else { b })
        };
        self.replace(b, end, &[], APP);
        self.replace(start, a, &[], APP);
        let removed = a - start;
        let moved = |p: i32| if p >= a { p - removed } else { p };
        self.selection_start = moved(self.selection_start);
        self.selection_end = moved(self.selection_end);
        if self.has_composing() {
            self.composing_start = moved(self.composing_start);
            self.composing_end = moved(self.composing_end);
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
        Some(CursorRange::new(self.composing_start, self.composing_end))
    }
}

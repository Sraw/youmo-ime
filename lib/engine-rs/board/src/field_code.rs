// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The code written into the field as composing text (ime-core's `FieldCode`): its writes queued against their
//! reports, the first report checked, and anything not proven ours let go rather than deleted. Its state lives
//! here; the logic runs on [EditingSession].

use std::collections::VecDeque;

use crate::code_row::field_tap_lists;
use crate::editor::Editor;
use crate::session::{CursorUpdate, EditingSession};

const MAX_UNREPORTED_WRITES: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Written {
    cursor: i32,
    start: i32,
    end: i32,
}

#[derive(Default)]
pub struct FieldCode {
    /// The code can no longer be in this field and floats for the rest of the input; not told when the engine's
    /// code ends with it.
    pub fell_back: Option<Box<dyn FnMut()>>,
    /// A URL's or email's field: an app's completion selected right after the code is the app's, not the user's.
    pub inline_completion: bool,
    checked: bool,
    unreported: i32,
    writes: VecDeque<Written>,
    last_write: Option<Written>,
}

impl<E: Editor> EditingSession<E> {
    fn tell_fell_back(&mut self) {
        if let Some(f) = self.code.fell_back.as_mut() {
            f();
        }
    }

    /// Not over voice's or English's text, a selection, or an unreadable field; before a checked report, read first.
    pub(crate) fn code_may_write(&mut self) -> bool {
        if !self.code_in_field() {
            if !self.composing.is_empty() || !self.selection.latest().is_empty() {
                return false;
            }
            if self.editor.text_before_cursor(1).is_none() {
                self.log("a field that cannot be read: the code floats");
                self.tell_fell_back();
                return false;
            }
            let code = &mut self.code;
            code.checked = false;
            code.unreported = 0;
            code.writes.clear();
            code.last_write = None;
            return true;
        }
        if self.code.checked && self.selection.settled() && self.code.writes.is_empty() {
            return true;
        }
        self.code.unreported += 1;
        let at = self.selection.latest();
        let there = self.read_back(at.start, at.end);
        if there == Some(true) && (self.code.checked || self.code.unreported < MAX_UNREPORTED_WRITES) {
            match self.editor.composing_region() {
                None => return true,
                Some(r) if r.start == self.composing.start && r.end == self.composing.end => return true,
                Some(r) => {
                    let (start, end) = (r.start, r.end);
                    self.log(&format!(
                        "the editor's composing region {start}..{end} is not the code's: the code floats"
                    ));
                    self.code_out(r.start < 0, at.start);
                    return false;
                }
            }
        }
        self.log("code unreported or not as written before a write: the code floats");
        self.code_out(there == Some(true), at.start);
        false
    }

    pub(crate) fn code_wrote(&mut self) {
        let written =
            Written { cursor: self.selection.latest().start, start: self.composing.start, end: self.composing.end };
        if self.code.last_write == Some(written) {
            return;
        }
        self.code.last_write = Some(written);
        self.code.writes.push_back(written);
    }

    fn latest_write(&mut self, cursor: i32, start: i32, end: i32) -> bool {
        let writes = &mut self.code.writes;
        let Some(at) = writes.iter().position(|w| *w == Written { cursor, start, end }) else {
            writes.clear();
            return true;
        };
        writes.drain(..=at);
        writes.is_empty()
    }

    /// Never through the session's reconcile (which would restore a span or move the engine's cursor).
    pub(crate) fn code_reconcile(
        &mut self,
        sel_start: i32,
        sel_end: i32,
        composing_start: i32,
        composing_end: i32,
        update_index: i32,
    ) -> CursorUpdate {
        let ours = composing_start == self.composing.start && composing_end == self.composing.end;
        let dropped = composing_start < 0;
        self.code.unreported = 0;
        if self.selection.consume(sel_start, sel_end) {
            if self.latest_write(sel_start, composing_start, composing_end)
                && self.selection.settled()
                && (!ours || !self.code.checked)
            {
                self.first_report(ours, dropped, sel_start, sel_end);
            }
            return CursorUpdate::None;
        }
        self.selection.reset_to(sel_start, sel_end);
        self.code.writes.clear();
        self.code.last_write = None;
        if sel_start != sel_end || !self.composing.contains(sel_start) {
            self.pairs.forget();
        }
        if sel_start != sel_end {
            return self.code_selected(sel_start, sel_end, ours);
        }
        if !ours && !dropped {
            self.log("the editor's span not the code's after a report none predicted: let go, the code floats");
            self.code_out(false, sel_start);
            return CursorUpdate::None;
        }
        if self.read_back(sel_start, sel_end) != Some(true) {
            self.log("code not as written after a report none predicted: let go, the code floats");
            self.code_out(false, sel_start);
            return CursorUpdate::None;
        }
        if ours && self.composing.contains(sel_start) {
            let position = sel_start - self.composing.start;
            let text = self.composing_text();
            if position == text.cursor {
                return CursorUpdate::None;
            }
            let code_point_position = text.code_point_count_until(position);
            let lists = field_tap_lists(position, text.length());
            return CursorUpdate::MovePreeditCursor { code_point_position, lists, update_index };
        }
        let start = self.composing.start;
        let end = self.composing.end;
        self.reset_composing_state();
        if ours {
            self.log("cursor left the code: taken away, focus out/in");
            let p = if sel_start >= end { sel_start - (end - start) } else { sel_start };
            self.selection.predict(p, p);
            self.editor.begin_batch();
            self.editor.set_composing_text(&[], 1);
            self.editor.set_selection(p, p);
            self.editor.end_batch();
        } else {
            self.log("cursor left a code the editor reports no span over: let go, focus out/in");
            self.editor.finish_composing_text();
        }
        CursorUpdate::FocusOutIn
    }

    fn first_report(&mut self, ours: bool, dropped: bool, sel_start: i32, sel_end: i32) {
        if self.read_back(sel_start, sel_end) != Some(true) {
            self.log("code not as written at its first report: let go, the code floats");
            self.code_out(false, sel_start);
        } else if ours {
            self.code.checked = true;
            self.code.unreported = 0;
        } else {
            self.log(if dropped {
                "code's span not the editor's: taken away, the code floats"
            } else {
                "code's span the editor's other one: let go, the code floats"
            });
            self.code_out(dropped, sel_start);
        }
    }

    fn code_selected(&mut self, sel_start: i32, sel_end: i32, ours: bool) -> CursorUpdate {
        let completion = self.code.inline_completion && ours && sel_start == self.composing.end && sel_end > sel_start;
        if completion && self.read_back(sel_start, sel_start) == Some(true) {
            return CursorUpdate::None;
        }
        self.log("a selection while the code is in the field: let go");
        self.let_go();
        CursorUpdate::FocusOutIn
    }

    /// `fall_back`: the engine keeps it.
    pub(crate) fn code_leave(&mut self, fall_back: bool) {
        if !self.editor.is_available() || self.composing.is_empty() {
            self.reset_composing_state();
            return;
        }
        let at = self.selection.latest();
        let proven = at.is_empty()
            && (self.composing.start..=self.composing.end).contains(&at.start)
            && self.read_back(at.start, at.end) == Some(true);
        if proven {
            self.take_away(at.start);
        } else {
            self.let_go();
        }
        if fall_back {
            self.tell_fell_back();
        }
    }

    pub(crate) fn code_restart(&mut self, again: bool) {
        if again {
            self.code_leave(false);
            return;
        }
        self.let_go();
        self.tell_fell_back();
    }

    pub(crate) fn code_before(&self, before: Option<Vec<u16>>) -> Option<Vec<u16>> {
        let before = before?;
        if !self.code_in_field() {
            return Some(before);
        }
        let cursor = self.selection.latest().start;
        if !(self.composing.start..=self.composing.end).contains(&cursor) {
            return Some(before);
        }
        let drop = (cursor - self.composing.start) as usize;
        Some(if drop > before.len() { Vec::new() } else { before[..before.len() - drop].to_vec() })
    }

    pub(crate) fn code_after(&self, after: Option<Vec<u16>>) -> Option<Vec<u16>> {
        let after = after?;
        if !self.code_in_field() {
            return Some(after);
        }
        let cursor = self.selection.latest().end;
        if !(self.composing.start..=self.composing.end).contains(&cursor) {
            return Some(after);
        }
        let drop = (self.composing.end - cursor) as usize;
        Some(if drop > after.len() { Vec::new() } else { after[drop..].to_vec() })
    }

    fn code_out(&mut self, take: bool, at: i32) {
        if take && (self.composing.start..=self.composing.end).contains(&at) {
            self.take_away(at);
        } else {
            self.let_go();
        }
        self.tell_fell_back();
    }

    fn let_go(&mut self) {
        self.reset_composing_state();
        self.editor.finish_composing_text();
    }

    /// Deletes what was read either side of the editor's cursor: `cursor` lies inside or at an end.
    fn take_away(&mut self, cursor: i32) {
        let before = cursor - self.composing.start;
        let after = self.composing.end - cursor;
        self.reset_composing_state();
        self.selection.predict_offset(-before, -before);
        self.editor.begin_batch();
        self.editor.finish_composing_text();
        self.editor.delete_surrounding_text(before, after, false);
        self.editor.end_batch();
    }
}

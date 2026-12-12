// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Arrow presses running ahead of the editor's cursor reports (ime-core's `ArrowKeys`): a space-bar swipe, a slow
//! WebView. Each moves on from where the presses before put the cursor, not from the tracker's, or a code point's width
//! added to an older position could split an emoji. Text beside the cursor is read once a report (each read waits on
//! the app's UI thread). Starts over from the tracker on an unexpected report, on it moving between reports, and at
//! [ArrowKeys::forget].

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use crate::cursor::CursorTracker;
use crate::field::{ArrowAction, Direction, EditorTraits, on_arrow};

#[derive(Default)]
struct Read {
    /// From `start` in the editor.
    text: Option<Vec<u16>>,
    start: i32,
    /// An end of the text.
    none_before: bool,
    none_after: bool,
}

impl Read {
    fn before(
        &mut self,
        p: i32,
        length: i32,
        ahead: i32,
        read: impl FnOnce(i32) -> Option<Vec<u16>>,
    ) -> Option<Vec<u16>> {
        if let Some(t) = &self.text {
            let i = p - self.start;
            if (0..=t.len() as i32).contains(&i) && (i >= length || self.none_before) {
                return Some(t[(i - length).max(0) as usize..i as usize].to_vec());
            }
        }
        let got = read(length.max(ahead))?;
        let n = got.len() as i32;
        let piece = got[(n - length).max(0) as usize..].to_vec();
        self.start = p - n;
        self.none_before = got.is_empty();
        self.none_after = false;
        self.text = Some(got);
        Some(piece)
    }

    fn after(
        &mut self,
        p: i32,
        length: i32,
        ahead: i32,
        read: impl FnOnce(i32) -> Option<Vec<u16>>,
    ) -> Option<Vec<u16>> {
        if let Some(t) = &self.text {
            let i = p - self.start;
            let n = t.len() as i32;
            if (0..=n).contains(&i) && (n - i >= length || self.none_after) {
                return Some(t[i as usize..(i + length).min(n) as usize].to_vec());
            }
        }
        let got = read(length.max(ahead))?;
        let piece = got[..(length.max(0) as usize).min(got.len())].to_vec();
        self.start = p;
        self.none_before = false;
        self.none_after = got.is_empty();
        self.text = Some(got);
        Some(piece)
    }
}

pub struct ArrowKeys {
    read_ahead: i32,
    /// Oldest first, not yet reported.
    moves: VecDeque<i32>,
    seen_start: i32,
    seen_end: i32,
    read: Read,
}

impl Default for ArrowKeys {
    fn default() -> Self {
        Self::new(Self::READ_AHEAD)
    }
}

impl ArrowKeys {
    /// A run of presses rarely goes further between two reports.
    pub const READ_AHEAD: i32 = 32;

    pub fn new(read_ahead: i32) -> Self {
        Self { read_ahead, moves: VecDeque::new(), seen_start: -1, seen_end: -1, read: Read::default() }
    }

    /// `text_before`/`text_after` read at the live cursor, only past what was read since the last report.
    pub fn on_arrow(
        &mut self,
        selection: &CursorTracker,
        traits: &EditorTraits,
        direction: Direction,
        text_before: impl FnOnce(i32) -> Option<Vec<u16>>,
        text_after: impl FnOnce(i32) -> Option<Vec<u16>>,
    ) -> ArrowAction {
        let latest = selection.latest();
        if !latest.range_equals(self.seen_start, self.seen_end) {
            self.forget();
        }
        self.seen_start = latest.start;
        self.seen_end = latest.end;
        let (start, end) = self.moves.back().map_or((latest.start, latest.end), |&last| (last, last));
        // a target past an end the editor ignores: no move to wait for; an unanswered read (None) counts the unit as
        // text, unless before 0
        let steps = Cell::new(start != end);
        let ahead = self.read_ahead;
        let read = RefCell::new(&mut self.read);
        let action = on_arrow(
            traits,
            direction,
            start,
            end,
            |length| {
                let got = read.borrow_mut().before(start, length, ahead, text_before);
                steps.set(got.as_ref().is_none_or(|t| !t.is_empty()));
                got
            },
            |length| {
                let got = read.borrow_mut().after(end, length, ahead, text_after);
                steps.set(got.as_ref().is_none_or(|t| !t.is_empty()));
                got
            },
        );
        if let ArrowAction::MoveCursor(position) = action {
            if steps.get() && position >= 0 {
                self.moves.push_back(position);
            }
        }
        action
    }

    /// The tracker has taken it in.
    pub fn cursor_reported(&mut self, selection: &CursorTracker, start: i32, end: i32) {
        // the text may have changed with it
        self.read.text = None;
        let reached = if start == end { self.moves.iter().position(|&m| m == start) } else { None };
        if let Some(reached) = reached {
            self.moves.drain(..=reached);
        } else if !selection.latest().range_equals(self.seen_start, self.seen_end) {
            self.moves.clear();
        }
        let latest = selection.latest();
        self.seen_start = latest.start;
        self.seen_end = latest.end;
    }

    /// For a new input.
    pub fn forget(&mut self) {
        self.moves.clear();
        self.read.text = None;
    }
}

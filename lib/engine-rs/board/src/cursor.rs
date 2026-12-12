// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The selection the field last told and the ones the keyboard's own edits will make it tell (ime-core's `cursor/`).

use std::collections::VecDeque;
use std::fmt;

/// A selection or composing region; [CursorRange::new] keeps the order given, [CursorRange::update] orders it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CursorRange {
    pub start: i32,
    pub end: i32,
}

impl CursorRange {
    pub fn new(start: i32, end: i32) -> Self {
        CursorRange { start, end }
    }

    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }

    pub fn clear(&mut self) {
        *self = CursorRange::default();
    }

    pub fn update(&mut self, start: i32, end: i32) {
        *self = if end >= start { CursorRange { start, end } } else { CursorRange { start: end, end: start } };
    }

    pub fn update_to(&mut self, i: i32) {
        *self = CursorRange { start: i, end: i };
    }

    pub fn offset(&mut self, offset: i32) {
        self.start += offset;
        self.end += offset;
    }

    pub fn contains(&self, other: i32) -> bool {
        (self.start..=self.end).contains(&other)
    }

    pub fn contains_range(&self, other: &CursorRange) -> bool {
        self.start <= other.start && other.end <= self.end
    }

    pub fn range_equals(&self, start: i32, end: i32) -> bool {
        self.start == start && self.end == end
    }
}

impl fmt::Display for CursorRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{},{}]", self.start, self.end)
    }
}

/// The field's selection: the one it told last ([CursorTracker::current]) and the ones predicted after it.
#[derive(Clone, Debug, Default)]
pub struct CursorTracker {
    pub current: CursorRange,
    predictions: VecDeque<CursorRange>,
    changes: u32,
}

impl CursorTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn latest(&self) -> CursorRange {
        self.predictions.back().copied().unwrap_or(self.current)
    }

    /// [CursorTracker::latest] is [CursorTracker::current] itself.
    pub fn settled(&self) -> bool {
        self.predictions.is_empty()
    }

    /// Every change but a told prediction; unchanged between two reads and settled: nothing predicted in between and all told.
    pub fn changes(&self) -> u32 {
        self.changes
    }

    /// Whether an edit made here still to be told leaves the selection at `start..end`.
    pub fn predicts(&self, start: i32, end: i32) -> bool {
        self.predictions.iter().any(|p| p.range_equals(start, end))
    }

    pub fn reset_to(&mut self, start: i32, end: i32) {
        self.changes = self.changes.wrapping_add(1);
        self.predictions.clear();
        self.current.update(start, end);
    }

    /// `again`: restarted with the last field's description (the screen turned), whose initial selection is stale.
    pub fn start_input(&mut self, again: bool, initial_start: i32, initial_end: i32) {
        if again {
            let latest = self.latest();
            self.reset_to(latest.start, latest.end);
        } else {
            self.reset_to(initial_start, initial_end);
        }
    }

    pub fn predict(&mut self, start: i32, end: i32) {
        self.changes = self.changes.wrapping_add(1);
        if !self.latest().range_equals(start, end) {
            self.predictions.push_back(CursorRange::new(start, end));
        }
    }

    pub fn predict_offset(&mut self, offset_start: i32, offset_end: i32) {
        let latest = self.latest();
        self.predict(latest.start + offset_start, latest.end + offset_end);
    }

    /// Whether `start..end` was predicted; the predictions before it are dropped either way.
    pub fn consume(&mut self, start: i32, end: i32) -> bool {
        if self.current.range_equals(start, end) {
            return true;
        }
        let mut matched = false;
        while let Some(p) = self.predictions.pop_front() {
            if p.range_equals(start, end) {
                matched = true;
                break;
            }
        }
        self.current.update(start, end);
        if !matched {
            self.changes = self.changes.wrapping_add(1);
        }
        matched
    }
}

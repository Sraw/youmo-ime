// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! After the space's sideways slide has moved the cursor, a slide up or down moves it a line (ime-core's
//! `SpaceCursor`).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Up,
    Down,
}

impl Line {
    /// The text it goes through, None where it could not be read; none of it is nowhere to go.
    fn side<'a>(self, before: Option<&'a [u16]>, after: Option<&'a [u16]>) -> Option<&'a [u16]> {
        let side = if self == Line::Up { before } else { after };
        side.filter(|s| !s.is_empty())
    }
}

fn newlines(text: &[u16]) -> i32 {
    text.iter().filter(|&&c| c == u16::from(b'\n')).count() as i32
}

/// Finger up negative; only in a `multi_line` field (a single line's Up moves the focus); nothing while `composing`.
pub fn vertical(steps: i32, multi_line: bool, composing: bool) -> Vec<Line> {
    let lines = if multi_line && !composing { steps.unsigned_abs() as usize } else { 0 };
    vec![if steps < 0 { Line::Up } else { Line::Down }; lines]
}

/// Not at the very start (end): Android's `Selection.moveUp` gives the key back and focus moves to another field.
pub fn sendable(line: Line, before: Option<&[u16]>, after: Option<&[u16]>, rushed: i32) -> bool {
    // `rushed` lines not landed yet make the read stale: another goes only while more newlines lie that way
    line.side(before, after).is_some_and(|side| rushed == 0 || newlines(side) > rushed)
}

/// Rushed lines bringing the cursor onto the first (last) line go to the very start (end) instead; only for a surely
/// stale ([LineRush::unmoved]) `whole` read.
pub fn to_edge(line: Line, before: Option<&[u16]>, after: Option<&[u16]>, rushed: i32, whole: bool) -> bool {
    whole && rushed > 0 && line.side(before, after).is_some_and(|side| newlines(side) <= rushed)
}

pub const SETTLE_MS: i64 = 80;

/// Lines sent a moment ago the editor may not have moved yet; counted one way only.
#[derive(Clone, Debug, Default)]
pub struct LineRush {
    last: Option<(Line, i64)>,
    count: i32,
    // the side read when the rush began, its length and newlines: a read of another length is one the editor moved since
    read_at: i32,
    lines_at: i32,
}

impl LineRush {
    pub fn rushed(&self, line: Line, now: i64) -> i32 {
        match self.last {
            Some((last, at)) if last == line && now - at < SETTLE_MS => self.count,
            _ => 0,
        }
    }

    /// Lines rushed and the side as long as at the rush's start; relies on `read` being the whole side (capped reads are
    /// the caller's check).
    pub fn unmoved(&self, line: Line, now: i64, read: i32) -> bool {
        self.rushed(line, now) > 0 && read == self.read_at
    }

    /// Once `side` changed, as many landed as the newlines it lost; a side cut at a read limit errs toward holding a
    /// line, never skipping one.
    pub fn unlanded(&self, line: Line, now: i64, side: Option<&[u16]>) -> i32 {
        let rushed = self.rushed(line, now);
        match side {
            Some(side) if rushed > 0 && side.len() as i32 != self.read_at => {
                (rushed - (self.lines_at - newlines(side)).max(1)).max(0)
            }
            _ => rushed,
        }
    }

    /// `read` the length of the side read before it (-1: none was), `lines` its newlines.
    pub fn sent(&mut self, line: Line, now: i64, read: i32, lines: i32) {
        let rushed = self.rushed(line, now);
        if rushed == 0 {
            self.read_at = read;
            self.lines_at = lines;
        }
        self.count = rushed + 1;
        self.last = Some((line, now));
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The popup key picked by how far the finger moved since the popup opened, not where it is (ime-core's `PopupFocus`): wide
//! keys took a whole key's travel to move one. Past a row's ends it stays on the end key.

use youmo_scene::engine::popups::EDIT;
use youmo_scene::kt::round_int;

const HYSTERESIS: f32 = 0.15;
/// Less than one: a key's way.
const STEP: f32 = 0.6;
/// Of a key's height past the top row, a whole one: a flick up is not to open the settings.
const PENCIL: f32 = 1.0;
/// Of a key's height into the top row as drawn: a finger up to the strip itself covers what it picks, and one that stops at
/// the lower half of a character has gone onto the character.
const UNDER_PENCIL: f32 = 0.5;

/// The pressed key's edge, in [PopupFocus::move_to]'s coordinates, past which nothing is picked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cancel {
    /// Down past it.
    Below(f32),
    /// Back up past it: a menu a swipe down opened, the finger below the key; nothing below cancels.
    Above(f32),
}

impl Cancel {
    // how far from where the finger is first seen: one that drifted past the edge while the long press waited is
    // cancelled only going on from there
    fn within(self, y: f32, step: f32) -> f32 {
        let room = match self {
            Self::Below(at) => at - y,
            Self::Above(at) => y - at,
        };
        room.max(HYSTERESIS * step)
    }
}

/// `rows`: each row's slots from the bottom, -1 empty.
#[derive(Clone, Debug)]
pub struct PopupFocus {
    rows: Vec<Vec<i32>>,
    start: (usize, usize),
    step: (f32, f32),
    cancel: Cancel,
    /// How far down the finger picks the pencil over the top row ([EDIT]), in [move_to](Self::move_to)'s coordinates, and
    /// whether it is picked.
    pencil: Option<f32>,
    on_pencil: bool,
    row: usize,
    column: usize,
    /// The first point given, and how far down (or up) from it picks nothing.
    from: Option<(f32, f32, f32)>,
}

impl PopupFocus {
    /// `start`: its row and column; `key`: a popup key's width and height.
    pub fn new(rows: Vec<Vec<i32>>, start: (usize, usize), key: (i32, i32), cancel: Cancel) -> Self {
        let step = (key.0 as f32 * STEP, key.1 as f32 * STEP);
        Self { rows, start, step, cancel, pencil: None, on_pencil: false, row: start.0, column: start.1, from: None }
    }

    /// With the pencil over its top row, drawn down to `edge`, picked wherever the finger is across.
    pub fn with_pencil(self, edge: f32) -> Self {
        Self { pencil: Some(edge + self.step.1 / STEP * UNDER_PENCIL), ..self }
    }

    /// The key picked by how far it is from the first point given here; None: cancelled.
    pub fn move_to(&mut self, x: f32, y: f32) -> Option<i32> {
        let (x0, y0, within) = *self.from.get_or_insert((x, y, self.cancel.within(y, self.step.1)));
        let (dx, dy) = (x - x0, y - y0);
        let gone = if matches!(self.cancel, Cancel::Below(_)) { dy } else { -dy };
        if gone > within {
            return None;
        }
        let over_top = -dy / self.step.1 - (self.rows.len() - 1 - self.start.0) as f32;
        let slack = if self.on_pencil { HYSTERESIS } else { 0.0 };
        self.on_pencil =
            self.pencil.is_some_and(|edge| over_top >= PENCIL / STEP - slack && y < edge + slack * self.step.1 / STEP);
        self.row = settle(self.row, self.start.0 as f32 - dy / self.step.1, self.rows.len());
        self.column = settle(self.column, self.start.1 as f32 + dx / self.step.0, self.rows[self.row].len());
        self.focused()
    }

    /// The first one before any move; in a gap the nearest, the one toward the first focused on a tie.
    pub fn focused(&self) -> Option<i32> {
        if self.on_pencil {
            return Some(EDIT);
        }
        let filled = self.rows[self.row].iter().enumerate().filter(|(_, slot)| **slot >= 0);
        filled.min_by_key(|(i, _)| (i.abs_diff(self.column), i.abs_diff(self.start.1))).map(|(_, slot)| *slot)
    }
}

// kept at `current` until past the middle by the slack: a finger on the line between two keys would buzz between them
fn settle(current: usize, at: f32, size: usize) -> usize {
    let to = if (at - current as f32).abs() <= 0.5 + HYSTERESIS { current as i32 } else { round_int(at.into()) };
    to.clamp(0, size as i32 - 1) as usize
}

/// The key's own first, then the rest as listed; [crate::popup_layout] places them round it as the full keyboard does.
pub fn own_first(size: usize, own: usize) -> Vec<usize> {
    std::iter::once(own).chain((0..size).filter(|i| *i != own)).collect()
}

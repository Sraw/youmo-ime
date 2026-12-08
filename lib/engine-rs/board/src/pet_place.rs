// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A pet standing on the keyboard's top edge (`place="above"`), in window px (ime-core's `PetPlacement`): where the theme
//! or the user's drag puts it, clamped into the room above; the bar's end where that room is short. Sinking into the bar
//! only at the two ends, where it stands just inside the bar's end buttons and the words between give it the width.

use youmo_scene::kt::round_int;
use youmo_scene::pet::ROOM_TIMES;

use crate::notice_place::Frame;

/// On the `start` end, `offset_x` in from it, sunk `sink` px.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub start: bool,
    pub offset_x: i32,
    pub sink: i32,
}

/// Where the user dragged it, kept as shares so it stays about there whatever the keyboard's height, the pet's size or the
/// theme: `x` the pet's left across its range, 0–1; `y` ≥ 0 its feet's height over the keyboard as a share of the most
/// there is, < 0 sunk, −1 the most.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
}

/// The bar in the window and the width of its end buttons' `slot` (⌄, the menu key): they stay where they are, a pet in
/// the bar stands inside them, `gap` apart from them and from the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dock {
    pub left: i32,
    pub right: i32,
    pub slot: i32,
    pub gap: i32,
}

impl Dock {
    /// The left of a box `width` wide in the bar at its left end or right one.
    pub fn left_of(&self, width: i32, at_left: bool) -> i32 {
        if at_left { self.left + self.slot + self.gap / 2 } else { self.right - self.slot - self.gap / 2 - width }
    }

    /// What the words between give a box `width` wide there.
    pub fn room(&self, width: i32) -> i32 {
        width + self.gap
    }

    pub fn fits(&self, width: i32) -> bool {
        self.right - self.left >= 2 * (self.slot + self.room(width))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Its box's top-left; sunk `sink` px into the bar, which then leaves it the room on the left (`room_left`) or right.
    Above { left: i32, top: i32, sink: i32, room_left: Option<bool> },
    /// No room above, or the user would not have it there: at the bar's left end or right one.
    BarEnd { left: bool },
}

/// What a pet stands over: `keys`' left and right the keys' column, its top the keyboard's top edge as drawn; the room's
/// top; its box's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    pub keys: Frame,
    pub top: i32,
    pub size: i32,
}

const STEP: f64 = 0.1;
const EPSILON: f64 = 1e-9;

impl Room {
    /// Sinking at most `sink_max`, into the bar where `dock` says.
    pub fn place(&self, theme: Theme, spot: Option<Spot>, sink_max: i32, ltr: bool, dock: &Dock) -> Place {
        let (keys, size) = (&self.keys, self.size);
        let theme_left = theme.start == ltr;
        let (mut left, mut sink, up) = match spot {
            None => {
                let left = if theme_left { keys.left + theme.offset_x } else { keys.right - size - theme.offset_x };
                (self.clamp_x(left), theme.sink.clamp(0, sink_max), 0)
            }
            Some(s) => {
                let share = |of: f64, most: i32| round_int(of.clamp(0.0, 1.0) * f64::from(most));
                (keys.left + share(s.x, self.span()), share(-s.y, sink_max), share(s.y, self.max_up()))
            }
        };
        if !self.at_end(left) || !dock.fits(size) {
            sink = 0;
        }
        if keys.top - self.top < (size - sink) * ROOM_TIMES {
            return Place::BarEnd { left: spot.map_or(theme_left, |s| s.x < 0.5) };
        }
        let top = (keys.top + sink - size - up).max(self.top);
        // where it went, a theme's offset or a drag, would leave it over the end's last word or ⌄
        let room_left = (sink > 0).then(|| left + size / 2 < (keys.left + keys.right) / 2);
        if let Some(at_left) = room_left {
            left = dock.left_of(size, at_left);
        }
        Place::Above { left, top, sink, room_left }
    }

    /// Where a pet dragged to `left`, `top` stays as it is let go: snapped to the keyboard's top and the sides within
    /// `snap`. With no snap, the spot the theme's place is, for the first nudge of a pet never dragged.
    pub fn spot(&self, left: i32, top: i32, sink_max: i32, snap: i32) -> Spot {
        let (keys, size) = (&self.keys, self.size);
        // past a side is within its snap too
        let mut l = left;
        if l - keys.left <= snap {
            l = keys.left;
        }
        if keys.right - size - l <= snap {
            l = keys.right - size;
        }
        let x = if self.span() > 0 { share(l - keys.left, self.span()) } else { 0.5 };
        let over = keys.top - (top + size);
        if over < 0 {
            let sink = if self.at_end(l) { (-over).min(sink_max) } else { 0 };
            return Spot { x, y: if sink == 0 { 0.0 } else { -share(sink, sink_max) } };
        }
        let up = if over <= snap { 0 } else { over };
        let most = self.max_up();
        Spot { x, y: if most > 0 { share(up.min(most), most) } else { 0.0 } }
    }

    /// Where a dragged box may go as it follows the finger.
    pub fn dragged(&self, left: i32, top: i32, sink_max: i32) -> (i32, i32) {
        (self.clamp_x(left), top.min(self.keys.top + sink_max - self.size).max(self.top))
    }

    /// `spot` moved a tenth of its range by `dx`, `dy` (up positive), sinking only at the ends; None where it is at that
    /// edge already.
    pub fn nudged(&self, spot: Spot, dx: i32, dy: i32) -> Option<Spot> {
        let x = (spot.x + f64::from(dx) * STEP).clamp(0.0, 1.0);
        let left = self.keys.left + round_int(x * f64::from(self.span()));
        let low = if self.at_end(left) { -1.0 } else { 0.0 };
        let y = (spot.y + f64::from(dy) * STEP).clamp(low, 1.0);
        ((x - spot.x).abs() > EPSILON || (y - spot.y).abs() > EPSILON).then_some(Spot { x, y })
    }

    fn span(&self) -> i32 {
        (self.keys.width() - self.size).max(0)
    }

    fn max_up(&self) -> i32 {
        (self.keys.top - self.top - self.size).max(0)
    }

    fn clamp_x(&self, left: i32) -> i32 {
        left.min(self.keys.right - self.size).max(self.keys.left)
    }

    // the bar can leave room at its ends only: in the middle it would split the candidates
    fn at_end(&self, left: i32) -> bool {
        left - self.keys.left < self.size || self.keys.right - (left + self.size) < self.size
    }
}

fn share(of: i32, most: i32) -> f64 {
    f64::from(of) / f64::from(most)
}

/// Whether the text's insertion point (`x`, from `top` to `bottom`) is under the pet's `frame`.
pub fn covers(frame: &Frame, x: f32, top: f32, bottom: f32) -> bool {
    x >= frame.left as f32 && x <= frame.right as f32 && bottom >= frame.top as f32 && top <= frame.bottom as f32
}

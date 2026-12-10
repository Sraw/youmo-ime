// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A theme's pet on the keyboard (the app's `PetHost`, `PetPlacer`, `PetView`, `PetTouch` and `PetAccessibility`, their
//! rules without the views): which pet and how large, where its box goes on a corner of the keys, at the bar's end, or
//! standing on the keyboard's top edge (`pet_place`), when it fades over the text's cursor, what a gesture on it runs and
//! what a screen reader is told. Sizes are px, as the platform's density makes them of dp.

use youmo_scene::kt::round_int;
use youmo_scene::pet::{MAX_SINK_DP, Name, Pet, Place as PetPlace, Trigger};

use crate::notice_place::Frame;
use crate::pet_frames::{BUDGET_BYTES, LOW_MEMORY_BUDGET_BYTES};
use crate::pet_place::{self, Dock, Place, Room, Spot, Theme};
use crate::pet_stores::{Gesture, PetActions};
use crate::pet_touch::{Act, Cells};
use crate::shortcut::KeyCommand;

/// The bar's end slot is the pet and this, half each side.
pub const GAP_DP: f64 = 4.0;
/// A dragged pet within this of the keyboard's top or a side snaps to it.
pub const SNAP_DP: f64 = 12.0;
/// The cells its touches are read in.
pub const CELL_DP: f64 = 4.0;

/// How it looks, as Android draws it.
pub mod look {
    /// Its alpha faded over the text's cursor, eased over `FADE_MS` where key motion is on.
    pub const FADED: f32 = 0.35;
    pub const FADE_MS: i64 = 150;
    /// Lifted to be dragged: this much larger about its bottom's middle, `LIFT_DP` up, at once; set down over `DROP_MS`
    /// where key motion is on.
    pub const LIFT_SCALE: f32 = 1.12;
    pub const LIFT_DP: f32 = 4.0;
    pub const DROP_MS: i64 = 100;
    /// Lifted, an oval of this ARGB under it: its box's width less `SHADOW_INSET` each side, its bottom `SHADOW_HEIGHT`.
    pub const SHADOW: u32 = 0x3300_0000;
    pub const SHADOW_INSET: f32 = 0.2;
    pub const SHADOW_HEIGHT: f32 = 0.1;
}

/// The pet as the keyboard shows it, from the theme's and the user's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    /// The theme's, standing above at the bar's end where the user would not have it there, with no drag state where it
    /// cannot be dragged (it would be decoded never to play): what `pet_frames::plan` and the machine get.
    pub pet: Pet,
    /// Standing on the keyboard's top edge over the app (`pet_place`); else over the keys or at the bar's end.
    pub above: bool,
    /// Its box's side; at the bar's end no larger than the bar leaves it.
    pub size: i32,
    /// For `pet_frames::plan`.
    pub budget: i64,
    /// For `pet_frames::hit`: at least 1.
    pub cell: i32,
    /// The theme's offsets: from the corner's two sides; standing above, `offset_y` is how deep it sinks.
    pub offset_x: i32,
    pub offset_y: i32,
    pub sink_max: i32,
    pub gap: i32,
    /// Standing above sent to the bar's end: its side there.
    pub bar_size: i32,
    pub snap: i32,
}

impl Setup {
    /// `theme_pet` the theme's (its sheets' paths whole); `pet_above` the user's switch (宠物可以站到键盘上面);
    /// `bar_height_dp` the candidate bar's; `low_memory` a phone short of memory.
    pub fn new(theme_pet: &Pet, pet_above: bool, bar_height_dp: f64, density: f64, low_memory: bool) -> Setup {
        let above = theme_pet.place == PetPlace::Above && pet_above;
        let mut pet = theme_pet.clone();
        if pet.place == PetPlace::Above && !above {
            pet.place = PetPlace::BarEnd;
        }
        if !above {
            pet.states.retain(|(n, _)| *n != Name::Drag);
        }
        let bar_dp = bar_height_dp - GAP_DP;
        let size_dp = if pet.place == PetPlace::BarEnd { pet.size_dp.min(bar_dp) } else { pet.size_dp };
        let dp = |v: f64| round_int(v * density);
        Setup {
            above,
            size: dp(size_dp),
            budget: if low_memory { LOW_MEMORY_BUDGET_BYTES } else { BUDGET_BYTES },
            cell: dp(CELL_DP).max(1),
            offset_x: dp(pet.offset_x_dp),
            offset_y: dp(pet.offset_y_dp),
            sink_max: dp(MAX_SINK_DP),
            gap: dp(GAP_DP),
            bar_size: dp(bar_dp),
            snap: dp(SNAP_DP),
            pet,
        }
    }

    /// Standing above: the theme's place.
    pub fn theme(&self) -> Theme {
        Theme { start: self.pet.align.start(), offset_x: self.offset_x, sink: self.offset_y }
    }

    /// Not standing above, at the bar's end: the bar is narrowed by this at its end (its right where left to right, else
    /// its left), set before it is laid out so it never shifts.
    pub fn bar_room(&self) -> i32 {
        self.size + self.gap
    }

    /// Its box's top-left, not standing above: on the theme's corner of `keys` (as drawn, one-handed narrowing it), or at
    /// the bar's end next to its words, `words` the bar's box inside its side padding once narrowed by [Setup::bar_room].
    pub fn over_keys(&self, keys: &Frame, words: &Frame, ltr: bool) -> (i32, i32) {
        let size = self.size;
        if self.pet.place == PetPlace::BarEnd {
            let half = self.gap / 2;
            let left = if ltr { words.right + half } else { words.left - half - size };
            return (left, (words.top + words.bottom) / 2 - size / 2);
        }
        let align = self.pet.align;
        let left = if align.start() == ltr { keys.left + self.offset_x } else { keys.right - size - self.offset_x };
        let top = if align.top() { keys.top + self.offset_y } else { keys.bottom - size - self.offset_y };
        (left, top)
    }

    /// Standing above, placed anew whenever what it is placed from changed (`room`, the user's `spot`, the bar): where
    /// its box goes and what the bar leaves it. `bar` the bar's box in the window.
    pub fn stand(&self, room: &Room, spot: Option<Spot>, ltr: bool, dock: &Dock, bar: &Frame) -> Stand {
        match room.place(self.theme(), spot, self.sink_max, ltr, dock) {
            Place::Above { left, top, sink, room_left } => Stand {
                place: Place::Above { left, top, sink, room_left },
                left,
                top,
                scale: 1.0,
                words_room: room_left.map(|l| WordsRoom { start: l == ltr, width: dock.room(room.size) }),
            },
            Place::BarEnd { left } => {
                let size = self.bar_size;
                Stand {
                    place: Place::BarEnd { left },
                    left: dock.left_of(size, left),
                    top: (bar.top + bar.bottom) / 2 - size / 2,
                    scale: size as f32 / room.size as f32,
                    words_room: Some(WordsRoom { start: left == ltr, width: dock.room(size) }),
                }
            }
        }
    }

    /// Dragged: where the box lifted at `down` (its top-left in the window) goes with the finger gone from `from` to `to`.
    pub fn drag(&self, room: &Room, down: (i32, i32), from: (f32, f32), to: (f32, f32)) -> (i32, i32) {
        let d = |a: f32, b: f32| round_int(f64::from(b - a));
        room.dragged(down.0 + d(from.0, to.0), down.1 + d(from.1, to.1), self.sink_max)
    }

    /// Whether a box dragged to `left`, `top` ([Setup::drag]) is at a snap line: a light tick as it gets there.
    pub fn at_snap(&self, room: &Room, left: i32, top: i32) -> bool {
        let (keys, size, snap) = (&room.keys, room.size, self.snap);
        left - keys.left <= snap || keys.right - size - left <= snap || (0..=snap).contains(&(keys.top - (top + size)))
    }

    /// Let go there: the user's spot to keep (`pet_stores::PetSpots`), snapped to the keyboard's top and sides.
    pub fn dropped(&self, room: &Room, left: i32, top: i32) -> Spot {
        room.spot(left, top, self.sink_max, self.snap)
    }

    /// Where it stands as a spot, the theme's place made one where the user never moved it: what a screen reader's move
    /// starts from.
    pub fn spot_now(&self, room: &Room, saved: Option<Spot>, standing: (i32, i32)) -> Spot {
        saved.unwrap_or_else(|| room.spot(standing.0, standing.1, self.sink_max, 0))
    }
}

/// Standing above, the room the bar's words leave a pet at their `start` or end: `width` past the end slot (⌄, the menu
/// key), which stays where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WordsRoom {
    pub start: bool,
    pub width: i32,
}

/// Standing above as placed: `left`, `top` its box's in the window, drawn at `scale` from that corner (the bar's end is
/// smaller); `words_room` what the bar's words leave it, None: nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub place: Place,
    pub left: i32,
    pub top: i32,
    pub scale: f32,
    pub words_room: Option<WordsRoom>,
}

impl Stand {
    /// Its box in the window, standing over the app; None at the bar's end.
    pub fn box_above(&self, size: i32) -> Option<Frame> {
        matches!(self.place, Place::Above { .. }).then(|| Frame {
            left: self.left,
            top: self.top,
            right: self.left + size,
            bottom: self.top + size,
        })
    }
}

/// The text's insertion point in the window: `x` from `top` to `bottom`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cursor {
    pub x: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Cursor {
    /// None where the platform does not know it (a NaN).
    pub fn of(x: f32, top: f32, bottom: f32) -> Option<Cursor> {
        (!x.is_nan() && !top.is_nan() && !bottom.is_nan()).then_some(Cursor { x, top, bottom })
    }
}

/// Faded so what is typed shows through: standing above (`box_above`, shown) over the text's cursor. Asked anew as either
/// changes; a fade coming on is not applied while it is lifted, and cancels a touch on it under way. Faded, it takes no
/// touches (`pet_touch::takes`).
pub fn faded(box_above: Option<&Frame>, cursor: Option<Cursor>) -> bool {
    matches!((box_above, cursor), (Some(b), Some(c)) if pet_place::covers(b, c.x, c.top, c.bottom))
}

/// The cells it takes touches on, in the window: `cells` of `cell` px laid on its `box`, within it. The platform's
/// touchable region above the keyboard.
pub fn region(cells: &[Cells], cell: i32, b: &Frame) -> Vec<Frame> {
    cells
        .iter()
        .filter_map(|c| {
            let r = Frame {
                left: (b.left + c.left * cell).max(b.left),
                top: (b.top + c.top * cell).max(b.top),
                right: (b.left + c.right * cell).min(b.right),
                bottom: (b.top + c.bottom * cell).min(b.bottom),
            };
            (r.left < r.right && r.top < r.bottom).then_some(r)
        })
        .collect()
}

/// The gesture an act of `pet_touch` runs; None: none yet (wait for the double tap's time) or a drag.
pub fn gesture(act: Act) -> Option<Gesture> {
    match act {
        Act::Tap => Some(Gesture::Tap),
        Act::Double => Some(Gesture::Double),
        Act::Swipe => Some(Gesture::Swipe),
        Act::None | Act::Wait | Act::Drop => None,
    }
}

/// A gesture on it, a finger's or a screen reader's: it plays [Trigger::Tap] whatever is set, and runs what the user set
/// for `g` as a key's swipe would, but what reads the field in a `password` one.
pub fn perform(actions: &PetActions, g: Gesture, password: bool) -> (Trigger, Option<KeyCommand>) {
    (Trigger::Tap, actions.get(g).filter(|c| !(password && c.reads_field())))
}

/// A screen reader's moves, standing above: a tenth of the way at a time, or [Move::Back] where the theme puts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    Up,
    Down,
    Back,
}

impl Move {
    pub const ALL: [Move; 5] = [Move::Left, Move::Right, Move::Up, Move::Down, Move::Back];

    /// For `pet_place::Room::nudged`; Back is none.
    pub fn step(self) -> (i32, i32) {
        match self {
            Move::Left => (-1, 0),
            Move::Right => (1, 0),
            Move::Up => (0, 1),
            Move::Down => (0, -1),
            Move::Back => (0, 0),
        }
    }
}

/// Across, where it stands, for a screen reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Across {
    Left,
    Right,
    /// Percent of the way from the left.
    At(i32),
}

/// Its height, for a screen reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Height {
    Sunk,
    Standing,
    /// Percent of the way up.
    Up(i32),
}

/// Where `spot` is, said (`pet_a11y_place`; after a move that went no further, `pet_a11y_edge` around it).
pub fn said(spot: Spot) -> (Across, Height) {
    let across = if spot.x <= 0.0 {
        Across::Left
    } else if spot.x >= 1.0 {
        Across::Right
    } else {
        Across::At(round_int(spot.x * 100.0))
    };
    let height = if spot.y < 0.0 {
        Height::Sunk
    } else if spot.y == 0.0 {
        Height::Standing
    } else {
        Height::Up(round_int(spot.y * 100.0))
    };
    (across, height)
}

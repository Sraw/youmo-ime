// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The floating keyboard swapped for the docked one and back, and the docked board moved by its setting (ime-core's
//! `FloatingSwitch` and `BoardMove`).

use youmo_scene::rules::split_keyboard::Dock as Side;

/// In the input view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

/// `ended`: the finger lifted before, its place kept at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grab {
    pub x: f32,
    pub y: f32,
    pub from: Bounds,
    pub under_finger: bool,
    pub ended: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layout {
    Spot,
    Sliding,
    Placed(Grab),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dock {
    Now,
    Slide,
    Sliding,
}

/// The view is made anew, so it starts unlaid out: shrunk from the docked one ([Self::shrink_from]) or grabbed by its
/// handle ([Self::grab]), whose moves wait till the first layout puts the grip under the finger. Docking slides down first
/// ([Self::dock]); drags and drops wait till the slide is over.
#[derive(Clone, Debug, Default)]
pub struct FloatingSwitch {
    pending: Option<Grab>,
    docking: bool,
}

impl FloatingSwitch {
    pub fn docking(&self) -> bool {
        self.docking
    }

    /// Shrunk from it, unless grabbed.
    pub fn shrink_from(&mut self, from: Bounds) {
        self.pending.get_or_insert(Grab { x: 0.0, y: 0.0, from, under_finger: false, ended: false });
    }

    /// `ended`: no finger stays down (TalkBack's long press).
    pub fn grab(&mut self, x: f32, y: f32, from: Bounds, ended: bool) {
        self.pending = Some(Grab { x, y, from, under_finger: true, ended });
    }

    /// False while it slides, or kept for the first layout.
    pub fn drag(&mut self, dx: f32, dy: f32) -> bool {
        self.takes(|grab| {
            grab.x += dx;
            grab.y += dy;
        })
    }

    /// True: the keyboard takes it (docks in the zone); false while it slides, or before the first layout.
    pub fn drop(&mut self) -> bool {
        self.takes(|grab| grab.ended = true)
    }

    fn takes(&mut self, wait: impl FnOnce(&mut Grab)) -> bool {
        if self.docking {
            return false;
        }
        let waiting = self.pending.as_mut().filter(|grab| grab.under_finger);
        waiting.map(wait).is_none()
    }

    pub fn laid_out(&mut self) -> Layout {
        if self.docking {
            return Layout::Sliding;
        }
        self.pending.take().map_or(Layout::Spot, Layout::Placed)
    }

    /// `animates`: the slide would show.
    pub fn dock(&mut self, animates: bool) -> Dock {
        if self.docking {
            return Dock::Sliding;
        }
        self.docking = animates;
        if animates { Dock::Slide } else { Dock::Now }
    }

    /// Ended, cancelled, or the view taken out under it. True once: dock now.
    pub fn slide_over(&mut self) -> bool {
        std::mem::take(&mut self.docking)
    }

    /// Not yet laid out: the docked keyboard it would shrink from is gone.
    pub fn input_ended(&mut self) {
        self.pending = None;
    }
}

/// The docked board moved by its setting (单手模式, 分体): slid; back to full width, widened from where it was (slid, a
/// left board would not move). Windows and layouts never animate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    None,
    Slide,
    Widen,
}

/// `now` None: the whole width.
pub fn board_move(by_setting: bool, placed: bool, was: Option<Side>, now: Option<Side>) -> Move {
    if !by_setting || !placed || was == now {
        Move::None
    } else if now.is_none() {
        Move::Widen
    } else {
        Move::Slide
    }
}

/// Mid-move, a move from there.
pub fn drawn_left(left: f32, translation_x: f32, pivot_x: f32, scale_x: f32) -> f32 {
    left + translation_x + pivot_x * (1.0 - scale_x)
}

pub fn drawn_width(width: f32, scale_x: f32) -> f32 {
    width * scale_x
}

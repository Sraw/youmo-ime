// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Dragging the floating keyboard, and the handle's grip that floats the docked one (ime-core's `FloatingDrag`,
//! `GripPress` and `HandoffTouch`).

use crate::floating::at_least;
use crate::floating_button::is_drag;

/// Docking at the bottom (as Gboard): its lowest place leaves room for the zone's mark; let go in the zone, it docks.
/// Starting at the bottom, only a further push of `slop` enters it. Grabbed from the docked keyboard the finger may start
/// lower than it goes: [FloatingDrag::start]'s slack is taken up first and is no push.
#[derive(Clone, Debug)]
pub struct FloatingDrag {
    slop: f32,
    // how far the finger has gone on down past where the keyboard stopped
    pushed: f32,
    // the keyboard was above its lowest place in this drag
    above: bool,
    // of `pushed`, what the finger began below its lowest place: given back, but no push into the zone
    slack: f32,
    in_zone: bool,
}

impl FloatingDrag {
    pub fn new(slop: f32) -> Self {
        Self { slop, pushed: 0.0, above: false, slack: 0.0, in_zone: false }
    }

    pub fn in_zone(&self) -> bool {
        self.in_zone
    }

    pub fn start(&mut self, slack: f32) {
        let slack = at_least(slack, 0.0);
        *self = Self { slack, pushed: slack, ..Self::new(self.slop) };
    }

    /// Its top now. A push past `max_top` is counted, given back first as the finger comes up. The caller compares
    /// [Self::in_zone] with before.
    pub fn moved(&mut self, top: f32, dy: f32, max_top: f32) -> f32 {
        let mut at = top;
        if self.pushed > 0.0 {
            self.pushed += dy;
            if self.pushed < 0.0 {
                at = max_top + self.pushed;
                self.pushed = 0.0;
            }
            if self.slack > self.pushed {
                self.slack = self.pushed;
            }
        } else {
            at = top + dy;
        }
        if at > max_top {
            self.pushed += at - max_top;
            at = max_top;
        }
        // by the slop, not a pixel: raw moves wobble along the bottom (a saved share also comes back a fraction off)
        if at_least(at, 0.0) < max_top - self.slop {
            self.above = true;
        }
        self.in_zone = at >= max_top && (self.above || self.pushed - self.slack >= self.slop);
        at_least(at, 0.0)
    }
}

pub const GRIP_TOUCH_DP: i32 = 120;

/// The handle's grip held for the long-press time floats the keyboard: down within `grip_width` of the middle (the bar is
/// too thin to aim at), one finger, within `slop`.
#[derive(Clone, Debug)]
pub struct GripPress {
    slop: f32,
    grip_width: f32,
    down: (f32, f32),
    armed: bool,
}

impl GripPress {
    pub fn new(slop: f32, grip_width: f32) -> Self {
        Self { slop, grip_width, down: (0.0, 0.0), armed: false }
    }

    /// The long press counts if its time comes now.
    pub fn armed(&self) -> bool {
        self.armed
    }

    /// True if on the grip, to time the press.
    pub fn down(&mut self, x: f32, y: f32, strip_width: f32) -> bool {
        self.down = (x, y);
        self.armed = (x - strip_width / 2.0).abs() <= self.grip_width / 2.0;
        self.armed
    }

    /// Past the slop, no longer a hold.
    pub fn moved(&mut self, x: f32, y: f32) {
        self.armed &= !is_drag(x - self.down.0, y - self.down.1, self.slop);
    }

    /// Or a second finger.
    pub fn end(&mut self) {
        self.armed = false;
    }

    /// True, once, if the hold counts.
    pub fn fire(&mut self) -> bool {
        std::mem::take(&mut self.armed)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Down,
    Move,
    PointerDown,
    PointerUp,
    Up,
    Cancel,
    Other,
}

/// Lifted, or ended otherwise (no dock); not ours; another touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Move,
    Lift,
    End,
    Ignore,
    Abandon,
}

/// The drag the docked handle began, carried on in the view made anew: the grip's finger's events only, a new touch left
/// alone. Not by down time: adb's injected events each carry their own. `own`: the action is the grip's finger's;
/// `tracked`: that finger is in it.
pub fn handed_off(action: Action, own: bool, tracked: bool) -> Step {
    match action {
        Action::Down => Step::Abandon,
        Action::Move if tracked => Step::Move,
        // a second finger ends the drag unlifted, as on the floating keyboard's own handle
        Action::Cancel | Action::PointerDown => Step::End,
        Action::PointerUp | Action::Up if own => Step::Lift,
        // the last finger up, and not the grip's: that one was lost on the way
        Action::Up => Step::End,
        Action::Move | Action::PointerUp | Action::Other => Step::Ignore,
    }
}

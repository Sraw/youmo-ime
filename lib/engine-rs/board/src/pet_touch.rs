// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The pet's touches (ime-core's `PetTouchGate`, `PetTouchOwner` and `PetHitShape`): which fingers are its own, and what
//! one does. Times and places are passed in.

use crate::recognizer::distance;

/// Two keys of fast typing are mostly 150–250 ms apart.
pub const QUIET_MS: i64 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Nothing to run.
    None,
    Tap,
    Double,
    Swipe,
    /// A tap that may be a double tap's first: [PetTouchGate::timeout] at the double tap's time says which.
    Wait,
    /// Let go after a lift: the drag ends.
    Drop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Touch {
    Idle,
    Ignored,
    Down,
    Moved,
    Lifted,
}

/// One finger on the pet: a tap, a double tap, a swipe (any way), or held still past the long press lifted to be dragged
/// where it can be, nothing where not. A touch coming within [QUIET_MS] of a key, or with another finger on the keys, is
/// typing that brushed the pet: nothing.
#[derive(Clone, Debug)]
pub struct PetTouchGate {
    slop: f32,
    long_press_ms: i64,
    double_ms: i64,
    touch: Touch,
    down_at: i64,
    at: (f32, f32),
    tap_at: Option<i64>,
    // this touch came down in time to make a tap before it a double one, however long it stays down
    second: bool,
}

impl PetTouchGate {
    pub fn new(slop: f32, long_press_ms: i64, double_ms: i64) -> Self {
        Self {
            slop,
            long_press_ms,
            double_ms,
            touch: Touch::Idle,
            down_at: 0,
            at: (0.0, 0.0),
            tap_at: None,
            second: false,
        }
    }

    pub fn lifted(&self) -> bool {
        self.touch == Touch::Lifted
    }

    /// A tap waits to be told from a double one: [Self::timeout] says which.
    pub fn waits(&self) -> bool {
        self.tap_at.is_some()
    }

    /// True where the touch counts: the caller then waits the long press for [Self::held].
    pub fn down(&mut self, now_ms: i64, at: (f32, f32), last_key_ms: Option<i64>, others_down: bool) -> bool {
        self.down_at = now_ms;
        self.at = at;
        let brushed = others_down || last_key_ms.is_some_and(|last| now_ms - last < QUIET_MS);
        self.touch = if brushed { Touch::Ignored } else { Touch::Down };
        self.second = !brushed && self.tap_at.is_some_and(|tap| now_ms - tap <= self.double_ms);
        !brushed
    }

    pub fn moved(&mut self, (x, y): (f32, f32)) {
        if self.touch == Touch::Down && distance(x - self.at.0, y - self.at.1) > self.slop {
            self.touch = Touch::Moved;
        }
    }

    /// True where the finger, still where it went down, lifts the pet now; where it does not (`lifts`), the touch is
    /// nothing.
    pub fn held(&mut self, now_ms: i64, lifts: bool) -> bool {
        if self.touch != Touch::Down || now_ms - self.down_at < self.long_press_ms {
            return false;
        }
        if lifts {
            self.touch = Touch::Lifted;
            // one whose wait is over is still to run ([Self::timeout])
            self.tap_at = self.tap_at.filter(|tap| now_ms - tap >= self.double_ms);
        } else {
            self.touch = Touch::Ignored;
        }
        lifts
    }

    /// `double`: a double tap does something, so a tap waits to be sure it is not one.
    pub fn up(&mut self, now_ms: i64, at: (f32, f32), double: bool) -> Act {
        self.moved(at);
        match std::mem::replace(&mut self.touch, Touch::Idle) {
            Touch::Idle | Touch::Ignored => Act::None,
            Touch::Lifted => Act::Drop,
            Touch::Moved => Act::Swipe,
            Touch::Down => {
                if self.second {
                    self.tap_at = None;
                    Act::Double
                } else if double {
                    self.tap_at = Some(now_ms);
                    Act::Wait
                } else {
                    Act::Tap
                }
            }
        }
    }

    /// At the double tap's time after a [Act::Wait]: the tap it was, where no second came. One still down then may yet be
    /// the second, so this is asked again as it moves, at the long press's time and before its lift ([Self::moved] told of
    /// its place first): once it is none, the tap runs before what it does.
    pub fn timeout(&mut self, now_ms: i64) -> Act {
        if self.tap_at.is_none_or(|tap| now_ms - tap < self.double_ms) {
            return Act::None;
        }
        if self.second && self.touch == Touch::Down {
            return Act::None;
        }
        self.tap_at = None;
        Act::Tap
    }

    /// Cancelled (the view hidden): nothing pending.
    pub fn cancel(&mut self) {
        self.touch = Touch::Idle;
        self.tap_at = None;
    }
}

/// A touch's change, as the input view gets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Down,
    PointerDown,
    Move,
    Up,
    PointerUp,
    Cancel,
}

/// Where the pet is, for what it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    /// Standing on the keyboard's top over the app.
    Above,
    /// One to stand above, not placed yet.
    Unplaced,
    /// At a corner of the keys or the bar's end.
    OverKeys,
}

/// What a finger going down on the pet's view is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Down {
    /// Not the pet's: to what is under it.
    Pass,
    /// The pet's, running nothing: standing above, typing that brushed it is not the app's either.
    Keep,
    /// The pet's, a gesture: held still, [PetTouchGate::held] says what it does.
    Count,
}

/// Which touches on the input view are the pet's: a finger on its drawn cells where it takes touches, the rest left to
/// what is under it. It counts the fingers down and keeps the one it took, so a key typed or another finger going down or
/// up keeps it quiet a while ([QUIET_MS]) and a tap waiting for a second runs at once.
#[derive(Clone, Debug)]
pub struct PetTouchOwner {
    pub gate: PetTouchGate,
    /// While the pet's own command runs: the keys it types are not typing that brushed it.
    pub running: bool,
    fingers: i32,
    finger: Option<i32>,
    // a key typed, or a finger the pet did not take going down or up
    last_other_ms: Option<i64>,
}

impl PetTouchOwner {
    pub fn new(gate: PetTouchGate) -> Self {
        Self { gate, running: false, fingers: 0, finger: None, last_other_ms: None }
    }

    /// Fingers down on the input view now, the pet's own among them.
    pub fn fingers(&self) -> i32 {
        self.fingers
    }

    /// The finger on it: another landing on it, or one going down or up anywhere else, is not the pet's.
    pub fn finger(&self) -> Option<i32> {
        self.finger
    }

    /// The input view got `edge` with `pointers` down, before the board or the pet has it.
    pub fn arriving(&mut self, edge: Edge, pointers: i32) {
        // a touch it took that never ended (the window hidden under it) is not this one
        if edge == Edge::Down {
            self.finger = None;
        }
        self.fingers = match edge {
            Edge::Up | Edge::Cancel => 0,
            Edge::PointerUp => pointers - 1,
            Edge::Down | Edge::PointerDown | Edge::Move => pointers,
        };
    }

    /// After the input view handed `edge` of finger `id` on: true where a tap waiting for a second runs now, a finger it
    /// did not take having gone down.
    pub fn handed_on(&mut self, edge: Edge, id: i32, now_ms: i64) -> bool {
        let down = matches!(edge, Edge::Down | Edge::PointerDown);
        match edge {
            Edge::Move => {}
            Edge::Cancel => self.finger = None,
            _ if self.finger != Some(id) => {
                self.last_other_ms = Some(now_ms);
                return down;
            }
            _ if !down => self.finger = None,
            _ => {}
        }
        false
    }

    /// A key typed: true where a tap waiting for a second runs now. Its own command is no key typed.
    pub fn key(&mut self, now_ms: i64) -> bool {
        if !self.running {
            self.last_other_ms = Some(now_ms);
        }
        !self.running
    }

    /// Finger `id` down on its view at `at` (the gate's, the screen's), `on_it` where on its cells ([drawn]) and it
    /// [takes] touches.
    pub fn down(&mut self, now_ms: i64, at: (f32, f32), id: i32, on_it: bool, place: Where) -> Down {
        if !on_it {
            return Down::Pass;
        }
        let counts = self.gate.down(now_ms, at, self.last_other_ms, self.fingers > 1);
        // over the keys or the bar, typing that brushed it is theirs; above, the app is another window, not there to take it
        if !counts && place != Where::Above {
            return Down::Pass;
        }
        self.finger = Some(id);
        if counts { Down::Count } else { Down::Keep }
    }
}

/// Whether it takes touches: standing above it is the user's to drag, gestures set or not; at a corner or the bar's end it
/// covers keys or the bar, so it takes nothing till a gesture is set, nor while the keys take handwriting (`writes`):
/// strokes start anywhere on them, and the bar's end keeps the one rule users are told for both places. Faded over the
/// text's cursor, nothing.
pub fn takes(place: Where, faded: bool, writes: bool, gestures_set: bool) -> bool {
    !faded
        && match place {
            Where::Above => true,
            Where::Unplaced => false,
            Where::OverKeys => !writes && gestures_set,
        }
}

/// In cells: `right` and `bottom` past the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cells {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// The cells of a grid the pet draws on (`drawn` of a column and a row), as few rectangles: each row's runs, a run the
/// same as the one above it merged into it. What the pet takes of the touches above the keyboard, the rest left to the
/// app.
pub fn hit_shape(columns: i32, rows: i32, drawn: impl Fn(i32, i32) -> bool) -> Vec<Cells> {
    let mut out: Vec<Cells> = Vec::new();
    for r in 0..rows {
        let mut c = 0;
        while c < columns {
            if !drawn(c, r) {
                c += 1;
                continue;
            }
            let left = c;
            while c < columns && drawn(c, r) {
                c += 1;
            }
            match out.iter_mut().find(|o| (o.left, o.right, o.bottom) == (left, c, r)) {
                Some(above) => above.bottom = r + 1,
                None => out.push(Cells { left, top: r, right: c, bottom: r + 1 }),
            }
        }
    }
    out
}

/// Whether `x`, `y` in its box is on `cells` of `cell_px` it draws on, not the box's empty corners.
pub fn drawn(cells: &[Cells], cell_px: i32, x: f32, y: f32) -> bool {
    let [c, r] = [x, y].map(|v| (v / cell_px as f32) as i32);
    cell_px != 0 && cells.iter().any(|o| (o.left..o.right).contains(&c) && (o.top..o.bottom).contains(&r))
}

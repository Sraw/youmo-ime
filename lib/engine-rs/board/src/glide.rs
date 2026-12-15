// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A keyboard touch before the keys see it (ime-core's `GlideGesture`, `GlideTouch`, `SplitGap`): when a finger's move
//! is 滑行输入 or a 笔画筛选 stroke instead of a key's, which finger glides, which events are the glide's.

use crate::recognizer::distance;
use crate::swipe_slots::Way;

pub const NO_POINTER: i32 = -1;

/// A glide's path tells places down in these, across in key widths (the engine's `glide::layout::ROW_HEIGHT`).
pub const ROW_HEIGHT: f32 = 1.4;

/// A move of this much of a key's width glides.
const ACROSS: f32 = 0.8;
/// In keys (width across, height down): on a phone about 19dp down, 10dp across.
const STROKE: f32 = 0.3;

/// How far down a glide starts, in key heights.
pub const DOWN: f32 = 1.6;
/// The nine keys': as tall as the next row is far, a digit key's swipe shorter still.
pub const NINE_KEYS_DOWN: f32 = 0.8;

/// A stroke lifted sooner than this (ms from its down) and shorter (in key heights) may be a fast tap that drifted
/// toward the next key: 25–30dp on a nine-key row of ~65dp.
/// Under 低 (0.8 of the key) the band between the lift and this is empty on purpose on keys up to ~85dp tall (past
/// that the lift stops at 64dp): such a drift is a tap already, and a hold would only delay real strokes.
const QUICK_MS: i64 = 200;
const QUICK_KEYS: f32 = 0.75;

/// The keys a touch comes down on and when it starts to glide.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlideKeys {
    pub width: f32,
    pub height: f32,
    pub long_press_ms: i64,
    /// 笔画筛选: starts at `stroke_distance` px any way (12dp: a key's share was ~19dp down, ~10dp across), so a 竖 or 点 is
    /// a stroke before the key's swipe or long press is; whether it was a tap after all is told at the lift.
    pub stroke: bool,
    /// 0: [STROKE] of a key instead.
    pub stroke_distance: f32,
}

/// 滑行输入 starts when a finger down alone on a letter moves [ACROSS] of a key's width or `down_keys` of its height
/// before its long press; a letter's swipe is shorter and up or down.
#[derive(Clone, Debug, Default)]
pub struct GlideGesture {
    keys: GlideKeys,
    down_keys: f32,
    x0: f32,
    y0: f32,
    t0: i64,
    possible: bool,
    gliding: bool,
}

impl GlideGesture {
    pub fn new(keys: GlideKeys, down_keys: f32) -> Self {
        Self { keys, down_keys, ..Default::default() }
    }

    /// Once it is, it is till it lifts.
    pub fn gliding(&self) -> bool {
        self.gliding
    }

    pub fn down(&mut self, x: f32, y: f32, time: i64, on_letter: bool) {
        self.x0 = x;
        self.y0 = y;
        self.t0 = time;
        self.possible = on_letter;
        self.gliding = false;
    }

    /// Two fingers do not glide: a fast typist's taps overlap.
    pub fn other_down(&mut self) {
        self.possible = false;
    }

    /// Whether it glides, from now if not before.
    pub fn moved(&mut self, x: f32, y: f32, time: i64) -> bool {
        if self.gliding || !self.possible {
            return self.gliding;
        }
        let keys = self.keys;
        if time - self.t0 > keys.long_press_ms {
            self.possible = false;
            return false;
        }
        let (dx, dy) = (x - self.x0, y - self.y0);
        self.gliding = if keys.stroke && keys.stroke_distance > 0.0 {
            distance(dx, dy) >= keys.stroke_distance
        } else if keys.stroke {
            distance(dx / keys.width, dy / keys.height) >= STROKE
        } else {
            dx.abs() >= ACROSS * keys.width || dy.abs() >= self.down_keys * keys.height
        };
        self.gliding
    }

    /// Or the touch cancelled.
    pub fn up(&mut self) {
        self.possible = false;
        self.gliding = false;
    }
}

/// Which ways a key's own swipe goes; left and right a character key's alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ways {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
}

impl Ways {
    pub const BOTH: Self = Self { up: true, down: true, left: false, right: false };

    pub const fn vertical(up: bool, down: bool) -> Self {
        Self { up, down, left: false, right: false }
    }

    /// As the settings have them: 滑行输入 takes every sideways move first, so no left nor right swipe with it on.
    pub fn effective(up: bool, down: bool, left: bool, right: bool, glide: bool) -> Self {
        Self { up, down, left: left && !glide, right: right && !glide }
    }

    /// Up and down off: 0.5's 禁用, a function key's tap kept.
    pub fn all_off(self) -> bool {
        !self.up && !self.down
    }

    /// Off for a character key, all four.
    pub fn chars_off(self) -> bool {
        self.all_off() && !self.sideways()
    }

    pub fn sideways(self) -> bool {
        self.left || self.right
    }

    /// Up and down alone: a function key's.
    pub fn upright(self) -> Self {
        Self::vertical(self.up, self.down)
    }

    pub fn on(self, way: Way) -> bool {
        match way {
            Way::Up => self.up,
            Way::Down => self.down,
            Way::Left => self.left,
            Way::Right => self.right,
        }
    }

    /// A move by `dx`, `dy` (y down) along its longer axis, a tie vertical, and that way one of them.
    pub fn along(self, dx: f32, dy: f32) -> bool {
        if dy.abs() >= dx.abs() {
            if dy < 0.0 { self.up } else { dy > 0.0 && self.down }
        } else if dx < 0.0 {
            self.left
        } else {
            self.right
        }
    }
}

/// Whose an event is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Keys,
    CancelKeys,
    Glide,
    /// A stroke lifted short of its lift distance, its key tapped there (its touch long cancelled).
    TapKey,
}

/// The first finger of a touch.
#[derive(Clone, Copy, Debug, Default)]
pub struct GlideDown {
    pub pointer: i32,
    pub x: f32,
    pub y: f32,
    pub time: i64,
    /// It may glide.
    pub on_letter: bool,
    pub keys: GlideKeys,
    /// Between a split keyboard's halves, where a stroke may start (no key to tap).
    pub in_gap: bool,
    /// Handwriting is on: a stroke from its down, gliding at once, so the caller presses no key.
    pub writes: bool,
    /// Px: a stroke lifted never this far away was a tap ([Route::TapKey]); 0 for none.
    pub lift_distance: f32,
}

/// Which finger glides, when keys are cancelled, which events are the glide's.
#[derive(Clone, Debug)]
pub struct GlideTouch {
    down_keys: f32,
    keys: GlideKeys,
    gesture: GlideGesture,
    // a glide goes on or may still come
    active: bool,
    // a stroke lifted short of this (px from its down, the farthest it went) was a tap; 0 for none
    lift: f32,
    on_letter_down: bool,
    // a stroke, whose key's own ways are asked as it starts
    asks_ways: bool,
    x0: f32,
    y0: f32,
    t0: i64,
    far: f32,
    swallowing: bool,
    glided: Option<Vec<f32>>,
    writing: bool,
    // the writing finger lifted with another resting: a finger down again on the letters writes the next stroke
    write_again: bool,
    pointer: i32,
    points: Vec<f32>,
}

impl GlideTouch {
    pub fn new(down_keys: f32) -> Self {
        Self {
            down_keys,
            keys: GlideKeys::default(),
            gesture: GlideGesture::default(),
            active: false,
            lift: 0.0,
            on_letter_down: false,
            asks_ways: false,
            x0: 0.0,
            y0: 0.0,
            t0: 0,
            far: 0.0,
            swallowing: false,
            glided: None,
            writing: false,
            write_again: false,
            pointer: NO_POINTER,
            points: Vec::new(),
        }
    }

    pub fn writes_again(&self) -> bool {
        self.swallowing && self.write_again
    }

    pub fn pointer(&self) -> i32 {
        self.pointer
    }

    /// x and y in turn; kept only while a glide may still come.
    pub fn points(&self) -> &[f32] {
        &self.points
    }

    pub fn gliding(&self) -> bool {
        self.writing || self.gesture.gliding
    }

    /// Not till past the lift distance: a tap's wobble shows nothing.
    pub fn shown(&self) -> bool {
        self.gliding() && self.far >= self.lift
    }

    /// The glide ended with another finger down, whose touch is none of the keys' till all lift.
    pub fn swallows(&mut self, first: bool, last: bool) -> bool {
        if first {
            self.swallowing = false;
        }
        let swallowed = self.swallowing;
        if last {
            self.swallowing = false;
        }
        swallowed
    }

    /// With another finger resting since the last stroke: the next stroke if `on_letter`, else still swallowed.
    pub fn down_again(&mut self, pointer: i32, x: f32, y: f32, time: i64, on_letter: bool) -> bool {
        if !self.writes_again() || !on_letter {
            return false;
        }
        self.swallowing = false;
        self.writing = true;
        self.start(pointer, x, y, time);
        true
    }

    pub fn down(&mut self, down: GlideDown) {
        let GlideDown { x, y, on_letter, writes, keys, .. } = down;
        self.reset();
        self.glided = None;
        self.write_again = false;
        self.on_letter_down = on_letter;
        let drawn = keys.stroke && !writes;
        self.asks_ways = drawn;
        let starts = on_letter || (keys.stroke || writes) && down.in_gap;
        if !starts || keys.width <= 0.0 || keys.height <= 0.0 {
            return;
        }
        self.writing = writes;
        self.keys = keys;
        self.gesture = GlideGesture::new(keys, self.down_keys);
        self.lift = if drawn { down.lift_distance } else { 0.0 };
        self.x0 = x;
        self.y0 = y;
        self.far = 0.0;
        self.start(down.pointer, x, y, down.time);
    }

    fn start(&mut self, pointer: i32, x: f32, y: f32, time: i64) {
        self.pointer = pointer;
        self.t0 = time;
        self.gesture.down(x, y, time, true);
        self.active = true;
        self.add(x, y);
    }

    /// The glide's if it glides; a stroke not past its lift distance is the first finger's tap (two thumbs typing fast).
    pub fn other_down(&mut self) -> Route {
        if self.gliding() && self.far >= self.lift {
            return Route::Glide;
        }
        self.tapped()
    }

    /// A stroke its key's tap after all, none in a split keyboard's gap.
    pub fn tapped(&mut self) -> Route {
        let tapped = self.gliding() && self.on_letter_down;
        self.reset();
        if tapped { Route::TapKey } else { Route::Keys }
    }

    /// A drawn stroke quick and short enough, were it to end at `x`, `y` now, to be a tap that drifted: what comes next
    /// tells. None from the split gap, which has no key to tap.
    pub fn quick(&self, x: f32, y: f32, time: i64) -> bool {
        self.lift > 0.0
            && self.on_letter_down
            && self.gesture.gliding()
            && time - self.t0 < QUICK_MS
            && self.far.max(distance(x - self.x0, y - self.y0)) < QUICK_KEYS * self.keys.height
    }

    /// A move's history, kept while a glide may come.
    pub fn add(&mut self, x: f32, y: f32) {
        if !self.active {
            return;
        }
        self.points.extend([x, y]);
        self.far = self.far.max(distance(x - self.x0, y - self.y0));
    }

    /// `own_ways`: the swipes of its own that the key under the down has, asked once as a stroke starts: one that starts
    /// along them is no stroke, the touch the key's.
    pub fn moved(&mut self, x: f32, y: f32, time: i64, own_ways: impl FnOnce() -> Ways) -> Route {
        if !self.active {
            return Route::Keys;
        }
        if self.writing {
            self.add(x, y);
            return Route::Glide;
        }
        let was = self.gesture.gliding;
        // its long press came up: the key's from now on, and nothing more kept
        if !was && time - self.t0 > self.keys.long_press_ms {
            self.reset();
            return Route::Keys;
        }
        self.add(x, y);
        if !self.gesture.moved(x, y, time) {
            return Route::Keys;
        }
        if was {
            return Route::Glide;
        }
        if self.asks_ways && own_ways().along(x - self.x0, y - self.y0) {
            self.reset();
            return Route::Keys;
        }
        Route::CancelKeys
    }

    /// The touch the keys' to its lift: nothing more kept.
    pub fn give_up(&mut self) {
        self.reset();
    }

    pub fn missing(&self) -> Route {
        if self.gliding() { Route::Glide } else { Route::Keys }
    }

    pub fn pointer_up(&mut self, pointer: i32, x: f32, y: f32) -> Route {
        if !self.gliding() {
            return Route::Keys;
        }
        if pointer == self.pointer {
            self.write_again = self.writing;
            // never short of the lift here: another finger down before it was past it made the tap (`other_down`)
            self.finish(x, y);
            self.swallowing = true;
        }
        Route::Glide
    }

    pub fn up(&mut self, x: f32, y: f32, cancelled: bool) -> Route {
        if !self.gliding() {
            self.reset();
            return Route::Keys;
        }
        if cancelled {
            self.reset();
        } else if self.lift > 0.0 && self.far.max(distance(x - self.x0, y - self.y0)) < self.lift {
            self.reset();
            // the key's tap where there is one, none in a split keyboard's gap
            if self.on_letter_down {
                return Route::TapKey;
            }
        } else {
            self.finish(x, y);
        }
        Route::Glide
    }

    pub fn has_glided(&self) -> bool {
        self.glided.is_some()
    }

    /// Once: across in key widths, down in [ROW_HEIGHT]s.
    pub fn take_glided(&mut self) -> Option<Vec<f32>> {
        self.glided.take()
    }

    fn finish(&mut self, x: f32, y: f32) {
        self.add(x, y);
        self.glided = Some(path(&self.points, self.keys.width, self.keys.height));
        self.reset();
    }

    fn reset(&mut self) {
        self.gesture.up();
        self.active = false;
        self.writing = false;
        self.pointer = NO_POINTER;
        self.points.clear();
    }
}

/// Rows of the height the decoder's radii are for, whatever the keys' shape (wide and short in landscape).
pub fn unit_y(key_height: f32) -> f32 {
    key_height / ROW_HEIGHT
}

pub fn path(points: &[f32], key_width: f32, key_height: f32) -> Vec<f32> {
    let unit_y = unit_y(key_height);
    points.iter().enumerate().map(|(i, p)| if i % 2 == 0 { p / key_width } else { p / unit_y }).collect()
}

/// In key widths: the split's least gap (0.12 of the width) is about 1.2 keys on a ten-letter row.
const GAP_MIN_WIDTH: f32 = 0.5;

/// The room between a split keyboard's halves, where a stroke may start: two same-row letters at least [GAP_MIN_WIDTH]
/// of a key apart (key spacing is far narrower, function keys sit at row ends). `boxes`: left, top, right, bottom of
/// each letter (the nine keys' may share one).
pub fn in_split_gap(boxes: &[[f32; 4]], x: f32, y: f32, key_width: f32) -> bool {
    let mut left = f32::NEG_INFINITY;
    let mut right = f32::INFINITY;
    for &[l, top, r, bottom] in boxes {
        // another row's: its letters stand elsewhere (⇧ is under A, not between letters)
        if y < top || y >= bottom {
            continue;
        }
        if x >= l && x < r {
            return false;
        }
        if r <= x {
            left = left.max(r);
        }
        if l >= x {
            right = right.min(l);
        }
    }
    left.is_finite() && right.is_finite() && right - left >= GAP_MIN_WIDTH * key_width
}

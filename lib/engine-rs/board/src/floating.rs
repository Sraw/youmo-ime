// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The floating keyboard's size and place (ime-core's `FloatingKeyboard`): kept at a [Spot], a share of its room each way,
//! so turning the screen keeps the corner.

use youmo_scene::kt::round_int;

use crate::recognizer::distance;

pub const SHARE: f32 = 0.7;
pub const MIN_DP: i32 = 300;
pub const MAX_DP: i32 = 420;
pub const MIN_HEIGHT_SHARE: f32 = 0.85;

/// The strip's three buttons fit here; fixed, so the keyboard does not jump as the layout changes.
pub const MIN_RESIZE_DP: i32 = 260;

/// A resize by TalkBack's 放大 or 缩小.
pub const STEP: f32 = 0.1;

// closer to 1 than this the keyboard does not change size, and a pivot would be far off
const NO_SCALE: f32 = 0.001;

// within a pixel of the room's edge: touching it (a place kept as a share comes back a hair off)
const EDGE_PX: f32 = 1.0;

/// Kotlin's `coerceAtLeast`, which keeps -0.0 and NaN.
pub(crate) fn at_least(v: f32, least: f32) -> f32 {
    if v < least { least } else { v }
}

/// Kotlin's `coerceIn`, which a NaN bound passes (`f32::clamp` panics on one); its ranges are never empty.
pub(crate) fn coerce_in(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// 0 the left (top) of the room it moves in, 1 the right (bottom).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
}

pub const DEFAULT: Spot = Spot { x: 0.5, y: 1.0 };

pub fn width_dp(screen_width_dp: i32) -> i32 {
    ((screen_width_dp as f32 * SHARE) as i32).clamp(MIN_DP, MAX_DP).min(screen_width_dp)
}

/// The docked height narrowed as its width is, but not past [MIN_HEIGHT_SHARE].
pub fn height(docked: i32, width_dp: i32, screen_width_dp: i32) -> i32 {
    (docked as f32 * text_scale(width_dp, screen_width_dp)) as i32
}

/// Shorter keys, smaller text: at the docked size a letter ran into the digit under it.
pub fn text_scale(width_dp: i32, screen_width_dp: i32) -> f32 {
    (width_dp as f32 / screen_width_dp.max(1) as f32).clamp(MIN_HEIGHT_SHARE, 1.0)
}

/// Everything scales by `resize` from its default width so keys keep their shape; the bars only widen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width_dp: i32,
    pub keys_height_px: i32,
    pub text_scale: f32,
    pub resize: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub min_dp: i32,
    pub max_dp: i32,
}

/// The dp width whose keys fill `px`.
fn fitting(px: f32, keys_px_per_dp: f32) -> i32 {
    if keys_px_per_dp <= 0.0 { i32::MAX } else { (px / keys_px_per_dp) as i32 }
}

/// Up to the docked width or what fits in `room_px` height; never narrower nor wider than its default [width_dp].
pub fn bounds(screen_width_dp: i32, docked_width_dp: i32, docked_keys_px: i32, bars_px: i32, room_px: i32) -> Bounds {
    let w0 = width_dp(screen_width_dp);
    let keys_px_per_dp = docked_keys_px as f32 * text_scale(w0, screen_width_dp) / w0.max(1) as f32;
    let fits = fitting((room_px - bars_px) as f32, keys_px_per_dp);
    Bounds { min_dp: MIN_RESIZE_DP.min(w0), max_dp: w0.max(docked_width_dp.min(fits)) }
}

/// `kept_width_dp` negative or NaN (a hand-edited backup): never resized, the default.
pub fn size(kept_width_dp: f32, screen_width_dp: i32, docked_keys_px: i32, bounds: Bounds) -> Size {
    let w0 = width_dp(screen_width_dp);
    let width_dp = if never(kept_width_dp) { w0 } else { rounded(kept_width_dp).clamp(bounds.min_dp, bounds.max_dp) };
    let resize = if width_dp == w0 { 1.0 } else { width_dp as f32 / w0.max(1) as f32 };
    let text_scale = text_scale(w0, screen_width_dp);
    Size { width_dp, keys_height_px: (docked_keys_px as f32 * text_scale * resize) as i32, text_scale, resize }
}

fn never(kept: f32) -> bool {
    kept.is_nan() || kept < 0.0
}

fn rounded(v: f32) -> i32 {
    round_int(v.into())
}

/// Kept per orientation; negative or NaN: never, so `old`.
pub fn kept_spot(x: f32, y: f32, old: Spot) -> Spot {
    if never(x) || never(y) { old } else { Spot { x, y } }
}

/// Grows away from the strip, unless it touches the room's edge on that side, where it could not grow.
pub fn grows_down(handle_bottom: bool, top: f32, bottom: f32, room_top: f32, room_bottom: f32) -> bool {
    if handle_bottom { bottom < room_bottom - EDGE_PX } else { top <= room_top + EDGE_PX }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    None,
    Min,
    Max,
}

/// The keyboard as a resize starts; `across_px` and `along_px` the room to the screen edges.
#[derive(Clone, Copy, Debug)]
pub struct Resized {
    pub width_dp: i32,
    pub density: f32,
    pub width_px: f32,
    pub height_px: f32,
    pub keys_height_px: f32,
    /// [grows_down].
    pub down: bool,
    pub across_px: f32,
    pub along_px: f32,
}

/// A resize by the left-end handle, a right corner staying.
#[derive(Clone, Copy, Debug)]
pub struct Resize {
    start: Resized,
    min_dp: i32,
    max_dp: i32,
}

impl Resize {
    pub fn new(start: Resized, bounds: Bounds) -> Self {
        let bars_px = start.height_px - start.keys_height_px;
        let keys_px_per_dp = start.keys_height_px / start.width_dp.max(1) as f32;
        let across = (start.across_px / start.density) as i32;
        let along = fitting(start.along_px - bars_px, keys_px_per_dp);
        // never pushed along, it stops at an edge; never less than it is
        let max_dp = bounds.max_dp.min(across).min(along).max(start.width_dp.min(bounds.max_dp)).max(bounds.min_dp);
        Self { start, min_dp: bounds.min_dp, max_dp }
    }

    /// By the move's share of its diagonal away from the staying corner.
    pub fn width_dp(&self, dx: f32, dy: f32) -> i32 {
        let s = &self.start;
        let diagonal = distance(s.width_px, s.height_px);
        if diagonal <= 0.0 {
            return s.width_dp;
        }
        let out = (-dx * s.width_px + (if s.down { dy } else { -dy }) * s.height_px) / diagonal;
        self.within(s.width_dp as f32 * (diagonal + out) / diagonal)
    }

    /// TalkBack's 放大 or 缩小: a tenth of it.
    pub fn step(&self, now_dp: i32, bigger: bool) -> i32 {
        self.within(now_dp as f32 * if bigger { 1.0 + STEP } else { 1.0 - STEP })
    }

    pub fn limit(&self, width_dp: i32) -> Limit {
        if width_dp >= self.max_dp {
            Limit::Max
        } else if width_dp <= self.min_dp {
            Limit::Min
        } else {
            Limit::None
        }
    }

    fn within(&self, dp: f32) -> i32 {
        rounded(dp).clamp(self.min_dp, self.max_dp)
    }
}

/// The height it moves in, px from `top_inset` down. `over_bar`: the mark may go over the system bar, which takes no
/// touch of ours and, a gesture bar's, is bare between its end buttons; a button bar's scrim hides it, so there it
/// goes above.
pub fn room(window_height: f32, top_inset: f32, bottom_inset: f32, mark: f32, over_bar: bool) -> f32 {
    window_height - top_inset - if over_bar { bottom_inset.max(mark) } else { bottom_inset + mark }
}

/// The mark's margin above the window's bottom: right under the keyboard's lowest place ([room]).
pub fn mark_margin(bottom_inset: i32, mark: i32, over_bar: bool) -> i32 {
    if over_bar { (bottom_inset - mark).max(0) } else { bottom_inset }
}

pub fn place(spot: Spot, (w, h): (f32, f32), (parent_w, parent_h): (f32, f32)) -> (f32, f32) {
    let at = |share: f32, room: f32| share.clamp(0.0, 1.0) * at_least(room, 0.0);
    (at(spot.x, parent_w - w), at(spot.y, parent_h - h))
}

pub fn spot(left: f32, top: f32, (w, h): (f32, f32), (parent_w, parent_h): (f32, f32)) -> Spot {
    let share = |at: f32, room: f32| if room <= 0.0 { 1.0 } else { (at / room).clamp(0.0, 1.0) };
    Spot { x: share(left, parent_w - w), y: share(top, parent_h - h) }
}

/// Let go of by the docked grip: the drag goes on from `grip` under the finger, kept within the room.
pub fn under_finger(finger: (f32, f32), grip: (f32, f32), size: (f32, f32), parent_w: f32, room: f32) -> Spot {
    spot(finger.0 - grip.0, finger.1 - grip.1, size, (parent_w, room))
}

/// Docked to floating, along one axis: the docked size over its own.
pub fn start_scale(from_size: f32, to_size: f32) -> f32 {
    if to_size <= 0.0 { 1.0 } else { from_size / to_size }
}

/// The pivot its [start_scale] is about, so scaled it covers the docked keyboard exactly and a drag carries the shrink.
pub fn pivot(from: f32, from_size: f32, to: f32, to_size: f32) -> f32 {
    let shrink = 1.0 - start_scale(from_size, to_size);
    if shrink.abs() < NO_SCALE { to_size / 2.0 } else { (from - to) / shrink }
}

/// As round as the keys, nested round the corner keys; unbordered keys are square, so the margin alone.
pub fn corner_dp(key_radius: i32, h_margin: i32, v_margin: i32, bordered: bool) -> i32 {
    if key_radius == 0 { 0 } else { (if bordered { key_radius } else { 0 }) + h_margin.min(v_margin) }
}

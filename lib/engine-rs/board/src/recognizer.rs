// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A key's touch arithmetic (ime-core's `KeyGestureRecognizer`): left the key, swipe steps, click, double tap. It runs
//! no timers, only says when to cancel them; times are caller-supplied ms.

use crate::steps::{CrossSteps, SwipeSteps};

/// Platform pointer ids run 0 to 31 (MotionEvent's).
pub const POINTER_IDS: usize = 32;

/// How the key takes touches. Frozen at touch-down: a setting flipped mid-touch never judges half a gesture by another
/// rule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub long_press: bool,
    pub repeat: bool,
    pub swipe: bool,
    pub swipe_repeat: bool,
    pub double_tap: bool,
    /// One axis per touch, picked at the first move past the slop: a cursor moved then lifted a little is no swipe up.
    pub axis_lock: bool,
    pub swipe_threshold_x: f32,
    pub swipe_threshold_y: f32,
    /// After a sideways step, vertical steps of this size: the space's cursor moves up and down. 0 counts none.
    pub cross_step_y: f32,
    pub double_tap_timeout_ms: i64,
    /// A key that types: its tap is the key pressed until the finger is this far from where it came down, in the key's
    /// widths and heights, not when it leaves the key; a tap rolled off toward the next key still types.
    /// 0: a slide off the key takes the press back (a function key's, where a wrong 发送 costs more than a lost tap).
    pub cancel_distance_keys: f32,
    /// Both swipe directions off: with `cancel_distance_keys`, no step reached keeps the press a tap's.
    pub swipes_off: bool,
    /// A step across is a swipe to type in the tap's place too: a character key's while left or right is on.
    pub across_types: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            long_press: false,
            repeat: false,
            swipe: false,
            swipe_repeat: false,
            double_tap: false,
            axis_lock: false,
            swipe_threshold_x: 24.0,
            swipe_threshold_y: 24.0,
            cross_step_y: 0.0,
            double_tap_timeout_ms: 0,
            cancel_distance_keys: 0.0,
            swipes_off: false,
            across_types: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MoveOutcome {
    pub count_x: i32,
    pub count_y: i32,
    /// Vertical steps of `cross_step_y` once this touch has taken a sideways step.
    pub count_cross_y: i32,
    pub dispatch_move: bool,
    pub cancel_long_press: bool,
    pub cancel_repeat: bool,
    pub release_pressed_state: bool,
    /// `tap_gone` no more: a swipe step reached after it, the lift that swipe's.
    pub press_again: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpOutcome {
    None,
    Click,
    /// A click that completes a double tap rather than starting one.
    DoubleTap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    X,
    Y,
}

/// One finger's place and state, as two fingers come down on one key (14 键's UI for "ui"): each measured from where it
/// came down. `far` and `off` once, and for good: back on the key it stays no tap, as one slid off and back is.
#[derive(Clone, Copy, Debug, Default)]
struct Finger {
    far: bool,
    off: bool,
    x: f32,
    y: f32,
    // down and not yet reset: the touch's shared state (swipes, axis, settings) lasts till the last of them lifts
    held: bool,
}

#[derive(Clone, Debug, Default)]
pub struct KeyGestureRecognizer {
    touch_slop: f32,
    pub view_width: i32,
    pub view_height: i32,
    pub live: Settings,
    frozen: Option<Settings>,
    fingers: [Finger; POINTER_IDS],
    // the finger of the last event
    pointer: usize,
    gesture_consumed: bool,
    swipe_repeat_triggered: bool,
    swipe_x: SwipeSteps,
    swipe_y: SwipeSteps,
    // `cross_step_y`'s, started at the first sideways step
    cross_y: CrossSteps,
    swiped_y: bool,
    swiped_x: bool,
    locked_axis: Option<Axis>,
    maybe_double_tap: bool,
    // for a drag past the slop on a key whose swipe repeats
    down_x: f32,
    down_y: f32,
    last_x: f32,
    last_click_time: i64,
}

impl KeyGestureRecognizer {
    pub fn new(touch_slop: f32) -> Self {
        Self { touch_slop, ..Default::default() }
    }

    fn settings(&self) -> Settings {
        self.frozen.unwrap_or(self.live)
    }

    fn finger(&mut self) -> &mut Finger {
        &mut self.fingers[self.pointer]
    }

    fn went_far(&self) -> bool {
        self.fingers[self.pointer].far
    }

    /// The finger of the last call's: left the key's slop-expanded bounds at some point.
    pub fn touch_moved_outside(&self) -> bool {
        self.fingers[self.pointer].off
    }

    /// No tap, for the finger of the last call: off the key, or with `cancel_distance_keys`, that far from where it
    /// came down.
    pub fn slid_off(&self) -> bool {
        if self.settings().cancel_distance_keys > 0.0 { self.went_far() } else { self.touch_moved_outside() }
    }

    /// With `cancel_distance_keys`: gone that far with no swipe step to type in its place, the lift types nothing.
    /// The key looks pressed no more, and shows nothing. Not once a listener took the touch (a long press's popup).
    /// For the finger of the last call, as `slid_off`.
    pub fn tap_gone(&self) -> bool {
        let settings = self.settings();
        settings.cancel_distance_keys > 0.0
            && self.went_far()
            && !self.gesture_consumed
            && (settings.swipes_off
                || self.swipe_y.total() == 0 && (!settings.across_types || self.swipe_x.total() == 0))
    }

    pub fn gesture_consumed(&self) -> bool {
        self.gesture_consumed
    }

    pub fn swipe_total_x(&self) -> i32 {
        self.swipe_x.total()
    }

    pub fn swipe_total_y(&self) -> i32 {
        self.swipe_y.total()
    }

    /// Reached a step at some point, though maybe back at 0: swiped and taken back.
    pub fn swiped_y(&self) -> bool {
        self.swiped_y
    }

    /// The same across.
    pub fn swiped_x(&self) -> bool {
        self.swiped_x
    }

    /// Expanded by `touch_slop` on every side, matching the view.
    pub fn point_in_view(&self, x: f32, y: f32) -> bool {
        let slop = self.touch_slop;
        -slop <= x && -slop <= y && x < self.view_width as f32 + slop && y < self.view_height as f32 + slop
    }

    pub fn on_down(&mut self, x: f32, y: f32, pointer_id: i32) {
        self.pointer = slot(pointer_id);
        // the same id down again: its lift never came, so no finger of that touch is still down
        if self.finger().held {
            self.fingers.iter_mut().for_each(|f| f.held = false);
        }
        if !self.any_held() {
            self.frozen = Some(self.live);
        }
        *self.finger() = Finger { far: false, off: false, x, y, held: true };
        self.down_x = x;
        self.down_y = y;
        self.last_x = x;
        if self.settings().swipe {
            self.swipe_x.last = x;
            self.swipe_y.last = y;
        }
    }

    /// A consumed gesture keeps the tap from being a click.
    pub fn mark_gesture_consumed(&mut self) {
        self.gesture_consumed = true;
    }

    fn any_held(&self) -> bool {
        self.fingers.iter().any(|f| f.held)
    }

    fn dragged_past_slop(&self, x: f32) -> bool {
        let settings = self.settings();
        settings.swipe && settings.swipe_repeat && (x - self.down_x).abs() > self.touch_slop
    }

    /// Asked at the timer as on each move, so the outcome does not hang on which comes first.
    pub fn long_press_may_fire(&self) -> bool {
        !self.dragged_past_slop(self.last_x)
    }

    pub fn on_move(
        &mut self,
        x: f32,
        y: f32,
        long_press_triggered: bool,
        repeat_started: bool,
        pointer_id: i32,
    ) -> MoveOutcome {
        let settings = self.settings();
        let mut out = MoveOutcome::default();
        self.pointer = slot(pointer_id);
        let was_off = self.touch_moved_outside();
        let was_gone = self.tap_gone();
        if !was_off && !self.point_in_view(x, y) {
            self.finger().off = true;
            out.cancel_long_press = settings.long_press;
            out.cancel_repeat = settings.repeat;
        }
        self.note_far(x, y, settings.cancel_distance_keys);
        // a slow sideways drag past the slop on a repeating swipe is that swipe though no step is reached yet:
        // it cancels the long press. A pending repeat is still cancelled only by a real step
        self.last_x = x;
        if !long_press_triggered && !repeat_started && self.dragged_past_slop(x) {
            out.cancel_long_press = settings.long_press;
        }
        // once a long press or repeat has fired, the gesture belongs to them
        if settings.swipe && !long_press_triggered && !repeat_started {
            // both axes read the *previous* anchor, so consume before moving it; none moves while the axis is unpicked
            if !self.axis_pending(x, y, settings.axis_lock) {
                out.count_x = self.steps_x(x, settings.swipe_threshold_x);
                out.count_y = self.steps_y(y, settings.swipe_threshold_y);
            }
            out.count_cross_y = self.cross_y.step(y, out.count_x, settings.cross_step_y);
            if out.count_x != 0 || out.count_y != 0 {
                self.swipe_repeat_triggered |= settings.swipe_repeat;
                out.cancel_long_press |= settings.long_press;
                out.cancel_repeat |= settings.repeat;
            }
            out.dispatch_move = true;
        }
        // the look shows what the lift would do: a typing key's till its tap is gone (a long press's popup owns it),
        // another's as it leaves the key where no swipe decides
        out.release_pressed_state = if settings.cancel_distance_keys > 0.0 {
            !long_press_triggered && !was_gone && self.tap_gone()
        } else {
            !was_off && self.touch_moved_outside() && (repeat_started || !settings.swipe)
        };
        out.press_again = was_gone && !self.tap_gone();
        out
    }

    fn note_far(&mut self, x: f32, y: f32, keys: f32) {
        if self.went_far() {
            return;
        }
        let Finger { x: down_x, y: down_y, off, .. } = self.fingers[self.pointer];
        let (width, height) = (self.view_width, self.view_height);
        self.finger().far = if keys <= 0.0 {
            false
        } else if width <= 0 || height <= 0 {
            // a key of no size yet is left at its edge
            off
        } else {
            let (across, down) = ((x - down_x) / width as f32, (y - down_y) / height as f32);
            distance(across, down) >= keys
        };
    }

    // `axis_lock`: still unpicked within the slop; picked by which way it went further
    fn axis_pending(&mut self, x: f32, y: f32, lock: bool) -> bool {
        if !lock || self.locked_axis.is_some() {
            return false;
        }
        let dx = (x - self.down_x).abs();
        let dy = (y - self.down_y).abs();
        if dx <= self.touch_slop && dy <= self.touch_slop {
            return true;
        }
        self.locked_axis = Some(if dx >= dy { Axis::X } else { Axis::Y });
        false
    }

    fn steps_x(&mut self, x: f32, threshold: f32) -> i32 {
        let steps = if self.locked_axis == Some(Axis::Y) { 0 } else { self.swipe_x.consume(x, threshold) };
        self.swipe_x.last = x;
        self.swiped_x |= self.swipe_x.total() != 0;
        steps
    }

    fn steps_y(&mut self, y: f32, threshold: f32) -> i32 {
        let steps = if self.locked_axis == Some(Axis::X) { 0 } else { self.swipe_y.consume(y, threshold) };
        self.swipe_y.last = y;
        self.swiped_y |= self.swipe_y.total() != 0;
        steps
    }

    /// Before `on_up`: the lift's point need not have come as a move (`input motionevent`). Off the key only from a
    /// press that came down on it: one counted to the key from its row's margin is not taken back for that.
    pub fn lift_at(&mut self, x: f32, y: f32, pointer_id: i32) {
        self.pointer = slot(pointer_id);
        let Finger { x: down_x, y: down_y, .. } = self.fingers[self.pointer];
        if self.point_in_view(down_x, down_y) && !self.point_in_view(x, y) {
            self.finger().off = true;
        }
        self.note_far(x, y, self.settings().cancel_distance_keys);
    }

    /// Call before `reset_for_next_touch`. `now_ms` on a clock that does not jump (the event's time).
    pub fn on_up(
        &mut self,
        now_ms: i64,
        long_press_triggered: bool,
        repeat_started: bool,
        pointer_id: i32,
    ) -> UpOutcome {
        self.pointer = slot(pointer_id);
        if self.slid_off()
            || long_press_triggered
            || repeat_started
            || self.swipe_repeat_triggered
            || self.gesture_consumed
        {
            // a touch that was no click ends a pending double tap: tap, slide off, tap does not lock caps
            self.maybe_double_tap = false;
            return UpOutcome::None;
        }
        let settings = self.settings();
        if !settings.double_tap {
            return UpOutcome::Click;
        }
        let double = self.maybe_double_tap && now_ms - self.last_click_time <= settings.double_tap_timeout_ms;
        self.maybe_double_tap = !double;
        self.last_click_time = now_ms;
        if double { UpOutcome::DoubleTap } else { UpOutcome::Click }
    }

    /// The lifted finger's own state; the touch's shared state only once no other finger is down on the key, so a
    /// lifted finger's swipe steps and consumed gesture also count for the one still down (rare; accepted).
    /// Double-tap state survives: that is what lets the next touch complete one.
    pub fn reset_for_next_touch(&mut self) {
        let settings = self.settings();
        let finger = self.finger();
        finger.far = false;
        finger.off = false;
        finger.held = false;
        if self.any_held() {
            return;
        }
        self.frozen = None;
        self.swiped_y = false;
        self.swiped_x = false;
        self.locked_axis = None;
        self.cross_y.reset();
        if settings.swipe {
            if settings.swipe_repeat {
                self.swipe_repeat_triggered = false;
            }
            self.swipe_x.reset();
            self.swipe_y.reset();
        }
        // on any key: a listener may consume a gesture on one that does not swipe
        self.gesture_consumed = false;
    }

    pub fn cancel(&mut self) {
        let double_tap = self.settings().double_tap;
        self.fingers.iter_mut().for_each(|f| f.held = false);
        self.reset_for_next_touch();
        for f in &mut self.fingers {
            f.far = false;
            f.off = false;
        }
        if double_tap {
            self.maybe_double_tap = false;
            self.last_click_time = 0;
        }
    }
}

/// Kotlin's `hypot` of two Floats: worked out in doubles.
pub fn distance(dx: f32, dy: f32) -> f32 {
    f64::from(dx).hypot(f64::from(dy)) as f32
}

fn slot(pointer_id: i32) -> usize {
    usize::try_from(pointer_id).ok().filter(|&i| i < POINTER_IDS).unwrap_or(0)
}

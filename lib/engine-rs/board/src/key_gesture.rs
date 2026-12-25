// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A key's touch, apart from whatever draws it (ime-core's `KeyGesture`): decodes the finger's steps and asks the
//! platform to `wake` it when the clock says. What a gesture means is the recognizer's, when a hold fires the clock's.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Arc;

use crate::hold::{BackspaceHold, KeyHoldClock};
use crate::posted::NEVER;
use crate::recognizer::{KeyGestureRecognizer, POINTER_IDS, Settings, UpOutcome};

pub const INVALID_POINTER: i32 = -1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Down,
    Up,
    Move,
    /// The system took the touch away.
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GestureType {
    Down,
    Move,
    Up,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub kind: GestureType,
    pub consumed: bool,
    pub x: f32,
    pub y: f32,
    pub count_x: i32,
    pub count_y: i32,
    pub total_x: i32,
    pub total_y: i32,
    /// An Up for a touch the system took away: end what it shows, type nothing.
    pub cancelled: bool,
    /// Reached a step at some point this touch, though `total_y` may be back at 0.
    pub swiped_y: bool,
    /// The same across.
    pub swiped_x: bool,
    /// Finger up negative.
    pub count_cross_y: i32,
    /// [KeyGestureRecognizer::tap_gone]: the lift types nothing.
    pub tap_gone: bool,
    /// An Up's: no other finger down on the key, whose pressed look and bubble stay for it.
    pub last_finger: bool,
}

/// The key and the platform's services, called on the touch's thread. What acts gets the gesture too: a click reads
/// its places, a long press may cancel the touch.
pub trait Key {
    /// Px: a finger past it has left the key.
    fn size(&self) -> (i32, i32);
    fn enabled(&self) -> bool;
    /// Monotonic ms, `wake_at`'s clock.
    fn uptime_ms(&self) -> i64;
    /// A live setting, read at every event; a hold's delay is its down's.
    fn long_press_delay_ms(&self) -> i64;
    /// Wake the gesture at this uptime; [NEVER] calls off the one set. One at a time: a call replaces the last. Never
    /// called from inside [KeyGesture::wake], which returns the next time instead.
    fn wake_at(&mut self, at_ms: i64);
    fn buzz(&mut self, long_press: bool);
    fn sound(&mut self);
    /// Told every time, a change or not, as Android's View.setPressed is.
    fn show_pressed(&mut self, pressed: bool);
    /// For a ripple's start.
    fn hotspot(&mut self, _x: f32, _y: f32) {}
    fn click(&mut self, gesture: &mut KeyGesture);
    /// Whether it took the touch.
    fn long_click(&mut self, gesture: &mut KeyGesture) -> bool;
    fn double_tap(&mut self, gesture: &mut KeyGesture);
    fn repeat(&mut self, gesture: &mut KeyGesture);
    /// Whether it took the touch.
    fn on_gesture(&mut self, gesture: &mut KeyGesture, event: &Event) -> bool;
    /// Asked as the long press would fire: where not, neither felt nor told, the touch still a tap (a named key's list
    /// off or empty).
    fn long_press_now(&self) -> bool {
        true
    }
    /// [Settings::swipes_off], asked at each down: the setting is live.
    fn swipes_off(&self) -> bool {
        false
    }
    /// [Settings::swipe_threshold_x] where the key's sideways swipe follows a live setting, asked at each down.
    fn swipe_across(&self) -> Option<f32> {
        None
    }
    /// [KeyGesture::hold] is the new one.
    fn hold_began(&mut self, _gesture: &mut KeyGesture) {}
}

/// Where in its key a finger came down: 0 to 1, left to right and top to bottom; NaN where none.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub across: f32,
    pub down: f32,
}

impl Place {
    const NONE: Self = Self { across: f32::NAN, down: f32::NAN };

    fn of(x: f32, y: f32, (width, height): (i32, i32)) -> Self {
        let share = |at: f32, size: i32| if size > 0 { at / size as f32 } else { f32::NAN };
        Self { across: share(x, width), down: share(y, height) }
    }
}

pub struct KeyGesture {
    recognizer: KeyGestureRecognizer,
    long_press_triggered: bool,
    // told, whether or not it took the touch: a popup may be up
    long_press_told: bool,
    clock: KeyHoldClock,
    woken_for: i64,
    // in `wake`: what it sets is returned, not asked for
    waking: bool,
    touch_pointer: i32,
    // nearest what was aimed at, as a lift is dragged off it
    down_at: Place,
    // per finger id: typed fast, a second finger comes down on the same key (14 键's UI for "ui") before the first
    // lifts, and each lift keeps its own place
    downs: [Place; POINTER_IDS],
    click_at: Place,
    fell_at: Place,
    hold: Arc<BackspaceHold>,
    pub long_press_feedback: bool,
}

impl KeyGesture {
    pub fn new(touch_slop: f32) -> Self {
        Self {
            recognizer: KeyGestureRecognizer::new(touch_slop),
            long_press_triggered: false,
            long_press_told: false,
            clock: KeyHoldClock::default(),
            woken_for: NEVER,
            waking: false,
            touch_pointer: INVALID_POINTER,
            down_at: Place::NONE,
            downs: [Place::NONE; POINTER_IDS],
            click_at: Place::NONE,
            fell_at: Place::NONE,
            hold: Arc::default(),
            long_press_feedback: true,
        }
    }

    /// The next touch's; `swipes_off` and the double tap's window are set here at each event.
    pub fn settings(&mut self) -> &mut Settings {
        &mut self.recognizer.live
    }

    pub fn touch_pointer(&self) -> i32 {
        self.touch_pointer
    }

    /// For the click alone: set as the finger lifts, cleared once the click returns. None for a click no touch made
    /// (TalkBack), and where the touch slid off ([KeyGestureRecognizer::slid_off]) or swiped past the threshold. A
    /// swipe's own click and a stroke lifted short have it: neighbour correction reads where it landed.
    pub fn click_at(&self) -> Place {
        self.click_at
    }

    /// However far the touch went; none for a click no touch made. The engine reads a neighbouring key by it.
    pub fn fell_at(&self) -> Place {
        self.fell_at
    }

    /// Made anew at each down. Once seen stopped (what was typed as it began all deleted) the key repeats no more; it
    /// stops on the host's thread, so a repeat or two on their way are felt, not sent.
    pub fn hold(&self) -> &Arc<BackspaceHold> {
        &self.hold
    }

    fn no_places(&mut self) {
        self.click_at = Place::NONE;
        self.fell_at = Place::NONE;
    }

    /// Unconditionally: had a flag been turned off while the finger was down, a check here would leave a repeat running
    /// for good.
    fn stop_timers(&mut self, key: &mut dyn Key) {
        self.long_press_triggered = false;
        self.long_press_told = false;
        self.clock.stop();
        self.rewake(key);
    }

    fn rewake(&mut self, key: &mut dyn Key) {
        let at = self.clock.wake_at();
        // a move re-asks every step: the timer already set stays
        if self.waking || at == self.woken_for {
            return;
        }
        self.woken_for = at;
        key.wake_at(at);
    }

    /// The time [Key::wake_at] asked for came, and that timer is spent: the next to set is returned, [NEVER] for none.
    /// A late or stray call is harmless.
    pub fn wake(&mut self, key: &mut dyn Key, now_ms: i64) -> i64 {
        self.waking = true;
        let ticked = catch_unwind(AssertUnwindSafe(|| self.tick(key, now_ms)));
        self.waking = false;
        if let Err(panic) = ticked {
            resume_unwind(panic);
        }
        self.woken_for = self.clock.wake_at();
        self.woken_for
    }

    fn tick(&mut self, key: &mut dyn Key, now_ms: i64) {
        let due = self.clock.tick(now_ms);
        if due.long_press && self.recognizer.long_press_may_fire() && key.long_press_now() {
            if self.long_press_feedback {
                key.buzz(true);
            }
            self.long_press_told = true;
            self.long_press_triggered = key.long_click(self);
        }
        // the long press may have stopped the touch, as two timers it would have taken the repeat with it
        if due.repeat && self.clock.repeat_armed() {
            if key.enabled() && !self.hold.stopped() {
                key.repeat(self);
            } else {
                self.clock.cancel_repeat();
            }
        }
    }

    pub fn cancel_gestures(&mut self, key: &mut dyn Key) {
        self.downs = [Place::NONE; POINTER_IDS];
        key.show_pressed(false);
        self.stop_timers(key);
        // unlike a normal lift, a cancel also forgets a pending double tap (and resets the rest)
        self.recognizer.cancel();
    }

    /// The platform's touch, on [Key::wake_at]'s thread. `pointer_id`: a small number the platform reuses, only 0 to 31
    /// taking part in several fingers; `event_time`: monotonic ms, only its differences used (a double tap).
    pub fn on_touch(
        &mut self,
        key: &mut dyn Key,
        action: Action,
        x: f32,
        y: f32,
        pointer_id: i32,
        event_time: i64,
    ) -> bool {
        // per touch: the key's size changes with the scene's
        (self.recognizer.view_width, self.recognizer.view_height) = key.size();
        // a double tap's window is the long press's, else the two drift apart after the user changes it
        let long_press_delay = key.long_press_delay_ms();
        self.recognizer.live.double_tap_timeout_ms = long_press_delay;
        match action {
            Action::Down => {
                self.down(key, x, y, pointer_id, long_press_delay);
                return key.enabled();
            }
            Action::Up => self.up(key, x, y, pointer_id, event_time),
            Action::Move => return self.moved(key, x, y, pointer_id),
            Action::Cancel => {
                self.no_places();
                self.dispatch(
                    key,
                    pointer_id,
                    Event { cancelled: true, ..self.event(GestureType::Up, pointer_id, x, y) },
                );
                self.cancel_gestures(key);
            }
        }
        true
    }

    fn down(&mut self, key: &mut dyn Key, x: f32, y: f32, pointer_id: i32, long_press_delay: i64) {
        if !key.enabled() {
            return;
        }
        // split from the keyboard's touch, the event keeps the finger's id
        self.touch_pointer = pointer_id;
        self.down_at = Place::of(x, y, key.size());
        if let Some(i) = finger(pointer_id) {
            self.downs[i] = self.down_at;
        }
        self.no_places();
        if self.long_press_told {
            self.recognizer.under_popup(pointer_id);
        }
        key.hotspot(x, y);
        key.show_pressed(true);
        key.buzz(false);
        key.sound();
        self.dispatch(key, pointer_id, self.event(GestureType::Down, pointer_id, x, y));
        if self.recognizer.live.repeat {
            self.hold = Arc::default();
            key.hold_began(self);
        }
        let Settings { long_press, repeat, .. } = self.recognizer.live;
        self.clock.down(key.uptime_ms(), long_press_delay, long_press, repeat);
        self.rewake(key);
        self.recognizer.live.swipes_off = key.swipes_off();
        let across = key.swipe_across();
        if let Some(threshold) = across {
            self.recognizer.live.swipe_threshold_x = threshold;
        }
        self.recognizer.live.across_types = across.is_some();
        self.recognizer.on_down(x, y, pointer_id);
    }

    /// After its touch was cancelled for a stroke that, lifted short, was none.
    pub fn tap(&mut self, key: &mut dyn Key, x: f32, y: f32) {
        if !key.enabled() {
            return;
        }
        self.click_at = Place::of(x, y, key.size());
        self.fell_at = self.click_at;
        key.click(self);
        self.no_places();
    }

    fn up(&mut self, key: &mut dyn Key, x: f32, y: f32, pointer_id: i32, event_time: i64) {
        let mut at = self.down_at;
        if let Some(i) = finger(pointer_id).filter(|&i| !self.downs[i].across.is_nan()) {
            at = std::mem::replace(&mut self.downs[i], Place::NONE);
        }
        let alone = self.alone(pointer_id);
        if alone {
            key.show_pressed(false);
        }
        // a swipe whose slot is nothing clicks the key at its Up: where it came down
        self.click_at = at;
        self.fell_at = at;
        // first: the event's steps are this finger's, not those of the one that moved last
        self.recognizer.lift_at(x, y, pointer_id);
        self.dispatch(key, pointer_id, Event { last_finger: alone, ..self.event(GestureType::Up, pointer_id, x, y) });
        let outcome =
            self.recognizer.on_up(event_time, self.long_press_triggered, self.clock.repeat_started(), pointer_id);
        // if it stayed a tap, past no threshold: where it came down, though it rolled off the key (14 键's half-key
        // correction). Not on every Move, which a grouped key dispatches however little the finger moved. The total is
        // signed, so a swipe a step and back counts as a tap, as it clicks anyway
        let r = &self.recognizer;
        let tapped = !r.slid_off() && r.swipe_total_x() == 0 && r.swipe_total_y() == 0;
        self.click_at = if tapped { at } else { Place::NONE };
        self.stop_timers(key);
        self.recognizer.reset_for_next_touch();
        match outcome {
            UpOutcome::None => {}
            UpOutcome::Click => key.click(self),
            UpOutcome::DoubleTap => key.double_tap(self),
        }
        self.no_places();
    }

    fn moved(&mut self, key: &mut dyn Key, x: f32, y: f32, pointer_id: i32) -> bool {
        if !key.enabled() {
            return false;
        }
        key.hotspot(x, y);
        let outcome = self.recognizer.on_move(x, y, self.long_press_triggered, self.clock.repeat_started(), pointer_id);
        if outcome.cancel_long_press {
            self.clock.cancel_long_press();
        }
        if outcome.cancel_repeat {
            self.clock.cancel_repeat();
        }
        self.rewake(key);
        // another finger still down on the key keeps it pressed, its bubble too (14 键's UI typed fast)
        let alone = self.alone(pointer_id);
        if outcome.release_pressed_state && alone {
            key.show_pressed(false);
        }
        if outcome.press_again {
            key.show_pressed(true);
        }
        if outcome.dispatch_move {
            let event = Event {
                count_x: outcome.count_x,
                count_y: outcome.count_y,
                count_cross_y: outcome.count_cross_y,
                tap_gone: self.recognizer.tap_gone() && alone,
                ..self.event(GestureType::Move, pointer_id, x, y)
            };
            self.dispatch(key, pointer_id, event);
        }
        true
    }

    fn alone(&self, pointer_id: i32) -> bool {
        let own = finger(pointer_id);
        self.downs.iter().enumerate().all(|(i, d)| Some(i) == own || d.across.is_nan())
    }

    fn event(&self, kind: GestureType, pointer_id: i32, x: f32, y: f32) -> Event {
        let r = &self.recognizer;
        Event {
            kind,
            consumed: r.gesture_consumed(pointer_id),
            x,
            y,
            count_x: 0,
            count_y: 0,
            total_x: r.swipe_total_x(),
            total_y: r.swipe_total_y(),
            cancelled: false,
            swiped_y: r.swiped_y(),
            swiped_x: r.swiped_x(),
            count_cross_y: 0,
            tap_gone: false,
            last_finger: true,
        }
    }

    fn dispatch(&mut self, key: &mut dyn Key, pointer_id: i32, event: Event) {
        if key.on_gesture(self, &event) {
            // a long press's popup is the key's: no finger on it taps
            self.recognizer.mark_gesture_consumed(pointer_id, self.long_press_told);
        }
    }
}

fn finger(pointer_id: i32) -> Option<usize> {
    usize::try_from(pointer_id).ok().filter(|&i| i < POINTER_IDS)
}

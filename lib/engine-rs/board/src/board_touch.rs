// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Glide typing on a keyboard's letters (ime-core's `GlideInputTouch`): while it glides the keys have none of the
//! touch, cancelled as it starts. Where [Port::strokes] says so the touch is a stroke (笔画筛选) instead, started far
//! sooner; lifted short of [Port::stroke_lift] it was a tap ([Port::tap_key]); lifted quick and short it waits a moment
//! ([BoardTouch::wake_at]): a letter down meanwhile tells, by what its own touch turns out to be, a tap or another
//! stroke. Where [Port::writes] says so, a touch down in the letter area ([Port::writing_area]) is ink written there,
//! before any glide or stroke filter. Two fingers swiped together on the letters are a [crate::two_finger] gesture
//! where [Port::two_fingers] says so.

use crate::glide::{GlideDown, GlideKeys, GlideTouch, NO_POINTER, Route, Ways, in_split_gap, unit_y};
use crate::posted::NEVER;
use crate::stroke_shape::classify;
use crate::swipe_slots::Way;
use crate::two_finger::TwoFinger;

/// How long a quick short stroke waits after its lift: fast typing's next key comes down within ~40ms, a stroke drawn
/// on purpose is looked at first.
const HOLD_MS: i64 = 150;

/// A key's rectangle as Android's Rect reads one: in the platform's pixels, rounded by its side (iOS's points scaled
/// first). Empty where the key is nowhere now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Cell {
    fn width(self) -> f32 {
        (self.right - self.left) as f32
    }

    fn height(self) -> f32 {
        (self.bottom - self.top) as f32
    }

    fn centre(self) -> (f32, f32) {
        ((self.left + self.right) as f32 * 0.5, (self.top + self.bottom) as f32 * 0.5)
    }

    /// The place cut to whole pixels.
    fn contains(self, x: f32, y: f32) -> bool {
        let (x, y) = (x as i32, y as i32);
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// The keyboard's side; read at each touch. Places are in the keyboard's pixels.
pub trait Port {
    /// An input method that reads a glide, the setting on, a field where words are typed.
    fn enabled(&self) -> bool;

    /// UTF-16 letters where the scene draws them: the nine keys' several on one.
    fn letters(&self) -> Vec<(u16, Cell)>;

    fn long_press_ms(&self) -> i64;
    fn strokes(&self) -> bool;
    fn stroked(&mut self, path: &[f32]);

    /// In pixels, for a key `key_height` px tall (笔画筛选灵敏度, [crate::stroke_lift::StrokeLift::px]).
    fn stroke_lift(&self, key_height: f32) -> f32;

    /// With 只从没有下滑命令的键起笔 on, the key at a down has a swipe down of its own: no stroke starts on it.
    fn key_only(&mut self, _x: f32, _y: f32) -> bool {
        false
    }

    /// A stroke lifted short of `stroke_lift`.
    fn tap_key(&mut self, x: f32, y: f32);

    /// The key under a place, to know it is still the one there once the keys have changed.
    fn key_at(&self, _x: f32, _y: f32) -> Option<u32> {
        None
    }

    /// Besides the letters (九键's 1): the gap between one and a letter goes as between two letters.
    fn stroke_keys(&self) -> Vec<Cell>;

    /// The user's own swipe ways of the key at a stroke's down, which a stroke along gives way to.
    fn own_ways(&mut self, x: f32, y: f32) -> Ways;

    /// A key's own swipe holds its touch now (滑选, a menu it opened): no glide nor stroke takes the touch from it.
    fn key_holds(&self) -> bool;

    fn writes(&self) -> bool;

    /// There is a pad to write on and its recognizer loads. The pad asked about takes [Port::ink] till the next down,
    /// whatever pad the keyboard has by then.
    fn ink_loadable(&mut self) -> bool;
    fn ink(&mut self, ink: Ink);

    /// The letters' hit areas and Shift's.
    fn writing_area(&self, x: f32, y: f32) -> bool;

    /// `centres`: every key a letter has (the split keyboard's G and V are on both halves), in the path's units.
    fn glided(&mut self, path: &[f32], centres: &[(u16, (f32, f32))]);

    /// Only where the touch is made `traced`.
    fn trace(&mut self, _trace: Trace) {}

    /// 两指手势 on, and no screen reader, which takes two fingers itself.
    fn two_fingers(&self) -> bool {
        false
    }

    /// Two fingers swiped `way` together, their keys' touches cancelled.
    fn two_finger(&mut self, _way: Way) {}
}

/// Ink written on the keys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Down(f32, f32),
    Move(f32, f32),
    Up(i64),
    /// The strokes before still end their piece.
    Cancel,
}

/// What the stroke threshold's log (a debug build's) is told of a touch down on a letter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trace {
    Down {
        x: f32,
        y: f32,
        time: i64,
        cell: Cell,
        stroking: bool,
        long_press_ms: i64,
    },
    Move(f32, f32),
    /// Its keys cancelled.
    Started(i64),
    OtherFinger,
    /// None where it was no stroke.
    Read(Option<char>),
    Tapped,
    Up {
        time: i64,
        cancelled: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Down,
    PointerDown,
    Move,
    PointerUp,
    Up,
    Cancel,
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    pub id: i32,
    pub x: f32,
    pub y: f32,
}

/// One touch event in Android's MotionEvent shape; `index` is the pointer that went down or up. A platform that hands
/// over several changed touches at once (UIKit's touchesBegan, ArkUI's changedTouches) splits them into one event per
/// finger, each with every finger still down in it. [Action::Down] is the first finger alone, the rest
/// [Action::PointerDown]; likewise [Action::Up] is the last lift, the rest [Action::PointerUp].
#[derive(Clone, Copy, Debug)]
pub struct Event<'a> {
    pub action: Action,
    pub index: usize,
    pub time: i64,
    pub pointers: &'a [Pointer],
    /// The places between events, the older first, each of every pointer in `pointers`' order; empty where the platform
    /// keeps none.
    pub history: &'a [(f32, f32)],
}

impl Event<'_> {
    fn at(&self) -> Pointer {
        self.pointers[self.index]
    }

    fn index_of(&self, id: i32) -> Option<usize> {
        self.pointers.iter().position(|p| p.id == id)
    }

    /// Of the pointer at `i`.
    fn history_of(&self, i: usize) -> impl Iterator<Item = (f32, f32)> {
        self.history.iter().skip(i).step_by(self.pointers.len()).copied()
    }
}

/// What becomes of an event: `Keys` the keys' (kept all the same where `KeysKept`), else the glide's, `Redraw` it drawn
/// anew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    Taken,
    Redraw,
    Keys,
    KeysKept,
    CancelKeys,
}

#[derive(Clone, Debug)]
pub struct BoardTouch {
    touch: GlideTouch,
    // in the keyboard's pixels: its keys cancelled before their swipe or long press
    stroke_start: f32,
    traced: bool,
    traced_pointer: i32,
    stroking: bool,
    down_x: f32,
    down_y: f32,
    inking: bool,
    // so many of its values on the pad so far, None while it is none
    fed: Option<usize>,
    // the lift being dispatched is a quick short stroke's
    quick: bool,
    held: Option<Held>,
    two: TwoFinger,
    // a stroke's tap a second finger made, where the two may yet be a gesture: made at the next lift, or dropped by it
    tap_waiting: Option<(f32, f32)>,
}

/// A quick short stroke waiting: sent unless a letter goes down before `until`; that touch, `next`, tells at its end: a
/// stroke too sends it, a tap makes it the tap at `x`, `y`.
#[derive(Clone, Debug)]
struct Held {
    drawn: Vec<f32>,
    until: i64,
    x: f32,
    y: f32,
    key: Option<u32>,
    next: bool,
}

/// A [Port::key_at] for a port whose keys have no number: the first letter under the place, its case aside (Shift
/// changes no key), none off the letters. Another keyboard's key there has other letters.
pub fn letter_at(letters: &[(u16, Cell)], x: f32, y: f32) -> Option<u32> {
    let lower = |l: u16| if u8::try_from(l).is_ok_and(|b| b.is_ascii_uppercase()) { l + 32 } else { l };
    letters.iter().find(|l| l.1.contains(x, y)).map(|l| u32::from(lower(l.0)))
}

// a held stroke made its key's tap; the keys may have changed since, another key there: the stroke drawn then
fn tap_held(held: &Held, port: &mut impl Port) {
    if port.key_at(held.x, held.y) == held.key {
        port.tap_key(held.x, held.y);
    } else {
        port.stroked(&held.drawn);
    }
}

impl BoardTouch {
    /// `down_keys`: [crate::glide::DOWN] or the nine keys'.
    pub fn new(down_keys: f32, stroke_start: f32, traced: bool) -> Self {
        Self {
            touch: GlideTouch::new(down_keys),
            stroke_start,
            traced,
            traced_pointer: NO_POINTER,
            stroking: false,
            down_x: 0.0,
            down_y: 0.0,
            inking: false,
            fed: None,
            quick: false,
            held: None,
            two: TwoFinger::default(),
            tap_waiting: None,
        }
    }

    /// Uptime ms to call [BoardTouch::wake] at; [NEVER] for none, or while the touch after a held stroke is down.
    pub fn wake_at(&self) -> i64 {
        self.held.as_ref().filter(|h| !h.next).map_or(NEVER, |h| h.until)
    }

    /// A stroke held past its wait is sent. Its time is the timer's: a letter whose down came in time but reached here
    /// only after a stalled main thread ran the timer finds the stroke sent (rare at 150 ms, not made up for).
    pub fn wake(&mut self, now: i64, port: &mut impl Port) {
        if let Some(held) = self.held.take_if(|h| !h.next && now >= h.until) {
            port.stroked(&held.drawn);
        }
    }

    /// A held stroke or a tap waiting dropped, nothing typed: the system's cancel, its field ended.
    pub fn forget(&mut self) {
        self.held = None;
        self.tap_waiting = None;
        self.two.stop();
    }

    /// A held stroke done with now, as the keyboard changes: sent, or its key tapped where the touch that was to tell
    /// went down and never came back.
    pub fn flush(&mut self, port: &mut impl Port) {
        match self.held.take() {
            Some(held) if held.next => tap_held(&held, port),
            Some(held) => port.stroked(&held.drawn),
            None => {}
        }
    }

    /// The trail's places, x and y in turn.
    pub fn points(&self) -> &[f32] {
        self.touch.points()
    }

    pub fn shown(&self) -> bool {
        self.touch.shown()
    }

    /// The finger whose line is traced, NO_POINTER for none.
    pub fn traced(&self) -> i32 {
        self.traced_pointer
    }

    /// Ink is drawn by its pad, not as a trail.
    pub fn trail_drawn(&self) -> bool {
        self.touch.shown() && !self.inking
    }

    pub fn dispatch(&mut self, event: &Event, port: &mut impl Port) -> Out {
        let action = event.action;
        let last = matches!(action, Action::Up | Action::Cancel);
        if let Some(out) = self.two_fingers(event, port) {
            return out;
        }
        self.settle(event, port);
        if action == Action::PointerDown && self.touch.writes_again() && self.inking && port.writes() {
            return self.down_again(event, port);
        }
        // a stroke's other fingers are swallowed to the last lift, traced all the same
        if self.touch.swallows(action == Action::Down, last) {
            if last {
                self.trace_up(event, port);
            }
            return Out::Taken;
        }
        let route = match action {
            Action::Down => self.down(event, port),
            Action::PointerDown => {
                let route = self.pointer_down(event, port);
                self.trace(port, Trace::OtherFinger);
                route
            }
            Action::Move => self.moved(event, port),
            Action::PointerUp | Action::Up | Action::Cancel => self.lifted(event, port),
            Action::Other => Route::Keys,
        };
        if route == Route::CancelKeys {
            self.trace(port, Trace::Started(event.time));
        }
        self.told(action, route, last, port);
        if route == Route::TapKey {
            self.trace(port, Trace::Tapped);
            if action == Action::PointerDown && self.two.watching() {
                self.tap_waiting = Some((self.down_x, self.down_y));
            } else {
                port.tap_key(self.down_x, self.down_y);
            }
        }
        // a stroke written is the pad's, not a path read
        if let Some(path) = self.touch.take_glided().filter(|_| !self.inking) {
            self.send(&path, event.time, port);
        }
        if last {
            self.trace_up(event, port);
        }
        match route {
            // a stroke may start where no key takes the down (the split gap): kept all the same, else its moves never
            // come here (the parent finds no target)
            Route::Keys if action == Action::Down && self.touch.pointer() != NO_POINTER => Out::KeysKept,
            Route::Keys => Out::Keys,
            // a stroke short of its lift as another finger lands: the first's tap made, that finger the keys'
            Route::TapKey if action == Action::PointerDown => Out::Keys,
            Route::CancelKeys => Out::CancelKeys,
            Route::TapKey | Route::Glide => Out::Redraw,
        }
    }

    // ahead of the rest: once read, every event the gesture's to the last lift; a tap waiting made as it can be no
    // gesture
    fn two_fingers(&mut self, event: &Event, port: &mut impl Port) -> Option<Out> {
        let last = matches!(event.action, Action::Up | Action::Cancel);
        // a down is a new touch, though a lift went untold
        if self.two.taken() && event.action != Action::Down {
            self.two.lifted(last);
            if last {
                self.trace_up(event, port);
            }
            return Some(Out::Taken);
        }
        match event.action {
            Action::Down => {
                let Pointer { id, x, y } = event.pointers[0];
                self.two.down(id, x, y, event.time);
            }
            Action::PointerDown => self.second_down(event, port),
            // asked only of two fingers that may be one: a move asks the platform nothing more
            Action::Move if self.two.watching() => {
                if port.key_holds() {
                    self.two.stop();
                }
                let fingers: Vec<_> = event.pointers.iter().map(|p| (p.id, p.x, p.y)).collect();
                if let Some(way) = self.two.moved(&fingers, event.time) {
                    self.tap_waiting = None;
                    self.touch.give_up();
                    port.two_finger(way);
                    return Some(Out::CancelKeys);
                }
            }
            Action::PointerUp | Action::Up | Action::Cancel => self.two.lifted(last),
            Action::Move | Action::Other => {}
        }
        if let Some((x, y)) = self.tap_waiting.take_if(|_| !self.two.watching()) {
            if event.action != Action::Cancel {
                port.tap_key(x, y);
            }
        }
        None
    }

    fn second_down(&mut self, event: &Event, port: &mut impl Port) {
        // the settings and the letters are read last: the app's, asked across the door
        let free = !self.inking && !self.touch.shown() && !port.key_holds();
        let letters = if free && port.two_fingers() { port.letters() } else { Vec::new() };
        let on = |x: f32, y: f32| letters.iter().any(|l| l.1.contains(x, y));
        let Pointer { id, x, y } = event.at();
        let first = event.pointers.iter().find(|p| p.id != id).map_or((self.down_x, self.down_y), |p| (p.x, p.y));
        let may = on(self.down_x, self.down_y) && on(x, y);
        let keys = letters.first().map_or((0.0, 0.0), |l| (l.1.width(), l.1.height()));
        self.two.pointer_down(id, (x, y), first, event.time, may, keys);
    }

    // what comes after a held stroke: a letter down in time is the touch that tells ([BoardTouch::told]), anything else
    // sends it; a cancel drops it
    fn settle(&mut self, event: &Event, port: &mut impl Port) {
        let Some(held) = self.held.take() else { return };
        let soon = event.time < held.until;
        match event.action {
            Action::Cancel => {}
            // the touch that was to tell lifted unseen: a tap, as most are
            Action::Down if held.next => tap_held(&held, port),
            _ if held.next => self.held = Some(held),
            Action::Other if soon => self.held = Some(held),
            Action::Down if soon && on_key(port, event.pointers[0]) => self.held = Some(Held { next: true, ..held }),
            _ => port.stroked(&held.drawn),
        }
    }

    // the touch after a held stroke shown for what it is, before its own tap or stroke: a stroke (its path out now)
    // sends the held one first; a tap (lifted, or made one by another finger) makes it its key's tap first; still
    // drawn, it waits
    fn told(&mut self, action: Action, route: Route, last: bool, port: &mut impl Port) {
        if !self.held.as_ref().is_some_and(|h| h.next) {
            return;
        }
        let stroke = self.stroking && self.touch.has_glided();
        let tap =
            !stroke && (last || matches!(action, Action::PointerDown | Action::PointerUp) && route != Route::Glide);
        if !stroke && !tap {
            return;
        }
        let Some(held) = self.held.take() else { return };
        if stroke {
            port.stroked(&held.drawn);
        } else {
            tap_held(&held, port);
        }
    }

    fn trace(&self, port: &mut impl Port, trace: Trace) {
        if self.traced {
            port.trace(trace);
        }
    }

    fn trace_up(&self, event: &Event, port: &mut impl Port) {
        self.trace(port, Trace::Up { time: event.time, cancelled: event.action == Action::Cancel });
    }

    fn down(&mut self, event: &Event, port: &mut impl Port) -> Route {
        let Pointer { id, x, y } = event.pointers[0];
        self.down_x = x;
        self.down_y = y;
        // before a glide or a stroke filter, whatever 在键上划 is
        self.inking = port.writes() && port.ink_loadable();
        self.stroking = !self.inking && port.strokes() && !port.key_only(x, y);
        self.fed = None;
        let drawn = self.stroking || self.inking;
        let letters = if drawn || port.enabled() { port.letters() } else { Vec::new() };
        let first = letters.first().map_or(Cell::default(), |l| l.1);
        // written on: the letter area as the hit areas share it out, Shift too; else on a letter as drawn, or a stroke
        // on a key of its own area (九键's 1)
        let on_letter = if self.inking {
            port.writing_area(x, y)
        } else {
            letters.iter().any(|l| l.1.contains(x, y))
                || self.stroking && port.stroke_keys().iter().any(|c| c.contains(x, y))
        };
        let in_gap = drawn && !on_letter && in_gap(&letters, x, y);
        if self.traced && !self.inking {
            self.trace_down(event, port);
        }
        self.touch.down(GlideDown {
            pointer: id,
            x,
            y,
            time: event.time,
            on_letter,
            keys: GlideKeys {
                width: first.width(),
                height: first.height(),
                long_press_ms: port.long_press_ms(),
                stroke: self.stroking,
                stroke_distance: self.stroke_start,
            },
            in_gap,
            writes: self.inking,
            lift_distance: if self.stroking { port.stroke_lift(pressed_height(port, &letters, x, y)) } else { 0.0 },
        });
        if !self.inking || !self.touch.gliding() {
            return Route::Keys;
        }
        self.feed(port);
        Route::Glide
    }

    fn trace_down(&mut self, event: &Event, port: &mut impl Port) {
        let Pointer { id, x, y } = event.pointers[0];
        // where glide typing is off too
        let Some((_, cell)) = port.letters().into_iter().find(|l| l.1.contains(x, y)) else { return };
        self.traced_pointer = id;
        let (stroking, long_press_ms) = (self.stroking, port.long_press_ms());
        port.trace(Trace::Down { x, y, time: event.time, cell, stroking, long_press_ms });
    }

    // written on with a key held (a thumb on space or ⌫), a finger down on the letters is a stroke all the same, the
    // held key let go of
    fn pointer_down(&mut self, event: &Event, port: &mut impl Port) -> Route {
        if self.touch.gliding() || !self.inking || !port.writes() {
            // two thumbs typing fast: the first finger's drift no stroke, where the other comes down on a letter as
            // after a lift
            let first = event.index_of(self.touch.pointer()).map(|i| event.pointers[i]);
            if self.stroking
                && on_key(port, event.at())
                && first.is_some_and(|p| self.touch.quick(p.x, p.y, event.time))
            {
                return self.touch.tapped();
            }
            return self.touch.other_down();
        }
        let Pointer { id, x, y } = event.at();
        let first = match port.letters().first() {
            Some(&(_, cell)) if port.writing_area(x, y) => cell,
            _ => return self.touch.other_down(),
        };
        self.touch.down(GlideDown {
            pointer: id,
            x,
            y,
            time: event.time,
            on_letter: true,
            keys: GlideKeys {
                width: first.width(),
                height: first.height(),
                long_press_ms: port.long_press_ms(),
                ..Default::default()
            },
            writes: true,
            ..Default::default()
        });
        self.fed = None;
        self.feed(port);
        Route::CancelKeys
    }

    // as from a down, else swallowed
    fn down_again(&mut self, event: &Event, port: &mut impl Port) -> Out {
        let Pointer { id, x, y } = event.at();
        if !self.touch.down_again(id, x, y, event.time, port.writing_area(x, y)) {
            return Out::Taken;
        }
        self.fed = None;
        self.feed(port);
        Out::Redraw
    }

    fn feed(&mut self, port: &mut impl Port) {
        if !self.inking {
            return;
        }
        for xy in self.touch.points()[self.fed.unwrap_or(0)..].chunks_exact(2) {
            port.ink(if self.fed.is_none() { Ink::Down(xy[0], xy[1]) } else { Ink::Move(xy[0], xy[1]) });
            self.fed = Some(self.fed.unwrap_or(0) + 2);
        }
    }

    fn lifted(&mut self, event: &Event, port: &mut impl Port) -> Route {
        let Pointer { id, x, y } = event.at();
        let cancelled = event.action == Action::Cancel;
        let another = event.action == Action::PointerUp && id != self.touch.pointer();
        let writing = !another && self.inking && self.fed.is_some() && self.touch.gliding();
        if writing && !cancelled {
            self.feed(port);
        }
        self.quick = event.action == Action::Up && self.stroking && self.touch.quick(x, y, event.time);
        let route = if event.action == Action::PointerUp {
            self.touch.pointer_up(id, x, y)
        } else {
            self.touch.up(x, y, cancelled)
        };
        if writing {
            if cancelled {
                port.ink(Ink::Cancel);
            } else {
                port.ink(Ink::Move(x, y));
                port.ink(Ink::Up(event.time));
            }
            self.fed = None;
        }
        route
    }

    /// Between a split keyboard's halves.
    pub fn in_gap(&self, x: f32, y: f32, port: &impl Port) -> bool {
        in_gap(&port.letters(), x, y)
    }

    fn moved(&mut self, event: &Event, port: &mut impl Port) -> Route {
        // whether or not it may glide (the keys' own touch, glide typing off)
        if self.traced
            && let Some(i) = event.index_of(self.traced_pointer)
        {
            for (x, y) in event.history_of(i) {
                port.trace(Trace::Move(x, y));
            }
            port.trace(Trace::Move(event.pointers[i].x, event.pointers[i].y));
        }
        let Some(i) = event.index_of(self.touch.pointer()) else { return self.touch.missing() };
        for (x, y) in event.history_of(i) {
            self.touch.add(x, y);
        }
        let Pointer { x, y, .. } = event.pointers[i];
        let mut route = self.touch.moved(x, y, event.time, || port.own_ways(self.down_x, self.down_y));
        // asked as it would start alone: a held swipe stays the key's to the lift
        if route == Route::CancelKeys && port.key_holds() {
            self.touch.give_up();
            route = Route::Keys;
        }
        if route != Route::Keys {
            self.feed(port);
        }
        route
    }

    fn send(&mut self, path: &[f32], time: i64, port: &mut impl Port) {
        let letters = port.letters();
        let Some(&(_, first)) = letters.first() else { return };
        let (unit_x, unit_y) = (first.width(), unit_y(first.height()));
        if unit_x <= 0.0 || unit_y <= 0.0 {
            return;
        }
        // a stroke's shape is read as drawn: down in key widths too
        if self.stroking {
            let drawn: Vec<f32> =
                path.iter().enumerate().map(|(i, v)| if i % 2 == 0 { *v } else { v * unit_y / unit_x }).collect();
            if self.traced {
                port.trace(Trace::Read(classify(&drawn)));
            }
            if self.quick {
                let (x, y) = (self.down_x, self.down_y);
                self.held = Some(Held { drawn, until: time + HOLD_MS, x, y, key: port.key_at(x, y), next: false });
                return;
            }
            return port.stroked(&drawn);
        }
        let centres: Vec<_> = letters
            .iter()
            .map(|&(c, cell)| {
                let (x, y) = cell.centre();
                (c, (x / unit_x, y / unit_y))
            })
            .collect();
        port.glided(path, &centres);
    }
}

// the key a stroke came down on, the first letter's in a split keyboard's gap
fn pressed_height(port: &impl Port, letters: &[(u16, Cell)], x: f32, y: f32) -> f32 {
    let cell = letters.iter().map(|l| l.1).chain(port.stroke_keys()).find(|c| c.contains(x, y));
    cell.or(letters.first().map(|l| l.1)).map_or(0.0, Cell::height)
}

// a letter, or a key a stroke starts on (九键's 1)
fn on_key(port: &impl Port, Pointer { x, y, .. }: Pointer) -> bool {
    port.letters().iter().any(|l| l.1.contains(x, y)) || port.stroke_keys().iter().any(|c| c.contains(x, y))
}

fn in_gap(letters: &[(u16, Cell)], x: f32, y: f32) -> bool {
    let Some(&(_, first)) = letters.first() else { return false };
    let boxes: Vec<[f32; 4]> =
        letters.iter().map(|&(_, c)| [c.left as f32, c.top as f32, c.right as f32, c.bottom as f32]).collect();
    in_split_gap(&boxes, x, y, first.width())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ten letters a row 100 px wide and 150 tall, space under them; what it is told, in turn.
    #[derive(Default)]
    struct Keys {
        strokes: bool,
        gestures: bool,
        told: Vec<String>,
        // Trace::Up told
        ups: usize,
    }

    impl Port for Keys {
        fn enabled(&self) -> bool {
            false
        }
        fn letters(&self) -> Vec<(u16, Cell)> {
            let row = |letters: &str, top: i32| {
                let cell = move |i: i32| Cell { left: i * 100, top, right: (i + 1) * 100, bottom: top + 150 };
                letters.encode_utf16().zip(0..).map(move |(c, i)| (c, cell(i))).collect::<Vec<_>>()
            };
            [row("qwertyuiop", 0), row("asdfghjkl", 150)].concat()
        }
        fn long_press_ms(&self) -> i64 {
            300
        }
        fn strokes(&self) -> bool {
            self.strokes
        }
        fn stroked(&mut self, _path: &[f32]) {
            self.told.push("stroked".into());
        }
        fn stroke_lift(&self, key_height: f32) -> f32 {
            key_height * 0.3
        }
        fn tap_key(&mut self, x: f32, y: f32) {
            self.told.push(format!("tap {x} {y}"));
        }
        fn stroke_keys(&self) -> Vec<Cell> {
            Vec::new()
        }
        fn own_ways(&mut self, _x: f32, _y: f32) -> Ways {
            Ways::default()
        }
        fn key_holds(&self) -> bool {
            false
        }
        fn writes(&self) -> bool {
            false
        }
        fn ink_loadable(&mut self) -> bool {
            false
        }
        fn ink(&mut self, _ink: Ink) {}
        fn writing_area(&self, _x: f32, _y: f32) -> bool {
            false
        }
        fn glided(&mut self, _path: &[f32], _centres: &[(u16, (f32, f32))]) {}
        fn two_fingers(&self) -> bool {
            self.gestures
        }
        fn two_finger(&mut self, way: Way) {
            self.told.push(format!("two {}", way.key()));
        }
        fn trace(&mut self, trace: Trace) {
            self.ups += usize::from(matches!(trace, Trace::Up { .. }));
        }
    }

    /// Events in turn: what, the pointer's index, ms, every finger down (id, x, y).
    type Script<'a> = &'a [(Action, usize, i64, &'a [(i32, f32, f32)])];

    /// Each event's out and what the keyboard was told by it, `;` between events.
    fn run(keys: &mut Keys, events: Script<'_>) -> String {
        let mut touch = BoardTouch::new(crate::glide::DOWN, 20.0, false);
        let lines: Vec<String> = events
            .iter()
            .map(|&(action, index, time, fingers)| {
                let pointers: Vec<Pointer> = fingers.iter().map(|&(id, x, y)| Pointer { id, x, y }).collect();
                let out = touch.dispatch(&Event { action, index, time, pointers: &pointers, history: &[] }, keys);
                let told = std::mem::take(&mut keys.told);
                format!("{out:?}{}", told.iter().map(|t| format!(" {t}")).collect::<String>())
            })
            .collect();
        lines.join("; ")
    }

    use Action::{Down, Move, PointerDown, PointerUp, Up};

    // q and o, 50 ms apart, then both a key and a half left
    const SWIPE: Script<'static> = &[
        (Down, 0, 0, &[(0, 50.0, 75.0)]),
        (PointerDown, 1, 50, &[(0, 50.0, 75.0), (1, 850.0, 75.0)]),
        (Move, 0, 66, &[(0, 0.0, 75.0), (1, 800.0, 75.0)]),
        (Move, 0, 82, &[(0, 1.0, 76.0), (1, 700.0, 75.0)]),
        (Move, 0, 98, &[(0, 1.0, 77.0), (1, 650.0, 75.0)]),
        (PointerUp, 1, 110, &[(0, 1.0, 77.0), (1, 650.0, 75.0)]),
        (Up, 0, 120, &[(0, 1.0, 77.0)]),
    ];

    // @Uat("KB-451")
    #[test]
    fn two_fingers_swiped_on_the_letters_cancel_their_keys_and_take_the_touch() {
        let swipe = [
            (Down, 0, 0, &[(0, 250.0, 75.0)][..]),
            (PointerDown, 1, 50, &[(0, 250.0, 75.0), (1, 850.0, 75.0)]),
            (Move, 0, 66, &[(0, 200.0, 76.0), (1, 800.0, 75.0)]),
            (Move, 0, 82, &[(0, 150.0, 77.0), (1, 750.0, 75.0)]),
            (Move, 0, 98, &[(0, 100.0, 77.0), (1, 700.0, 75.0)]),
            (Move, 0, 114, &[(0, 50.0, 77.0), (1, 650.0, 75.0)]),
            (PointerUp, 1, 130, &[(0, 50.0, 77.0), (1, 650.0, 75.0)]),
            (Up, 0, 140, &[(0, 50.0, 77.0)]),
        ];
        let mut keys = Keys { gestures: true, ..Keys::default() };
        assert_eq!(run(&mut keys, &swipe), "Keys; Keys; Keys; CancelKeys two left; Taken; Taken; Taken; Taken");
        // off: the keys' all through
        let mut keys = Keys::default();
        assert_eq!(run(&mut keys, &swipe), "Keys; Keys; Keys; Keys; Keys; Keys; Keys; Keys");
        // with strokes drawn: the first finger's tap a second finger makes waits, and is dropped by the gesture
        let mut keys = Keys { gestures: true, strokes: true, ..Keys::default() };
        assert_eq!(run(&mut keys, &swipe), "KeysKept; Keys; Keys; CancelKeys two left; Taken; Taken; Taken; Taken");
    }

    // @Uat("KB-453")
    #[test]
    fn two_thumbs_typing_type_both_keys_in_turn() {
        // e then o, overlapping; e's drift past where a stroke starts, short of its lift
        let typed: Script = &[
            (Down, 0, 0, &[(0, 250.0, 75.0)]),
            (Move, 0, 20, &[(0, 275.0, 75.0)]),
            (PointerDown, 1, 40, &[(0, 275.0, 75.0), (1, 850.0, 75.0)]),
            (Move, 0, 56, &[(0, 276.0, 77.0), (1, 851.0, 75.0)]),
            (PointerUp, 0, 70, &[(0, 276.0, 77.0), (1, 851.0, 75.0)]),
            (Up, 0, 110, &[(1, 852.0, 76.0)]),
        ];
        let mut keys = Keys { gestures: true, ..Keys::default() };
        assert_eq!(run(&mut keys, typed), "Keys; Keys; Keys; Keys; Keys; Keys");
        // with strokes drawn, the tap the second finger makes of the first waits for a lift, the first's own here
        let mut keys = Keys { gestures: true, strokes: true, ..Keys::default() };
        assert_eq!(run(&mut keys, typed), "KeysKept; CancelKeys; Keys; Keys; Keys tap 250 75; Keys");
        let mut keys = Keys { strokes: true, ..Keys::default() };
        assert_eq!(run(&mut keys, typed), "KeysKept; CancelKeys; Keys tap 250 75; Keys; Keys; Keys", "off: as ever");
        // the second finger lifting first: the first's tap still before its key's lift
        let mut keys = Keys { gestures: true, strokes: true, ..Keys::default() };
        let mut second_first = typed[..4].to_vec();
        second_first
            .extend([(PointerUp, 1, 70, &[(0, 276.0, 77.0), (1, 851.0, 75.0)][..]), (Up, 0, 110, &[(0, 276.0, 77.0)])]);
        assert_eq!(run(&mut keys, &second_first), "KeysKept; CancelKeys; Keys; Keys; Keys tap 250 75; Keys");
        // the two read as a swipe after all: the tap dropped
        let mut keys = Keys { gestures: true, strokes: true, ..Keys::default() };
        let mut swiped = typed[..3].to_vec();
        swiped.extend([
            (Move, 0, 56, &[(0, 225.0, 75.0), (1, 800.0, 75.0)][..]),
            (Move, 0, 72, &[(0, 160.0, 75.0), (1, 750.0, 75.0)]),
            (PointerUp, 0, 90, &[(0, 160.0, 75.0), (1, 750.0, 75.0)]),
            (Up, 0, 100, &[(1, 750.0, 75.0)]),
        ]);
        assert_eq!(run(&mut keys, &swiped), "KeysKept; CancelKeys; Keys; Keys; CancelKeys two left; Taken; Taken");
    }

    #[test]
    fn a_tap_waiting_as_its_field_ends_is_typed_in_no_other() {
        let mut keys = Keys { gestures: true, strokes: true, ..Keys::default() };
        let mut touch = BoardTouch::new(crate::glide::DOWN, 20.0, false);
        let mut send = |touch: &mut BoardTouch, action, index, time, fingers: &[(i32, f32, f32)]| {
            let pointers: Vec<Pointer> = fingers.iter().map(|&(id, x, y)| Pointer { id, x, y }).collect();
            touch.dispatch(&Event { action, index, time, pointers: &pointers, history: &[] }, &mut keys);
        };
        send(&mut touch, Down, 0, 0, &[(0, 250.0, 75.0)]);
        send(&mut touch, Move, 0, 20, &[(0, 275.0, 75.0)]);
        send(&mut touch, PointerDown, 1, 40, &[(0, 275.0, 75.0), (1, 850.0, 75.0)]);
        assert!(touch.tap_waiting.is_some());
        touch.forget();
        send(&mut touch, PointerUp, 0, 70, &[(0, 276.0, 77.0), (1, 851.0, 75.0)]);
        send(&mut touch, Up, 0, 110, &[(1, 852.0, 76.0)]);
        assert_eq!(keys.told, [""; 0]);
    }

    #[test]
    fn a_traced_touch_the_gesture_took_is_ended_at_its_last_lift() {
        let mut keys = Keys { gestures: true, ..Keys::default() };
        let mut touch = BoardTouch::new(crate::glide::DOWN, 20.0, true);
        let swipe: Script = &[
            (Down, 0, 0, &[(0, 250.0, 75.0)]),
            (PointerDown, 1, 50, &[(0, 250.0, 75.0), (1, 850.0, 75.0)]),
            (Move, 0, 80, &[(0, 150.0, 77.0), (1, 750.0, 75.0)]),
            (PointerUp, 1, 130, &[(0, 150.0, 77.0), (1, 750.0, 75.0)]),
            (Up, 0, 140, &[(0, 150.0, 77.0)]),
        ];
        for &(action, index, time, fingers) in swipe {
            let pointers: Vec<Pointer> = fingers.iter().map(|&(id, x, y)| Pointer { id, x, y }).collect();
            touch.dispatch(&Event { action, index, time, pointers: &pointers, history: &[] }, &mut keys);
        }
        assert!(keys.told.contains(&"two left".into()), "{:?}", keys.told);
        assert_eq!(keys.ups, 1);
    }

    #[test]
    fn no_gesture_off_the_letters_or_from_a_finger_already_drawing() {
        let mut keys = Keys { gestures: true, ..Keys::default() };
        // the first finger on space, under the letters
        let off: Vec<_> = SWIPE.iter().map(|&(a, i, t, f)| (a, i, t, f)).collect();
        let mut on_space = off.clone();
        on_space[0].3 = &[(0, 50.0, 400.0)];
        on_space[1].3 = &[(0, 50.0, 400.0), (1, 850.0, 75.0)];
        on_space[2].3 = &[(0, 0.0, 400.0), (1, 800.0, 75.0)];
        on_space[3].3 = &[(0, -100.0, 400.0), (1, 700.0, 75.0)];
        on_space[4].3 = &[(0, -150.0, 400.0), (1, 650.0, 75.0)];
        assert!(!run(&mut keys, &on_space).contains("two"));
        // a stroke under way when the second finger lands: it swallows the other finger, no gesture
        let mut keys = Keys { gestures: true, strokes: true, ..Keys::default() };
        let drawing: Script = &[
            (Down, 0, 0, &[(0, 250.0, 75.0)]),
            (Move, 0, 30, &[(0, 300.0, 75.0)]),
            (Move, 0, 45, &[(0, 350.0, 75.0)]),
            (PointerDown, 1, 50, &[(0, 350.0, 75.0), (1, 850.0, 75.0)]),
            (Move, 0, 66, &[(0, 250.0, 75.0), (1, 750.0, 75.0)]),
            (Move, 0, 82, &[(0, 150.0, 75.0), (1, 650.0, 75.0)]),
        ];
        assert!(!run(&mut keys, drawing).contains("two"));
    }

    #[test]
    fn a_letter_at_a_place_is_its_keys_whatever_its_case() {
        let cell = |left| Cell { left, top: 0, right: left + 10, bottom: 10 };
        let letters = [(u16::from(b'A'), cell(0)), (u16::from(b'b'), cell(0)), (u16::from(b'c'), cell(10))];
        assert_eq!(
            [letter_at(&letters, 5.0, 5.0), letter_at(&letters, 15.5, 9.9), letter_at(&letters, 20.0, 5.0)],
            [Some(u32::from(b'a')), Some(u32::from(b'c')), None]
        );
    }
}

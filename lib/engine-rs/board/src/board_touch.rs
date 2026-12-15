// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Glide typing on a keyboard's letters (ime-core's `GlideInputTouch`): while it glides the keys have none of the touch,
//! cancelled as it starts. Where [Port::strokes] says so the touch is a stroke (笔画筛选) instead, started far sooner;
//! lifted short of [Port::stroke_lift] it was a tap ([Port::tap_key]); lifted quick and short it waits a moment
//! ([BoardTouch::wake_at]): a letter down meanwhile tells, by what its own touch turns out to be, a tap or another stroke.
//! Where [Port::writes] says so, a touch down in the letter area
//! ([Port::writing_area]) is ink written there, before any glide or stroke filter.

use crate::glide::{GlideDown, GlideKeys, GlideTouch, NO_POINTER, Route, Ways, in_split_gap, unit_y};
use crate::posted::NEVER;
use crate::stroke_shape::classify;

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

    /// A held stroke dropped, nothing typed: the system's cancel, its field ended.
    pub fn forget(&mut self) {
        self.held = None;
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
            port.tap_key(self.down_x, self.down_y);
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

    // the touch after a held stroke shown for what it is, before its own tap or stroke: a stroke (its path out now) sends
    // the held one first; a tap (lifted, or made one by another finger) makes it its key's tap first; still drawn, it
    // waits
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

    // written on with a key held (a thumb on space or ⌫), a finger down on the letters is a stroke all the same, the held
    // key let go of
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

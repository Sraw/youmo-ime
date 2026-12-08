// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A touch on 展开候选's list while 笔画筛选 draws there (ime-core's `PageStrokeTouch`): the list does not drag-scroll; a
//! tap still picks, a long press still opens the menu. A move past the start distance before the long press is due is a
//! stroke (the list told a cancel); a lift never past it within the slop is a tap; a stroke short of the lift distance
//! picks nothing. Other fingers are swallowed.

use youmo_engine::runtime::im;

use crate::glide::NO_POINTER;
use crate::handwriting::Writes;
use crate::recognizer::distance;
use crate::stroke_shape::classify;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    List,
    Hold,
    CancelList,
    Tap,
    /// `h s p n z`.
    Stroke(char),
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Idle,
    Pending,
    Drawing,
    List,
    Swallow,
}

/// Distances in px.
#[derive(Clone, Copy, Debug, Default)]
pub struct PageLimits {
    pub start: f32,
    pub lift: f32,
    pub slop: f32,
    /// A move after it with no stroke started is the cell's long press's.
    pub long_press_ms: i64,
}

#[derive(Clone, Debug)]
pub struct PageStrokeTouch {
    state: State,
    limits: PageLimits,
    t0: i64,
    x0: f32,
    y0: f32,
    far: f32,
    pointer: i32,
    points: Vec<f32>,
}

impl Default for PageStrokeTouch {
    fn default() -> Self {
        Self {
            state: State::Idle,
            limits: PageLimits::default(),
            t0: 0,
            x0: 0.0,
            y0: 0.0,
            far: 0.0,
            pointer: NO_POINTER,
            points: Vec::new(),
        }
    }
}

impl PageStrokeTouch {
    pub fn pointer(&self) -> i32 {
        self.pointer
    }

    /// For the cell to tap there.
    pub fn down_at(&self) -> (f32, f32) {
        (self.x0, self.y0)
    }

    /// x and y in turn.
    pub fn points(&self) -> &[f32] {
        &self.points
    }

    pub fn shown(&self) -> bool {
        self.state == State::Drawing && self.far >= self.limits.lift
    }

    pub fn active(&self) -> bool {
        self.state != State::Idle
    }

    pub fn down(&mut self, pointer: i32, x: f32, y: f32, time: i64, limits: PageLimits) -> Route {
        self.points.clear();
        let points = std::mem::take(&mut self.points);
        *self = Self { state: State::Pending, limits, t0: time, x0: x, y0: y, far: 0.0, pointer, points };
        self.add(x, y);
        Route::List
    }

    pub fn add(&mut self, x: f32, y: f32) {
        if matches!(self.state, State::Pending | State::Drawing) {
            self.points.extend([x, y]);
            self.reach(x, y);
        }
    }

    fn reach(&mut self, x: f32, y: f32) {
        self.far = self.far.max(distance(x - self.x0, y - self.y0));
    }

    /// Its history `add`ed first.
    pub fn moved(&mut self, x: f32, y: f32, time: i64) -> Route {
        match self.state {
            // the cell's, as a key's is (`GlideTouch::moved`: past the delay, not at it)
            State::Pending if time - self.t0 > self.limits.long_press_ms => {
                self.state = State::List;
                Route::List
            }
            State::Pending => {
                self.add(x, y);
                if self.far < self.limits.start {
                    return Route::Hold;
                }
                self.state = State::Drawing;
                Route::CancelList
            }
            State::Drawing => {
                self.add(x, y);
                Route::Hold
            }
            State::List => Route::List,
            State::Idle | State::Swallow => Route::Hold,
        }
    }

    /// The first finger's lift ends the touch, the rest swallowed.
    pub fn pointer_up(&mut self, pointer: i32, x: f32, y: f32, time: i64) -> Route {
        if pointer != self.pointer || matches!(self.state, State::Idle | State::Swallow) {
            return Route::Hold;
        }
        let route = self.lifted(x, y, time);
        self.state = State::Swallow;
        route
    }

    pub fn up(&mut self, x: f32, y: f32, time: i64) -> Route {
        let route = self.lifted(x, y, time);
        self.state = State::Idle;
        self.pointer = NO_POINTER;
        route
    }

    pub fn cancel(&mut self) {
        self.state = State::Idle;
        self.pointer = NO_POINTER;
        self.points.clear();
    }

    fn lifted(&mut self, x: f32, y: f32, time: i64) -> Route {
        match self.state {
            State::Pending => {
                self.reach(x, y);
                if time - self.t0 > self.limits.long_press_ms {
                    Route::List
                } else if self.far <= self.limits.slop {
                    Route::Tap
                } else {
                    Route::None
                }
            }
            State::Drawing => {
                self.add(x, y);
                let stroke = if self.far < self.limits.lift { None } else { classify(&self.points) };
                stroke.map_or(Route::None, Route::Stroke)
            }
            State::List => Route::List,
            State::Idle | State::Swallow => Route::Hold,
        }
    }
}

/// Whether strokes are drawn now: on the keys ([Draws::keys]), on the page ([Draws::on]).
#[derive(Clone, Debug, Default)]
pub struct Draws<'a> {
    pub chosen: bool,
    pub address: bool,
    pub composing: bool,
    pub filters: bool,
    pub text_pack: bool,
    /// Handwriting, which goes first on the page.
    pub writes: Writes<'a>,
}

impl Draws<'_> {
    pub fn keys(&self) -> bool {
        let Writes { im, password, temp_mode, .. } = self.writes;
        self.chosen
            && !password
            && !self.address
            && self.composing
            && !temp_mode
            && im::filters_by_strokes(im)
            && self.filters
    }

    pub fn on(&self) -> bool {
        self.keys() && !(self.text_pack && self.writes.on()) && !self.writes.touch_exploring
    }
}

/// 「这里划笔画，翻页用右边 ↑↓」, the first so many times the page opens drawing strokes; counted only when it shows.
pub const HINT_TIMES: i32 = 3;
pub const HINT_MS: i64 = 2000;

pub fn hint_shows(draws: bool, shown: i32) -> bool {
    draws && shown < HINT_TIMES
}

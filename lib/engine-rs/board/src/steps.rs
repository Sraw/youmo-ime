// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Swipe distances counted in whole steps (ime-core's `SwipeSteps`, `CrossSteps`).

/// Whole steps of a threshold along an axis, the remainder carried so a slow drag adds up.
#[derive(Clone, Debug)]
pub struct SwipeSteps {
    /// At the last sample.
    pub last: f32,
    unconsumed: f32,
    total: i32,
}

impl Default for SwipeSteps {
    fn default() -> Self {
        Self { last: -1.0, unconsumed: 0.0, total: 0 }
    }
}

impl SwipeSteps {
    /// Signed.
    pub fn total(&self) -> i32 {
        self.total
    }

    pub fn start(&mut self, at: f32) {
        self.reset();
        self.last = at;
    }

    /// `last` is left where it was (the recognizer moves it itself).
    pub fn consume(&mut self, current: f32, threshold: f32) -> i32 {
        let moved = current - self.last + self.unconsumed;
        self.unconsumed = moved % threshold;
        let count = (moved / threshold) as i32;
        self.total = self.total.wrapping_add(count);
        count
    }

    pub fn step(&mut self, current: f32, threshold: f32) -> i32 {
        let count = self.consume(current, threshold);
        self.last = current;
        count
    }

    pub fn reset(&mut self) {
        self.unconsumed = 0.0;
        self.total = 0;
    }
}

/// Vertical steps only once a sideways one was taken, so a swipe's own drift moves no line.
#[derive(Clone, Debug, Default)]
pub struct CrossSteps {
    steps: SwipeSteps,
    crossing: bool,
}

impl CrossSteps {
    /// `sideways`: the steps sideways this sample took.
    pub fn step(&mut self, at: f32, sideways: i32, threshold: f32) -> i32 {
        if threshold <= 0.0 {
            return 0;
        }
        if !self.crossing {
            if sideways != 0 {
                self.crossing = true;
                self.steps.start(at);
            }
            return 0;
        }
        self.steps.step(at, threshold)
    }

    pub fn reset(&mut self) {
        self.crossing = false;
        self.steps.reset();
    }
}

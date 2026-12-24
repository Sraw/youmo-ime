// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! How fast the phone recognizes and how the talk keeps up (`FunCalibration`, `FunInterval`, `FunRelease`,
//! `FunHeat`, `FunCores`).

use super::config::FunConfig;
use std::collections::VecDeque;

/// Ticks while speaking, or each part's text only once it ends; never back up within a talk once down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    Stream,
    PartByPart,
}

/// A tick of a part s seconds long takes `tick_ms0 + tick_ms_per_s·s`; a whole block `whole_ms_per_s` a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalibrationState {
    pub tick_ms0: f64,
    pub tick_ms_per_s: f64,
    pub whole_ms_per_s: f64,
    /// How many talks taught it; 0 is [CalibrationState::NONE].
    pub samples: i32,
}

impl CalibrationState {
    pub const NONE: CalibrationState =
        CalibrationState { tick_ms0: 0.0, tick_ms_per_s: 0.0, whole_ms_per_s: 0.0, samples: 0 };
    /// Before anything is known: a flagship's guess, three times a Mac's with the encoder repacked and drafts checked.
    pub const GUESS: CalibrationState =
        CalibrationState { tick_ms0: 42.0, tick_ms_per_s: 66.0, whole_ms_per_s: 75.0, samples: 0 };

    /// Text comes while speaking if a tick of an 8 s part, the longest, takes a second at most; none: nothing learnt yet.
    pub fn streams(&self) -> Option<bool> {
        (self.samples > 0).then(|| self.tick_ms(LONGEST_PART_S) <= STREAM_TICK_MS)
    }

    pub fn tick_ms(&self, seconds: f64) -> f64 {
        self.tick_ms0 + self.tick_ms_per_s * seconds
    }

    pub fn whole_ms(&self, seconds: f64) -> f64 {
        self.whole_ms_per_s * seconds
    }
}

const LONGEST_PART_S: f64 = 8.0;
const STREAM_TICK_MS: f64 = 1000.0;
const SLOW_IN_A_ROW: i32 = 2;
// a target this much over the line at least gave the clocks room to go down
const ROOM: f64 = 0.05;
const FIT_MIN: usize = 3;
const FIT_SPREAD_S: f64 = 2.0;
const MID_S: f64 = 5.0;
const EMA: f64 = 0.3;
const SLACK_MS: f64 = 100.0;

/// How fast this phone recognizes: what was kept, then what this talk measures. A sample taken hot, or slowed against
/// what was kept, is not learnt from.
#[derive(Clone, Debug)]
pub struct FunCalibration {
    stored: CalibrationState,
    slowed: f64,
    base: CalibrationState,
    tick_seconds: Vec<f64>,
    tick_millis: Vec<f64>,
    whole_seconds: f64,
    whole_millis: f64,
    slow_in_a_row: i32,
    /// What this talk measured so far, else what was kept, else the guess.
    pub now: CalibrationState,
}

fn average(v: &[f64]) -> f64 {
    let mut sum = 0.0;
    for x in v {
        sum += x;
    }
    sum / v.len() as f64
}

fn sum(v: impl Iterator<Item = f64>) -> f64 {
    let mut s = 0.0;
    for x in v {
        s += x;
    }
    s
}

impl FunCalibration {
    pub fn new(stored: CalibrationState, slowed: f64) -> Self {
        let base = if stored.samples > 0 { stored } else { CalibrationState::GUESS };
        FunCalibration {
            stored,
            slowed,
            base,
            tick_seconds: Vec::new(),
            tick_millis: Vec::new(),
            whole_seconds: 0.0,
            whole_millis: 0.0,
            slow_in_a_row: 0,
            now: base,
        }
    }

    /// Learns from a tick unless hot; true once two in a row came slowed. [paced_ms]: the time the phone was told.
    pub fn tick(&mut self, seconds: f64, ms: i64, hot: bool, paced_ms: i64) -> bool {
        // within room it was given, the clocks were lowered on purpose: learnt, the line would slow with every talk
        if ms <= paced_ms && paced_ms as f64 > self.now.tick_ms(seconds) * (1.0 + ROOM) {
            return false;
        }
        if self.judge(ms, self.stored.tick_ms(seconds), hot) {
            self.tick_seconds.push(seconds);
            self.tick_millis.push(ms as f64);
            self.refit();
        }
        self.slow_in_a_row >= SLOW_IN_A_ROW
    }

    pub fn whole(&mut self, seconds: f64, ms: i64, hot: bool) -> bool {
        if self.judge(ms, self.stored.whole_ms(seconds), hot) {
            self.whole_seconds += seconds;
            self.whole_millis += ms as f64;
            self.refit();
        }
        self.slow_in_a_row >= SLOW_IN_A_ROW
    }

    // one slow sample (a GC, a notification drawn) is not heat yet, but is not learnt from either
    fn judge(&mut self, ms: i64, expected: f64, hot: bool) -> bool {
        let slow = self.stored.samples > 0 && ms as f64 > self.slowed * expected + SLACK_MS;
        self.slow_in_a_row = if slow { self.slow_in_a_row + 1 } else { 0 };
        !slow && !hot
    }

    fn refit(&mut self) {
        let (ms0, per_s) = self.fit_ticks();
        // no whole block measured yet: as much slower than the base as the ticks are
        let c = if self.whole_seconds > 0.0 {
            self.whole_millis / self.whole_seconds
        } else {
            self.base.whole_ms_per_s * (ms0 + per_s * MID_S) / self.base.tick_ms(MID_S)
        };
        self.now =
            CalibrationState { tick_ms0: ms0, tick_ms_per_s: per_s, whole_ms_per_s: c, samples: self.base.samples };
    }

    fn fit_ticks(&self) -> (f64, f64) {
        let n = self.tick_seconds.len();
        if n == 0 {
            return (self.base.tick_ms0, self.base.tick_ms_per_s);
        }
        let (xs, ys) = (&self.tick_seconds, &self.tick_millis);
        let max = xs.iter().copied().fold(f64::NEG_INFINITY, crate::jmath::max64);
        let min = xs.iter().copied().fold(f64::INFINITY, crate::jmath::min64);
        if n >= FIT_MIN && max - min >= FIT_SPREAD_S {
            let mx = average(xs);
            let my = average(ys);
            let (mut sxy, mut sxx) = (0.0, 0.0);
            for i in 0..n {
                sxy += (xs[i] - mx) * (ys[i] - my);
                sxx += (xs[i] - mx) * (xs[i] - mx);
            }
            let slope = crate::jmath::max64(0.0, sxy / sxx);
            let ms0 = my - slope * mx;
            if ms0 >= 0.0 {
                return (ms0, slope);
            }
            // through the origin rather than a negative fixed cost
            return (0.0, sum((0..n).map(|i| xs[i] * ys[i])) / sum(xs.iter().map(|x| x * x)));
        }
        // too few or too alike to fit a line: the base's line, scaled
        let k = sum(ys.iter().copied()) / sum(xs.iter().map(|&x| self.base.tick_ms(x)));
        (self.base.tick_ms0 * k, self.base.tick_ms_per_s * k)
    }

    /// For the app to keep: what was kept moved towards this talk, or as it was if nothing was learnt.
    pub fn after(&self) -> CalibrationState {
        if self.tick_seconds.is_empty() && self.whole_seconds == 0.0 {
            return self.stored;
        }
        let talk = self.now;
        if self.stored.samples == 0 {
            return CalibrationState { samples: 1, ..talk };
        }
        let ema = |old: f64, new: f64| old + EMA * (new - old);
        CalibrationState {
            tick_ms0: ema(self.stored.tick_ms0, talk.tick_ms0),
            tick_ms_per_s: ema(self.stored.tick_ms_per_s, talk.tick_ms_per_s),
            whole_ms_per_s: ema(self.stored.whole_ms_per_s, talk.whole_ms_per_s),
            samples: self.stored.samples + 1,
        }
    }
}

const WINDOW_MS: i64 = 30_000;
// past the duty in part ends alone: ticks a minute apart, no division by zero
const LEAST_LEFT: f64 = 0.01;

/// Time between ticks: the tick time at least, longer so ticks and the part ends keep within the duty.
#[derive(Clone, Debug)]
pub struct FunInterval {
    tick_ms: i64,
    duty: f64,
    tick_target_share: f64,
    // each part end's finish time and length, for the last WINDOW_MS
    ends: VecDeque<i64>,
    costs: VecDeque<i64>,
}

impl FunInterval {
    pub fn new(config: &FunConfig) -> Self {
        FunInterval {
            tick_ms: config.tick_ms,
            duty: config.duty,
            tick_target_share: config.tick_target_share,
            ends: VecDeque::new(),
            costs: VecDeque::new(),
        }
    }

    pub fn part_end(&mut self, at: i64, ms: i64) {
        self.ends.push_back(at);
        self.costs.push_back(ms);
    }

    /// What part ends took of the last 30 s up to [now].
    pub fn share(&mut self, now: i64) -> f64 {
        while self.ends.front().is_some_and(|&e| e < now - WINDOW_MS) {
            self.ends.pop_front();
            self.costs.pop_front();
        }
        self.costs.iter().sum::<i64>() as f64 / WINDOW_MS as f64
    }

    /// For a tick predicted to take [tick_ms]; no upper bound: a part shorter than it simply has no tick.
    pub fn ms(&mut self, now: i64, tick_ms: f64) -> i64 {
        let left = crate::jmath::max64(self.duty - self.share(now), LEAST_LEFT);
        self.tick_ms.max(java_to_long(tick_ms / left))
    }

    /// What a tick [every] ms apart, predicted to take [tick_ms] at full speed, may take where the phone is told.
    pub fn tick_target_ms(&mut self, now: i64, every: i64, tick_ms: f64) -> i64 {
        java_to_long(crate::jmath::max64((self.tick_target_share - self.share(now)) * every as f64, tick_ms))
    }
}

/// `Double.toLong()`: toward zero, saturating, NaN 0.
pub fn java_to_long(v: f64) -> i64 {
    v as i64
}

/// At the release, which blocks not yet recognized whole still are, within the budget: the last first, then the rest
/// from the newest back, as many as fit.
pub fn release_plan(costs: &[f64], last_is_talks: bool, budget_ms: i64) -> Vec<bool> {
    let mut chosen = vec![false; costs.len()];
    let mut left = budget_ms as f64;
    let mut from = costs.len() as isize - 1;
    if last_is_talks && from >= 0 {
        let f = from as usize;
        if costs[f] <= left {
            chosen[f] = true;
            left -= costs[f];
        }
        from -= 1;
    }
    for i in (0..=from).rev() {
        let i = i as usize;
        if costs[i] <= left {
            chosen[i] = true;
            left -= costs[i];
        }
    }
    chosen
}

/// Of those chosen, which are recognized with the end before them: newest first, while the budget pays the difference.
pub fn release_seams(costs: &[f64], seam_costs: &[Option<f64>], chosen: &[bool], budget_ms: i64) -> Vec<bool> {
    let mut seams = vec![false; costs.len()];
    let mut left = budget_ms as f64 - sum((0..costs.len()).filter(|&i| chosen[i]).map(|i| costs[i]));
    for i in (0..costs.len()).rev() {
        let Some(extra) = seam_costs[i].filter(|_| chosen[i]).map(|s| s - costs[i]) else { continue };
        if extra <= left {
            seams[i] = true;
            left -= extra;
        }
    }
    seams
}

/// PowerManager.THERMAL_STATUS_MODERATE.
pub const MODERATE: i32 = 2;
const SEVERE_HEADROOM: f32 = 1.0;

/// Whether the phone is too hot to tick: [headroom] none below API 30, NaN when unknown.
pub fn heat_tier(status: i32, headroom: Option<f32>, power_save: bool) -> Tier {
    let forecast = headroom.is_some_and(|h| !h.is_nan() && h >= SEVERE_HEADROOM);
    if status >= MODERATE || forecast || power_save { Tier::PartByPart } else { Tier::Stream }
}

/// The [n] fastest of the [allowed] cores by [max_freqs], as a mask; 0 when nothing is known. Ties to the higher number.
pub fn pick_cores(max_freqs: &[i64], allowed: i64, n: usize) -> i64 {
    let mut usable: Vec<usize> =
        (0..max_freqs.len()).filter(|&i| i < 64 && allowed & (1i64 << i) != 0 && max_freqs[i] > 0).collect();
    if usable.is_empty() {
        return 0;
    }
    usable.sort_by(|&a, &b| max_freqs[b].cmp(&max_freqs[a]).then(b.cmp(&a)));
    usable.iter().take(n).fold(0i64, |mask, &core| mask | (1i64 << core))
}

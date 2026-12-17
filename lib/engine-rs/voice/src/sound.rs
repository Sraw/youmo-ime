// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The microphone's reads before any model hears them (ime-core's `VoiceGain`, `VoiceHighPass`, `VoiceOnset`,
//! `VoiceCaptureEnd`, `VoiceOddsInput`, `VoiceOdds`, `VoiceRead`), float for float as the JVM computes them.

use crate::fdlibm;
use crate::jmath::{fmax32, max64, min64};

/// Lifts quiet speech before the VAD and recognizer, in place (`VoiceGain`). One per opening.
#[derive(Clone, Debug)]
pub struct VoiceGain {
    sample_rate: i32,
    seen: i32,
    recent: [f64; GAIN_SPAN],
    recent_count: usize,
    recent_next: usize,
    env: Option<f64>,
    /// As a factor.
    pub gain: f64,
    /// dBFS; none before there is one.
    pub env_peak: Option<f64>,
    pub peak_gain: f64,
}

const GAIN_SPAN: usize = 31;

impl VoiceGain {
    pub const TARGET_DB: f64 = -30.0;
    pub const MAX_DB: f64 = 20.0;
    pub const DECAY_DB_S: f64 = 3.0;
    pub const SPAN: usize = GAIN_SPAN;
    pub const RANK: usize = 3;
    pub const SKIP: i32 = 3;
    pub const PEAK: f64 = 0.99;
    const SILENCE: f64 = 1e-12;

    pub fn new(sample_rate: i32) -> Self {
        assert!(sample_rate > 0, "sampleRate {sample_rate}");
        VoiceGain {
            sample_rate,
            seen: 0,
            recent: [0.0; GAIN_SPAN],
            recent_count: 0,
            recent_next: 0,
            env: None,
            gain: 1.0,
            env_peak: None,
            peak_gain: 1.0,
        }
    }

    pub fn apply(&mut self, samples: &mut [f32]) {
        let count = samples.len();
        if count == 0 {
            return;
        }
        let mut at_peak = false;
        let mut peak = 0f32;
        for &s in samples.iter() {
            peak = fmax32(peak, s.abs());
        }
        // counted from the first sound: a HAL warming up hands back zeroes, which used up the skip and left the pop lifted
        if self.seen > 0 || peak > 0.0 {
            self.seen += 1;
        }
        if self.seen > Self::SKIP {
            self.recent[self.recent_next] = Self::db(samples);
            self.recent_next = (self.recent_next + 1) % GAIN_SPAN;
            if self.recent_count < GAIN_SPAN {
                self.recent_count += 1;
            }
            if self.recent_count >= Self::RANK {
                let level = self.third();
                let now = match self.env {
                    None => level,
                    Some(last) => max64(level, last - Self::DECAY_DB_S * count as f64 / f64::from(self.sample_rate)),
                };
                self.env = Some(now);
                if now >= self.env_peak.unwrap_or(now) {
                    self.env_peak = Some(now);
                    at_peak = true;
                }
            }
        }
        let mut g = match self.env {
            None => 1.0,
            Some(e) => fdlibm::pow(10.0, min64(Self::MAX_DB, max64(0.0, Self::TARGET_DB - e)) / 20.0),
        };
        if peak > 0.0 {
            g = max64(1.0, min64(g, Self::PEAK / f64::from(peak)));
        }
        if g > self.gain {
            // rising: across the window, not a step the recognizer hears as a click
            let from = self.gain;
            let step = if count > 1 { (g - from) / (count - 1) as f64 } else { 0.0 };
            for (i, s) in samples.iter_mut().enumerate() {
                let r = if i == count - 1 { g } else { from + step * i as f64 };
                *s = coerce(*s * r as f32);
            }
        } else {
            let r = g as f32;
            for s in samples.iter_mut() {
                *s = coerce(*s * r);
            }
        }
        self.gain = g;
        if at_peak {
            self.peak_gain = g;
        }
    }

    // as sorting them would have it, ties counted apart
    fn third(&self) -> f64 {
        let (mut a, mut b, mut c) = (f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for &v in &self.recent[..self.recent_count] {
            if v > a {
                c = b;
                b = a;
                a = v;
            } else if v > b {
                c = b;
                b = v;
            } else if v > c {
                c = v;
            }
        }
        c
    }

    fn db(samples: &[f32]) -> f64 {
        let mut sum = 0.0;
        for &s in samples {
            sum += f64::from(s) * f64::from(s);
        }
        10.0 * fdlibm::log10(sum / samples.len() as f64 + Self::SILENCE)
    }
}

/// `coerceIn(-1f, 1f)`: a NaN stays.
fn coerce(v: f32) -> f32 {
    v.clamp(-1.0, 1.0)
}

/// For silero's copy of the capture only: scipy's `butter(2, cutoff, 'high')` with `sosfilt` (`VoiceHighPass`).
#[derive(Clone, Debug)]
pub struct VoiceHighPass {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
    z1: f64,
    z2: f64,
}

impl VoiceHighPass {
    pub const CUTOFF_HZ: f64 = 150.0;

    pub fn new(sample_rate: i32, cutoff_hz: f64) -> Self {
        assert!(
            sample_rate > 0 && cutoff_hz > 0.0 && cutoff_hz < f64::from(sample_rate) / 2.0,
            "sampleRate {sample_rate} cutoff {cutoff_hz}"
        );
        let k = fdlibm::tan(std::f64::consts::PI * cutoff_hz / f64::from(sample_rate));
        let root2 = 2f64.sqrt();
        let norm = 1.0 / (1.0 + root2 * k + k * k);
        VoiceHighPass {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k * k - 1.0) * norm,
            a2: (1.0 - root2 * k + k * k) * norm,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// [input] filtered into [output] (the same length or longer).
    pub fn filter(&mut self, input: &[f32], output: &mut [f32]) {
        assert!(input.len() <= output.len(), "n {} into {}", input.len(), output.len());
        for (i, &s) in input.iter().enumerate() {
            let x = f64::from(s);
            let y = self.b0 * x + self.z1;
            self.z1 = self.b1 * x - self.a1 * y + self.z2;
            self.z2 = self.b2 * x - self.a2 * y;
            output[i] = y as f32;
        }
    }

    pub fn filter_in_place(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            let x = f64::from(*s);
            let y = self.b0 * x + self.z1;
            self.z1 = self.b1 * x - self.a1 * y + self.z2;
            self.z2 = self.b2 * x - self.a2 * y;
            *s = y as f32;
        }
    }
}

/// The microphone is really on at the first nonzero sample (`VoiceOnset`). Raw samples, before any gain.
#[derive(Clone, Debug)]
pub struct VoiceOnset {
    silent_after: i64,
    /// None until it comes.
    pub before: Option<i64>,
    read: i64,
    told_silent: bool,
}

impl VoiceOnset {
    pub fn new(sample_rate: i32) -> Self {
        Self::with_silence(2 * i64::from(sample_rate))
    }

    pub fn with_silence(silent_after: i64) -> Self {
        VoiceOnset { silent_after, before: None, read: 0, told_silent: false }
    }

    /// True once, all zeroes so far: 麦克风没有声音.
    pub fn silent(&mut self) -> bool {
        if self.told_silent || self.before.is_some() || self.read < self.silent_after {
            return false;
        }
        self.told_silent = true;
        true
    }

    /// True for the window the first nonzero sample is in, once.
    pub fn window(&mut self, samples: &[f32]) -> bool {
        if self.before.is_some() {
            return false;
        }
        for (i, &s) in samples.iter().enumerate() {
            // a NaN from the HAL is no more the microphone on than a zero
            if s != 0.0 && s.is_finite() {
                self.before = Some(self.read + i as i64);
                return true;
            }
        }
        self.read += samples.len() as i64;
        false
    }
}

/// Where a lift falls and the frames captured (`VoiceCaptureEnd.Stamp`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub lift_frame: i64,
    pub captured: i64,
}

/// Stops the microphone a tail after the lift (`VoiceCaptureEnd`).
#[derive(Clone, Debug)]
pub struct VoiceCaptureEnd {
    buffer_frames: i64,
    pub tail: i64,
    slack: i64,
    pub stop_at: Option<i64>,
    pub read: i64,
    pub lift_frame: Option<i64>,
    lift_uptime: i64,
    heard_at: i64,
}

impl VoiceCaptureEnd {
    pub const GIVE_UP_MS: i64 = 1000;

    pub fn new(sample_rate: i32, buffer_frames: i32) -> Self {
        assert!(sample_rate > 0, "sampleRate {sample_rate}");
        VoiceCaptureEnd {
            buffer_frames: i64::from(buffer_frames),
            tail: i64::from(sample_rate * 3 / 10),
            slack: i64::from(sample_rate / 5),
            stop_at: None,
            read: 0,
            lift_frame: None,
            lift_uptime: 0,
            heard_at: i64::MIN,
        }
    }

    /// The lift counts as seen before this window.
    pub fn window(
        &mut self,
        n: i32,
        now: i64,
        lift_uptime: Option<i64>,
        stamp: impl FnOnce(i64) -> Option<Stamp>,
    ) -> bool {
        if self.stop_at.is_none()
            && let Some(lift) = lift_uptime
        {
            let st = stamp(lift);
            self.lift_frame = st.map(|s| s.lift_frame);
            let read = self.read;
            self.lift(st.map(|s| s.lift_frame), read, lift, st.map_or(read, |s| s.captured));
        }
        if n > 0 {
            self.read += i64::from(n);
            self.heard_at = now;
        }
        self.over(self.read, now)
    }

    pub fn lift(&mut self, lift_frame: Option<i64>, read: i64, at: i64, captured: i64) {
        if self.stop_at.is_some() {
            return;
        }
        // held to the buffer, the HAL's error still kept the microphone open seconds past the lift
        let believed = lift_frame.filter(|_| captured <= read + self.buffer_frames);
        let most = read.max(captured) + self.tail + self.slack;
        self.stop_at = Some(match believed {
            None => read + self.tail,
            Some(b) => (b + self.tail).clamp(read, most),
        });
        self.lift_uptime = at;
    }

    pub fn over(&self, read: i64, now: i64) -> bool {
        let Some(stop) = self.stop_at else { return false };
        read >= stop || now.wrapping_sub(self.lift_uptime.max(self.heard_at)) >= Self::GIVE_UP_MS
    }

    /// Both on CLOCK_MONOTONIC; none for nanoTime 0, which some HALs hand back before the first real one.
    pub fn frame_at(frame_position: i64, nano_time: i64, event_ns: i64, rate: i32) -> Option<i64> {
        if nano_time <= 0 {
            return None;
        }
        Some(
            frame_position.wrapping_add(event_ns.wrapping_sub(nano_time).wrapping_mul(i64::from(rate)) / 1_000_000_000),
        )
    }
}

/// silero's input for one window's odds: the context heard before it, then the window (`VoiceOddsInput`).
#[derive(Clone, Debug)]
pub struct VoiceOddsInput {
    window: usize,
    context: usize,
    input: Vec<f32>,
    before: Vec<f32>,
}

impl VoiceOddsInput {
    pub const CONTEXT: usize = 64;

    pub fn new(window: usize, context: usize) -> Self {
        assert!(window > 0, "window {window} context {context}");
        VoiceOddsInput { window, context, input: vec![0.0; context + window], before: vec![0.0; context] }
    }

    /// silero's context at [rate]: its model knows 16 kHz and 8 kHz only.
    pub fn context_for(rate: i32) -> usize {
        match rate {
            16_000 => Self::CONTEXT,
            8_000 => Self::CONTEXT / 2,
            _ => panic!("silero at {rate} Hz"),
        }
    }

    /// The input for [samples] if it is a whole window, else none (it only becomes the next one's context).
    pub fn next(&mut self, samples: &[f32]) -> Option<&[f32]> {
        let whole = samples.len() == self.window;
        if whole {
            self.input[..self.context].copy_from_slice(&self.before);
            self.input[self.context..].copy_from_slice(samples);
        }
        self.remember(samples);
        if whole { Some(&self.input) } else { None }
    }

    fn remember(&mut self, samples: &[f32]) {
        let n = samples.len();
        let c = self.context;
        if n >= c {
            self.before.copy_from_slice(&samples[n - c..]);
        } else {
            self.before.copy_within(n..c, 0);
            self.before[c - n..].copy_from_slice(samples);
        }
    }
}

/// The enhanced voice's cut odds, a read at a time (`VoiceOdds`): the platform scores [VoiceOdds::input]'s window and
/// hands the odds to [VoiceOdds::scored]; below 0 (the model failed) every read after is speech.
#[derive(Clone, Debug)]
pub struct VoiceOdds {
    input: VoiceOddsInput,
    scoring: bool,
    last: f32,
    threshold: f32,
    /// Windows scored at the threshold or more.
    pub speech: i32,
}

impl VoiceOdds {
    pub fn new(window: usize, sample_rate: i32, scoring: bool) -> Self {
        VoiceOdds {
            input: VoiceOddsInput::new(window, VoiceOddsInput::context_for(sample_rate)),
            scoring,
            last: 1.0,
            threshold: crate::quiet::THRESHOLD,
            speech: 0,
        }
    }

    /// Counted as speech from [threshold] (灵敏度).
    pub fn at(mut self, threshold: f32) -> Self {
        self.threshold = threshold;
        self
    }

    /// What to score for [samples], none if nothing is (no detector, a short read): then [VoiceOdds::unscored].
    pub fn input(&mut self, samples: &[f32]) -> Option<Vec<f32>> {
        let window = self.input.next(samples)?.to_vec();
        if self.scoring { Some(window) } else { None }
    }

    pub fn unscored(&self) -> f32 {
        self.last
    }

    pub fn scored(&mut self, odds: f32) -> f32 {
        if odds < 0.0 {
            self.scoring = false;
            self.last = 1.0;
            return self.last;
        }
        self.last = odds;
        if odds >= self.threshold {
            self.speech += 1;
        }
        odds
    }

    /// `VoiceOdds.next` with the model as [score].
    pub fn next(&mut self, samples: &[f32], score: impl FnOnce(&[f32]) -> f32) -> f32 {
        match self.input(samples) {
            Some(w) => {
                let odds = score(&w);
                self.scored(odds)
            }
            None => self.unscored(),
        }
    }
}

/// One microphone read made into the recognizer's samples and silero's (`VoiceRead`).
#[derive(Clone, Debug)]
pub struct VoiceRead {
    pub gain: VoiceGain,
    high_pass: VoiceHighPass,
}

/// A read as [VoiceRead::next] leaves it.
#[derive(Clone, Debug)]
pub struct Read {
    /// For the recognizer: gained.
    pub samples: Vec<f32>,
    /// For both detectors: high-passed after the gain.
    pub for_silero: Vec<f32>,
}

impl VoiceRead {
    pub fn new(sample_rate: i32) -> Self {
        VoiceRead {
            gain: VoiceGain::new(sample_rate),
            high_pass: VoiceHighPass::new(sample_rate, VoiceHighPass::CUTOFF_HZ),
        }
    }

    /// [buffer], a non-finite sample made 0 in place, gained; the detectors' copy high-passed.
    pub fn next(&mut self, buffer: &mut [f32]) -> Read {
        // a NaN from the HAL would stay in the gain's and the filter's state for the rest of the talk
        for s in buffer.iter_mut() {
            if !s.is_finite() {
                *s = 0.0;
            }
        }
        let mut samples = buffer.to_vec();
        self.gain.apply(&mut samples);
        let mut for_silero = vec![0f32; samples.len()];
        self.high_pass.filter(&samples, &mut for_silero);
        Read { samples, for_silero }
    }
}

#[cfg(test)]
mod tests {
    use super::VoiceOnset;

    /// The time before the first sound goes by it: taken as the start, speech would be timed from a broken read.
    #[test]
    fn a_broken_sample_is_not_the_microphone_starting() {
        let mut onset = VoiceOnset::new(16_000);
        assert!(!onset.window(&[f32::NAN; 512]));
        let mut window = [0f32; 512];
        window[7] = f32::INFINITY;
        assert!(!onset.window(&window));
        assert_eq!(onset.before, None);
        window[5] = 0.01;
        window[0] = f32::NAN;
        assert!(onset.window(&window));
        assert_eq!(onset.before, Some(1029));
    }
}

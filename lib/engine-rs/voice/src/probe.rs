// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 灵敏度's 试一试: the microphone read as a talk reads it, and for each sensitivity whether silero would hear speech.
//! No model is run here: the platform scores each window [VoiceProbe::pcm] gives and hands the odds back.

use crate::quiet::{MIN_SPEECH_S, Sensitivity};
use crate::run::{SAMPLE_RATE, WINDOW};
use crate::sound::{VoiceOddsInput, VoiceRead};

/// What the page shows: the level as a talk's meter has it, and per [Sensitivity::ALL] whether it hears speech now and
/// whether it did since the probe opened.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProbeState {
    pub level: f32,
    pub speaking: [bool; 3],
    pub heard: [bool; 3],
}

pub struct VoiceProbe {
    read: VoiceRead,
    input: VoiceOddsInput,
    carry: Vec<f32>,
    // windows in a row at each sensitivity's threshold or more
    runs: [usize; 3],
    state: ProbeState,
}

impl Default for VoiceProbe {
    fn default() -> Self {
        Self::new()
    }
}

// a talk's minimum speech, in windows: shorter typed coughs
fn min_windows() -> usize {
    (MIN_SPEECH_S * SAMPLE_RATE as f32 / WINDOW as f32).round() as usize
}

impl VoiceProbe {
    pub fn new() -> Self {
        VoiceProbe {
            read: VoiceRead::new(SAMPLE_RATE),
            input: VoiceOddsInput::new(WINDOW, VoiceOddsInput::context_for(SAMPLE_RATE)),
            carry: Vec::new(),
            runs: [0; 3],
            state: ProbeState::default(),
        }
    }

    /// The microphone's samples at 16 kHz: silero's input for each whole window, to be scored in order.
    pub fn pcm(&mut self, samples: &[f32]) -> Vec<Vec<f32>> {
        self.carry.extend_from_slice(samples);
        let mut asks = Vec::new();
        let mut at = 0;
        while self.carry.len() - at >= WINDOW {
            let mut raw = self.carry[at..at + WINDOW].to_vec();
            at += WINDOW;
            let read = self.read.next(&mut raw);
            self.state.level = crate::run::level(&read.samples);
            if let Some(w) = self.input.next(&read.for_silero) {
                asks.push(w.to_vec());
            }
        }
        self.carry.drain(..at);
        asks
    }

    /// silero's odds for [VoiceProbe::pcm]'s windows; below 0 (the model failed) is no speech.
    pub fn scored(&mut self, odds: &[f32]) -> &ProbeState {
        for &o in odds {
            for (i, s) in Sensitivity::ALL.into_iter().enumerate() {
                self.runs[i] = if o >= s.threshold() { self.runs[i] + 1 } else { 0 };
                self.state.speaking[i] = self.runs[i] >= min_windows();
                self.state.heard[i] |= self.state.speaking[i];
            }
        }
        &self.state
    }

    pub fn state(&self) -> &ProbeState {
        &self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(n: usize, amplitude: f32) -> Vec<f32> {
        (0..n).map(|i| amplitude * ((i as f32) * 0.3).sin()).collect()
    }

    // @Uat("VO-74")
    #[test]
    fn each_whole_window_is_asked_once_with_its_context() {
        let mut p = VoiceProbe::new();
        assert!(p.pcm(&tone(500, 0.1)).is_empty());
        let asks = p.pcm(&tone(24, 0.1));
        assert_eq!(1, asks.len());
        assert_eq!(WINDOW + VoiceOddsInput::CONTEXT, asks[0].len());
        assert_eq!(1, p.pcm(&tone(500, 0.1)).len());
        // past the gain's first windows, which it mutes as a HAL's pop
        assert_eq!(4, p.pcm(&tone(4 * WINDOW, 0.1)).len());
        assert!(p.state().level > 0.0);
    }

    #[test]
    fn a_sensitivity_hears_speech_held_at_its_threshold_for_the_minimum() {
        let mut p = VoiceProbe::new();
        // 0.2: over 很高's 0.15 only; four windows are under the minimum
        p.scored(&[0.2; 4]);
        assert_eq!([false; 3], p.state().heard);
        p.scored(&[0.2]);
        assert_eq!([false, false, true], p.state().speaking);
        // stopped: not speaking, still heard
        p.scored(&[0.05, -1.0]);
        assert_eq!(ProbeState { level: 0.0, speaking: [false; 3], heard: [false, false, true] }, *p.state());
        p.scored(&[0.9; 5]);
        assert_eq!([true; 3], p.state().heard);
        assert_eq!(5, min_windows());
    }
}

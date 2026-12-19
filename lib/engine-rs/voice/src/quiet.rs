// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Whether a segment is typed or was the room (`VoiceQuiet`): the recognizer reads a lifted room's floor as words, so a
//! segment is typed where silero heard speech in it, and a short Latin phrase only when loud too.

use crate::fdlibm;
use crate::jmath::round_to_int;
use crate::jtext::{code_point_at, is_han_script};
use std::collections::HashMap;
use youmo_engine::text::is_letter_or_digit;

/// silero's odds of speech for both voices: 0.4 lost a sentence in a car, under 0.35 more noise was typed.
pub const THRESHOLD: f32 = 0.35;
/// Seconds at [THRESHOLD] before a window is voiced: shorter typed coughs, longer missed a crisp 「好」.
pub const MIN_SPEECH_S: f32 = 0.16;
/// dBFS (the 3rd loudest window) loud whatever the floor.
pub const LOUD: f64 = -50.0;
/// A steady noise's 3rd loudest window is 1 (white) to 5 (pink) over its floor.
pub const RISE: f64 = 8.0;
pub const RANK: usize = 3;
pub const SKIP: i32 = 3;
/// A phone's quietest room is some -70.
pub const SILENT: f64 = -100.0;
pub const FLOOR_PERCENT: i32 = 10;
/// 「I'm sorry」 is 7, 「Look friends」 11.
pub const SHORT: i32 = 12;
const BOTTOM: f64 = -120.0;
const BINS: usize = 121;

/// 语音输入 → 灵敏度: silero's threshold, for both voices; only it changes, not when a talk counts as over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sensitivity {
    #[default]
    Normal,
    /// Soft speech: heard at odds a room's noise reaches more often.
    High,
    /// Very soft speech, for a quiet room.
    Higher,
}

impl Sensitivity {
    pub const ALL: [Sensitivity; 3] = [Sensitivity::Normal, Sensitivity::High, Sensitivity::Higher];

    /// The setting's stored value; Normal for any other.
    pub fn by_name(name: &str) -> Self {
        Self::ALL.into_iter().find(|s| s.name() == name).unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        match self {
            Sensitivity::Normal => "Normal",
            Sensitivity::High => "High",
            Sensitivity::Higher => "Higher",
        }
    }

    pub fn threshold(self) -> f32 {
        match self {
            Sensitivity::Normal => THRESHOLD,
            Sensitivity::High => 0.25,
            Sensitivity::Higher => 0.15,
        }
    }

    /// The enhanced voice's odds that still count once speech began: a third of the threshold at least, so a soft
    /// threshold does not hold through the room.
    pub fn hold(self) -> f32 {
        let t = self.threshold();
        (t - 0.15).max(t / 3.0)
    }
}

/// Why a segment was typed or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Why {
    Voiced,
    Soft,
    Blind,
    Unvoiced,
    Latin,
    NoLevel,
}

impl Why {
    pub const ALL: [Why; 6] = [Why::Voiced, Why::Soft, Why::Blind, Why::Unvoiced, Why::Latin, Why::NoLevel];

    pub fn kept(self) -> bool {
        matches!(self, Why::Voiced | Why::Soft | Why::Blind)
    }

    pub fn name(self) -> &'static str {
        match self {
            Why::Voiced => "voiced",
            Why::Soft => "soft",
            Why::Blind => "blind",
            Why::Unvoiced => "unvoiced",
            Why::Latin => "latin",
            Why::NoLevel => "no_level",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct VoiceQuiet {
    // a window each: where it ends (samples from the opening), its level (NaN: no sound), voiced, read without a detector
    ends: Vec<i64>,
    levels: Vec<f64>,
    voiced: Vec<bool>,
    blind: Vec<bool>,
    read: i64,
    with_sound: i32,
    bins: Vec<i32>,
    binned: i32,
    // each segment's last judgement by where it starts: live text is judged again as it grows, the close's stands
    judged: HashMap<i64, Why>,
}

impl VoiceQuiet {
    pub fn new() -> Self {
        VoiceQuiet { bins: vec![0; BINS], ..Default::default() }
    }

    /// [speech] none: no VAD.
    pub fn window(&mut self, samples: &[f32], speech: Option<bool>) {
        let n = samples.len();
        if n == 0 {
            return;
        }
        let mut sum = 0.0;
        for &s in samples {
            sum += f64::from(s) * f64::from(s);
        }
        self.read += n as i64;
        // NaN or infinite samples are no sound; digital silence's sparse ±1 would set the floor far too low
        let audible = sum > 0.0 && !sum.is_infinite() && 10.0 * fdlibm::log10(sum / n as f64) >= SILENT;
        let sound = audible && {
            self.with_sound += 1;
            self.with_sound > SKIP
        };
        let db = if sound { 10.0 * fdlibm::log10(sum / n as f64) } else { f64::NAN };
        if sound {
            self.bins[round_to_int(db - BOTTOM).clamp(0, BINS as i32 - 1) as usize] += 1;
            self.binned += 1;
        }
        self.ends.push(self.read);
        self.levels.push(db);
        self.voiced.push(speech == Some(true));
        self.blind.push(speech.is_none());
    }

    /// Whether anyone spoke so far, as the detector heard; with none, whether there was any sound.
    pub fn voice(&self) -> bool {
        self.voiced.contains(&true) || (self.blind.contains(&true) && self.binned > 0)
    }

    pub fn keeps(&mut self, text: &[u16], from: i64, to: i64) -> bool {
        let why = self.why(text, from, to);
        // a close that cleans to nothing typed nothing: its live text's judgement must not stand
        if text.is_empty() {
            self.judged.remove(&from);
        } else {
            self.judged.insert(from, why);
        }
        why.kept()
    }

    fn why(&self, text: &[u16], from: i64, to: i64) -> Why {
        let count = self.ends.len();
        let first = self.first_ending_after(from);
        let last = (self.first_ending_after(to - 1) + 1).min(count);
        let mut any_voiced = false;
        for i in first..last {
            if self.blind[i] {
                return Why::Blind;
            }
            if self.voiced[i] {
                any_voiced = true;
            }
        }
        let latin = latin_short(text);
        if any_voiced && !latin {
            return Why::Voiced;
        }
        if !any_voiced && latin {
            return Why::Latin;
        }
        let level = self.third(first, last);
        if !level.is_finite() {
            return Why::NoLevel;
        }
        if any_voiced {
            if level >= LOUD || level - self.floor() >= RISE { Why::Voiced } else { Why::Latin }
        } else if level < LOUD {
            Why::Soft
        } else {
            Why::Unvoiced
        }
    }

    // the RANKth loudest window's level, -inf if fewer have sound
    fn third(&self, first: usize, last: usize) -> f64 {
        let mut top = [f64::NEG_INFINITY; RANK];
        for &l in &self.levels[first..last.max(first)] {
            // NaN (no sound) is above nothing
            if l > top[RANK - 1] {
                let mut k = RANK - 1;
                while k > 0 && top[k - 1] < l {
                    top[k] = top[k - 1];
                    k -= 1;
                }
                top[k] = l;
            }
        }
        top[RANK - 1]
    }

    /// The talk in numbers, never what was said.
    pub fn summary(&self) -> String {
        let whys: Vec<String> = Why::ALL
            .iter()
            .map(|w| format!("{}={}", w.name(), self.judged.values().filter(|j| *j == w).count()))
            .collect();
        format!(
            "windows={} sound={} speechWindows={} floor={} loud3={} segments={} {}",
            self.ends.len(),
            self.binned,
            self.voiced.iter().filter(|v| **v).count(),
            crate::jtext::format_fixed(if self.binned > 0 { self.floor() } else { f64::NAN }, 0),
            crate::jtext::format_fixed(self.third(0, self.ends.len()), 1),
            self.judged.len(),
            whys.join(" ")
        )
    }

    fn first_ending_after(&self, sample: i64) -> usize {
        self.ends.partition_point(|&e| e <= sample)
    }

    // the FLOOR_PERCENTth percentile of the windows with sound
    fn floor(&self) -> f64 {
        let k = self.binned * FLOOR_PERCENT / 100;
        let mut seen = 0;
        for (b, &n) in self.bins.iter().enumerate() {
            seen += n;
            if seen > k {
                return BOTTOM + b as f64;
            }
        }
        BOTTOM
    }
}

/// What the recognizer makes of a room.
pub fn latin_short(text: &[u16]) -> bool {
    let mut letters = 0;
    let mut i = 0;
    while i < text.len() {
        let (c, n) = code_point_at(text, i);
        if is_han_script(c) {
            return false;
        }
        if is_letter_or_digit(c) {
            letters += 1;
        }
        i += n;
    }
    (1..=SHORT).contains(&letters)
}

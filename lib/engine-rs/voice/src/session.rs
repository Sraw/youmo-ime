// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A talk's small rules around the run: where it may be typed (`VoiceCommit`), the space key held to talk
//! (`VoiceHold`), how a talk starts (`VoiceStart`), and the `voice talk:` log line (`VoiceTalkLine`).

use crate::jtext::Text;

/// Null: nothing heard, another field, or a password one.
pub fn typed(text: &[u16], same_field: bool, password_field: bool) -> Option<Text> {
    (!text.is_empty() && same_field && !password_field).then(|| text.to_vec())
}

/// As ContextMemory.field names it, so the inputs one view holds (a WebView's) are told apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub package_name: Option<String>,
    pub field_id: i32,
    pub input_type: i32,
    pub field_name: Option<String>,
    pub hint_text: Option<String>,
}

const NO_ID: i32 = -1;

/// By app, view id and traits, not the platform's field object (a restart gives a new one); an unset id (0, -1) tells
/// nothing, the same object always does.
pub fn same_field(said: Option<&Field>, now: Option<&Field>, identical: bool) -> bool {
    identical || matches!((said, now), (Some(s), Some(n)) if s == n && s.field_id != 0 && s.field_id != NO_ID)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Talk,
    Cancel,
}

/// Hold to talk on the space key: the finger's zone, and what lifting does; lifting after sliding up the cancel
/// distance drops it.
#[derive(Clone, Debug)]
pub struct VoiceHold {
    cancel_distance: f32,
    pub zone: Zone,
    /// What is heard now is the last of it.
    pub released: bool,
}

impl VoiceHold {
    pub fn new(cancel_distance: f32) -> Self {
        VoiceHold { cancel_distance, zone: Zone::Talk, released: false }
    }

    /// Up is negative; whether the zone changed.
    pub fn moved(&mut self, dy: f32) -> bool {
        if self.released {
            return false;
        }
        let now = if -dy >= self.cancel_distance { Zone::Cancel } else { Zone::Talk };
        if now == self.zone {
            return false;
        }
        self.zone = now;
        true
    }

    /// Type what was said, or drop it.
    pub fn release(&mut self) -> bool {
        self.released = true;
        self.zone == Zone::Talk
    }
}

/// How a talk starts as the keyboard is set now: the voice page's 怎么开始说话 line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceStart {
    HoldOrMic,
    Hold,
    Mic,
    Neither,
}

impl VoiceStart {
    pub fn of(hold_talks: bool, mic_on_bar: bool) -> Self {
        match (hold_talks, mic_on_bar) {
            (true, true) => VoiceStart::HoldOrMic,
            (true, false) => VoiceStart::Hold,
            (false, true) => VoiceStart::Mic,
            (false, false) => VoiceStart::Neither,
        }
    }
}

/// The always-on `voice talk:` line, numbers only, never what was said; the UAT reads it as name=value pairs.
pub fn talk_line(end: &str, engine: &str, capture: &str, quiet: &str, typed: bool) -> String {
    format!("voice talk: end={end} engine={engine} {capture} {quiet} typed={}", i32::from(typed))
}

pub fn talk_line_base(kept: i32, dropped: i32) -> String {
    format!("base kept={kept} dropped={dropped}")
}

/// [cpu]: the Fun runtime's cpu info, none before the model opens.
pub fn talk_line_enhanced(odds_speech: i32, blocks: i32, wholes: i32, part_ends: i32, cpu: Option<&str>) -> String {
    format!(
        "fun oddsSpeech={odds_speech} blocks={blocks} wholes={wholes} partEnds={part_ends} cpu=[{}]",
        cpu.unwrap_or("null")
    )
}

pub fn talk_line_capture(env_peak: Option<f64>, peak_gain_db: f64, vad_windows: i32) -> String {
    let peak = env_peak.map_or_else(|| "null".to_string(), |p| crate::jtext::format_fixed(p, 1));
    format!("envPeak={peak} peakGainDb={} vadWindows={vad_windows}", crate::jtext::format_fixed(peak_gain_db, 1))
}

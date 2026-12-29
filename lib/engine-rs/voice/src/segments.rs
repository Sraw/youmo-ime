// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! One talk's segments, each closed at an endpoint; the room's neither shown nor typed (`VoiceSegments`). The platform
//! runs sherpa-onnx's stream: it feeds the samples, decodes while it is ready and tells each decode here, a partial
//! text or an endpoint (then resets the stream); at the end it feeds the padding, finishes the input, decodes and
//! tells the last result.

use crate::jtext::{Text, is_ws};
use crate::quiet::VoiceQuiet;

// the backlog at an endpoint, a chunk and its context at most, well inside a silence endpoint's trailing silence: the
// run feeds no more than a read's worth ahead of the answers (`FED_AT_ONCE`)
const UNDECODED_SECONDS: f64 = 0.5;

/// A segment's result as the recognizer gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct SegmentResult {
    pub text: Text,
    /// Seconds from the stream's last reset; none: none.
    pub first_time: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct VoiceSegments {
    sample_rate: i32,
    /// From the microphone's opening; this segment's from [start] for the quiet, its timestamps from [reset_at].
    fed: i64,
    start: i64,
    reset_at: i64,
    last: Text,
    // one held back as the room's, unchanged, is not told again (each telling resets heard and the quiet's timer)
    shown: Text,
    /// Segments closed with something in them.
    pub kept: i32,
    /// Segments with text the quiet took for the room's.
    pub dropped: i32,
    /// Late by what was undecoded at the reset before it (no more than a chunk).
    pub speech_start: Option<i32>,
}

impl VoiceSegments {
    pub fn new(sample_rate: i32) -> Self {
        VoiceSegments {
            sample_rate,
            fed: 0,
            start: 0,
            reset_at: 0,
            last: Text::new(),
            shown: Text::new(),
            kept: 0,
            dropped: 0,
            speech_start: None,
        }
    }

    /// [n] samples went to the stream (not the padding, which is not counted as heard).
    pub fn accepted(&mut self, n: usize) {
        self.fed += n as i64;
    }

    pub fn fed(&self) -> i64 {
        self.fed
    }

    /// A decode with no endpoint: what to show anew, if anything.
    pub fn decoded(&mut self, text: &[u16], quiet: &mut VoiceQuiet) -> Option<Text> {
        // a short word held back while it had no level is shown once it has, though unchanged
        if text != &self.last[..] || (self.shown[..] != *text && !text.is_empty()) {
            self.last = text.to_vec();
            // the room's phrase shows no more than it is typed
            let heard = self.heard(text, quiet);
            if heard == self.shown {
                return None;
            }
            self.shown = heard.clone();
            return Some(heard);
        }
        None
    }

    /// A decode at an endpoint, the stream reset after: the closed segment's text, if one is told. [choose] picks
    /// the text from the result's n-best.
    pub fn endpoint(
        &mut self,
        result: &SegmentResult,
        choose: impl FnOnce() -> Text,
        quiet: &mut VoiceQuiet,
    ) -> Option<Text> {
        let closed = self.close(result, choose, quiet);
        self.reset_at = self.fed;
        // what was fed but not decoded at the endpoint is the next segment's: its windows judged with it
        self.start = 0i64.max(self.fed - (f64::from(self.sample_rate) * UNDECODED_SECONDS) as i64);
        closed
    }

    /// The input finished and decoded: the last segment's text, if one is told.
    pub fn finished(
        &mut self,
        result: &SegmentResult,
        choose: impl FnOnce() -> Text,
        quiet: &mut VoiceQuiet,
    ) -> Option<Text> {
        self.close(result, choose, quiet)
    }

    fn close(&mut self, result: &SegmentResult, choose: impl FnOnce() -> Text, quiet: &mut VoiceQuiet) -> Option<Text> {
        self.last.clear();
        if result.text.iter().all(|&c| is_ws(c)) {
            // what showed of it was taken back by the recognizer: taken back here too
            let told = if self.shown.is_empty() { None } else { Some(Text::new()) };
            self.shown.clear();
            return told;
        }
        // the room's: what showed of it goes, nothing is kept
        let chosen = choose();
        let text = self.heard(&chosen, quiet);
        if text.is_empty() && !chosen.is_empty() {
            self.dropped += 1;
        }
        // a segment's timestamps count from the reset before it
        if !text.is_empty() {
            if self.kept == 0 {
                self.speech_start =
                    result.first_time.map(|t| (self.reset_at as f32 + t * self.sample_rate as f32) as i32);
            }
            self.kept += 1;
        }
        let told = if !text.is_empty() || !self.shown.is_empty() { Some(text) } else { None };
        self.shown.clear();
        told
    }

    fn heard(&self, text: &[u16], quiet: &mut VoiceQuiet) -> Text {
        if quiet.keeps(text, self.start, self.fed) { text.to_vec() } else { Text::new() }
    }
}

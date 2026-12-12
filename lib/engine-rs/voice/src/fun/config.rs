// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

/// The enhanced voice's numbers (`FunConfig`), each measured on the evaluation set or decided by the owner.
///
/// A **segment** runs from speech to a [pause_ms] pause; a **part** is a segment cut at [part_ms], at the quietest
/// window of the [soft_cut_ms] before; a **block** is the segments whose speech is [block_pause_ms] apart at most,
/// [block_ms] at most, recognized whole when it ends.
#[derive(Clone, Debug, PartialEq)]
pub struct FunConfig {
    pub sample_rate: i32,
    pub threshold: f32,
    /// Once speech began, odds down to this still count as speech.
    pub hold_threshold: f32,
    pub pause_ms: i64,
    pub min_speech_ms: i64,
    pub pad_ms: i64,
    /// A soft first syllable is under the threshold: begun 0.3 s early, a block late in it read 「我们」 as 「你们」.
    pub lead_ms: i64,
    pub part_ms: i64,
    pub soft_cut_ms: i64,
    pub block_pause_ms: i64,
    pub block_ms: i64,
    /// The shortest time between ticks; longer when ticks and part ends would take more than [duty] of the time.
    pub tick_ms: i64,
    pub duty: f64,
    pub tick_target_share: f64,
    /// After the release, what may be spent on whole blocks before the parts' text is taken instead.
    pub release_budget_ms: i64,
    /// Audio not yet recognized: told once past [behind_ms]; past [stop_ms] the microphone stops.
    pub behind_ms: i64,
    pub stop_ms: i64,
    /// Since the last final text: a long talk is not given up while it keeps coming.
    pub give_up_ms: i64,
    /// Slower than calibrated by this much is heat, whatever the thermal status says.
    pub slowed: f64,
    /// A block after a pause shorter than this is recognized with the untyped end of the one before.
    pub seam_pause_ms: i64,
    /// Not past this from the audio's start to the block's end: 40 s was the longest measured.
    pub seam_max_ms: i64,
    /// Before the release, the end of a part alone in its block is recognized as the whole block would be.
    pub whole_at_part_end: bool,
}

impl Default for FunConfig {
    fn default() -> Self {
        let threshold = crate::quiet::THRESHOLD;
        FunConfig {
            sample_rate: 16_000,
            threshold,
            hold_threshold: threshold - 0.15,
            pause_ms: 600,
            min_speech_ms: 250,
            pad_ms: 300,
            lead_ms: 500,
            part_ms: 8_000,
            soft_cut_ms: 3_000,
            block_pause_ms: 1_200,
            block_ms: 20_000,
            tick_ms: 2_000,
            duty: 0.45,
            tick_target_share: 0.4,
            release_budget_ms: 2_000,
            behind_ms: 30_000,
            stop_ms: 60_000,
            give_up_ms: 15_000,
            slowed: 1.5,
            seam_pause_ms: 3_000,
            seam_max_ms: 40_000,
            whole_at_part_end: true,
        }
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Voice input's mark sets in one place (`VoiceMarks`), so a new tagger mark goes into every set it belongs in.

use crate::jtext::{Text, replace, u16s};

/// polish-tagger.json's `after` labels' characters.
pub const TAGGED: &str = "，。？！、…：；“”";
/// What the live text trims at a joint and an end.
pub const JOINING: &str = "，。？！、；：,.?!;:…";
/// Not 「.」 (3.5), 「：」 (what follows belongs to it) nor 「…」.
pub const LIVE_ENDS: &str = "。？！；，、?!;,";
/// For a cough or a breath (VoiceText), Java regex `\s` included.
pub const PAUSES: &str = "。，、！？.,!?…";
/// Closes nothing at a stretch's end; not a colon ("如下："), a question's or an exclamation's, which were meant.
pub const CLOSING: &str = "。.，,、；;";
/// VoiceEnd's.
pub const ENDING: &str = "。.，,、；;：:？?！!…";
/// Full width, index for index with what English writes.
pub const WIDE: &str = "，？！：；";
pub const ASCII: &str = ",?!:;";
/// No mark is put after one.
pub const STOPS: &str = ".。？！";
/// Each of [LIVE_ENDS] among them.
pub const NUMBER_BREAKS: [&str; 12] = ["，", "。", "？", "！", "、", "…", "：", "；", ",", "?", "!", ";"];
pub const PAUSE_BEFORE: &str = "，、；：";
/// Where a block's 。 was taken out at a pause inside a sentence: the polish writes its own mark there. Never typed.
pub const SEAM: u16 = 0x2063;

/// Without [SEAM]: what is typed, or given the recognizer.
pub fn unseamed(s: &[u16]) -> Text {
    if s.contains(&SEAM) { replace(s, &[SEAM], &[]) } else { s.to_vec() }
}

/// [SEAM] as the 。 it took the place of: typed with no polish to read the pause.
pub fn restored(s: &[u16]) -> Text {
    if s.contains(&SEAM) { replace(s, &[SEAM], &u16s("。")) } else { s.to_vec() }
}

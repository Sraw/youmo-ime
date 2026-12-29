// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Voice input's mark sets in one place (`VoiceMarks`), so a new tagger mark goes into every set it belongs in.

use crate::jtext::{Text, among, replace, trim_end, trim_start_by, u16s};

/// polish-tagger.json's `after` labels' characters.
pub const TAGGED: &str = "，。？！、…：；“”";
/// What Fun-ASR writes: [TAGGED], their ASCII forms and quotes, but not ' (don't); and [SEAM]. One of these at a talk's
/// end the recognizer put there itself, so it stays.
pub const RECOGNIZED: &str = "，。？！、…：；“”,.?!:;\"‘’\u{2063}";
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
const WIDE_MARKS: &str = "，。？！、：；…";
pub const PAUSE_BEFORE: &str = "，、；：";
/// Where a block's 。 was taken out at a pause inside a sentence: the polish writes its own mark there. Never typed.
pub const SEAM: u16 = 0x2063;

// one of each may stand side by side: 真的？！
const ASKING: &str = "？！";

const DOTS: u16 = '…' as u16;
const STOP: u16 = '。' as u16;

fn wide(c: u16) -> bool {
    among(c, WIDE_MARKS)
}

/// One mark for each run of full-width ones: the recognizer's, the tagger's and a stretch's own each put theirs where
/// two stretches join. ？ and ！, once each, go before 「……」, which is one mark, that before 。 and 。 before a pause; of two
/// pauses the later.
pub fn one_each(s: &[u16]) -> Text {
    let mut out = Text::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let n = s[i..].iter().take_while(|&&c| wide(c)).count();
        let run = &s[i..i + n];
        let has = |c: u16| run.contains(&c);
        if n == 0 {
            out.push(s[i]);
        } else if run.iter().any(|&c| among(c, ASKING)) {
            let from = out.len();
            for &c in run.iter().filter(|&&c| among(c, ASKING)) {
                if !out[from..].contains(&c) {
                    out.push(c);
                }
            }
        } else if has(DOTS) {
            let whole = run.windows(2).any(|w| w == [DOTS, DOTS]);
            out.extend_from_slice(if whole { &[DOTS, DOTS] } else { &[DOTS] });
        } else {
            out.push(if has(STOP) { STOP } else { run[n - 1] });
        }
        i += n.max(1);
    }
    out
}

/// [text] to follow [field]: with no mark first where [field] ends in one.
pub fn after_mark<'a>(text: &'a [u16], field: &[u16]) -> &'a [u16] {
    let ended = trim_end(field).last().is_some_and(|&c| among(c, JOINING));
    if ended { trim_start_by(text, wide) } else { text }
}

/// Without [SEAM]: what is typed, or given the recognizer.
pub fn unseamed(s: &[u16]) -> Text {
    if s.contains(&SEAM) { replace(s, &[SEAM], &[]) } else { s.to_vec() }
}

/// [SEAM] as the 。 it took the place of: typed with no polish to read the pause.
pub fn restored(s: &[u16]) -> Text {
    if s.contains(&SEAM) { replace(s, &[SEAM], &u16s("。")) } else { s.to_vec() }
}

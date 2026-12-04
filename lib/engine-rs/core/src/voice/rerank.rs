// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The recognizer's n-best reranked with the pinyin model (`VoiceRerank.kt`): of 恨佛系 and 很佛系, heard alike, it may
//! prefer the one nobody writes. Only hypotheses differing in Chinese characters compete.

use super::{is_han_script, is_punctuation};
use crate::phrase::java_compare;
use crate::text::{Text, code_points, is_whitespace};
use std::collections::HashSet;

/// `VoiceMarks.SEAM`: where a stretch was cut, the 。 it took the place of.
pub const SEAM: u16 = 0x2063;

// the model's log10 probability per character against the recognizer's mean log-probability per token
const WEIGHT: f32 = 0.7;

/// `VoiceRerank.Hypothesis`.
#[derive(Clone, Debug, PartialEq)]
pub struct Hypothesis {
    pub text: Text,
    pub score: f32,
}

/// `bare`: no punctuation, no spaces, no [SEAM]; hypotheses alike in it are one.
pub fn bare(text: &[u16]) -> Text {
    text.iter().copied().filter(|&c| !(is_whitespace(c) || is_punctuation(c) || c == SEAM)).collect()
}

/// `distinct`: one per [bare] text, the first (the best scored).
pub fn distinct(nbest: &[Hypothesis]) -> Vec<Hypothesis> {
    let mut seen = HashSet::new();
    nbest.iter().filter(|h| seen.insert(bare(&h.text))).cloned().collect()
}

/// `candidates`: those only Chinese characters set apart from the first (the recognizer's best).
pub fn candidates(hypotheses: &[Hypothesis]) -> Vec<Hypothesis> {
    let Some(first) = hypotheses.first() else { return Vec::new() };
    let rest = not_han(&bare(&first.text));
    hypotheses.iter().filter(|h| not_han(&bare(&h.text)) == rest).cloned().collect()
}

/// `best`: [log_probs] each [bare] text's log10 probability under the pinyin model; the first if there are none.
pub fn best<'a>(candidates: &'a [Hypothesis], log_probs: Option<&[f32]>) -> &'a Hypothesis {
    let Some(lp) = log_probs.filter(|lp| candidates.len() >= 2 && lp.len() == candidates.len()) else {
        return &candidates[0];
    };
    let value = |i: usize| {
        let n = bare(&candidates[i].text).len().max(1);
        candidates[i].score + WEIGHT * lp[i] / n as f32
    };
    let mut at = 0;
    let mut max = value(0);
    for i in 1..candidates.len() {
        let v = value(i);
        if java_compare(max, v).is_lt() {
            at = i;
            max = v;
        }
    }
    &candidates[at]
}

// `notHan`: the text without the Han script's code points, as `replace(Regex("\\p{IsHan}"), "")`
fn not_han(text: &[u16]) -> Text {
    let mut out = Text::with_capacity(text.len());
    for c in code_points(text) {
        if is_han_script(c) {
            continue;
        }
        if c >= 0x10000 {
            let v = c - 0x10000;
            out.push((0xD800 + (v >> 10)) as u16);
            out.push((0xDC00 + (v & 0x3FF)) as u16);
        } else {
            out.push(c as u16);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::u16s;

    fn h(t: &str, s: f32) -> Hypothesis {
        Hypothesis { text: u16s(t), score: s }
    }

    #[test]
    fn marks_and_spaces_are_not_compared() {
        assert_eq!(bare(&u16s("你好，世界 ！\u{2063}ok")), u16s("你好世界ok"));
        let d = distinct(&[h("你好。", -1.0), h("你好", -2.0), h("你号", -3.0)]);
        assert_eq!(d.len(), 2);
        let c = candidates(&[h("好的ok", -1.0), h("号的ok", -2.0), h("好的OK", -3.0)]);
        assert_eq!(c.len(), 2);
        assert_eq!(best(&c, Some(&[-9.0, -2.0])).text, u16s("号的ok"));
        assert_eq!(best(&c, None).text, u16s("好的ok"));
    }
}

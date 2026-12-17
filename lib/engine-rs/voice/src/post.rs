// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What is typed from recorded stretches, for `youmo-eval voice-post` (`VoicePost`), and the characters a recognizer
//! can write, for 生僻字屏蔽 (`VoiceEngine.recognizerChars`).

use crate::jtext::{Text, code_point_at, lines};
use crate::live::VoiceLive;
use crate::polish::{Tagger, VoicePolishStream};

/// Through the live text, with or without a polish stream; none if the tagger's labels are not here yet.
pub fn text(stretches: &[Text], polish: Option<VoicePolishStream>, tagger: &mut dyn Tagger) -> Option<Text> {
    let mut live = VoiceLive::new(polish);
    for raw in stretches {
        live.closed(raw, false, tagger)?;
    }
    Some(live.finish(tagger)?.unwrap_or_default())
}

/// The enhanced voice writes every common character, Extension A's too.
pub fn han_chars() -> Vec<Text> {
    (0x3400u16..=0x4DBF).chain(0x4E00..=0x9FFF).map(|c| vec![c]).collect()
}

/// The streaming voice's: each line of its tokens.txt a token and its id; those one Chinese character long, after the
/// word-start mark ▁ too, as it writes the same character.
pub fn recognizer_chars(fun: bool, tokens: &[u16]) -> Vec<Text> {
    if fun {
        return han_chars();
    }
    let mut seen = std::collections::HashSet::new();
    lines(tokens)
        .into_iter()
        .map(|l| match l.iter().position(|&c| c == 0x20) {
            Some(i) => &l[..i],
            None => l,
        })
        .map(|t| t.strip_prefix(&[WORD_START][..]).unwrap_or(t))
        .filter(|t| {
            !t.is_empty() && code_point_at(t, 0).1 == t.len() && crate::jtext::is_han_script(code_point_at(t, 0).0)
        })
        .filter(|t| seen.insert(t.to_vec()))
        .map(<[u16]>::to_vec)
        .collect()
}

/// SentencePiece's ▁, before a token that starts a word.
const WORD_START: u16 = 0x2581;

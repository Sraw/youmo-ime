// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A swipe shortcut's name or text in the key's preview bubble (ime-core's `PreviewLabel`): words smaller than the letter's
//! size and at most [MAX_EMS] wide (at letter size 快速输入 took three keys); one character as a symbol. Words shrink to the
//! least size, then are cut with [ELLIPSIS]; one line. Sizes are the scene's `SYMBOL_DP`, `WORDS_DP`, `MIN_WORDS_DP`.

use youmo_scene::kt::{is_whitespace, len16, trim};

use crate::pieces::cluster_bounds;

/// In characters of the words' size (恢复刚清除的 shrinks a little).
pub const MAX_EMS: i32 = 5;
pub const ELLIPSIS: &str = "…";
/// In UTF-16 units: far more than a bubble shows, so a cut text is told by [ELLIPSIS].
pub const MAX_TEXT: usize = 40;

#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub text: String,
    pub size: f32,
}

/// One character as seen (❤️, a flag, a family) is a symbol.
pub fn is_words(label: &str) -> bool {
    let (body, cut) = one_line(label);
    cut || ends(&body).len() > 1
}

/// Padding left out: [MAX_EMS] of `size`, or the key's face where wider.
pub fn room(key_width: f32, size: f32, padding: f32) -> f32 {
    (key_width - 2.0 * padding).max(MAX_EMS as f32 * size)
}

/// `measure` proportional to size; cut keeps whole characters as seen. A text past [MAX_TEXT] is cut already.
pub fn fit(label: &str, size: f32, min_size: f32, room: f32, mut measure: impl FnMut(&str, f32) -> f32) -> Fit {
    let (body, cut) = one_line(label);
    let text = if cut { format!("{body}{ELLIPSIS}") } else { body.clone() };
    let width = measure(&text, size);
    if width <= room {
        return Fit { text, size };
    }
    let shrunk = size * room / width;
    if shrunk >= min_size {
        return Fit { text, size: shrunk };
    }
    for end in ends(&body).into_iter().rev().skip(1) {
        let text = format!("{}{ELLIPSIS}", body[..end].trim_end_matches(is_whitespace));
        if measure(&text, min_size) <= room {
            return Fit { text, size: min_size };
        }
    }
    Fit { text: ELLIPSIS.into(), size: min_size }
}

// where each character as seen ends, in bytes
fn ends(text: &str) -> Vec<usize> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let bounds = cluster_bounds(&units);
    let mut chars = text.chars();
    let mut at = 0;
    let ends = bounds.windows(2).map(|w| {
        let mut left = w[1] - w[0];
        while left > 0 {
            let Some(c) = chars.next() else { break };
            left -= c.len_utf16();
            at += c.len_utf8();
        }
        at
    });
    ends.collect()
}

// ended where a character as seen ends (not in an emoji, a flag, a family); whether more than spaces went, to be told by
// the ellipsis
fn one_line(text: &str) -> (String, bool) {
    let end = if len16(text) > MAX_TEXT {
        ends(text).into_iter().take_while(|e| len16(&text[..*e]) <= MAX_TEXT).last().unwrap_or(0)
    } else {
        text.len()
    };
    let (line, rest) = text.split_at(end);
    let mut body = String::with_capacity(end);
    for c in line.chars() {
        if !c.is_whitespace() {
            body.push(c);
        } else if !body.ends_with(' ') {
            body.push(' ');
        }
    }
    (trim(&body).into(), !rest.chars().all(is_whitespace))
}

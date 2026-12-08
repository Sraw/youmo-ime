// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A swipe's text as its key shows it (ime-core's `KeyMarkText`): at most [SHOWN] graphemes then [ELLIPSIS]; whitespace
//! runs as one space, a text of nothing else as signs (␣ ↵ ⇥). Whitespace is Unicode's White_Space, as `\s` on Android.

use unicode_segmentation::UnicodeSegmentation;
use youmo_scene::kt::{is_whitespace, trim};

pub const SHOWN: usize = 2;
pub const ELLIPSIS: &str = "…";

// a key with nothing seen on it would look unset
fn signs(text: &str) -> String {
    let sign = |c| match c {
        '\n' | '\r' => '↵',
        '\t' => '⇥',
        _ => '␣',
    };
    text.replace("\r\n", "\n").chars().map(sign).collect()
}

/// Whitespace runs as one space, trimmed: a label as every reader shows it, the key's face and the summary alike.
pub fn line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if !c.is_whitespace() {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    trim(&out).into()
}

pub fn of(text: &str) -> String {
    let mut line = line(text);
    if line.is_empty() {
        line = signs(text);
    }
    match line.grapheme_indices(true).nth(SHOWN) {
        Some((end, _)) => format!("{}{ELLIPSIS}", line[..end].trim_end_matches(is_whitespace)),
        None => line,
    }
}

/// None where it is that short already.
pub fn shorter(text: &str) -> Option<String> {
    let shown = of(text);
    let (first, _) = shown.grapheme_indices(true).nth(1)?;
    let cut = shown[..first].trim_end_matches(is_whitespace);
    Some(format!("{cut}{ELLIPSIS}")).filter(|s| !cut.is_empty() && *s != shown)
}

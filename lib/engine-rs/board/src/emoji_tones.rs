// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! An emoji in another skin tone (ime-core's `EmojiTones`). `valid`: the platform's, whether it draws as one emoji.

use unicode_properties::{EmojiStatus, UnicodeEmoji};

/// 默认 first, then U+1F3FB to U+1F3FF.
pub const TONES: [&str; 6] = ["", "🏻", "🏼", "🏽", "🏾", "🏿"];

const VARIATION_SELECTOR_16: char = '\u{fe0f}';

/// 🧑‍🤝‍🧑: its handshake takes no tone.
const HOLDING_HANDS: &str = "\u{1f9d1}\u{200d}\u{1f91d}\u{200d}\u{1f9d1}";

/// `emoji` in `tone` (of [TONES]), or itself where that is none.
pub fn preferred(emoji: &str, tone: usize, valid: impl Fn(&str) -> bool) -> String {
    let toned = if tone == 0 { None } else { toned(emoji, tone) };
    toned.filter(|t| valid(t)).unwrap_or_else(|| emoji.into())
}

/// A long press's: every tone but the `excluded` one, what the panel shows; None for none.
pub fn others(emoji: &str, excluded: usize, valid: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    let tones = (0..TONES.len()).filter(|t| *t != excluded);
    let made: Vec<String> = tones.filter_map(|t| toned(emoji, t)).filter(|e| valid(e)).collect();
    Some(made).filter(|m| !m.is_empty())
}

// None where one or two of its people do not take a tone: more are too crowded (a family)
fn toned(emoji: &str, tone: usize) -> Option<String> {
    use EmojiStatus::{EmojiModifierBase, EmojiPresentationAndModifierBase};
    let mut people = 0;
    let mut out = String::with_capacity(emoji.len() + 8);
    let mut chars = emoji.chars().enumerate().peekable();
    while let Some((i, c)) = chars.next() {
        out.push(c);
        let status = c.emoji_status();
        if !matches!(status, EmojiModifierBase | EmojiPresentationAndModifierBase) || i == 2 && emoji == HOLDING_HANDS {
            continue;
        }
        people += 1;
        out.push_str(TONES[tone]);
        // a tone makes it an emoji already
        if tone > 0 && status == EmojiModifierBase {
            chars.next_if(|n| n.1 == VARIATION_SELECTOR_16);
        }
    }
    (1..=2).contains(&people).then_some(out)
}

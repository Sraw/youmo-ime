// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 展开候选's page split in two while pinyin or a table is typed and 笔画筛选 draws: its left a line drawn on the
//! candidates filters by 筛选方式 (strokes or tones; a line once it goes StrokeLift's distance, as on the keys) and a tap
//! picks one, its right scrolls the list as the whole page did. A mask names the two the first time the page opens split.

use crate::expanded_layout::FilterBar;
use crate::filter_kind::FilterKind;
use youmo_engine::stroke::FilterAct;

/// Where the left part ends, of the page's width: the list's last column or so and the keys beside it scroll.
pub const DRAW_SHARE: f32 = 0.70;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// A line drawn filters; a tap picks.
    Draw,
    /// Drags scroll; a tap picks.
    Scroll,
}

/// Which part of a page [width] wide [x] is in.
pub fn zone(x: f32, width: f32) -> Zone {
    if x < width * DRAW_SHARE { Zone::Draw } else { Zone::Scroll }
}

/// Whether the page is split: something typed whose bar filters by strokes or tones, 笔画筛选 drawing on the keys (a
/// glide's user drags the page as before), and no screen reader, whose fingers explore.
pub fn split(bar: FilterBar, typing: bool, strokes_drawn: bool, screen_reader: bool) -> bool {
    matches!(bar, FilterBar::Strokes | FilterBar::Tones) && typing && strokes_drawn && !screen_reader
}

/// A line drawn on the left as the bar's key of the same filter names it (`stroke-p`, `tone-4`): [kind] the page's
/// 筛选方式 as shown; None where it is no stroke or tone. Places as x and y in turn, y down.
pub fn drawn(kind: FilterKind, path: &[f32]) -> Option<String> {
    match kind.read(path)? {
        FilterAct::Stroke(c) => char::from_u32(c.into()).map(|c| format!("stroke-{c}")),
        FilterAct::Tone(t) => Some(format!("tone-{t}")),
        _ => None,
    }
}

/// The mask's times, ms: in, held, out; touched within [EARLY_MS] of showing it shows once more next time.
pub const FADE_IN_MS: i64 = 150;
pub const STAY_MS: i64 = 1800;
pub const FADE_OUT_MS: i64 = 300;
pub const EARLY_MS: i64 = 500;
/// Shown this often at most.
const MOST: u32 = 2;

/// The local setting `expanded_zones_hint_seen` as read: how often the mask showed, and whether the last was touched
/// away too soon to be read. Stored as `<shown>` or `<shown>-early`; empty never shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ZonesHint {
    shown: u32,
    early: bool,
}

impl ZonesHint {
    pub fn parse(stored: &str) -> Self {
        let (n, early) = match stored.strip_suffix("-early") {
            Some(n) => (n, true),
            None => (stored, false),
        };
        // a later version's or broken: seen, never shown again unasked
        let shown = if stored.is_empty() { 0 } else { n.parse().unwrap_or(MOST) };
        Self { shown, early }
    }

    pub fn serialize(self) -> String {
        format!("{}{}", self.shown, if self.early { "-early" } else { "" })
    }

    /// Whether the page opening split shows the mask.
    pub fn due(self) -> bool {
        self.shown == 0 || (self.early && self.shown < MOST)
    }

    /// Once shown: [gone_ms] after it showed something touched it away, none where it went by itself.
    pub fn shown(self, gone_ms: Option<i64>) -> Self {
        Self { shown: self.shown + 1, early: gone_ms.is_some_and(|ms| ms < EARLY_MS) }
    }
}

/// 「再显示一次候选页分区提示」: the next split page shows it.
pub const UNSEEN: &str = "";

/// The mask's colours from the theme's, ARGB: the left on the accent, the right on the keys' colour, each 75% opaque,
/// their text black or white, whichever reads; where neither reaches 4.5:1 over what shows through, black on white.
/// Returned left fill, left text, right fill, right text; [under] the page's background.
pub fn hint_colors(accent: u32, key: u32, under: u32) -> [u32; 4] {
    let side = |fill: u32| {
        let shown = over(with_alpha(fill, MASK_ALPHA), under);
        let text = [WHITE, BLACK]
            .into_iter()
            .max_by(|a, b| contrast(*a, shown).total_cmp(&contrast(*b, shown)))
            .unwrap_or(WHITE);
        if contrast(text, shown) >= 4.5 {
            (with_alpha(fill, MASK_ALPHA), text)
        } else {
            (with_alpha(WHITE, MASK_ALPHA), BLACK)
        }
    };
    let (left, left_text) = side(accent);
    let (right, right_text) = side(key);
    [left, left_text, right, right_text]
}

const MASK_ALPHA: u32 = 0xBF;
const WHITE: u32 = 0xFFFF_FFFF;
const BLACK: u32 = 0xFF00_0000;

fn with_alpha(c: u32, a: u32) -> u32 {
    (c & 0x00FF_FFFF) | (a << 24)
}

// [c] drawn over the opaque [under]
fn over(c: u32, under: u32) -> u32 {
    let a = (c >> 24) as f32 / 255.0;
    let mix = |shift: u32| {
        let (x, y) = (((c >> shift) & 0xFF) as f32, ((under >> shift) & 0xFF) as f32);
        ((x * a + y * (1.0 - a)).round() as u32) << shift
    };
    0xFF00_0000 | mix(16) | mix(8) | mix(0)
}

fn luminance(c: u32) -> f64 {
    let channel = |shift: u32| {
        let v = ((c >> shift) & 0xFF) as f64 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
}

fn contrast(a: u32, b: u32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests;

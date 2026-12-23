//! 展开候选's page in two for Swift (the board crate's `expanded_zones`): a line drawn on its left filters, its right
//! scrolls; the mask that names them the first time, its showings kept as `expanded_zones_hint_seen`.

use crate::panics::calm;
use youmo_board::expanded_layout::FilterBar;
use youmo_board::expanded_zones::{self as zones, Zone, ZonesHint};
use youmo_board::filter_kind::FilterKind;
use youmo_board::stroke_lift::StrokeLift;

/// The left part's share of the page's width; the mask's fade in, stay and fade out.
#[derive(uniffi::Record)]
pub struct ExpandedZones {
    pub share: f32,
    pub fade_in_ms: i64,
    pub stay_ms: i64,
    pub fade_out_ms: i64,
}

#[uniffi::export]
pub fn expanded_zones() -> ExpandedZones {
    ExpandedZones {
        share: zones::DRAW_SHARE,
        fade_in_ms: zones::FADE_IN_MS,
        stay_ms: zones::STAY_MS,
        fade_out_ms: zones::FADE_OUT_MS,
    }
}

/// Whether the page is split: [bars] as `filter_bar` gives it, something [typing], 笔画筛选 drawing on the keys, no
/// screen reader.
#[uniffi::export]
pub fn expanded_split(bars: i32, typing: bool, strokes_drawn: bool, screen_reader: bool) -> bool {
    calm(|| false, || zones::split(FilterBar::of_code(bars), typing, strokes_drawn, screen_reader))
}

/// Whether [x] of a page [width] wide is in the part a line is drawn on.
#[uniffi::export]
pub fn expanded_draws(x: f32, width: f32) -> bool {
    calm(|| false, || zones::zone(x, width) == Zone::Draw)
}

/// How far a finger goes on the left before it draws, in points: 笔画筛选灵敏度 [lift] (its name) of a row [row] high.
#[uniffi::export]
pub fn expanded_line(lift: String, row: f32) -> f32 {
    calm(|| f32::MAX, || StrokeLift::of(&lift).px(row, 1.0))
}

/// A line drawn as the bar's key of its filter names it (`stroke-p`, `tone-4`); none where it is neither. [path]: x and
/// y in turn, y down.
#[uniffi::export]
pub fn expanded_drawn(tones: bool, path: Vec<f32>) -> Option<String> {
    calm(|| None, || zones::drawn(if tones { FilterKind::Tones } else { FilterKind::Strokes }, &path))
}

/// Whether the mask shows as the page opens split, by `expanded_zones_hint_seen` as stored.
#[uniffi::export]
pub fn zones_hint_due(stored: String) -> bool {
    calm(|| false, || ZonesHint::parse(&stored).due())
}

/// The setting once the mask showed: touched away [gone_ms] after it came, none where it went by itself.
#[uniffi::export]
pub fn zones_hint_shown(stored: String, gone_ms: Option<i64>) -> String {
    calm(|| stored.clone(), || ZonesHint::parse(&stored).shown(gone_ms).serialize())
}

/// Left fill, left text, right fill, right text, ARGB, from the theme's [accent], [key] and the page's [under].
#[uniffi::export]
pub fn zones_hint_colors(accent: u32, key: u32, under: u32) -> Vec<u32> {
    calm(Vec::new, || zones::hint_colors(accent, key, under).to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_split_and_its_mask_through_the_door() {
        assert!(expanded_split(2, true, true, false));
        assert!(!expanded_split(0, true, true, false));
        assert!(expanded_draws(10.0, 100.0) && !expanded_draws(80.0, 100.0));
        assert_eq!(expanded_line("Medium".into(), 50.0), 24.0);
        assert_eq!(expanded_drawn(true, vec![0.0, 0.0, 30.0, 30.0, 60.0, 60.0]).as_deref(), Some("tone-4"));
        assert_eq!(zones_hint_shown(String::new(), Some(100)), "1-early");
        assert!(zones_hint_due("1-early".into()) && !zones_hint_due("1".into()));
        assert_eq!(zones_hint_colors(0xFF1A73E8, 0xFFFFFFFF, 0xFFF1F3F4).len(), 4);
    }
}

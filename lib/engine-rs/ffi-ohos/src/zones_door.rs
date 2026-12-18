//! 展开候选's page in two for ArkTS (the board crate's `expanded_zones`): a line drawn on its left filters, its right
//! scrolls; the mask that names them the first time, its showings kept as `expanded_zones_hint_seen`.
use youmo_board::expanded_layout::FilterBar;
use youmo_board::expanded_zones::{self as zones, Zone, ZonesHint};
use youmo_board::filter_kind::FilterKind;
use youmo_board::stroke_lift::StrokeLift;

/// The left part's share of the page's width; the mask's fade in, stay and fade out in ms.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
pub struct ExpandedZones {
    pub share: f64,
    pub fade_in_ms: i64,
    pub stay_ms: i64,
    pub fade_out_ms: i64,
}

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn expanded_zones() -> ExpandedZones {
    ExpandedZones {
        share: zones::DRAW_SHARE.into(),
        fade_in_ms: zones::FADE_IN_MS,
        stay_ms: zones::STAY_MS,
        fade_out_ms: zones::FADE_OUT_MS,
    }
}

/// Whether the page is split: [bars] as `filterBar` gives it, something [typing], 笔画筛选 drawing on the keys, no
/// screen reader.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn expanded_split(bars: i32, typing: bool, strokes_drawn: bool, screen_reader: bool) -> bool {
    zones::split(FilterBar::of_code(bars), typing, strokes_drawn, screen_reader)
}

/// Whether [x] of a page [width] wide is in the part a line is drawn on.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn expanded_draws(x: f64, width: f64) -> bool {
    zones::zone(x as f32, width as f32) == Zone::Draw
}

/// How far a finger goes on the left before it draws, in px: 笔画筛选灵敏度 [lift] (its name) of a row [row] px high,
/// [density] px a vp.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn expanded_line(lift: String, row: f64, density: f64) -> f64 {
    StrokeLift::of(&lift).px(row as f32, density as f32).into()
}

/// A line drawn as the bar's key of its filter names it (`stroke-p`, `tone-4`); none where it is neither. [path]: x and
/// y in turn, y down.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn expanded_drawn(tones: bool, path: Vec<f64>) -> Option<String> {
    let path: Vec<f32> = path.into_iter().map(|v| v as f32).collect();
    zones::drawn(if tones { FilterKind::Tones } else { FilterKind::Strokes }, &path)
}

/// Whether the mask shows as the page opens split, by `expanded_zones_hint_seen` as stored.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn zones_hint_due(stored: String) -> bool {
    ZonesHint::parse(&stored).due()
}

/// The setting once the mask showed: touched away [gone_ms] after it came, none where it went by itself.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn zones_hint_shown(stored: String, gone_ms: Option<i64>) -> String {
    ZonesHint::parse(&stored).shown(gone_ms).serialize()
}

/// Left fill, left text, right fill, right text, ARGB, from the theme's [accent], [key] and the page's [under].
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn zones_hint_colors(accent: u32, key: u32, under: u32) -> Vec<u32> {
    zones::hint_colors(accent, key, under).to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_split_and_its_mask_through_the_door() {
        assert!(expanded_split(1, true, true, false) && !expanded_split(1, false, true, false));
        assert!(expanded_draws(10.0, 100.0) && !expanded_draws(80.0, 100.0));
        assert_eq!(expanded_line("Medium".into(), 100.0, 2.0), 48.0);
        assert_eq!(expanded_drawn(false, vec![100.0, 0.0, 80.0, 30.0, 60.0, 60.0]).as_deref(), Some("stroke-p"));
        assert_eq!(zones_hint_shown("1-early".into(), None), "2");
        assert!(zones_hint_due(String::new()));
        assert_eq!(expanded_zones().stay_ms, 1800);
    }
}

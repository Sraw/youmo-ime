// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 键盘高度, 两侧边距 and 底部边距 (ime-core's `KeyboardSizes`, `KeyboardHeightLevels`, `KeyboardHeightCap`, `ImeRoom` and
//! `LevelPick`): at 跟随主题 the theme's where it gives one, else the setting's numbers; [keys_height] comes after.

use youmo_scene::engine::env::Env;
use youmo_scene::engine::expand;
use youmo_scene::kt::{OMap, first_min_by, round_int};
use youmo_scene::layout::model::{Fragment, Layout};
use youmo_scene::theme::model::KeyboardSizes as ThemeSizes;
use youmo_scene::theme::values::Twin;

/// % for the height, dp for a padding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    pub follow: bool,
    pub portrait: i32,
    pub landscape: i32,
}

impl Setting {
    /// The theme's where it is followed and gives one.
    fn themed(&self, theme: Option<Twin>) -> Option<Twin> {
        theme.filter(|_| self.follow)
    }

    fn of(&self, landscape: bool) -> i32 {
        if landscape { self.landscape } else { self.portrait }
    }

    fn dp(&self, theme: Option<Twin>, landscape: bool) -> f64 {
        self.themed(theme).map_or(self.of(landscape).into(), |t| t.of(landscape))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyboardSizes {
    pub height: Setting,
    pub side_padding: Setting,
    pub bottom_padding: Setting,
    /// 贴底 and 自己调: no room for the navigation bar, `bottom_padding` from the screen's edge.
    pub bottom_flush: bool,
    /// 自己调 with one slider moved: what the way up of the other, upright and turned, keeps over the system's bar as before,
    /// its number in `bottom_padding` being only where the keys were by the bar known then.
    pub bottom_over: [Option<i32>; 2],
    pub theme: ThemeSizes,
}

/// Px under the keys: `under` in the system bar's own room, `over` above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bottom {
    pub under: i32,
    pub over: i32,
}

pub const MAX_FROM_EDGE_DP: i32 = 100;

/// 无, 少, 多 of 底部边距, upright and turned: over the system's bar.
pub const BOTTOM_STEPS: [[i32; 2]; 3] = [[0, 0], [8, 4], [20, 12]];

/// A way up's slider of 自己调 where the keys stay over the system's row: where it starts, the keys' distance from the
/// screen's edge now; and what is stored while it is not moved, the number and what it keeps over the row (none: counted
/// from the edge already).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnEdge {
    pub from: i32,
    pub kept: i32,
    pub over: Option<i32>,
}

/// 底部边距 as the settings list shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BottomChoice {
    Theme,
    Flush,
    /// 自己调: the distance from the screen's edge.
    Own,
    /// Of [BOTTOM_STEPS], the nearest.
    Step(usize),
}

pub fn bottom_choice(setting: &Setting, flush: bool, over: [Option<i32>; 2]) -> BottomChoice {
    let held = [setting.portrait, setting.landscape];
    match (setting.follow, flush) {
        (true, _) => BottomChoice::Theme,
        (_, true) if held == [0, 0] && over == [None; 2] => BottomChoice::Flush,
        (_, true) => BottomChoice::Own,
        _ => BottomChoice::Step(nearest(held, &BOTTOM_STEPS)),
    }
}

/// A layout of more rows has them shorter, as upright.
pub const LANDSCAPE_ROWS: i32 = 4;

impl KeyboardSizes {
    /// Upright, a percent of `screen`; turned, [LANDSCAPE_ROWS] rows of the level's row dp (no screen share, so keys match
    /// across heights and Android 14/15's bars).
    pub fn height_px(&self, screen: i32, landscape: bool, density: f32, large: bool) -> i32 {
        if !landscape {
            return self.percent_height_px(screen, screen, false);
        }
        let level = self.height.dp(self.theme.height, true);
        (f64::from(LANDSCAPE_ROWS) * landscape_row_dp(level, large) * f64::from(density)) as i32
    }

    /// As 0.6.0 had it, turned of the short side: a floating keyboard keeps its 0.6.0 size and takes nothing of the app's.
    pub fn percent_height_px(&self, screen: i32, width: i32, landscape: bool) -> i32 {
        let base = if landscape { screen.min(width) } else { screen };
        match self.height.themed(self.theme.height) {
            Some(t) => (f64::from(base) * t.of(landscape) / 100.0) as i32,
            None => base * self.height.of(landscape) / 100,
        }
    }

    pub fn side_padding_dp(&self, landscape: bool) -> f64 {
        self.side_padding.dp(self.theme.side_padding, landscape)
    }

    pub fn bottom_padding_dp(&self, landscape: bool) -> f64 {
        match self.bottom_padding.themed(self.theme.bottom_padding) {
            Some(t) => t.of(landscape),
            None => {
                let own = self.own_over(landscape).unwrap_or(self.bottom_padding.of(landscape));
                own.clamp(0, MAX_FROM_EDGE_DP).into()
            }
        }
    }

    fn own_over(&self, landscape: bool) -> Option<i32> {
        self.bottom_over[usize::from(landscape)].filter(|_| self.bottom_flush)
    }

    /// A theme's bottom padding followed is over the navigation bar's room, not instead of it; so is a way up whose slider
    /// was not moved.
    pub fn flush(&self, landscape: bool) -> bool {
        self.bottom_flush
            && self.bottom_padding.themed(self.theme.bottom_padding).is_none()
            && self.own_over(landscape).is_none()
    }

    /// For `bottom_over` as 自己调 is kept with this way's slider not moved; none where the keys are placed from the edge.
    pub fn kept_over_dp(&self, landscape: bool) -> Option<i32> {
        (!self.flush(landscape)).then(|| round_int(self.bottom_padding_dp(landscape)))
    }

    /// What the keys keep under them, over a `bar` of the system's. Flush, the padding is counted from the screen's edge
    /// and may be under the bar.
    pub fn bottom_px(&self, landscape: bool, bar: i32, density: f32) -> Bottom {
        let padding = (self.bottom_padding_dp(landscape) as f32 * density) as i32;
        if !self.flush(landscape) {
            return Bottom { under: bar, over: padding };
        }
        let under = padding.min(bar);
        Bottom { under, over: padding - under }
    }

    /// The same where the keys cannot go under the system's `row`, dp: what is kept over it.
    pub fn over_row_dp(&self, landscape: bool, row: f64) -> f64 {
        let padding = self.bottom_padding_dp(landscape);
        if self.flush(landscape) { (padding - row).max(0.0) } else { padding }
    }

    /// Where 自己调 starts, so that nothing moves till it is dragged: the keys' distance from the screen's edge now, over
    /// a `bar` in dp.
    pub fn from_edge_dp(&self, landscape: bool, bar: f64) -> i32 {
        let padding = self.bottom_padding_dp(landscape);
        round_int(if self.flush(landscape) { padding } else { bar + padding }).clamp(0, MAX_FROM_EDGE_DP)
    }

    /// [OwnEdge] over the system's `row`, dp.
    pub fn own_edge(&self, landscape: bool, row: f64) -> OwnEdge {
        let from = round_int(row + self.over_row_dp(landscape, row)).clamp(0, MAX_FROM_EDGE_DP);
        let kept = if self.flush(landscape) { round_int(self.bottom_padding_dp(landscape)) } else { from };
        OwnEdge { from, kept, over: self.kept_over_dp(landscape) }
    }

    /// By the height followed, the theme's percentages rounded as a setting's; one answer for both orientations.
    pub fn compact(&self) -> bool {
        match self.height.themed(self.theme.height) {
            Some(t) => is_compact(round_int(t.portrait), round_int(t.landscape)),
            None => is_compact(self.height.portrait, self.height.landscape),
        }
    }
}

/// 键盘高度's, 紧凑, 矮, 标准, 高, 很高, in the settings list's order. Upright: the keys' share of the screen's height.
/// Turned: the value names a row's dp in [landscape_row_dp]'s table, so keys are as tall on any sideways screen; stored
/// values stayed (`49` is 标准) so 0.6.0 reads them as its percentages. 紧凑 draws smaller text and no corner marks under the
/// letter.
pub const LEVELS: [[i32; 2]; 5] = [[20, 34], [26, 42], [30, 49], [34, 55], [38, 60]];

pub const COMPACT: usize = 0;

pub use youmo_scene::rules::screen_shape::LARGE_SHORT_SIDE_DP;

// 横屏's row at each level, dp: 标准 48 on a phone (as 搜狗, 讯飞), 56 on a large screen (as Gboard)
const PHONE_ROW_DP: [f64; 5] = [34.0, 41.0, 48.0, 54.0, 59.0];
const LARGE_ROW_DP: [f64; 5] = [48.0, 52.0, 56.0, 60.0, 64.0];

// past the table's ends (a theme's height, an old value): a row this much a level lower, higher, down to the floor
const BELOW_DP_PER_LEVEL: f64 = 0.5;
const ABOVE_DP_PER_LEVEL: f64 = 0.8;
const LOWEST_ROW_DP: f64 = 28.0;

/// Interpolated between levels, extended past the ends by the per-level dp ([LOWEST_ROW_DP] at least).
pub fn landscape_row_dp(level: f64, large: bool) -> f64 {
    let rows = if large { LARGE_ROW_DP } else { PHONE_ROW_DP };
    let at = LEVELS.map(|l| f64::from(l[1]));
    if level <= at[0] {
        return LOWEST_ROW_DP.max(rows[0] - (at[0] - level) * BELOW_DP_PER_LEVEL);
    }
    if level >= at[4] {
        return rows[4] + (level - at[4]) * ABOVE_DP_PER_LEVEL;
    }
    let i = at.iter().rposition(|a| *a <= level).expect("a level that is a number");
    rows[i] + (rows[i + 1] - rows[i]) * (level - at[i]) / (at[i + 1] - at[i])
}

/// As the settings list shows it.
pub fn nearest_level(portrait: i32, landscape: i32) -> usize {
    nearest([portrait, landscape], &LEVELS)
}

/// One answer for both orientations, as the setting is one.
pub fn is_compact(portrait: i32, landscape: i32) -> bool {
    nearest_level(portrait, landscape) == COMPACT
}

/// Levels are stored nowhere: the nearest to what the preferences hold, the same answer for settings and keyboard. Distances
/// scaled by how far apart the levels set each preference; a tie goes to the earlier (an old 23% / 38% is 紧凑).
pub fn nearest<const N: usize>(held: [i32; N], levels: &[[i32; N]]) -> usize {
    let span = |k: usize| {
        let of = || levels.iter().map(|l| l[k]);
        of().max().unwrap_or(0) - of().min().unwrap_or(0)
    };
    let off = |i: &usize| -> f64 {
        (0..N).map(|k| f64::from((held[k] - levels[*i][k]).abs()) / f64::from(span(k).max(1))).sum()
    };
    first_min_by(0..levels.len(), off).expect("levels")
}

pub const MIN_APP_DP: i32 = 120;
pub const MIN_ROW_DP: i32 = 36;

/// A layout not read yet counts so.
pub const DEFAULT_ROWS: f64 = 4.0;

/// `bars`: everything docked above the keys, fixed per input method (a floating code row not counted); `handle`: a docked
/// drag handle; `rows` as [row_units] counts them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub available: i32,
    pub bars: i32,
    pub bottom_padding: i32,
    pub handle: i32,
    pub rows: f64,
    pub density: f32,
}

/// The keys give way so the app keeps [MIN_APP_DP] over the keyboard, but never below [MIN_ROW_DP] a row; a level's own lower
/// keys are not raised.
pub fn keys_height(requested: i32, room: &Room) -> i32 {
    let app = round_int((MIN_APP_DP as f32 * room.density).into());
    let left = room.available - room.bars - room.handle - room.bottom_padding - app;
    let least = round_int(room.rows * f64::from(MIN_ROW_DP) * f64::from(room.density));
    requested.min(left.max(least)).max(0)
}

/// Rows in units of the tallest: by the shortest, a thin custom row would count the others many times and push the floor past
/// the room.
pub fn row_units(heights: &[f64]) -> f64 {
    let heights = || heights.iter().copied().filter(|h| *h > 0.0);
    heights().reduce(f64::max).map_or(DEFAULT_ROWS, |tallest| heights().sum::<f64>() / tallest)
}

/// As the keyboard and settings expand it (注音's five); four where it does not expand.
pub fn layout_row_units(layout: &Layout, fragments: &OMap<String, Fragment>, env: &Env) -> f64 {
    let rows = expand::rows(layout, fragments, env, None).or_null();
    rows.map_or(DEFAULT_ROWS, |rows| row_units(&rows.iter().map(|r| r.height).collect::<Vec<_>>()))
}

/// Room the docked keyboard and app share: the IME window less the nav bar room the input view keeps. One sum for the first
/// frame, the settings preview and tests. `display_height` the whole display (below API 35 the screen height already left a
/// bar out); `status_bar` 0 where it is not shown; the input method's bar `ime_nav` (48 dp with gestures, not apps' 24 dp)
/// unless `flush`.
pub fn ime_room(display_height: i32, status_bar: i32, ime_nav: i32, flush: bool) -> i32 {
    display_height - status_bar - if flush { 0 } else { ime_nav }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLLOWING: Setting = Setting { follow: true, portrait: 30, landscape: 49 };

    fn sizes(height: Setting) -> KeyboardSizes {
        let none = Setting { follow: false, portrait: 0, landscape: 0 };
        KeyboardSizes {
            height,
            side_padding: none,
            bottom_padding: none,
            bottom_flush: false,
            bottom_over: [None; 2],
            theme: ThemeSizes::default(),
        }
    }

    // @Uat("LS-51")
    #[test]
    fn turned_a_level_is_a_row_of_the_table() {
        let rows = |large| LEVELS.map(|l| landscape_row_dp(l[1].into(), large));
        assert_eq!([34.0, 41.0, 48.0, 54.0, 59.0], rows(false));
        assert_eq!([48.0, 52.0, 56.0, 60.0, 64.0], rows(true));
        // between two levels, straight between their rows; past the ends, to the floor
        assert_eq!([44.0, 51.0, 28.0], [45.0, 52.0, 10.0].map(|l| landscape_row_dp(l, false)));
    }

    // @Uat("LS-51", "ST-10")
    #[test]
    fn turned_the_row_is_the_same_on_every_screen_of_a_kind() {
        let standard = sizes(FOLLOWING);
        for screen in [360, 393, 448] {
            assert_eq!(192, standard.height_px(screen, true, 1.0, false), "{screen}");
        }
        for screen in [673, 841, 800, 1280] {
            assert_eq!(224, standard.height_px(screen, true, 1.0, true), "{screen}");
        }
        assert_eq!(528, standard.height_px(1080, true, 2.75, false));
        // upright, a percent of the screen's height
        assert_eq!(851 * 30 / 100, standard.height_px(851, false, 1.0, true));
    }

    fn bottom(portrait: i32, landscape: i32, flush: bool) -> KeyboardSizes {
        let bottom_padding = Setting { follow: false, portrait, landscape };
        KeyboardSizes { bottom_padding, bottom_flush: flush, ..sizes(FOLLOWING) }
    }

    // @Uat("ST-39", "ST-402")
    #[test]
    fn from_the_edge_the_distance_is_the_same_whatever_the_bar() {
        let own = bottom(56, 30, true);
        for bar in [0, 24, 48, 56, 90] {
            let at = own.bottom_px(false, bar, 1.0);
            assert_eq!(56, at.under + at.over, "{bar}");
            assert_eq!(bar.min(56), at.under, "{bar}");
        }
        assert_eq!(Bottom { under: 82, over: 0 }, own.bottom_px(true, 132, 2.75));
        // 贴底 is flush over any bar; an old step stays over it
        assert_eq!(Bottom { under: 0, over: 0 }, bottom(0, 0, true).bottom_px(false, 48, 1.0));
        assert_eq!(Bottom { under: 48, over: 20 }, bottom(20, 12, false).bottom_px(false, 48, 1.0));
    }

    // @Uat("ST-402")
    #[test]
    fn where_the_systems_row_is_not_to_be_had_the_keys_stay_over_it() {
        assert_eq!(35.0, bottom(80, 60, true).over_row_dp(false, 45.0));
        assert_eq!(0.0, bottom(20, 0, true).over_row_dp(false, 45.0));
        assert_eq!(20.0, bottom(20, 12, false).over_row_dp(false, 45.0));
    }

    // @Uat("ST-402")
    #[test]
    fn over_a_row_not_to_be_had_a_slider_not_moved_keeps_what_is_stored() {
        let edge = |s: KeyboardSizes, row| s.own_edge(false, row);
        assert_eq!(OwnEdge { from: 95, kept: 95, over: Some(20) }, edge(bottom(20, 12, false), 75.0));
        assert_eq!(OwnEdge { from: 80, kept: 80, over: None }, edge(bottom(80, 60, true), 75.0));
        // under the row the keys cannot go: shown over it, the number kept
        assert_eq!(OwnEdge { from: 75, kept: 20, over: None }, edge(bottom(20, 0, true), 75.0));
    }

    // @Uat("ST-402")
    #[test]
    fn the_slider_starts_where_the_keys_are() {
        assert_eq!(48, bottom(0, 0, false).from_edge_dp(false, 48.0));
        assert_eq!(36, bottom(20, 12, false).from_edge_dp(true, 24.0));
        assert_eq!(0, bottom(0, 0, true).from_edge_dp(false, 48.0));
        assert_eq!(56, bottom(56, 30, true).from_edge_dp(false, 48.0));
        assert_eq!(100, bottom(80, 80, false).from_edge_dp(false, 48.0));
        let mut themed = bottom(0, 0, true);
        themed.bottom_padding.follow = true;
        themed.theme.bottom_padding = Some(Twin { portrait: 10.0, landscape: 6.0 });
        assert_eq!(58, themed.from_edge_dp(false, 48.0));
        assert_eq!(Bottom { under: 48, over: 10 }, themed.bottom_px(false, 48, 1.0));
    }

    // @Uat("ST-402")
    #[test]
    fn the_way_up_whose_slider_was_not_moved_keeps_its_place() {
        let mut themed = bottom(0, 0, false);
        themed.bottom_padding.follow = true;
        themed.theme.bottom_padding = Some(Twin { portrait: 10.0, landscape: 6.0 });
        for before in [bottom(0, 0, false), bottom(20, 12, false), themed] {
            // the bar turned was guessed at 48; upright dragged to 70
            let guess = before.from_edge_dp(true, 48.0);
            let own = KeyboardSizes { bottom_over: [None, before.kept_over_dp(true)], ..bottom(70, guess, true) };
            for bar in [0, 24, 48] {
                assert_eq!(before.bottom_px(true, bar, 1.0), own.bottom_px(true, bar, 1.0), "{bar}");
                assert_eq!(before.over_row_dp(true, bar.into()), own.over_row_dp(true, bar.into()), "{bar}");
                assert_eq!(before.from_edge_dp(true, bar.into()), own.from_edge_dp(true, bar.into()), "{bar}");
                let upright = own.bottom_px(false, bar, 1.0);
                assert_eq!(70, upright.under + upright.over, "{bar}");
            }
            assert_eq!(before.kept_over_dp(true), own.kept_over_dp(true), "again");
        }
        assert_eq!([None; 2], [false, true].map(|l| bottom(0, 30, true).kept_over_dp(l)), "already from the edge");
        let zeros = Setting { follow: false, portrait: 0, landscape: 0 };
        assert_eq!(BottomChoice::Own, bottom_choice(&zeros, true, [None, Some(0)]));
        // no flag, as an older version's list leaves it
        let old = KeyboardSizes { bottom_over: [Some(3); 2], ..bottom(8, 4, false) };
        assert_eq!(Bottom { under: 48, over: 8 }, old.bottom_px(false, 48, 1.0));
    }

    // @Uat("ST-402")
    #[test]
    fn a_number_out_of_range_is_the_nearest_in_it_but_a_themes_own() {
        for flush in [true, false] {
            let far = bottom(5000, -40, flush);
            assert_eq!((100.0, 0.0), (far.over_row_dp(false, 0.0), far.over_row_dp(true, 0.0)));
            assert_eq!(Bottom { under: 0, over: 100 }, far.bottom_px(false, 0, 1.0));
            assert_eq!(Bottom { under: 0, over: 0 }, far.bottom_px(true, 0, 1.0));
        }
        let mut themed = bottom(0, 0, false);
        themed.bottom_padding.follow = true;
        themed.theme.bottom_padding = Some(Twin { portrait: 120.0, landscape: 6.0 });
        assert_eq!(Bottom { under: 0, over: 120 }, themed.bottom_px(false, 0, 1.0));
    }

    // @Uat("ST-402")
    #[test]
    fn what_is_stored_reads_as_what_was_picked() {
        let read = |follow, portrait, landscape, flush| {
            bottom_choice(&Setting { follow, portrait, landscape }, flush, [None; 2])
        };
        assert_eq!(BottomChoice::Theme, read(true, 56, 30, true));
        assert_eq!(BottomChoice::Flush, read(false, 0, 0, true));
        assert_eq!(BottomChoice::Own, read(false, 56, 0, true));
        assert_eq!(
            [0, 1, 2, 2].map(BottomChoice::Step),
            [(0, 0), (8, 4), (20, 12), (60, 40)].map(|(p, l)| read(false, p, l, false))
        );
    }
}

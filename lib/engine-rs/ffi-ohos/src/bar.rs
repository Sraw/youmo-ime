//! The bar for ArkTS: the theme's look, which candidates show and where, the expanded page's cells, which face the bar has,
//! the keyboard's height and where a notice goes, all youmo-board's and youmo-scene's. Plain Rust, so the host's tests and
//! the replay run it; [bar_door](crate::bar_door) opens it.

use youmo_board::bar_layout::{Bar, List, WordWidths};
use youmo_board::code_row;
use youmo_board::keyboard_sizes::{self as sizes, KeyboardSizes, Setting};
use youmo_board::notice_place::{Chip, Docked};
use youmo_engine::reading::ReadingStyle;
use youmo_scene::engine::bar_look::{BarLook, CandidateLook};
use youmo_scene::engine::bar_sample;
use youmo_scene::theme::model::KeyboardSizes as ThemeSizes;
use youmo_scene::theme::values::Twin;
use youmo_scene::wire::{self, ThemeText};

/// Android's defaults: no setting here changes them.
const TEXT_SP: i32 = youmo_board::bar_layout::DEFAULT_TEXT_SP;
const STANDARD: [i32; 2] = sizes::LEVELS[2];
/// As many as the engine tells of a list: its labels.
pub const WORDS: usize = 16;

/// Colours 0xAARRGGBB; `radius` and `inset` in dp, top left, top right, bottom right, bottom left and top, right, bottom,
/// left; a radius of half the height is [HALF]'s.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct BarWordLook {
    pub fill: Option<u32>,
    pub pressed: u32,
    pub color: u32,
    pub label_color: u32,
    pub comment_color: u32,
    pub font: Option<String>,
    pub weight: i32,
    pub radius: Vec<f64>,
    pub inset: Vec<f64>,
}

pub const HALF: f64 = 1000.0;

/// `labels`: a number or a dot before each, "" for none. `panel`: the expanded page's ground, none where the keyboard's
/// shows. `keys_percent`: the keys' height of the screen's, upright and turned, where the theme says. `padding`: left, right.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SceneBarLook {
    pub first: BarWordLook,
    pub plain: BarWordLook,
    pub labels: Vec<String>,
    pub padding: Option<Vec<f64>>,
    pub gap_dp: f64,
    pub height_percent: f64,
    pub divider: Option<u32>,
    pub panel: Option<u32>,
    pub preedit: u32,
    pub icon: u32,
    pub keys_percent: Option<Vec<f64>>,
}

pub fn look(theme: &ThemeText, scenes: Vec<String>) -> Option<SceneBarLook> {
    let b = wire::theme_bar(theme, &scenes.into_iter().collect())?;
    let height = wire::theme_of(theme)?.keyboard_sizes().height;
    Some(SceneBarLook {
        first: word_look(&b, &b.first),
        plain: word_look(&b, &b.plain),
        labels: (0..WORDS).map(|i| bar_sample::label(b.label_style, i)).collect(),
        padding: b.padding.map(|p| vec![p.left, p.right]),
        gap_dp: b.gap_dp,
        height_percent: b.height_percent,
        divider: b.divider.map(|c| c.0 as u32),
        panel: b.panel.map(|c| c.0 as u32),
        preedit: b.preedit.color.0 as u32,
        icon: b.toolbar.icon.0 as u32,
        keys_percent: height.map(|t| vec![t.portrait, t.landscape]),
    })
}

fn word_look(b: &BarLook, c: &CandidateLook) -> BarWordLook {
    let (radius, inset) = (c.radius.as_ref().unwrap_or(&b.radius), c.inset.as_ref().unwrap_or(&b.inset));
    BarWordLook {
        fill: c.fill.map(|c| c.0 as u32),
        pressed: c.pressed.0 as u32,
        color: c.color.0 as u32,
        label_color: c.label_color.0 as u32,
        comment_color: c.comment_color.0 as u32,
        font: c.font.clone(),
        weight: c.weight.unwrap_or(400),
        radius: if radius.half { vec![HALF; 4] } else { radius.corners.to_vec() },
        inset: vec![inset.top, inset.right, inset.bottom, inset.left],
    }
}

/// A picker's categories, their ground and text, then those of the one shown: down the symbol panel's side, or the emoji's
/// in the bar.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct ScenePickerLook {
    pub fill: Option<u32>,
    pub side: Option<u32>,
    pub text: u32,
    pub shown_side: Option<u32>,
    pub shown_text: u32,
}

pub fn picker_look(theme: &ThemeText, side: bool, scenes: Vec<String>) -> Option<ScenePickerLook> {
    let p = wire::theme_picker(theme, side, &scenes.into_iter().collect())?;
    Some(ScenePickerLook {
        fill: p.fill.map(|c| c.0 as u32),
        side: p.categories.fill.map(|c| c.0 as u32),
        text: p.categories.color.0 as u32,
        shown_side: p.selected.fill.map(|c| c.0 as u32),
        shown_text: p.selected.color.0 as u32,
    })
}

/// The bar a [look] makes, `width` in px; `predicting`: with 联想's ×; `handwriting`: with its button.
pub fn bar(width: i32, density: f64, look: &SceneBarLook, predicting: bool, handwriting: bool) -> Bar {
    Bar {
        width,
        density: density as f32,
        text_sp: TEXT_SP,
        reading: ReadingStyle::Off,
        height_percent: look.height_percent,
        padding: look.padding.as_ref().map(|p| (p[0], p[1])),
        gap_dp: look.gap_dp,
        predicting,
        handwriting,
        pet: (0, 0),
    }
}

/// Px from the bar's left; the text's from the cell's. `cut`: shown up to there with "…", -1 whole. `scale`: below 1 where
/// the text is wider than its room.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct BarCell {
    pub left: i32,
    pub width: i32,
    pub text_left: i32,
    pub text_width: i32,
    pub cut: i32,
    pub scale: f64,
}

/// Px; ⌄ is `button` wide at the bar's right end whether shown or not, × as wide left of it. `more`: behind ⌄.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct BarRow {
    pub height: i32,
    pub words: i32,
    pub button: i32,
    pub cells: Vec<BarCell>,
    pub more: bool,
}

/// The list as ArkTS tells it: [total] -1 where more than [words] wait uncounted, [lead] -1 for none.
pub fn list<'a>(bar: &Bar, words: &'a [&'a [u16]], total: i32, lead: i32, english: bool) -> List<'a> {
    let room = bar.room().words;
    List {
        words,
        total: usize::try_from(total).unwrap_or(usize::MAX),
        lead: usize::try_from(lead).ok(),
        slots_of: english.then_some(room.1 - room.0),
    }
}

pub fn row(bar: &Bar, list: &List, widths: &impl WordWidths) -> BarRow {
    let (room, row) = (bar.room(), bar.row(list, widths));
    let cells = row.cells.iter().enumerate().map(|(i, c)| {
        let text_width = c.text.1 - c.text.0;
        BarCell {
            left: room.words.0 + c.cell.0,
            width: c.cell.1 - c.cell.0,
            text_left: c.text.0,
            text_width,
            cut: c.cut.map_or(-1, |c| c as i32),
            scale: f64::from((text_width as f32 / widths.line(i, c.cut).ceil().max(1.0)).min(1.0)),
        }
    });
    BarRow {
        height: room.height,
        words: room.words.1,
        button: room.expand.1 - room.expand.0,
        cells: cells.collect(),
        more: row.more,
    }
}

/// Percent of the screen's height a fixed panel may take from its avoid line down: past it the system refuses the panel's
/// size, and that of the other orientation with it.
const MOST: i32 = 70;

/// Px: the keys' height on a [screen] wide and high, the system's row [below] them, the bar's, and the room over the keyboard
/// for the code and a notice.
pub fn keyboard(screen: (i32, i32), below: i32, density: f64, look: Option<&SceneBarLook>) -> (i32, i32, i32) {
    let (wide, high) = screen;
    let (turned, density) = (wide > high, density as f32);
    let themed = look.and_then(|l| l.keys_percent.as_ref()).map(|p| Twin { portrait: p[0], landscape: p[1] });
    let none = Setting { follow: true, portrait: 0, landscape: 0 };
    let set = KeyboardSizes {
        height: Setting { follow: true, portrait: STANDARD[0], landscape: STANDARD[1] },
        side_padding: none,
        bottom_padding: none,
        bottom_flush: false,
        theme: ThemeSizes { height: themed, side_padding: None, bottom_padding: None },
    };
    let large = wide.min(high) as f32 >= sizes::LARGE_SHORT_SIDE_DP as f32 * density;
    let dp = |dp: f32| (dp * density) as i32;
    let bar =
        dp(youmo_board::bar_layout::height_dp(TEXT_SP, ReadingStyle::Off, look.map_or(100.0, |l| l.height_percent))
            as f32);
    let room = sizes::Room {
        available: sizes::ime_room(high, 0, below, false),
        bars: bar,
        bottom_padding: 0,
        handle: 0,
        rows: sizes::DEFAULT_ROWS,
        density,
    };
    let above = dp((code_row::FLOAT_DP + 2 * NOTICE_GAP_DP + NOTICE_DP) as f32);
    // even below Android's least row
    let keys =
        sizes::keys_height(set.height_px(high, turned, density, large), &room).min(high * MOST / 100 - bar - below);
    (keys.max(0), bar, above.min(high - keys.max(0) - bar - below).max(0))
}

/// A notice's height as it is drawn, and its room from what is under or over it (`UndoChip`).
pub const NOTICE_DP: i32 = 40;
pub const NOTICE_GAP_DP: i32 = 8;

/// A notice's top in the window, the keyboard from [above] down: over the app where there are [candidates], which it would
/// hide, and above the [code]'s strip.
pub fn notice_top(density: f64, above: i32, candidates: bool, code: bool) -> i32 {
    let dp = |dp: i32| (f64::from(dp) * density) as i32;
    let chip = Chip { width: 0, height: dp(NOTICE_DP), gap: dp(NOTICE_GAP_DP) };
    let strip_top = code.then(|| above - dp(code_row::FLOAT_DP));
    Docked { window_width: 0, candidates, bar_top: above, above_top: above, below: None, strip_top }.place(&chip).top
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use youmo_scene::built_in;

    fn pixel(dark: bool) -> ThemeText {
        let text = built_in::THEMES.iter().find(|t| t.0 == "pixel").unwrap().1.into();
        crate::scene::theme(text, dark, HashMap::new(), HashMap::new(), None)
    }

    #[test]
    fn the_first_candidate_is_as_the_others_in_pixel() {
        for dark in [false, true] {
            let l = look(&pixel(dark), vec![]).unwrap();
            assert_eq!(l.first, l.plain);
            assert_eq!(l.plain.color, if dark { 0xfffafafa } else { 0xff212121 });
            assert_eq!(l.divider, Some(if dark { 0x1fffffff } else { 0x1f000000 }));
            assert_eq!((l.panel, l.height_percent, l.keys_percent.clone()), (None, 100.0, None));
            assert!(l.labels.iter().all(String::is_empty));
        }
        let p = picker_look(&pixel(false), true, vec![]).unwrap();
        assert_eq!((p.side, p.shown_side, p.shown_text), (Some(0xffeeeeee), Some(0xff4285f4), 0xffffffff));
    }

    #[test]
    fn the_keyboard_is_androids_standard_height() {
        let look = look(&pixel(false), vec![]).unwrap();
        // 30% of the screen, the 40 dp bar over it
        let (keys, bar, above) = keyboard((1216, 2688), 135, 3.0, Some(&look));
        assert_eq!((keys, bar), (806, 120));
        assert_eq!(keyboard((1216, 2688), 135, 3.0, None), (keys, bar, above), "before the theme is read");
        // turned: four rows of 48 dp, the app keeping its 120
        assert_eq!(keyboard((2688, 1216), 135, 3.0, Some(&look)).0, 576);
        let tall = SceneBarLook { keys_percent: Some(vec![38.0, 60.0]), height_percent: 120.0, ..look };
        let (keys, bar, _) = keyboard((1216, 2688), 135, 3.0, Some(&tall));
        assert_eq!((keys, bar), (1021, 144));
    }

    #[test]
    fn the_keyboard_keeps_within_the_systems_limit_on_any_screen_and_theme() {
        let look = look(&pixel(false), vec![]).unwrap();
        for short in (280..=450).step_by(10) {
            for (density, percent) in [(2.75, 80.0), (3.0, 100.0), (3.45, 120.0), (4.2, 140.0)] {
                for keys in (20..=90).step_by(10) {
                    let keys_percent = Some(vec![f64::from(keys); 2]);
                    let look = SceneBarLook { keys_percent, height_percent: percent, ..look.clone() };
                    let px = |vp: i32| (f64::from(vp) * density) as i32;
                    let (short, long, below) = (px(short), px(short * 2), px(45));
                    for (wide, high) in [(short, long), (long, short)] {
                        let (keys, bar, above) = keyboard((wide, high), below, density, Some(&look));
                        let used = keys + bar + below;
                        assert!(used * 10 <= high * 7 && used + above <= high, "{wide}x{high} at {density}: {used}");
                        assert!(keys > px(80) && above >= px(64), "{wide}x{high} at {density}: {keys}, {above}");
                    }
                }
            }
        }
    }

    struct Each(f32);

    impl WordWidths for Each {
        fn line(&self, _: usize, _: Option<usize>) -> f32 {
            self.0
        }
        fn start(&self, _: usize, _: usize) -> f32 {
            self.0
        }
        fn aside(&self, _: usize) -> f32 {
            0.0
        }
        fn ellipsis(&self) -> f32 {
            0.0
        }
    }

    #[test]
    fn what_a_wide_bar_has_no_word_of_waits_behind_the_arrow() {
        let look = look(&pixel(false), vec![]).unwrap();
        let shown = |n: usize, total: i32| {
            let bar = bar(2688, 3.0, &look, false, false);
            let row = row(&bar, &list(&bar, &vec![&[0x662f][..]; n], total, 0, false), &Each(60.0));
            (row.cells.len(), row.more)
        };
        assert_eq!(shown(WORDS, 40), (16, true));
        assert_eq!(shown(WORDS, -1), (16, true), "not counted");
        assert_eq!(shown(WORDS, 16), (16, false));
        assert_eq!(shown(12, 12), (12, false));
    }

    // ArkTS's own copies of these
    #[test]
    fn arkts_has_the_same_sizes() {
        let over = include_str!("../../../../harmony/entry/src/main/ets/ime/OverApp.ets");
        let candidates = include_str!("../../../../harmony/entry/src/main/ets/ime/CandidateBar.ets");
        assert!(over.contains(&format!("const STRIP = {};", code_row::FLOAT_DP)));
        assert!(over.contains(&format!("const NOTICE = {NOTICE_DP};")));
        assert!(candidates.contains(&format!("const CANDIDATE_TEXT = {TEXT_SP};")));
    }

    #[test]
    fn a_notice_fits_over_the_code_and_hides_no_candidate() {
        let (_, _, above) = keyboard((1216, 2688), 135, 3.0, None);
        let top = notice_top(3.0, above, true, true);
        assert!(top >= 0 && top + 120 <= above - 72, "{top}");
        assert!(notice_top(3.0, above, true, false) > top);
        assert_eq!(notice_top(3.0, above, false, false), above + 24, "over the idle bar");
    }
}

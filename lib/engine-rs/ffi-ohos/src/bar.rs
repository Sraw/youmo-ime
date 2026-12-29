//! The bar for ArkTS: the theme's look, which candidates show and where, the expanded page's cells, which face the bar has,
//! the keyboard's height and where a notice goes, all youmo-board's and youmo-scene's. Plain Rust, so the host's tests and
//! the replay run it; [bar_door](crate::bar_door) opens it.

use youmo_board::bar_layout::{Bar, List, WordWidths};
use youmo_board::code_row;
use youmo_board::keyboard_sizes::{self as sizes, KeyboardSizes, Setting};
use youmo_board::notice_place::{self, Chip, Docked, Frame, StripPlace};
use youmo_engine::reading::ReadingStyle;
use youmo_scene::engine::bar_look::{BarLook, CandidateLook};
use youmo_scene::engine::{bar_sample, panel_looks};
use youmo_scene::theme::model::KeyboardSizes as ThemeSizes;
use youmo_scene::theme::values::Twin;
use youmo_scene::wire::{self, ThemeText};

const TEXT_SP: i32 = youmo_board::bar_layout::DEFAULT_TEXT_SP;
/// The settings' `candidate_text_size` bounds.
const TEXT_SP_RANGE: (i32, i32) = (14, 28);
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

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct BarIconPercent {
    pub name: String,
    pub percent: f64,
}

pub const HALF: f64 = panel_looks::HALF_DP;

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
    /// The buttons' icons, % of the app's size, and those of the ones set apart, by icon name.
    pub icon_percent: f64,
    pub icon_percents: Vec<BarIconPercent>,
    pub keys_percent: Option<Vec<f64>>,
    /// The theme's side and bottom paddings, dp upright and turned.
    pub side_dp: Option<Vec<f64>>,
    pub bottom_dp: Option<Vec<f64>>,
}

/// [block]: 首选词加底色.
pub fn look(theme: &ThemeText, scenes: Vec<String>, block: bool) -> Option<SceneBarLook> {
    let b = wire::theme_bar_blocked(theme, &scenes.into_iter().collect(), block)?;
    let sizes = wire::theme_of(theme)?.keyboard_sizes();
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
        icon_percent: b.toolbar.sizes.all,
        icon_percents: b
            .toolbar
            .sizes
            .own
            .into_iter()
            .map(|(name, percent)| BarIconPercent { name, percent })
            .collect(),
        keys_percent: sizes.height.map(|t| vec![t.portrait, t.landscape]),
        side_dp: sizes.side_padding.map(|t| vec![t.portrait, t.landscape]),
        bottom_dp: sizes.bottom_padding.map(|t| vec![t.portrait, t.landscape]),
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
        radius: panel_looks::corners(radius),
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
    /// The theme writes some of it.
    pub written: bool,
}

pub fn picker_look(theme: &ThemeText, side: bool, scenes: Vec<String>) -> Option<ScenePickerLook> {
    let p = wire::theme_picker(theme, side, &scenes.into_iter().collect())?;
    Some(ScenePickerLook {
        fill: p.fill.map(|c| c.0 as u32),
        side: p.categories.fill.map(|c| c.0 as u32),
        text: p.categories.color.0 as u32,
        shown_side: p.selected.fill.map(|c| c.0 as u32),
        shown_text: p.selected.color.0 as u32,
        written: p.written,
    })
}

/// What else a theme writes ([panel_looks::Shell]) of what is drawn here: null where it writes nothing. Corners in vp as
/// [BarWordLook]'s.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SceneShellLook {
    /// The code's cursor, in the code's colour where null.
    pub cursor: Option<u32>,
    pub tool_fill: Option<u32>,
    pub tool_on_fill: Option<u32>,
    pub tool_on_icon: u32,
    pub tool_radius: Option<Vec<f64>>,
    pub tool_pressed: Option<u32>,
    pub clipboard_fill: u32,
    pub clipboard_color: u32,
    pub clipboard_radius: Option<Vec<f64>>,
    pub editing_fill: Option<u32>,
    pub editing_radius: Option<Vec<f64>>,
    pub voice_fill: Option<u32>,
    pub voice_blur_dp: Option<f64>,
    /// The wave of a talk, and the pill it is in.
    pub wave: Option<u32>,
    pub wave_fill: Option<u32>,
    pub side_fill: Option<u32>,
    pub side_icon: Option<u32>,
    /// Null: a circle.
    pub side_radius: Option<Vec<f64>>,
    pub side_pressed: Option<u32>,
}

pub fn shell_look(theme: &ThemeText, scenes: Vec<String>) -> Option<SceneShellLook> {
    let scenes = scenes.into_iter().collect();
    let s = wire::theme_shell(theme, &scenes)?;
    let argb = |c: youmo_scene::theme::Argb| c.0 as u32;
    let corners = |r: &Option<_>| r.as_ref().map(panel_looks::corners);
    Some(SceneShellLook {
        cursor: s.cursor.map(argb),
        tool_fill: s.tool_fill.map(argb),
        tool_on_fill: s.tool_on_fill.map(argb),
        tool_on_icon: argb(wire::theme_bar(theme, &scenes)?.toolbar.on_icon),
        tool_radius: corners(&s.tool_radius),
        tool_pressed: s.tool_pressed.map(argb),
        clipboard_fill: argb(s.clipboard_fill),
        clipboard_color: argb(s.clipboard_color),
        clipboard_radius: corners(&s.clipboard_radius),
        editing_fill: s.editing_fill.map(argb),
        editing_radius: corners(&s.editing_radius),
        voice_fill: s.voice_fill.map(argb),
        voice_blur_dp: s.voice_blur_dp,
        wave: s.wave.map(argb),
        wave_fill: s.wave_fill.map(argb),
        side_fill: s.side_fill.map(argb),
        side_icon: s.side_icon.map(argb),
        side_radius: corners(&s.side_radius),
        side_pressed: s.side_pressed.map(argb),
    })
}

/// 候选字号 in sp, 候选词注音 (`Off`, `Pinyin`, `Zhuyin`) and 候选栏最多显示几个词 (`Auto`, `Three`…; none: 自动) as the
/// settings hold them.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct BarText {
    pub text_sp: i32,
    pub reading: String,
    pub count: Option<String>,
}

impl Default for BarText {
    fn default() -> Self {
        BarText { text_sp: TEXT_SP, reading: ReadingStyle::Off.key().into(), count: None }
    }
}

impl BarText {
    fn sp(&self) -> i32 {
        self.text_sp.clamp(TEXT_SP_RANGE.0, TEXT_SP_RANGE.1)
    }

    fn style(&self) -> ReadingStyle {
        ReadingStyle::of(Some(&self.reading))
    }
}

/// The bar a [look] makes, `width` in px; `predicting`: with 联想's ×; `handwriting`: with its button.
pub fn bar(width: i32, density: f64, look: &SceneBarLook, text: &BarText, predicting: bool, handwriting: bool) -> Bar {
    Bar {
        width,
        density: density as f32,
        text_sp: text.sp(),
        reading: text.style(),
        height_percent: look.height_percent,
        padding: look.padding.as_ref().map(|p| (p[0], p[1])),
        gap_dp: look.gap_dp,
        predicting,
        handwriting,
        pet: (0, 0),
        most: text.count.as_deref().map_or(0, youmo_board::bar_layout::most_of),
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

/// 大小与样式's sizes as the settings hold them (`keyboard_height_percent` and its kin): % for the height, dp for a padding,
/// each upright then turned; [bottom_flush] 贴底 or 自己调, [bottom] then from the screen's edge.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SizeSettings {
    pub height_follow: bool,
    pub height: Vec<i32>,
    pub side_follow: bool,
    pub side: Vec<i32>,
    pub bottom_follow: bool,
    pub bottom: Vec<i32>,
    pub bottom_flush: bool,
    /// `keyboard_bottom_over` and its turned one: a way up 自己调's slider was not moved for, over the system's row; -1 none.
    pub bottom_over: Option<Vec<i32>>,
    pub text: Option<BarText>,
    /// 编码行 嵌在键盘里: its dp over the bar; none where it floats over the app.
    pub code_dp: Option<i32>,
}

impl Default for SizeSettings {
    fn default() -> Self {
        SizeSettings {
            height_follow: true,
            height: STANDARD.to_vec(),
            side_follow: true,
            side: vec![0, 0],
            bottom_follow: true,
            bottom: vec![0, 0],
            bottom_flush: false,
            bottom_over: None,
            text: None,
            code_dp: None,
        }
    }
}

/// Px: the keys' height, the bar's, the room over the keyboard, a side padding, the bottom one; [compact]: 紧凑's smaller
/// text and no corner marks; [code]: the code row's in the keyboard, the bottom of [above].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub keys: i32,
    pub bar: i32,
    pub above: i32,
    pub side: i32,
    pub bottom: i32,
    pub compact: bool,
    pub code: i32,
}

/// [sized] with the settings' defaults: the keys' height, the bar's and the room over the keyboard.
pub fn keyboard(
    screen: (i32, i32),
    below: i32,
    density: f64,
    look: Option<&SceneBarLook>,
    handle: i32,
) -> (i32, i32, i32) {
    let r = sized(screen, below, density, look, &SizeSettings::default(), handle);
    (r.keys, r.bar, r.above)
}

fn sizes_of(look: Option<&SceneBarLook>, set: &SizeSettings) -> KeyboardSizes {
    let twin = |v: Option<&Vec<f64>>| v.filter(|p| p.len() == 2).map(|p| Twin { portrait: p[0], landscape: p[1] });
    let setting = |follow: bool, v: &[i32], fallback: [i32; 2]| {
        let [portrait, landscape] = if v.len() >= 2 { [v[0], v[1]] } else { fallback };
        Setting { follow, portrait, landscape }
    };
    KeyboardSizes {
        height: setting(set.height_follow, &set.height, STANDARD),
        side_padding: setting(set.side_follow, &set.side, [0, 0]),
        bottom_padding: setting(set.bottom_follow, &set.bottom, [0, 0]),
        bottom_flush: set.bottom_flush,
        bottom_over: [0, 1].map(|i| set.bottom_over.as_ref().and_then(|v| v.get(i).copied()).filter(|dp| *dp >= 0)),
        theme: ThemeSizes {
            height: twin(look.and_then(|l| l.keys_percent.as_ref())),
            side_padding: twin(look.and_then(|l| l.side_dp.as_ref())),
            bottom_padding: twin(look.and_then(|l| l.bottom_dp.as_ref())),
        },
    }
}

/// The keyboard's room on a [screen] wide and high, the system's row [below] it, by the user's [set] over the theme's;
/// [handle]: the docked drag handle's px.
pub fn sized(
    screen: (i32, i32),
    below: i32,
    density: f64,
    look: Option<&SceneBarLook>,
    set: &SizeSettings,
    handle: i32,
) -> Room {
    let (wide, high) = screen;
    let (turned, density) = (wide > high, density as f32);
    let sizes = sizes_of(look, set);
    let large = wide.min(high) as f32 >= sizes::LARGE_SHORT_SIDE_DP as f32 * density;
    let dp = |dp: f32| (dp * density) as i32;
    let text = set.text.clone().unwrap_or_default();
    let bar =
        dp(youmo_board::bar_layout::height_dp(text.sp(), text.style(), look.map_or(100.0, |l| l.height_percent))
            as f32);
    // no input method can draw where the system's row is
    let bottom = dp(sizes.over_row_dp(turned, f64::from(below) / f64::from(density)) as f32).max(0);
    let code = set.code_dp.map_or(0, |c| dp(c.max(0) as f32));
    let room = sizes::Room {
        // a stored 贴底 keeps the taller keys it had; a distance of the user's own is no such thing
        available: sizes::ime_room(high, 0, below, sizes.flush(turned) && sizes.bottom_padding_dp(turned) == 0.0),
        bars: bar + code,
        bottom_padding: bottom,
        handle,
        rows: sizes::DEFAULT_ROWS,
        density,
    };
    // the floating strip's too where the code row is in the keyboard: a notice there has as many lines
    let above = dp((code_row::STRIP_DP + 2 * NOTICE_GAP_DP + NOTICE_DP) as f32);
    // even below Android's least row
    let keys = sizes::keys_height(sizes.height_px(high, turned, density, large), &room)
        .min(high * MOST / 100 - bar - handle - code - below - bottom)
        .max(0);
    let side = dp(sizes.side_padding_dp(turned) as f32).clamp(0, (wide / 4).max(0));
    let above = above.min(high - keys - bar - handle - code - below - bottom).max(0) + code;
    Room { keys, bar, above, side, bottom, compact: sizes.compact(), code }
}

/// 自己调's sliders, each upright then turned, vp: where they start, the keys' distance from the screen's edge now; and what
/// is stored for one not moved, its number and what it keeps over the system's row (-1: placed from the edge already).
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct BottomEdge {
    pub from: Vec<i32>,
    pub kept: Vec<i32>,
    pub over: Vec<i32>,
}

/// [rows]: the system's row upright and turned, vp.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn bottom_edge(set: SizeSettings, look: Option<SceneBarLook>, rows: Vec<f64>) -> BottomEdge {
    let sizes = sizes_of(look.as_ref(), &set);
    let row = |turned: bool| rows.get(usize::from(turned)).copied().unwrap_or(0.0);
    // the keys are over the row whatever is stored
    let from = [false, true]
        .map(|t| ((row(t) + sizes.over_row_dp(t, row(t))).round() as i32).clamp(0, sizes::MAX_FROM_EDGE_DP));
    let kept =
        [false, true].map(|t| if sizes.flush(t) { sizes.bottom_padding_dp(t) as i32 } else { from[usize::from(t)] });
    let over = [false, true].map(|t| sizes.kept_over_dp(t).unwrap_or(-1));
    BottomEdge { from: from.into(), kept: kept.into(), over: over.into() }
}

/// A notice's least height as it is drawn (one line), and its room from what is under or over it (`UndoChip`).
pub const NOTICE_DP: i32 = 40;
pub const NOTICE_GAP_DP: i32 = 8;

/// Over and under a notice's words.
pub const NOTICE_PAD_DP: i32 = 6;
pub const NOTICE_SP: i32 = 14;

/// Where a notice ends, px of the window, how many lines of its words there is room for over that, and the least it is
/// drawn high, never more than its room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoticeRoom {
    pub bottom: i32,
    pub lines: i32,
    pub least: i32,
}

/// A notice's over the keyboard from [above] down, whatever the bar shows: over the bar it would hide the toolbar's
/// buttons and the keys' top. Over the code typed on its strip, [code_dp] high (0: none, grown while edited), where a
/// line fits there, else over the strip, which covers no key; over the bar's top only with no band to hold a line (the
/// panel's rect refused, a screen too short). `line`: px of a line of its words as drawn.
pub fn notice_room(density: f64, above: i32, code_dp: i32, line: f64) -> NoticeRoom {
    let dp = |dp: i32| (f64::from(dp) * density) as i32;
    let gap = dp(NOTICE_GAP_DP);
    let pads = dp(2 * NOTICE_PAD_DP);
    let bottom_over = |strip_top: Option<i32>| {
        let docked =
            Docked { window_width: 0, candidates: true, bar_top: above, above_top: above, below: None, strip_top };
        docked.place(&Chip { width: 0, height: 0, gap }).top
    };
    let one = (line + f64::from(pads)).ceil() as i32;
    let over_code = (code_dp > 0).then(|| bottom_over(Some(above - dp(code_dp))));
    match over_code.into_iter().chain([bottom_over(None)]).find(|&bottom| bottom >= one) {
        Some(bottom) => NoticeRoom {
            bottom,
            lines: ((f64::from(bottom - pads) / line) as i32).max(1),
            least: dp(NOTICE_DP).min(bottom).max(one),
        },
        None => NoticeRoom { bottom: above + gap + dp(NOTICE_DP).max(one), lines: 1, least: dp(NOTICE_DP).max(one) },
    }
}

/// The top of the code strip where it holds a label alone (the pack's status, a prompt), [width] wide at the keyboard's
/// left, with a [notice] up: past it, or None, not shown, with no room there.
pub fn label_top(density: f64, above: i32, width: i32, notice: &Frame) -> Option<i32> {
    let dp = |dp: i32| (f64::from(dp) * density) as i32;
    let height = dp(code_row::FLOAT_DP);
    let at = StripPlace { x: 0, y: above - height, below: false };
    let room = Frame { left: 0, top: 0, right: i32::MAX, bottom: above };
    notice_place::label_top(&at, width, height, notice, dp(NOTICE_GAP_DP), &room)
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
            let l = look(&pixel(dark), vec![], false).unwrap();
            assert_eq!(l.first, l.plain);
            assert_eq!(l.plain.color, if dark { 0xfffafafa } else { 0xff212121 });
            assert_eq!(l.divider, Some(if dark { 0x1fffffff } else { 0x1f000000 }));
            assert_eq!((l.panel, l.height_percent, l.keys_percent.clone()), (None, 100.0, None));
            assert!(l.labels.iter().all(String::is_empty));
        }
        let p = picker_look(&pixel(false), true, vec![]).unwrap();
        assert_eq!((p.side, p.shown_side, p.shown_text), (Some(0xffeeeeee), Some(0xff4285f4), 0xffffffff));
    }

    // a button on is drawn in the theme's toolbar:selected, not in the accent, which on these bars is hardly seen
    #[test]
    fn a_lit_button_and_the_cursor_are_the_themes() {
        let plain = shell_look(&pixel(false), vec![]).unwrap();
        assert_eq!((plain.tool_on_icon, plain.cursor), (crate::scene::colors(&pixel(false))["accentKey"], None));
        let text = built_in::theme("pixel").unwrap().replace(
            "</theme>",
            r##"<style select="toolbar:selected" icon-color="#4aa3ff"/><style select="preedit" cursor-color="#ff0000"/></theme>"##,
        );
        let l = shell_look(&crate::scene::theme(text, false, HashMap::new(), HashMap::new(), None), vec![]).unwrap();
        assert_eq!((l.tool_on_icon, l.cursor), (0xff4aa3ff, Some(0xffff0000)));
    }

    #[test]
    fn the_buttons_icon_sizes_are_the_themes() {
        let text = built_in::THEMES.iter().find(|t| t.0 == "pixel").unwrap().1.replace(
            "</theme>",
            "<style select=\"toolbar\" height=\"90%\"/><style select=\"toolbar/voice\" height=\"140%\"/></theme>",
        );
        let l = look(&crate::scene::theme(text, false, HashMap::new(), HashMap::new(), None), vec![], false).unwrap();
        assert_eq!(
            (l.icon_percent, l.icon_percents),
            (90.0, vec![BarIconPercent { name: "voice".into(), percent: 140.0 }])
        );
        let plain = look(&pixel(false), vec![], false).unwrap();
        assert_eq!((plain.icon_percent, plain.icon_percents), (100.0, vec![]));
    }

    #[test]
    fn the_keyboard_is_androids_standard_height() {
        let look = look(&pixel(false), vec![], false).unwrap();
        // 30% of the screen, the 40 dp bar over it
        let (keys, bar, above) = keyboard((1216, 2688), 135, 3.0, Some(&look), 0);
        assert_eq!((keys, bar), (806, 120));
        assert_eq!(keyboard((1216, 2688), 135, 3.0, None, 0), (keys, bar, above), "before the theme is read");
        // turned: four rows of 48 dp, the app keeping its 120
        assert_eq!(keyboard((2688, 1216), 135, 3.0, Some(&look), 0).0, 576);
        let tall = SceneBarLook { keys_percent: Some(vec![38.0, 60.0]), height_percent: 120.0, ..look };
        let (keys, bar, _) = keyboard((1216, 2688), 135, 3.0, Some(&tall), 0);
        assert_eq!((keys, bar), (1021, 144));
    }

    #[test]
    fn the_keyboard_keeps_within_the_systems_limit_on_any_screen_and_theme() {
        let look = look(&pixel(false), vec![], false).unwrap();
        for short in (280..=450).step_by(10) {
            for (density, percent) in [(2.75, 80.0), (3.0, 100.0), (3.45, 120.0), (4.2, 140.0)] {
                for keys in (20..=90).step_by(10) {
                    let keys_percent = Some(vec![f64::from(keys); 2]);
                    let look = SceneBarLook { keys_percent, height_percent: percent, ..look.clone() };
                    let px = |vp: i32| (f64::from(vp) * density) as i32;
                    let (short, long, below) = (px(short), px(short * 2), px(45));
                    for (wide, high) in [(short, long), (long, short)] {
                        let (keys, bar, above) = keyboard((wide, high), below, density, Some(&look), 0);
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
        let look = look(&pixel(false), vec![], false).unwrap();
        let shown = |n: usize, total: i32| {
            let bar = bar(2688, 3.0, &look, &BarText::default(), false, false);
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
        for (name, v) in [("NOTICE_PAD", NOTICE_PAD_DP), ("NOTICE_FONT", NOTICE_SP)] {
            assert!(over.contains(&format!("const {name} = {v};")), "{name}");
        }
        assert!(candidates.contains(&format!("const CANDIDATE_TEXT = {TEXT_SP};")));
        let readings = include_str!("../../../../harmony/entry/src/main/ets/ime/Readings.ets");
        assert!(readings.contains(&format!("const READING_SCALE = {};", youmo_board::bar_layout::READING_SCALE)));
        assert!(readings.contains(&format!("const READING_LINE = {};", youmo_board::bar_layout::READING_LINE)));
        assert!(readings.contains(&format!("const HINT_FLOOR = {};", youmo_board::bar_layout::HINT_FLOOR_SP)));
    }

    // @Uat("MN-06")
    #[test]
    fn a_notice_is_over_the_keyboard_and_the_code_never_over_the_bar() {
        let (_, _, above) = keyboard((1216, 2688), 135, 3.0, None, 0);
        // 14 sp at 1.2 and 1.4 times, the system's font at its size and at 1.75
        let (line, tall, large) = (50.4, 58.8, 88.2);
        assert_eq!(notice_room(3.0, above, 0, line), NoticeRoom { bottom: above - 24, lines: 4, least: 120 });
        // the syllables' taller strip leaves a notice the lines 24 vp of code did
        assert_eq!(
            notice_room(3.0, above, code_row::STRIP_DP, line),
            NoticeRoom { bottom: above - 96 - 24, lines: 2, least: 120 }
        );
        assert_eq!(
            notice_room(3.0, above, code_row::FLOAT_DP, line),
            NoticeRoom { bottom: above - 72 - 24, lines: 2, least: 120 }
        );
        assert_eq!(notice_room(3.0, above, code_row::STRIP_DP, tall).lines, 1);
        // the strip grown while its code is edited: the notice over it, not on it, where a line fits there
        let grown = notice_room(3.0, 600, code_row::ENLARGED_DP, line);
        assert_eq!(grown.bottom, 600 - 3 * code_row::ENLARGED_DP - 24);
        assert_eq!(notice_room(3.0, above, 0, large).lines, 2);
        assert_eq!(notice_room(3.0, above, code_row::FLOAT_DP, large).lines, 1);
    }

    // @Uat("MN-06")
    #[test]
    fn a_notice_in_a_short_band_keeps_whole_within_it() {
        // the least band ([the_keyboard_keeps_within_the_systems_limit_on_any_screen_and_theme]'s), code typed: a line
        // over the strip, drawn as high as the room is
        let least = 64 * 3;
        assert_eq!(notice_room(3.0, least, code_row::FLOAT_DP, 50.4), NoticeRoom { bottom: 96, lines: 1, least: 96 });
        assert_eq!(notice_room(3.0, least, 0, 50.4), NoticeRoom { bottom: 168, lines: 2, least: 120 });
        // a line not fitting over the strip: over the strip, not over the bar
        assert_eq!(notice_room(3.0, least, code_row::FLOAT_DP, 88.2), NoticeRoom { bottom: 168, lines: 1, least: 125 });
        for (above, code, line) in
            [(least, code_row::FLOAT_DP, 50.4), (least, 0, 88.2), (240, code_row::FLOAT_DP, 88.2)]
        {
            let room = notice_room(3.0, above, code, line);
            assert!(
                room.least <= room.bottom && f64::from(room.least) >= line + 36.0,
                "{above} {code} {line}: {room:?}"
            );
        }
    }

    // @Uat("MN-06")
    #[test]
    fn with_no_band_a_notice_is_over_the_bars_top_and_seen() {
        // PanelRoom's fallback where the panel's rect is refused: no band over the keyboard
        assert_eq!(notice_room(3.0, 0, 0, 50.4), NoticeRoom { bottom: 24 + 120, lines: 1, least: 120 });
        assert_eq!(
            notice_room(3.0, 0, code_row::FLOAT_DP, 50.4),
            NoticeRoom { bottom: 24 + 120, lines: 1, least: 120 }
        );
        // a band too low for a line: the same, the notice taller than the band would be cut by the panel's top
        assert_eq!(notice_room(3.0, 60, 0, 50.4).bottom, 60 + 24 + 120);
        // a line taller than the notice's least: the notice as high as it
        assert_eq!(notice_room(3.0, 0, 0, 120.0).least, 156);
    }

    // @Uat("MN-06")
    #[test]
    fn a_label_goes_past_the_notice_which_stays() {
        let (_, _, above) = keyboard((1216, 2688), 135, 3.0, None, 0);
        let bottom = notice_room(3.0, above, 0, 50.4).bottom;
        let notice = |left, right, high| Frame { left, top: bottom - high, right, bottom };
        assert_eq!(label_top(3.0, above, 200, &notice(400, 800, 120)), Some(above - 72), "beside it");
        assert_eq!(label_top(3.0, above, 200, &notice(100, 1100, 120)), Some(24), "over it");
        assert_eq!(label_top(3.0, above, 200, &notice(100, 1100, 180)), None, "two lines: no room over it");
    }

    // @Uat("ST-402")
    #[test]
    fn a_slider_not_moved_moves_no_key_whatever_the_systems_row_is() {
        let look = look(&pixel(false), vec![], false).expect("pixel bar");
        let themed = SceneBarLook { bottom_dp: Some(vec![10.0, 6.0]), ..look.clone() };
        let step = SizeSettings { bottom_follow: false, bottom: vec![20, 12], ..SizeSettings::default() };
        let own = SizeSettings { bottom_flush: true, bottom: vec![80, 20], ..step.clone() };
        let edge =
            |set: &SizeSettings, look: &SceneBarLook| bottom_edge(set.clone(), Some(look.clone()), vec![45.0, 0.0]);
        let said = edge(&SizeSettings::default(), &themed);
        assert_eq!((said.from, said.over), (vec![55, 6], vec![10, 6]), "a theme's own counts");
        assert_eq!(edge(&step, &look).from, [65, 12]);
        let below = SizeSettings { bottom: vec![0, 20], ..own.clone() };
        assert_eq!(edge(&below, &look), BottomEdge { from: vec![45, 20], kept: vec![0, 20], over: vec![-1, -1] });
        for (set, look) in
            [(SizeSettings::default(), &look), (SizeSettings::default(), &themed), (step, &look), (own, &look)]
        {
            let e = edge(&set, look);
            let after = SizeSettings {
                bottom_follow: false,
                bottom_flush: true,
                bottom: vec![90, e.kept[1]],
                bottom_over: Some(vec![-1, e.over[1]]),
                ..set.clone()
            };
            for below in [0, 63, 135] {
                let at = |s: &SizeSettings, screen| sized(screen, below, 3.0, Some(look), s, 0);
                assert_eq!(at(&set, (2688, 1216)), at(&after, (2688, 1216)), "{below}");
                assert_eq!(at(&after, (1216, 2688)).bottom + below, 270, "{below}");
            }
        }
    }

    #[test]
    fn the_users_sizes_over_the_themes() {
        let look = look(&pixel(false), vec![], false).expect("pixel bar");
        let screen = (1216, 2688);
        let plain = sized(screen, 135, 3.0, Some(&look), &SizeSettings::default(), 0);
        assert_eq!((plain.side, plain.bottom, plain.compact), (0, 0, false));
        let tall = SizeSettings { height_follow: false, height: vec![38, 60], ..SizeSettings::default() };
        assert!(sized(screen, 135, 3.0, Some(&look), &tall, 0).keys > plain.keys);
        let low = SizeSettings { height_follow: false, height: vec![20, 34], ..SizeSettings::default() };
        let low = sized(screen, 135, 3.0, Some(&look), &low, 0);
        assert!(low.keys < plain.keys && low.compact);
        let padded = SizeSettings {
            side_follow: false,
            side: vec![8, 48],
            bottom_follow: false,
            bottom: vec![20, 12],
            ..SizeSettings::default()
        };
        let p = sized(screen, 135, 3.0, Some(&look), &padded, 0);
        assert_eq!((p.side, p.bottom, p.keys), (24, 60, plain.keys));
        assert_eq!(sized((2688, 1216), 135, 3.0, Some(&look), &padded, 0).side, 144, "turned");
        let own = |at| SizeSettings { bottom: vec![at, 0], bottom_flush: true, ..padded.clone() };
        let bottom = |at| sized(screen, 135, 3.0, Some(&look), &own(at), 0).bottom;
        assert_eq!((bottom(0), bottom(45), bottom(80)), (0, 0, 105), "from the edge, the system's 45 of it");
        let themed = SceneBarLook { side_dp: Some(vec![10.0, 20.0]), ..look.clone() };
        assert_eq!(
            sized(screen, 135, 3.0, Some(&themed), &SizeSettings::default(), 0).side,
            30,
            "the theme's, followed"
        );
        assert_eq!(sized(screen, 135, 3.0, Some(&themed), &padded, 0).side, 24, "the user's over it");
        // a window not yet laid out may say a width below zero: no padding, not a panic
        assert_eq!(sized((-8, 2688), 135, 3.0, Some(&look), &padded, 0).side, 0);
    }

    #[test]
    fn a_larger_text_and_pinyin_make_the_bar_taller_and_the_keys_keep_theirs() {
        let look = look(&pixel(false), vec![], false).expect("pixel bar");
        let at = |text_sp: i32, reading: &str| {
            let text = BarText { text_sp, reading: reading.into(), count: None };
            let set = SizeSettings { text: Some(text.clone()), ..SizeSettings::default() };
            let room = sized((1216, 2688), 135, 3.0, Some(&look), &set, 0);
            let b = bar(1216, 3.0, &look, &text, false, false);
            assert_eq!(room.bar, b.height(), "the panel's room is the bar's own");
            (room.keys, room.bar)
        };
        assert_eq!(at(20, "Off"), (806, 120));
        assert_eq!(at(28, "Off"), (806, 168), "two dp a sp");
        assert_eq!(at(20, "Pinyin"), (806, 156), "a line of 12 dp over the words");
        assert_eq!(at(20, "Zhuyin"), (806, 120), "beside them");
        assert_eq!(at(99, "Ruby"), at(28, "Off"), "the settings' bounds");
    }

    #[test]
    fn the_bar_takes_its_cap_as_stored() {
        let look = look(&pixel(false), vec![], false).expect("pixel bar");
        let most = |count: Option<&str>| {
            let text = BarText { count: count.map(str::to_string), ..BarText::default() };
            bar(1216, 3.0, &look, &text, false, false).most
        };
        assert_eq!(
            [most(None), most(Some("Auto")), most(Some("Four")), most(Some("Eight")), most(Some("Nine"))],
            [0, 0, 4, 8, 0]
        );
    }

    #[test]
    fn the_code_row_in_the_keyboard_is_over_the_bar_and_none_floats_over_the_app() {
        let look = look(&pixel(false), vec![], false).expect("pixel bar");
        let screen = (1216, 2688);
        let floating = sized(screen, 135, 3.0, Some(&look), &SizeSettings::default(), 0);
        let set = SizeSettings { code_dp: Some(32), ..SizeSettings::default() };
        let inside = sized(screen, 135, 3.0, Some(&look), &set, 0);
        assert_eq!((floating.code, inside.code), (0, 96));
        assert_eq!(inside.keys, floating.keys, "as Android's, the keys as tall where there is room");
        assert_eq!(inside.above - inside.code, floating.above, "the notice's room kept");
        assert_eq!(crate::boards::code_strip_dp("Pinyin14"), 32);
        assert_eq!(crate::boards::code_strip_dp("Text"), 18);
        assert_eq!(crate::boards::code_strip_dp("Qwerty?"), 18);
        assert_eq!(crate::boards::code_strip_dp("Shuangpin17"), 32);
        for (shown, dp) in [("Shuangpin17", 32), ("Pinyin18", 32), ("ShuangpinNine", 0), ("PinyinNine", 0), ("Text", 0)]
        {
            assert_eq!(crate::boards::syllable_strip_dp(shown), dp, "{shown}");
        }
    }

    #[test]
    fn the_first_candidate_blocked_is_tinted_where_the_theme_leaves_it_bare() {
        let (plain, blocked) =
            (look(&pixel(false), vec![], false).unwrap(), look(&pixel(false), vec![], true).unwrap());
        assert_eq!(plain.first.fill, None);
        assert!(blocked.first.fill.is_some() && blocked.plain == plain.plain, "{blocked:?}");
    }
}

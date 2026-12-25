//! 大小与样式 for the keyboard: the keys' height, the side and bottom paddings by the user's settings over the theme's
//! (board's `KeyboardSizes`, as HarmonyOS's `bar::sized`), the bar's height by the candidates' text size and 候选词注音
//! (`bar_layout::height_dp`), the key style choices as the env's `keyStyle`, and the first candidate's block. In points:
//! a density of 1.

use crate::pages_door::LevelWrite;
use crate::panics::calm;
use std::sync::Arc;
use youmo_board::bar_layout;
use youmo_board::code_row;
use youmo_board::keyboard_sizes::{self as sizes, BottomChoice, KeyboardSizes, Setting};
use youmo_board::notice::NoticeState;
use youmo_engine::reading::ReadingStyle;
use youmo_scene::engine::key_style_choice;
use youmo_scene::wire;

use crate::scene::SceneTheme;
use crate::settings_door::SettingValue;

const STANDARD: [i32; 2] = sizes::LEVELS[2];
/// The settings' `candidate_text_size` bounds.
const TEXT_SP_RANGE: (i32, i32) = (14, 28);
/// iOS can draw nothing over the app: a floating code row takes this line of the bar, over its candidates, which give
/// it up but [FLOAT_SHARE_PT]; as the bar was before the sizes were read.
const FLOAT_ROW_PT: f64 = 15.0;
const FLOAT_SHARE_PT: f64 = 4.0;

/// 🌐 and the microphone under an upright keyboard, the home indicator's room with them: [below] is that room alone.
const SYSTEM_ROW_PT: f64 = 75.0;

/// 大小与样式's sizes as the settings hold them (`keyboard_height_percent` and its kin): % for the height, pt for a
/// padding, each upright then turned.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct SizeSettings {
    pub height_follow: bool,
    pub height: Vec<i32>,
    pub side_follow: bool,
    pub side: Vec<i32>,
    pub bottom_follow: bool,
    pub bottom: Vec<i32>,
    /// Android's and HarmonyOS's 自己调 and 贴底, from a backup: [bottom] is counted from the screen's edge.
    pub bottom_flush: bool,
    /// With [bottom_flush], a way up whose slider was not moved there: what is kept over the system's row; -1 none.
    pub bottom_over: Vec<i32>,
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
            bottom_over: vec![-1, -1],
        }
    }
}

/// Pt: the keys' height, a side's padding, the bottom's; the bar's whole height and its code row's (the rest its
/// candidates'); [compact]: 紧凑's smaller text and no corner marks.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct KeyboardRoom {
    pub keys: f64,
    pub side: f64,
    pub bottom: f64,
    pub bar: f64,
    pub code: f64,
    /// The candidates' line, the code row's share not in it: a row of the whole list's.
    pub line: f64,
    /// The taller row would cost the keys their height: it stays thin, the syllables in the candidates' line.
    pub syllables_in_words: bool,
    pub compact: bool,
}

fn sizes_of(theme: Option<&SceneTheme>, set: &SizeSettings) -> KeyboardSizes {
    let setting = |follow: bool, v: &[i32], fallback: [i32; 2]| {
        let [portrait, landscape] = if v.len() >= 2 { [v[0], v[1]] } else { fallback };
        Setting { follow, portrait, landscape }
    };
    KeyboardSizes {
        height: setting(set.height_follow, &set.height, STANDARD),
        side_padding: setting(set.side_follow, &set.side, [0, 0]),
        bottom_padding: setting(set.bottom_follow, &set.bottom, [0, 0]),
        bottom_flush: set.bottom_flush,
        bottom_over: [0, 1].map(|i| set.bottom_over.get(i).copied().filter(|dp| *dp >= 0)),
        theme: theme.and_then(|t| wire::theme_of(&t.0)).map(|t| t.keyboard_sizes()).unwrap_or_default(),
    }
}

fn system_row(turned: bool, below: f64) -> f64 {
    if turned || below <= 0.0 { below } else { below.max(SYSTEM_ROW_PT) }
}

/// 键盘底部边距 as 大小与样式 shows it: 跟随主题 (0), 自己调 (1), or [step] of 无, 少, 多, picked before 自己调 was there
/// (2). 自己调's sliders, upright then turned, pt from the screen's edge: where they are, and how low each goes.
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct BottomShown {
    pub at: u32,
    pub step: Option<u32>,
    pub from: Vec<i32>,
    pub lowest: Vec<i32>,
    pub most: i32,
}

/// [below]: the system's room under the upright keyboard, then the turned one.
#[uniffi::export]
pub fn bottom_shown(theme: Option<Arc<SceneTheme>>, set: SizeSettings, below: Vec<f64>) -> BottomShown {
    let sizes = sizes_of(theme.as_deref(), &set);
    let (at, step) = match sizes::bottom_choice(&sizes.bottom_padding, sizes.bottom_flush, sizes.bottom_over) {
        BottomChoice::Theme => (0, None),
        // Android's 贴底: the keys as low as they go here, which 自己调 says
        BottomChoice::Flush | BottomChoice::Own => (1, None),
        BottomChoice::Step(i) => (2, Some(i as u32)),
    };
    let rows = rows_of(&below);
    BottomShown {
        at,
        step,
        from: [false, true].map(|t| sizes.own_edge(t, rows[usize::from(t)]).from).into(),
        lowest: rows.map(|r| (r.round() as i32).clamp(0, sizes::MAX_FROM_EDGE_DP)).into(),
        most: sizes::MAX_FROM_EDGE_DP,
    }
}

fn rows_of(below: &[f64]) -> [f64; 2] {
    [false, true].map(|t| system_row(t, below.get(usize::from(t)).copied().unwrap_or(0.0)))
}

const BOTTOM: [&str; 2] = ["keyboard_bottom_padding", "keyboard_bottom_padding_landscape"];
const BOTTOM_OVER: [&str; 2] = ["keyboard_bottom_over", "keyboard_bottom_over_landscape"];
const BOTTOM_FLUSH: &str = "keyboard_bottom_flush";
const BOTTOM_FOLLOW: &str = "keyboard_bottom_padding_follow_theme";

/// 跟随主题 picked: the numbers go with it, else a theme that gives none would leave them in force.
#[uniffi::export]
pub fn bottom_followed() -> Vec<LevelWrite> {
    let gone = BOTTOM.into_iter().chain(BOTTOM_OVER).chain([BOTTOM_FLUSH]);
    let mut out = vec![LevelWrite { key: BOTTOM_FOLLOW.into(), value: Some(SettingValue::Bool { on: true }) }];
    out.extend(gone.map(|k| LevelWrite { key: k.into(), value: None }));
    out
}

/// 自己调 picked ([to] none: nothing moves), or its slider for the keyboard upright or [turned] let go at [to] pt from the
/// screen's edge: the other way up stays where it is.
#[uniffi::export]
pub fn bottom_owned(
    theme: Option<Arc<SceneTheme>>,
    set: SizeSettings,
    below: Vec<f64>,
    turned: bool,
    to: Option<i32>,
) -> Vec<LevelWrite> {
    let sizes = sizes_of(theme.as_deref(), &set);
    let rows = rows_of(&below);
    let int = |key: &str, n: i32| LevelWrite { key: key.into(), value: Some(SettingValue::Int { number: n.into() }) };
    let mut out = vec![
        LevelWrite { key: BOTTOM_FOLLOW.into(), value: Some(SettingValue::Bool { on: false }) },
        int(BOTTOM_FLUSH, 1),
    ];
    for t in [false, true] {
        let i = usize::from(t);
        let edge = sizes.own_edge(t, rows[i]);
        let (kept, over) = match to.filter(|_| t == turned) {
            Some(pt) if pt != edge.from => (pt.clamp(0, sizes::MAX_FROM_EDGE_DP), None),
            _ => (edge.kept, edge.over),
        };
        out.push(int(BOTTOM[i], kept));
        out.push(int(BOTTOM_OVER[i], over.unwrap_or(-1)));
    }
    out
}

/// The keyboard's room on a screen [wide] by [high] (pt) with the system's row [below] it. [text_sp]
/// `candidate_text_size`, [reading] `CandidateReading`, [code_row] `code_row_style`, [syllables] `Letters.row_syllables`:
/// the row is then as tall as a finger needs, the keyboard that much taller where the screen has the room.
#[uniffi::export]
pub fn keyboard_room(
    theme: Option<Arc<SceneTheme>>,
    wide: f64,
    high: f64,
    below: f64,
    set: SizeSettings,
    text_sp: i32,
    reading: String,
    code_row: String,
    syllables: bool,
) -> KeyboardRoom {
    let turned = wide > high;
    let t = theme.as_ref().map(|t| &t.0);
    let percent = t.and_then(|t| wire::theme_bar(t, &scenes(turned))).map_or(100.0, |b| b.height_percent);
    let sizes = sizes_of(theme.as_deref(), &set);
    let text_sp = text_sp.clamp(TEXT_SP_RANGE.0, TEXT_SP_RANGE.1);
    let line = f64::from(bar_layout::height_dp(text_sp, ReadingStyle::of(Some(&reading)), percent));
    let (bar, thin) = if code_row == "Embedded" {
        let row = f64::from(code_row::THIN_DP);
        (row + line, row)
    } else {
        (line + FLOAT_SHARE_PT, FLOAT_ROW_PT)
    };
    let (high_px, wide_px) = (high as i32, wide as i32);
    let large = wide_px.min(high_px) >= sizes::LARGE_SHORT_SIDE_DP;
    // the system's row is under an iOS keyboard whatever it does
    let row = system_row(turned, below);
    let bottom = sizes.over_row_dp(turned, row).max(0.0);
    let keys_under = |bar: f64| {
        let room = sizes::Room {
            available: sizes::ime_room(high_px, 0, below as i32, false),
            bars: bar as i32,
            bottom_padding: bottom as i32,
            handle: 0,
            rows: sizes::DEFAULT_ROWS,
            density: 1.0,
        };
        sizes::keys_height(sizes.height_px(high_px, turned, 1.0, large), &room)
    };
    let keys = keys_under(bar);
    let tall = f64::from(code_row::STRIP_DP);
    let grows = syllables && keys_under(bar + tall - thin) == keys;
    let (bar, code) = if grows { (bar + tall - thin, tall) } else { (bar, thin) };
    let side = sizes.side_padding_dp(turned).clamp(0.0, (wide / 4.0).max(0.0));
    KeyboardRoom {
        keys: f64::from(keys),
        side,
        bottom,
        bar,
        code,
        line,
        syllables_in_words: syllables && !grows,
        compact: sizes.compact(),
    }
}

fn scenes(turned: bool) -> youmo_scene::theme::selector::Set {
    if turned { ["landscape".to_string()].into_iter().collect() } else { Default::default() }
}

/// The env's `keyStyle` (JSON) for 按键边框, 按键左右间距, 按键上下间距 and 按键圆角 as stored; none when all follow the
/// theme.
#[uniffi::export]
pub fn key_style(border: String, across: String, up_down: String, radius: String) -> Option<String> {
    calm(|| None, || key_style_choice::over(&border, &across, &up_down, &radius).map(|k| key_style_choice::json(&k)))
}

/// 候选栏最多显示几个词 as stored (`candidate_bar_count`): how many, 0 for 自动 or one not offered. Each candidate is
/// then at least the bar's width over it less the gap after it (`bar_layout::most_slot`).
#[uniffi::export]
pub fn bar_most(stored: String) -> u32 {
    calm(|| 0, || bar_layout::most_of(&stored) as u32)
}

/// `bar_layout::room_of`: the most a candidate but the first takes of the words' room [bar], what is drawn beside it [aside].
#[uniffi::export]
pub fn bar_word_room(bar: f64, aside: f64) -> f64 {
    calm(|| bar, || f64::from(bar_layout::room_of(bar as i32, aside as f32)))
}

/// `bar_layout::cut_at` for a candidate wider than [bar_word_room]: the UTF-16 units shown before "…", none for the
/// whole. [starts]: the width of the word up to each unit, its whole width last.
#[uniffi::export]
pub fn bar_cut_at(word: String, bar: f64, aside: f64, ellipsis: f64, starts: Vec<f64>) -> Option<u32> {
    struct Widths<'a>(f32, f32, &'a [f64]);
    impl bar_layout::WordWidths for Widths<'_> {
        fn line(&self, _: usize, cut: Option<usize>) -> f32 {
            self.start(0, cut.unwrap_or(self.2.len().saturating_sub(1))) + self.0
        }
        fn start(&self, _: usize, end: usize) -> f32 {
            self.2.get(end).map_or(f32::MAX, |w| *w as f32)
        }
        fn aside(&self, _: usize) -> f32 {
            self.0
        }
        fn ellipsis(&self) -> f32 {
            self.1
        }
    }
    calm(
        || None,
        || {
            let units: Vec<u16> = word.encode_utf16().collect();
            let widths = Widths(aside as f32, ellipsis as f32, &starts);
            bar_layout::cut_at(1, &units, bar as i32, &widths).map(|at| at as u32)
        },
    )
}

/// `bar_layout::Fit` of English's candidates, in px: three equal places, [gap] after each, wider ones taking what they
/// need. [wanted]: each one's own width; answered for all, those past the bar's edge no narrower than a place. [most]:
/// [bar_most]'s.
#[uniffi::export]
pub fn bar_english_widths(width: i32, gap: i32, most: u32, wanted: Vec<i32>) -> Vec<i32> {
    calm(
        || wanted.clone(),
        || {
            let least = bar_layout::english_slot(width, gap);
            let fit = bar_layout::Fit {
                width,
                trailing: gap,
                least,
                english: true,
                listed: wanted.len(),
                total: Some(wanted.len()),
                fills: true,
                most: most as usize,
            };
            let mut sizes = fit.sizes(|i| wanted[i]);
            sizes.extend(wanted[sizes.len()..].iter().map(|&w| w.max(least)));
            sizes
        },
    )
}

/// `code_row::scroll_for` in points: where the code row scrolls to for its cursor at [x]; none where it is in sight.
#[uniffi::export]
pub fn code_scroll_for(x: f64, scroll: f64, seen: f64) -> Option<f64> {
    calm(
        || None,
        || code_row::scroll_for(x.ceil() as i32, code_row::REVEAL_DP, scroll as i32, seen as i32).map(f64::from),
    )
}

/// `NoticeState::show`'s time in ms: with a button to reach for; [steady] a failure the engine reports; a line said.
#[uniffi::export]
pub fn notice_ms(undo: bool, steady: bool) -> i64 {
    calm(|| 3000, || NoticeState::default().show(undo.then_some(()), steady, false, None).ms)
}

/// The bar's icons, % of the app's size: all's, and those of the buttons set apart, by icon name.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct BarIconSizes {
    pub all: f64,
    pub own: std::collections::HashMap<String, f64>,
    /// Their colour, and one's lit; none for a theme that does not read.
    pub icon: Option<u32>,
    pub on_icon: Option<u32>,
}

/// `wire::window_scenes`, [key_style] as [key_style] gives it.
#[uniffi::export]
pub fn window_scenes(landscape: bool, compact: bool, key_style: Option<String>) -> Vec<String> {
    calm(Vec::new, || wire::window_scenes(landscape, compact, key_style.as_deref()))
}

#[uniffi::export]
pub fn bar_icon_sizes(theme: Arc<SceneTheme>, scenes: Vec<String>) -> BarIconSizes {
    let plain = || BarIconSizes { all: 100.0, own: Default::default(), icon: None, on_icon: None };
    calm(plain, || {
        wire::theme_bar(&theme.0, &scenes.into_iter().collect()).map_or_else(plain, |b| BarIconSizes {
            all: b.toolbar.sizes.all,
            own: b.toolbar.sizes.own.into_iter().collect(),
            icon: Some(b.toolbar.icon.0 as u32),
            on_icon: Some(b.toolbar.on_icon.0 as u32),
        })
    })
}

/// The side in points of a bar button's icon drawn [side] at 100%: [percent] of it, made larger no more than a slot [cell]
/// wide in a row [row] high holds. Up to 100% it is not cut, as the app never cut its own.
#[uniffi::export]
pub fn bar_icon_side(side: f64, percent: f64, cell: f64, row: f64) -> i32 {
    calm(
        || side as i32,
        || {
            let fits = youmo_scene::engine::bar_look::icon_side(side, percent, cell as i32, row as i32, 1.0);
            fits.max((side * percent.min(100.0) / 100.0) as i32)
        },
    )
}

/// `code_row::tap_at`: a tap at UTF-16 [offset] of the row (aux, then the code with its cursor drawn); [cursor] -1 for
/// none. The code point the cursor goes before, for [crate::Keyboard::move_cursor].
#[uniffi::export]
pub fn code_tap_at(offset: u32, cursor: i32, aux: u32, preedit: String) -> u32 {
    calm(
        || offset.saturating_sub(aux),
        || {
            let units: Vec<u16> = preedit.encode_utf16().collect();
            code_row::tap_at(offset as usize, usize::try_from(cursor).ok(), aux as usize, &units) as u32
        },
    )
}

/// `code_row::toolbar_fills`.
#[uniffi::export]
pub fn toolbar_fills(on: bool, row_in_keyboard: bool, row_empty: bool, toolbar_shown: bool) -> bool {
    calm(|| false, || code_row::toolbar_fills(on, row_in_keyboard, row_empty, toolbar_shown))
}

/// `code_row::enlarged`: [cursor] -1 at the code's end.
#[uniffi::export]
pub fn code_row_enlarged(was: bool, touched: bool, empty: bool, cursor: i32) -> bool {
    calm(|| was, || code_row::enlarged(was, touched, empty, cursor))
}

/// The row's height grown (pt) and its text's size times the normal one's.
#[uniffi::export]
pub fn code_row_enlarged_size() -> Vec<f64> {
    vec![f64::from(code_row::ENLARGED_DP), f64::from(code_row::ENLARGED_TEXT)]
}

/// `code_row::magnified`: what is before the cursor at code point [cursor] and after it.
#[uniffi::export]
pub fn code_magnified(code: String, cursor: u32) -> Vec<String> {
    calm(
        || vec![code.clone(), String::new()],
        || {
            let units: Vec<u16> = code.encode_utf16().collect();
            let (before, after) = code_row::magnified(&units, cursor as usize);
            vec![before, after]
        },
    )
}

/// `code_row::magnifier_top` and `magnifier_left`, in points: the magnifier's left and top.
#[uniffi::export]
pub fn code_magnifier_at(x: f64, own: Vec<f64>, row: Vec<f64>, room_top: f64, width: f64, gap: f64) -> Vec<f64> {
    calm(
        || vec![0.0, 0.0],
        || {
            let at = |v: &[f64], i: usize| v.get(i).copied().unwrap_or(0.0) as i32;
            let left = code_row::magnifier_left(x as i32, at(&own, 0), width as i32);
            let top = code_row::magnifier_top(at(&row, 0), at(&row, 1), at(&own, 1), gap as i32, room_top as i32);
            vec![f64::from(left), f64::from(top)]
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use youmo_scene::built_in;

    fn pixel() -> Arc<SceneTheme> {
        let text = built_in::theme("pixel").unwrap().to_string();
        SceneTheme::new(text, false, HashMap::new(), HashMap::new(), None)
    }

    fn room(set: SizeSettings, screen: (f64, f64)) -> KeyboardRoom {
        keyboard_room(Some(pixel()), screen.0, screen.1, 34.0, set, 20, "Off".into(), "Floating".into(), false)
    }

    #[test]
    fn the_bars_icons_follow_every_scene_of_the_window() {
        let style = |scene: &str, size: i32, ink: &str| {
            format!(r##"<style select="@{scene} toolbar" height="{size}%" icon-color="#ff{ink}"/>"##)
        };
        let own =
            [style("compact", 80, "000080"), style("landscape", 120, "000120"), style("flat", 140, "000140")].concat();
        let text = built_in::theme("pixel").unwrap().replace("</theme>", &format!("{own}</theme>"));
        let theme = SceneTheme::new(text, false, HashMap::new(), HashMap::new(), None);
        let look = |turned: bool, compact: bool, border: &str| {
            let s = window_scenes(turned, compact, key_style(border.into(), "".into(), "".into(), "".into()));
            let b = bar_icon_sizes(theme.clone(), s);
            (b.all, b.icon.map(|c| c & 0xffffff))
        };
        assert_eq!(look(false, true, "On"), (80.0, Some(0x80)));
        assert_eq!(look(true, false, "On"), (120.0, Some(0x120)));
        assert_eq!(look(false, false, "Off"), (140.0, Some(0x140)));
        assert_eq!(look(false, false, "On").0, 100.0);
    }

    #[test]
    fn the_caps_are_the_settings_choices() {
        let def = youmo_settings::schema().into_iter().find(|d| d.key == "candidate_bar_count").expect("in the schema");
        let youmo_settings::schema::Kind::Choice(names) = def.kind else { panic!("a choice") };
        assert_eq!((names[0], bar_most(names[0].into())), ("Auto", 0));
        for (i, name) in names.iter().enumerate().skip(1) {
            assert_eq!(bar_most((*name).into()), i as u32 + 2, "{name}");
        }
        assert_eq!(bar_most("Nine".into()), 0, "not offered: 自动");
    }

    #[test]
    fn the_users_sizes_over_the_themes() {
        let phone = (393.0, 852.0);
        let plain = room(SizeSettings::default(), phone);
        assert_eq!((plain.keys, plain.side, plain.bottom, plain.compact), ((852 * 30 / 100) as f64, 0.0, 0.0, false));
        let tall = SizeSettings { height_follow: false, height: vec![38, 60], ..SizeSettings::default() };
        assert!(room(tall, phone).keys > plain.keys);
        let low = room(SizeSettings { height_follow: false, height: vec![20, 34], ..SizeSettings::default() }, phone);
        assert!(low.keys < plain.keys && low.compact);
        let padded = SizeSettings {
            side_follow: false,
            side: vec![8, 48],
            bottom_follow: false,
            bottom: vec![20, 12],
            ..SizeSettings::default()
        };
        let p = room(padded.clone(), phone);
        assert_eq!((p.side, p.bottom, p.keys), (8.0, 20.0, plain.keys));
        let turned = room(padded.clone(), (852.0, 393.0));
        assert_eq!((turned.side, turned.bottom), (48.0, 12.0), "turned");
        assert_eq!(
            room(SizeSettings { side_follow: true, ..padded.clone() }, phone).side,
            8.0,
            "pixel gives none: the setting's"
        );
        let own = |at| room(SizeSettings { bottom: vec![at, 0], bottom_flush: true, ..padded.clone() }, phone).bottom;
        assert_eq!((own(0), own(48), own(90)), (0.0, 0.0, 15.0), "a backup's 自己调, from the edge");
        // Android's 20 over a bar of 48, turned dragged to 90
        let set =
            SizeSettings { bottom: vec![68, 90], bottom_flush: true, bottom_over: vec![20, -1], ..padded.clone() };
        assert_eq!(room(set.clone(), phone).bottom, 20.0, "its slider not moved: over the system's row");
        assert_eq!(room(set.clone(), (852.0, 393.0)).bottom, 56.0, "from the edge, the row 34 of it");
        let level = SizeSettings { bottom: vec![8, 8], bottom_flush: false, ..set };
        assert_eq!(room(level, phone).bottom, 8.0, "a level chosen here since");
    }

    // @Uat("ST-402")
    #[test]
    fn the_users_own_bottom_margin_moves_one_way_up_alone() {
        let settled = |w: &[LevelWrite]| {
            let n = |k: &str| match w.iter().find(|w| w.key == k).and_then(|w| w.value.clone()) {
                Some(SettingValue::Int { number }) => number as i32,
                _ => -1,
            };
            SizeSettings {
                bottom_follow: false,
                bottom: BOTTOM.map(n).into(),
                bottom_flush: n(BOTTOM_FLUSH) == 1,
                bottom_over: BOTTOM_OVER.map(n).into(),
                ..SizeSettings::default()
            }
        };
        let below = || vec![34.0, 21.0];
        let shown = |set: &SizeSettings| bottom_shown(None, set.clone(), below());
        let old = SizeSettings { bottom_follow: false, bottom: vec![20, 12], ..SizeSettings::default() };
        let was = shown(&old);
        assert_eq!((was.at, was.step, was.from, was.lowest), (2, Some(2), vec![95, 33], vec![75, 21]));
        // picked: nothing moves
        let own = settled(&bottom_owned(None, old, below(), false, None));
        assert_eq!((shown(&own).at, shown(&own).from), (1, vec![95, 33]));
        let up = settled(&bottom_owned(None, own, below(), false, Some(100)));
        assert_eq!(shown(&up).from, vec![100, 33]);
        // Android's 贴底, a backup's
        let flush = SizeSettings { bottom_follow: false, bottom_flush: true, ..SizeSettings::default() };
        assert_eq!((shown(&flush).at, shown(&flush).from), (1, vec![75, 21]));
        assert_eq!(shown(&SizeSettings::default()).at, 0);
        assert!(bottom_followed()[1..].iter().all(|w| w.value.is_none()));
    }

    #[test]
    fn the_app_keeps_its_room() {
        let tallest = SizeSettings { height_follow: false, height: vec![90, 90], ..SizeSettings::default() };
        let r = room(tallest, (393.0, 400.0));
        assert!(r.keys + r.bar + 34.0 + f64::from(sizes::MIN_APP_DP) <= 400.0 || r.keys <= 4.0 * 36.0);
        // a view not yet laid out may say a width below zero or none: no padding, not a panic
        let padded = SizeSettings { side_follow: false, side: vec![8, 48], ..SizeSettings::default() };
        for wide in [-1.0, f64::NAN] {
            assert_eq!(room(padded.clone(), (wide, 852.0)).side, 0.0, "{wide}");
        }
    }

    #[test]
    fn the_bar_grows_with_its_text_and_readings() {
        let held = |sp: i32, reading: &str, code: &str, syllables| {
            let set = SizeSettings::default();
            keyboard_room(Some(pixel()), 393.0, 852.0, 34.0, set, sp, reading.into(), code.into(), syllables)
        };
        let bar = |sp, reading, code| held(sp, reading, code, false);
        let plain = bar(20, "Off", "Floating");
        assert_eq!((plain.bar, plain.code), (44.0, 15.0), "as before the sizes were read");
        assert!(bar(28, "Off", "Floating").bar > plain.bar);
        assert_eq!(bar(20, "Pinyin", "Floating").bar, plain.bar + 12.0, "a readings line");
        assert_eq!(bar(20, "Zhuyin", "Floating").bar, plain.bar, "zhuyin beside the characters");
        let embedded = bar(20, "Off", "Embedded");
        assert_eq!((embedded.bar, embedded.code), (58.0, 18.0));
        for (code, plain) in [("Floating", &plain), ("Embedded", &embedded)] {
            let row = held(20, "Off", code, true);
            assert_eq!((row.code, row.bar - row.code), (32.0, plain.bar - plain.code), "{code}: the words' room kept");
            assert_eq!(row.keys, plain.keys);
        }
        assert_eq!(bar(99, "Off", "InField").bar, bar(28, "Off", "Floating").bar, "kept in its bounds");
    }

    // @Uat("SP-108")
    #[test]
    fn the_syllables_never_cost_the_keys_their_height() {
        let held = |(wide, high), below, height: &[i32], code: &str, syllables| {
            let set =
                SizeSettings { height_follow: height.is_empty(), height: height.to_vec(), ..SizeSettings::default() };
            keyboard_room(Some(pixel()), wide, high, below, set, 20, "Off".into(), code.into(), syllables)
        };
        for (screen, below) in
            [((812.0, 375.0), 21.0), ((852.0, 393.0), 21.0), ((667.0, 375.0), 0.0), ((375.0, 812.0), 34.0)]
        {
            for height in [&[][..], &[45, 70]] {
                for code in ["Floating", "Embedded"] {
                    let (plain, row) =
                        (held(screen, below, height, code, false), held(screen, below, height, code, true));
                    assert_eq!(row.keys, plain.keys, "{screen:?} {height:?} {code}");
                    let grown = row.code == 32.0 && row.bar - plain.bar == 32.0 - plain.code;
                    assert_eq!(grown, !row.syllables_in_words, "{screen:?} {height:?} {code}");
                    assert!(grown || (row.code, row.bar) == (plain.code, plain.bar), "{screen:?} {height:?} {code}");
                    assert_eq!(grown, screen.0 < screen.1 || (screen.0, code, height.len()) == (667.0, "Floating", 0));
                }
            }
        }
    }

    #[test]
    fn key_styles_are_the_shared_rules() {
        assert_eq!(
            key_style("FollowTheme".into(), "FollowTheme".into(), "FollowTheme".into(), "FollowTheme".into()),
            None
        );
        let k = key_style("Off".into(), "Loose".into(), "FollowTheme".into(), "Square".into()).unwrap();
        assert!(k.contains(r#""flat":true"#) && k.contains(r#""radiusDp":0"#), "{k}");
    }
}

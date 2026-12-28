//! The keyboard's Scene for Swift: youmo-scene's `wire`, the same bytes Android's and HarmonyOS's painters read,
//! behind UniFFI in the shapes the Android binding (`ffi`) gives Kotlin.
use crate::panics::calm;
use std::any::Any;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use youmo_board::finger_menu::cells;
use youmo_board::motion::Settings;
use youmo_board::popup_layout::preview_left;
use youmo_board::popup_motion::{self, Move, Popup};
use youmo_board::preview_label;
use youmo_board::theme_boards::{self, ThemeBoards};
use youmo_scene::engine::measure::TextMetrics;
use youmo_scene::shape::Rect;
use youmo_scene::theme::Argb;
use youmo_scene::theme::model::SystemColors;
use youmo_scene::wire::{self, LayoutText, PopupAsk, Sizes, ThemeText};

/// A theme as its file's text, the version drawn and the system's colours by name (ARGB); [files_in] a pack's
/// directory, its files named by their paths there.
#[derive(uniffi::Object)]
pub struct SceneTheme(pub(crate) ThemeText);

#[uniffi::export]
impl SceneTheme {
    #[uniffi::constructor]
    pub fn new(
        text: String,
        dark: bool,
        system_light: HashMap<String, i32>,
        system_dark: HashMap<String, i32>,
        files_in: Option<String>,
    ) -> Arc<Self> {
        let colors = |m: HashMap<String, i32>| m.into_iter().map(|(k, v)| (k, Argb(v))).collect();
        let system = SystemColors { light: colors(system_light), dark: colors(system_dark) };
        Arc::new(SceneTheme(ThemeText::new(text, dark, system, files_in)))
    }

    /// The theme's colours by name as 0xAARRGGBB, for the panels a host draws itself.
    pub fn colors(&self) -> HashMap<String, u32> {
        calm(HashMap::new, || wire::theme_colors(&self.0).into_iter().map(|(name, c)| (name, c.0 as u32)).collect())
    }

    /// The theme's fonts by name, each a file in its `files_in`: a text op names its font.
    pub fn fonts(&self) -> HashMap<String, String> {
        calm(HashMap::new, || wire::theme_files(&self.0).0.into_iter().collect())
    }

    /// The theme's raster and SVG icons by name, each a file in its `files_in`: an icon op names its icon.
    pub fn icons(&self) -> HashMap<String, String> {
        calm(HashMap::new, || wire::theme_files(&self.0).1.into_iter().collect())
    }

    /// The picture shown for this light or dark, as a picture op draws its part: none when the theme has none.
    pub fn picture(&self) -> Option<ScenePicture> {
        calm(
            || None,
            || {
                let p = wire::theme_picture(&self.0)?;
                let cut = |o: &str| p.cuts.iter().find(|(k, _)| k == o).map(|(_, f)| f.clone());
                Some(ScenePicture {
                    portrait: cut("portrait"),
                    landscape: cut("landscape"),
                    blur_dp: p.blur_dp,
                    brightness: p.brightness,
                })
            },
        )
    }

    /// The bar's own ground, as Android's SceneBar.background; none where the keyboard's shows through. [scenes]: the
    /// window's (compact, landscape, floating, one-handed, split, flat); dark comes from the theme.
    pub fn bar_base(&self, scenes: Vec<String>) -> Option<SceneBarBase> {
        calm(
            || None,
            || {
                use youmo_scene::engine::bar_look::Base;
                wire::theme_bar_base(&self.0, &scenes.into_iter().collect()).map(|b| match b {
                    Base::Solid(c) => {
                        SceneBarBase { picture: false, color: c.0 as u32, blur_dp: 0.0, brightness: 0.0, over: None }
                    }
                    Base::Picture { blur_dp, brightness, over, fallback } => SceneBarBase {
                        picture: true,
                        color: fallback.0 as u32,
                        blur_dp,
                        brightness,
                        over: over.map(|c| c.0 as u32),
                    },
                })
            },
        )
    }
}

/// The bar's ground: [color] alone, or, [picture] set, the picture's part (blur in dp, brightness in %, [over] laid on
/// it) with [color] where there is no picture.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct SceneBarBase {
    pub picture: bool,
    pub color: u32,
    pub blur_dp: f64,
    pub brightness: f64,
    pub over: Option<u32>,
}

/// A theme's picture: its portrait and landscape cuts' files, its blur in dp and brightness in %.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct ScenePicture {
    pub portrait: Option<String>,
    pub landscape: Option<String>,
    pub blur_dp: f64,
    pub brightness: f64,
}

/// One path of a theme's SVG icon: its outline as SVG path data, its own colour (else the op's tint), even-odd, alpha.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct SvgPathPart {
    pub d: String,
    pub color: Option<u32>,
    pub even_odd: bool,
    pub alpha: f64,
}

/// A theme's SVG icon as the painter draws it: its view box and paths.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct SceneSvg {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub paths: Vec<SvgPathPart>,
}

/// A theme's SVG icon file read as `SvgSubset` reads it; none when it is not one a theme may give, and the app's own
/// icon of that name is drawn instead, as on Android.
#[uniffi::export]
pub fn scene_svg(text: String) -> Option<SceneSvg> {
    calm(
        || None,
        || {
            use youmo_scene::parsed::Parsed;
            use youmo_scene::theme::shape_path::Segment;
            use youmo_scene::theme::svg_subset;
            let Parsed::Ok { value: icon, .. } = svg_subset::read(&text) else { return None };
            let d = |segments: &[Segment]| {
                let mut d = String::new();
                for s in segments {
                    d.push_str(&match *s {
                        Segment::Move(x, y) => format!("M{x} {y}"),
                        Segment::Line(x, y) => format!("L{x} {y}"),
                        Segment::Quad(cx, cy, x, y) => format!("Q{cx} {cy} {x} {y}"),
                        Segment::Cubic(a, b, c, e, x, y) => format!("C{a} {b} {c} {e} {x} {y}"),
                        Segment::Close => "Z".to_string(),
                    });
                }
                d
            };
            let paths = icon
                .paths
                .iter()
                .map(|p| SvgPathPart {
                    d: d(&p.segments),
                    color: p.color.map(|c| c.0 as u32),
                    even_odd: p.even_odd,
                    alpha: p.alpha,
                })
                .collect();
            Some(SceneSvg { x: icon.x, y: icon.y, width: icon.width, height: icon.height, paths })
        },
    )
}

/// A layout and the fragments it includes, each as its file's text.
#[derive(uniffi::Object)]
pub struct SceneLayout(pub(crate) LayoutText);

/// The app's board [name] with its panel's place, the candidates' or the emoji's; nil for a board with none.
#[uniffi::export]
pub fn panel_layout(name: String) -> Option<Arc<SceneLayout>> {
    calm(|| None, || theme_boards::panel(&name).map(|l| Arc::new(SceneLayout(l))))
}

/// The layout the theme in [dir] brings of the board [name] (`theme_boards`); nil where the app's is drawn.
#[uniffi::export]
pub fn theme_board_layout(dir: String, name: String) -> Option<Arc<SceneLayout>> {
    calm(|| None, || ThemeBoards::of(Path::new(&dir)).layout(&name).map(|l| Arc::new(SceneLayout(l))))
}

#[uniffi::export]
impl SceneLayout {
    #[uniffi::constructor]
    pub fn new(layout: String, fragments: HashMap<String, String>) -> Arc<Self> {
        Arc::new(SceneLayout(LayoutText::new(layout, fragments)))
    }

    /// Its keys' corners as the env's `marks` with the user's `key_swipes` and `key_lists` ([lists]) at [clock]
    /// (yyyyMMddHHmmss), [punctuation] mapping those typed as keys; [on]: up, down, left, right as they take effect
    /// (none drawn for a way off), [positions] their `swipe_*_position` values in that order, [letter_corners] a
    /// table's names or roots on the keys; none for a layout not read.
    pub fn marks(
        &self,
        punctuation: HashMap<String, String>,
        swipes: String,
        lists: String,
        clock: i64,
        letter_corners: bool,
        on: Vec<bool>,
        positions: Vec<String>,
    ) -> Option<String> {
        calm(
            || None,
            || {
                let done = &crate::touch_door::DONE;
                let is = |w: usize| on.get(w).copied().unwrap_or(false);
                let listed = youmo_board::key_slots::marks_listed(
                    &self.0,
                    punctuation,
                    &swipes,
                    &lists,
                    clock,
                    letter_corners,
                    (is(0), is(1)),
                    done,
                )?;
                Some(with_sides(&self.0, &listed, &swipes, clock, [is(0), is(1), is(2), is(3)], &positions))
            },
        )
    }

    /// The characters its keys are set to press ([on] as [marks]'), for [table_extra] and 微软's `;`.
    pub fn pressed(&self, swipes: String, lists: String, on: Vec<bool>) -> String {
        calm(String::new, || {
            let on = std::array::from_fn(|w| on.get(w).copied().unwrap_or(false));
            youmo_board::key_slots::pressed(&self.0, &swipes, &lists, on)
        })
    }

    /// The variables texts drawn on its keys, [on] as [marks]'.
    pub fn drawn_templates(&self, swipes: String, lists: String, on: Vec<bool>) -> Vec<String> {
        calm(Vec::new, || {
            let on = std::array::from_fn(|w| on.get(w).copied().unwrap_or(false));
            youmo_board::key_slots::drawn_templates(&self.0, &swipes, &lists, on)
        })
    }

    /// Its named keys' built-in long-press lists, the letters' as [caps] has them, `;` pressed where
    /// a [semicolon] scheme's board is [split]; none for a layout not read.
    pub fn key_lists(&self, caps: bool, semicolon: bool, split: bool) -> Vec<KeyList> {
        calm(Vec::new, || {
            wire::key_lists_of(&self.0, caps, semicolon, split)
                .into_iter()
                .map(|(name, l)| {
                    let items = l.items();
                    let first =
                        l.first.as_ref().and_then(|f| items.iter().position(|i| i == f)).map_or(-1, |i| i as i32);
                    KeyList {
                        centred: youmo_scene::keys::nine_one::is(&youmo_scene::keys::KeyId::of(&name)),
                        name,
                        commits: items.iter().map(|i| commit_of(&i.commit)).collect(),
                        items: items.into_iter().map(|i| i.text).collect(),
                        row: l.row.len() as i32,
                        first,
                        focus: l.focus,
                        templates: Vec::new(),
                    }
                })
                .collect()
        })
    }
}

// marks_listed has up and down only: a character key's left and right marks, and where each way's go, laid over it
fn with_sides(
    layout: &LayoutText,
    listed: &str,
    swipes: &str,
    clock: i64,
    on: [bool; 4],
    positions: &[String],
) -> String {
    use youmo_board::swipe_slots::{self, SwipeSlots, Way};
    use youmo_scene::json::env_json::AT;
    use youmo_scene::keys::default_marks;
    use youmo_scene::rules::key_marks::{self, PLACES_DEFAULT};
    let slots = SwipeSlots::parse(swipes);
    let texts = youmo_board::shortcut::KeyCommand::marks();
    let now = || youmo_board::key_slots::now_of(clock);
    let mut sides = youmo_scene::kt::OMap::new();
    let mut user = Vec::new();
    let nodes = wire::layout_nodes(layout).map(|(_, n)| n).unwrap_or_default();
    for (name, _) in nodes.iter().filter(|(n, _)| swipe_slots::types_a_char(n) && !swipe_slots::is_function(n)) {
        for (way, _) in [(Way::Left, 2), (Way::Right, 3)].into_iter().filter(|&(_, w)| on[w]) {
            let named = format!("{name}:{}", way.key());
            if slots.is_set_way(name, way) {
                user.push(default_marks::quote(&named));
            }
            let slot = youmo_board::key_slots::resolve_way(&slots, name, way, &crate::touch_door::DONE);
            sides.push((named, youmo_board::slot_marks::of(&slot, &texts, &now)));
        }
    }
    let at = |w: usize| {
        let at = positions.get(w).and_then(|p| key_marks::stored_at(p)).unwrap_or(PLACES_DEFAULT[w]);
        AT.iter().find(|(_, a)| *a == at).map_or("none", |(name, _)| name)
    };
    // marks_listed's text: {"shortcuts": {\n<lines>\n}, "firstUp": …, "user": […]}
    let lines = |j: &str| {
        j.split_once("{\n").and_then(|(_, r)| r.split_once("\n}")).map(|(l, r)| (l.to_string(), r.to_string()))
    };
    let parts = (lines(listed), lines(&default_marks::json(&sides)));
    // a change of either text's shape would drop the sides and the places unseen
    debug_assert!(parts.0.is_some() && parts.1.is_some(), "marks' text not as with_sides reads it: {listed}");
    let (Some((shown, tail)), Some((added, _))) = parts else {
        return listed.to_string();
    };
    let shortcuts: Vec<&str> = [shown.as_str(), added.as_str()].into_iter().filter(|l| !l.trim().is_empty()).collect();
    let tail = tail.trim_end().strip_suffix("]}").unwrap_or(&tail);
    let users = if user.is_empty() {
        String::new()
    } else {
        format!("{}{}", if tail.ends_with('[') { "" } else { ", " }, user.join(", "))
    };
    format!(
        "{{\"shortcuts\": {{\n{}\n}}, \"upAt\": \"{}\", \"downAt\": \"{}\", \"leftAt\": \"{}\", \"rightAt\": \"{}\", \"upOn\": {}, \"downOn\": {}, \"leftOn\": {}, \"rightOn\": {}{tail}{users}]}}",
        shortcuts.join(",\n"),
        at(0),
        at(1),
        at(2),
        at(3),
        on[0],
        on[1],
        on[2],
        on[3]
    )
}

/// A named key's long-press list: its items and how each commits (`key`, `as-is`, `keypad:<d>`, `action:<a>`), the
/// count of the key's own row, the swipe-up's item (-1: none) and the one in focus when it opens.
#[derive(uniffi::Record)]
pub struct KeyList {
    pub name: String,
    pub items: Vec<String>,
    pub commits: Vec<String>,
    pub row: i32,
    pub first: i32,
    pub focus: i32,
    /// By item, the text of variables it was filled in from, empty: none. Empty where no item has any.
    #[uniffi(default = [])]
    pub templates: Vec<String>,
    /// Its popup is [centred](crate::touch_door::PopupKeys::centred).
    #[uniffi(default = false)]
    pub centred: bool,
}

/// How a list's item is typed, as Swift reads it.
pub(crate) fn commit_of(commit: &youmo_scene::keys::Commit) -> String {
    use youmo_scene::keys::Commit;
    match commit {
        Commit::AsKey => "key".to_string(),
        Commit::AsIs => "as-is".to_string(),
        Commit::Keypad(d) => format!("keypad:{d}"),
        Commit::Action(a) => format!("action:{a}"),
    }
}

/// A text measured by Swift with its letter spacing (0: none) and the answer, one of a batch told at once.
#[derive(uniffi::Record)]
pub struct SceneSize {
    pub text: String,
    pub font: String,
    pub weight: i32,
    pub size: f64,
    pub letter_spacing: f64,
    pub advance: f64,
    pub ink_left: f64,
    pub ink_top: f64,
    pub ink_right: f64,
    pub ink_bottom: f64,
    pub top: f64,
    pub bottom: f64,
}

/// The platform's text sizes, told in batches ([scene_build] answers what it lacks): a callback a text would cross
/// the binding per text.
#[derive(uniffi::Object)]
pub struct SceneMeasurer(Sizes);

#[uniffi::export]
impl SceneMeasurer {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(SceneMeasurer(Sizes::default()))
    }

    pub fn tell(&self, sizes: Vec<SceneSize>) {
        calm(
            || {},
            || {
                self.0.tell(sizes.into_iter().map(|s| {
                    let m = TextMetrics {
                        advance: s.advance,
                        ink: Rect::new(s.ink_left, s.ink_top, s.ink_right, s.ink_bottom),
                        top: s.top,
                        bottom: s.bottom,
                    };
                    ((s.text, s.font, s.weight, s.size, s.letter_spacing), m)
                }));
            },
        )
    }
}

fn said(payload: &(dyn Any + Send)) -> String {
    match (payload.downcast_ref::<&str>(), payload.downcast_ref::<String>()) {
        (Some(s), _) => s.to_string(),
        (_, Some(s)) => s.clone(),
        _ => "a panic".to_string(),
    }
}

/// The scene of [layout] in [theme] for [env] (env_json's) as bytes, the encoding Android's SceneBytes reads: tag 0
/// and the scene, 1 and the problems that refused it, 2 and the texts [measurer] is to be told before asking again.
#[uniffi::export]
pub fn scene_build(
    theme: Arc<SceneTheme>,
    layout: Arc<SceneLayout>,
    env: String,
    measurer: Arc<SceneMeasurer>,
) -> Vec<u8> {
    wire::build(&theme.0, &layout.0, &env, &measurer.0, &said)
}

/// The key preview bubble of [text] over a key [key_width] wide ([size]: the text's px, none for a symbol's), as
/// [scene_build]'s bytes with the answer's own tag first (0: a scene).
#[uniffi::export]
pub fn scene_preview(
    theme: Arc<SceneTheme>,
    env: String,
    measurer: Arc<SceneMeasurer>,
    text: String,
    key_width: f64,
    size: Option<f64>,
) -> Vec<u8> {
    wire::popup(&theme.0, &env, &measurer.0, PopupAsk::Preview { text, key_width, size }, &said)
}

/// [scene_preview] of what a swipe or a long press gives: words fitted (`preview_label`), a character large.
#[uniffi::export]
pub fn scene_preview_words(
    theme: Arc<SceneTheme>,
    env: String,
    measurer: Arc<SceneMeasurer>,
    text: String,
    key_width: f64,
) -> Vec<u8> {
    wire::popup(&theme.0, &env, &measurer.0, preview_label::ask(text, key_width), &said)
}

/// A popup coming (faded in, from [scale] of its size and [rise_dp] below its place) or going (faded out alone).
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct PopupMove {
    pub ms: i32,
    pub scale: f32,
    pub rise_dp: f32,
    /// A cubic Bézier's two points.
    pub curve: Vec<f32>,
}

impl From<Move> for PopupMove {
    fn from(m: Move) -> Self {
        PopupMove { ms: m.ms, scale: m.scale, rise_dp: m.rise_dp, curve: m.curve.to_vec() }
    }
}

/// None: at once.
#[derive(uniffi::Record, Clone, Debug, Default, PartialEq)]
pub struct PopupMoves {
    pub coming: Option<PopupMove>,
    pub going: Option<PopupMove>,
}

/// How [widget] (`preview`, one [since_ms] after the last; `popup`, `menu`) comes and goes (the board's `popup_motion`):
/// the theme's way where [themes] lets it play, else the app's own unless [still].
#[uniffi::export]
pub fn popup_moves(
    theme: Arc<SceneTheme>,
    env: String,
    widget: String,
    since_ms: i64,
    themes: bool,
    still: bool,
) -> PopupMoves {
    calm(PopupMoves::default, || {
        let Some(popup) = Popup::of(&widget) else { return PopupMoves::default() };
        let motion = themes.then(|| wire::popup_motion(&theme.0, &env, &widget, &said)).flatten();
        let settings = Settings { disabled: still, ..Settings::default() };
        let m = popup_motion::shown(popup, motion.as_ref(), since_ms, &settings);
        PopupMoves { coming: m.coming.map(Into::into), going: m.going.map(Into::into) }
    })
}

/// A key's bubble shown [since_ms] ago whose key lifts: how long it stays still, 0 for gone now.
#[uniffi::export]
pub fn bubble_stays(since_ms: i64) -> i64 {
    preview_left(since_ms).unwrap_or(0)
}

/// A menu's cells' width, height and text size (2: numbers), each cell its label and what it does (`finger_menu::cell`).
#[uniffi::export]
pub fn scene_menu_keys(
    theme: Arc<SceneTheme>,
    env: String,
    measurer: Arc<SceneMeasurer>,
    labels: Vec<String>,
    commits: Vec<String>,
) -> Vec<u8> {
    wire::popup(&theme.0, &env, &measurer.0, PopupAsk::MenuKeys { cells: cells(labels, &commits) }, &said)
}

/// A menu's cells in one row, as [scene_menu_keys] measured them: [order] the labels' indices, the [disabled] faded.
#[uniffi::export]
#[allow(clippy::too_many_arguments)]
pub fn scene_menu(
    theme: Arc<SceneTheme>,
    env: String,
    measurer: Arc<SceneMeasurer>,
    labels: Vec<String>,
    commits: Vec<String>,
    order: Vec<i32>,
    selected: i32,
    disabled: Vec<i32>,
) -> Vec<u8> {
    let ask = PopupAsk::Menu { cells: cells(labels, &commits), order, selected, disabled };
    wire::popup(&theme.0, &env, &measurer.0, ask, &said)
}

/// A long press's keys' width, height and text size (2: numbers) for [labels] in [columns], within [room] px.
#[uniffi::export]
#[allow(clippy::too_many_arguments)]
pub fn scene_popup_keys(
    theme: Arc<SceneTheme>,
    env: String,
    measurer: Arc<SceneMeasurer>,
    labels: Vec<String>,
    columns: i32,
    room: Option<f64>,
    min_width: f64,
    height: f64,
) -> Vec<u8> {
    let ask = PopupAsk::Keys { labels, columns, room, min_width, height };
    wire::popup(&theme.0, &env, &measurer.0, ask, &said)
}

/// A long press's keys: [rows] bottom first, each the labels' indices by column (-1: none), [selected] in focus.
#[uniffi::export]
#[allow(clippy::too_many_arguments)]
pub fn scene_popup(
    theme: Arc<SceneTheme>,
    env: String,
    measurer: Arc<SceneMeasurer>,
    labels: Vec<String>,
    rows: Vec<Vec<i32>>,
    width: f64,
    height: f64,
    size: f64,
    selected: i32,
) -> Vec<u8> {
    let ask = PopupAsk::Popup { labels, rows, width, height, size, selected };
    wire::popup(&theme.0, &env, &measurer.0, ask, &said)
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_scene::built_in;
    use youmo_scene::engine::measure::{FixedMeasurer, TextMeasurer};

    const ENV: &str = r#"{"width":1170.0,"height":780.0,"density":3.0}"#;

    #[test]
    fn typed_names_a_table_and_any_shuangpin_and_only_the_fields_a_theme_selects() {
        assert_eq!(
            scene_typed("engine-wubi".into(), Some("password".into())),
            ["im=table", "im=wubi", "field=password"]
        );
        assert_eq!(scene_typed("engine-shuangpin#keys18".into(), Some("text".into())), ["im=shuangpin"]);
        assert_eq!(scene_typed("keyboard-us".into(), None), ["im=english"]);
    }

    fn i32_(b: &mut &[u8]) -> i32 {
        let v = i32::from_le_bytes(b[..4].try_into().unwrap());
        *b = &b[4..];
        v
    }

    /// The texts a tag-2 answer asks for, measured by the fixed measurer, as Swift would tell them.
    fn measured(out: &[u8]) -> Vec<SceneSize> {
        let mut b = &out[2..];
        let n = i32_(&mut b);
        let mut sizes = Vec::new();
        for _ in 0..n {
            let mut s = || {
                let k = i32_(&mut b) as usize;
                let v = String::from_utf8(b[..k].to_vec()).unwrap();
                b = &b[k..];
                v
            };
            let (text, font) = (s(), s());
            let weight = i32_(&mut b);
            let size = f64::from_le_bytes(b[..8].try_into().unwrap());
            let ls = f64::from_le_bytes(b[8..16].try_into().unwrap());
            b = &b[16..];
            let x = FixedMeasurer.measure_spaced(&text, &font, weight, size, ls);
            sizes.push(SceneSize {
                text,
                font,
                weight,
                size,
                letter_spacing: ls,
                advance: x.advance,
                ink_left: x.ink.left,
                ink_top: x.ink.top,
                ink_right: x.ink.right,
                ink_bottom: x.ink.bottom,
                top: x.top,
                bottom: x.bottom,
            });
        }
        assert!(b.is_empty());
        sizes
    }

    #[test]
    fn a_preview_is_a_popup_scene_once_its_sizes_are_told() {
        let t = SceneTheme::new(built_in::theme("pixel").unwrap().into(), false, HashMap::new(), HashMap::new(), None);
        let m = SceneMeasurer::new();
        let ask = || scene_preview(t.clone(), ENV.into(), m.clone(), "q".into(), 100.0, None);
        let mut out = ask();
        while out[..2] == [wire::FORMAT, 2] {
            m.tell(measured(&out));
            out = ask();
        }
        // tag 0, then the answer's own: 0, a scene
        assert_eq!(out[..3], [wire::FORMAT, 0, 0]);
    }

    #[test]
    fn the_letters_keys_have_their_long_press_lists() {
        let l = SceneLayout::new(built_in::layout("qwerty").unwrap().into(), HashMap::new());
        let lists = l.key_lists(false, false, false);
        let q = lists.iter().find(|k| k.name == "full/q").expect("q's list");
        assert!(!q.items.is_empty());
        assert_eq!(q.items.len(), q.commits.len());
        // 微软's ing has no key in halves: L's list presses it
        let ing = |split| {
            let l = l.key_lists(false, true, split).into_iter().find(|k| k.name == "full/l").expect("l's list");
            l.commits[l.items.iter().position(|i| i == ";").expect("its ;")].clone()
        };
        assert_eq!(("key", "action:shortcut:press_u003b"), (&*ing(false), &*ing(true)));
        let two = || vec![true, true, false, false];
        let marks = l.marks(HashMap::new(), String::new(), String::new(), 0, false, two(), vec![]).unwrap();
        assert!(marks.contains("\"full/q:up\": {\"symbol\": \"1\"}"), "{marks}");
        let chinese = l
            .marks(
                HashMap::from([("?".to_string(), "？".to_string())]),
                String::new(),
                String::new(),
                0,
                false,
                two(),
                vec![],
            )
            .unwrap();
        assert!(chinese.contains("\"full/v:up\": {\"symbol\": \"？\"}"), "{chinese}");
        assert!(!marks.contains(":left") && marks.contains("\"leftOn\": false"), "{marks}");
    }

    #[test]
    fn a_character_keys_sides_are_marked_where_on_and_read_by_the_env() {
        let l = SceneLayout::new(built_in::layout("qwerty").unwrap().into(), HashMap::new());
        use youmo_board::swipe_slots::{SwipeSlot, SwipeSlots, Way};
        let mut slots = SwipeSlots::parse("");
        slots.set_way("full/q", Way::Left, SwipeSlot::text("左".into(), false, None));
        let swipes = slots.serialize();
        let at = vec!["TopLeft".to_string(), "Left".to_string(), "Right".to_string(), "Top".to_string()];
        let marks =
            l.marks(HashMap::new(), swipes, String::new(), 0, false, vec![true, false, true, true], at).unwrap();
        assert!(marks.contains("\"full/q:left\": {\"text\": \"左\""), "{marks}");
        assert!(marks.contains("\"full/q:right\": {}") && !marks.contains("fn/space:left"), "{marks}");
        assert!(marks.contains("\"user\": [\"full/q:left\"]"), "{marks}");
        let env = format!("{{\"width\": 400, \"height\": 300, \"density\": 2, \"marks\": {marks}}}");
        let value = match youmo_scene::json::env_json::read(&env) {
            youmo_scene::parsed::Parsed::Ok { value, .. } => value,
            youmo_scene::parsed::Parsed::Failed(p) => panic!("{p:?}"),
        };
        let m = &value.marks;
        assert_eq!((m.left_on, m.right_on, m.down_on), (true, true, false));
        use youmo_scene::rules::key_marks::At;
        assert_eq!((m.up_at, m.left_at, m.right_at), (At::TopLeft, At::Right, At::Top));
    }

    #[test]
    fn a_build_told_its_sizes_in_batches_is_the_wire_scene() {
        let pixel = built_in::theme("pixel").unwrap();
        let qwerty = built_in::layout("qwerty").unwrap();
        let t = SceneTheme::new(pixel.into(), true, HashMap::new(), HashMap::new(), None);
        let l = SceneLayout::new(qwerty.into(), HashMap::new());
        let m = SceneMeasurer::new();
        let mut told = Vec::new();
        let mut out = scene_build(t.clone(), l.clone(), ENV.into(), m.clone());
        let mut rounds = 0;
        while out[..2] == [wire::FORMAT, 2] {
            let batch = measured(&out);
            told.extend(batch.iter().map(|s| (s.text.clone(), s.font.clone(), s.weight, s.size, s.letter_spacing)));
            m.tell(batch);
            out = scene_build(t.clone(), l.clone(), ENV.into(), m.clone());
            rounds += 1;
            assert!(rounds < 8, "{rounds} rounds");
        }
        assert!(rounds >= 1);
        assert_eq!(out[..2], [wire::FORMAT, 0]);

        let wt = ThemeText::new(pixel.into(), true, SystemColors { light: Vec::new(), dark: Vec::new() }, None);
        let ws = Sizes::default();
        ws.tell(told.into_iter().map(|(text, font, w, size, ls)| {
            let x = FixedMeasurer.measure_spaced(&text, &font, w, size, ls);
            ((text, font, w, size, ls), x)
        }));
        assert_eq!(wire::build(&wt, &l.0, ENV, &ws, &|_| String::new()), out);
    }

    /// Android's App themes written as packs may have more styles than a theme made by hand.
    #[test]
    fn a_pack_of_more_styles_than_a_hand_made_theme_draws() {
        let more = "<style select=\"*/q\" weight=\"700\"/>".repeat(1001);
        let text = built_in::theme("pixel").unwrap().replace("</theme>", &format!("{more}</theme>"));
        let t = SceneTheme::new(text, false, HashMap::new(), HashMap::new(), None);
        let l = SceneLayout::new(built_in::layout("qwerty").unwrap().into(), HashMap::new());
        let m = SceneMeasurer::new();
        let mut out = scene_build(t.clone(), l.clone(), ENV.into(), m.clone());
        while out[..2] == [wire::FORMAT, 2] {
            m.tell(measured(&out));
            out = scene_build(t.clone(), l.clone(), ENV.into(), m.clone());
        }
        assert_eq!(out[..3], [wire::FORMAT, 0, 0]);
    }

    #[test]
    fn colors_are_the_themes_for_light_or_dark() {
        let pixel: String = built_in::theme("pixel").unwrap().into();
        let light = SceneTheme::new(pixel.clone(), false, HashMap::new(), HashMap::new(), None);
        let dark = SceneTheme::new(pixel, true, HashMap::new(), HashMap::new(), None);
        assert_eq!(light.colors().get("bar"), Some(&0xFFEEEEEE));
        assert_eq!(dark.colors().get("bar"), Some(&0xFF373737));
    }

    #[test]
    fn the_bar_lets_the_keyboard_show_through_unless_filled() {
        let pixel: String = built_in::theme("pixel").unwrap().into();
        let bar = |text: String, dark: bool, scenes: &[&str]| {
            let t = SceneTheme::new(text, dark, HashMap::new(), HashMap::new(), None);
            t.bar_base(scenes.iter().map(|s| s.to_string()).collect())
        };
        assert_eq!(bar(pixel.clone(), false, &[]), None);
        let styled = pixel.replacen(
            "<style select=\"bar\" fill=\"transparent\"/>",
            "<style select=\"bar\" fill=\"transparent\"/>\n  <style select=\"@dark bar\" fill=\"#ff010203\"/>\n  <style select=\"@landscape bar\" fill=\"#ff040506\"/>",
            1,
        );
        let solid = |c| Some(SceneBarBase { picture: false, color: c, blur_dp: 0.0, brightness: 0.0, over: None });
        assert_eq!(bar(styled.clone(), true, &[]), solid(0xff010203));
        assert_eq!(bar(styled, false, &["landscape"]), solid(0xff040506));
        let picture = pixel
            .replacen(
                "<style",
                "<picture src=\"b.png\" blur=\"4dp\" brightness=\"80%\"><cut orientation=\"portrait\" file=\"p.png\"/></picture>\n  <style",
                1,
            )
            .replacen("<style select=\"bar\" fill=\"transparent\"/>", "<style select=\"bar\" fill=\"picture\"/>", 1);
        let b = bar(picture, false, &[]).unwrap();
        assert!(b.picture && b.blur_dp == 4.0 && b.brightness == 80.0 && b.over.is_none(), "{b:?}");
    }

    #[test]
    fn fonts_and_icons_are_the_themes_files_in_its_directory() {
        let pixel: String = built_in::theme("pixel").unwrap().into();
        let text = pixel.replacen("<style", "<font name=\"z\" src=\"z.ttf\"/>\n  <style", 1).replacen(
            "</theme>",
            "<icon name=\"backspace\" src=\"b.png\"/>\n</theme>",
            1,
        );
        let t = SceneTheme::new(text, false, HashMap::new(), HashMap::new(), Some("/d/".into()));
        assert_eq!(t.fonts(), HashMap::from([("z".to_string(), "/d/z.ttf".to_string())]));
        assert_eq!(t.icons(), HashMap::from([("backspace".to_string(), "/d/b.png".to_string())]));
        let none = SceneTheme::new("<x/>".into(), false, HashMap::new(), HashMap::new(), None);
        assert!(none.fonts().is_empty() && none.icons().is_empty());
    }

    #[test]
    fn the_picture_is_its_cuts_in_the_themes_directory() {
        let pixel: String = built_in::theme("pixel").unwrap().into();
        let text = pixel.replacen(
            "<style",
            "<picture src=\"b.png\" blur=\"4dp\" brightness=\"80%\"><cut orientation=\"portrait\" file=\"p.png\"/></picture>\n  <style",
            1,
        );
        let t = SceneTheme::new(text, false, HashMap::new(), HashMap::new(), Some("/d/".into()));
        let want = ScenePicture { portrait: Some("/d/p.png".into()), landscape: None, blur_dp: 4.0, brightness: 80.0 };
        assert_eq!(t.picture(), Some(want));
        assert_eq!(SceneTheme::new(pixel, false, HashMap::new(), HashMap::new(), None).picture(), None);
    }

    #[test]
    fn an_svg_icon_is_its_view_box_and_paths() {
        let text = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="2 4 20 10">
            <path d="M2 4h20v10z" fill="#ff0000" fill-rule="evenodd" opacity="0.5"/><path d="M3 5L4 6Z"/></svg>"##;
        let s = scene_svg(text.into()).unwrap();
        assert_eq!((s.width, s.height, s.x, s.y), (20.0, 10.0, 2.0, 4.0));
        let first = SvgPathPart { d: "M2 4L22 4L22 14Z".into(), color: Some(0xFFFF0000), even_odd: true, alpha: 0.5 };
        assert_eq!(s.paths[0], first);
        assert_eq!(s.paths[1], SvgPathPart { d: "M3 5L4 6Z".into(), color: None, even_odd: false, alpha: 1.0 });
        assert!(scene_svg("<svg><circle r=\"1\"/></svg>".into()).is_none());
    }

    #[test]
    fn a_refused_layout_answers_its_problems() {
        let t = SceneTheme::new(built_in::theme("pixel").unwrap().into(), false, HashMap::new(), HashMap::new(), None);
        let l = SceneLayout::new("<keyboard/>".into(), HashMap::new());
        assert_eq!(scene_build(t, l, ENV.into(), SceneMeasurer::new())[..2], [wire::FORMAT, 1]);
    }
}

/// A theme's `@im=` and `@field=` scenes for the input method in use and the field (env_json's `typed`), as Android's
/// keyboard has them: a table's name and every 双拼 scheme too, where `input.ime` says only the keyboard's kind.
#[uniffi::export]
pub fn scene_typed(unique_name: String, field: Option<String>) -> Vec<String> {
    calm(Vec::new, || {
        let field = field.filter(|f| youmo_scene::theme::selector::FIELDS.contains(&f.as_str()));
        youmo_board::scene_typing::scenes(Some(&unique_name), field.as_deref())
    })
}

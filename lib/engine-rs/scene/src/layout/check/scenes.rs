//! The scenes a layout is checked in (screens, input methods, fields) and what goes wrong on them: only an import and a
//! save draw them, not a keyboard reading a stored layout.
use super::super::model::*;
use super::super::reader;
use super::sight::SUPPLEMENTARY;
use super::{BACKSPACE_TOP, EXPANDED_BOTTOM, EXPANDED_SIDE, Finding, ROW_WIDE, features, found};
use crate::engine::env::{Env, Input, Texts};
use crate::engine::expand::{self, ExpandedKey, Item};
use crate::engine::measure::{FixedMeasurer, Material};
use crate::engine::place;
use crate::engine::scene_builder::{SceneBuilder, scroll_category};
use crate::keys::scroll_defaults::{self, ScrollItem};
use crate::kt::{OMap, len16, oget};
use crate::rules::screen_shape;
use crate::theme::model::Theme;
use std::collections::HashSet;
use std::rc::Rc;

pub(super) struct Shown {
    pub(super) errors: Vec<Finding>,
    pub(super) pad_needs: OMap<String, Vec<String>>,
    pub(super) pad_lacks: Vec<Finding>,
    pub(super) blank: Vec<Finding>,
    pub(super) bottom_left: Option<Finding>,
    pub(super) tight: Vec<Finding>,
    pub(super) wide: Vec<Finding>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    pub width_dp: i32,
    pub turned: bool,
    pub tall_dp: i32,
}

impl Screen {
    pub fn large(&self) -> bool {
        crate::rules::screen_shape::large_short_side(self.width_dp, self.tall_dp)
    }
}

pub const SCREENS: [Screen; 5] = [
    Screen { width_dp: 360, turned: false, tall_dp: 780 },
    Screen { width_dp: 412, turned: false, tall_dp: 915 },
    Screen { width_dp: 800, turned: true, tall_dp: 360 },
    Screen { width_dp: 600, turned: false, tall_dp: 841 },
    Screen { width_dp: 344, turned: false, tall_dp: 882 },
];

/// The numbers are the board's (`keyboard_sizes`), which this crate cannot read: board's keyboard_sizes_parity test keeps
/// them in step, engine-binding's LayoutCheckHeightsTest the Kotlin ones.
pub fn keys_dp(s: &Screen, compact: bool) -> i32 {
    if !screen_shape::landscape(s.turned, s.width_dp) {
        s.tall_dp * (if compact { COMPACT_PERCENT } else { NORMAL_PERCENT }) / PERCENT
    } else {
        ROWS * if s.large() {
            if compact { LARGE_COMPACT_ROW_DP } else { LARGE_ROW_DP }
        } else if compact {
            COMPACT_ROW_DP
        } else {
            ROW_DP
        }
    }
}

/// The lowest the keys may get turned (KeyboardHeightCap): checked here too, so marks are seen at a small phone's height.
pub const LOWEST_DP: i32 = 4 * 36;

const NORMAL_PERCENT: i32 = 30;
const COMPACT_PERCENT: i32 = 20;
const PERCENT: i32 = 100;
const ROWS: i32 = 4;
const ROW_DP: i32 = 48;
const COMPACT_ROW_DP: i32 = 34;
const LARGE_ROW_DP: i32 = 56;
const LARGE_COMPACT_ROW_DP: i32 = 48;

const DENSITY: f64 = 2.625;

pub struct Scene {
    pub name: String,
    pub env: Env,
}

/// Every [SCREENS] × normal and compact (× split), every field, 地球键 on and off, each of [ims] with and without
/// composing; a number board per pad.
pub fn scenes(layout: &Layout, ims: &[String], pads: &[String]) -> Vec<Scene> {
    let mut out = Vec::new();
    let splits: &[bool] = if layout.on_split == OnSplit::Split { &[false, true] } else { &[false] };
    let pad_inputs: Vec<(String, Input)> =
        pads.iter().map(|p| (p.clone(), Input { pad: Some(p.clone()), ..Input::default() })).collect();
    let first = pad_inputs.first().map(|(_, i)| i.clone()).unwrap_or_default();
    // only the side column is ever drawn with it on, and in every form the app draws the column in
    let backspace_top = layout.family == EXPANDED_SIDE && features(layout).contains(&BACKSPACE_TOP);
    // the bar while typing as the app draws it for each kind of input method: pinyin's tones or strokes with the key
    // between, either list; a table's strokes; 笔画's none
    let bar = layout.family == EXPANDED_BOTTOM;
    let mut form = |name: String, at: &dyn Fn(Input) -> Env| {
        out.push(Scene { name: name.clone(), env: at(first.clone()) });
        if backspace_top {
            out.push(Scene {
                name: format!("{name} backspace-top"),
                env: at(Input { under_backspace_on_top: true, ..first.clone() }),
            });
        }
        if bar {
            let forms = [
                ("tones", true, true, true, false),
                ("strokes", true, true, false, true),
                ("table", false, true, false, false),
                ("stroke", false, false, false, true),
            ];
            for (n, kinds, strokes, tones, singles) in forms {
                out.push(Scene {
                    name: format!("{name} {n}"),
                    env: at(Input {
                        composing: true,
                        filter_kinds: kinds,
                        filter_strokes: strokes,
                        filter_tones: tones,
                        filter_singles: singles,
                        ..first.clone()
                    }),
                });
            }
        }
    };
    for s in &SCREENS {
        for compact in [false, true] {
            for &split in splits {
                let name = format!(
                    "{}dp{}{}{}",
                    s.width_dp,
                    if s.turned { " turned" } else { "" },
                    if compact { " compact" } else { "" },
                    if split { " split" } else { "" }
                );
                form(name, &|i| env(s, compact, split, i, keys_dp(s, compact)));
            }
        }
    }
    for s in SCREENS.iter().filter(|s| s.turned) {
        form(format!("{}dp turned {LOWEST_DP}dp", s.width_dp), &|i| env(s, false, false, i, LOWEST_DP));
    }
    let s = &SCREENS[0];
    let inputs: Vec<(String, Input)> = if !pads.is_empty() {
        pad_inputs.into_iter().skip(1).map(|(pad, input)| (format!("pad={pad}"), input)).collect()
    } else {
        let mut v = Vec::new();
        for (name, input) in im_inputs(ims) {
            for field in FIELDS {
                for lang in [true, false] {
                    for composing in [false, true] {
                        let n = format!(
                            "{name} field={field}{}{}",
                            if lang { "" } else { " no-lang-key" },
                            if composing { " composing" } else { "" }
                        );
                        v.push((n, Input { field: Some(field.into()), lang_key: lang, composing, ..input.clone() }));
                    }
                }
            }
        }
        v
    };
    for (name, input) in inputs {
        out.push(Scene {
            name: format!("{}dp {name}", s.width_dp),
            env: env(s, false, false, input, keys_dp(s, false)),
        });
    }
    out
}

const FIELDS: [&str; 3] = ["text", "url", "email"];

fn im_inputs(ims: &[String]) -> Vec<(String, Input)> {
    let ime = |name: &str| Input { ime: Some(name.into()), ..Input::default() };
    let mut out = Vec::new();
    for im in ims {
        match im.as_str() {
            "shuangpin" => {
                let sp = |scheme: &str, types: &[&str]| Input {
                    scheme: Some(scheme.into()),
                    scheme_types: types.iter().map(|t| t.to_string()).collect(),
                    ..ime("shuangpin")
                };
                out.push(("shuangpin".to_string(), sp("Ziranma", &[])));
                out.push(("shuangpin(Xiaohe)".to_string(), sp("Xiaohe", &[])));
                out.push(("shuangpin(MS)".to_string(), sp("MS", &["semicolon"])));
            }
            "table" => {
                out.push(("table".to_string(), Input { table: Some("wbx".into()), roots: true, ..ime("table") }));
                out.push((
                    "table(star)".to_string(),
                    Input {
                        table: Some("cangjie".into()),
                        table_extra: Some("star".into()),
                        table_look_up: true,
                        ..ime("table")
                    },
                ));
            }
            _ => out.push((im.clone(), ime(im))),
        }
    }
    if out.is_empty() {
        out.push((String::new(), Input::default()));
    }
    out
}

/// A phone's upright board with a table on: as it is, and with either key a table's codes may need beside the letters.
pub(crate) fn table_envs() -> Vec<Env> {
    let input = |extra: Option<&str>| Input {
        ime: Some("table".into()),
        table: Some("wbx".into()),
        table_extra: extra.map(str::to_string),
        ..Input::default()
    };
    let s = &SCREENS[0];
    [None, Some("semicolon"), Some("star")].map(|e| env(s, false, false, input(e), keys_dp(s, false))).into()
}

fn env(s: &Screen, compact: bool, split: bool, input: Input, height_dp: i32) -> Env {
    let mut e = Env::new(f64::from(s.width_dp) * DENSITY, f64::from(height_dp) * DENSITY, DENSITY);
    e.landscape = screen_shape::landscape(s.turned, s.width_dp);
    e.compact = compact;
    e.split = split;
    e.input = input;
    e.texts = Texts { ime_name: "拼音".into(), return_label: "换行".into(), ..Texts::default() };
    e
}

pub(crate) fn plain_theme() -> Rc<Theme> {
    Rc::new(Theme {
        name: "check".into(),
        dark: false,
        version: "1".into(),
        colors: Vec::new(),
        styles: Rc::new(Vec::new()),
        fonts: Vec::new(),
        icons: Vec::new(),
        picture: None,
        variants: (true, false),
        base_colors: Vec::new(),
        dark_colors: None,
        meta: None,
        system_colors: Default::default(),
        sound_files: Vec::new(),
        key_sounds: Default::default(),
        dark_picture: None,
        tinted_icons: Vec::new(),
        pet: None,
    })
}

pub(super) fn shown(layout: &Layout, fragments: &OMap<String, Fragment>, scenes: &[Scene]) -> Shown {
    let mut errors: OMap<(i32, String), Finding> = Vec::new();
    let mut blank: OMap<i32, Finding> = Vec::new();
    let mut pad_needs: OMap<String, Vec<String>> = Vec::new();
    let mut pad_lacks = Vec::new();
    let mut bottom_left: Option<Finding> = None;
    let mut tight: OMap<i32, Finding> = Vec::new();
    let mut wide: OMap<i32, Finding> = Vec::new();
    let theme = plain_theme();
    let asks = expand::Asks::new(layout, fragments);
    let mut seen: Vec<(Vec<bool>, Env)> = Vec::new();
    for scene in scenes {
        // drawn once for every input that shows the same keys at the same size: beside the rows, the drawing reads none of
        // the input where the theme has no styles. A pad is told of by name, so each is looked at
        let new_pad = scene.env.input.pad.as_ref().is_some_and(|p| oget(&pad_needs, p.as_str()).is_none());
        let board = (asks.of(&scene.env), Env { input: Input::default(), ..scene.env.clone() });
        if !new_pad && seen.contains(&board) {
            continue;
        }
        seen.push(board);
        let rows = expand::rows(layout, fragments, &scene.env, None);
        let built = SceneBuilder::new(theme.clone(), &scene.env, &FixedMeasurer, &Material, None)
            .build_of(layout, fragments, &rows);
        for p in built.problems() {
            let k = (p.line, p.message.clone());
            if oget(&errors, &k).is_none() {
                errors.push((k, found(p.line, "scene", &[&scene.name, &p.message])));
            }
        }
        for w in built.value().iter().flat_map(|s| &s.warnings).filter(|w| w.message.starts_with(place::WIDE)) {
            if oget(&wide, &w.line).is_none() {
                let units: Vec<&str> = w.message.split(' ').filter(|t| t.parse::<f64>().is_ok()).collect();
                wide.push((w.line, found(w.line, ROW_WIDE, &units)));
            }
        }
        let Some(rows) = rows.or_null() else { continue };
        let items = || rows.iter().flat_map(|r| &r.items);
        let keys: Vec<&ExpandedKey> = items()
            .filter_map(|i| match i {
                Item::Key(k) => Some(k.as_ref()),
                _ => None,
            })
            .collect();
        let scrolls: Vec<&Slot> = items()
            .filter_map(|i| match i {
                Item::Slot(s) if s.kind == reader::SCROLL => Some(s),
                _ => None,
            })
            .collect();
        if let Some(scene_built) = built.value() {
            for (node, slot) in scene_built.slots.iter().filter(|n| n.kind == reader::SCROLL).zip(&scrolls) {
                let along =
                    if node.direction == Direction::Vertical { node.bounds.height() } else { node.bounds.width() };
                if along / f64::from(node.show) / scene.env.density < SCROLL_ITEM_DP
                    && oget(&tight, &slot.line).is_none()
                {
                    tight.push((slot.line, found(slot.line, "scroll-tight", &[])));
                }
            }
        }
        // the space bar is its face (the symbols' is blank)
        for k in &keys {
            let empty = k.label.as_deref().is_none_or(|l| l.chars().all(crate::kt::is_whitespace));
            if empty
                && k.icon.is_none()
                && k.key.letters.is_none()
                && k.attrs.kind.as_deref() != Some("space")
                && oget(&blank, &k.key.line).is_none()
            {
                blank.push((k.key.line, found(k.key.line, "blank", &[&k.key.id, &scene.name])));
            }
        }
        if let Some(pad) = &scene.env.input.pad
            && oget(&pad_needs, pad.as_str()).is_none()
        {
            pad_needs.push((pad.clone(), pad_needs_of(&keys)));
            let column: Vec<String> = scrolls
                .iter()
                .filter_map(|slot| scroll_category(&scene.env, &slot.kind, slot.list.as_deref()))
                .filter_map(|c| scroll_defaults::of(&c))
                .flatten()
                .filter_map(|i| match i {
                    ScrollItem::Text { text, .. } | ScrollItem::Variables(text) => Some(text),
                    ScrollItem::Command(_) => None,
                })
                .collect();
            pad_lacks.extend(pad_lacks_of(pad, &keys, &column));
        }
        if bottom_left.is_none() && (layout.family == "number" || layout.family == "symbols") {
            let last: &[Item] = rows.last().map_or(&[], |r| &r.items);
            bottom_left = bottom_left_of(&layout.family, last);
        }
    }
    Shown {
        errors: errors.into_iter().map(|(_, f)| f).collect(),
        pad_needs,
        pad_lacks,
        blank: blank.into_iter().map(|(_, f)| f).collect(),
        bottom_left,
        tight: tight.into_iter().map(|(_, f)| f).collect(),
        wide: wide.into_iter().map(|(_, f)| f).collect(),
    }
}

fn send_of(k: &ExpandedKey) -> Option<&str> {
    oget(&k.attrs.actions, "send").map(String::as_str)
}

// what every number field needs of its pad: the digits by what they type, ⌫, Return, 返回
fn pad_needs_of(keys: &[&ExpandedKey]) -> Vec<String> {
    let types: HashSet<String> = keys.iter().filter_map(|k| typed(send_of(k))).collect();
    let roles: HashSet<&str> = keys.iter().filter_map(|k| k.attrs.role.as_deref()).collect();
    (0..=9)
        .map(|d| d.to_string())
        .filter(|d| !types.contains(d))
        .chain(["backspace", "enter", "back"].into_iter().filter(|r| !roles.contains(r)).map(str::to_string))
        .collect()
}

// the lowest compact landscape keyboard gives the built-in columns about 25 dp an item
const SCROLL_ITEM_DP: f64 = 20.0;

// the full pad's `-` and `.`, as every number field has it; [column]: what the scroll columns show there by default,
// which the user may change
fn pad_lacks_of(pad: &str, keys: &[&ExpandedKey], column: &[String]) -> Option<Finding> {
    let mut types: HashSet<String> = keys.iter().filter_map(|k| typed(send_of(k))).collect();
    types.extend(column.iter().cloned());
    let wanted: &[&str] = if pad == "full" { &["-", "."] } else { &[] };
    let told: Vec<&str> = wanted.iter().copied().filter(|t| !types.contains(*t)).collect();
    (!told.is_empty()).then(|| found(0, "pad-lacks", &[pad, &told.join(" ")]))
}

/// What a key's tap types, where that is text.
pub(crate) fn typed(send: Option<&str>) -> Option<String> {
    let send = send?;
    if let Some(k) = send.strip_prefix("sym:KP_") {
        return keypad(k).map(str::to_string);
    }
    if send == "sym:space" {
        return Some(" ".into());
    }
    if let Some(s) = send.strip_prefix("sym:") {
        return (len16(s) == 1).then(|| s.to_string());
    }
    if let Some(s) = send.strip_prefix("keypad:") {
        return Some(s.into());
    }
    if let Some(t) = send.strip_prefix("action:tone-") {
        return TONES.iter().find(|(n, _)| *n == t).map(|(_, m)| m.to_string());
    }
    if let Some(s) = send.strip_prefix("commit:") {
        return Some(s.into());
    }
    if send.starts_with("code:") {
        return reader::code_point(send).filter(|&cp| cp < SUPPLEMENTARY).and_then(char::from_u32).map(String::from);
    }
    if send.contains(':') && len16(send) > 1 {
        return None;
    }
    (send.chars().count() == 1).then(|| send.to_string())
}

const TONES: [(&str, &str); 5] = [("1", "ˉ"), ("2", "ˊ"), ("3", "ˇ"), ("4", "ˋ"), ("5", "˙")];

fn keypad(name: &str) -> Option<&'static str> {
    const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    const NAMED: [(&str, &str); 7] = [
        ("Decimal", "."),
        ("Subtract", "-"),
        ("Add", "+"),
        ("Multiply", "*"),
        ("Divide", "/"),
        ("Separator", ","),
        ("Equal", "="),
    ];
    DIGITS.iter().find(|d| **d == name).copied().or_else(|| NAMED.iter().find(|(n, _)| *n == name).map(|(_, t)| *t))
}

fn bottom_left_of(family: &str, items: &[Item]) -> Option<Finding> {
    let want: [&str; 2] = if family == "number" { ["symbols", "back"] } else { ["back", "numbers"] };
    let first: HashSet<Option<&str>> = items
        .iter()
        .take(2)
        .map(|i| match i {
            Item::Key(k) => k.attrs.role.as_deref(),
            _ => None,
        })
        .collect();
    let wanted: HashSet<Option<&str>> = want.iter().map(|w| Some(*w)).collect();
    (first != wanted).then(|| found(0, "bottom-left", &[&want.join(" ")]))
}

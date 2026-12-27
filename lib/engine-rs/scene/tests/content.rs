//! What a key's face draws and where, its marks as the settings and the room have them.
mod common;
use common::*;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use youmo_scene::engine::content::{
    DRAWN_TEXT, Measured, ROOTS_INSET_DP, ROOTS_LINES_SCALE, SHORTCUT_ICON_COMPACT_DP, SYMBOL_DP,
};
use youmo_scene::engine::drawn::to_ink;
use youmo_scene::engine::env::{Env, Input, MarkSettings};
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::engine::measure::{FixedMeasurer, IconSizes, Material, TextMeasurer, TextMetrics};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::kt::{OMap, oplus};
use youmo_scene::layout::reader::NAMESPACE;
use youmo_scene::rules::key_mark_yield::{MAX_CLASS_SHRINK, MIN_MARK_SCALE};
use youmo_scene::rules::key_marks::{self, At};
use youmo_scene::scene::{KeyNode, Op, Scene};
use youmo_scene::shape::{Rect, Shape};
use youmo_scene::theme::Theme;
use youmo_scene::theme::reader::theme_plain;

const D: f64 = DENSITY;
const SMALL_COMPACT_WIDTH: f64 = 990.0 * 2.625 / 2.75;
const MOVING_ICONS: [&str; 8] =
    ["delete-sweep", "restore", "select-all", "content-copy", "content-paste", "content-cut", "undo", "redo"];
const PLACES: [At; 6] = [At::TopRight, At::BottomRight, At::TopLeft, At::BottomLeft, At::Top, At::Bottom];

fn text<'a>(t: &'a [youmo_scene::scene::TextOp], s: &str) -> &'a youmo_scene::scene::TextOp {
    t.iter().find(|x| x.text == s).unwrap_or_else(|| panic!("no {s} in {t:?}"))
}

fn names_of(s: &Scene, id: &str) -> BTreeSet<String> {
    icon_boxes(s, id).into_iter().map(|x| x.0).collect()
}

fn set(v: &[&str]) -> BTreeSet<String> {
    v.iter().map(|x| x.to_string()).collect()
}

fn boxes(s: &Scene, id: &str) -> HashMap<String, Rect> {
    icon_boxes(s, id).into_iter().collect()
}

fn inks(s: &Scene, id: &str) -> HashMap<String, Rect> {
    icon_boxes(s, id).into_iter().map(|(n, b)| (n.clone(), ink(&n, &b))).collect()
}

fn marks_at(up: At, down: At) -> MarkSettings {
    MarkSettings { up_at: up, down_at: down, ..MarkSettings::default() }
}

/// A theme of material-light with [style] added.
fn styled(style: &str) -> Rc<Theme> {
    Rc::new(ok(theme_plain(&material_light_source().replace("</theme>", &format!("{style}\n</theme>")))))
}

fn qwerty_alts() -> OMap<String, String> {
    qwerty_readings().into_iter().map(|(k, v)| (k[5..].to_string(), v)).collect()
}

fn scene_on(e: &Env) -> Scene {
    scene(e, &material_light())
}

#[test]
fn a_letter_centred_by_its_ink_upright_by_the_fonts_extent_rule_b5() {
    let s = scene_on(&portrait());
    let t = texts(&s, "q");
    let q = text(&t, "q");
    let size = 23.0 * D;
    near(size, q.size, "");
    let f = face(&s, "q");
    near(f.center_x() - (0.6 * size - 0.1 * size) / 2.0 - 0.05 * size, q.x, "x");
    near(f.center_y() - (1.35 * size) / 2.0 + 1.05 * size, q.baseline, "baseline");
    assert_eq!(400, q.weight);
    assert_eq!(material_light().colors.iter().find(|c| c.0 == "keyText").unwrap().1, q.color);
}

#[test]
fn longer_text_is_centred_by_its_advance() {
    let s = scene_on(&portrait());
    let t = texts(&s, "space");
    assert_eq!(1, t.len());
    let size = 13.0 * D;
    near(size, t[0].size, "");
    near(face(&s, "space").center_x() - (2.0 * size).ceil() / 2.0, t[0].x, "");
    let numbers = texts(&s, "numbers");
    assert_eq!(1, numbers.len());
    assert_eq!(700, numbers[0].weight, "text-style=bold");
}

#[test]
fn the_symbol_in_its_corner_rule_b7() {
    let s = scene_on(&portrait());
    let t = texts(&s, "q");
    let one = text(&t, "1");
    let size = SYMBOL_DP * D;
    near(size, one.size, "");
    assert_eq!(700, one.weight);
    let f = face(&s, "q");
    let ink_right = one.x + 0.6 * 1.05 * size - 0.05 * size;
    near(f.right - 4.0 * D, ink_right, "right");
    near(f.top + 1.05 * size, one.baseline, "top");
    assert_eq!(material_light().colors.iter().find(|c| c.0 == "keyHint").unwrap().1, one.color);
}

fn assert_at(at: At, b: &Rect, f: &Rect, what: &str) {
    let x = (b.left + b.right) / 2.0 - (f.left + f.right) / 2.0;
    let y = (b.top + b.bottom) / 2.0 - (f.top + f.bottom) / 2.0;
    let (want_x, want_bottom) = match at {
        At::TopLeft => (-1.0, false),
        At::TopRight => (1.0, false),
        At::BottomLeft => (-1.0, true),
        At::BottomRight => (1.0, true),
        At::Top => (0.0, false),
        _ => (0.0, true),
    };
    assert_eq!(want_bottom, y > 0.0, "{what} at {at:?}, {b:?} in {f:?}");
    assert!(if want_x == 0.0 { x.abs() < 1.0 } else { x * want_x > 0.0 }, "{what} at {at:?}, {b:?} in {f:?}");
}

#[test]
fn a_function_keys_marks_each_where_its_ways_setting_says() {
    // a released build drew ⌫'s marks swapped: every 上滑 × 下滑, tall and low keys, flipped or not, the marks stay
    let mut seen: BTreeSet<(String, bool, String)> = BTreeSet::new();
    let forms = [("tall", portrait()), ("landscape", landscape()), ("compact", compact())];
    let all: Vec<At> = PLACES.iter().copied().chain([At::None]).collect();
    let combos: Vec<(At, At)> =
        all.iter().flat_map(|&u| all.iter().map(move |&d| (u, d))).filter(|(u, d)| u != d).collect();
    let flipped_preset: OMap<String, MarkContent> = preset_marks()
        .into_iter()
        .map(|(k, v)| {
            let k = if let Some(b) = k.strip_suffix(":up") {
                format!("{b}:down")
            } else {
                format!("{}:up", &k[..k.len() - 5])
            };
            (k, v)
        })
        .collect();
    for (form, base) in &forms {
        for &(up, down) in &combos {
            let low = *form != "tall";
            let shown = |at: At, other: At| -> At {
                if !low || !at.middle() {
                    at
                } else if other.middle() {
                    if at == At::Top { At::TopRight } else { At::BottomRight }
                } else {
                    *key_marks::low_order(at).iter().find(|x| **x != other).unwrap()
                }
            };
            let up_shown = shown(up, down);
            let down_shown = shown(down, up);
            let s = scene_on(&Env {
                marks: MarkSettings { up_at: up, down_at: down, shortcuts: preset_marks(), ..MarkSettings::default() },
                ..base.clone()
            });
            let flipped = scene_on(&Env {
                marks: MarkSettings {
                    up_at: down,
                    down_at: up,
                    first_up: false,
                    shortcuts: flipped_preset.clone(),
                    ..MarkSettings::default()
                },
                ..base.clone()
            });
            let f = face(&s, "backspace");
            let icons = boxes(&s, "backspace");
            assert_eq!(icons, boxes(&flipped, "backspace"), "{form} {up:?} {down:?}: 翻转 leaves them");
            for (name, at) in [("delete-sweep", up_shown), ("restore", down_shown)] {
                let b = icons.get(name);
                if at == At::None {
                    assert_eq!(None, b, "{form} {up:?} {down:?}: {name} not drawn");
                }
                assert!(at == At::None || b.is_some(), "{form} {up:?} {down:?}: {name} drawn at {at:?}");
                let Some(b) = b else { continue };
                assert_at(at, b, &f, &format!("{form} {up:?} {down:?}: {name}"));
                let way = if name == "delete-sweep" { up } else { down };
                seen.insert((form.to_string(), name == "delete-sweep", format!("{way:?}")));
            }
        }
    }
    let places: BTreeSet<String> = PLACES.iter().map(|p| format!("{p:?}")).collect();
    for (form, _) in &forms {
        for up_mark in [true, false] {
            let got: BTreeSet<String> =
                seen.iter().filter(|x| x.0 == *form && x.1 == up_mark).map(|x| x.2.clone()).collect();
            assert_eq!(places, got, "{form} {up_mark}: every place");
        }
    }
}

#[test]
fn the_shortcut_top_left_and_the_function_keys_up_and_down() {
    let s = scene_on(&portrait());
    let y = icon_boxes(&s, "y");
    assert_eq!(1, y.len());
    let (name, redo) = &y[0];
    assert_eq!("redo", name);
    let f = face(&s, "y");
    // as its ImageView was laid out: from the pixel its margins reach, whole pixels wide
    near((f.left + 3.0 * D).floor(), redo.left, "");
    near((f.top + 2.0 * D).floor(), redo.top, "");
    near((11.0 * D + 0.5).floor(), redo.width(), "");
    assert_eq!(set(&["backspace", "delete-sweep", "restore"]), names_of(&s, "backspace"));
    let bf = face(&s, "backspace");
    let b = boxes(&s, "backspace");
    let (up, down) = (b["delete-sweep"], b["restore"]);
    assert!(up.left > (bf.left + bf.right) / 2.0 && up.bottom < (bf.top + bf.bottom) / 2.0, "up's top right: {up:?}");
    assert!(
        down.right < (bf.left + bf.right) / 2.0 && down.bottom < (bf.top + bf.bottom) / 2.0,
        "down's top left: {down:?}"
    );
    let space = icon_boxes(&s, "space");
    assert_eq!(1, space.len());
    assert_eq!("cursor-move", space[0].0);
}

fn zhuyin_compact(width: f64, h: f64, d: f64, theme: &Rc<Theme>) -> Scene {
    let e = Env { width, height: h, density: d, marks: marks_at(At::TopLeft, At::BottomLeft), ..compact() };
    forms::scene_in("zhuyin", &forms::env("zhuyin", &e), theme)
}

#[test]
fn a_short_backspace_keeps_both_its_icons_every_shortcut_as_much_smaller() {
    // 注音大千 compact on a 360 dp phone: ⌫'s two icons crowd its face; smaller within the cap, then the down one left out
    // (kept off each other's paths, not their squares: both drawn whole at 20%, 407 px)
    let d = 2.75;
    let light = material_light();
    let sc = |h: f64| zhuyin_compact(990.0, h, d, &light);
    assert_eq!(set(&["backspace", "delete-sweep"]), names_of(&sc(340.0), "backspace"), "at 340 px");
    assert_eq!(set(&["backspace", "delete-sweep", "restore"]), names_of(&sc(407.0), "backspace"), "at 20%");
    let s = sc(350.0);
    near(31.5, face(&s, "backspace").height(), "the face");
    let icons = boxes(&s, "backspace");
    assert_eq!(set(&["backspace", "delete-sweep", "restore"]), icons.keys().cloned().collect());
    let (up, down) = (icons["delete-sweep"], icons["restore"]);
    let inks = inks(&s, "backspace");
    assert!(inks["delete-sweep"].bottom <= inks["restore"].top + 0.01, "one over the other: {up:?} {down:?}");
    assert!(
        up.height() < 22.0 && up.height() >= 22.0 * MIN_MARK_SCALE - 0.01,
        "smaller, no more than the cap: {}",
        up.height()
    );
    let sizes: Vec<f64> = s
        .keys
        .iter()
        .flat_map(|k| {
            icon_boxes_of(k.ops(false))
                .into_iter()
                .filter(|(n, _)| MOVING_ICONS.contains(&n.as_str()) && *n != k.id)
                .map(|(_, b)| b.width())
        })
        .collect();
    assert!(sizes.iter().all(|w| (w - up.width()).abs() < 1e-9), "every shortcut icon the same size: {sizes:?}");
}

#[test]
fn zhuyins_compact_text_scale_shrinks_its_symbols_only_when_compact() {
    let source = test_data("zhuyin.xml");
    let attr = " compact-text-scale=\"0.9\"";
    assert!(source.contains(attr), "zhuyin.xml's defaults");
    let without = layout(&source.replace(attr, ""));
    // no marks: one a smaller symbol leaves room for would let its class yield less, and the size is the scale's alone
    let size = |form: &Env, l: &youmo_scene::layout::model::Layout| {
        let e = forms::env(
            "zhuyin",
            &Env { marks: MarkSettings { up_on: false, down_on: false, ..form.marks.clone() }, ..form.clone() },
        );
        let s =
            ok(SceneBuilder::new(material_light(), &e, &FixedMeasurer, &Material, None).build(l, &forms::fragments()));
        text(&texts(&s, "1"), "ㄅ").size
    };
    let zhuyin = forms::layout("zhuyin");
    near(0.9 * size(&forms::compact(), &without), size(&forms::compact(), &zhuyin), "compact");
    near(size(&forms::block(), &without), size(&forms::block(), &zhuyin), "not compact");
}

fn icons_within_arcs(key: &KeyNode, at: &str) -> i32 {
    let Shape::Rect(f, radii) = &key.shape else { return 0 };
    let line = key
        .ops(false)
        .iter()
        .find_map(|o| match o {
            Op::Stroke { width, .. } => Some(*width),
            _ => None,
        })
        .unwrap_or(0.0);
    let mut against = 0;
    for (name, bx) in icon_boxes_of(key.ops(false)).into_iter().filter(|(n, _)| MOVING_ICONS.contains(&n.as_str())) {
        let b = ink(&name, &bx);
        let corners = [
            (radii[0], f.left + radii[0] - b.left, f.top + radii[0] - b.top),
            (radii[1], b.right - (f.right - radii[1]), f.top + radii[1] - b.top),
            (radii[2], b.right - (f.right - radii[2]), b.bottom - (f.bottom - radii[2])),
            (radii[3], f.left + radii[3] - b.left, b.bottom - (f.bottom - radii[3])),
        ];
        for (r, x, y) in corners.into_iter().filter(|(r, x, y)| *r > line && *x > 0.0 && *y > 0.0) {
            let out = (x * x + y * y).sqrt() - (r - line);
            assert!(out <= 0.01, "within the arc {at}, {}'s {name}: {b:?} in {f:?}, corners {r}: {out} px out", key.id);
            if out > -0.6 {
                against += 1;
            }
        }
    }
    against
}

#[test]
fn two_icons_one_over_the_other_are_kept_apart_within_their_face_or_one_left_out() {
    // at any density and size ⌫'s two icons are apart and within the face's corners, no smaller than the cap
    let edge_dp = 0.25;
    let (mut kept, mut smaller, mut left) = (0, 0, 0);
    let square = styled("<style select=\"key\" radius=\"0dp\"/>");
    for theme in [material_light(), square] {
        for d in [2.0, 2.625, 2.75, 3.0, 3.5] {
            for w_dp in [320.0, 360.0, 393.0, 411.0, 600.0] {
                for h_dp in [110.0, 120.0, 130.0, 140.0, 145.0, 148.0, 160.0, 200.0] {
                    let s = zhuyin_compact(w_dp * d, h_dp * d, d, &theme);
                    let key = s.keys.iter().find(|k| k.id == "backspace").unwrap();
                    let f = face(&s, "backspace");
                    let at = format!("at {d}, {w_dp} × {h_dp} dp, a face {} px", f.height());
                    let up_box = boxes(&s, "backspace")["delete-sweep"];
                    let icons = inks(&s, "backspace");
                    let up = icons["delete-sweep"];
                    let icon = (SHORTCUT_ICON_COMPACT_DP * d + 0.5).floor();
                    assert!(
                        up_box.height() >= icon * MIN_MARK_SCALE - 0.01,
                        "no smaller than the cap {at}: {up_box:?}"
                    );
                    let Some(down) = icons.get("restore") else {
                        left += 1;
                        continue;
                    };
                    kept += 1;
                    if up_box.height() < icon - 0.01 {
                        smaller += 1;
                    }
                    assert!(up.bottom <= down.top + 0.01, "apart {at}: {up:?} {down:?}");
                    assert!(up.top >= f.top + edge_dp * d - 0.01, "up in its face {at}: {up:?}");
                    assert!(down.bottom <= f.bottom - edge_dp * d + 0.01, "down in its face {at}: {down:?}");
                    icons_within_arcs(key, &at);
                }
            }
        }
    }
    assert!(kept - smaller >= 20 && smaller >= 10 && left >= 10, "kept {kept} (smaller {smaller}), left out {left}");
}

fn small_compact() -> Env {
    Env { width: SMALL_COMPACT_WIDTH, height: 407.0 * 2.625 / 2.75, ..forms::compact() }
}

#[test]
fn a_compact_zhuyin_backspaces_icon_never_flickers() {
    // a px shorter at a time: its sweep icon never jumps back and forth
    for (form, d, hi) in [
        (forms::compact(), 2.75, 324),
        (small_compact(), 2.75, 324),
        (forms::compact(), 3.5, 412),
        (small_compact(), 3.5, 412),
    ] {
        let k = d / forms::DENSITY;
        let at: Vec<(i32, Option<Rect>)> = (hi - 12..=hi)
            .rev()
            .map(|h| {
                let e =
                    forms::env("zhuyin", &Env { width: form.width * k, height: h as f64, density: d, ..form.clone() });
                let s = forms::scene("zhuyin", &e);
                let b = s
                    .keys
                    .iter()
                    .flat_map(|k| icon_boxes_of(k.ops(false)))
                    .find(|(n, _)| n == "delete-sweep")
                    .map(|x| x.1);
                (h, b)
            })
            .collect();
        let mut compared = 0;
        for i in 2..at.len() {
            let (Some(a), Some(b), Some(c)) = (at[i - 2].1, at[i - 1].1, at[i].1) else { continue };
            compared += 1;
            let step = |x: &Rect, y: &Rect| (x.left - y.left).abs().max((x.top - y.top).abs());
            assert!(
                !(step(&a, &b) > 1.5 && step(&b, &c) > 1.5 && step(&a, &c) <= 1.5),
                "flicker at {d}, {}, {} px: {a:?}, {b:?}, {c:?}",
                form.width,
                at[i - 1].0
            );
        }
        assert!(compared > 0, "the sweep icon drawn three heights running somewhere at {d}, {}", form.width);
    }
}

#[test]
fn a_floating_boards_classes_shrink_smoothly_and_its_icons_keep_within_the_arcs() {
    // a px shorter at a time: every text and icon changes little a px, every icon within its face's arcs
    let boards = [("qwerty", false), ("k14", false), ("k18", false), ("zhuyin", false), ("zhuyin-nine", true)];
    let mut against = 0;
    for d in [1.5, 2.0, 2.75, 3.5] {
        for (board, compact) in boards {
            against += sweep_smoothly(d, board, &Env { compact, ..forms::floating() });
        }
    }
    assert!(against >= 10, "against the arcs: {against}");
}

#[test]
fn the_floating_boards_the_sweep_leaves_out_keep_their_icons_within_the_arcs() {
    let heights: Vec<(f64, f64)> =
        [1.0, 0.9, 0.8, 0.7, 0.65, 0.6, 0.55].iter().flat_map(|&part| [0.0, 1.0, 2.0].map(|px| (part, px))).collect();
    let mut runs: Vec<(f64, &str, bool)> = Vec::new();
    for d in [2.0, 2.625, 2.75, 3.0, 3.5] {
        for b in ["qwerty", "k14", "zhuyin"] {
            runs.push((d, b, true));
        }
    }
    for d in [2.625, 3.0] {
        for b in ["qwerty", "k14", "k18", "zhuyin"] {
            runs.push((d, b, false));
        }
        runs.push((d, "zhuyin-nine", true));
    }
    let fl = forms::floating();
    let mut against = 0;
    for (d, board, compact) in runs {
        let k = d / forms::DENSITY;
        for &(part, px) in &heights {
            let e = Env { width: fl.width * k, height: fl.height * k * part - px, density: d, compact, ..fl.clone() };
            let at =
                format!("at {d}, {}{board} {part} of its height less {px} px", if compact { "compact " } else { "" });
            against +=
                forms::scene(board, &forms::env(board, &e)).keys.iter().map(|k| icons_within_arcs(k, &at)).sum::<i32>();
        }
    }
    assert!(against >= 10, "against the arcs: {against}");
}

#[test]
fn a_compact_boards_classes_shrink_smoothly_and_its_icons_keep_within_the_arcs() {
    // where a key's face is shorter than its text, the text gives a px for each px of face: only ever smaller
    for d in [1.5, 2.0, 2.75, 3.5] {
        for form in [forms::compact(), small_compact()] {
            for board in ["qwerty", "k14", "k18"] {
                sweep_smoothly(d, board, &form);
            }
        }
    }
}

fn sweep_smoothly(d: f64, board: &str, form: &Env) -> i32 {
    let k = d / forms::DENSITY;
    let top = form.height * k;
    let mut last: Option<HashMap<String, (f64, bool)>> = None;
    let mut h = top;
    let mut against = 0;
    let mut capped_steps = 0;
    let mut letter_jumps = 0;
    // measured: the small compact qwerty alone keeps its shortcut icons under the letters' height (KeyMarkYield ②,
    // glyphAsks blending the letters' shrink with the face's), its letters past 0.075/d once at 1.5 to 2.75, twice at
    // 3.5, its icons capped four times at 3.5
    let small_compact = form.compact && form.width == SMALL_COMPACT_WIDTH;
    let yields = small_compact && board == "qwerty";
    while h >= top * 0.55 {
        let e = forms::env(board, &Env { width: form.width * k, height: h, density: d, ..form.clone() });
        let sc = forms::scene(board, &measured_marks(board, e));
        let at = format!("at {d}, {} {}{board} {h} px", form.width, if form.compact { "compact " } else { "" });
        against += sc.keys.iter().map(|k| icons_within_arcs(k, &at)).sum::<i32>();
        let sizes: HashMap<String, (f64, bool)> =
            sc.keys.iter().flat_map(|key| key.ops(false).iter().filter_map(|op| sized(key, op))).collect();
        let capped = last.as_ref().map_or(0, |was| {
            sizes
                .iter()
                .filter(|(id, v)| was.get(*id).is_some_and(|o| small_step(id, o.0, **v, d, small_compact, yields, &at)))
                .count()
        });
        if capped > 0 {
            capped_steps += 1;
        }
        let steps = if yields { 4 } else { 2 };
        assert!(capped_steps <= steps, "{steps} capped steps of the icons at most {at}");
        let jumped = last.as_ref().is_some_and(|was| {
            sizes.iter().any(|(id, v)| {
                id.contains(" T ") && v.1 && was.get(id).is_some_and(|o| o.0 - v.0 > 0.075 / d * o.0 + 1e-6)
            })
        });
        if jumped {
            letter_jumps += 1;
        }
        let jumps = if d < 3.5 { 1 } else { 2 };
        assert!(letter_jumps <= jumps, "{jumps} steps of the letters past 0.075/d at most {at}");
        last = Some(sizes);
        h -= 1.0;
    }
    against
}

#[test]
fn a_tables_roots_in_lines_keep_their_symbol_the_classs_size() {
    let fl = forms::floating();
    let e0 = forms::env("qwerty", &Env { height: fl.height * 0.7, ..fl.clone() });
    let alts = qwerty_alts();
    let mut other: OMap<String, String> = alts.iter().map(|(k, _)| (format!("root:{k}"), k.clone())).collect();
    other = oplus(&other, &[("root:g".to_string(), "王一\n五戋".to_string())]);
    let mut extra: OMap<String, MarkContent> =
        alts.iter().map(|(k, v)| (format!("full/{k}:up"), MarkContent::Symbol(v.clone()))).collect();
    extra.push(("full/h:up".into(), MarkContent::Symbol("WW".into())));
    let e = Env {
        input: Input { ime: Some("table".into()), table: Some("wbx".into()), roots: true, ..e0.input.clone() },
        texts: youmo_scene::engine::env::Texts { other, ..e0.texts.clone() },
        marks: MarkSettings { shortcuts: oplus(&e0.marks.shortcuts, &extra), ..e0.marks.clone() },
        ..e0.clone()
    };
    let s = forms::scene("qwerty", &e);
    let last = |s: &Scene, id: &str, t: &str| texts(s, id).into_iter().rfind(|x| x.text == t).unwrap().size;
    let g = last(&s, "g", &alts.iter().find(|x| x.0 == "g").unwrap().1);
    let j = last(&s, "j", &alts.iter().find(|x| x.0 == "j").unwrap().1);
    let full = texts(&forms::scene("qwerty", &forms::env("qwerty", &fl)), "j").last().unwrap().size;
    assert!(j < full - 0.1, "the symbols smaller: {j} of {full}");
    assert!((j - g).abs() <= 1e-9, "g's as j's");
}

#[test]
fn a_compact_zhuyins_icons_keep_within_the_arcs_half_a_px_at_a_time() {
    for d in [1.5, 2.0, 2.75, 3.5] {
        for form in [forms::compact(), small_compact()] {
            for board in ["zhuyin", "zhuyin-nine"] {
                let k = d / forms::DENSITY;
                let top = form.height * k;
                let mut h = top;
                while h >= top * 0.55 {
                    let e = forms::env(board, &Env { width: form.width * k, height: h, density: d, ..form.clone() });
                    for key in &forms::scene(board, &e).keys {
                        icons_within_arcs(key, &format!("at {d}, {} {board} {h} px", form.width));
                    }
                    h -= 0.5;
                }
            }
        }
    }
}

#[test]
fn a_backspaces_icon_keeps_within_the_arcs_between_whole_px() {
    for form in [forms::compact(), small_compact()] {
        for (d, h) in [(3.5, 409.2), (3.5, 414.2), (2.75, 322.8), (2.75, 325.8), (2.75, 326.8)] {
            let k = d / forms::DENSITY;
            for board in ["zhuyin", "zhuyin-nine"] {
                let e = forms::env(board, &Env { width: form.width * k, height: h, density: d, ..form.clone() });
                for key in &forms::scene(board, &e).keys {
                    icons_within_arcs(key, &format!("at {d}, {} {board} {h} px", form.width));
                }
            }
        }
    }
}

fn sized(key: &KeyNode, op: &Op) -> Option<(String, (f64, bool))> {
    let face = match &key.shape {
        Shape::Rect(b, _) => b.height(),
        _ => f64::MAX,
    };
    let glyph = key
        .ops(false)
        .iter()
        .filter_map(|o| match o {
            Op::Text(t) => Some(t.size),
            _ => None,
        })
        .fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))));
    match op {
        Op::Text(t) => {
            Some((format!("{} T {}", key.id, t.text), (t.size * t.scale_x, Some(t.size) == glyph && face < t.size)))
        }
        Op::Icon { name, bx, .. } => Some((format!("{} I {}", key.id, name), (bx.width(), face < bx.height()))),
        _ => None,
    }
}

// the marks the bounds below were measured with; the app's own marks step further
fn measured_marks(board: &str, e: Env) -> Env {
    let shortcuts = forms::shortcuts(board, &Vec::new(), true)
        .into_iter()
        .filter(|(name, mark)| {
            !matches!(mark, MarkContent::Icon(_)) || name.starts_with("full/") || name.starts_with("fn/")
        })
        .collect();
    Env { marks: MarkSettings { shortcuts, ..e.marks.clone() }, ..e }
}

fn small_step(id: &str, o: f64, v: (f64, bool), d: f64, small_compact: bool, yields: bool, at: &str) -> bool {
    let (now, tall) = v;
    // both bounds measured, not derived: a change to FIT_SLACK, the marks, the fonts or the icons' ink re-measures them
    let most = 0.042 / d;
    if tall && o - now > most * o {
        let icon = id.contains(" I ");
        if icon {
            assert!(small_compact, "{id} {o} to {now}, an icon taller than its face, {at}");
        }
        let letters = if yields { 0.105 / d } else { 0.075 / d };
        assert!(
            o - now <= (if icon { MAX_CLASS_SHRINK } else { letters }) * o + 1e-6,
            "{id} {o} to {now}, taller than its face, {at}"
        );
        return icon;
    }
    let slack = if id.contains(" I ") { 1.0 + 1e-6 } else { 0.0 };
    assert!((now - o).abs() <= (most * o).max(slack) + 1e-6, "{id} {o} to {now} {at}");
    false
}

#[test]
fn a_letters_symbol_goes_up_or_aside_once_as_the_board_gets_shorter() {
    // '?' goes up out of v's way, then aside, and never back
    let d = 2.0;
    let k = d / forms::DENSITY;
    let fl = forms::floating();
    let mut heights: Vec<f64> = Vec::new();
    let mut last: Option<f64> = None;
    let mut turns = 0;
    let mut h = 360.8;
    while h >= 298.8 {
        let e = forms::env("qwerty", &Env { width: fl.width * k, height: h, density: d, ..fl.clone() });
        let s = forms::scene("qwerty", &measured_marks("qwerty", e));
        let f = face(&s, "v");
        heights.push(f.height());
        let x = text(&texts(&s, "v"), "?").x - f.left;
        if let Some(l) = last
            && (x - l).abs() > 1.5
        {
            turns += 1;
        }
        last = Some(x);
        h -= 1.0;
    }
    let (lo, hi) = heights.iter().fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    assert!(lo <= 48.0 && hi >= 54.0, "v's face 48 to 54 px: {heights:?}");
    assert_eq!(1, turns, "'?' up, then aside, once");
}

#[test]
fn the_letters_of_a_short_floating_board_are_smaller_only_once_their_icons_have_eaten_their_insets() {
    // the top left icons eat their insets before every letter is smaller
    let fl = forms::floating();
    for d in [2.0, 2.625, 2.75, 3.0, 3.5] {
        let k = d / forms::DENSITY;
        let form = Env { width: fl.width * k, height: fl.height * k * 0.75, density: d, compact: true, ..fl.clone() };
        let size = |e: &Env| {
            texts(&forms::scene("qwerty", &forms::env("qwerty", e)), "q")
                .iter()
                .map(|t| t.size)
                .fold(f64::MIN, f64::max)
        };
        let off = Env { marks: MarkSettings { char_shortcuts: false, ..form.marks.clone() }, ..form.clone() };
        let ratio = size(&form) / size(&off);
        assert!(ratio > 0.935 && ratio < 1.0, "at {d} the letters {ratio} of their size");
    }
}

#[test]
fn a_border_keeps_the_icons_off_it() {
    let d = 2.75;
    let t = styled("<style select=\"key\" radius=\"0dp\" border=\"1dp #ff112233\"/>");
    let sc = |h: f64| zhuyin_compact(990.0, h, d, &t);
    assert_eq!(set(&["backspace", "delete-sweep"]), names_of(&sc(365.0), "backspace"), "at 365 px");
    for height in [407.0, 420.0, 440.0] {
        let s = sc(height);
        let f = face(&s, "backspace");
        let icons = inks(&s, "backspace");
        assert_eq!(
            set(&["backspace", "delete-sweep", "restore"]),
            icons.keys().cloned().collect(),
            "a 1 dp border, {}",
            f.height()
        );
        assert!(icons["delete-sweep"].top >= f.top + d - 0.01, "up off the border: {:?} {f:?}", icons["delete-sweep"]);
        assert!(icons["restore"].bottom <= f.bottom - d + 0.01, "down off the border: {:?} {f:?}", icons["restore"]);
    }
}

#[test]
fn a_backspaces_icons_move_with_its_face_a_px_at_a_time_never_a_whole_inset_at_once() {
    // each kept icon and the glyph move no more than a px of keyboard (insets eaten a share at a time)
    for d in [2.0, 2.625, 2.75, 3.0, 3.5] {
        let mut last: Option<HashMap<String, Rect>> = None;
        for px in 0..40 {
            let h = 150.0 * d - px as f64;
            let e = forms::env("zhuyin", &Env { width: 360.0 * d, height: h, density: d, ..compact() });
            let s = forms::scene("zhuyin", &e);
            let f = face(&s, "backspace");
            let now: HashMap<String, Rect> =
                icon_boxes(&s, "backspace").into_iter().map(|(n, b)| (n, b.moved(-f.left, -f.top))).collect();
            if let Some(was) = &last
                && was.keys().collect::<BTreeSet<_>>() == now.keys().collect::<BTreeSet<_>>()
            {
                for (name, b) in &now {
                    let o = was[name];
                    let moved = (b.left - o.left)
                        .abs()
                        .max((b.top - o.top).abs())
                        .max((b.right - o.right).abs())
                        .max((b.bottom - o.bottom).abs());
                    assert!(
                        moved <= 1.0 + 0.01,
                        "at {d}, the face {} px, {name} moved {moved} for a px of keyboard: {o:?} to {b:?}",
                        f.height()
                    );
                }
            }
            last = Some(now);
        }
    }
}

#[test]
fn marks_follow_the_settings() {
    let env = portrait();
    let off = Env {
        marks: MarkSettings {
            symbols: false,
            char_shortcuts: false,
            up_on: false,
            down_on: false,
            ..env.marks.clone()
        },
        ..portrait()
    };
    let s = scene_on(&off);
    assert_eq!(vec!["y"], texts(&s, "y").iter().map(|t| t.text.as_str()).collect::<Vec<_>>());
    assert_eq!(vec!["backspace"], names(&icons(&s, "backspace")));
    let text_marks = Env {
        marks: MarkSettings {
            shortcuts: vec![("full/a:down".into(), MarkContent::text("全选全选全选", None, None))],
            ..MarkSettings::default()
        },
        ..portrait()
    };
    let st = scene_on(&text_marks);
    let a = texts(&st, "a");
    let a = text(&a, "全选全选全选");
    assert!(a.scale_x < 1.0, "squeezed to 45% of the key");
    near(9.0 * D, a.size, "");
    let bottom = Env { marks: MarkSettings { up_at: At::Bottom, ..env.marks.clone() }, ..portrait() };
    let q = scene_on(&bottom);
    let t = texts(&q, "q");
    let (one, label) = (text(&t, "1"), text(&t, "q"));
    assert!(one.baseline > label.baseline, "the symbol below the label");
    near(face(&q, "q").bottom - 2.0 * D - 0.3 * SYMBOL_DP * D, one.baseline, "2 dp up from the face's bottom");
}

#[test]
fn each_way_draws_its_slot_at_its_place() {
    let env = portrait();
    let marks = MarkSettings {
        up_at: At::TopLeft,
        down_at: At::TopRight,
        first_up: false,
        shortcuts: vec![
            ("full/q:up".into(), MarkContent::text("你好…", None, None)),
            ("full/q:down".into(), MarkContent::Symbol("1".into())),
            ("full/w:up".into(), MarkContent::Symbol("!".into())),
            ("full/w:down".into(), MarkContent::Empty),
        ],
        ..MarkSettings::default()
    };
    let s = scene_on(&Env { marks, ..portrait() });
    let q = texts(&s, "q");
    let f = face(&s, "q");
    assert!(text(&q, "1").x > f.center_x(), "the corner down, at the top right");
    assert!(text(&q, "你好…").x < f.center_x(), "the text up, at the top left");
    let mut w: Vec<String> = texts(&s, "w").into_iter().map(|t| t.text).collect();
    w.sort();
    assert_eq!(vec!["!", "w"], w, "a symbol given drawn, the corner set to nothing not");
    assert!(text(&texts(&s, "w"), "!").x < face(&s, "w").center_x(), "a symbol at its own way's place, the top left");
    let up_off = scene_on(&Env { marks: MarkSettings { up_on: false, ..env.marks.clone() }, ..portrait() });
    assert!(texts(&up_off, "q").iter().all(|t| t.text != "1"));
    assert_eq!(vec!["select-all"], names(&icons(&up_off, "a")));
    let down_off = scene_on(&Env { marks: MarkSettings { down_on: false, ..env.marks.clone() }, ..portrait() });
    assert!(icons(&down_off, "a").is_empty());
    assert!(icons(&down_off, "backspace").iter().all(|i| i.0 != "restore"));
    let two = scene_on(&Env {
        marks: MarkSettings {
            shortcuts: vec![
                ("full/a:up".into(), MarkContent::Icon("undo".into())),
                ("full/a:down".into(), MarkContent::Icon("redo".into())),
            ],
            ..MarkSettings::default()
        },
        ..portrait()
    });
    let a = boxes(&two, "a");
    assert!(a["undo"].left > a["redo"].left, "up at the top right, down at the top left");
}

fn space_hidden() -> Rc<Theme> {
    styled("<style select=\"*/space label\" hidden=\"true\"/>")
}

#[test]
fn icons_badges_and_hidden_labels() {
    let s = scene_on(&portrait());
    let shift = icon_boxes(&s, "shift");
    assert_eq!(1, shift.len());
    near(24.0 * D, shift[0].1.width(), "");
    near(face(&s, "shift").center_x(), shift[0].1.center_x(), "");
    let voice = scene_on(&Env { input: Input { hold_voice: true, ..Input::default() }, ..portrait() });
    let badge = boxes(&voice, "space")["voice"];
    let label = texts(&voice, "space");
    assert_eq!(1, label.len());
    near(15.0 * D, badge.width(), "");
    near(badge.right + 3.0 * D, label[0].x, "3 dp before the label");
    let hidden = scene(&portrait(), &space_hidden());
    assert!(texts(&hidden, "space").is_empty());
}

#[test]
fn the_label_above_a_symbol_below_centres_to_the_symbols_extent() {
    // the symbol's TextView stood by the font's extent (1.05 of its size above the baseline), not its ink
    let env = portrait();
    let s = scene_on(&Env {
        marks: MarkSettings { up_at: At::Bottom, char_shortcuts: false, ..env.marks.clone() },
        ..portrait()
    });
    let f = face(&s, "q");
    let t = texts(&s, "q");
    let one = text(&t, "1");
    let symbol_top = one.baseline - 1.05 * one.size;
    let q = text(&t, "q");
    let cy = (f.top + symbol_top) / 2.0;
    near(
        cy - 1.35 * q.size / 2.0 + 1.05 * q.size,
        q.baseline,
        "the label's extent centred between the face's top and the symbol's",
    );
}

#[test]
fn a_badge_stays_where_the_label_is_hidden_or_there_is_none() {
    let voice = Env { input: Input { hold_voice: true, ..Input::default() }, ..portrait() };
    let shown = boxes(&scene_on(&voice), "space")["voice"];
    let hidden = scene(&voice, &space_hidden());
    assert!(texts(&hidden, "space").is_empty());
    assert_eq!(shown, boxes(&hidden, "space")["voice"]);
    assert_eq!("cursor-move", icons(&hidden, "space").last().unwrap().0, "the shortcut still drawn");
    let nameless = scene_on(&Env {
        texts: youmo_scene::engine::env::Texts { ime_name: String::new(), ..voice.texts.clone() },
        ..voice.clone()
    });
    let badge = boxes(&nameless, "space")["voice"];
    near(face(&nameless, "space").center_x() - 1.5 * D, badge.center_x(), "15 dp and 3 dp centred");
}

struct Sizes;

impl IconSizes for Sizes {
    fn dp(&self, name: &str) -> (f64, f64) {
        if name == "wide" { (32.0, 20.0) } else { (24.0, 24.0) }
    }
}

#[test]
fn an_icon_alone_is_drawn_at_its_own_size() {
    let l = layout(&format!(
        "<keyboard xmlns=\"{NAMESPACE}\" id=\"t\" name=\"t\" family=\"symbols\" columns=\"10\">\
         <row><key id=\"a\" icon=\"wide\" a11y=\"a\" width=\"5\"/><key id=\"b\" icon=\"lock\" a11y=\"b\" width=\"5\"/></row></keyboard>"
    ));
    let env = portrait();
    let s = ok(SceneBuilder::new(material_light(), &env, &FixedMeasurer, &Sizes, None).build(&l, &Vec::new()));
    let wide = icon_boxes(&s, "a");
    assert_eq!(1, wide.len());
    near(32.0 * D, wide[0].1.width(), "");
    near(20.0 * D, wide[0].1.height(), "");
    near(face(&s, "a").center_x(), wide[0].1.center_x(), "");
    let b = icon_boxes(&s, "b");
    assert_eq!(1, b.len());
    near(24.0 * D, b[0].1.width(), "");
}

#[test]
fn an_icon_with_a_label_above_it() {
    let l = layout(&format!(
        "<keyboard xmlns=\"{NAMESPACE}\" id=\"t\" name=\"t\" family=\"symbols\" columns=\"10\">\
         <row><key id=\"a\" label=\"emoji\" icon=\"emoji\" width=\"10\"/></row></keyboard>"
    ));
    let s = scene_of(&portrait(), &l, &material_light());
    let icon = icon_boxes(&s, "a");
    let label = texts(&s, "a");
    assert_eq!((1, 1), (icon.len(), label.len()));
    near(13.0 * D, icon[0].1.width(), "");
    assert!(icon[0].1.bottom < label[0].baseline);
}

#[test]
fn text_scales_compact_and_floating_rule_b6() {
    near(23.0 * D * 0.9, text(&texts(&scene_on(&compact()), "q"), "q").size, "");
    near(23.0 * D * 0.85, text(&texts(&scene_on(&floating()), "q"), "q").size, "");
    near(SYMBOL_DP * D * 0.85, text(&texts(&scene_on(&floating()), "q"), "1").size, "");
}

#[test]
fn crowded_letters_shrink_together_rule_b7_yield() {
    // shorter and shorter keys: every letter one size at each height
    let mut all: Vec<f64> = Vec::new();
    for h in (240..=400).step_by(8) {
        let s = scene_on(&Env { width: 540.0, height: h as f64, ..portrait() });
        let letters: Vec<&KeyNode> = s.keys.iter().filter(|k| k.kind == "letter" && k.role.is_none()).collect();
        let mut sizes: Vec<f64> = letters
            .iter()
            .map(|k| {
                k.ops(false)
                    .iter()
                    .find_map(|o| match o {
                        Op::Text(t) if t.text == k.id => Some(t.size),
                        _ => None,
                    })
                    .unwrap()
            })
            .collect();
        sizes.dedup();
        sizes.sort_by(f64::total_cmp);
        sizes.dedup();
        assert_eq!(1, sizes.len(), "at {h}: {sizes:?}");
        assert!(sizes[0] < 23.0 * D * (1.0 - MAX_CLASS_SHRINK), "past the class's cap at {h}");
        if !all.contains(&sizes[0]) {
            all.push(sizes[0]);
        }
        if h == 240 {
            let one = letters.iter().any(|k| k.ops(false).iter().filter(|o| matches!(o, Op::Text(_))).count() == 1);
            assert!(one, "a symbol left out");
        }
    }
    assert_eq!(1, all.len(), "every height: {all:?}");
}

#[test]
fn a_tables_roots_in_lines_in_one_lines_height_shrunk_to_the_face() {
    let env = portrait();
    let alts = qwerty_alts();
    let mut extra: OMap<String, MarkContent> = Vec::new();
    for (k, _) in &alts {
        extra.push((format!("full/{k}:up"), MarkContent::Symbol(k.clone())));
    }
    let roots = Env {
        input: Input { ime: Some("table".into()), table: Some("wbx".into()), roots: true, ..env.input.clone() },
        texts: youmo_scene::engine::env::Texts {
            alts: Some(alts.iter().map(|(k, _)| (format!("full/{k}"), k.clone())).collect()),
            other: vec![
                ("root:q".into(), "金".into()),
                ("root:w".into(), "人亻八\n癶".into()),
                ("root:e".into(), "月彡乃用".into()),
            ],
            ..env.texts.clone()
        },
        marks: MarkSettings { shortcuts: oplus(&env.marks.shortcuts, &extra), ..env.marks.clone() },
        ..portrait()
    };
    let s = scene_on(&roots);
    let size = 23.0 * D;
    near(size, text(&texts(&s, "q"), "金").size, "");
    assert!(texts(&s, "q").iter().any(|t| t.text == "q"));
    let w: Vec<_> = texts(&s, "w").into_iter().filter(|t| t.text != "w").collect();
    assert_eq!(vec!["人亻八", "癶"], w.iter().map(|t| t.text.as_str()).collect::<Vec<_>>());
    let f = face(&s, "w");
    let room = f.width() - 2.0 * ROOTS_INSET_DP * D;
    near((size * ROOTS_LINES_SCALE).min(room / 3.0), w[0].size, "");
    near(w[0].size, w[1].size, "");
    near(1.35 * w[0].size, w[1].baseline - w[0].baseline, "a line's height");
    near(f.center_x(), w[0].x + 3.0 * w[0].size / 2.0, "centred");
    near(f.center_x(), w[1].x + w[1].size / 2.0, "centred");
    let e: Vec<_> = texts(&s, "e").into_iter().filter(|t| t.text == "月彡乃用").collect();
    assert_eq!(1, e.len());
    assert!(4.0 * e[0].size <= room + 0.01, "shrunk to the face: {}", 4.0 * e[0].size);
    assert!(4.0 * e[0].size > room * 0.7, "not past the letters' yield: {}", 4.0 * e[0].size);
    assert!(texts(&scene_on(&env), "w").iter().any(|t| t.text == "w"));
}

/// "@" wider than the fixed measurer has it.
struct Wide;

impl TextMeasurer for Wide {
    fn measure(&self, text: &str, font: &str, weight: i32, size: f64) -> TextMetrics {
        let m = FixedMeasurer.measure(text, font, weight, size);
        if text == "@" {
            TextMetrics {
                ink: Rect::new(m.ink.left, m.ink.top, m.ink.left + 0.82 * size, m.ink.bottom),
                advance: 0.9 * size,
                ..m
            }
        } else {
            m
        }
    }
}

// pixel snapping (Content's laidOut) must not move the yielded icon back onto the "@"
#[test]
fn a_keys_marks_stay_apart_where_its_icon_is_laid_out_on_whole_pixels() {
    let d = 2.75;
    for share in [0.30, 0.32, 0.34, 0.36] {
        let form = Env {
            compact: false,
            width: 393.0 * d,
            height: 851.0 * d * share,
            density: d,
            marks: marks_at(At::BottomLeft, At::Bottom),
            ..forms::compact()
        };
        let env = forms::env("qwerty", &form);
        let s = ok(SceneBuilder::new(material_light(), &env, &Wide, &Material, None)
            .build(&forms::layout("qwerty"), &forms::fragments()));
        let key = s.keys.iter().find(|k| k.id == "a").unwrap();
        let inks: Vec<Rect> = key
            .ops(false)
            .iter()
            .filter_map(|op| match op {
                Op::Icon { name, bx, .. } => Some(ink(name, bx)),
                Op::Text(t) if t.text == "@" => {
                    let i = Wide.measure(&t.text, &t.font, t.weight, t.size).ink;
                    Some(Rect::new(
                        i.left * t.scale_x + t.x,
                        i.top + t.baseline,
                        i.right * t.scale_x + t.x,
                        i.bottom + t.baseline,
                    ))
                }
                _ => None,
            })
            .collect();
        assert_eq!(2, inks.len(), "{share}: both drawn");
        assert!(!to_ink(&inks[0]).meets(&to_ink(&inks[1]), 0.0), "{share}: {:?} meets {:?}", inks[0], inks[1]);
    }
}

fn long_labels(labels: &[String]) -> youmo_scene::layout::model::Layout {
    let key = |(i, l): (usize, &String)| format!("<key id=\"p{i}\" width=\"1\" label=\"{l}\"/>");
    let keys: Vec<String> = labels.iter().enumerate().map(key).collect();
    let rows: String = keys.chunks(10).map(|r| format!("<row>{}</row>", r.concat())).collect();
    layout(&format!(
        "<keyboard xmlns=\"{NAMESPACE}\" id=\"my-long\" name=\"n\" family=\"symbols\" columns=\"10\">{rows}</keyboard>"
    ))
}

// a layout, a theme's or the user's, may be a stranger's: iOS draws a character as its outline, tens of KB each
#[test]
fn a_board_draws_no_more_characters_than_a_keyboard_has_the_memory_for() {
    let drawn = |labels: &[String]| -> Vec<String> {
        let s = scene_of(&portrait(), &long_labels(labels), &material_light());
        (0..labels.len()).map(|i| texts(&s, &format!("p{i}")).iter().map(|t| t.text.as_str()).collect()).collect()
    };
    let one = drawn(&["龘".repeat(18_000), "拼".into()]);
    assert_eq!(one, ["龘".repeat(DRAWN_TEXT), "拼".into()]);
    // the most a layout of the user's may write on a key, on thirty
    let phrases = vec!["空".repeat(16); 30];
    assert_eq!(drawn(&phrases), phrases);
    let mut many = vec!["龘".repeat(1000); 90];
    many.push("拼音".into());
    let many = drawn(&many);
    assert_eq!((many[0].chars().count(), many[90].as_str()), (5, "拼音"));
    assert!(many.concat().chars().count() <= 500);
    // an emoji of several characters whole or not at all, and one letter under a thousand accents
    let family = "👨‍👩‍👧".repeat(30);
    assert_eq!(drawn(&[family]), ["👨‍👩‍👧".repeat(DRAWN_TEXT / 5)]);
    assert_eq!(drawn(&[format!("a{}", "\u{301}".repeat(1000))])[0].chars().count(), DRAWN_TEXT);
    let lines = drawn(&["龘\n".repeat(1000)]);
    assert!(lines[0].chars().count() <= DRAWN_TEXT, "{}", lines[0].len());
}

// a font sets ˉ ˊ ˇ ˋ high in the em, over a letter, and 乛 where it falls in a character: by the font's extent they sat
// at the key's top
// @Uat("PY-145")
#[test]
fn a_lone_tone_mark_or_stroke_is_centred_by_its_ink() {
    struct High;
    impl TextMeasurer for High {
        fn measure(&self, text: &str, font: &str, weight: i32, size: f64) -> TextMetrics {
            let m = FixedMeasurer.measure(text, font, weight, size);
            if !["ˉ", "ˊ", "ˇ", "ˋ", "乛"].contains(&text) {
                return m;
            }
            TextMetrics { ink: Rect::new(m.ink.left, -size, m.ink.right, -0.8 * size), ..m }
        }
    }
    for (tones, ids) in [(true, vec!["tone-1", "tone-2", "tone-3", "tone-4"]), (false, vec!["stroke-z"])] {
        let mut env = common::forms::env("expanded-bottom", &common::forms::block());
        (env.input.composing, env.input.filter_kinds, env.input.filter_strokes) = (true, true, true);
        env.input.filter_tones = tones;
        let b = SceneBuilder::new(common::material_light(), &env, &High, &Material, None);
        let s = common::ok(b.build(&common::forms::layout("expanded-bottom"), &common::forms::fragments()));
        for id in ids {
            let t = &common::texts(&s, id)[0];
            let ink = High.measure(&t.text, &t.font, t.weight, t.size).ink;
            let off = common::face(&s, id).center_y() - (t.baseline + (ink.top + ink.bottom) / 2.0);
            assert!(off.abs() <= 0.5, "{id}: {off}");
        }
    }
}

// a font without the glyph measures no ink: the font's extent, not a box of no height at the baseline
#[test]
fn a_lone_mark_with_no_ink_keeps_the_fonts_extent() {
    let inked = TextMetrics { advance: 10.0, ink: Rect::new(1.0, -18.0, 9.0, -14.0), top: -20.0, bottom: 5.0 };
    let empty = TextMetrics { ink: Rect::new(0.0, 0.0, 0.0, 0.0), ..inked };
    let of = |mark: &str, m: TextMetrics| Measured::new(mark, m, 23.0, "sans", 400, 1.0, 0.0, None).bx;
    for mark in ["ˇ", "乛"] {
        assert_eq!(Rect::new(1.0, -18.0, 9.0, -14.0), of(mark, inked), "{mark}");
        assert_eq!(Rect::new(0.0, -20.0, 0.0, 5.0), of(mark, empty), "{mark}");
    }
}

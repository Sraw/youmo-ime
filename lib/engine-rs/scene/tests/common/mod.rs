//! The test data, the material-light theme and qwerty, the phone upright.
#![allow(dead_code)]
pub mod forms;
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Once;
use youmo_scene::engine::env::{Env, Texts};
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::icons;
use youmo_scene::keys::default_marks;
use youmo_scene::keys::{KeyId, slot_defaults};
use youmo_scene::kt::OMap;
use youmo_scene::layout::model::Layout;
use youmo_scene::layout::reader;
use youmo_scene::parsed::Parsed;
use youmo_scene::scene::{Op, Scene, TextOp};
use youmo_scene::shape::{Rect, Shape};
use youmo_scene::theme::Theme;
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::reader::theme_plain;

pub const DENSITY: f64 = 2.625;

pub fn src() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src")
}

/// The test data, else a built-in layout or theme of that name.
pub fn test_data(name: &str) -> String {
    for dir in ["commonTest/data", "commonMain/layouts", "commonMain/themes"] {
        if let Ok(t) = std::fs::read_to_string(src().join(dir).join(name)) {
            return t;
        }
    }
    panic!("no {name}")
}

/// Holds each text to its file of the test data, by name; `PARITY_RECORD=1` writes them.
pub fn hold_data(texts: &[(String, String)]) {
    let of = |name: &str| &texts.iter().find(|t| t.0 == name).expect("a name").1;
    youmo_golden::each(texts.iter().map(|t| t.0.as_str()), |name| {
        youmo_golden::hold_bytes(src().join("commonTest/data").join(name), of(name).as_bytes())
    });
}

pub fn ok<T>(p: Parsed<T>) -> T {
    match p {
        Parsed::Ok { value, .. } => value,
        Parsed::Failed(p) => panic!("problems: {p:?}"),
    }
}

pub fn qwerty() -> Layout {
    ok(reader::layout(&test_data("qwerty.xml")))
}

pub fn material_light_source() -> String {
    test_data("material-light.xml")
}

thread_local! {
    static MATERIAL_LIGHT: Rc<Theme> = Rc::new(ok(theme_plain(&material_light_source())));
}

pub fn material_light() -> Rc<Theme> {
    MATERIAL_LIGHT.with(Rc::clone)
}

/// material-light.xml with [style] (styles, colours, a `<sounds>`) added at its end.
pub fn with_style(style: &[&str]) -> String {
    material_light_source().replace("</theme>", &format!("{}\n</theme>", style.join("\n")))
}

pub fn theme(style: &[&str]) -> Rc<Theme> {
    Rc::new(ok(theme_plain(&with_style(style))))
}

/// The warnings of theme text [s], which must read.
pub fn warnings(s: &str) -> Vec<String> {
    let t = theme_plain(s);
    assert!(matches!(t, Parsed::Ok { .. }), "{:?}", t.problems());
    t.warnings().iter().map(|p| p.message.clone()).collect()
}

pub fn problems(s: &str) -> Vec<String> {
    theme_plain(s).problems().iter().map(|p| p.message.clone()).collect()
}

pub fn qwerty_readings() -> OMap<String, String> {
    let s: Vec<char> = "q1w2e3r4t5y6u7i8o9p0a@s*d+f-g=h/j#k(l)z'x:c\"v?b!n~m\\".chars().collect();
    s.chunks(2).map(|c| (format!("full/{}", c[0]), c[1].to_string())).collect()
}

/// A phone upright, 411 dp wide, the keyboard 274 dp tall, qwerty's marks as built in.
pub fn portrait() -> Env {
    let mut e = Env::new(1080.0, 720.0, DENSITY);
    e.input.lang_key = true;
    e.texts = Texts {
        ime_name: "拼音".into(),
        return_label: "换行".into(),
        return_icon: "enter".into(),
        alts: Some(qwerty_readings()),
        ..Texts::default()
    };
    let q = qwerty();
    let none = Vec::new();
    e.marks.shortcuts = default_marks::shortcuts(
        &default_marks::variant_of(&q, None),
        &Vec::new(),
        true,
        &default_marks::nodes(&q, &none),
    );
    e
}

/// A tablet on its side, split.
pub fn landscape() -> Env {
    Env { width: 2400.0, height: 528.0, landscape: true, split: true, ..portrait() }
}

/// [layout_text] read, which must read.
pub fn layout(text: &str) -> Layout {
    ok(reader::layout(text))
}

pub fn scene_of(env: &Env, layout: &Layout, theme: &Rc<Theme>) -> Scene {
    ok(SceneBuilder::new(theme.clone(), env, &FixedMeasurer, &Material, None).build(layout, &Vec::new()))
}

/// The scene of [layout] or its problems.
pub fn built(env: &Env, layout: &Layout) -> Parsed<Scene> {
    SceneBuilder::new(material_light(), env, &FixedMeasurer, &Material, None).build(layout, &Vec::new())
}

pub fn scene(env: &Env, theme: &Rc<Theme>) -> Scene {
    scene_of(env, &qwerty(), theme)
}

pub fn ops(s: &Scene, id: &str, pressed: bool) -> Vec<Op> {
    s.keys.iter().find(|k| k.id == id).unwrap_or_else(|| panic!("no key {id}")).ops(pressed).to_vec()
}

pub fn texts(s: &Scene, id: &str) -> Vec<TextOp> {
    ops(s, id, false)
        .into_iter()
        .filter_map(|o| match o {
            Op::Text(t) => Some(t),
            _ => None,
        })
        .collect()
}

/// An icon's name, whether a raster and whether drawn by its alpha.
pub fn icons_of(ops: &[Op]) -> Vec<(String, bool, bool)> {
    ops.iter()
        .filter_map(|o| match o {
            Op::Icon { name, raster, tint_mask, .. } => Some((name.clone(), *raster, *tint_mask)),
            _ => None,
        })
        .collect()
}

pub fn icons(s: &Scene, id: &str) -> Vec<(String, bool, bool)> {
    icons_of(&ops(s, id, false))
}

pub fn pressed_icons(s: &Scene, id: &str) -> Vec<(String, bool, bool)> {
    icons_of(&ops(s, id, true))
}

pub fn names(i: &[(String, bool, bool)]) -> Vec<&str> {
    i.iter().map(|x| x.0.as_str()).collect()
}

pub fn compact() -> Env {
    Env { height: 576.0, compact: true, ..portrait() }
}

pub fn floating() -> Env {
    Env { width: 787.5, height: 612.0, floating: Some(0.85), ..portrait() }
}

/// The function keys' commands as built in, the long press's first up, with the full
/// keyboard's letters'. No firsts.
pub fn preset_marks() -> OMap<String, MarkContent> {
    let ids = ('a'..='z').map(|c| KeyId(format!("full/{c}"))).chain(["space", "backspace"].map(KeyId::function));
    ids.flat_map(|id| {
        [true, false].into_iter().filter_map(move |up| match slot_defaults::of(&id, up, true) {
            slot_defaults::Slot::Command(c) => Some((
                format!("{}:{}", id.name(), if up { "up" } else { "down" }),
                MarkContent::Icon(slot_defaults::icon(&c)),
            )),
            _ => None,
        })
    })
    .collect()
}

/// A key's icons: name and box.
pub fn icon_boxes(s: &Scene, id: &str) -> Vec<(String, Rect)> {
    icon_boxes_of(&ops(s, id, false))
}

pub fn icon_boxes_of(ops: &[Op]) -> Vec<(String, Rect)> {
    ops.iter()
        .filter_map(|o| match o {
            Op::Icon { name, bx, .. } => Some((name.clone(), *bx)),
            _ => None,
        })
        .collect()
}

/// An icon's ink, else its box.
pub fn ink(name: &str, bx: &Rect) -> Rect {
    icons::ink(name).map_or(*bx, |i| i.of(bx))
}

pub fn near(e: f64, a: f64, what: &str) {
    assert!((e - a).abs() < 0.01, "{what}: expected {e}, was {a}");
}

/// A key's face.
pub fn face(s: &Scene, id: &str) -> Rect {
    match &s.keys.iter().find(|k| k.id == id).unwrap_or_else(|| panic!("no key {id}")).shape {
        Shape::Rect(b, _) => *b,
        x => panic!("{x:?}"),
    }
}

/// [top] over [under].
pub fn over(top: Argb, under: Argb) -> Argb {
    let a = top.alpha() as f64 / 255.0;
    let mix = |t: i32, u: i32| (t as f64 * a + u as f64 * (1.0 - a)).round() as i32;
    Argb::of(255, mix(top.red(), under.red()), mix(top.green(), under.green()), mix(top.blue(), under.blue()))
}

/// WCAG 2's contrast ratio.
pub fn contrast(x: Argb, y: Argb) -> f64 {
    let lin = |v: i32| {
        let c = v as f64 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let lum = |c: Argb| 0.2126 * lin(c.red()) + 0.7152 * lin(c.green()) + 0.0722 * lin(c.blue());
    (lum(x).max(lum(y)) + 0.05) / (lum(x).min(lum(y)) + 0.05)
}

pub mod shots;

// Copied in host/tests/key_router.rs and settings/tests/device_parity.rs (other crates, with no test crate in
// common): a change here goes there too.
thread_local!(static QUIET: Cell<bool> = const { Cell::new(false) });

/// [f] with this thread's panics not printed: one hook for the whole binary, silent only on a thread inside `quiet`,
/// as the tests run in parallel and each swapping the global hook could put another's silent one back.
pub fn quiet<T>(f: impl FnOnce() -> T) -> T {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let loud = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !QUIET.get() {
                loud(info)
            }
        }));
    });
    let was = QUIET.replace(true);
    let r = f();
    QUIET.set(was);
    r
}

/// A panic's message, as `panic!` or `assert!` gave it.
pub fn panic_message(e: &(dyn std::any::Any + Send)) -> String {
    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
}

/// [check] run on every row, a failing one not hiding the rows after it; one failure naming
/// each failed row by its [why].
pub fn assert_rows<R>(rows: impl IntoIterator<Item = R>, why: impl Fn(&R) -> String, check: impl Fn(&R)) {
    let rows: Vec<R> = rows.into_iter().collect();
    assert!(!rows.is_empty(), "a table of no rows checks nothing");
    let failed: Vec<String> = rows
        .iter()
        .filter_map(|r| {
            let e = quiet(|| catch_unwind(AssertUnwindSafe(|| check(r)))).err()?;
            Some(format!("{}: {}", why(r), panic_message(&*e)))
        })
        .collect();
    assert!(failed.is_empty(), "{} of {} rows failed:\n{}", failed.len(), rows.len(), failed.join("\n"));
}

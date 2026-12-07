//! Kotlin Forms.kt: the phone the snapshots are of (1080 × 2340 px at 2.625), and the keyboard's size on it in each
//! form as the app works them out: upright 30% of the screen (compact 20%), on its side four rows of 48 dp (compact 34).
use super::{qwerty_readings, test_data};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use youmo_scene::engine::env::{Env, Texts};
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::keys::default_marks;
use youmo_scene::kt::OMap;
use youmo_scene::layout::model::{Fragment, Layout};
use youmo_scene::layout::reader;
use youmo_scene::parsed::Parsed;
use youmo_scene::rules::split_keyboard::Dock;
use youmo_scene::scene::Scene;
use youmo_scene::theme::Theme;

pub const DENSITY: f64 = 2.625;
const SCREEN_LONG: f64 = 2340.0;
const SCREEN_SHORT: f64 = 1080.0;

pub fn texts() -> Texts {
    Texts {
        ime_name: "拼音".into(),
        comma: "，".into(),
        period: "。".into(),
        return_label: "换行".into(),
        return_icon: "enter".into(),
        alts: Some(qwerty_readings()),
        punctuation: [
            (",", "，"),
            (".", "。"),
            ("?", "？"),
            ("!", "！"),
            ("~", "～"),
            (":", "："),
            ("(", "（"),
            (")", "）"),
        ]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect(),
        a11y_grouped: "%1$s，%2$s".into(),
        a11y_space: "空格，%1$s".into(),
        ..Texts::default()
    }
}

/// Kotlin `Forms.all`.
pub fn all() -> Vec<(&'static str, Env)> {
    let portrait_height = ((SCREEN_LONG * 0.30) as i32) as f64;
    let mut base = Env::new(SCREEN_SHORT, portrait_height, DENSITY);
    base.texts = texts();
    let with = |f: &dyn Fn(&mut Env)| {
        let mut e = base.clone();
        f(&mut e);
        e
    };
    let landscape = with(&|e| {
        e.width = SCREEN_LONG;
        e.height = ((4.0 * 48.0 * DENSITY) as i32) as f64;
        e.landscape = true;
    });
    let l = |f: &dyn Fn(&mut Env)| {
        let mut e = landscape.clone();
        f(&mut e);
        e
    };
    vec![
        ("block", base.clone()),
        ("flat", with(&|e| e.flat = true)),
        (
            "compact",
            with(&|e| {
                e.height = ((SCREEN_LONG * 0.20) as i32) as f64;
                e.compact = true
            }),
        ),
        ("landscape", landscape.clone()),
        ("split", l(&|e| e.split = true)),
        (
            "floating",
            with(&|e| {
                e.width = 300.0 * DENSITY;
                e.height = ((portrait_height * 0.85) as i32) as f64;
                e.floating = Some(0.85)
            }),
        ),
        ("one-handed-left", with(&|e| e.one_handed = Dock::Left)),
        ("one-handed-right", with(&|e| e.one_handed = Dock::Right)),
        (
            "landscape-compact",
            l(&|e| {
                e.height = ((4.0 * 34.0 * DENSITY) as i32) as f64;
                e.compact = true
            }),
        ),
        (
            "floating-landscape",
            l(&|e| {
                e.width = 420.0 * DENSITY;
                e.height = ((((SCREEN_SHORT * 0.49) as i32) as f64 * 0.85) as i32) as f64;
                e.floating = Some(0.85)
            }),
        ),
        ("one-handed-landscape", l(&|e| e.one_handed = Dock::Left)),
    ]
}

/// The form of that name in [all].
pub fn form(name: &str) -> Env {
    all().into_iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no form {name}")).1
}

pub fn block() -> Env {
    form("block")
}

pub fn compact() -> Env {
    form("compact")
}

pub fn floating() -> Env {
    form("floating")
}

thread_local! {
    static LAYOUTS: RefCell<HashMap<String, Layout>> = RefCell::new(HashMap::new());
}

pub fn layout(board: &str) -> Layout {
    LAYOUTS.with(|m| {
        m.borrow_mut()
            .entry(board.to_string())
            .or_insert_with(|| reader::layout(&test_data(&format!("{board}.xml"))).or_null().expect("reads"))
            .clone()
    })
}

pub fn fragments() -> OMap<String, Fragment> {
    vec![("grouped-bottom".into(), reader::fragment(&test_data("grouped-bottom.xml")).or_null().expect("reads"))]
}

/// Kotlin `Forms.env`: [form] with what the app tells [board] by default, its keys' marks as built in.
pub fn env(board: &str, form: &Env) -> Env {
    let mut told = form.clone();
    match board {
        "zhuyin" | "zhuyin-nine" => {
            told.input.ime = Some("zhuyin".into());
            told.texts.ime_name = "注音".into();
        }
        "number" => told.input.pad = Some("full".into()),
        _ => {}
    }
    let first_up = told.marks.first_up;
    let marks = shortcuts(board, &told.texts.punctuation, first_up);
    let way = if first_up { ":up" } else { ":down" };
    let readings: OMap<String, String> = marks
        .iter()
        .filter_map(|(k, v)| match v {
            MarkContent::Symbol(t) if k.ends_with(way) => Some((k[..k.len() - way.len()].to_string(), t.clone())),
            _ => None,
        })
        .collect();
    told.marks.shortcuts = marks;
    told.texts.alts = Some(readings);
    told
}

/// Kotlin `DefaultMarks.shortcuts(Forms.layout(board), Forms.fragments, punctuation, firstUp)`.
pub fn shortcuts(board: &str, punctuation: &OMap<String, String>, first_up: bool) -> OMap<String, MarkContent> {
    let l = layout(board);
    default_marks::shortcuts(
        &default_marks::variant_of(&l, None),
        punctuation,
        first_up,
        &default_marks::nodes(&l, &fragments()),
    )
}

pub fn build(board: &str, env: &Env, theme: &Rc<Theme>) -> Parsed<Scene> {
    SceneBuilder::new(theme.clone(), env, &FixedMeasurer, &Material, None).build(&layout(board), &fragments())
}

/// Kotlin `Forms.scene`, in material-light.
pub fn scene(board: &str, env: &Env) -> Scene {
    scene_in(board, env, &super::material_light())
}

pub fn scene_in(board: &str, env: &Env, theme: &Rc<Theme>) -> Scene {
    super::ok(build(board, env, theme))
}

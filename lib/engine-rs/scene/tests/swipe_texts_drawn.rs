//! Kotlin SwipeTextsDrawnTest: a text the user set on a key's swipe is drawn on every key of every board, or a step
//! down where it has no room; a main character never moves for it.
mod common;
use common::*;
use std::rc::Rc;
use youmo_scene::engine::env::{Env, MarkSettings};
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::engine::measure::{FixedMeasurer, TextMeasurer};
use youmo_scene::icons::SHORT_TEXT;
use youmo_scene::keys::KeyId;
use youmo_scene::kt::{OMap, oplus};
use youmo_scene::rules::key_marks::At;
use youmo_scene::scene::{KeyNode, MarkFate, Op, Scene};
use youmo_scene::shape::Rect;
use youmo_scene::theme::Theme;

const NARROW: f64 = 3.0;
const SIGN: &str = SHORT_TEXT;
const TEXT: &str = "现在怎么样了";
const LONGEST: usize = 3;
const BOARDS: [&str; 8] = ["qwerty", "nine", "k14", "k18", "zhuyin", "zhuyin-nine", "number", "symbols"];

// a 360 dp phone too: narrower keys, where j's descender met a mark at 底部, 左下 or 右下
fn all_forms() -> Vec<(String, Env)> {
    let all = forms::all();
    let mut out: Vec<(String, Env)> = all.iter().map(|(n, e)| (n.to_string(), e.clone())).collect();
    for (n, e) in all.into_iter().filter(|(_, e)| !e.landscape) {
        out.push((format!("{n}@360dp"), Env { density: NARROW, ..e }));
    }
    out
}

fn named(s: &Scene) -> Vec<(&KeyNode, String)> {
    s.keys
        .iter()
        .filter_map(|k| k.shortcut.clone().filter(|x| !KeyId(x.clone()).is_function()).map(|x| (k, x)))
        .collect()
}

fn text(t: &str, shorter: Option<&str>) -> MarkContent {
    MarkContent::text(t, shorter.map(Into::into), None)
}

fn set(entries: &[(String, MarkContent)]) -> OMap<String, MarkContent> {
    oplus(&preset_marks(), entries)
}

fn narrow(form: &str) -> Env {
    forms::env("qwerty", &Env { density: NARROW, ..forms::form(form) })
}

fn with_marks(e: &Env, marks: MarkSettings) -> Env {
    Env { marks, ..e.clone() }
}

fn owners(at: At, keys: &[&str]) -> Scene {
    let marks = MarkSettings {
        up_at: at.yielded(),
        down_at: at,
        shortcuts: set(&keys.iter().map(|k| (format!("{k}:down"), text("现在…", Some("现…")))).collect::<Vec<_>>()),
        user: keys.iter().map(|k| format!("{k}:down")).collect(),
        ..MarkSettings::default()
    };
    forms::scene("qwerty", &with_marks(&narrow("block"), marks))
}

fn key<'a>(s: &'a Scene, name: &str) -> &'a KeyNode {
    s.keys.iter().find(|k| k.shortcut.as_deref() == Some(name)).unwrap()
}

fn drawn(s: &Scene, name: &str) -> Vec<String> {
    key(s, name)
        .ops(false)
        .iter()
        .filter_map(|o| match o {
            Op::Text(t) => Some(t.text.clone()),
            Op::Icon { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

fn down_marks(k: &str, at: At, c: MarkContent) -> MarkSettings {
    MarkSettings {
        up_at: at.yielded(),
        down_at: at,
        shortcuts: set(&[(format!("{k}:down"), c)]),
        user: vec![format!("{k}:down")],
        ..MarkSettings::default()
    }
}

fn rung(k: &str, at: At, t: &str, shorter: Option<&str>, form: &str) -> Vec<String> {
    let s = forms::scene("qwerty", &with_marks(&narrow(form), down_marks(k, at, text(t, shorter))));
    let alt = key(&s, k).alt.clone();
    drawn(&s, k).into_iter().filter(|x| Some(x) != alt.as_ref()).collect()
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn each_rung_as_its_room_has_it() {
    assert_eq!(strs(&["j", "现在…"]), rung("full/j", At::Bottom, "现在…", Some("现…"), "floating"));
    assert_eq!(strs(&["j", "现…"]), rung("full/j", At::Bottom, "现在…", Some("现…"), "split"));
    assert_eq!(strs(&["k", "现在…"]), rung("full/k", At::Bottom, "现在…", Some("现…"), "split"));
    assert_eq!(strs(&["j", SIGN]), rung("full/j", At::Bottom, "现在…", Some("现…"), "compact"));
    assert_eq!(strs(&["j", SIGN]), rung("full/j", At::Bottom, "现在…", Some("现在怎么…"), "split"));
}

#[test]
fn each_key_says_how_its_set_way_is_drawn() {
    let fates = |board: &str, k: &str, form: &str| {
        let env = forms::env(board, &Env { density: NARROW, ..forms::form(form) });
        let s = forms::scene(board, &with_marks(&env, down_marks(k, At::Bottom, text("现在…", Some("现…")))));
        key(&s, k).fates.clone()
    };
    assert_eq!(vec![(false, MarkFate::AsSet)], fates("qwerty", "full/j", "floating"));
    assert_eq!(vec![(false, MarkFate::Shortened("现…".into()))], fates("qwerty", "full/j", "split"));
    assert_eq!(vec![(false, MarkFate::Sign)], fates("qwerty", "full/j", "compact"));
    let marks = MarkSettings {
        up_at: At::Bottom,
        down_at: At::TopLeft,
        shortcuts: set(&[
            ("full/j:up".into(), text("现在…", Some("现…"))),
            ("full/j:down".into(), MarkContent::Icon("content-paste".into())),
        ]),
        user: vec!["full/j:up".into(), "full/j:down".into()],
        ..MarkSettings::default()
    };
    let s = forms::scene("qwerty", &with_marks(&narrow("compact"), marks));
    let mut both = key(&s, "full/j").fates.clone();
    both.sort_by_key(|x| !x.0);
    assert_eq!(vec![(true, MarkFate::Sign), (false, MarkFate::AsSet)], both);
    assert!(key(&forms::scene("qwerty", &forms::env("qwerty", &forms::block())), "full/a").fates.is_empty());
    let form = all_forms().into_iter().find(|x| x.0 == "compact@360dp").unwrap().1;
    let env = forms::env("zhuyin", &form);
    let names: Vec<String> = named(&forms::scene("zhuyin", &env)).into_iter().map(|x| x.1).collect();
    let dropped = names.iter().any(|k| {
        let s = forms::scene("zhuyin", &with_marks(&env, down_marks(k, At::Bottom, text("现在…", Some("现…")))));
        key(&s, k).fates.iter().any(|x| !x.0 && x.1 == MarkFate::Dropped)
    });
    assert!(dropped, "some 大千 key leaves its set text out");
}

fn j_marks() -> MarkSettings {
    down_marks("full/j", At::Bottom, text("现在…", Some("现…")))
}

#[test]
fn the_sign_is_drawn_as_the_shortcut_icons_are() {
    let s = forms::scene("qwerty", &with_marks(&narrow("compact"), j_marks()));
    let icon = |k: &str, n: &str| {
        key(&s, k)
            .ops(false)
            .iter()
            .find_map(|o| match o {
                Op::Icon { name, bx, tint, .. } if name == n => Some((*bx, *tint)),
                _ => None,
            })
            .unwrap()
    };
    let sign = icon("full/j", SIGN);
    let copy = icon("full/c", "content-copy");
    assert_eq!((copy.0.width(), copy.0.height()), (sign.0.width(), sign.0.height()));
    assert_eq!(copy.1, sign.1);
}

#[test]
fn a_themes_own_sign_keeps_its_whole_square_apart() {
    // a theme's own short-text art, its ink not known, is kept apart as its whole square
    let env = with_marks(&narrow("compact"), j_marks());
    let j = |t: &Rc<Theme>| key(&forms::scene_in("qwerty", &env, t), "full/j").clone();
    let ink = |k: &KeyNode| {
        let t = k
            .ops(false)
            .iter()
            .find_map(|o| match o {
                Op::Text(t) if t.text == "j" => Some(t.clone()),
                _ => None,
            })
            .unwrap();
        let m = FixedMeasurer.measure_spaced(&t.text, &t.font, t.weight, t.size, t.letter_spacing).ink;
        Rect::new(t.x + m.left * t.scale_x, t.baseline + m.top, t.x + m.right * t.scale_x, t.baseline + m.bottom)
    };
    let sign = |k: &KeyNode| icon_boxes_of(k.ops(false)).into_iter().find(|x| x.0 == SIGN).map(|x| x.1);
    let built_in = j(&material_light());
    let square = sign(&built_in).unwrap();
    assert!(square.top < ink(&built_in).bottom, "the built-in sign's square reaches into the letter's ink: {square:?}");
    let base = material_light();
    let icons = oplus(&base.icons, &[(SHORT_TEXT.to_string(), "short.png".to_string())]);
    let themed = j(&Rc::new(Theme { icons, ..(*base).clone() }));
    let own = sign(&themed);
    let i = ink(&themed);
    assert!(
        own.is_none_or(|o| o.top >= i.bottom || o.left >= i.right || o.right <= i.left),
        "a theme's sign over j: {own:?}"
    );
    assert_eq!(vec![(false, if own.is_none() { MarkFate::Dropped } else { MarkFate::Sign })], themed.fates);
}

#[test]
fn a_text_with_room_is_not_drawn_shorter() {
    let s = owners(At::TopLeft, &["full/j", "full/k"]);
    assert!(drawn(&s, "full/k").contains(&"现在…".into()), "k: {:?}", drawn(&s, "full/k"));
}

#[test]
fn one_key_drawn_shorter_leaves_every_other_mark_as_it_was() {
    let with = owners(At::Bottom, &["full/j", "full/k"]);
    let without = owners(At::Bottom, &[]);
    let others = |s: &Scene| -> Vec<(Option<String>, Vec<Op>)> {
        s.keys
            .iter()
            .filter(|k| !matches!(k.shortcut.as_deref(), Some("full/j" | "full/k")))
            .map(|k| (k.shortcut.clone(), k.ops(false).to_vec()))
            .collect()
    };
    assert_eq!(others(&without), others(&with));
    assert!(
        ["full/j", "full/k"].iter().all(|n| drawn(&with, n).iter().any(|x| x == "现在…" || x == "现…" || x == SIGN)),
        "j and k draw it"
    );
}

fn all_drawn(board: &str, env: &Env, keys: &[String], at: At, up: bool, other_on: bool, n: usize) -> bool {
    let way = if up { "up" } else { "down" };
    let t: String = TEXT.chars().take(n).collect();
    let shown = if n > 2 { format!("{}…", t.chars().take(2).collect::<String>()) } else { t.clone() };
    let shorter = if n > 1 { Some(format!("{}…", t.chars().take(1).collect::<String>())) } else { None };
    let marks = MarkSettings {
        up_at: if up { at } else { at.yielded() },
        down_at: if up { at.yielded() } else { at },
        up_on: up || other_on,
        down_on: !up || other_on,
        shortcuts: set(&keys
            .iter()
            .map(|k| (format!("{k}:{way}"), text(&shown, shorter.as_deref())))
            .collect::<Vec<_>>()),
        user: keys.iter().map(|k| format!("{k}:{way}")).collect(),
        ..MarkSettings::default()
    };
    let s = forms::scene(board, &with_marks(env, marks));
    named(&s).into_iter().all(|(k, _)| {
        k.ops(false).iter().any(|o| match o {
            Op::Text(x) => x.text == shown || Some(&x.text) == shorter.as_ref(),
            Op::Icon { name, .. } => name == SIGN,
            _ => false,
        })
    })
}

fn missing(other_on: bool) -> Vec<String> {
    let ats = [At::TopRight, At::BottomRight, At::TopLeft, At::BottomLeft, At::Top, At::Bottom];
    let mut out = Vec::new();
    for board in BOARDS {
        for (form, f) in all_forms() {
            let env = forms::env(board, &f);
            let mut keys: Vec<String> = named(&forms::scene(board, &env)).into_iter().map(|x| x.1).collect();
            keys.sort();
            keys.dedup();
            for n in 1..=LONGEST {
                let fails = ats
                    .iter()
                    .any(|&at| [true, false].iter().any(|&up| !all_drawn(board, &env, &keys, at, up, other_on, n)));
                if fails {
                    out.push(format!("{board} {form} {}", if n > 2 { "long".to_string() } else { n.to_string() }));
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

// the synthetic measurer's results (Forms), not a phone's fonts: where not even the sign has room
fn no_room() -> Vec<String> {
    ["1", "2", "long"].iter().map(|x| format!("zhuyin compact@360dp {x}")).collect()
}

#[test]
fn a_set_text_is_drawn_on_every_key() {
    assert_eq!(no_room(), missing(false));
}

#[test]
fn a_set_text_beats_the_built_in_mark_it_meets() {
    assert_eq!(no_room(), missing(true));
}

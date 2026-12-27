//! Backspace marks, command text marks.
mod common;
use common::*;
use std::collections::BTreeSet;
use std::rc::Rc;
use youmo_scene::engine::content::SHORTCUT_ICON_DP;
use youmo_scene::engine::drawn::{Drawn, Part, PlacedText};
use youmo_scene::engine::env::{Env, MarkSettings};
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::icons::{self, SHORT_TEXT};
use youmo_scene::kt::oplus;
use youmo_scene::rules::key_mark_yield::MAX_CLASS_SHRINK;
use youmo_scene::rules::key_marks::At;
use youmo_scene::scene::{KeyNode, MarkFate, Op, Scene};
use youmo_scene::shape::Rect;
use youmo_scene::theme::Theme;

fn bs_icons(s: &Scene, id: &str) -> Vec<(String, Rect)> {
    icon_boxes(s, id)
}

fn set(s: &[&str]) -> BTreeSet<String> {
    s.iter().map(|x| x.to_string()).collect()
}

fn names_of(i: &[(String, Rect)]) -> BTreeSet<String> {
    i.iter().map(|x| x.0.clone()).collect()
}

fn get<'a>(i: &'a [(String, Rect)], name: &str) -> Option<&'a Rect> {
    i.iter().find(|x| x.0 == name).map(|x| &x.1)
}

fn at(e: &Env, up: At, down: At) -> Env {
    let mut e = e.clone();
    e.marks.up_at = up;
    e.marks.down_at = down;
    e
}

/// Forms.floating at density [d], the same dp.
fn floating_at(d: f64) -> Env {
    let f = forms::floating();
    let k = d / forms::DENSITY;
    Env { width: f.width * k, height: f.height * k, density: d, ..f }
}

type Marks = fn(&str) -> Vec<&'static str>;
type Placement<'a> = (&'a str, Option<(At, At)>, Vec<&'a str>, bool, Marks);

const FLOATING_BOARDS: [&str; 8] = ["qwerty", "k14", "k18", "nine", "number", "symbols", "zhuyin", "zhuyin-nine"];

// ⌫'s two marks on the floating boards: which are drawn where they are set
#[test]
fn a_floating_boards_backspace_draws_its_marks_where_they_are_set() {
    // (why, where set, boards, 清除 right and 恢复 left, the marks of a board)
    let mut with_stroke = FLOATING_BOARDS.to_vec();
    with_stroke.push("stroke");
    let placements: [Placement; 3] = [
        // kept off ⌫'s paths, not its square, so the narrow ⌫s of floating 大千 and 注音九键 draw both too
        ("上滑 右上, 下滑 左上 (the defaults)", None, with_stroke, true, |_| vec!["delete-sweep", "restore"]),
        ("下滑 at 右下", Some((At::TopRight, At::BottomRight)), FLOATING_BOARDS.to_vec(), false, |_| {
            vec!["delete-sweep", "restore"]
        }),
        // 恢复 under ⌫'s paths meets them on the narrow ⌫s of floating 大千 and 注音九键 only
        (
            "下滑 at 左下: 恢复 left out only on 注音",
            Some((At::TopRight, At::BottomLeft)),
            FLOATING_BOARDS.to_vec(),
            false,
            |b| {
                if b.starts_with("zhuyin") { vec!["delete-sweep"] } else { vec!["delete-sweep", "restore"] }
            },
        ),
    ];
    for (why, place, boards, sides, marks) in placements {
        for board in boards {
            for d in [2.0, 2.625, 2.75, 3.5] {
                let e = forms::env(board, &floating_at(d));
                let e = place.map_or(e.clone(), |(u, dn)| at(&e, u, dn));
                let s = forms::scene(board, &e);
                let icons = bs_icons(&s, "backspace");
                let mut want = marks(board);
                want.push("backspace");
                assert_eq!(set(&want), names_of(&icons), "{board}, {why} at {d}");
                if !sides {
                    continue;
                }
                let f = face(&s, "backspace");
                let mid = (f.left + f.right) / 2.0;
                if let Some(b) = get(&icons, "delete-sweep") {
                    assert!(b.left > mid, "{board} at {d}: 清除 top right {b:?}");
                }
                if let Some(b) = get(&icons, "restore") {
                    assert!(b.right < mid, "{board} at {d}: 恢复 top left {b:?}");
                }
            }
        }
    }
}

#[test]
fn a_backspace_drawing_another_icon_pressed_keeps_its_whole_square_apart() {
    // the marks are placed once for every state: an icon the pressed key swaps in has other paths, so neither's count
    let b = forms::block();
    let e = forms::env("number", &Env { height: b.height * 26.0 / 30.0, ..b });
    let env = at(&e, At::Top, At::Bottom);
    let t = material_light();
    let square = Rc::new(Theme { icons: vec![("backspace".into(), "M0 0h24v24H0z".into())], ..(*t).clone() });
    let pressed = theme(&["<style select=\"key[role=backspace]:pressed icon\" content=\"icon(delete-sweep)\"/>"]);
    let drawn: Vec<Vec<(String, Rect)>> =
        [t, square, pressed].iter().map(|th| bs_icons(&forms::scene_in("number", &env, th), "backspace")).collect();
    assert_eq!(drawn[1], drawn[2]);
    assert!(drawn[0] != drawn[1], "the case: its paths and its square place them apart, {:?} {:?}", drawn[0], drawn[1]);
}

#[test]
fn a_floating_boards_backspace_one_over_the_other_keeps_both_its_icons_their_class_one_size() {
    for d in [2.0, 2.625, 2.75, 3.5] {
        for board in ["qwerty", "k14", "k18", "zhuyin-nine", "number", "symbols"] {
            let f = Env {
                marks: MarkSettings { up_at: At::TopLeft, down_at: At::BottomLeft, ..MarkSettings::default() },
                ..floating_at(d)
            };
            let s = forms::scene(board, &forms::env(board, &f));
            let at = format!("{board} at {d}");
            let icons = bs_icons(&s, "backspace");
            assert_eq!(set(&["backspace", "delete-sweep", "restore"]), names_of(&icons), "{at}");
            let bx = |n: &str| *get(&icons, n).unwrap();
            let w = bx("backspace").width();
            assert!(
                w >= 24.0 * d * (1.0 - MAX_CLASS_SHRINK) - 0.01 && w <= 24.0 * d + 0.01,
                "the icon within its class's cap {at}: {w}"
            );
            let (b, r) = (ink("backspace", &bx("backspace")), ink("restore", &bx("restore")));
            assert!(b.left >= r.right || b.bottom <= r.top, "the icon clear of them {at}: {b:?} {r:?}");
            assert_eq!(bx("delete-sweep").width(), bx("restore").width(), "{at}");
            assert!(bx("delete-sweep").width() <= (SHORTCUT_ICON_DP * d + 0.5).floor() + 0.01, "no larger {at}");
        }
    }
}

// @Uat("KB-89")
#[test]
fn backspaces_icon_stays_where_it_is_between_marks_on_opposite_sides() {
    // between marks on opposite sides ⌫ stays where it is drawn without them and they give way (tightest: the number pad
    // at 矮, 26%); with one left out it may step straight away from the other, as from two on one side
    let opposite =
        [(At::Top, At::Bottom), (At::Bottom, At::Top), (At::TopRight, At::BottomLeft), (At::TopLeft, At::BottomRight)];
    let b = forms::block();
    let short = Env { height: b.height * 26.0 / 30.0, ..b };
    let mut all: Vec<(String, Env)> = forms::all().into_iter().map(|(n, e)| (n.to_string(), e)).collect();
    all.push(("short".into(), short.clone()));
    all.push((
        "short-3.5".into(),
        Env {
            width: short.width * 3.5 / forms::DENSITY,
            height: short.height * 3.5 / forms::DENSITY,
            density: 3.5,
            ..short.clone()
        },
    ));
    for (name, form) in &all {
        for board in ["qwerty", "nine", "k14", "k18", "number", "symbols", "zhuyin", "zhuyin-nine", "stroke"] {
            let e = forms::env(board, form);
            let alone =
                *get(&bs_icons(&forms::scene(board, &at(&e, At::None, At::None)), "backspace"), "backspace").unwrap();
            // landscape and 紧凑 draw 顶部 and 底部 in corners on one side
            for (up, down) in
                opposite.iter().copied().filter(|(u, _)| u.corner().is_some() || !(form.landscape || form.compact))
            {
                let at_ = format!("{board} {name} {up:?}/{down:?}");
                let drawn = bs_icons(&forms::scene(board, &at(&e, up, down)), "backspace");
                let icon = *get(&drawn, "backspace").unwrap();
                let marks: Vec<&(String, Rect)> = drawn.iter().filter(|x| x.0 != "backspace").collect();
                // each kept off the other's paths, not its square
                let ink_ = icons::ink("backspace").unwrap().of(&icon);
                for (n, bx) in &marks {
                    let b = icons::ink(n).unwrap().of(bx);
                    assert!(
                        b.right <= ink_.left || b.left >= ink_.right || b.bottom <= ink_.top || b.top >= ink_.bottom,
                        "{at_}: {n} {b:?} over {ink_:?}"
                    );
                }
                // ⌫'s paths are 18 of its 24 units down: at 矮 both are drawn over and under it
                if board == "number" && name.starts_with("short") && up.corner().is_none() {
                    assert_eq!(2, marks.len(), "{at_}: {marks:?}");
                }
                if up.corner().is_none() {
                    assert!((alone.center_x() - icon.center_x()).abs() <= 0.5, "{at_}: ⌫ aside, {alone:?} to {icon:?}");
                }
                if marks.len() == 2 {
                    assert!(
                        (alone.center_x() - icon.center_x()).abs() <= 0.5,
                        "{at_}: ⌫ across, {alone:?} to {icon:?}"
                    );
                    assert!(
                        (alone.center_y() - icon.center_y()).abs() <= 0.5,
                        "{at_}: ⌫ up or down, {alone:?} to {icon:?}"
                    );
                }
            }
        }
    }
}

// A command's slot drawn as its short name: as a set text is, its own icon where the name has no room.
// a 360 dp phone
const NARROW: f64 = 3.0;

fn named(text: &str, icon: &str) -> MarkContent {
    MarkContent::text(text, None, Some(icon.into()))
}

fn key(form: &str, key: &str, mark: MarkContent, at: At, density: Option<f64>) -> KeyNode {
    let f = forms::form(form);
    let f = match density {
        None => f,
        Some(d) => Env { density: d, ..f },
    };
    let env = forms::env("qwerty", &f);
    let marks = MarkSettings {
        up_at: at.yielded(),
        down_at: at,
        shortcuts: oplus(&preset_marks(), &[(format!("{key}:down"), mark)]),
        user: vec![format!("{key}:down")],
        ..MarkSettings::default()
    };
    forms::scene("qwerty", &Env { marks, ..env }).keys.into_iter().find(|k| k.shortcut.as_deref() == Some(key)).unwrap()
}

fn drawn(k: &KeyNode) -> Vec<String> {
    k.ops(false)
        .iter()
        .filter_map(|o| match o {
            Op::Text(t) => Some(t.text.clone()),
            Op::Icon { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

fn fates(f: MarkFate) -> Vec<(bool, MarkFate)> {
    vec![(false, f)]
}

#[test]
fn the_ladder_is_the_commands_icon_alone() {
    assert_eq!(vec![MarkContent::Icon("content-copy".into())], named("复制", "content-copy").ladder());
    assert_eq!(
        vec![MarkContent::text("现…", None, None), MarkContent::Icon(SHORT_TEXT.into())],
        MarkContent::text("现在…", Some("现…".into()), None).ladder()
    );
}

// @Uat("KB-119")
#[test]
fn a_commands_name_is_drawn_where_its_icon_was() {
    let c = key("block", "full/c", named("复制", "content-copy"), At::TopLeft, None);
    assert!(drawn(&c).contains(&"复制".into()), "c draws {:?}", drawn(&c));
    assert!(!drawn(&c).contains(&"content-copy".into()));
    assert_eq!(fates(MarkFate::AsSet), c.fates);
    let icon = key("block", "full/c", MarkContent::Icon("content-copy".into()), At::TopLeft, None);
    assert!(drawn(&icon).contains(&"content-copy".into()));
}

// @Uat("KB-120")
#[test]
fn a_name_with_no_room_is_the_commands_icon() {
    let j = key("compact", "full/j", named("现在怎么样", "content-paste"), At::Bottom, Some(NARROW));
    assert!(drawn(&j).contains(&"content-paste".into()), "j draws {:?}", drawn(&j));
    assert!(drawn(&j).iter().all(|x| !x.starts_with('现')), "j draws {:?}", drawn(&j));
    assert_eq!(fates(MarkFate::Sign), j.fates);
}

// FakeMeasurer's 0.6 em advance: 「Paste」 is squeezed to 0.68 of itself on a phone's key, past 0.65 one-handed
// @Uat("KB-120")
#[test]
fn a_name_squeezed_past_reading_is_the_commands_icon() {
    let block = key("block", "full/c", named("Paste", "content-paste"), At::TopLeft, None);
    assert!(drawn(&block).contains(&"Paste".into()), "c draws {:?}", drawn(&block));
    let narrow = key("one-handed-left", "full/c", named("Paste", "content-paste"), At::TopLeft, None);
    assert!(
        drawn(&narrow).contains(&"content-paste".into()) && !drawn(&narrow).contains(&"Paste".into()),
        "c draws {:?}",
        drawn(&narrow)
    );
    assert_eq!(fates(MarkFate::Sign), narrow.fates);
    let own = key("one-handed-left", "full/c", MarkContent::text("Paste", None, None), At::TopLeft, None);
    assert!(drawn(&own).contains(&"Paste".into()), "a text of the user's own is squeezed as before: {:?}", drawn(&own));
}

// the label's ladder as a set text's, its last rung the command's icon, not the short-text sign; squeezed
// a user's alias, a command's or a text's, reads as a name: whole, squeezed only so far, then cut, then the sign
// @Uat("KB-141")
#[test]
fn a_users_alias_is_drawn_as_a_name_then_cut_then_its_sign() {
    for sign in ["content-paste", SHORT_TEXT] {
        let text = |t: &str, s: &str| MarkContent::Text {
            text: t.into(),
            shorter: Some(s.into()),
            shortest: None,
            sign: sign.into(),
            named: true,
        };
        let fits = text("输入法", "输入…");
        let b = drawn(&key("block", "full/j", fits, At::Bottom, None));
        assert!(b.contains(&"输入法".into()), "block: {b:?}");
        let long = text("现在几点了呢", "现在…");
        assert_eq!(
            fates(MarkFate::Shortened("现在…".into())),
            key("block", "full/j", long.clone(), At::Bottom, None).fates
        );
        for form in ["split", "compact"] {
            let k = key(form, "full/j", long.clone(), At::Bottom, Some(NARROW));
            assert!(drawn(&k).contains(&sign.to_string()), "{form}: {:?}", drawn(&k));
            assert_eq!(fates(MarkFate::Sign), k.fates, "{form}");
        }
    }
}

// its place settled on the loose cell, its squeeze on the snapped one: never past the place's right
#[test]
fn a_name_wider_than_its_place_is_squeezed_into_it() {
    let t = PlacedText {
        text: "Paste".into(),
        x: 10.0,
        baseline: 20.0,
        size: 10.0,
        scale_x: 0.7,
        font: "sans".into(),
        weight: 400,
        part: Part::Shortcut,
        spacing: 0.0,
    };
    let name = Drawn { texts: vec![t], icons: Vec::new(), ink: Rect::new(11.0, 10.0, 51.0, 21.0) };
    let out = name.mark_at(Rect::new(100.0, 10.0, 139.0, 21.0), 1.0, None);
    assert!((0.7 * 39.0 / 40.0 - out.texts[0].scale_x).abs() <= 1e-9);
    assert!((100.0 - 39.0 / 40.0 - out.texts[0].x).abs() <= 1e-9);
    assert_eq!(
        0.7,
        name.mark_at(Rect::new(100.0, 10.0, 140.0, 21.0), 1.0, None).texts[0].scale_x,
        "as wide as its place: as it was"
    );
}

//! Kotlin PlaceTest: where each key of a board goes, and what it takes of the touches.
mod common;
use common::*;
use youmo_scene::engine::env::Env;
use youmo_scene::engine::scene_builder::SIDE_BUTTONS;
use youmo_scene::layout::reader::NAMESPACE;
use youmo_scene::rules::split_keyboard::{self, Dock, ONE_HANDED_SHARE, Sizes};
use youmo_scene::scene::{KeyNode, Scene};
use youmo_scene::scene_text;
use youmo_scene::shape::{Point, Rect, Shape};

fn near(expected: f64, actual: f64, what: &str) {
    assert!((expected - actual).abs() <= 1e-6, "{what}: expected {expected}, was {actual}");
}

// a key's edge inside the board: on the whole pixel nearest where it falls (Place's edges)
fn edge(expected: f64, actual: f64, what: &str) {
    near((expected + 0.5).floor(), actual, what);
}

fn span(left: f64, width: f64, actual: Rect, what: &str) {
    edge(left, actual.left, &format!("{what} left"));
    edge(left + width, actual.right, &format!("{what} right"));
}

fn key<'a>(s: &'a Scene, id: &str) -> &'a KeyNode {
    copy(s, id, 0)
}

fn copy<'a>(s: &'a Scene, id: &str, n: i32) -> &'a KeyNode {
    s.keys.iter().find(|k| k.id == id && k.copy == n).unwrap_or_else(|| panic!("no {id} {n}"))
}

fn hit(k: &KeyNode) -> Rect {
    match &k.hit {
        Shape::Rect(b, _) => *b,
        h => panic!("{h:?}"),
    }
}

fn at(s: &Scene, x: f64, y: f64) -> Option<&str> {
    s.key_at(x, y).map(|k| k.id.as_str())
}

fn board(columns: &str, rows: &str) -> String {
    format!(r#"<keyboard xmlns="{NAMESPACE}" id="t" name="t" family="symbols" columns="{columns}">{rows}</keyboard>"#)
}

fn drawn(env: &Env, columns: &str, rows: &str) -> Scene {
    scene_of(env, &layout(&board(columns, rows)), &material_light())
}

fn qwerty_at(env: &Env) -> Scene {
    scene(env, &material_light())
}

#[test]
fn letters_are_a_tenth_of_the_width_rows_a_quarter_of_the_height_rule_d1() {
    let s = qwerty_at(&portrait());
    assert_eq!(Rect::new(0.0, 0.0, 108.0, 180.0), key(&s, "q").bounds);
    assert_eq!(Rect::new(972.0, 0.0, 1080.0, 180.0), key(&s, "p").bounds);
    assert_eq!(Rect::new(0.0, 540.0, 130.0, 720.0), key(&s, "symbols").bounds);
}

#[test]
fn a_short_row_is_centred_its_blanks_the_end_keys_hit_rule_a1() {
    let s = qwerty_at(&portrait());
    near(54.0, key(&s, "a").bounds.left, "A's cell");
    near(1026.0, key(&s, "l").bounds.right, "L's cell");
    assert_eq!(0.0, hit(key(&s, "a")).left, "the blank before A is A's (user's P0 decision)");
    assert_eq!(1080.0, hit(key(&s, "l")).right);
    assert_eq!(Some("a"), at(&s, 10.0, 200.0));
    assert_eq!(Some("l"), at(&s, 1075.0, 200.0));
    let mut e = portrait();
    e.input = Default::default();
    e.input.ime = Some("shuangpin".into());
    e.input.scheme_types = vec!["semicolon".into()];
    let shuangpin = qwerty_at(&e);
    assert_eq!(0.0, key(&shuangpin, "a").bounds.left);
    assert_eq!(Some("semicolon"), at(&shuangpin, 1075.0, 200.0));
}

#[test]
fn the_space_fills_what_is_left() {
    let s = qwerty_at(&portrait());
    span(129.6 * 2.0 + 108.0, 3.1 * 108.0, key(&s, "space").bounds, "space");
    let mut e = portrait();
    e.input = Default::default();
    e.input.lang_key = false;
    let no_lang = qwerty_at(&e);
    span(129.6 * 2.0 + 108.0, 4.1 * 108.0, key(&no_lang, "space").bounds, "space");
}

// as the app's views were laid out: rows 175.5 px tall are 176, 175, 176, 175
#[test]
fn edges_inside_the_board_on_whole_pixels() {
    let env = portrait();
    for e in [Env { height: 702.0, ..env.clone() }, landscape(), Env { width: 1079.0, height: 701.0, ..env.clone() }] {
        let s = qwerty_at(&e);
        for k in &s.keys {
            for v in [k.bounds.left, k.bounds.top, k.bounds.right, k.bounds.bottom] {
                assert!(v == 0.0 || v == e.width || v == e.height || v == v.floor(), "{}: {v}", k.id);
            }
        }
    }
    let s = qwerty_at(&Env { height: 702.0, ..env });
    assert_eq!(
        vec![0.0, 176.0, 351.0, 527.0],
        ["q", "a", "z", "space"].iter().map(|id| key(&s, id).bounds.top).collect::<Vec<_>>()
    );
}

#[test]
fn the_hit_covers_every_point_once_the_gaps_inside_keys_included() {
    let env = portrait();
    let s = qwerty_at(&env);
    let mut y = 1.0;
    while y < env.height {
        let mut x = 0.5;
        while x < env.width {
            assert_eq!(1, s.keys.iter().filter(|k| k.hit.contains(x, y)).count(), "({x}, {y})");
            x += 7.0;
        }
        y += 11.0;
    }
    assert_eq!(Some("q"), at(&s, 107.0, 5.0));
    assert_eq!(Some("w"), at(&s, 108.0, 5.0));
    // a finger's centre reported a pixel out counts as on the edge
    assert_eq!(Some("q"), at(&s, -1.0, 5.0));
    let last = s.keys.iter().rev().find(|k| k.bounds.left == 0.0).map(|k| k.id.as_str());
    assert_eq!(last, at(&s, 5.0, env.height + 1.0));
    assert_eq!(Some("p"), at(&s, env.width, 5.0));
}

#[test]
fn indents_gaps_heights_and_overflow() {
    let env = portrait();
    let s = drawn(
        &env,
        "10",
        concat!(
            r#"<row height="2" indent="1" end-indent="1"><key id="a" label="a" width="2"/><gap width="2"/><key id="b" label="b" width="2"/></row>"#,
            r#"<row><key id="c" label="c" width="fill"/><key id="d" label="d" width="fill"/><gap width="fill"/></row>"#
        ),
    );
    assert_eq!(Rect::new(216.0, 0.0, 432.0, 480.0), key(&s, "a").bounds);
    assert_eq!(Rect::new(0.0, 0.0, 432.0, 480.0), hit(key(&s, "a")), "an indent's blank is the end key's too");
    assert_eq!(Rect::new(648.0, 0.0, 1080.0, 480.0), hit(key(&s, "b")));
    assert_eq!(None, at(&s, 500.0, 100.0), "a <gap> takes no touch");
    near(360.0, key(&s, "c").bounds.width(), "three fills share the row");
    assert_eq!(None, at(&s, 900.0, 600.0), "the gap at the row's end is not a key's");
    let over = layout(&board("10", r#"<row><key id="a" label="a" width="6"/><key id="b" label="b" width="6"/></row>"#));
    let s = scene_of(&env, &over, &material_light());
    near(540.0, key(&s, "a").bounds.width(), "squeezed to the board");
    assert_eq!(1080.0, key(&s, "b").bounds.right);
    assert!(s.warnings.len() == 1 && s.warnings[0].message.contains("12 units wide"), "{:?}", s.warnings);
    let inset = layout(&board("10", r#"<row indent="4" end-indent="1"><key id="a" label="a" width="15"/></row>"#));
    let s = scene_of(&env, &inset, &material_light());
    let a = key(&s, "a").bounds;
    assert_eq!((216.0, 1026.0), (a.left, a.right), "indents as well");
}

#[test]
fn slots_are_placed_not_drawn() {
    let s = drawn(
        &portrait(),
        "10",
        r#"<row><slot id="pad" kind="handwriting-pad" width="8"/><key id="a" label="a" width="2"/></row>"#,
    );
    assert_eq!(1, s.slots.len());
    assert_eq!(Rect::new(0.0, 0.0, 864.0, 720.0), s.slots[0].bounds);
    assert_eq!("handwriting-pad", s.slots[0].kind);
    assert_eq!(None, at(&s, 10.0, 10.0));
}

#[test]
fn anchor_and_up_rule_v2_section31() {
    let s = qwerty_at(&portrait());
    let q = key(&s, "q");
    assert_eq!(Point { x: 54.0, y: 90.0 }, q.anchor);
    assert_eq!(Point { x: 0.0, y: -1.0 }, q.up);
}

#[test]
fn split_halves_five_keys_each_g_and_v_on_both() {
    let e = landscape();
    let s = qwerty_at(&e);
    let sizes = Sizes::new(914);
    near(0.4, sizes.gap, "914 dp: 1 - 480/914 over the most, 0.4");
    let letter = e.width * sizes.letter;
    span(0.0, letter, key(&s, "q").bounds, "q");
    span(0.0, letter, key(&s, "shift").bounds, "⇧ as wide as a letter (TextKeyboard.Split)");
    edge(e.width - letter * 5.0, key(&s, "y").bounds.left, "y");
    assert!(s.keys.iter().any(|k| k.id == "g" && k.copy == 1));
    assert!(s.keys.iter().any(|k| k.id == "v" && k.copy == 1));
    edge(e.width - letter * 5.0, copy(&s, "g", 1).bounds.left, "g");
    assert_eq!(None, at(&s, e.width / 2.0, 10.0), "the room between the halves takes no touch");
    span(0.0, 1.2 * letter, key(&s, "symbols").bounds, "symbols");
    assert_eq!(Some("space"), at(&s, e.width / 2.0, e.height - 1.0));
}

// k14's 100 columns: a row not halved is as much narrower as ten letters are, not squeezed back over the board's width
#[test]
fn a_five_key_row_scales_whatever_the_columns() {
    let e = landscape();
    let own = test_data("k14.xml")
        .replace("id=\"k14\"", "id=\"mine\" on-split=\"split\"")
        .replace("<row>", "<row split=\"halves\">")
        .replace("<include src=\"grouped-bottom\"/>", "");
    let s = scene_of(&e, &layout(&own), &material_light());
    let by = Sizes::new(914).letter * 10.0;
    near(0.6, by, "ten letters");
    let left = e.width * (1.0 - by) / 2.0;
    span(left, e.width * 0.2 * by, key(&s, "r1c1").bounds, "r1c1");
    edge(e.width - left, key(&s, "r1c5").bounds.right, "r1c5");
    span(left, e.width * 0.15 * by, key(&s, "apostrophe").bounds, "分词");
}

#[test]
fn split_after_keys_follow_the_right_half() {
    let mut e = landscape();
    e.input = Default::default();
    e.input.ime = Some("table".into());
    e.input.table = Some("wubi".into());
    e.input.table_extra = Some("semicolon".into());
    let s = qwerty_at(&e);
    let letter = e.width * Sizes::new(914).letter;
    near(e.width, key(&s, "semicolon").bounds.right, "semicolon");
    edge(e.width - letter * 6.0, copy(&s, "g", 1).bounds.left, "the right half six keys, the room giving way");
}

#[test]
fn a_board_that_does_not_split_goes_to_a_side() {
    let l = layout(&board("10", r#"<row><key id="a" label="a" width="10"/></row>"#));
    let e = landscape();
    let s = scene_of(&e, &l, &material_light());
    let w = split_keyboard::dock_width(914) as f64 * e.density;
    near(w, key(&s, "a").bounds.width(), "a");
    near(e.width, key(&s, "a").bounds.right, "a");
    let side: Vec<_> = s.slots.iter().filter(|x| x.kind == SIDE_BUTTONS).collect();
    assert_eq!(1, side.len());
    near(e.width - w, side[0].bounds.right, "side");
    assert_eq!(None, at(&s, 5.0, 5.0));
    let whole = scene_of(&Env { split: false, ..e.clone() }, &l, &material_light());
    near(e.width, key(&whole, "a").bounds.width(), "whole");
}

#[test]
fn one_handed_boards_go_to_their_side() {
    let env = portrait();
    let left = qwerty_at(&Env { one_handed: Dock::Left, ..env.clone() });
    let w = (env.width_dp() as f64 * ONE_HANDED_SHARE) as i32 as f64 * env.density;
    near(w, left.board.right, "board");
    near(0.0, key(&left, "q").bounds.left, "q");
    near(w, left.keys.iter().map(|k| k.bounds.right).fold(f64::MIN, f64::max), "rightmost");
    let right = qwerty_at(&Env { one_handed: Dock::Right, ..env.clone() });
    near(env.width - w, right.board.left, "board");
    near(env.width - w, right.keys.iter().map(|k| k.bounds.left).fold(f64::MAX, f64::min), "leftmost");
    assert_eq!(1, right.slots.iter().filter(|x| x.kind == SIDE_BUTTONS).count());
}

#[test]
fn a_halves_row_of_other_than_nine_or_ten_keys_is_scaled() {
    let keys: String = (1..=8).map(|i| format!(r#"<key id="k{i}" label="{i}"/>"#)).collect();
    let l = layout(
        &board("8", &format!(r#"<row split="halves">{keys}</row>"#))
            .replace(r#"columns="8""#, r#"columns="8" on-split="split""#),
    );
    let e = landscape();
    let s = scene_of(&e, &l, &material_light());
    assert!(s.warnings.len() == 1 && s.warnings[0].message.contains("not 9 or 10"), "{:?}", s.warnings);
    // the row as wide as ten letters, eight keys of it
    let wide = e.width * Sizes::new(914).letter * 10.0 / 8.0;
    for (i, k) in s.keys.iter().enumerate() {
        span(e.width / 2.0 + (i as f64 - 4.0) * wide, wide, k.bounds, &k.id);
    }
    near(e.width / 2.0, (key(&s, "k4").bounds.right + key(&s, "k5").bounds.left) / 2.0, "middle");
}

#[test]
fn an_item_across_rows_keeps_its_side_of_the_rows_below() {
    let env = portrait();
    let s = drawn(
        &env,
        "10",
        concat!(
            r#"<row><slot id="side" kind="nine-side" width="2" rows="2"/><key id="a" label="a" width="fill"/></row>"#,
            r#"<row><key id="b" label="b" width="4"/><key id="c" label="c" width="4"/></row>"#,
            r#"<row><key id="d" label="d" width="10"/></row>"#
        ),
    );
    let unit = env.width / 10.0;
    let side = s.slots.iter().find(|x| x.id.as_deref() == Some("side")).expect("side").bounds;
    near(0.0, side.left, "left");
    near(2.0 * unit, side.right, "right");
    near(key(&s, "b").bounds.bottom, side.bottom, "two rows tall");
    near(2.0 * unit, key(&s, "b").bounds.left, "the row below starts at its edge");
    near(2.0 * unit, hit(key(&s, "b")).left, "and its hit too");
    near(0.0, key(&s, "d").bounds.left, "the row under both is whole");
    assert_eq!(None, at(&s, 5.0, side.center_y()));
}

#[test]
fn a_key_across_rows_takes_its_rows_touches() {
    let env = portrait();
    let s = drawn(
        &env,
        "4",
        concat!(
            r#"<row><key id="a" label="a" width="1"/><key id="b" label="b" width="fill"/><key id="del" label="x" width="1"/></row>"#,
            r#"<row><key id="c" label="c" width="fill"/><key id="go" label="go" width="1" rows="3"/></row>"#,
            r#"<row><key id="d" label="d" width="fill"/></row>"#,
            r#"<row><key id="e" label="e" width="1" rows="1"/><key id="f" label="f" width="fill"/></row>"#
        ),
    );
    let unit = env.width / 4.0;
    let go = key(&s, "go");
    near(3.0 * unit, go.bounds.left, "left");
    near(env.width, go.bounds.right, "right");
    near(key(&s, "c").bounds.top, go.bounds.top, "its first row's top");
    near(env.height, go.bounds.bottom, "down to the last row's foot");
    near(key(&s, "c").bounds.bottom, go.head.bottom, "its bubble over its first row");
    near(go.bounds.top, go.head.top, "head");
    assert_eq!(go.bounds, hit(go), "its whole cell takes its touch");
    for id in ["c", "d", "f"] {
        near(3.0 * unit, key(&s, id).bounds.right, &format!("{id} ends at its edge"));
    }
    near(3.0 * unit, hit(key(&s, "f")).right, "and its hit too");
    assert_eq!(Some("go"), at(&s, env.width - 5.0, env.height - 5.0));
    assert_eq!(Some("go"), at(&s, 3.0 * unit + 1.0, key(&s, "d").bounds.center_y()));
    assert_eq!(Some("d"), at(&s, 3.0 * unit - 1.0, key(&s, "d").bounds.center_y()));
    assert_eq!(key(&s, "a").bounds, key(&s, "a").head);
}

#[test]
fn a_key_across_rows_first_in_its_row_keeps_the_left_side() {
    let env = portrait();
    let s = drawn(
        &env,
        "4",
        concat!(
            r#"<row><key id="tall" label="t" width="1" rows="2"/><key id="a" label="a" width="fill"/></row>"#,
            r#"<row><key id="b" label="b" width="fill"/></row>"#
        ),
    );
    let unit = env.width / 4.0;
    near(unit, key(&s, "b").bounds.left, "the row below starts at its edge");
    near(unit, hit(key(&s, "b")).left, "hit");
    near(env.height, key(&s, "tall").bounds.bottom, "tall");
    assert_eq!(Some("tall"), at(&s, 1.0, env.height - 1.0));
}

#[test]
fn a_key_across_rows_inside_its_row_lays_out() {
    let env = portrait();
    let s = drawn(
        &env,
        "3",
        concat!(
            r#"<row><key id="a" label="a" width="1"/><key id="mid" label="m" width="1" rows="2"/><key id="b" label="b" width="1"/></row>"#,
            r#"<row><key id="c" label="c" width="fill"/><key id="d" label="d" width="fill"/></row>"#
        ),
    );
    let unit = env.width / 3.0;
    let mid = key(&s, "mid");
    edge(unit, mid.bounds.left, "mid left");
    edge(2.0 * unit, mid.bounds.right, "mid right");
    near(env.height, mid.bounds.bottom, "down to the last row's foot");
    near(key(&s, "a").bounds.bottom, mid.head.bottom, "its bubble over its first row");
    near(0.0, key(&s, "c").bounds.left, "c left");
    edge(unit, key(&s, "c").bounds.right, "c right");
    edge(2.0 * unit, key(&s, "d").bounds.left, "d left");
    near(env.width, key(&s, "d").bounds.right, "d right");
    edge(unit, hit(key(&s, "c")).right, "c's touch ends at its edge");
    edge(2.0 * unit, hit(key(&s, "d")).left, "d's begins at its other");
    assert_eq!(Some("mid"), at(&s, 1.5 * unit, key(&s, "c").bounds.center_y()));
}

#[test]
fn a_key_reaching_into_the_room_of_one_across_rows_is_a_problem() {
    let l = layout(&board(
        "4",
        concat!(
            r#"<row><key id="a" label="a" width="1"/><key id="mid" label="m" width="1" rows="2"/><key id="b" label="b" width="2"/></row>"#,
            r#"<row><key id="c" label="c" width="1.5"/><key id="d" label="d" width="1"/></row>"#
        ),
    ));
    let b = built(&portrait(), &l);
    assert!(b.problems().iter().any(|p| p.to_string().contains("reaches into")), "{:?}", b.problems());
}

// a key n units wide takes the row above's edges of n one-unit keys; the layout maker's drag snaps on these same edges
#[test]
fn a_key_n_units_wide_takes_n_columns() {
    let env = portrait();
    let two =
        |columns: &str, top: &str, under: &str| drawn(&env, columns, &format!("<row>{top}</row><row>{under}</row>"));
    let ones: String = (0..10).map(|i| format!(r#"<key id="t{i}" label="{i}" width="1"/>"#)).collect();
    let s = two(
        "10",
        &ones,
        r#"<key id="two" label="2" width="2"/><key id="half" label="h" width="0.5"/><key id="more" label="m" width="1.5"/><key id="rest" label="r" width="fill"/>"#,
    );
    let unit = env.width / 10.0;
    assert_eq!(key(&s, "t0").bounds.left, key(&s, "two").bounds.left);
    assert_eq!(key(&s, "t1").bounds.right, key(&s, "two").bounds.right, "two units: two columns");
    span(2.0 * unit, unit / 2.0, key(&s, "half").bounds, "half");
    assert_eq!(key(&s, "t3").bounds.right, key(&s, "more").bounds.right, "0.5 + 1.5 end on a column's edge");
    assert_eq!(key(&s, "t4").bounds.left, key(&s, "rest").bounds.left);
    near(env.width, key(&s, "rest").bounds.right, "fill: the six columns left");
    let p = two(
        "100",
        r#"<key id="a" label="a" width="25"/><key id="b" label="b" width="75"/>"#,
        r#"<key id="c" label="c" width="12"/><key id="d" label="d" width="13"/><key id="e" label="e" width="fill"/>"#,
    );
    assert_eq!(key(&p, "a").bounds.right, key(&p, "d").bounds.right, "12 + 13 = 25");
    span(0.0, env.width * 0.12, key(&p, "c").bounds, "c");
}

#[test]
fn a_key_across_rows_beside_one_across_more_rows_takes_its_room_once() {
    let env = portrait();
    let l = layout(&board(
        "4",
        concat!(
            r#"<row><key id="a" label="a"/><key id="b" label="b"/><key id="c" label="c"/><key id="r" label="r" rows="3"/></row>"#,
            r#"<row><key id="d" label="d"/><key id="e" label="e"/><key id="long" label="l" rows="2"/></row>"#,
            r#"<row><key id="f" label="f"/><key id="g" label="g"/></row>"#
        ),
    ));
    assert!(built(&env, &l).problems().is_empty(), "{:?}", built(&env, &l).problems());
    let s = scene_of(&env, &l, &material_light());
    let unit = env.width / 4.0;
    span(0.0, unit, key(&s, "f").bounds, "f");
    span(unit, unit, key(&s, "g").bounds, "g");
    span(2.0 * unit, unit, key(&s, "long").bounds, "long");
    near(env.height, key(&s, "long").bounds.bottom, "long");
    near(env.width, key(&s, "r").bounds.right, "r");
    let text = scene_text::of(&s);
    assert_eq!(2, text.lines().filter(|l| l.starts_with("  head ")).count(), "{text}");
    let long = key(&s, "long");
    assert!(long.head.bottom < long.bounds.bottom - 1.0);
    assert!(text.contains(&format!("  head {}", scene_text::bx(&long.head))), "{text}");
}

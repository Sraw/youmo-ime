//! A character key's left and right swipe marks: at the middle of a side, after up's and down's.
mod common;
use common::*;
use youmo_scene::engine::env::Env;
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::engine::measure::{FixedMeasurer, TextMeasurer};
use youmo_scene::kt::oput;
use youmo_scene::rules::key_marks::At;
use youmo_scene::scene::{Scene, TextOp};
use youmo_scene::shape::Rect;

fn sideways(mut e: Env, key: &str) -> Env {
    let key = &name_of(&light(&e), key);
    e.marks.left_on = true;
    e.marks.right_on = true;
    for (way, t) in [("left", "左"), ("right", "右")] {
        e.marks.shortcuts.push((format!("{key}:{way}"), MarkContent::text(t, None, None)));
    }
    e
}

fn name_of(s: &Scene, id: &str) -> String {
    s.keys.iter().find(|k| k.id == id).and_then(|k| k.shortcut.clone()).expect("a named key")
}

fn light(e: &Env) -> Scene {
    scene(e, &material_light())
}

fn key_face(s: &Scene, id: &str) -> Rect {
    s.keys.iter().find(|k| k.id == id).unwrap().content
}

fn drawn(s: &Scene, id: &str, t: &str) -> Option<TextOp> {
    texts(s, id).into_iter().find(|x| x.text == t)
}

#[test]
fn left_and_right_sit_at_the_middle_of_their_sides() {
    let s = light(&sideways(portrait(), "q"));
    let f = key_face(&s, "q");
    let (l, r) = (drawn(&s, "q", "左").expect("left"), drawn(&s, "q", "右").expect("right"));
    assert!(l.x < f.left + f.width() / 4.0, "at the left edge: {} in {f:?}", l.x);
    assert!(r.x > f.center_x(), "at the right edge: {} in {f:?}", r.x);
    near(l.baseline, r.baseline, "as high as each other");
    let mid = l.baseline - l.size * 0.4;
    assert!((mid - f.center_y()).abs() < l.size, "centred down the side: {} in {f:?}", l.baseline);
}

#[test]
fn a_side_taken_by_up_draws_no_left() {
    let mut e = sideways(portrait(), "q");
    e.marks.up_at = At::Left;
    let s = light(&e);
    assert!(drawn(&s, "q", "左").is_none(), "up's symbol is there");
    assert!(drawn(&s, "q", "1").is_some_and(|t| t.x < key_face(&s, "q").center_x()), "up at the left side");
    assert!(drawn(&s, "q", "右").is_some());
    // right at up's corner: up keeps it
    let mut e = sideways(portrait(), "q");
    e.marks.right_at = At::TopRight;
    let s = light(&e);
    assert!(drawn(&s, "q", "右").is_none() && drawn(&s, "q", "1").is_some());
}

// @Uat("KB-379")
#[test]
fn landscape_and_compact_keep_the_sides_at_their_middles() {
    for env in [landscape(), compact()] {
        let mut e = sideways(env, "q");
        let down = format!("{}:down", name_of(&light(&e), "q"));
        oput(&mut e.marks.shortcuts, down, MarkContent::text("下", None, None));
        e.marks.up_at = At::BottomRight;
        e.marks.down_at = At::TopRight;
        let s = light(&e);
        let f = key_face(&s, "q");
        // both of the right side's corners taken: it stays at the middle all the same
        let (l, r) = (drawn(&s, "q", "左").expect("left"), drawn(&s, "q", "右").expect("right"));
        assert!(l.x < f.center_x() && r.x > f.center_x());
        for t in [&l, &r] {
            let mid = t.baseline - t.size * 0.4;
            assert!((mid - f.center_y()).abs() < t.size, "{} at its side's middle: {t:?} in {f:?}", t.text);
        }
    }
}

#[test]
fn function_keys_draw_no_sides() {
    let mut e = portrait();
    let plain = light(&e);
    e.marks.left_on = true;
    e.marks.right_on = true;
    for k in plain.keys.iter().filter_map(|k| k.shortcut.clone()) {
        for (way, t) in [("left", "左"), ("right", "右")] {
            e.marks.shortcuts.push((format!("{k}:{way}"), MarkContent::text(t, None, None)));
        }
    }
    let s = light(&e);
    let with_sides: Vec<&str> =
        s.keys.iter().filter(|k| drawn(&s, &k.id, "左").is_some()).map(|k| k.kind.as_str()).collect();
    assert!(with_sides.contains(&"letter"), "{with_sides:?}");
    for key in ["backspace", "space", "enter", "shift"] {
        let k = s.keys.iter().find(|k| k.id == key || k.kind == key).unwrap_or_else(|| panic!("{key} on the board"));
        assert!(drawn(&s, &k.id, "左").is_none() && drawn(&s, &k.id, "右").is_none(), "{key}");
    }
}

#[test]
fn the_ways_on_with_nothing_set_draw_as_off() {
    let mut on = portrait();
    on.marks.left_on = true;
    on.marks.right_on = true;
    assert_eq!(format!("{:?}", light(&on)), format!("{:?}", light(&portrait())));
}

fn label_ink(s: &Scene, id: &str) -> Rect {
    let t = texts(s, id).into_iter().find(|t| t.text == id).expect("a label");
    let m = FixedMeasurer.measure(&t.text, &t.font, t.weight, t.size).ink;
    Rect::new(t.x + m.left * t.scale_x, t.baseline + m.top, t.x + m.right * t.scale_x, t.baseline + m.bottom)
}

fn icon_of(s: &Scene, id: &str) -> Option<Rect> {
    icon_boxes(s, id).into_iter().next().map(|(n, b)| ink(&n, &b))
}

fn apart(a: &Rect, b: &Rect) -> bool {
    a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top
}

#[test]
fn a_side_mark_meeting_a_wide_label_is_drawn_smaller_not_left_out() {
    let corner = light(&portrait());
    for (down, up) in [(At::Left, At::TopRight), (At::Right, At::TopLeft)] {
        let mut e = portrait();
        e.marks.down_at = down;
        e.marks.up_at = up;
        let s = light(&e);
        for id in ["z", "x", "c", "v", "a"] {
            let whole = icon_of(&corner, id).expect("a shortcut in the corner");
            let m = icon_of(&s, id).unwrap_or_else(|| panic!("{id}: its shortcut at {down:?} left out"));
            assert!(m.width() < whole.width() - 0.5, "{id}: {m:?} smaller than {whole:?}");
            let label = label_ink(&s, id);
            assert!(apart(&m, &label), "{id}: {m:?} over the label {label:?}");
            assert!((m.center_y() - face(&s, id).center_y()).abs() < m.height() / 2.0, "{id} at its side's middle");
            // the label and the other keys' marks keep their size
            let size = |s: &Scene| texts(s, id).into_iter().find(|t| t.text == id).expect("a label").size;
            near(size(&corner), size(&s), id);
        }
    }
}

#[test]
fn a_wide_letters_right_swipe_mark_is_drawn_clear_of_its_label() {
    let mut e = portrait();
    e.marks.right_on = true;
    for id in ["q", "w", "e", "m"] {
        let n = name_of(&light(&e), id);
        e.marks.shortcuts.push((format!("{n}:right"), MarkContent::Icon("content-copy".into())));
    }
    let s = light(&e);
    for id in ["q", "w", "e", "m"] {
        let m = icon_of(&s, id).unwrap_or_else(|| panic!("{id}: its right swipe's mark left out"));
        let label = label_ink(&s, id);
        assert!(apart(&m, &label) && m.left > label.right, "{id}: {m:?} right of {label:?}");
    }
}

// @Uat("KB-379")
#[test]
fn a_side_mark_with_no_room_at_its_middle_shrinks_there() {
    // 393 dp: the middle of the right side holds no icon beside these labels even at a corner mark's least size
    let mut e = portrait();
    e.width = 393.0 * DENSITY;
    e.marks.right_on = true;
    for id in ["q", "w", "e", "m"] {
        let n = name_of(&light(&e), id);
        e.marks.shortcuts.push((format!("{n}:right"), MarkContent::Icon("content-copy".into())));
    }
    let corner = icon_of(&light(&portrait()), "z").expect("a shortcut in the corner");
    let s = light(&e);
    for id in ["q", "w", "e", "m"] {
        let f = key_face(&s, id);
        let m = icon_of(&s, id).unwrap_or_else(|| panic!("{id}: its right swipe's mark left out"));
        assert!(m.left > f.center_x(), "{id}: {m:?} at the right of {f:?}");
        assert!((m.center_y() - f.center_y()).abs() < m.height() / 2.0, "{id}: {m:?} at its side's middle in {f:?}");
        assert!(m.width() < corner.width() * 0.8, "{id}: {m:?} smaller than {corner:?}");
        assert!(apart(&m, &label_ink(&s, id)), "{id}: {m:?} over its label");
    }
}

fn text_ink(t: &TextOp) -> Rect {
    let m = FixedMeasurer.measure(&t.text, &t.font, t.weight, t.size).ink;
    Rect::new(t.x + m.left * t.scale_x, t.baseline + m.top, t.x + m.right * t.scale_x, t.baseline + m.bottom)
}

// @Uat("KB-379")
#[test]
fn a_long_left_text_on_a_narrow_nine_key_stays_at_the_left_middle_cut_short() {
    let named = |t: &str, two: &str, one: &str| MarkContent::Text {
        text: t.into(),
        shorter: Some(two.into()),
        shortest: Some(one.into()),
        sign: "short-text".into(),
        named: true,
    };
    for form in ["block", "compact", "floating", "landscape"] {
        let mut e = forms::env("nine", &forms::form(form));
        e.marks.left_on = true;
        e.marks.down_at = At::Bottom;
        for k in ["t9/9", "t9/1"] {
            oput(&mut e.marks.shortcuts, format!("{k}:down"), named("10时01分", "10…", "1…"));
            oput(&mut e.marks.shortcuts, format!("{k}:left"), named("可以左右滑", "可以…", "可…"));
            e.marks.user.extend([format!("{k}:down"), format!("{k}:left")]);
        }
        let s = forms::scene("nine", &e);
        for id in ["9", "1"] {
            let f = key_face(&s, id);
            let all = texts(&s, id);
            // 1's label, as wide as its face when floating, leaves its side no room even for one character at its least
            let Some(left) = all.iter().find(|t| t.text.starts_with('可')) else {
                assert!(id == "1" && form == "floating", "{form} {id}: the left text left out: {all:?}");
                continue;
            };
            if form != "landscape" {
                assert!(["可…", "可"].contains(&left.text.as_str()), "{form} {id}: cut short, not {:?}", left.text);
            }
            let li = text_ink(left);
            assert!(li.right < f.center_x(), "{form} {id}: at the left: {li:?} in {f:?}");
            assert!((li.center_y() - f.center_y()).abs() < li.height(), "{form} {id}: at the middle: {li:?} in {f:?}");
            for t in all.iter().filter(|t| t.text != left.text) {
                assert!(
                    apart(&li, &text_ink(t)),
                    "{form} {id}: {:?} {li:?} over {:?} {:?}",
                    left.text,
                    t.text,
                    text_ink(t)
                );
            }
            for (n, b) in icon_boxes(&s, id) {
                let i = ink(&n, &b);
                assert!(apart(&li, &i), "{form} {id}: {:?} over {n}", left.text);
            }
        }
    }
}

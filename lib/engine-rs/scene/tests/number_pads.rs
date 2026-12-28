//! ⌫ top right of every pad, the pads on the nine keys' frame, the bottom rows, 返回 and its lock.
mod common;
use common::{assert_rows, forms, material_light, ok, portrait, test_data};
use youmo_scene::engine::env::Env;
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::keys::scroll_defaults::ScrollItem;
use youmo_scene::kt::OMap;
use youmo_scene::layout::model::{Fragment, Layout};
use youmo_scene::layout::reader;
use youmo_scene::rules::key_marks::At;
use youmo_scene::scene::{KeyNode, KeyState, Op, Scene, TextOp};
use youmo_scene::shape::Rect;

const EPS: f64 = 1e-6;

fn near(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= EPS, "{what}: {a} != {b}");
}

fn pad_env(pad: &str, form: &str) -> Env {
    let mut e = forms::env("number", &forms::form(form));
    e.input.pad = Some(pad.into());
    e
}

fn pad(pad: &str, form: &str) -> Scene {
    forms::scene("number", &pad_env(pad, form))
}

fn board(b: &str, form: &str) -> Scene {
    forms::scene(b, &forms::env(b, &forms::form(form)))
}

fn key<'a>(s: &'a Scene, id: &str) -> &'a KeyNode {
    let mut k = s.keys.iter().filter(|k| k.id == id);
    let one = k.next().unwrap_or_else(|| panic!("no {id}"));
    assert!(k.next().is_none(), "one {id}");
    one
}

fn names() -> Vec<&'static str> {
    forms::all().into_iter().map(|f| f.0).collect()
}

fn pad_rows() -> Vec<(&'static str, &'static str)> {
    PADS.into_iter().flat_map(|p| names().into_iter().map(move |f| (p, f))).collect()
}

// the one pad, 123's and every number field's, = right of 9
const PADS: [&str; 1] = ["full"];

fn built(theme_env: &Env, layout: &Layout, fragments: &OMap<String, Fragment>) -> Scene {
    ok(SceneBuilder::new(material_light(), theme_env, &FixedMeasurer, &Material, None).build(layout, fragments))
}

fn texts_of(k: &KeyNode) -> Vec<&TextOp> {
    k.ops(false).iter().filter_map(|o| if let Op::Text(t) = o { Some(t) } else { None }).collect()
}

fn icons_of(ops: &[Op]) -> Vec<(&str, Rect)> {
    ops.iter()
        .filter_map(|o| if let Op::Icon { name, bx, .. } = o { Some((name.as_str(), *bx)) } else { None })
        .collect()
}

// what ⌫'s place on the nine keys' frame leaves to say: nothing right of it, the space still right of 6, and the key
// it had there now right of 9
#[test]
fn backspace_is_top_right_on_every_pad_as_on_the_nine_keys() {
    assert_rows(
        pad_rows(),
        |(p, form)| format!("{p} {form}"),
        |&(p, form)| {
            let s = pad(p, form);
            let back = key(&s, "backspace").bounds;
            let right = s.keys.iter().map(|k| k.bounds.right).fold(f64::MIN, f64::max);
            near(right, back.right, &format!("{p} {form}: rightmost"));
            assert_eq!(key(&s, "space").bounds.top, key(&s, "4").bounds.top, "{p} {form}: the space stays right of 6");
            let nine = key(&s, "9").bounds;
            let corners: Vec<&KeyNode> = s.keys.iter().filter(|k| k.id == "=" && k.bounds.left >= nine.right).collect();
            assert_eq!(1, corners.len(), "{p} {form}");
            assert_eq!(nine.top, corners[0].bounds.top, "{p} {form}: = right of 9, where ⌫ was");
        },
    );
}

#[test]
fn the_nine_keys_backspace_is_in_the_top_row() {
    assert_rows(
        names(),
        |form| form.to_string(),
        |&form| {
            let nine = board("nine", form);
            let back = key(&nine, "backspace").bounds;
            let top = nine.keys.iter().map(|k| k.bounds.top).fold(f64::MAX, f64::min);
            assert_eq!(top, back.top, "{form}: the top row");
            assert_eq!(key(&nine, "3").bounds.top, back.top, "{form}: the row of 1 2 3");
        },
    );
}

// a key the nine keys have a match for sits exactly on it, so going 123 and back from the nine keys moves none of them
// @Uat("KB-90")
#[test]
fn every_pad_sits_on_the_nine_keys_frame() {
    assert_rows(
        pad_rows(),
        |(p, form)| format!("{p} {form}"),
        |&(p, form)| {
            let s = pad(p, form);
            let nine = board("nine", form);
            let ids: Vec<String> =
                (1..=9).map(|i| i.to_string()).chain(["backspace", "enter", "symbols"].map(String::from)).collect();
            for id in &ids {
                let (b, n) = (key(&s, id).bounds, key(&nine, id).bounds);
                for (x, y, side) in [
                    (n.left, b.left, "left"),
                    (n.right, b.right, "right"),
                    (n.top, b.top, "top"),
                    (n.bottom, b.bottom, "bottom"),
                ] {
                    near(x, y, &format!("{p} {form}: {id}'s {side} on the nine keys' {id}"));
                }
            }
            near(
                key(&nine, "numbers").bounds.left,
                key(&s, "back").bounds.left,
                &format!("{p} {form}: 返回 starts where 123 does"),
            );
            for (id, above) in [("0", "8"), ("back", "1")] {
                near(
                    key(&s, above).bounds.left,
                    key(&s, id).bounds.left,
                    &format!("{form}: {id}'s left under {above}"),
                );
                near(
                    key(&s, above).bounds.right,
                    key(&s, id).bounds.right,
                    &format!("{form}: {id}'s right under {above}"),
                );
            }
            near(key(&s, "9").bounds.right, key(&s, ".").bounds.right, &format!("{form}: . under 9"));
        },
    );
}

// 符 as the letter boards' 符 (its words, its function face: drawn the same), the way back saying 返回 as the panels' does
#[test]
fn the_bottom_row_starts_as_the_letter_boards_with_符_then_the_way_back() {
    assert_rows(
        names(),
        |form| form.to_string(),
        |&form| {
            let s = pad("full", form);
            let nine = board("nine", form);
            let zero = key(&s, "0").bounds.top;
            let mut bottom: Vec<&KeyNode> = s.keys.iter().filter(|k| k.bounds.top == zero).collect();
            bottom.sort_by(|a, b| a.bounds.left.total_cmp(&b.bounds.left));
            let ids: Vec<&str> = bottom.iter().map(|k| k.id.as_str()).collect();
            assert_eq!(vec!["symbols", "back", "0", ".", "enter"], ids, "{form}: the bottom row, left to right");
            let (sym, letters) = (key(&s, "symbols"), key(&nine, "symbols"));
            assert_eq!(letters.label, sym.label, "{form}: 符's words");
            assert_eq!(letters.kind, sym.kind, "{form}: a function key, as the letter boards' 符");
            let shapes =
                |k: &KeyNode| k.ops(false).iter().filter(|o| !matches!(o, Op::Text(_))).cloned().collect::<Vec<_>>();
            assert_eq!(shapes(letters), shapes(sym), "{form}: drawn as the nine keys' 符, in the same place");
            // a row's labels share one size, so where 返回 is squeezed (floating) 符's word comes out a little smaller
            let (a, b) = (texts_of(letters), texts_of(sym));
            assert!(a.len() == 1 && b.len() == 1, "{form}");
            assert_eq!(a[0].text, b[0].text, "{form}: 符's word");
            assert!(
                b[0].size >= a[0].size * 0.9 && b[0].size <= a[0].size,
                "{form}: 符's word near the nine keys' size"
            );
            let back = key(&s, "back");
            assert_eq!(Some(forms::block().texts.back), back.label, "{form}: 返回, the panels' word");
            assert_eq!(key(&nine, "numbers").kind, back.kind, "{form}: a function key as the 123 it stands for");
        },
    );
}

// @Uat("KB-91")
#[test]
fn the_symbol_panels_bottom_row_is_back_then_123_then_the_lock() {
    assert_rows(
        names(),
        |form| form.to_string(),
        |&form| {
            let s = board("symbols", form);
            let qwerty = board("qwerty", form);
            let mut keys: Vec<&KeyNode> = s.keys.iter().collect();
            keys.sort_by(|a, b| a.bounds.left.total_cmp(&b.bounds.left));
            let ids: Vec<&str> = keys.iter().map(|k| k.id.as_str()).collect();
            assert_eq!(vec!["back", "numbers", "lock", "space", "backspace", "enter"], ids, "{form}: left to right");
            let (n, letters) = (key(&s, "numbers"), key(&qwerty, "numbers"));
            assert_eq!(letters.label, n.label, "{form}: 123's words");
            assert_eq!(letters.kind, n.kind, "{form}: a function key, as the letter boards' 123");
            assert_eq!(letters.a11y, n.a11y, "{form}: read as the letter boards' 123");
            assert_eq!(Some(forms::block().texts.back), key(&s, "back").label, "{form}: 返回");
        },
    );
}

// @Uat("KB-92")
#[test]
fn every_way_back_says_返回() {
    assert_rows(
        ["number", "emoji", "emoticon", "symbols"],
        |b| b.to_string(),
        |&b| {
            let s = forms::scene(b, &forms::env(b, &forms::block()));
            assert_eq!(Some(forms::block().texts.back), key(&s, "back").label, "{b}");
        },
    );
    assert_eq!("返回", forms::block().texts.back, "the test's words are the app's Chinese");
}

#[test]
fn no_place_is_blank() {
    assert_rows(
        names(),
        |form| form.to_string(),
        |&form| {
            let s = pad("full", form);
            for (id, right) in [("9", "="), ("0", ".")] {
                let d = key(&s, id).bounds;
                let at = s.key_at(d.right + d.width() / 4.0, (d.top + d.bottom) / 2.0).map(|k| k.id.as_str());
                assert_eq!(Some(right), at, "{form}: right of {id}");
            }
        },
    );
}

// contract: the old boards are as users hold them and layout-check/number-0xx.xml the app's of that version; never
// edited to pass
// @Uat("ST-170")
#[test]
fn an_older_copy_with_the_merged_pads_conditions_is_laid_out_as_the_apps_pad() {
    let mut e = forms::env("number", &forms::block());
    e.input.pad = Some("full".into());
    let scene = |file: &str| built(&e, &ok(reader::layout(&test_data(file))), &forms::fragments());
    let rows = [
        ("../../../../../uat/fixtures/layouts/uat-number-1.0.layout", "layout-check/number-062.xml"),
        ("layout-check/number-070.xml", "number.xml"),
    ];
    assert_rows(
        rows,
        |(old, _)| old.to_string(),
        |&(old, app)| {
            let placed = |s: Scene| s.keys.iter().map(|k| (k.id.clone(), k.bounds)).collect::<Vec<_>>();
            assert_eq!(placed(scene(app)), placed(scene(old)), "{old}");
        },
    );
}

// a pack's number.xml of 0.6.0, its blanks written with a look: still read, drawn nothing all the same
#[test]
fn a_gaps_look_of_an_old_layout_reads_and_draws_nothing() {
    let text = "<keyboard xmlns=\"https://youmo-ime/layout/1\" id=\"number\" name=\"数字\" family=\"number\" columns=\"3\">\
        <row><key id=\"1\" label=\"1\"/><gap look=\"function\" class=\"alt-text\"/><key id=\"2\" label=\"2\"/></row></keyboard>";
    let e = forms::env("number", &forms::block());
    let scene = |t: &str| built(&e, &ok(reader::layout(t)), &Vec::new());
    let s = scene(text);
    assert_eq!(
        scene(&text.replace(" look=\"function\" class=\"alt-text\"", "")).base,
        s.base,
        "the keyboard's fill alone"
    );
    assert_eq!(vec!["1", "2"], s.keys.iter().map(|k| k.id.as_str()).collect::<Vec<_>>());
}

// the marks are the scroll column's, left of 1 4 7 down the top three rows; = right of 9; the lock
#[test]
fn the_marks_are_a_scroll_column_and_holding_返回_locks_on_every_pad() {
    assert_rows(
        pad_rows(),
        |(p, form)| format!("{p} {form}"),
        |&(p, form)| {
            let s = pad(p, form);
            let sides: Vec<_> = s.slots.iter().filter(|x| x.kind == "scroll").collect();
            assert_eq!(1, sides.len(), "{form}");
            let side = sides[0];
            assert_eq!(Some("number"), side.list.as_deref(), "{form}");
            near(key(&s, "1").bounds.top, side.bounds.top, &format!("{form}: from the row of 1"));
            near(key(&s, "7").bounds.bottom, side.bounds.bottom, &format!("{form}: to the row of 7"));
            near(key(&s, "4").bounds.left, side.bounds.right, &format!("{form}: left of 4"));
            assert!(s.keys.iter().any(|k| k.id == "=") && s.keys.iter().any(|k| k.id == "."), "{form}: = and .");
            let long = key(&s, "back").actions.iter().find(|(k, _)| k == "long-press").map(|(_, v)| v.as_str());
            assert_eq!(Some("panel-lock"), long, "{form}: held, 返回 locks");
            assert!(s.keys.iter().all(|k| k.id != "lock"), "{form}: no lock key of its own");
            for id in ["+", "-", "*", "/", ",", "#", "(", ")", ":"] {
                assert!(s.keys.iter().all(|k| k.id != id), "{form}: {id} is the column's");
            }
        },
    );
}

fn locked(e: &Env) -> Env {
    let mut e = e.clone();
    e.states = vec![("lock".into(), [KeyState::Locked].into_iter().collect())];
    e
}

// locked, 返回 is in the lock's state and a small lock sits in its top right corner, its words where they were
// @Uat("PAN-42")
#[test]
fn locked_返回_wears_a_lock_in_its_corner() {
    assert_rows(
        pad_rows(),
        |(p, form)| format!("{p} {form}"),
        |&(p, form)| {
            let e = pad_env(p, form);
            let (os, ls) = (forms::scene("number", &e), forms::scene("number", &locked(&e)));
            let (open, shut) = (key(&os, "back"), key(&ls, "back"));
            assert!(
                !open.states.contains(&KeyState::Locked) && shut.states.contains(&KeyState::Locked),
                "{form}: the lock's state on 返回"
            );
            let badges = |k: &KeyNode| {
                icons_of(k.ops(false)).into_iter().filter(|(n, _)| *n == "lock").map(|x| x.1).collect::<Vec<_>>()
            };
            assert!(badges(open).is_empty(), "{form}: no lock while open");
            let lock = badges(shut);
            assert_eq!(1, lock.len(), "{form}");
            let (lock, b) = (lock[0], shut.bounds);
            assert!(
                lock.center_x() > b.center_x() && lock.center_y() < b.center_y(),
                "{form}: in the top right corner: {lock:?}"
            );
            assert!(lock.width() < b.height() / 3.0, "{form}: small: {lock:?}");
            let words = |k: &KeyNode| texts_of(k).iter().map(|t| (t.x, t.baseline)).collect::<Vec<_>>();
            assert_eq!(words(open), words(shut), "{form}: 返回's words not moved");
        },
    );
}

// a user's 返回 with a way marked in a top corner: the lock in the other; in both, the lock over the top left's mark
// @Uat("PAN-42")
#[test]
fn the_lock_takes_the_top_corner_left_free() {
    let text = test_data("number.xml")
        .replace(r#"long-press="panel-lock"/>"#, r#"long-press="panel-lock" shortcut="my/back"/>"#);
    let layout = ok(reader::layout(&text));
    assert_rows(
        [vec![], vec!["up"], vec!["up", "down"]],
        |w| format!("marked {w:?}"),
        |ways| {
            let mut e = locked(&forms::env("number", &forms::block()));
            e.marks.up_at = At::TopRight;
            e.marks.down_at = At::TopLeft;
            for w in ways {
                e.marks.shortcuts.push((format!("my/back:{w}"), MarkContent::Icon("content-copy".into())));
            }
            let s = built(&e, &layout, &forms::fragments());
            let back = key(&s, "back");
            let icons = icons_of(back.ops(false));
            let lock: Vec<Rect> = icons.iter().filter(|(n, _)| *n == "lock").map(|x| x.1).collect();
            assert_eq!(1, lock.len(), "{ways:?}");
            let c = back.bounds.center_x();
            assert_eq!(
                ways.is_empty(),
                lock[0].center_x() > c,
                "{ways:?}: the lock right only where nothing is: {:?}",
                lock[0]
            );
            let marks: Vec<Rect> = icons.iter().filter(|(n, _)| *n == "content-copy").map(|x| x.1).collect();
            assert_eq!(
                usize::from(!ways.is_empty()),
                marks.len(),
                "{ways:?}: the top right's mark kept, the top left's given up"
            );
            assert!(marks.iter().all(|m| m.center_x() > c), "{ways:?}: kept at the top right: {marks:?}");
        },
    );
}

// ST-221's strip in the import's preview, a third as high as the keyboard: the marks stood below its face
#[test]
fn a_low_rows_marks_are_no_higher_than_its_face() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../uat/fixtures/layouts/uat-qwerty-scroll.layout");
    let strip = ok(reader::layout(&std::fs::read_to_string(path).unwrap()));
    for (height, whole) in [(720.0, true), (330.0, false)] {
        let mut e = Env { height, ..portrait() };
        e.scroll_items = Some(vec![("nine".into(), vec![ScrollItem::Text { text: "+".into(), as_is: false }])]);
        let slot = built(&e, &strip, &Vec::new()).slots.remove(0);
        let face =
            slot.ops.iter().find_map(|o| if let Op::Fill { shape, .. } = o { Some(shape.bounds()) } else { None });
        let face = face.expect("a face");
        let text = slot.ops.iter().find_map(|o| if let Op::Text(t) = o { Some(t) } else { None }).expect("a mark");
        assert!(text.size <= face.height() + EPS, "{height}: {} on {face:?}", text.size);
        assert_eq!(text.size == 16.0 * e.density, whole, "{height}: {}", text.size);
    }
}

// where no view of the app's draws it (a card, the web): a command item its icon, whole and in proportion inside its
// item's place; a horizontal column's items side by side
#[test]
fn a_columns_command_is_its_icon_in_its_place_across_or_down() {
    let mut e = forms::env("number", &forms::block());
    e.scroll_items = Some(vec![(
        "number".into(),
        vec![ScrollItem::Text { text: "+".into(), as_is: false }, ScrollItem::Command("select_to_start".into())],
    )]);
    let down = forms::scene("number", &e).slots.into_iter().find(|x| x.kind == "scroll").expect("a column");
    // narrow: an item's place a third of a tenth of the width, narrower than the icon
    let text = "<keyboard xmlns=\"https://youmo-ime/layout/1\" id=\"n\" name=\"n\" family=\"number\" columns=\"10\">\
        <row><slot kind=\"scroll\" list=\"number\" direction=\"horizontal\" show=\"3\"/><key id=\"1\" label=\"1\" width=\"9\"/></row></keyboard>";
    let mut slots = built(&e, &ok(reader::layout(text)), &Vec::new()).slots;
    assert_eq!(1, slots.len());
    let across = slots.remove(0);
    assert_rows(
        [(down, true), (across, false)],
        |(_, v)| format!("vertical {v}"),
        |(slot, vertical)| {
            let vertical = *vertical;
            let b = slot.bounds;
            let show = slot.show as f64;
            let (second, first) = if vertical {
                let h = b.height() / show;
                (Rect::new(b.left, b.top + h, b.right, b.top + 2.0 * h), Rect::new(b.left, b.top, b.right, b.top + h))
            } else {
                let w = b.width() / show;
                (
                    Rect::new(b.left + w, b.top, b.left + 2.0 * w, b.bottom),
                    Rect::new(b.left, b.top, b.left + w, b.bottom),
                )
            };
            let icons = icons_of(&slot.ops);
            assert_eq!(1, icons.len(), "{vertical}");
            let (name, i) = icons[0];
            assert_eq!("select-to-start", name);
            assert!(i.left >= second.left - EPS && i.right <= second.right + EPS, "{i:?} across in {second:?}");
            assert!(i.top >= second.top - EPS && i.bottom <= second.bottom + EPS, "{i:?} down in {second:?}");
            near(i.width(), i.height(), "a square icon stays square");
            let plus: Vec<&TextOp> = slot
                .ops
                .iter()
                .filter_map(|o| if let Op::Text(t) = o { Some(t) } else { None })
                .filter(|t| t.text == "+")
                .collect();
            assert_eq!(1, plus.len());
            let p = plus[0];
            assert!(
                p.x >= first.left && p.x <= first.right && p.baseline >= first.top && p.baseline <= first.bottom,
                "+ at {}, {} in {first:?}",
                p.x,
                p.baseline
            );
        },
    );
}

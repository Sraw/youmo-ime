//! Kotlin FaceTest: rules B §2 (KeyFaceGeometry) as Faces has it, and the layers Paint draws.
mod common;
use common::*;
use std::rc::Rc;
use youmo_scene::engine::env::{Env, Input, Shift};
use youmo_scene::engine::faces::{self, FaceGeometry};
use youmo_scene::engine::paint::Paint;
use youmo_scene::kt::OMap;
use youmo_scene::layout::model::Face;
use youmo_scene::layout::reader::NAMESPACE;
use youmo_scene::scene::{KeyState, Op, States};
use youmo_scene::shape::{Rect, Shape};
use youmo_scene::theme::Theme;
use youmo_scene::theme::cascade::KeyLook;
use youmo_scene::theme::colors::{Argb, ColorExpr};
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::values::{self, Value};

const D: f64 = 2.0;
const CELL: Rect = Rect::new(0.0, 0.0, 100.0, 120.0);

fn values(v: &[(&str, &str)]) -> OMap<String, Value> {
    v.iter().map(|(k, x)| (k.to_string(), values::read(k, x).unwrap_or_else(|| panic!("{k}={x}")))).collect()
}

fn of(cell: Rect, v: &[(&str, &str)], face: Face, margin: bool, flat: bool) -> FaceGeometry {
    let t = material_light();
    let vals = values(v);
    faces::of(&cell, &KeyLook { v: &vals, theme: &t }, face, margin, flat, D)
}

fn bx(s: &Shape) -> Rect {
    match s {
        Shape::Rect(b, _) => *b,
        x => panic!("{x:?}"),
    }
}

fn radii(s: &Shape) -> [f64; 4] {
    match s {
        Shape::Rect(_, r) => *r,
        x => panic!("{x:?}"),
    }
}

fn close(e: Rect, a: Rect) {
    assert!(
        [e.left - a.left, e.top - a.top, e.right - a.right, e.bottom - a.bottom].iter().all(|x| x.abs() < 1e-9),
        "expected {e:?}, was {a:?}"
    );
}

fn r(l: f64, t: f64, rt: f64, b: f64) -> Rect {
    Rect::new(l, t, rt, b)
}

#[test]
fn a_rect_is_the_cell_less_its_inset_rounded_no_more_than_half() {
    let g = of(CELL, &[("inset", "7dp 3dp"), ("radius", "4dp")], Face::Default, true, false);
    close(r(6.0, 14.0, 94.0, 106.0), bx(g.face.as_ref().unwrap()));
    assert_eq!([8.0; 4], radii(g.face.as_ref().unwrap()));
    assert_eq!(g.face.as_ref(), Some(&g.pressed));
    close(r(6.0, 14.0, 94.0, 106.0), g.content);
    let round = of(r(0.0, 0.0, 40.0, 120.0), &[("radius", "24dp")], Face::Default, true, false);
    assert_eq!([20.0; 4], radii(round.face.as_ref().unwrap()), "half the shorter side at most");
    assert_eq!([50.0; 4], radii(of(CELL, &[("radius", "50%")], Face::Default, true, false).face.as_ref().unwrap()));
    let no_margin = of(CELL, &[("inset", "7dp 3dp")], Face::Default, false, false);
    assert_eq!(CELL, bx(no_margin.face.as_ref().unwrap()), "margin=false: the whole cell");
}

#[test]
fn the_shadow_is_the_face_moved_kept_in_the_cell() {
    let g = of(CELL, &[("inset", "7dp 3dp"), ("shadow", "0 1dp 0 #ff000000")], Face::Default, true, false);
    close(r(6.0, 14.0, 94.0, 108.0), bx(g.shadow.as_ref().unwrap()));
    let far = of(CELL, &[("inset", "1dp"), ("shadow", "0 16dp 0 #ff000000")], Face::Default, true, false);
    assert_eq!(120.0, bx(far.shadow.as_ref().unwrap()).bottom, "never on the row below");
    assert!(of(CELL, &[("shadow", "none")], Face::Default, true, false).shadow.is_none());
}

#[test]
fn bar_and_circle_of_the_flat_space_and_return() {
    let bar = of(CELL, &[("shape", "bar"), ("radius", "3dp")], Face::Special, true, true);
    // 10 dp a side; (120 - 52) / 2 = 34 top and bottom, but 16 dp (32) at most
    close(r(20.0, 32.0, 80.0, 88.0), bx(bar.face.as_ref().unwrap()));
    assert_eq!([6.0; 4], radii(bar.face.as_ref().unwrap()));
    let low = of(r(0.0, 0.0, 100.0, 50.0), &[("shape", "bar")], Face::Special, true, true);
    close(r(20.0, 0.0, 80.0, 50.0), bx(low.face.as_ref().unwrap()));
    let circle = of(r(0.0, 0.0, 200.0, 120.0), &[("shape", "circle")], Face::Special, true, true);
    close(r(65.0, 25.0, 135.0, 95.0), bx(circle.face.as_ref().unwrap()));
    assert_eq!([35.0; 4], radii(circle.face.as_ref().unwrap()));
    let small = of(r(0.0, 0.0, 40.0, 60.0), &[("shape", "circle")], Face::Special, true, true);
    close(r(0.0, 10.0, 40.0, 50.0), bx(small.face.as_ref().unwrap()));
}

#[test]
fn face_default_is_a_rect_when_flat_none_draws_nothing_but_its_pressed_layer() {
    let flat_default = of(CELL, &[("shape", "circle"), ("inset", "1dp")], Face::Default, true, true);
    close(r(2.0, 2.0, 98.0, 118.0), bx(flat_default.face.as_ref().unwrap()));
    let none = of(CELL, &[("inset", "1dp"), ("shadow", "0 1dp 0 #ff000000")], Face::None, true, false);
    assert!(none.face.is_none());
    assert!(none.shadow.is_none());
    assert_eq!(0.0, none.border);
    close(r(2.0, 2.0, 98.0, 118.0), bx(&none.pressed));
    assert!(
        of(r(0.0, 0.0, 4.0, 4.0), &[("inset", "2dp")], Face::Default, true, false).face.is_none(),
        "no size, no face"
    );
    // a path's neither: its box turned inside out would draw it mirrored, out of the cell
    let path = of(
        r(0.0, 0.0, 4.0, 4.0),
        &[("inset", "2dp"), ("shape", "path(M0 0 H1 V1 Z)"), ("border", "1dp #ff000000")],
        Face::Default,
        true,
        false,
    );
    assert!(path.face.is_none(), "no size, no path");
    assert!(path.line.is_none());
    assert!(path.depth.is_none());
}

const TRIANGLE: &str = "path(M.5 0 L1 1 L0 1 Z)";

fn is_path(s: &Shape) -> bool {
    matches!(s, Shape::Path(_))
}

// a path's face is drawn in the cell less its inset, its shadow the face moved kept in the cell; its marks' box the
// face's box; a flat keyboard's plain key a rectangle still
#[test]
fn a_path_face_is_drawn_in_the_cell_less_its_inset() {
    let g = of(
        CELL,
        &[("shape", TRIANGLE), ("inset", "7dp 3dp"), ("radius", "8dp"), ("shadow", "0 4dp 0 #ff000000")],
        Face::Default,
        true,
        false,
    );
    let face = g.face.clone().unwrap();
    assert!(is_path(&face));
    close(r(6.0, 14.0, 94.0, 106.0), face.bounds());
    assert!(face.contains(50.0, 20.0) && !face.contains(10.0, 20.0), "the triangle, not its box; no radius");
    assert_eq!(Some(&g.pressed), g.face.as_ref());
    close(r(6.0, 14.0, 94.0, 106.0), g.content);
    let shadow = g.shadow.as_ref().unwrap();
    assert!(is_path(shadow));
    close(r(6.0, 22.0, 94.0, 114.0), shadow.bounds());
    let far = of(
        CELL,
        &[("shape", TRIANGLE), ("inset", "1dp"), ("shadow", "0 16dp 0 #ff000000")],
        Face::Default,
        true,
        false,
    );
    assert_eq!(120.0, far.shadow.unwrap().bounds().bottom, "never on the row below");
    // its border's middle: the path again, half the border in from the box
    let bordered = of(CELL, &[("shape", TRIANGLE), ("border", "2dp #ff000000")], Face::Default, true, false);
    assert_eq!(4.0, bordered.border);
    let line = bordered.line.unwrap();
    assert!(is_path(&line));
    close(r(2.0, 2.0, 98.0, 118.0), line.bounds());
    let flat = of(CELL, &[("shape", TRIANGLE)], Face::Default, true, true);
    assert!(matches!(flat.face, Some(Shape::Rect(..))), "a flat keyboard's plain key: a rectangle");
    assert!(of(CELL, &[("shape", TRIANGLE)], Face::Special, true, true).face.as_ref().is_some_and(is_path));
    assert!(of(CELL, &[("shape", TRIANGLE)], Face::None, true, false).face.is_none());
}

// `depth`: the face up by it, the band under it the face moved down, its colour the fill's darker
#[test]
fn a_caps_depth_is_a_band_under_the_face() {
    let g = of(
        CELL,
        &[("inset", "7dp 3dp"), ("radius", "4dp"), ("depth", "4dp"), ("shadow", "0 1dp 0 #ff000000")],
        Face::Default,
        true,
        false,
    );
    let face = g.face.clone().unwrap();
    close(r(6.0, 14.0, 94.0, 98.0), bx(&face));
    assert_eq!([8.0; 4], radii(&face));
    assert_eq!(Some(Shape::Rect(bx(&face).moved(0.0, 8.0), radii(&face))), g.depth);
    assert_eq!(Some(&g.pressed), g.face.as_ref(), "the pressed layer over the face, not the band");
    close(r(6.0, 14.0, 94.0, 98.0), g.content);
    close(r(6.0, 14.0, 94.0, 108.0), g.shadow.unwrap().bounds());
    // no more than half the face; a path's band its outline moved
    let low = of(r(0.0, 0.0, 100.0, 20.0), &[("depth", "8dp")], Face::Default, false, false);
    assert_eq!(10.0, low.depth.unwrap().bounds().top);
    let path = of(CELL, &[("shape", TRIANGLE), ("depth", "2dp")], Face::Default, true, false);
    assert_eq!(Some(path.face.unwrap().moved(0.0, 4.0)), path.depth);
    // not under a bar, a circle, a face of none; none by default
    assert!(of(CELL, &[("shape", "bar"), ("depth", "2dp")], Face::Special, true, true).depth.is_none());
    assert!(of(CELL, &[("shape", "circle"), ("depth", "2dp")], Face::Special, true, true).depth.is_none());
    assert!(of(CELL, &[("depth", "2dp")], Face::None, true, false).depth.is_none());
    assert!(of(CELL, &[], Face::Default, true, false).depth.is_none());
}

fn kind(o: &Op) -> &'static str {
    match o {
        Op::Shadow { .. } => "Shadow",
        Op::Fill { .. } => "Fill",
        Op::InnerShadow { .. } => "InnerShadow",
        Op::Stroke { .. } => "Stroke",
        Op::Text(_) => "Text",
        _ => "other",
    }
}

fn paint_face(g: &FaceGeometry, v: &[(&str, &str)], pressed: bool) -> Vec<Op> {
    let t = material_light();
    let vals = values(v);
    Paint { theme: &t, density: D }.face(g, &KeyLook { v: &vals, theme: &t }, pressed)
}

// the layers: shadow, band, fill, inner shadow, pressed, border (CSS's inset shadow over the background)
#[test]
fn an_inner_shadow_is_inside_the_face_under_its_border() {
    let look = [
        ("fill", "#ff808080"),
        ("overlay", "#1f000000"),
        ("border", "1dp #ff112233"),
        ("shadow", "0 1dp 0 #ff000000"),
        ("depth", "2dp"),
        ("inner-shadow", "1dp 2dp 3dp #80000000"),
    ];
    let g = of(CELL, &look, Face::Default, true, false);
    let ops = paint_face(&g, &look, true);
    assert_eq!(
        vec!["Shadow", "Fill", "Fill", "InnerShadow", "Fill", "Stroke"],
        ops.iter().map(kind).collect::<Vec<_>>()
    );
    let Op::Fill { shape, color, less } = &ops[1] else { panic!() };
    assert_eq!(g.depth.as_ref(), Some(shape));
    assert_eq!(&g.face, less, "the band less the face: none of it under a translucent face");
    assert!(matches!(&ops[2], Op::Fill { less: None, .. }));
    assert_eq!(material_light().color(&ColorExpr::parse("darker(#ff808080, 20%)").unwrap()), *color);
    let Op::InnerShadow { shape, hole, ring, blur, color } = &ops[3] else { panic!() };
    let face = g.face.clone().unwrap();
    assert_eq!(&face, shape);
    assert_eq!(&face.moved(2.0, 4.0), hole);
    assert_eq!(6.0, *blur);
    assert_eq!(Argb(0x80000000_u32 as i32), *color);
    // the ring as far out as the blur reaches, round the face and the hole
    close(face.bounds().union(&hole.bounds()).inset(-13.0, -13.0, -13.0, -13.0), *ring);
    // none, transparent: no op; a path's hole is the path moved
    assert!(!paint_face(&g, &[("inner-shadow", "none")], false).iter().any(|o| matches!(o, Op::InnerShadow { .. })));
    assert!(
        !paint_face(&g, &[("inner-shadow", "0 1dp 0 #00000000")], false)
            .iter()
            .any(|o| matches!(o, Op::InnerShadow { .. }))
    );
    let path_look =
        [("shape", TRIANGLE), ("inner-shadow", "0 1dp 0 #ff000000"), ("depth-color", "#ff00ff00"), ("depth", "1dp")];
    let pg = of(CELL, &path_look, Face::Default, true, false);
    let path_ops = paint_face(&pg, &path_look, false);
    let first_fill = path_ops.iter().find_map(|o| if let Op::Fill { color, .. } = o { Some(*color) } else { None });
    assert_eq!(Some(Argb(0xFF00FF00_u32 as i32)), first_fill, "depth-color");
    let holes: Vec<&Shape> =
        path_ops.iter().filter_map(|o| if let Op::InnerShadow { hole, .. } = o { Some(hole) } else { None }).collect();
    assert_eq!(vec![&pg.face.unwrap().moved(0.0, 2.0)], holes);
}

fn styled(style: &str) -> Rc<Theme> {
    Rc::new(ok(theme_plain(&material_light_source().replace("</theme>", &format!("{style}\n</theme>")))))
}

#[test]
fn layers_in_order_shadow_fill_pressed_border_rule_b3() {
    let t = styled(
        "<style select=\"key.letter\" border=\"1dp #ff112233\"/>\n<style select=\"key.space\" press=\"ripple\"/>\n<style select=\"key.function\" fill=\"linear(90deg, @key 0%, @altKey 100%)\"/>\n<style select=\"key.enter\" fill=\"image(enter.png, 4 4 4 4, 3x)\"/>\n<style select=\"key[role=lang]\" fill=\"picture\"/>",
    );
    let s = scene(&portrait(), &t);
    let pressed = ops(&s, "q", true);
    assert_eq!(vec!["Shadow", "Fill", "Fill", "Stroke", "Text", "Text"], pressed.iter().map(kind).collect::<Vec<_>>());
    let Op::Stroke { shape, width, .. } = &pressed[3] else { panic!() };
    assert_eq!(2.625, *width);
    let q = s.keys.iter().find(|k| k.id == "q").unwrap();
    assert_eq!(bx(&q.shape).left + 2.625 / 2.0, bx(shape).left, "inside the face");
    assert_eq!(radii(&q.shape)[0] - 2.625 / 2.0, radii(shape)[0]);
    assert!(ops(&s, "space", true).iter().any(|o| matches!(o, Op::Ripple { .. })));
    assert!(ops(&s, "comma", false).iter().any(|o| matches!(o, Op::Gradient { .. })));
    assert!(ops(&s, "enter", false).iter().any(|o| matches!(o, Op::NineSlice { .. })));
    assert!(ops(&s, "lang", false).iter().any(|o| matches!(o, Op::Picture { .. })));
}

fn fills(o: &[Op]) -> Vec<(Shape, Argb)> {
    o.iter()
        .filter_map(|x| if let Op::Fill { shape, color, .. } = x { Some((shape.clone(), *color)) } else { None })
        .collect()
}

#[test]
fn flat_keys_and_face_keep() {
    let table = Env {
        flat: true,
        input: Input {
            ime: Some("table".into()),
            table: Some("erbi".into()),
            looking_up: true,
            composing: true,
            table_look_up: true,
            ..Input::default()
        },
        ..portrait()
    };
    let s = scene(&table, &material_light());
    let normal = ops(&s, "q", false);
    assert!(
        !normal.iter().any(|o| matches!(o, Op::Fill { .. } | Op::Shadow { .. })),
        "flat: no face, no shadow ({normal:?})"
    );
    let overlay = fills(&ops(&s, "q", true));
    assert_eq!(1, overlay.len());
    assert_eq!(Argb(0x1F000000), overlay[0].1);
    assert_eq!([0.0; 4], radii(&overlay[0].0), "@flat key radius=0: a square pressed area");
    let space = s.keys.iter().find(|k| k.id == "space").unwrap();
    assert!((10.0 * 2.625 - (bx(&space.shape).left - space.bounds.left)).abs() <= 1e-9);
    // face="keep": the block face 3.0 drew whatever 按键样式 said
    let keep = ops(&s, "lookup-on", false);
    assert!(keep.iter().any(|o| matches!(o, Op::Shadow { .. })), "{keep:?}");
    let kf = fills(&keep);
    assert_eq!(1, kf.len());
    assert_eq!(Argb(0xFF5CB5AB_u32 as i32), kf[0].1);
    let confirm = bx(&s.keys.iter().find(|k| k.id == "confirm").unwrap().shape);
    assert!(confirm.width() > confirm.height(), "确定 a block, not the flat Return's circle");
}

#[test]
fn the_keyboards_own_fill() {
    let s = scene(&floating(), &material_light());
    let base = fills(&s.base);
    assert_eq!(1, s.base.len());
    assert_eq!(Argb(0xFFECEFF1_u32 as i32), base[0].1);
    assert_eq!([7.0 * 2.625; 4], radii(&base[0].0), "@floating keyboard radius=7dp");
    let flat = scene(&Env { flat: true, ..portrait() }, &material_light());
    assert_eq!(1, flat.base.len());
    assert_eq!(Argb(0xFFECEFF1_u32 as i32), fills(&flat.base)[0].1);
}

fn board(row: &str) -> youmo_scene::layout::model::Layout {
    layout(&format!(
        "<keyboard xmlns=\"{NAMESPACE}\" id=\"t\" name=\"t\" family=\"symbols\" columns=\"10\"><row>{row}</row></keyboard>"
    ))
}

#[test]
fn press_face_is_the_pressed_fill_alone_and_a_nothing_box_has_no_press() {
    let t = styled("<style select=\"*/space\" press=\"face\"/>\n<style select=\"*/space:pressed\" fill=\"#ff0000\"/>");
    let s = scene(&portrait(), &t);
    let colours: Vec<Argb> = fills(&ops(&s, "space", true)).into_iter().map(|x| x.1).collect();
    assert_eq!(vec![Argb(0xFFFF0000_u32 as i32)], colours, "the pressed face, no overlay on it");
    // a key too narrow for its inset has a face of nothing, and nothing pressed
    let l = board("<key id=\"a\" label=\"a\" width=\"0.01\"/><key id=\"b\" label=\"b\" width=\"fill\"/>");
    let a = ops(&scene_of(&portrait(), &l, &material_light()), "a", true);
    assert!(!fills(&a).iter().any(|x| x.1 == Argb(0x1F000000)), "{a:?}");
}

fn alpha(c: Argb) -> u32 {
    (c.0 as u32) >> 24
}

#[test]
fn key_states_are_a_set() {
    let both: States = [KeyState::On, KeyState::Disabled].into_iter().collect();
    let e = Env { states: vec![("lang".into(), both.clone())], ..portrait() };
    let t = styled("<style select=\"*/lang:on:disabled\" fill=\"#00ff00\"/>");
    let s = scene(&e, &t);
    let lang = s.keys.iter().find(|k| k.id == "lang").unwrap();
    assert_eq!(both, lang.states);
    // its fill the style's, faded as it takes no press
    let green =
        |o: &Op| matches!(o, Op::Fill { color, .. } if (color.0 as u32) & 0xFFFFFF == 0x00FF00 && alpha(*color) < 0xFF);
    assert!(lang.ops(false).iter().any(green), "{:?}", lang.ops(false));
    assert!(lang.ops(true).iter().any(green), "pressed keeps the others");
    let locked = scene(&Env { shift: Shift::Lock, ..portrait() }, &material_light());
    let shift = locked.keys.iter().find(|k| k.id == "shift").unwrap();
    assert_eq!(States::from([KeyState::Locked]), shift.states);
}

// a key the app says takes no press now: every op of its face faded, none drawn at full alpha as an enabled one is
#[test]
fn a_disabled_key_is_faded() {
    let shown = ops(&scene(&portrait(), &material_light()), "lang", false);
    let e = Env { states: vec![("lang".into(), States::from([KeyState::Disabled]))], ..portrait() };
    let off = ops(&scene(&e, &material_light()), "lang", false);
    assert_eq!(shown.len(), off.len());
    assert!(fills(&shown).iter().any(|x| alpha(x.1) == 0xFF), "{shown:?}");
    assert!(!fills(&off).iter().any(|x| alpha(x.1) == 0xFF), "{off:?}");
}

#[test]
fn a_key_with_face_none_still_shows_its_press() {
    let l = board("<key id=\"a\" label=\"a\" width=\"10\" face=\"none\"/>");
    let s = scene_of(&portrait(), &l, &material_light());
    assert_eq!(1, s.keys.len());
    assert!(!ops(&s, "a", false).iter().any(|o| matches!(o, Op::Fill { .. } | Op::Shadow { .. })));
    assert_eq!(1, fills(&ops(&s, "a", true)).len());
}

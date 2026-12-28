//! Key marks top, long marks stay on their key, mark jump, one char text corner.
mod common;
use common::*;
use std::collections::HashMap;
use youmo_scene::engine::content::{Content, Looks, MIDDLE_GAP_DP, SYMBOL_DP};
use youmo_scene::engine::env::{Env, MarkSettings};
use youmo_scene::engine::expand::{self, ExpandedKey, Item};
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::engine::measure::{FixedMeasurer, Material, TextMeasurer};
use youmo_scene::kt::{OMap, oplus};
use youmo_scene::rules::key_mark_yield::{DROP_SHORTCUT, DROP_SYMBOL};
use youmo_scene::rules::key_marks::At;
use youmo_scene::scene::{KeyNode, MarkFate, Op, Scene, TextOp};
use youmo_scene::shape::Rect;
use youmo_scene::theme::cascade::TextLook;
use youmo_scene::theme::colors::Argb;

fn marks_env(f: impl FnOnce(&mut MarkSettings)) -> Env {
    let mut e = portrait();
    f(&mut e.marks);
    e
}

fn light(e: &Env) -> Scene {
    scene(e, &material_light())
}

fn text_of(s: &Scene, id: &str, t: &str) -> TextOp {
    texts(s, id).into_iter().find(|x| x.text == t).unwrap_or_else(|| panic!("no {t} on {id}"))
}

fn fates_of(s: &Scene, id: &str) -> Vec<(bool, MarkFate)> {
    s.keys.iter().find(|k| k.id == id).unwrap().fates.clone()
}

// 顶部 (0.6.1) drawn as content.rs draws the other places: apart from it, which is too large for another
// @Uat("KB-89")
#[test]
fn a_symbol_at_the_top_is_the_top_edges_middle_the_label_where_it_was() {
    // 顶部 (user 2026-11-13): over the letter, its box's top at the face's top as a corner's is; the label not moved
    // (底部 moves it up, under it there is no room otherwise); a shortcut at 顶部 the top edge's middle too
    let d = DENSITY;
    let corner = light(&marks_env(|m| m.char_shortcuts = false));
    let s = light(&marks_env(|m| {
        m.up_at = At::Top;
        m.char_shortcuts = false;
    }));
    let f = face(&s, "q");
    let one = text_of(&s, "q", "1");
    let q = text_of(&s, "q", "q");
    let size = SYMBOL_DP * d;
    // its box (FakeMeasurer: 0.6 of the size an advance, bold 1.05 of it) centred across, to a pixel
    assert!((f.center_x() - (one.x + 0.6 * 1.05 * size / 2.0)).abs() < 1.0, "centred across: {} in {f:?}", one.x);
    near(text_of(&corner, "q", "1").baseline, one.baseline, "as high as in its corner");
    near(text_of(&corner, "q", "q").baseline, q.baseline, "the label where it was");
    assert!(one.baseline < q.baseline - 1.05 * q.size * 0.5, "above the letter");
    let shortcut = light(&marks_env(|m| m.down_at = At::Top));
    let all: Vec<Rect> = icon_boxes(&shortcut, "a").into_iter().filter(|x| x.0 == "select-all").map(|x| x.1).collect();
    assert_eq!(1, all.len());
    let all = all[0];
    // laid out as its ImageView was: to the pixel
    assert!((face(&shortcut, "a").center_x() - all.center_x()).abs() < 1.0, "the shortcut centred across: {all:?}");
    assert!(all.bottom < face(&shortcut, "a").center_y(), "in the top half");
}

fn hello(e: &Env, up: At, down: At) -> (Scene, Vec<Op>) {
    let mut e = e.clone();
    e.marks.up_at = up;
    e.marks.down_at = down;
    e.marks.shortcuts = oplus(
        &portrait().marks.shortcuts,
        &[("full/q:down".to_string(), MarkContent::text("你好", Some("你…".into()), None))],
    );
    e.marks.user = vec!["full/q:down".into()];
    let s = light(&e);
    let o = ops(&s, "q", false);
    (s, o)
}

fn text_ops(o: &[Op]) -> Vec<&TextOp> {
    o.iter()
        .filter_map(|x| match x {
            Op::Text(t) => Some(t),
            _ => None,
        })
        .collect()
}

// @Uat("KB-89")
#[test]
fn a_text_at_the_top_is_kept_between_the_corners_on_its_edge() {
    // review 061-small S6: 「你好」 at 顶部 read on into 右上's 「1」 as 「你好1」; steps down where it does not fit
    // between them, a gap from each (the synthetic measurer's narrow room: down to the sign), whole where the
    // top has no corner mark
    let d = DENSITY;
    let (s, drawn) = hello(&portrait(), At::TopRight, At::Top);
    let one = *text_ops(&drawn).iter().find(|t| t.text == "1").unwrap();
    assert!(text_ops(&drawn).iter().all(|t| t.text != "你好"), "stepped down: {drawn:?}");
    let sign: Vec<Rect> = icon_boxes_of(&drawn).into_iter().filter(|x| x.0 == "short-text").map(|x| x.1).collect();
    assert_eq!(1, sign.len());
    assert!(sign[0].right <= one.x - MIDDLE_GAP_DP * d + 0.01, "a gap from the 1: {:?}, {}", sign[0], one.x);
    assert_eq!(vec![(false, MarkFate::Sign)], fates_of(&s, "q"));
    let (alone, whole) = hello(&portrait(), At::BottomRight, At::Top);
    assert!(text_ops(&whole).iter().any(|t| t.text == "你好"), "no corner at the top: whole: {whole:?}");
    assert_eq!(vec![(false, MarkFate::AsSet)], fates_of(&alone, "q"));
}

#[test]
fn a_text_at_the_top_is_cut_to_its_first_character_before_the_sign() {
    // user 2026-11-14: 1 dp from the corner, so its first character and 「…」 fit where they can (portrait q's
    // 「你…」 beside its 「1」, the sign at 2 dp), the corner's mark where it was; keys a little wider than the
    // fixture's, where the synthetic measurer's 「你…」 fits only 1 dp off
    let d = DENSITY;
    let wider = Env { width: 1120.0, ..portrait() };
    let (s, drawn) = hello(&wider, At::TopRight, At::Top);
    assert_eq!(vec![(false, MarkFate::Shortened("你…".into()))], fates_of(&s, "q"));
    let one = *text_ops(&drawn).iter().find(|t| t.text == "1").unwrap();
    let cut: Vec<&TextOp> = text_ops(&drawn).into_iter().filter(|t| t.text == "你…").collect();
    assert_eq!(1, cut.len());
    let cut = cut[0];
    assert!(icon_boxes_of(&drawn).iter().all(|x| x.0 != "short-text"), "no sign: {drawn:?}");
    // its ink's right (the synthetic measurer's: 0.05 of the size in) a gap from the 1's ink
    assert!(
        cut.x + (1.0 + 0.6 - 0.05) * cut.size <= one.x + 0.05 * one.size - MIDDLE_GAP_DP * d + 0.01,
        "a gap from the 1: {cut:?}, {one:?}"
    );
    let (_, below) = hello(&wider, At::TopRight, At::BottomRight);
    near(text_ops(&below).iter().find(|t| t.text == "1").unwrap().x, one.x, "the corner's 1 not moved for it");
}

// A long first the user set (a 0.5 backup's 「5%葡萄糖注射液100ml」 as a letter's long press) drawn as its corner
// symbol stays on its own key: none of a key's marks reaches past its face.
const LONG: &str = "5%葡萄糖注射液100ml";

fn shortcut_key<'a>(s: &'a Scene, n: &str) -> &'a KeyNode {
    s.keys.iter().find(|k| k.shortcut.as_deref() == Some(n)).unwrap()
}

fn mark_texts(k: &KeyNode) -> Vec<TextOp> {
    k.ops(false)
        .iter()
        .filter_map(|o| match o {
            Op::Text(t) if t.part.as_deref() == Some("mark") => Some(t.clone()),
            _ => None,
        })
        .collect()
}

fn outside(at: At) -> Vec<String> {
    let env = forms::env("qwerty", &forms::block());
    let keys = ["full/g", "full/h", "full/l", "full/z"];
    let set: OMap<String, MarkContent> =
        keys.iter().map(|k| (format!("{k}:up"), MarkContent::Symbol(LONG.into()))).collect();
    let marks = MarkSettings {
        up_at: at,
        down_at: if at != At::TopLeft { At::TopLeft } else { At::TopRight },
        shortcuts: oplus(&preset_marks(), &set),
        user: keys.iter().map(|k| format!("{k}:up")).collect(),
        ..MarkSettings::default()
    };
    let s = forms::scene("qwerty", &Env { marks, ..env });
    let mut out = Vec::new();
    for k in s.keys.iter().filter(|k| k.shortcut.as_deref().is_some_and(|x| keys.contains(&x))) {
        for t in mark_texts(k) {
            let m = FixedMeasurer.measure_spaced(&t.text, &t.font, t.weight, t.size, t.letter_spacing).ink;
            let left = t.x + m.left * t.scale_x;
            let right = t.x + m.right * t.scale_x;
            if left < k.bounds.left || right > k.bounds.right {
                out.push(format!(
                    "{:?} {at:?} {}: {left}..{right} of {}..{}",
                    k.shortcut, t.text, k.bounds.left, k.bounds.right
                ));
            }
        }
    }
    out
}

#[test]
fn a_long_first_stays_on_its_key() {
    let all = [At::TopRight, At::BottomRight, At::TopLeft, At::BottomLeft, At::Top, At::Bottom];
    assert_eq!(Vec::<String>::new(), all.into_iter().flat_map(outside).collect::<Vec<_>>());
}

#[test]
fn a_first_wider_than_its_key_is_left_out_and_said_so_a_short_one_is_drawn() {
    // a mark with no room is left out (specs/keys.md): the settings page tells it (MarkFate.Dropped)
    let env = forms::env("qwerty", &forms::block());
    let marks = MarkSettings {
        up_at: At::BottomRight,
        down_at: At::TopLeft,
        shortcuts: oplus(
            &preset_marks(),
            &[
                ("full/l:up".to_string(), MarkContent::Symbol(LONG.into())),
                ("full/c:up".to_string(), MarkContent::Symbol("清账".into())),
            ],
        ),
        user: vec!["full/l:up".into(), "full/c:up".into()],
        ..MarkSettings::default()
    };
    let s = forms::scene("qwerty", &Env { marks, ..env });
    assert_eq!(vec![(true, MarkFate::Dropped)], shortcut_key(&s, "full/l").fates);
    assert_eq!(vec![(true, MarkFate::AsSet)], shortcut_key(&s, "full/c").fates);
    let c: Vec<String> = mark_texts(shortcut_key(&s, "full/c")).into_iter().map(|t| t.text).collect();
    assert_eq!(vec!["清账"], c);
}

// A pixel's rounding never moves a mark more than a pixel nor changes what is kept (S4e): the review's cases,
// the keyboard a hair narrower and wider about each.
type Marks = HashMap<String, Vec<(String, (f64, f64))>>;

// what each key draws but its label, by what it is, where on its face
fn marks(s: &Scene) -> Marks {
    let mut out = HashMap::new();
    for k in &s.keys {
        let f = k.bounds;
        let mut m: Vec<(String, (f64, f64))> = k
            .ops(false)
            .iter()
            .filter_map(|o| match o {
                Op::Icon { name, bx, .. } => Some((format!("icon {name}"), (bx.left - f.left, bx.top - f.top))),
                Op::Text(t) if k.label.as_deref() != Some(t.text.as_str()) => {
                    Some((format!("text {}", t.text), (t.x - f.left, t.baseline - f.top)))
                }
                _ => None,
            })
            .collect();
        m.sort_by(|a, b| a.0.cmp(&b.0));
        out.insert(k.id.clone(), m);
    }
    out
}

const STEPS: i32 = 3;
const STEP: f64 = 0.0001;

fn steady(what: &str, board: &str, at: &dyn Fn(f64) -> Env, f: f64) {
    let shots: Vec<(f64, Marks)> = (-STEPS..=STEPS)
        .map(|i| f + i as f64 * STEP)
        .map(|x| (x, marks(&forms::scene(board, &told(board, &at(x))))))
        .collect();
    for w in shots.windows(2) {
        let ((fa, a), (fb, b)) = (&w[0], &w[1]);
        for (key, ma) in a {
            let mb = &b[key];
            let na: Vec<&String> = ma.iter().map(|x| &x.0).collect();
            let nb: Vec<&String> = mb.iter().map(|x| &x.0).collect();
            assert_eq!(na, nb, "{what} {key}: the same kept at {fa} and {fb}");
            for (x, y) in ma.iter().zip(mb) {
                let moved = (x.1.0 - y.1.0).abs().max((x.1.1 - y.1.1).abs());
                assert!(moved <= 1.0, "{what} {key} {}: moved {moved} px from {fa} to {fb}", x.0);
            }
        }
    }
}

// the board as forms::env tells it, with the marks [e] sets by name over the built-in ones (forms::env puts only those)
fn told(board: &str, e: &Env) -> Env {
    let mut t = forms::env(board, e);
    t.marks.shortcuts = oplus(&t.marks.shortcuts, &e.marks.shortcuts);
    t
}

fn shortcuts(at: At) -> MarkSettings {
    MarkSettings {
        up_at: if at == At::TopRight { At::TopLeft } else { At::TopRight },
        down_at: at,
        shortcuts: oplus(
            &preset_marks(),
            &[
                ("fn/numbers:up".to_string(), MarkContent::text("全选", None, None)),
                ("fn/numbers:down".to_string(), MarkContent::Icon("undo".into())),
            ],
        ),
        ..MarkSettings::default()
    }
}

#[test]
fn qwerty_compact_at_a_widths_hair() {
    for at in [At::TopRight, At::TopLeft] {
        // 123's two marks, set by its name, are among what is held steady
        let c = forms::compact();
        let e = Env { width: 1080.0, height: 468.0, marks: shortcuts(at), ..c.clone() };
        let numbers: Vec<String> =
            marks(&forms::scene("qwerty", &told("qwerty", &e)))["numbers"].iter().map(|x| x.0.clone()).collect();
        assert!(numbers.contains(&"text 全选".into()) && numbers.contains(&"icon undo".into()), "{at:?}: {numbers:?}");
        steady(
            &format!("qwerty compact {at:?}"),
            "qwerty",
            &|f| Env { width: 1080.0 * f, height: 468.0 * (0.8 + 0.2 * f), marks: shortcuts(at), ..c.clone() },
            0.8874,
        );
    }
}

#[test]
fn floating_landscape_at_a_widths_hair() {
    let fl = forms::form("floating-landscape");
    steady("floating-landscape", "qwerty", &|f| Env { width: fl.width * f, ..fl.clone() }, 0.9629);
}

// A user's 文字 slot of one character is drawn as a 长按首选 corner is: a QQ group's 九键 had 「1」 set on 1 and 「0」
// on the space drawn smaller and thinner than 2's and 3's corners.
fn style(t: &TextOp) -> (String, i32, f64, Argb) {
    (t.font.clone(), t.weight, t.size, t.color)
}

fn corner_env(set: &OMap<String, MarkContent>, board: &str, form: &Env) -> Env {
    let mut base = forms::env(board, form);
    base.marks.shortcuts = oplus(&base.marks.shortcuts, set);
    base.marks.user = set.iter().map(|x| x.0.clone()).collect();
    base
}

fn corner(s: &Scene, name: &str, text: &str) -> TextOp {
    shortcut_key(s, name)
        .ops(false)
        .iter()
        .find_map(|o| match o {
            Op::Text(t) if t.text == text => Some(t.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no {text} on {name}"))
}

// @Uat("T9-71")
#[test]
fn a_one_character_text_looks_as_the_firsts_beside_it() {
    let alike = |two: &TextOp, t: &TextOp| assert_eq!(style(two), style(t));
    let sized =
        |two: &TextOp, t: &TextOp| assert_eq!((two.weight, two.size), (t.weight, t.size), "drawn as {:?}", style(t));
    let longer = |two: &TextOp, t: &TextOp| {
        assert!(t.size < two.size && t.weight < two.weight, "「12」 {:?} beside 「2」 {:?}", style(t), style(two))
    };
    let clusters = |two: &TextOp, t: &TextOp| assert!(t.weight < two.weight, "drawn as {:?}", style(t));
    type Check<'a> = &'a dyn Fn(&TextOp, &TextOp);
    let mut rows: Vec<(&str, &str, &str, Check)> = vec![
        ("on 1, as 2's 「2」 beside it", "t9/1", "1", &alike),
        ("on the space", "fn/space", "0", &alike),
        ("a longer text keeps the shortcut's look", "t9/1", "12", &longer),
        ("two clusters stay a text", "t9/1", "❤️❤️", &clusters),
    ];
    // ❤️ with its VS16, a flag, a ZWJ family, a keycap, e and a combining acute, 中, 𠀀 past the BMP, 👍 and its skin tone
    for t in ["❤️", "🇨🇳", "👨‍👩‍👧", "1️⃣", "é", "中", "𠀀", "👍🏽"] {
        rows.push(("one cluster is one character, not one code point", "t9/1", t, &sized));
    }
    assert_rows(
        rows,
        |(why, name, text, _)| format!("「{text}」 on {name}: {why}"),
        |&(_, name, text, check)| {
            let set = vec![(format!("{name}:up"), MarkContent::text(text, None, None))];
            let s = forms::scene("nine", &corner_env(&set, "nine", &forms::block()));
            check(&corner(&s, "t9/2", "2"), &corner(&s, name, text))
        },
    );
}

// @Uat("T9-71")
#[test]
fn a_real_shortcut_beside_it_stays_the_first_shortcut() {
    let set = vec![
        ("t9/1:up".to_string(), MarkContent::text("1", None, None)),
        ("t9/1:down".to_string(), MarkContent::text("12", None, None)),
    ];
    let e = corner_env(&set, "nine", &forms::block());
    let rows = ok(expand::rows(&forms::layout("nine"), &forms::fragments(), &e, None));
    let key: &ExpandedKey = rows
        .iter()
        .flat_map(|r| r.items.iter())
        .find_map(|i| match i {
            Item::Key(k) if k.attrs.shortcut.as_deref() == Some("t9/1") => Some(&**k),
            _ => None,
        })
        .unwrap();
    let cell = Rect::new(0.0, 0.0, 120.0 * e.density, 60.0 * e.density);
    let theme = material_light();
    let empty = Vec::new();
    let looks = Looks { of: Box::new(|_| TextLook::new(&empty, &theme)) };
    let marks = Content::new(&e, &FixedMeasurer, &Material, Vec::new()).of(
        key,
        &cell,
        &cell,
        &looks,
        None,
        true,
        &Vec::new(),
        &[&looks],
    );
    let way = |up: bool| {
        let m: Vec<_> = marks.marks.iter().filter(|m| m.way.as_ref().is_some_and(|w| w.up == up)).collect();
        assert_eq!(1, m.len());
        m[0].drop
    };
    assert_eq!(DROP_SYMBOL, way(true));
    // else the down text is left out sooner than a first shortcut is
    assert_eq!(DROP_SHORTCUT, way(false));
}

// @Uat("T9-71")
#[test]
fn crowded_on_a_narrow_key_it_takes_the_texts_look() {
    let drawn = |form: &Env| {
        let set = vec![("zyfull/3:up".to_string(), MarkContent::text("中", None, None))];
        let s = forms::scene("zhuyin", &corner_env(&set, "zhuyin", form));
        let key = shortcut_key(&s, "zyfull/3");
        let fate = key.fates.iter().find(|x| x.0).map(|x| x.1.clone());
        (corner(&s, "zyfull/3", "中"), fate)
    };
    let (roomy, _) = drawn(&forms::block());
    // 360 dp, 大千 compact: the symbol class shrinks while no shortcut class does
    let (narrow, fate) = drawn(&Env { density: 3.0, ..forms::form("compact") });
    assert!(narrow.weight < roomy.weight, "narrow {:?}, roomy {:?}", style(&narrow), style(&roomy));
    assert_eq!(Some(MarkFate::AsSet), fate);
}

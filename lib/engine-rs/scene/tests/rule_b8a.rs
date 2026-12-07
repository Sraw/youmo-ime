//! Kotlin RuleB8aTest: a label wider than its key's room shrinks its class, then alone; ink standing out moved back in.
mod common;
use common::*;
use youmo_scene::engine::env::Env;
use youmo_scene::engine::measure::{FixedMeasurer, Material, TextMeasurer, TextMetrics};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::layout::model::Layout;
use youmo_scene::layout::reader::NAMESPACE;
use youmo_scene::rules::key_mark_yield::MAX_CLASS_SHRINK;
use youmo_scene::scene::{Op, Scene, TextOp};
use youmo_scene::shape::Rect;

const D: f64 = DENSITY;

fn board(row: &str) -> Layout {
    layout(&format!(
        "<keyboard xmlns=\"{NAMESPACE}\" id=\"t\" name=\"t\" family=\"symbols\" columns=\"10\"><row>{row}</row></keyboard>"
    ))
}

fn two() -> Layout {
    board("<key id=\"a\" label=\"a\" width=\"1\"/><key id=\"w\" label=\"ab\" width=\"1\"/>")
}

fn room(s: &Scene) -> Rect {
    let f = face(s, "w");
    Rect::new(f.left + 2.0 * D, f.top, f.right - 2.0 * D, f.bottom)
}

fn single(s: &Scene, id: &str) -> TextOp {
    let t = texts(s, id);
    assert_eq!(1, t.len(), "{id}: {t:?}");
    t.into_iter().next().unwrap()
}

fn with(m: &dyn TextMeasurer, env: &Env, l: &Layout) -> Scene {
    ok(SceneBuilder::new(material_light(), env, m, &Material, None).build(l, &Vec::new()))
}

fn wide(w: f64) -> Env {
    Env { width: w, ..portrait() }
}

struct Skewed;
impl TextMeasurer for Skewed {
    fn measure(&self, text: &str, font: &str, weight: i32, size: f64) -> TextMetrics {
        let m = FixedMeasurer.measure(text, font, weight, size);
        let i = m.ink;
        TextMetrics { ink: Rect::new(i.left + 0.1 * m.advance, i.top, i.right + 0.1 * m.advance, i.bottom), ..m }
    }
}

struct Steps;
impl TextMeasurer for Steps {
    fn measure(&self, text: &str, font: &str, weight: i32, size: f64) -> TextMetrics {
        let m = FixedMeasurer.measure(text, font, weight, size);
        let g = FixedMeasurer.measure(text, font, weight, (size / 2.0).ceil() * 2.0).ink;
        let i = m.ink;
        TextMetrics { ink: Rect::new(i.left.floor(), i.top, i.left.floor() + (g.right - g.left).ceil(), i.bottom), ..m }
    }
}

struct StandsOut;
impl TextMeasurer for StandsOut {
    fn measure(&self, text: &str, font: &str, weight: i32, size: f64) -> TextMetrics {
        let m = FixedMeasurer.measure(text, font, weight, size);
        TextMetrics { ink: Rect::new(m.advance * 0.4, m.ink.top, m.advance * 1.3, m.ink.bottom), ..m }
    }
}

// a label a little wider than its room shrinks its class all, the most its widest needs
#[test]
fn a_label_a_little_wider_than_its_room_shrinks_its_class_all_rule_b8a() {
    let l = two();
    let ink = 1.1 * 23.0 * D;
    let s = (700..=1080)
        .step_by(2)
        .map(|w| scene_of(&wide(w as f64), &l, &material_light()))
        .find(|s| (0.95..=0.98).contains(&(room(s).width() / ink)))
        .unwrap();
    let w = single(&s, "w");
    assert!(w.size * 1.1 <= room(&s).width() + 0.5, "within its room: {} in {}", w.size * 1.1, room(&s).width());
    let needs = 23.0 * D * room(&s).width() / ink;
    assert!((needs - w.size).abs() < 0.001 * 23.0 * D, "as much smaller as it needs: expected {needs}, was {}", w.size);
    assert_eq!(w.size, single(&s, "a").size, "its class one size");
}

// ink off to one side of its advance: its ink's middle the room's, so the class smaller leaves it within both sides
#[test]
fn a_label_a_little_wider_with_its_ink_off_to_one_side_ends_within_its_room_rule_b8a() {
    let l = two();
    let s = (700..=1080)
        .step_by(2)
        .map(|w| with(&Skewed, &wide(w as f64), &l))
        .find(|s| (1.025..=1.035).contains(&(1.1 * 23.0 * D / room(s).width())))
        .unwrap();
    let r = room(&s);
    let t = single(&s, "w");
    let ink = Skewed.measure(&t.text, &t.font, t.weight, t.size).ink;
    assert!(t.x + ink.left >= r.left - 0.01, "its left within: {} of {}", t.x + ink.left, r.left);
    assert!(t.x + ink.right <= r.right + 0.01, "its right within: {} of {}", t.x + ink.right, r.right);
    assert!(t.size < 23.0 * D, "smaller");
}

// a font whose ink grows by steps with its size (hinting): a label shrunk alone measured again at the class's most
#[test]
fn a_label_whose_ink_grows_by_steps_ends_within_its_room_rule_b8a() {
    let mut out = Vec::new();
    for label in ["ab", "abcd", "abcdefghij"] {
        let l = board(&format!("<key id=\"w\" label=\"{label}\" width=\"1\"/><key id=\"x\" label=\"x\" width=\"1\"/>"));
        for w in (600..=1080).step_by(3) {
            let s = with(&Steps, &wide(w as f64), &l);
            let f = face(&s, "w");
            let t = single(&s, "w");
            let i = Steps.measure(&t.text, &t.font, t.weight, t.size).ink;
            if t.x + i.left < f.left + 2.0 * D - 0.5 || t.x + i.right > f.right - 2.0 * D + 0.5 {
                out.push(format!("{label} at {w}: {}..{}", t.x + i.left, t.x + i.right));
            }
        }
    }
    assert_eq!(Vec::<String>::new(), out);
}

// past what its class gives: the class that much smaller, the label shrunk alone the rest
#[test]
fn a_label_wider_than_its_room_shrunk_alone_to_fit_rule_b8a() {
    let l = board("<key id=\"a\" label=\"a\" width=\"1\"/><key id=\"w\" label=\"abcdefghij\" width=\"1\"/>");
    let s = scene_of(&portrait(), &l, &material_light());
    near(23.0 * D * (1.0 - MAX_CLASS_SHRINK), single(&s, "a").size, "the class at its cap");
    let r = room(&s);
    let w = single(&s, "w");
    near(r.width() / 5.9, w.size, "shrunk to the room");
    near(r.left, w.x + 0.05 * w.size, "its ink's left the room's");
    near(1.0, w.scale_x, "both ways alike");
}

// a label that fits across but whose ink stands out (a fullwidth bracket's bearing) moved in, its size kept
#[test]
fn a_label_whose_ink_stands_out_of_its_room_moved_back_into_it_rule_b8a() {
    let l = board("<key id=\"w\" label=\"ab\" width=\"1\"/>");
    let s = with(&StandsOut, &portrait(), &l);
    let r = room(&s);
    let w = single(&s, "w");
    let advance = 2.0 * 0.6 * w.size;
    assert!(0.9 * advance < r.width(), "fits across");
    near(23.0 * D, w.size, "its size kept");
    assert!(r.center_x() - advance / 2.0 + 1.3 * advance > r.right, "stood out");
    near(r.right, w.x + 1.3 * advance, "its ink's right the room's");
}

fn fixed_ink(t: &TextOp) -> Rect {
    let i = FixedMeasurer.measure(&t.text, &t.font, t.weight, t.size).ink;
    Rect::new(t.x + i.left * t.scale_x, t.baseline + i.top, t.x + i.right * t.scale_x, t.baseline + i.bottom)
}

// a letter shrunk alone has its symbol kept apart from it as drawn, never over it
#[test]
fn a_letter_shrunk_to_its_room_keeps_apart_from_its_symbol_rule_b8a() {
    let s = scene(&Env { width: 540.0, height: 600.0, ..portrait() }, &material_light());
    let mut both = 0;
    for k in s.keys.iter().filter(|k| k.kind == "letter" && k.role.is_none()) {
        let texts: Vec<TextOp> = k
            .ops(false)
            .iter()
            .filter_map(|o| match o {
                Op::Text(t) => Some(t.clone()),
                _ => None,
            })
            .collect();
        let li = texts.iter().position(|t| t.text == k.id).unwrap();
        let letter = &texts[li];
        assert!(letter.size < 23.0 * D * (1.0 - MAX_CLASS_SHRINK), "{} shrunk past the cap", k.id);
        let g = fixed_ink(letter);
        for (_, m) in texts.iter().enumerate().filter(|(i, _)| *i != li) {
            let i = fixed_ink(m);
            both += 1;
            assert!(
                i.right <= g.left || i.left >= g.right || i.bottom <= g.top || i.top >= g.bottom,
                "{}: {} {i:?} over {g:?}",
                k.id,
                m.text
            );
        }
    }
    assert!(both > 20, "symbols shown: {both}");
}

fn qqqq(attrs: &str) -> Layout {
    layout(&test_data("qwerty.xml").replace("label=\"{case:q}\"", &format!("label=\"qqqq\"{attrs}")))
}

struct Tall(TextMetrics);
impl TextMeasurer for Tall {
    fn measure(&self, text: &str, font: &str, weight: i32, size: f64) -> TextMetrics {
        let f = FixedMeasurer.measure(text, font, weight, size);
        if text != "qqqq" {
            return f;
        }
        TextMetrics { top: self.0.top, bottom: self.0.bottom, ..f }
    }
}

// the symbol yields to the glyph as drawn, not as measured before shrinking
#[test]
fn a_label_shrunk_to_its_room_has_the_marks_of_one_that_wide_rule_b8a() {
    // the four q's line as tall at any size, so the two keys' glyphs differ in nothing but how they came to their size
    let m = Tall(FixedMeasurer.measure("qqqq", "system", 400, 23.0 * D));
    let r = |v: f64| (v * 1000.0).round() / 1000.0;
    let mark = |s: &Scene| -> Vec<TextOp> {
        texts(s, "q")
            .into_iter()
            .filter(|t| t.text != "qqqq")
            .map(|t| TextOp { x: r(t.x), baseline: r(t.baseline), size: r(t.size), ..t })
            .collect()
    };
    let the_q = |s: &Scene| texts(s, "q").into_iter().find(|t| t.text == "qqqq").unwrap();
    for height in [240.0, 300.0, 360.0, 400.0, 500.0] {
        let low = Env { height, ..portrait() };
        let wide = with(&m, &low, &qqqq(""));
        let q = the_q(&wide);
        let room = face(&wide, "q").width() - 4.0 * D;
        near(room, 2.3 * q.size, &format!("shrunk to the room at {height}"));
        let dp = (q.size / D / (1.0 - MAX_CLASS_SHRINK)).to_string();
        let dp = &dp[..(dp.find('.').unwrap() + 10).min(dp.len())];
        let as_wide = with(&m, &low, &qqqq(&format!(" text-size=\"{dp}\"")));
        near(q.size, the_q(&as_wide).size, &format!("as large at {height}"));
        assert_eq!(mark(&as_wide), mark(&wide), "at {height}");
        if height >= 360.0 {
            assert_eq!(1, mark(&wide).len(), "a symbol at {height}");
        }
    }
}

struct Never(f64);
impl TextMeasurer for Never {
    fn measure(&self, text: &str, font: &str, weight: i32, size: f64) -> TextMetrics {
        let f = FixedMeasurer.measure(text, font, weight, size);
        if text != "qqqq" {
            return f;
        }
        TextMetrics { advance: self.0, ink: Rect::new(0.0, f.ink.top, self.0, f.ink.bottom), ..f }
    }
}

// a label whose ink never comes within its room: drawn at the least the search reaches, and warned of
#[test]
fn a_label_never_within_its_room_is_a_warning_rule_b8a() {
    let env = portrait();
    let b = qqqq("");
    let s = with(&Never(env.width), &env, &b);
    assert!(s.warnings.iter().any(|w| w.message.contains("qqqq")), "{:?}", s.warnings);
    let fine = with(&FixedMeasurer, &env, &b);
    assert!(!fine.warnings.iter().any(|w| w.message.contains("qqqq")), "{:?}", fine.warnings);
}

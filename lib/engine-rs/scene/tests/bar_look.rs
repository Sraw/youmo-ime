//! Kotlin BarLookTest: the candidate bar and the expanded candidates (BarLook), and the sample bar (BarSample).
mod common;
use common::*;
use std::rc::Rc;
use youmo_scene::engine::bar_look::{
    self, BLOCK_INSET, BLOCK_RADIUS, BarLook, Base, CandidateLook, LabelStyle, PreeditLook, ToolIconSizes, ToolbarLook,
    Underline,
};
use youmo_scene::engine::bar_sample::{self, Metrics, Sample};
use youmo_scene::engine::measure::FixedMeasurer;
use youmo_scene::scene::{KeyState, Op, Scene, States, TextOp};
use youmo_scene::shape::{Rect, Shape};
use youmo_scene::theme::Theme;
use youmo_scene::theme::cascade::Cascades;
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::selector::Set;
use youmo_scene::theme::values::{Inset, Radius, Value};
use youmo_scene::theme::writer;

fn look_of(t: &Rc<Theme>, scenes: &[&str], block: bool) -> BarLook {
    let s: Set = scenes.iter().map(|x| x.to_string()).collect();
    BarLook::of(&Cascades::new(t.clone()), &s, block)
}

fn look(t: &Rc<Theme>) -> BarLook {
    look_of(t, &[], true)
}

fn light() -> BarLook {
    look(&material_light())
}

fn styled_warnings(style: &[&str]) -> Vec<String> {
    warnings(&with_style(style))
}

fn argb(v: u32) -> Argb {
    Argb(v as i32)
}

// material-light's colours (its <colors>)
const TEXT: u32 = 0xFF37474F;
const COMMENT: u32 = 0xFF7A858A;
const PRESS: u32 = 0x1F000000;
const ACTIVE_BACKGROUND: u32 = 0xFF80CBC4;

// the candidates' words black: read on any block darker than its bar
const BLACK: &str = "<style select=\"candidate\" color=\"#000000\"/>";

fn color_of(t: &Theme, name: &str) -> Argb {
    t.colors.iter().find(|c| c.0 == name).unwrap_or_else(|| panic!("no {name}")).1
}

fn candidate(fill: Option<Argb>, pressed: u32, color: Argb, label: Argb, comment: Argb) -> CandidateLook {
    CandidateLook {
        fill,
        pressed: argb(pressed),
        color,
        label_color: label,
        comment_color: comment,
        font: None,
        weight: None,
        radius: None,
        inset: None,
    }
}

fn radius(r: f64) -> Radius {
    Radius { corners: [r; 4], half: false }
}

fn inset(top: f64, right: f64, bottom: f64, left: f64) -> Inset {
    Inset { top, right, bottom, left }
}

#[test]
fn none_set_is_the_bar_as_the_app_drew_it() {
    let l = light();
    let plain = candidate(None, PRESS, argb(TEXT), argb(TEXT), argb(COMMENT));
    assert_eq!(plain, l.plain);
    assert_eq!(plain, look_of(&material_light(), &[], false).first, "首选加底色 off: the first as the others");
    assert_eq!(
        CandidateLook { fill: l.first.fill, radius: Some(BLOCK_RADIUS), inset: Some(BLOCK_INSET), ..plain.clone() },
        l.first,
        "else the block alone"
    );
    let chosen = candidate(Some(argb(ACTIVE_BACKGROUND)), PRESS, argb(TEXT), argb(TEXT), argb(TEXT));
    assert_eq!(chosen, l.selected, "selected: the active colours, its comment too");
    assert_eq!(chosen, l.first_selected);
    assert_eq!(None, l.base, "material-light's bar transparent: the keyboard's base");
    assert_eq!(radius(0.0), l.radius);
    assert_eq!(inset(0.0, 0.0, 0.0, 0.0), l.inset);
    assert_eq!(None, l.padding, "the app's, of 候选字号");
    assert_eq!(0.0, l.gap_dp);
    assert_eq!(None, l.label_style, "the place's own");
    assert_eq!(Some(argb(PRESS)), l.divider, "material-light's divider: #1f000000");
    assert_eq!(None, l.panel, "panel transparent: the keyboard's base");
    // LookTheme's flat keyboard: the panel the bar's colour (ThemeColors.panel's)
    let flat = theme(&["<style select=\"@flat panel\" fill=\"@bar\"/>"]);
    assert_eq!(Some(argb(0xFFE4E7E9)), look_of(&flat, &["flat"], true).panel);
    assert_eq!(None, look(&flat).panel);
}

#[test]
fn a_themes_candidates_read() {
    let t = theme(&[
        "<style select=\"bar\" fill=\"#ff102030\"/>",
        "<style select=\"candidate\" fill=\"#ffffffff\" radius=\"50%\" inset=\"6dp 2dp\" padding=\"0 12dp 0 10dp\" gap=\"4dp\" label-style=\"dot\" color=\"#ff111111\" font=\"system\" weight=\"700\"/>",
        "<style select=\"candidate:first\" fill=\"@accentKey\" color=\"#ffffffff\"/>",
        "<style select=\"candidate label\" color=\"#ff222222\"/>",
        "<style select=\"candidate:first comment\" color=\"#ff333333\"/>",
        "<style select=\"candidate:selected\" fill=\"#ff444444\"/>",
        "<style select=\"candidate:pressed\" overlay=\"#40000000\"/>",
        "<style select=\"candidates-divider\" fill=\"transparent\"/>",
        "<style select=\"candidates-panel\" fill=\"#ff555555\"/>",
    ]);
    let l = look(&t);
    assert_eq!(Some(Base::Solid(argb(0xFF102030))), l.base);
    assert_eq!(Radius { corners: [0.0; 4], half: true }, l.radius, "a pill");
    assert_eq!(inset(6.0, 2.0, 6.0, 2.0), l.inset);
    assert_eq!(Some(inset(0.0, 12.0, 0.0, 10.0)), l.padding);
    assert_eq!(4.0, l.gap_dp);
    assert_eq!(Some(LabelStyle::Dot), l.label_style);
    assert_eq!(None, l.divider, "transparent: none drawn");
    assert_eq!(Some(argb(0xFF555555)), l.panel);
    let styled = |fill: Argb, color: Argb, label: Argb, comment: Argb| CandidateLook {
        font: Some("system".into()),
        weight: Some(700),
        ..candidate(Some(fill), 0x40000000, color, label, comment)
    };
    assert_eq!(
        styled(argb(0xFFFFFFFF), argb(0xFF111111), argb(0xFF222222), argb(0xFF111111)),
        l.plain,
        "the comment the words' colour, inherited"
    );
    // the first: its own fill and words' colour; the comment's of :first comment; the label's of its part
    let accent = color_of(&t, "accentKey");
    assert_eq!(styled(accent, argb(0xFFFFFFFF), argb(0xFF222222), argb(0xFF333333)), l.first);
    // selected: only what a style naming :selected sets; else the active colours
    let active = color_of(&t, "genericActiveForeground");
    assert_eq!(styled(argb(0xFF444444), active, active, active), l.selected);
    assert_eq!(Some(argb(0xFF444444)), l.first_selected.fill);
    assert_eq!(l.candidate(true, false), &l.first);
    assert_eq!(l.candidate(false, true), &l.selected);
    // the first pressed: its own overlay where a style names it
    let first_pressed = look(&theme(&[
        "<style select=\"candidate:pressed\" overlay=\"#40000000\"/>",
        "<style select=\"candidate:first:pressed\" overlay=\"#60ffffff\"/>",
    ]));
    assert_eq!(argb(0x60FFFFFF), first_pressed.first.pressed);
    assert_eq!(argb(0x40000000), first_pressed.plain.pressed);
}

// KB-127: 首选加底色: the accent's tint, rounded and inset on a bar of square candidates
#[test]
fn the_first_has_a_block_where_the_theme_sets_it_none() {
    let l = light();
    let off = look_of(&material_light(), &[], false);
    assert_eq!(Some(argb(0x475CB5AB)), l.first.fill, "material-light's accent #5cb5ab at 28%");
    assert_eq!(Some(radius(8.0)), l.first.radius);
    assert_eq!(Some(inset(5.0, 1.0, 5.0, 1.0)), l.first.inset);
    assert_eq!(None, l.plain.fill);
    assert_eq!(None, l.plain.radius, "the others the bar's shape");
    assert_eq!(l.selected, off.selected, "selected (the window's cursor) as ever");
    assert_eq!(l.first_selected, off.first_selected);
    assert_eq!(argb(TEXT), l.first.color, "the text untouched");
}

// KB-127: deep-blue's accent #2196f3 at 28% on its #1565c0 is 1.197 to 1: the words' white at 14% instead
#[test]
fn the_block_is_the_texts_tint_where_the_accent_is_not_seen() {
    let deep_blue = Rc::new(ok(theme_plain(&test_data("deep-blue.xml"))).variant(true));
    assert_eq!(Some(argb(0x24FFFFFF)), look(&deep_blue).first.fill);
    // behind the bar: its own colour where it has one; black words, read on a darker block
    let near_ = look(&theme(&["<style select=\"bar\" fill=\"#5cb5ab\"/>", BLACK]));
    assert_eq!(Some(argb(0x24000000)), near_.first.fill, "the accent on itself: the words' black at 14%");
    // the plain words' colour, not the first's own: a highlight colour is often near the bar's
    let white = look(&theme(&[
        "<style select=\"bar\" fill=\"#5cb5ab\"/>",
        BLACK,
        "<style select=\"candidate:first\" color=\"#ffffff\"/>",
    ]));
    assert_eq!(Some(argb(0x24000000)), white.first.fill);
    // a translucent bar taken over the keyboard's fill: #405cb5ab over #5cb5ab is the accent's own colour
    let over = look(&theme(&[
        "<style select=\"keyboard\" fill=\"#5cb5ab\"/>",
        "<style select=\"bar\" fill=\"#405cb5ab\"/>",
        BLACK,
    ]));
    assert_eq!(Some(argb(0x24000000)), over.first.fill);
    // a translucent keyboard taken over the background: #105cb5ab over #eceff1 is near it, the accent seen (taken as #5cb5ab: none)
    assert_eq!(Some(argb(0x475CB5AB)), look(&theme(&["<style select=\"keyboard\" fill=\"#105cb5ab\"/>"])).first.fill);
}

// KB-127: the first's words on the block keep 3:1, or no worse than on the bar where that was lower: a lighter tint, else none
#[test]
fn the_firsts_words_read_on_the_block() {
    let words = CandidateLook { color: argb(0xFF00796B), ..light().plain };
    // #263238 at 28% puts #00796b's 4.61 on #eceff1 under 3; at 22% (×0.8) 3.06
    let lighter = bar_look::blocked(
        &words,
        argb(0xFF263238),
        argb(0xFFECEFF1),
        argb(0xFF37474F),
        &radius(0.0),
        &inset(0.0, 0.0, 0.0, 0.0),
    );
    assert_eq!(Some(argb(0x39263238)), lighter.fill);
    // #ff6f00 is 2.6 on the bar: any tint darker under it is worse, none seen kept it
    assert_eq!(None, look(&theme(&["<style select=\"candidate:first\" color=\"#ff6f00\"/>"])).first.fill);
    // #37474f on #5cb5ab: the accent unseen, its own tint takes it under 3
    let none = look(&theme(&["<style select=\"bar\" fill=\"#5cb5ab\"/>"]));
    assert_eq!(None, none.first.fill);
    assert_eq!(None, none.first.radius, "no block, no shape of its own");
}

fn over(top: Argb, under: Argb) -> Argb {
    let a = top.alpha() as f64 / 255.0;
    let mix = |t: i32, u: i32| (t as f64 * a + u as f64 * (1.0 - a)).round() as i32;
    Argb::of(255, mix(top.red(), under.red()), mix(top.green(), under.green()), mix(top.blue(), under.blue()))
}

fn contrast(x: Argb, y: Argb) -> f64 {
    let lin = |v: i32| {
        let c = v as f64 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let lum = |c: Argb| 0.2126 * lin(c.red()) + 0.7152 * lin(c.green()) + 0.0722 * lin(c.blue());
    (lum(x).max(lum(y)) + 0.05) / (lum(x).min(lum(y)) + 0.05)
}

// KB-127: every built-in theme's block seen against what is behind its bar, and its words read on it
#[test]
fn the_built_in_themes_blocks_are_seen() {
    for file in
        ["monet.xml", "material.xml", "pixel.xml", "nord.xml", "deep-blue.xml", "monokai.xml", "amoled-black.xml"]
    {
        let read = ok(theme_plain(&test_data(file)));
        let (has_light, has_dark) = read.variants;
        for dark in [false, true].into_iter().filter(|d| if *d { has_dark } else { has_light }) {
            let t = Rc::new(read.variant(dark));
            let l = look(&t);
            let behind = color_of(&t, "background");
            let block = over(l.first.fill.expect("a block"), behind);
            let what = format!("{file} {}", if dark { "dark" } else { "light" });
            assert!(
                contrast(block, behind) >= 1.2,
                "{what}: {:?} on {behind:?}, {} to 1",
                l.first.fill,
                contrast(block, behind)
            );
            // 3:1, or no worse than on the bar where that was lower
            let floor = 3.0_f64.min(contrast(l.first.color, behind)) - 0.01;
            assert!(
                contrast(l.first.color, block) >= floor,
                "{what}: its words on it {} to 1",
                contrast(l.first.color, block)
            );
        }
    }
}

// KB-129: a theme's own fill on the first, or on every candidate, is its look: no block over it; transparent is none
#[test]
fn a_themes_own_first_fill_is_kept_and_transparent_is_none() {
    let own = theme(&["<style select=\"candidate:first\" fill=\"#00897b\"/>"]);
    assert_eq!(Some(argb(0xFF00897B)), look(&own).first.fill);
    assert_eq!(Some(argb(0xFF00897B)), look_of(&own, &[], false).first.fill, "the switch is the app's block's");
    let none = look(&theme(&["<style select=\"candidate:first\" fill=\"transparent\"/>"]));
    assert_eq!(None, none.first.fill);
    assert_eq!(None, none.first.radius);
    assert_eq!(
        Some(argb(0xFFFFFFFF)),
        look(&theme(&["<style select=\"candidate\" fill=\"#ffffff\"/>"])).first.fill,
        "every candidate filled: the theme's"
    );
    // a colour alone (a skin's highlighted words): the block under it
    assert_eq!(
        Some(argb(0x475CB5AB)),
        look(&theme(&["<style select=\"candidate:first\" color=\"#bf360c\"/>"])).first.fill
    );
}

const PILL: &str = "<style select=\"candidate\" radius=\"50%\" inset=\"6dp 2dp\"/>";

// KB-130
#[test]
fn the_block_takes_the_candidates_own_shape() {
    let l = look(&theme(&[PILL]));
    assert_eq!(Some(argb(0x475CB5AB)), l.first.fill);
    assert_eq!(None, l.first.radius, "the bar's pill");
    assert_eq!(None, l.first.inset);
}

fn metrics() -> Metrics {
    Metrics {
        width: 1000.0,
        height: 100.0,
        density: 2.0,
        text_size: 40.0,
        padding_dp: 9.0,
        min_width_dp: 32.0,
        divider_dp: 1.0,
        divider_inset_dp: 8.0,
    }
}

fn sample(words: &'static str) -> Sample {
    Sample { words, comment: "" }
}

fn sample_scene(l: &BarLook, samples: &[Sample]) -> Scene {
    bar_sample::scene(l, &metrics(), &FixedMeasurer, samples, None, None)
}

fn face_ops(s: &Scene, i: usize, states: &[KeyState]) -> Vec<Op> {
    let st: States = states.iter().copied().collect();
    s.keys[i].faces.get(&st).expect("a face").clone()
}

fn fills(ops: &[Op]) -> Vec<(Shape, Argb)> {
    ops.iter()
        .filter_map(|o| match o {
            Op::Fill { shape, color, .. } => Some((shape.clone(), *color)),
            _ => None,
        })
        .collect()
}

fn text_ops(ops: &[Op]) -> Vec<TextOp> {
    ops.iter()
        .filter_map(|o| match o {
            Op::Text(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

// KB-130
#[test]
fn the_sample_bar_draws_the_block() {
    let s = sample_scene(&light(), &[sample("有"), sample("油")]);
    let first = fills(&face_ops(&s, 0, &[]));
    assert_eq!(1, first.len());
    assert_eq!(argb(0x475CB5AB), first[0].1);
    assert_eq!(Rect::new(2.0, 10.0, 74.0, 90.0), first[0].0.bounds(), "inset 5dp 1dp at 2 px a dp");
    let Shape::Rect(_, radii) = &first[0].0 else { panic!() };
    assert_eq!([16.0; 4], *radii);
    assert!(fills(&face_ops(&s, 1, &[])).is_empty(), "the others none");
    let pill = sample_scene(&look(&theme(&[PILL])), &[sample("有")]);
    let f = fills(&face_ops(&pill, 0, &[]));
    assert_eq!(1, f.len());
    assert_eq!(Rect::new(4.0, 12.0, 72.0, 88.0), f[0].0.bounds());
}

#[test]
fn a_part_takes_the_words_colour_unless_its_own_is_set() {
    // as CSS inherits a colour: a theme colouring a candidate colours its number and comment too
    let l = look(&theme(&["<style select=\"candidate\" color=\"#ff111111\"/>"]));
    assert_eq!(vec![argb(0xFF111111); 3], vec![l.plain.color, l.plain.label_color, l.plain.comment_color]);
    // its own, kept; none set anywhere: theme 3.0's three colours (noneSetIsTheBarAsTheAppDrewIt)
    let own = look(&theme(&[
        "<style select=\"candidate\" color=\"#ff111111\"/>",
        "<style select=\"candidate comment\" color=\"#ff222222\"/>",
    ]));
    assert_eq!(argb(0xFF222222), own.plain.comment_color);
    assert_eq!(argb(0xFF222222), own.first.comment_color, "the first's comment too");
    // selected: a :selected candidate's colour its parts' too, else the active colour
    let chosen = look(&theme(&["<style select=\"candidate:selected\" color=\"#ff333333\"/>"]));
    assert_eq!(
        vec![argb(0xFF333333); 3],
        vec![chosen.selected.color, chosen.selected.label_color, chosen.selected.comment_color]
    );
}

#[test]
fn the_bars_base_is_a_colour_or_the_picture() {
    assert_eq!(None, look(&theme(&["<style select=\"bar\" fill=\"transparent\"/>"])).base);
    let pictured = material_light_source().replace(
        "</colors>",
        "</colors>\n<picture src=\"p.jpg\" brightness=\"70%\" blur=\"3dp\"><cut orientation=\"portrait\" file=\"p.png\"/></picture>",
    );
    let with_picture =
        |style: &str| Rc::new(ok(theme_plain(&pictured.replace("</theme>", &format!("{style}\n</theme>")))));
    let bar = argb(0xFFE4E7E9);
    assert_eq!(
        Some(Base::Picture { blur_dp: 3.0, brightness: 70.0, over: None, fallback: bar }),
        look(&with_picture("<style select=\"bar\" fill=\"picture\"/>")).base,
        "the theme's"
    );
    assert_eq!(
        Some(Base::Picture { blur_dp: 8.0, brightness: 50.0, over: Some(argb(0x40000000)), fallback: bar }),
        look(&with_picture("<style select=\"bar\" fill=\"picture(8dp, 50%, #40000000)\"/>")).base
    );
    // a gradient: not drawn, warned of
    let gradient = "<style select=\"bar\" fill=\"linear(90deg, @key 0%, @bar 100%)\"/>";
    assert_eq!(None, look(&theme(&[gradient])).base);
    let w = styled_warnings(&[gradient]);
    assert_eq!(1, w.len());
    assert!(w[0].contains("a gradient or an image is not drawn there"), "{w:?}");
    let w = styled_warnings(&["<style select=\"candidate\" fill=\"linear(90deg, @key 0%, @bar 100%)\"/>"]);
    assert_eq!(1, w.len());
    assert!(w[0].contains("on candidate is a colour"), "{w:?}");
}

#[test]
fn scenes_select_as_elsewhere() {
    let t = theme(&[
        "<style select=\"@dark candidate\" fill=\"#ff000000\"/>",
        "<style select=\"@landscape candidate\" gap=\"2dp\"/>",
    ]);
    assert_eq!(None, look(&t).plain.fill);
    assert_eq!(Some(argb(0xFF000000)), look_of(&t, &["dark"], true).plain.fill);
    assert_eq!(2.0, look_of(&t, &["landscape"], true).gap_dp);
}

#[test]
fn what_the_bar_does_not_read_is_warned_of() {
    assert!(
        styled_warnings(&[
            "<style select=\"bar\" fill=\"#ff000000\"/>",
            "<style select=\"candidate\" fill=\"#ffffffff\" radius=\"4dp\" inset=\"2dp\" padding=\"0 8dp\" gap=\"2dp\" label-style=\"none\" color=\"#ff000000\" font=\"system\" weight=\"700\"/>",
            "<style select=\"candidate:first, candidate:selected\" fill=\"#ffffffff\" color=\"#ff000000\" font=\"system\" weight=\"700\"/>",
            "<style select=\"candidate label, candidate:first comment, candidate:selected label\" color=\"#ff000000\"/>",
            "<style select=\"candidate:pressed, candidate:first:pressed\" overlay=\"#40000000\"/>",
            "<style select=\"candidates-divider, candidates-panel\" fill=\"#ff000000\"/>",
        ])
        .is_empty()
    );
    let one = |style: &str, want: &[&str]| assert_eq!(want.to_vec(), styled_warnings(&[style]), "{style}");
    one(
        "<style select=\"candidate:selected:pressed\" overlay=\"#40000000\"/>",
        &["overlay= on candidate:pressed:selected does nothing: it reads nothing in that state"],
    );
    one(
        "<style select=\"candidate\" size=\"18sp\"/>",
        &["size= on candidate does nothing: it reads fill radius inset padding gap color font weight label-style"],
    );
    one(
        "<style select=\"candidates-divider\" radius=\"2dp\"/>",
        &["radius= on candidates-divider does nothing: it reads fill"],
    );
    one(
        "<style select=\"candidate:first\" gap=\"2dp\"/>",
        &["gap= on candidate:first does nothing: it reads fill color font weight"],
    );
    one(
        "<style select=\"candidate comment\" fill=\"#ff000000\"/>",
        &["fill= on candidate comment does nothing: it reads color"],
    );
    one(
        "<style select=\"candidate:pressed label\" color=\"#ff000000\"/>",
        &["color= on candidate:pressed label does nothing: it reads nothing of that part in that state"],
    );
    one(
        "<style select=\"candidate:pressed\" fill=\"#ff000000\"/>",
        &["fill= on candidate:pressed does nothing: it reads overlay"],
    );
    one(
        "<style select=\"bar:pressed\" fill=\"#ff000000\"/>",
        &["fill= on bar:pressed does nothing: it reads nothing in that state"],
    );
    one(
        "<style select=\"key\" gap=\"2dp\" label-style=\"dot\"/>",
        &[
            "gap= on key does nothing: only a candidate has it",
            "label-style= on key does nothing: only a candidate has it",
        ],
    );
    // of the wrong form: refused as ever
    assert!(!problems(&with_style(&["<style select=\"candidate\" label-style=\"roman\"/>"])).is_empty());
    assert!(!problems(&with_style(&["<style select=\"candidate\" gap=\"25dp\"/>"])).is_empty());
    // :first is a candidate's alone
    assert!(!problems(&with_style(&["<style select=\"key:first\" fill=\"#ff000000\"/>"])).is_empty());
}

#[test]
fn gap_and_label_style_are_written_and_read_back() {
    let t = theme(&["<style select=\"candidate\" gap=\"4.5dp\" label-style=\"number\"/>"]);
    let text = writer::write(&t).expect("written");
    assert!(text.contains("gap=\"4.5dp\" label-style=\"number\""), "{text}");
    let back = ok(theme_plain(&text));
    let values = &back.styles.last().unwrap().values;
    let get = |k: &str| values.iter().find(|v| v.0 == k).map(|v| v.1.clone());
    assert_eq!(Some(Value::Number(4.5)), get("gap"));
    assert_eq!(Some(Value::Word("number".into())), get("label-style"));
}

// the sample bar: laid out as the app's, each candidate its text and padding, the room after it a line
#[test]
fn the_sample_bar_is_laid_out_as_the_apps_views() {
    let s = sample_scene(&light(), &[sample("有"), Sample { words: "油墨", comment: "yo" }]);
    // 有: 40 wide, 18 each side (9dp); 油墨 yo: 80 + 3 × 24 (narrow) = 152, then 36
    assert_eq!(vec![76.0, 188.0], s.keys.iter().map(|k| k.bounds.width()).collect::<Vec<_>>());
    // after each, the line: 2px (1dp) in the middle of the room it takes, 16px (8dp) short of each end
    assert_eq!(vec![0.0, 78.0], s.keys.iter().map(|k| k.bounds.left).collect::<Vec<_>>());
    let lines = fills(&s.base);
    assert_eq!(vec![76.0, 266.0], lines.iter().map(|l| l.0.bounds().left).collect::<Vec<_>>());
    assert_eq!(16.0, lines[0].0.bounds().top);
    assert_eq!(84.0, lines[0].0.bounds().bottom);
    assert!(lines.iter().all(|l| l.1 == argb(PRESS)));
    // the words its colour, the comment its own, as runs of the text
    let texts = text_ops(&face_ops(&s, 1, &[]));
    assert_eq!(
        vec![("油墨", None), (" yo", Some("comment"))],
        texts.iter().map(|t| (t.text.as_str(), t.part.as_deref())).collect::<Vec<_>>()
    );
    assert_eq!(vec![argb(TEXT), argb(COMMENT)], texts.iter().map(|t| t.color).collect::<Vec<_>>());
    // the touch floor: a narrow word 32dp wide
    let narrow = sample_scene(&look(&theme(&["<style select=\"candidate\" padding=\"0\"/>"])), &[sample("i")]);
    assert_eq!(1, narrow.keys.len());
    assert_eq!(64.0, narrow.keys[0].bounds.width());
    // pressed: its colour over its face
    assert_eq!(
        Some(&Op::Fill { shape: s.keys[0].shape.clone(), color: argb(PRESS), less: None }),
        face_ops(&s, 0, &[KeyState::Pressed]).last()
    );
}

#[test]
fn the_sample_bar_takes_the_themes_spacing_and_labels() {
    let l = look(&theme(&[
        "<style select=\"candidate\" padding=\"0 5dp\" gap=\"3dp\" label-style=\"number\" fill=\"#ffffffff\" radius=\"50%\" inset=\"10dp 0\"/>",
    ]));
    let s = sample_scene(&l, &[sample("有"), sample("又")]);
    // "1 有": 24 + 24 + 40 = 88, 10 each side; the room after it 6 + 2
    assert_eq!(vec![108.0, 108.0], s.keys.iter().map(|k| k.bounds.width()).collect::<Vec<_>>());
    assert_eq!(116.0, s.keys[1].bounds.left);
    let texts = text_ops(&face_ops(&s, 1, &[]));
    assert_eq!(vec!["2 ", "又"], texts.iter().map(|t| t.text.as_str()).collect::<Vec<_>>());
    assert_eq!(vec![Some("label"), None], texts.iter().map(|t| t.part.as_deref()).collect::<Vec<_>>());
    // a pill inset 20px top and bottom: 60 high, its corners 30
    let Shape::Rect(b, radii) = &s.keys[0].shape else { panic!() };
    assert_eq!(Rect::new(0.0, 20.0, 108.0, 80.0), *b);
    assert_eq!([30.0; 4], *radii);
    assert_eq!(
        Some(&Op::Fill { shape: s.keys[0].shape.clone(), color: argb(0xFFFFFFFF), less: None }),
        face_ops(&s, 0, &[]).first()
    );
    assert_eq!("•", bar_sample::label(Some(LabelStyle::Dot), 3));
    assert_eq!("", bar_sample::label(None, 3));
}

// T6b: the bar's height, the code being typed, the toolbar's buttons
#[test]
fn none_set_is_the_code_and_toolbar_as_before() {
    let l = light();
    assert_eq!(100.0, l.height_percent);
    assert_eq!(
        PreeditLook { color: argb(TEXT), cursor: argb(TEXT), underline: None },
        l.preedit,
        "the keys' text colour, the underline fcitx's own"
    );
    assert_eq!(
        ToolbarLook {
            fill: None,
            radius: None,
            icon: argb(0xFF7A858A),
            pressed: argb(PRESS),
            on_fill: None,
            on_icon: argb(0xFF5CB5AB),
            sizes: ToolIconSizes { all: 100.0, own: vec![] }
        },
        l.toolbar,
        "toolbarIcon, lit in accentKey"
    );
}

#[test]
fn the_code_and_toolbar_are_the_themes() {
    let l = look(&theme(&[
        "<style select=\"bar\" height=\"120%\"/>",
        "<style select=\"@landscape bar\" height=\"90%\"/>",
        "<style select=\"preedit\" color=\"#ff112233\" underline=\"2dp @accentKey\"/>",
        "<style select=\"toolbar\" fill=\"#ffeeeeee\" radius=\"8dp\" icon-color=\"#ff445566\"/>",
        "<style select=\"toolbar:pressed\" overlay=\"#33000000\"/>",
        "<style select=\"toolbar:selected\" fill=\"@accentKey\" icon-color=\"#ffffffff\"/>",
    ]));
    assert_eq!(120.0, l.height_percent);
    assert_eq!(
        PreeditLook {
            color: argb(0xFF112233),
            cursor: argb(0xFF112233),
            underline: Some(Underline { width_dp: 2.0, color: Some(argb(0xFF5CB5AB)) })
        },
        l.preedit,
        "the cursor the text's"
    );
    assert_eq!(
        ToolbarLook {
            fill: Some(argb(0xFFEEEEEE)),
            radius: Some(radius(8.0)),
            icon: argb(0xFF445566),
            pressed: argb(0x33000000),
            on_fill: Some(argb(0xFF5CB5AB)),
            on_icon: argb(0xFFFFFFFF),
            sizes: ToolIconSizes { all: 100.0, own: vec![] }
        },
        l.toolbar
    );
    let turned = look_of(
        &theme(&["<style select=\"bar\" height=\"120%\"/>", "<style select=\"@landscape bar\" height=\"90%\"/>"]),
        &["landscape"],
        true,
    );
    assert_eq!(90.0, turned.height_percent);
    // a cursor of its own; no underline at all
    let p = look(&theme(&["<style select=\"preedit\" cursor-color=\"#ffff0000\" underline=\"none\"/>"])).preedit;
    assert_eq!(
        PreeditLook {
            color: argb(TEXT),
            cursor: argb(0xFFFF0000),
            underline: Some(Underline { width_dp: 0.0, color: None })
        },
        p
    );
    // 0 wide is none too, not a hairline
    assert_eq!(
        Some(Underline { width_dp: 0.0, color: None }),
        look(&theme(&["<style select=\"preedit\" underline=\"0 @keyText\"/>"])).preedit.underline
    );
    // on, a fill unset: the button's own
    assert_eq!(
        Some(argb(0xFFEEEEEE)),
        look(&theme(&["<style select=\"toolbar\" fill=\"#ffeeeeee\"/>"])).toolbar.on_fill
    );
}

#[test]
fn what_the_code_and_toolbar_do_not_read_is_warned_of() {
    let single = |style: &str, part: &str| {
        let w = styled_warnings(&[style]);
        assert_eq!(1, w.len(), "{w:?}");
        assert!(w[0].contains(part), "{w:?}");
    };
    single("<style select=\"preedit\" fill=\"#ff000000\"/>", "fill= on preedit does nothing");
    single("<style select=\"toolbar:selected\" radius=\"4dp\"/>", "radius= on toolbar:selected does nothing");
    single("<style select=\"key\" underline=\"none\"/>", "only the code being typed");
    single("<style select=\"toolbar\" cursor-color=\"@keyText\"/>", "cursor-color= on toolbar does nothing");
    assert!(
        !problems(&with_style(&["<style select=\"preedit\" underline=\"9dp @keyText\"/>"])).is_empty(),
        "at most 3dp, a border's"
    );
    // the bar is not placed per window form: such a scene never matches
    for s in ["@floating bar", "@split toolbar", "@one-handed preedit", "@one-handed candidate"] {
        let w = styled_warnings(&[&format!("<style select=\"{s}\" fill=\"#ff000000\"/>")]);
        assert!(w.iter().any(|x| x.contains(&format!("{s} never matches"))), "{s}: {w:?}");
    }
    assert!(styled_warnings(&["<style select=\"@landscape bar\" fill=\"#ff000000\"/>"]).is_empty());
}

#[test]
fn the_bars_height_and_the_codes_underline_are_written_and_read_back() {
    let t = theme(&[
        "<style select=\"bar\" height=\"115%\"/>",
        "<style select=\"preedit\" underline=\"1.5dp @keyText\" cursor-color=\"@accentKey\"/>",
    ]);
    let text = writer::write(&t).expect("written");
    assert_eq!(look(&t), look(&Rc::new(ok(theme_plain(&text)))), "{text}");
}

#[test]
fn each_buttons_icon_has_its_own_size_over_the_bars() {
    let sizes = |styles: &[&str], scenes: &[&str]| look_of(&theme(styles), scenes, false).toolbar.sizes;
    let s = sizes(
        &[
            "<style select=\"toolbar\" height=\"120%\"/>",
            "<style select=\"toolbar/emoji, toolbar/toolbar-expand\" height=\"140%\"/>",
            "<style select=\"toolbar/key-sound-off\" height=\"80%\"/>",
            "<style select=\"toolbar/lock\" height=\"90%\"/>",
            "<style select=\"toolbar/lock-open\" height=\"100%\"/>",
            "<style select=\"@landscape toolbar/emoji\" height=\"85%\"/>",
        ],
        &[],
    );
    let of = |n: &str| s.percent(Some(n));
    assert_eq!([120.0, 120.0, 140.0], [s.percent(None), of("voice"), of("emoji")]);
    assert_eq!([140.0, 140.0], [of("toolbar-expand"), of("toolbar-collapse")], "one written is both states'");
    assert_eq!([80.0, 80.0], [of("key-sound"), of("key-sound-off")]);
    assert_eq!([90.0, 100.0], [of("lock"), of("lock-open")], "written apart");
    let turned = sizes(&["<style select=\"@landscape toolbar/emoji\" height=\"85%\"/>"], &["landscape"]);
    assert_eq!([85.0, 100.0], [turned.percent(Some("emoji")), turned.percent(None)]);
}

#[test]
fn an_icon_is_never_larger_than_its_slot_and_row_hold() {
    let side = bar_look::icon_side;
    assert_eq!([16, 20, 28], [80.0, 100.0, 140.0].map(|p| side(20.0, p, 40, 40, 1.0)));
    assert_eq!([55, 77], [100.0, 140.0].map(|p| side(20.0, p, 110, 110, 2.75)));
    assert_eq!(24, side(20.0, 140.0, 30, 40, 1.0), "a narrow slot, 6 dp round it");
    assert_eq!(22, side(20.0, 140.0, 40, 28, 1.0), "a low bar");
    assert_eq!(20, side(20.0, 100.0, 40, 28, 1.0), "the lowest bar holds the app's own");
    assert_eq!(1, side(20.0, 140.0, 3, 40, 1.0));
}

fn sizes(styles: &[&str], scenes: &[&str]) -> Vec<(String, f64)> {
    look_of(&theme(styles), scenes, true).toolbar.sizes.own
}

#[test]
fn a_buttons_two_states_are_one_size_in_whatever_scene_wins() {
    let both = |p: f64| vec![("key-sound".to_string(), p), ("key-sound-off".to_string(), p)];
    let t = [
        "<style select=\"toolbar/key-sound-off\" height=\"140%\"/>",
        "<style select=\"@landscape toolbar/key-sound\" height=\"80%\"/>",
    ];
    assert_eq!(both(140.0), sizes(&t, &[]));
    assert_eq!(both(80.0), sizes(&t, &["landscape"]), "turned on or off it does not jump");
    // two scenes as strong: the later is both's
    let t = [
        "<style select=\"@compact toolbar/key-sound\" height=\"120%\"/>",
        "<style select=\"@landscape toolbar/key-sound-off\" height=\"90%\"/>",
    ];
    assert_eq!(both(90.0), sizes(&t, &["compact", "landscape"]));
    // each written in the scene that wins: each its own
    let t =
        ["<style select=\"toolbar/lock\" height=\"120%\"/>", "<style select=\"toolbar/lock-open\" height=\"90%\"/>"];
    assert_eq!(vec![("lock".to_string(), 120.0), ("lock-open".to_string(), 90.0)], sizes(&t, &[]));
}

#[test]
fn a_size_that_no_bar_button_takes_is_warned_of() {
    let said = |s: &str| styled_warnings(&[&format!("<style select=\"{s}\" height=\"120%\"/>")]);
    for key in ["shift", "enter", "candidates-prev"] {
        let w = said(&format!("toolbar/{key}"));
        assert!(w.iter().any(|x| x.contains(&format!("toolbar/{key} is no button"))), "{w:?}");
    }
    assert!(sizes(&["<style select=\"toolbar/shift\" height=\"120%\"/>"], &[]).is_empty());
    for s in
        ["@im=pinyin toolbar", "@im=pinyin toolbar/emoji", "@field=password toolbar/emoji", "@keyboard=nine toolbar"]
    {
        let w = said(s);
        assert!(w.iter().any(|x| x.contains(&format!("{s} never matches"))), "{w:?}");
    }
    assert!(said("@compact toolbar/lock-open").is_empty());
}

#[test]
fn the_kotlin_reader_knows_the_same_buttons() {
    let file = "../../keyboard-scene/src/commonMain/kotlin/org/fcitx/fcitx5/android/scene/Icons.kt";
    let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).expect("Icons.kt");
    let list = text.split("val BAR: Set<String> = setOf(").nth(1).and_then(|s| s.split(')').next()).expect("BAR");
    assert_eq!(youmo_scene::icons::BAR.to_vec(), list.split('"').skip(1).step_by(2).collect::<Vec<_>>());
}

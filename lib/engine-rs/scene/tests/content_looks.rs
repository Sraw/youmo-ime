//! Kotlin ContentLooksTest: the text on a key, each of a theme's looks on material-light.
mod common;
use common::*;
use std::rc::Rc;
use youmo_scene::engine::content::{self, BADGE_GAP_DP, RETURN_TEXT_DP, ROOM_H_DP, SYMBOL_SIDE_DP};
use youmo_scene::engine::drawn::Part;
use youmo_scene::engine::env::{Env, Input, Texts};
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::engine::measure::{FixedMeasurer, TextMeasurer};
use youmo_scene::engine::scripts;
use youmo_scene::kt::oplus;
use youmo_scene::layout::reader::NAMESPACE;
use youmo_scene::scene::{Scene, TextOp, TextShadow, TextStroke};
use youmo_scene::scene_text;
use youmo_scene::shape::Shape;
use youmo_scene::theme::Theme;
use youmo_scene::theme::cascade::{Cascade, TextLook};
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::selector::Target;

const D: f64 = DENSITY;
const FONTS: &str = "\n<font name=\"kai\" src=\"kai.ttf\"/>\n<font name=\"mono\" src=\"mono.ttf\"/>";

fn styled_f(styles: &[&str], fonts: &str) -> Rc<Theme> {
    let t = material_light_source()
        .replace("</colors>", &format!("</colors>{fonts}"))
        .replace("</theme>", &format!("{}\n</theme>", styles.join("\n")));
    Rc::new(ok(theme_plain(&t)))
}

fn styled(styles: &[&str]) -> Rc<Theme> {
    styled_f(styles, "")
}

fn on(env: &Env, t: &Rc<Theme>) -> Scene {
    scene(env, t)
}

fn plain(env: &Env) -> Scene {
    scene(env, &material_light())
}

fn text_of(s: &Scene, id: &str, t: &str) -> TextOp {
    texts(s, id).into_iter().find(|x| x.text == t).unwrap_or_else(|| panic!("no {t} on {id}"))
}

fn single(s: &Scene, id: &str) -> TextOp {
    let t = texts(s, id);
    assert_eq!(1, t.len(), "{id}: {t:?}");
    t.into_iter().next().unwrap()
}

fn icon_names(s: &Scene, id: &str) -> Vec<String> {
    icon_boxes(s, id).into_iter().map(|x| x.0).collect()
}

fn voice() -> Env {
    Env { input: Input { hold_voice: true, ..Input::default() }, ..portrait() }
}

fn named(name: &str) -> Env {
    let p = portrait();
    Env { texts: Texts { ime_name: name.into(), ..p.texts.clone() }, ..p }
}

#[test]
fn align_puts_the_glyph_at_the_faces_top() {
    let env = portrait();
    let left = on(&env, &styled(&["<style select=\"key\" align=\"top-left\"/>"]));
    let q = text_of(&left, "q", "q");
    // its box in the corner, 4 dp in as the symbol's, down clear of the corner's 4 dp arc
    let arc = 4.0 * D * (1.0 - 0.5f64.sqrt());
    near(face(&left, "q").left + SYMBOL_SIDE_DP * D, q.x + 0.05 * q.size, "the ink's left");
    near(face(&left, "q").top + arc, q.baseline - 1.05 * q.size, "the extent's top");
    let shift = icon_boxes(&left, "shift");
    assert_eq!(1, shift.len());
    near(face(&left, "shift").left + SYMBOL_SIDE_DP * D, shift[0].1.left, "");
    near(face(&left, "shift").top + arc, shift[0].1.top, "");
    // a round face (radius 50%): the glyph's corner on its arc, not out in the box's corner
    let round = on(&env, &styled(&["<style select=\"key\" align=\"top-left\" radius=\"50%\"/>"]));
    let f = face(&round, "q");
    let r = match &round.keys.iter().find(|k| k.id == "q").unwrap().shape {
        Shape::Rect(_, r) => r[0],
        x => panic!("{x:?}"),
    };
    let rq = text_of(&round, "q", "q");
    near(f.left + r * (1.0 - 0.5f64.sqrt()), rq.x + 0.05 * rq.size, "round: the ink's left");
    near(f.top + r * (1.0 - 0.5f64.sqrt()), rq.baseline - 1.05 * rq.size, "round: the extent's top");
    // centred across at the top: the glyph stays put, the class smaller about its top, its marks clear of it
    let centre = on(&env, &styled(&["<style select=\"key\" align=\"top-center\"/>"]));
    for id in ["q", "y", "a"] {
        let t = text_of(&centre, id, id);
        near(face(&centre, id).center_x(), t.x + t.size * 0.3, &format!("{id} centred"));
        near(face(&centre, id).top, t.baseline - 1.05 * t.size, &format!("{id} at the top"));
    }
    let mut sizes: Vec<f64> = centre
        .keys
        .iter()
        .filter(|k| k.kind == "letter" && k.label.as_deref() == Some(k.id.as_str()))
        .map(|k| text_of(&centre, &k.id, &k.id).size)
        .collect();
    sizes.dedup();
    assert_eq!(1, sizes.len(), "every letter one size");
    // centre: as ever
    assert_eq!(
        scene_text::of(&plain(&env)),
        scene_text::of(&on(&env, &styled(&["<style select=\"key\" align=\"center\"/>"])))
    );
}

#[test]
fn letter_spacing_sets_characters_apart() {
    // the measurer's default, as Paint.letterSpacing: half the space before each character, half after
    let p = FixedMeasurer.measure("ab", "system", 400, 10.0);
    let spaced = FixedMeasurer.measure_spaced("ab", "system", 400, 10.0, 0.1);
    near(p.advance + 2.0, spaced.advance, "");
    near(p.ink.left + 0.5, spaced.ink.left, "");
    near(p.ink.right + 1.5, spaced.ink.right, "");
    assert_eq!(p, FixedMeasurer.measure_spaced("ab", "system", 400, 10.0, 0.0));
    let env = portrait();
    let s = on(&env, &styled(&["<style select=\"key\" letter-spacing=\"0.2em\"/>"]));
    let name = single(&s, "space");
    let was = single(&plain(&env), "space");
    near(0.2, name.letter_spacing, "");
    // two characters 0.2 em more each, centred by the advance (whole px): about 0.2 em further left
    assert!((was.x - 0.2 * was.size - name.x).abs() <= 1.0, "{} {}", was.x, name.x);
    assert_eq!(0.2, text_of(&s, "q", "1").letter_spacing, "the symbol's too");
}

#[test]
fn stroke_and_shadow_are_drawn_not_measured() {
    let env = portrait();
    let t = styled(&[
        "<style select=\"key\" stroke=\"1dp #000000\" text-shadow=\"0 1dp 2dp #80000000\"/>",
        "<style select=\"key mark\" stroke=\"0 #000000\" text-shadow=\"none\"/>",
    ]);
    let s = on(&env, &t);
    let q = text_of(&s, "q", "q");
    assert_eq!(Some(TextStroke { width: D, color: Argb(0xFF000000_u32 as i32) }), q.stroke);
    assert_eq!(Some(TextShadow { dx: 0.0, dy: D, blur: 2.0 * D, color: Argb(0x80000000_u32 as i32) }), q.shadow);
    // not measured: where it was, as large
    let was = text_of(&plain(&env), "q", "q");
    assert_eq!(was, TextOp { stroke: None, shadow: None, ..q });
    let one = text_of(&s, "q", "1");
    assert_eq!(None, one.stroke, "the mark's own: none");
    assert_eq!(None, one.shadow);
    // a text of no colour with an outline: the outline drawn
    let outline = on(&env, &styled(&["<style select=\"key label\" color=\"#00000000\" stroke=\"1dp #000000\"/>"]));
    assert!(texts(&outline, "q").iter().any(|t| t.text == "q" && t.color.transparent() && t.stroke.is_some()));
    let none = on(&env, &styled(&["<style select=\"key label\" color=\"#00000000\"/>"]));
    assert!(!texts(&none, "q").iter().any(|t| t.text == "q"));
}

fn runs(text: &str, font: &str, han: Option<&str>, latin: Option<&str>) -> Vec<(String, String)> {
    scripts::runs(text, font, han, latin)
}

fn pairs(p: &[(&str, &str)]) -> Vec<(String, String)> {
    p.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

#[test]
fn each_script_in_its_font() {
    // a space with the run before it, a leading one with the run after it; a no-break one alike
    assert_eq!(
        pairs(&[("拼音 ", "kai"), ("Pinyin", "mono")]),
        runs("拼音 Pinyin", "system", Some("kai"), Some("mono"))
    );
    assert_eq!(
        pairs(&[(" 拼音 ", "kai"), ("Pinyin ", "mono")]),
        runs(" 拼音 Pinyin ", "system", Some("kai"), Some("mono"))
    );
    assert_eq!(pairs(&[("  ", "system")]), runs("  ", "system", Some("kai"), Some("mono")));
    assert_eq!(pairs(&[("拼音 Pinyin", "system")]), runs("拼音 Pinyin", "system", None, None));
    assert_eq!(
        pairs(&[("，。Ａ", "kai"), ("é1", "system"), ("😀", "emoji")]),
        runs("，。Ａé1😀", "emoji", Some("kai"), Some("system"))
    );
    assert_eq!(pairs(&[("𠀀", "kai")]), runs("𠀀", "system", Some("kai"), None), "an ideograph past the BMP");
    let t = styled_f(&["<style select=\"key\" font-han=\"kai\" font-latin=\"mono\"/>"], FONTS);
    let s = on(&named("拼音 Pinyin"), &t);
    let r = texts(&s, "space");
    assert_eq!(vec!["kai", "mono"], r.iter().map(|x| x.font.as_str()).collect::<Vec<_>>());
    // each run from where the one before it ends, the whole centred as one text
    for i in 1..r.len() {
        let b = &r[i - 1];
        near(b.x + FixedMeasurer.measure(&b.text, &b.font, b.weight, b.size).advance, r[i].x, "");
    }
    let whole = FixedMeasurer.measure("拼音 Pinyin", "system", 400, r[0].size).advance;
    near(face(&s, "space").center_x(), r[0].x + whole.ceil() / 2.0, "");
    assert_eq!("mono", text_of(&s, "q", "q").font);
    assert_eq!("mono", text_of(&s, "q", "1").font, "the symbol's too");
}

#[test]
fn the_space_shows_what_the_theme_gives_it() {
    let v = voice();
    let space = |c: &str| on(&v, &styled(&[&format!("<style select=\"*/space\" space-content=\"{c}\"/>")]));
    let text = single(&space("text(空格)"), "space");
    assert_eq!("空格", text.text);
    near(single(&plain(&v), "space").size, text.size, "the space's size");
    assert_eq!(scene_text::of(&plain(&v)), scene_text::of(&space("ime-name")));
    let none = space("none");
    assert!(texts(&none, "space").is_empty());
    assert_eq!(vec!["voice", "cursor-move"], icon_names(&none, "space"), "the badge and the swipe kept");
    let icon = space("icon(space)");
    let i = icon_boxes(&icon, "space");
    let (badge, glyph) = (&i[0], &i[1]);
    assert_eq!(("voice", "space"), (badge.0.as_str(), glyph.0.as_str()));
    near(badge.1.right + BADGE_GAP_DP * D, glyph.1.left, "beside the badge");
    near(face(&icon, "space").center_x(), (badge.1.left + glyph.1.right) / 2.0, "the two centred");
    // the label's part as the key's: set on the label, the same
    let on_label = on(&v, &styled(&["<style select=\"*/space label\" space-content=\"none\"/>"]));
    assert_eq!(scene_text::of(&none), scene_text::of(&on_label));
}

fn with_return(icon: &str) -> Env {
    let p = portrait();
    Env { texts: Texts { return_icon: icon.into(), ..p.texts.clone() }, ..p }
}

#[test]
fn return_shows_the_themes_for_its_action() {
    let t = styled(&["<style select=\"*/enter\" return-icon-send=\"text(发送)\" return-icon-newline=\"icon(done)\"/>"]);
    let enter = |icon: &str| on(&with_return(icon), &t);
    let send = enter("send");
    assert!(icon_boxes(&send, "enter").is_empty());
    let text = single(&send, "enter");
    assert_eq!("发送", text.text);
    near(RETURN_TEXT_DP * D, text.size, "");
    assert_eq!(vec!["done"], icon_names(&enter("enter"), "enter"), "enter's newline");
    assert_eq!(vec!["go"], icon_names(&enter("go"), "enter"), "none given for go: its own");
    assert_eq!(vec!["previous"], icon_names(&enter("previous"), "enter"), "no action of a theme's");
}

#[test]
fn align_takes_the_badge_and_an_icon_but_not_a_label_over_an_icon() {
    // the space's badge and name: the two at the corner, the badge first
    let left = on(&voice(), &styled(&["<style select=\"key\" align=\"top-left\"/>"]));
    let badge = icon_boxes(&left, "space").into_iter().find(|x| x.0 == "voice").unwrap().1;
    let f = face(&left, "space");
    near(f.left + SYMBOL_SIDE_DP * D, badge.left, "the badge at the corner");
    let name = single(&left, "space");
    assert!(name.x > badge.right, "its name after it");
    assert!(badge.top >= f.top - 0.01 && name.baseline - 1.05 * name.size >= f.top - 0.01);
    // an icon alone centred at the top
    let env = portrait();
    let top = on(&env, &styled(&["<style select=\"key\" align=\"top-center\"/>"]));
    let shift = icon_boxes(&top, "shift");
    assert_eq!(1, shift.len());
    near(face(&top, "shift").center_x(), shift[0].1.center_x(), "");
    near(face(&top, "shift").top, shift[0].1.top, "");
    // a label over its icon: where it was
    let l = layout(&format!(
        "<keyboard xmlns=\"{NAMESPACE}\" id=\"t\" name=\"t\" family=\"symbols\" columns=\"10\"><row><key id=\"a\" label=\"emoji\" icon=\"emoji\" width=\"10\"/></row></keyboard>"
    ));
    assert_eq!(
        scene_text::of(&scene_of(&env, &l, &material_light())),
        scene_text::of(&scene_of(&env, &l, &styled(&["<style select=\"key\" align=\"top-left\"/>"])))
    );
}

#[test]
fn an_aligned_text_too_wide_stays_at_its_corner() {
    let long = format!("text({})", "空".repeat(30));
    let s = on(
        &portrait(),
        &styled(&[&format!("<style select=\"*/space\" align=\"top-left\" space-content=\"{long}\"/>")]),
    );
    let t = single(&s, "space");
    let ink_left = t.x + 0.05 * t.size * t.scale_x;
    let room = face(&s, "space").left + ROOM_H_DP * D;
    assert!(
        ink_left >= room - 0.5 && ink_left <= face(&s, "space").left + SYMBOL_SIDE_DP * D + 0.01,
        "{ink_left} from {room}"
    );
}

#[test]
fn a_long_text_of_the_themes_is_smaller_alone() {
    let send = with_return("send");
    let p = plain(&send);
    let long = on(&send, &styled(&["<style select=\"*/enter\" return-icon-send=\"text(发送这条消息)\"/>"]));
    let text = single(&long, "enter");
    assert!(text.size < RETURN_TEXT_DP * D, "smaller: {}", text.size);
    for id in ["symbols", "comma", "period"] {
        assert_eq!(texts(&p, id), texts(&long, id), "{id} as ever");
    }
    let env = portrait();
    let space =
        on(&env, &styled(&[&format!("<style select=\"*/space\" space-content=\"text({})\"/>", "空".repeat(20))]));
    for id in ["symbols", "comma", "period"] {
        assert_eq!(texts(&plain(&env), id), texts(&space, id), "{id} as ever");
    }
}

#[test]
fn runs_outlined_are_drawn_outlines_first() {
    let t = styled_f(
        &[
            "<style select=\"key\" font-han=\"kai\" font-latin=\"mono\" stroke=\"2dp #ff0000\" text-shadow=\"0 1dp 0 #0000ff\"/>",
        ],
        FONTS,
    );
    let r = texts(&on(&named("拼音 Pinyin"), &t), "space");
    assert_eq!(vec!["拼音 ", "Pinyin", "拼音 ", "Pinyin"], r.iter().map(|x| x.text.as_str()).collect::<Vec<_>>());
    assert!(
        r[..2].iter().all(|x| x.color.transparent() && x.stroke.is_some() && x.shadow.is_some()),
        "outlines and shadows first"
    );
    assert!(
        r[2..].iter().all(|x| !x.color.transparent() && x.stroke.is_none() && x.shadow.is_none()),
        "then the fills"
    );
    assert!(r.iter().all(|x| x.part.as_deref() == Some("label")));
    // one run: one op, as ever
    assert_eq!(1, texts(&on(&portrait(), &t), "q").iter().filter(|x| x.text == "q").count());
    // a transparent text with a shadow: the shadow drawn
    let shadowed = on(
        &portrait(),
        &styled(&["<style select=\"key label\" color=\"#00000000\" text-shadow=\"0 1dp 0 #0000ff\"/>"]),
    );
    assert!(
        texts(&shadowed, "q")
            .iter()
            .any(|x| x.text == "q" && x.color.transparent() && x.shadow.is_some() && x.stroke.is_none())
    );
}

#[test]
fn runs_are_spaced_and_squeezed_as_one() {
    let theme =
        styled_f(&["<style select=\"key\" font-han=\"kai\" font-latin=\"mono\" letter-spacing=\"0.2em\"/>"], FONTS);
    let target = Target {
        widget: "key".into(),
        board: Some("qwerty".into()),
        key: Some("space".into()),
        role: Some("space".into()),
        part: Some("label".into()),
        ..Default::default()
    };
    let v = Cascade::new(theme.clone(), &Default::default()).of(&target);
    let look = TextLook::new(&v, &theme);
    let m = content::measure(&FixedMeasurer, "拼音 Pinyin", &look, 400, 20.0);
    let first = FixedMeasurer.measure_spaced("拼音 ", "kai", 400, 20.0, 0.2);
    near(
        first.advance + FixedMeasurer.measure_spaced("Pinyin", "mono", 400, 20.0, 0.2).advance,
        m.m.advance,
        "the advance, spaced",
    );
    let drawn = m.squeezed(m.bx.width() / 2.0).from(10.0, 50.0, Part::Label);
    assert_eq!(10.0, drawn.texts[0].x);
    near(10.0 + first.advance * 0.5, drawn.texts[1].x, "the second run where the first ends, squeezed");
    assert!(drawn.texts.iter().all(|t| t.scale_x == 0.5 && t.spacing == 0.2));
}

#[test]
fn a_hidden_hint_or_mark_is_left_out() {
    let env = portrait();
    let p = plain(&env);
    assert_eq!(vec!["cursor-move"], icon_names(&p, "space"));
    let hint = on(&env, &styled(&["<style select=\"key hint\" hidden=\"true\"/>"]));
    assert!(icon_boxes(&hint, "space").is_empty());
    assert_eq!(vec!["backspace"], icon_names(&hint, "backspace"), "its sweep and restore left out");
    assert_eq!(icon_boxes(&p, "y"), icon_boxes(&hint, "y"), "a letter's shortcut is no hint");
    // the key's hidden hides its label, never its hint (rules B §5)
    let key = on(&env, &styled(&["<style select=\"*/space\" hidden=\"true\"/>"]));
    assert_eq!(vec!["cursor-move"], icon_names(&key, "space"));
    let mark = on(&env, &styled(&["<style select=\"key mark\" hidden=\"true\"/>"]));
    assert_eq!(vec!["y"], texts(&mark, "y").into_iter().map(|t| t.text).collect::<Vec<_>>());
    assert_eq!(icon_names(&p, "y"), icon_names(&mark, "y"), "the shortcut kept");
}

#[test]
fn a_hidden_shortcut_is_left_out_of_character_keys_only() {
    let env = portrait();
    let p = plain(&env);
    let shortcut = on(&env, &styled(&["<style select=\"key shortcut\" hidden=\"true\"/>"]));
    assert!(!icon_boxes(&p, "y").is_empty(), "the fixture's y has a shortcut");
    assert!(!icon_boxes(&p, "space").is_empty(), "the fixture's space has its swipes");
    let rows: [(&str, Vec<String>, &str); 3] = [
        ("y", Vec::new(), "a character key's shortcut is the shortcut part"),
        ("space", icon_names(&p, "space"), "a function key's swipes are the hint part"),
        ("backspace", icon_names(&p, "backspace"), "its sweep too"),
    ];
    for (id, want, why) in rows {
        assert_eq!(want, icon_names(&shortcut, id), "{id}: {why}");
    }
    assert_eq!(texts(&p, "y"), texts(&shortcut, "y"), "the symbol is the mark part, kept");
}

#[test]
fn a_hidden_shortcut_is_left_out_on_the_nine_key_too() {
    let mut nine = forms::env("nine", &portrait());
    nine.marks.shortcuts =
        oplus(&nine.marks.shortcuts, &[("t9/2:down".to_string(), MarkContent::Icon("content-copy".into()))]);
    let p = forms::scene_in("nine", &nine, &styled(&[]));
    assert_eq!(vec!["content-copy"], icon_names(&p, "2"), "the fixture's 2 has a shortcut");
    let hidden = forms::scene_in("nine", &nine, &styled(&["<style select=\"key shortcut\" hidden=\"true\"/>"]));
    assert!(icon_names(&hidden, "2").is_empty());
    assert_eq!(texts(&p, "2"), texts(&hidden, "2"), "its letters and digit kept");
}

//! The key preview bubble, the long press's keys and the edit menu.
mod common;
use common::*;
use std::cell::RefCell;
use std::rc::Rc;
use youmo_scene::clusters::cluster_ends;
use youmo_scene::engine::env::Env;
use youmo_scene::engine::measure::{FixedMeasurer, Material, TextMeasurer, TextMetrics};
use youmo_scene::engine::popups::{self, MenuCell, PopupKeys};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::kt::len16;
use youmo_scene::parsed::Parsed;
use youmo_scene::scene::{KeyNode, KeyState, Op, Scene, TextOp};
use youmo_scene::shape::{PathOp, Rect, Shape};
use youmo_scene::theme::Theme;
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::reader::theme_plain;

const D: f64 = forms::DENSITY;

fn builder<'a>(env: &'a Env, measurer: &'a dyn TextMeasurer) -> SceneBuilder<'a> {
    SceneBuilder::new(material_light(), env, measurer, &Material, None)
}

fn styled_theme(styles: &str) -> Rc<Theme> {
    Rc::new(ok(theme_plain(&material_light_source().replace("</theme>", &format!("{styles}\n</theme>")))))
}

fn styled<'a>(styles: &str, env: &'a Env) -> SceneBuilder<'a> {
    SceneBuilder::new(styled_theme(styles), env, &FixedMeasurer, &Material, None)
}

fn color(name: &str) -> Argb {
    material_light().colors.iter().find(|c| c.0 == name).unwrap_or_else(|| panic!("no {name}")).1
}

fn px(dp: f64) -> f64 {
    (dp * D).floor()
}

fn scene_texts(s: &Scene) -> Vec<TextOp> {
    s.keys
        .iter()
        .flat_map(|k| k.ops(false).iter())
        .filter_map(|o| match o {
            Op::Text(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

fn one_text(s: &Scene) -> TextOp {
    let t = scene_texts(s);
    assert_eq!(1, t.len(), "{t:?}");
    t[0].clone()
}

fn single(s: &Scene) -> &KeyNode {
    assert_eq!(1, s.keys.len());
    &s.keys[0]
}

/// The Kotlin class name of each op.
fn kinds(ops: &[Op]) -> Vec<String> {
    ops.iter().map(|o| format!("{o:?}").chars().take_while(|c| c.is_alphanumeric()).collect()).collect()
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn keys(b: &SceneBuilder<'_>, labels: &[String], columns: i32, room: Option<f64>) -> PopupKeys {
    ok(b.popup_keys(
        labels,
        columns,
        room,
        popups::px(popups::KEY_MIN_WIDTH_DP, D),
        popups::px(popups::KEY_HEIGHT_DP, D),
    ))
}

fn close(e: f64, a: f64, tol: f64, what: &str) {
    assert!((e - a).abs() <= tol, "{what}: expected {e}, was {a}");
}

fn stroke(k: &KeyNode) -> (Shape, f64, Argb) {
    let s: Vec<_> = k
        .ops(false)
        .iter()
        .filter_map(|o| match o {
            Op::Stroke { shape, width, color } => Some((shape.clone(), *width, *color)),
            _ => None,
        })
        .collect();
    assert_eq!(1, s.len());
    s[0].clone()
}

fn fills(k: &KeyNode) -> Vec<Argb> {
    k.ops(false)
        .iter()
        .filter_map(|o| match o {
            Op::Fill { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

fn icon_tint(k: &KeyNode) -> Argb {
    let t: Vec<Argb> = k
        .ops(false)
        .iter()
        .filter_map(|o| match o {
            Op::Icon { tint, .. } => Some(*tint),
            _ => None,
        })
        .collect();
    assert_eq!(1, t.len());
    t[0]
}

#[test]
fn a_bubble_is_as_wide_as_the_key_its_text_or_the_least_whichever_is_widest() {
    let e = forms::block();
    let b = builder(&e, &FixedMeasurer);
    assert_eq!(px(popups::PREVIEW_MIN_WIDTH_DP), ok(b.preview("g", 20.0, None)).width);
    assert_eq!(300.0, ok(b.preview("g", 300.0, None)).width);
    let size = 16.0 * D;
    let words = ok(b.preview("abcdefghij", 20.0, Some(size)));
    assert_eq!((10.0 * 0.6 * size).ceil() + 2.0 * px(popups::TEXT_PADDING_DP), words.width);
    assert_eq!(px(popups::PREVIEW_HEIGHT_DP), words.height);
}

#[test]
fn the_bubbles_text_is_in_its_top_row_centred() {
    let e = forms::block();
    let s = ok(builder(&e, &FixedMeasurer).preview("ab", 200.0, None));
    let t = one_text(&s);
    let size = popups::SYMBOL_DP * D;
    close(size, t.size, 1e-9, "size");
    // longer than a character: centred by its advance (AutoScaleTextView), upright by the font's extent
    let advance = 2.0 * 0.6 * size;
    close(100.0 - advance.ceil() / 2.0, t.x, 1e-9, "x");
    let row = px(popups::PREVIEW_ROW_DP);
    close(row / 2.0 - (-1.05 * size + 0.3 * size) / 2.0, t.baseline, 1e-9, "baseline");
    assert_eq!(color("popupText"), t.color);
}

#[test]
fn a_character_is_as_large_as_the_keys_text_is_scaled() {
    let size = |e: &Env| one_text(&ok(builder(e, &FixedMeasurer).preview("g", 100.0, None))).size;
    close(popups::SYMBOL_DP * D, size(&forms::block()), 1e-9, "block");
    close(popups::SYMBOL_DP * D * 0.9, size(&forms::compact()), 1e-9, "compact");
    close(popups::SYMBOL_DP * D * 0.85, size(&forms::floating()), 1e-9, "floating");
    let c = forms::compact();
    let (words, least) = ok(builder(&c, &FixedMeasurer).preview_words_size());
    close(popups::WORDS_DP * D * 0.9, words, 1e-9, "words");
    close(popups::MIN_WORDS_DP * D * 0.9, least, 1e-9, "least");
}

#[test]
fn the_bubble_is_theme_shaped_and_shadowed() {
    let e = forms::block();
    let s = ok(builder(&e, &FixedMeasurer).preview("g", 100.0, None));
    let bubble = single(&s);
    let Shape::Rect(b, radii) = &bubble.shape else { panic!("{:?}", bubble.shape) };
    assert_eq!([4.0 * D; 4], *radii);
    let ops = bubble.ops(false);
    let Op::Shadow { shape, blur, .. } = &ops[0] else { panic!("{:?}", ops[0]) };
    close(2.0 * D, *blur, 1e-9, "blur");
    close(b.bottom + 2.0 * D, shape.bounds().bottom, 1e-9, "shadow");
    assert_eq!(Op::Fill { shape: bubble.shape.clone(), color: color("popupBackground"), less: None }, ops[1]);
    assert_eq!(Some("g"), bubble.label.as_deref());
}

#[test]
fn a_bubbles_head_is_its_top_row_its_tail_down_to_the_key() {
    let e = forms::block();
    let plain = ok(builder(&e, &FixedMeasurer).preview("g", 100.0, None));
    let s = ok(styled("<style select=\"preview\" shape=\"bubble\"/>", &e).preview("g", 100.0, None));
    assert_eq!(plain.width, s.width);
    assert_eq!(plain.height, s.height, "the scene as tall: the app puts it as ever");
    let bubble = single(&s);
    let shape = &bubble.shape;
    assert!(matches!(shape, Shape::Path(_)), "{shape:?}");
    let row = px(popups::PREVIEW_ROW_DP);
    let tail = popups::TAIL_DP * D;
    assert_eq!(Rect::new(0.0, 0.0, 100.0, row + tail), shape.bounds());
    assert!(
        shape.contains(50.0, row + tail - 2.0) && !shape.contains(30.0, row + 2.0),
        "the tail in the middle, narrow"
    );
    assert!(!shape.contains(0.5, 0.5), "its corners the theme's radius");
    let ops = bubble.ops(false);
    assert_eq!(Op::Fill { shape: shape.clone(), color: color("popupBackground"), less: None }, ops[1]);
    let Op::Shadow { shape: sh, .. } = &ops[0] else { panic!("{:?}", ops[0]) };
    assert_eq!(shape.moved(0.0, 2.0 * D), *sh);
    assert_eq!(one_text(&plain), one_text(&s));
    let head = ok(styled("<style select=\"preview\" shape=\"bubble\" tail=\"false\"/>", &e).preview("g", 100.0, None));
    assert_eq!(Shape::Rect(Rect::new(0.0, 0.0, 100.0, row), [4.0 * D; 4]), single(&head).shape);
    let narrow = ok(styled("<style select=\"preview\" shape=\"bubble\" radius=\"50%\"/>", &e).preview("g", 20.0, None));
    assert!(matches!(single(&narrow).shape, Shape::Rect(..)), "no room for a tail between the corners");
    let path =
        ok(styled("<style select=\"preview\" shape=\"path(M0 0 H1 V.5 L.5 1 L0 .5 Z)\"/>", &e)
            .preview("g", 100.0, None));
    let p = &single(&path).shape;
    assert!(matches!(p, Shape::Path(_)));
    assert_eq!(Rect::new(0.0, 0.0, 100.0, plain.height), p.bounds());
}

#[test]
fn a_bubbles_border_is_inside_it() {
    let e = forms::block();
    let s =
        ok(styled("<style select=\"preview\" shape=\"bubble\" border=\"2dp #ff000000\"/>", &e)
            .preview("g", 100.0, None));
    let bubble = single(&s);
    let face = &bubble.shape;
    assert!(matches!(face, Shape::Path(_)));
    let (line, _, _) = stroke(bubble);
    let Shape::Path(line_ops) = &line else { panic!("{line:?}") };
    let w = D;
    let row = px(popups::PREVIEW_ROW_DP);
    let tail = popups::TAIL_DP * D;
    let b = line.bounds();
    close(w, b.left, 1e-9, "left");
    close(w, b.top, 1e-9, "top");
    close(100.0 - w, b.right, 1e-9, "right");
    // the tip up by w over the sine of the tail's half angle, more than w: its edges w in
    let half = (popups::TAIL_WIDTH_DP * D / 2.0).min(100.0 / 6.0);
    close(row + tail - w * half.hypot(tail) / half, b.bottom, 1e-9, "bottom");
    for op in line_ops {
        let (x, y) = match op {
            PathOp::MoveTo(x, y) | PathOp::LineTo(x, y) => (*x, *y),
            PathOp::Close => continue,
        };
        assert!(face.contains(x, y), "({x}, {y}) inside the bubble");
    }
}

#[test]
fn a_bubbles_size_and_offset() {
    let e = forms::block();
    let plain = ok(builder(&e, &FixedMeasurer).preview("g", 100.0, None));
    let big = ok(styled("<style select=\"preview\" size=\"150%\"/>", &e).preview("g", 100.0, None));
    assert_eq!(150.0, big.width);
    let row = px(popups::PREVIEW_ROW_DP);
    assert_eq!(plain.height + (row * 1.5 - row).ceil(), big.height, "taller by the row's growth: up");
    let t = one_text(&big);
    close(one_text(&plain).size * 1.5, t.size, 1e-9, "size");
    close(row * 1.5 / 2.0 - (-1.05 * t.size + 0.3 * t.size) / 2.0, t.baseline, 1e-9, "baseline");
    close(
        (px(popups::PREVIEW_MIN_WIDTH_DP) * 1.6).ceil(),
        ok(styled("<style select=\"preview\" size=\"160%\"/>", &e).preview("g", 1.0, None)).width,
        1e-9,
        "the least",
    );
    let words = ok(styled("<style select=\"preview\" size=\"120%\"/>", &e).preview("abcdefghij", 20.0, Some(16.0 * D)));
    close(
        ((10.0 * 0.6 * 16.0 * D * 1.2).ceil() + 2.0 * px(popups::TEXT_PADDING_DP) * 1.2).ceil(),
        words.width,
        1e-9,
        "words",
    );
    let larger = styled("<style select=\"preview\" size=\"130%\"/>", &e);
    assert_eq!(129.0, ok(larger.preview("g", 97.0, None)).width, "the least, 99 px, by 1.3: 128.7");
    assert_eq!(257.0, ok(larger.preview("g", 197.0, None)).width, "the key's 197 px by 1.3: 256.1");
    let up = ok(styled("<style select=\"preview\" offset=\"-4dp\"/>", &e).preview("g", 100.0, None));
    let by = px(4.0);
    assert_eq!(plain.height + by, up.height);
    assert_eq!(single(&plain).shape, single(&up).shape);
    // its bottom past the scene's: the app draws it in the room round it
    let down = ok(styled("<style select=\"preview\" offset=\"4dp\"/>", &e).preview("g", 100.0, None));
    assert_eq!(plain.height - by, down.height);
    assert_eq!(single(&plain).shape, single(&down).shape);
    let fill: Vec<Rect> = single(&down)
        .ops(false)
        .iter()
        .filter_map(|o| match o {
            Op::Fill { shape, .. } => Some(shape.bounds()),
            _ => None,
        })
        .collect();
    assert_eq!(1, fill.len());
    assert_eq!(plain.height, fill[0].bottom);
    let bubble =
        ok(styled("<style select=\"preview\" shape=\"bubble\" offset=\"4dp\"/>", &e).preview("g", 100.0, None));
    assert_eq!(plain.height - by, bubble.height);
    let path = ok(styled("<style select=\"preview\" shape=\"path(M0 0 H1 V1 H0 Z)\" offset=\"4dp\"/>", &e)
        .preview("g", 100.0, None));
    assert_eq!(Rect::new(0.0, 0.0, 100.0, plain.height), single(&path).shape.bounds(), "a path as tall too");
}

#[test]
fn a_long_presss_selected_cell_has_its_radius_and_border() {
    let e = forms::block();
    let b = styled(
        "<style select=\"popup:selected\" radius=\"6dp\" border=\"1dp #ff112233\" inner-shadow=\"0 1dp 0 #40000000\"/>",
        &e,
    );
    let labels = strings(&["a", "b"]);
    let k = keys(&b, &labels, 2, None);
    let s = ok(b.popup(&labels, &[vec![0, 1]], k, 0));
    let a = s.keys.iter().find(|k| k.label.as_deref() == Some("a")).unwrap();
    assert_eq!(strings(&["Fill", "InnerShadow", "Stroke", "Text"]), kinds(a.ops(false)));
    let Op::Fill { shape: fill, .. } = &a.ops(false)[0] else { panic!() };
    let Shape::Rect(_, radii) = fill else { panic!("{fill:?}") };
    assert_eq!([6.0 * D; 4], *radii);
    let (line, width, c) = stroke(a);
    assert_eq!(D, width);
    assert_eq!(Argb(0xFF112233_u32 as i32), c);
    assert_eq!(fill.bounds().inset(D / 2.0, D / 2.0, D / 2.0, D / 2.0), line.bounds());
    let bk = s.keys.iter().find(|k| k.label.as_deref() == Some("b")).unwrap();
    assert_eq!(strings(&["Text"]), kinds(bk.ops(false)));
}

// the cell in focus takes the panel's border, inner shadow and shape only from a style naming `:selected`
#[test]
fn a_long_presss_selected_cell_takes_its_border_only_from_selected() {
    let panel = "<style select=\"popup\" radius=\"5dp\" border=\"2dp #ff445566\" inner-shadow=\"0 1dp 0 #40000000\" shape=\"path(M0 0 H1 V1 Z)\"/>";
    let cell = |styles: &str| -> KeyNode {
        let e = Env { dark: true, ..forms::block() };
        let b = styled(styles, &e);
        let labels = strings(&["a", "b"]);
        let k = keys(&b, &labels, 2, None);
        let s = ok(b.popup(&labels, &[vec![0, 1]], k, 0));
        assert!(
            s.base.iter().any(|o| matches!(o, Op::Stroke { .. }))
                && s.base.iter().any(|o| matches!(o, Op::InnerShadow { .. })),
            "the panel's drawn on it"
        );
        s.keys.iter().find(|k| k.label.as_deref() == Some("a")).unwrap().clone()
    };
    let plain = cell(panel);
    assert_eq!(strings(&["Fill", "Text"]), kinds(plain.ops(false)));
    let Shape::Rect(_, radii) = &plain.shape else { panic!("{:?}", plain.shape) };
    assert_eq!([5.0 * D; 4], *radii, "a rectangle, the panel's radius");
    let selected = cell(&format!(
        "<style select=\"popup:selected\" border=\"1dp #ff112233\"/>\n<style select=\"@dark popup\" border=\"3dp #ff000000\"/>\n{panel}"
    ));
    let (_, width, c) = stroke(&selected);
    assert_eq!(D, width);
    assert_eq!(Argb(0xFF112233_u32 as i32), c);
}

#[test]
fn a_long_presss_keys_are_one_width_for_the_widest_label() {
    let e = forms::block();
    let b = builder(&e, &FixedMeasurer);
    let size = popups::KEY_TEXT_DP * D;
    let pad = px(popups::TEXT_PADDING_DP);
    let labels = strings(&[".com", ".cn", ".net"]);
    let k = keys(&b, &labels, 3, Some(2000.0));
    assert_eq!((4.0 * 0.6 * size).ceil() + 2.0 * pad, k.width);
    assert_eq!(size, k.size);
    assert_eq!(px(popups::KEY_HEIGHT_DP), k.height);
    assert_eq!(px(popups::KEY_MIN_WIDTH_DP), keys(&b, &strings(&["a", "b"]), 2, Some(2000.0)).width);
    assert_eq!(k.width, keys(&b, &labels, 3, None).width);
    let narrow = keys(&b, &labels, 3, Some(3.0 * 100.0));
    assert_eq!(100.0, narrow.width);
    close(size * 100.0 / k.width, narrow.size, 1e-9, "narrow");
    assert_eq!(px(popups::MIN_WORDS_DP), keys(&b, &labels, 3, Some(3.0 * 50.0)).size);
}

fn the_text(k: &KeyNode) -> String {
    let t: Vec<&TextOp> = k
        .ops(false)
        .iter()
        .filter_map(|o| match o {
            Op::Text(t) => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(1, t.len());
    t[0].text.clone()
}

fn labelled<'a>(s: &'a Scene, label: &str) -> &'a KeyNode {
    let k: Vec<&KeyNode> = s.keys.iter().filter(|k| k.label.as_deref() == Some(label)).collect();
    assert_eq!(1, k.len());
    k[0]
}

// @Uat("KB-93")
#[test]
fn a_label_too_wide_is_shrunk_then_cut_and_said_whole() {
    let e = forms::block();
    let b = builder(&e, &FixedMeasurer);
    let long = format!("2026年11月14日 星期六 下午 03:05 {}", "x".repeat(30));
    let labels = vec!["a".to_string(), long.clone()];
    let k = keys(&b, &labels, 2, Some(2.0 * 60.0));
    assert_eq!(60.0, k.width);
    assert_eq!(px(popups::MIN_WORDS_DP), k.size);
    let s = ok(b.popup(&labels, &[vec![0, 1]], k, -1));
    let cut = labelled(&s, &long);
    assert_eq!(long, cut.a11y);
    let text = the_text(cut);
    assert!(text.ends_with('…'), "{text}");
    assert!(long.starts_with(text.trim_end_matches('…')));
    assert!(len16(&text) < len16(&long));
    assert_eq!("a", the_text(labelled(&s, "a")));
}

struct Counting(RefCell<Vec<String>>);

impl TextMeasurer for Counting {
    fn measure(&self, text: &str, font: &str, weight: i32, size: f64) -> TextMetrics {
        if text.contains('x') {
            self.0.borrow_mut().push(text.to_string());
        }
        FixedMeasurer.measure(text, font, weight, size)
    }
}

// a long label is cut by halving: a label of 64 x's measured a handful of times, not some fifty
#[test]
fn a_long_label_is_cut_in_a_few_measures() {
    let long = "x".repeat(64);
    let counting = Counting(RefCell::new(Vec::new()));
    let e = forms::block();
    let b = builder(&e, &counting);
    let labels = vec![long.clone()];
    let k = keys(&b, &labels, 1, Some(300.0));
    counting.0.borrow_mut().clear();
    let text = the_text(single(&ok(b.popup(&labels, &[vec![0]], k, -1))));
    let kept = text.strip_suffix('…').unwrap_or(&text);
    assert!(text.ends_with('…') && !kept.is_empty() && long.starts_with(kept), "{text}");
    let measured = counting.0.borrow();
    assert!(measured.len() <= 10, "{} measures: {measured:?}", measured.len());
    assert!(measured.contains(&format!("{}…", "x".repeat(kept.len() + 1))), "{measured:?}");
}

/// Kotlin `clusterEnds`, as UTF-16 offsets.
fn ends16(s: &str) -> Vec<usize> {
    cluster_ends(s).into_iter().map(|e| len16(&s[..e])).collect()
}

#[test]
fn a_label_is_cut_between_characters_as_seen() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let flag = "\u{1F1E8}\u{1F1F3}";
    let fl = len16(family);
    assert_eq!(vec![fl, 2 * fl], ends16(&format!("{family}{family}")));
    assert_eq!(vec![4, 8], ends16(&format!("{flag}{flag}")));
    assert_eq!(vec![2, 3], ends16("e\u{0301}x"));
    assert_eq!(vec![3, 5], ends16("1\u{FE0F}\u{20E3}\u{1F44D}"));
    assert_eq!(vec![4, 5], ends16("\u{1F44D}\u{1F3FD}a"));
    assert_eq!(vec![2, 3], ends16("\r\na"));
    assert!(ends16("").is_empty());
    let e = forms::block();
    let b = builder(&e, &FixedMeasurer);
    let long = family.repeat(40);
    let labels = vec!["a".to_string(), long.clone()];
    let k = keys(&b, &labels, 2, Some(2.0 * 1000.0));
    let text = the_text(labelled(&ok(b.popup(&labels, &[vec![0, 1]], k, -1)), &long));
    let kept = text.strip_suffix('…').unwrap_or(&text);
    assert!(!kept.is_empty() && len16(kept) < len16(&long), "{text}");
    assert_eq!(0, len16(kept) % fl, "{text}");
}

#[test]
fn a_long_presss_rows_are_drawn_bottom_first_the_one_in_focus_selected() {
    let labels = strings(&["a", "b", "c", "d", "e", "f", "g"]);
    let e = forms::block();
    let b = builder(&e, &FixedMeasurer);
    let k = keys(&b, &labels, 4, None);
    let s = ok(b.popup(&labels, &[vec![2, 0, 1, 3], vec![6, 4, 5, -1]], k, 0));
    assert_eq!(4.0 * k.width, s.width);
    assert_eq!(2.0 * k.height, s.height);
    assert_eq!(7, s.keys.len());
    assert_eq!(Rect::new(k.width, k.height, 2.0 * k.width, 2.0 * k.height), labelled(&s, "a").bounds);
    assert_eq!(Rect::new(0.0, 0.0, k.width, k.height), labelled(&s, "g").bounds);
    assert_eq!(strings(&["Shadow", "Fill"]), kinds(&s.base));
    let Op::Fill { color: c, .. } = &s.base[1] else { panic!() };
    assert_eq!(color("popupBackground"), *c);
    let a = labelled(&s, "a");
    assert_eq!([KeyState::Selected].into_iter().collect::<youmo_scene::scene::States>(), a.states);
    let Op::Fill { color: c, .. } = &a.ops(false)[0] else { panic!() };
    assert_eq!(color("genericActiveBackground"), *c);
    let at: Vec<Argb> = a
        .ops(false)
        .iter()
        .filter_map(|o| match o {
            Op::Text(t) => Some(t.color),
            _ => None,
        })
        .collect();
    assert_eq!(vec![color("genericActiveForeground")], at);
    let b2 = labelled(&s, "b");
    assert_eq!(strings(&["Text"]), kinds(b2.ops(false)));
    let Op::Text(t) = &b2.ops(false)[0] else { panic!() };
    assert_eq!(color("popupText"), t.color);
}

// half a key high over the panel's whole width, the keys under it as they are without it
#[test]
fn the_pencil_is_a_strip_over_the_list_coloured_as_picked_when_it_is() {
    let e = forms::block();
    let b = builder(&e, &FixedMeasurer);
    let labels = strings(&["1", "2", "3"]);
    let k = keys(&b, &labels, 3, None);
    let with = |selected: i32| {
        ok(b.popup(&labels, &[vec![0, 1, 2], vec![popups::EDIT]], keys(&b, &labels, 3, None), selected))
    };
    let (plain, off, on) =
        (ok(b.popup(&labels, &[vec![0, 1, 2]], keys(&b, &labels, 3, None), 0)), with(0), with(popups::EDIT));
    let strip = f64::from(popups::edit_height(k.height as i32));
    assert_eq!((off.width, off.height), (plain.width, plain.height + strip));
    assert_eq!(off.keys.len(), 4);
    for (a, e) in plain.keys.iter().zip(&off.keys) {
        let Rect { left, top, right, bottom } = a.bounds;
        assert_eq!(e.bounds, Rect::new(left, top + strip, right, bottom + strip));
    }
    let pencil = |s: &Scene| s.keys.iter().find(|n| n.id == "popup/edit").unwrap().clone();
    let (o, p) = (pencil(&off), pencil(&on));
    assert_eq!(o.bounds, Rect::new(0.0, 0.0, off.width, strip));
    assert_eq!(o.a11y, popups::EDIT_SAID);
    assert!(fills(&o).is_empty() && !fills(&p).is_empty());
    // as a picked character is
    assert_eq!((fills(&p), icon_tint(&p)), (fills(&off.keys[0]), text_colour(&off.keys[0])));
    assert_eq!(icon_tint(&o), text_colour(&off.keys[1]));
    assert!(p.states.contains(&KeyState::Selected) && !on.keys[0].states.contains(&KeyState::Selected));
}

fn text_colour(k: &KeyNode) -> Argb {
    let colour = |op: &Op| if let Op::Text(t) = op { Some(t.color) } else { None };
    k.ops(false).iter().find_map(colour).unwrap()
}

fn edit_cells() -> Vec<MenuCell> {
    [("全选", "select-all"), ("剪切", "cut"), ("复制", "copy")]
        .iter()
        .map(|(l, i)| MenuCell { label: l.to_string(), icon: Some(i.to_string()) })
        .collect()
}

fn states(v: &[KeyState]) -> youmo_scene::scene::States {
    v.iter().copied().collect()
}

// KB-105
// @Uat("KB-105")
#[test]
fn a_menus_cell_in_focus_is_larger_and_returns_colour_one_disabled_faded() {
    let e = forms::block();
    let s = ok(builder(&e, &FixedMeasurer).menu(&edit_cells(), &[0, 1, 2], 1, &[2]));
    let cell = px(popups::MENU_CELL_DP);
    assert_eq!(3.0 * cell, s.width);
    assert_eq!(cell, s.height);
    let (all, cut, copy) = (&s.keys[0], &s.keys[1], &s.keys[2]);
    close(px(popups::MENU_SELECTED_DP), cut.shape.bounds().width(), 1.0, "selected");
    close(px(popups::MENU_FACE_DP), all.shape.bounds().width(), 1.0, "face");
    assert!(cut.shape.bounds().width() > all.shape.bounds().width());
    let Shape::Rect(fb, radii) = &all.shape else { panic!() };
    close(fb.width() / 2.0, radii[0], 1e-9, "a pill");
    assert_eq!(vec![color("accentKey")], fills(cut));
    assert_eq!(color("accentKeyText"), icon_tint(cut));
    assert_eq!(vec![color("popupBackground")], fills(all));
    let icon = icon_boxes(&s, &all.id);
    assert_eq!(1, icon.len());
    assert_eq!("select-all", icon[0].0);
    assert_eq!(
        Rect::new(cell / 2.0 - 12.0 * D, cell / 2.0 - 12.0 * D, cell / 2.0 + 12.0 * D, cell / 2.0 + 12.0 * D),
        icon[0].1
    );
    assert_eq!(color("popupText"), icon_tint(all));
    assert_eq!(states(&[KeyState::Disabled]), copy.states);
    let faded = fills(copy);
    assert_eq!(vec![Argb((color("popupBackground").0 & 0xFFFFFF) | (77 << 24))], faded);
    assert_eq!("全选", all.a11y);
}

// KB-105: the cell in focus disabled still Return's colour, faded, so the pick shows though it does nothing
// @Uat("KB-105")
#[test]
fn a_menus_cell_in_focus_that_is_disabled_keeps_returns_colour_faded() {
    let e = forms::block();
    let s = ok(builder(&e, &FixedMeasurer).menu(&edit_cells(), &[0, 1, 2], 2, &[1, 2]));
    let (cut, copy) = (&s.keys[1], &s.keys[2]);
    let faded = |c: Argb| Argb((c.0 & 0xFFFFFF) | (((c.alpha() as f64 * popups::DISABLED_ALPHA).round() as i32) << 24));
    assert_eq!(states(&[KeyState::Selected, KeyState::Disabled]), copy.states);
    close(px(popups::MENU_SELECTED_DP), copy.shape.bounds().width(), 1.0, "selected");
    assert_eq!(vec![faded(color("accentKey"))], fills(copy));
    assert_eq!(faded(color("accentKeyText")), icon_tint(copy));
    close(px(popups::MENU_FACE_DP), cut.shape.bounds().width(), 1.0, "face");
    assert_eq!(vec![faded(color("popupBackground"))], fills(cut));
    assert_eq!(faded(color("popupText")), icon_tint(cut));
}

#[test]
fn a_faded_picture_or_image_fades_its_colour() {
    let shape = Shape::rect(Rect::new(0.0, 0.0, 10.0, 10.0));
    let red = Argb(0xFFFF0000_u32 as i32);
    let half = Argb(0x80FF0000_u32 as i32);
    let picture =
        |over: Option<Argb>| Op::Picture { shape: shape.clone(), blur_dp: Some(4.0), brightness: Some(90.0), over };
    assert_eq!(picture(Some(half)), popups::faded(&picture(Some(red)), 0.5));
    let nine = |c: Argb| Op::NineSlice {
        shape: shape.clone(),
        file: "k.png".into(),
        insets: vec![1, 1, 1, 1],
        px_per_dp: 1,
        fallback: Some(c),
    };
    assert_eq!(nine(half), popups::faded(&nine(red), 0.5));
    assert_eq!(picture(None), popups::faded(&picture(None), 0.5));
}

#[test]
fn a_menu_of_words_is_pills() {
    let cells: Vec<MenuCell> =
        ["关", "拼音", "注音符号"].iter().map(|l| MenuCell { label: l.to_string(), icon: None }).collect();
    let e = forms::block();
    let b = builder(&e, &FixedMeasurer);
    let s = ok(b.menu(&cells, &[1, 0, 2], 0, &[]));
    let cell = px(popups::MENU_CELL_DP);
    let wide = (cell * popups::MENU_WORDS_WIDTH).floor();
    assert_eq!(wide, ok(b.menu_keys(&cells)).width);
    assert_eq!(3.0 * wide, s.width);
    assert_eq!(Some("拼音"), s.keys[0].label.as_deref());
    let pill = s.keys[0].shape.bounds();
    close(wide - 2.0 * px(popups::MENU_PILL_SIDE_DP), pill.width(), 1e-9, "pill");
    let t: Vec<f64> = s.keys[0]
        .ops(false)
        .iter()
        .filter_map(|o| match o {
            Op::Text(t) => Some(t.size),
            _ => None,
        })
        .collect();
    assert_eq!(1, t.len());
    close(popups::MENU_TEXT_DP * D, t[0], 1e-9, "size");
}

#[test]
fn a_popups_text_is_measured_as_a_keys() {
    let styled = Rc::new(ok(theme_plain(
        &material_light_source().replace("</colors>", "</colors>\n<font name=\"kai\" src=\"kai.ttf\"/>").replace(
            "</theme>",
            "<style select=\"preview, popup, menu\" letter-spacing=\"0.2em\" font-han=\"kai\"/>\n</theme>",
        ),
    )));
    let e = forms::block();
    let b = SceneBuilder::new(styled, &e, &FixedMeasurer, &Material, None);
    let size = popups::KEY_TEXT_DP * D;
    let spaced = FixedMeasurer.measure_spaced(".com", "system", 400, size, 0.2).advance;
    assert_eq!(spaced.ceil() + 2.0 * px(popups::TEXT_PADDING_DP), keys(&b, &strings(&[".com"]), 1, Some(2000.0)).width);
    let runs = scene_texts(&ok(b.preview("拼a", 100.0, None)));
    assert_eq!(
        vec![("拼", "kai"), ("a", "system")],
        runs.iter().map(|t| (t.text.as_str(), t.font.as_str())).collect::<Vec<_>>()
    );
    assert!(runs.iter().all(|t| t.letter_spacing == 0.2));
    assert_eq!(
        FixedMeasurer.measure_spaced("拼a", "system", 400, runs[0].size, 0.2).advance,
        ok(b.preview_width("拼a", runs[0].size))
    );
    let pill = one_text(&ok(b.menu(&[MenuCell { label: "拼音".into(), icon: None }], &[0], 0, &[])));
    assert_eq!(("kai", 0.2), (pill.font.as_str(), pill.letter_spacing));
}

struct NoFont;

impl TextMeasurer for NoFont {
    fn measure(&self, _: &str, _: &str, _: i32, _: f64) -> TextMetrics {
        panic!("no font")
    }
}

// the keyboard drawing it has nowhere to send a throw: a fault is a problem
#[test]
fn a_fault_is_a_problem_not_a_throw() {
    let e = forms::block();
    let b = builder(&e, &NoFont);
    let a = strings(&["a"]);
    assert!(matches!(b.preview("g", 10.0, None), Parsed::Failed(_)));
    let k = PopupKeys { width: 10.0, height: 10.0, size: 10.0 };
    assert!(matches!(b.popup(&a, &[vec![0]], k, 0), Parsed::Failed(_)));
    assert!(matches!(b.menu(&[MenuCell { label: "a".into(), icon: None }], &[0], 0, &[]), Parsed::Failed(_)));
    assert!(matches!(
        b.popup_keys(&a, 1, None, popups::px(popups::KEY_MIN_WIDTH_DP, D), popups::px(popups::KEY_HEIGHT_DP, D)),
        Parsed::Failed(_)
    ));
    assert!(matches!(b.preview_width("a", 10.0), Parsed::Failed(_)));
}

// a stranger's layout may write thousands on one key: iOS would draw each character's outline at the press
#[test]
fn a_very_long_label_is_cut_in_the_pressed_keys_bubble_and_said_whole() {
    let e = forms::block();
    let b = builder(&e, &FixedMeasurer);
    let long = "龘".repeat(5000);
    let drawn = "龘".repeat(64);
    let bubble = ok(b.preview(&long, 60.0, None));
    assert_eq!(drawn, the_text(single(&bubble)));
    assert_eq!(long, single(&bubble).a11y);
    assert_eq!(ok(b.preview(&drawn, 60.0, None)).width, bubble.width);
    assert_eq!(b.preview_width(&drawn, 20.0), b.preview_width(&long, 20.0));
}

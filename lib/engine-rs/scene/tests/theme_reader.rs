//! Kotlin `ThemeTest`'s reading and checking cases: what an imported theme gets wrong is a problem with its line, and
//! nothing it holds makes the reader recurse away.
use std::path::PathBuf;
use youmo_scene::kt::oget;
use youmo_scene::parsed::Parsed;
use youmo_scene::theme::colors::{self, Argb, ColorExpr};
use youmo_scene::theme::reader::{self, REQUIRED_COLORS};
use youmo_scene::theme::values::{self, Fill, Inset, Radius, Value};

fn source() -> String {
    let p =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src/commonTest/data/material-light.xml");
    std::fs::read_to_string(p).unwrap()
}

fn with_style(style: &str) -> String {
    source().replace("</theme>", &format!("{style}\n</theme>"))
}

fn problems(s: &str) -> Vec<String> {
    reader::theme_plain(s).problems().iter().map(|p| p.message.clone()).collect()
}

fn single(v: Vec<String>) -> String {
    assert_eq!(1, v.len(), "{v:?}");
    v.into_iter().next().unwrap()
}

#[test]
fn the_material_light_example_reads() {
    let t = reader::theme_plain(&source()).or_null().unwrap();
    assert_eq!("MaterialLight", t.name);
    let mut keys: Vec<&str> = t.colors.iter().map(|(k, _)| k.as_str()).collect();
    let mut want: Vec<&str> = REQUIRED_COLORS.to_vec();
    keys.sort();
    want.sort();
    assert_eq!(want, keys);
    assert_eq!(Some(&Argb(0xFFC0C3C4_u32 as i32)), oget(&t.colors, "keyBorder"), "@keyShadow resolved");
    assert!(!t.styles.is_empty());
}

#[test]
fn colour_problems() {
    let s = source();
    assert!(
        single(problems(&s.replace("<color name=\"toolbarIcon\" value=\"@altKeyText\"/>", "")))
            .starts_with("colours missing: toolbarIcon")
    );
    let nothing = s.replace(
        "value=\"@altKeyText\"/>\n    <color name=\"toolbarIcon\"",
        "value=\"@nothing\"/>\n    <color name=\"toolbarIcon\"",
    );
    assert_ne!(s, nothing);
    assert!(problems(&nothing).iter().any(|p| p == "@nothing is no colour"));
    let itself = s.replace(
        "<color name=\"keyBorder\" value=\"@keyShadow\"/>",
        "<color name=\"keyBorder\" value=\"@keyBorder\"/>",
    );
    assert!(problems(&itself).iter().any(|p| p.contains("by itself")));
    let twice = s.replace("<colors>", "<colors>\n<color name=\"bar\" value=\"#000000\"/>");
    assert!(problems(&twice).iter().any(|p| p.contains("given twice")));
}

#[test]
fn style_problems_have_lines() {
    let p = reader::theme_plain(&with_style("<style select=\"key\" fill=\"@nowhere\"/>")).problems().to_vec();
    assert_eq!(1, p.len());
    assert!(p[0].message.contains("@nowhere is no colour"), "{p:?}");
    assert!(p[0].line > 70);
    for fill in ["picture(10dp, 80%, @nope)", "image(key.png, 1 1 1 1, @nope)"] {
        let s = with_style(&format!("<style select=\"key\" fill=\"{fill}\"/>"));
        assert!(single(problems(&s)).contains("@nope is no colour"), "{fill}");
    }
    assert!(single(problems(&with_style("<style select=\"key!\" fill=\"@key\"/>"))).contains("no selector"));
    assert!(single(problems(&with_style("<style select=\"key\" font=\"fancy\"/>"))).contains("no <font>"));
    assert!(single(problems(&with_style("<style select=\"key\"/>"))).contains("sets nothing"));
    assert!(!problems(&with_style("<style select=\"key\" radius=\"lots\"/>")).is_empty());
    assert!(!problems(&source().replace("xmlns=\"https://youmo-ime/theme/4\"", "xmlns=\"x\"")).is_empty());
}

#[test]
fn colour_expressions_are_bounded() {
    let nested = |n: usize| format!("{}#000000{}", "mix(".repeat(n), ", #ffffff, 50%)".repeat(n));
    assert!(ColorExpr::parse(&nested(colors::MAX_DEPTH)).is_some());
    assert!(ColorExpr::parse(&nested(colors::MAX_DEPTH + 1)).is_none());
    assert!(ColorExpr::parse(&format!("#000000{}", " ".repeat(colors::MAX_LENGTH))).is_none());
    assert!(!problems(&with_style(&format!("<style select=\"key\" fill=\"{}\"/>", nested(40)))).is_empty());
    let deep = format!("<colors>{}", "<x>".repeat(500));
    assert!(!problems(&source().replace("<colors>", &deep)).is_empty());
}

#[test]
fn too_many_icons_colours_or_references_are_problems() {
    let icons: String = (1..=201).map(|i| format!("<icon name=\"i{i}\" src=\"i{i}.png\"/>")).collect();
    assert!(
        problems(&source().replace("</theme>", &format!("{icons}</theme>")))
            .iter()
            .any(|p| p.contains("over 200 icons"))
    );
    let colours: String = (1..=201).map(|i| format!("<color name=\"c{i}\" value=\"#000000\"/>")).collect();
    assert!(
        problems(&source().replace("<colors>", &format!("<colors>{colours}")))
            .iter()
            .any(|p| p.contains("over 200 colours"))
    );
    // a chain of 200 references, each to the one before: read without recursing away
    let chain: String = (1..200)
        .map(|i| {
            format!(
                "<color name=\"c{i}\" value=\"{}\"/>",
                if i == 1 { "#102030".into() } else { format!("@c{}", i - 1) }
            )
        })
        .collect();
    let r = reader::theme_plain(&source().replace("<colors>", &format!("<colors>{chain}")));
    assert!(matches!(r, Parsed::Ok { .. } | Parsed::Failed(_)));
    assert!(r.problems().iter().all(|p| !p.message.contains("could not be")), "{:?}", r.problems());
}

#[test]
fn colour_functions() {
    let black = Argb::of(255, 0, 0, 0);
    let white = Argb::of(255, 255, 255, 255);
    let grey = Argb::of(255, 100, 100, 100);
    let vars = move |n: &str| match n {
        "w" => Some(white),
        "k" => Some(black),
        "g" => Some(grey),
        _ => None,
    };
    let c = |text: &str| ColorExpr::parse(text).unwrap_or_else(|| panic!("{text}")).resolve(&vars, &|_| None);
    assert_eq!(Some(Argb::of(255, 50, 50, 50)), c("darker(@g, 50%)"));
    assert_eq!(Some(Argb::of(255, 178, 178, 178)), c("lighter(@g, 50%)"));
    assert_eq!(Some(Argb::of(128, 255, 255, 255)), c("alpha(@w, 50%)"), "alpha sets, not multiplies");
    assert_eq!(Some(Argb::of(255, 26, 26, 26)), c("mix(@k, @w, 10%)"));
    assert_eq!(Some(Argb(0x33000000)), c("#33000000"));
    assert_eq!(Some(Argb(0xFF102030_u32 as i32)), c("#102030"));
    assert_eq!(Some(Argb::TRANSPARENT), c("transparent"));
    assert_eq!(None, c("@missing"));
    assert!(ColorExpr::parse("darker(@g)").is_none());
    assert!(ColorExpr::parse("mix(@g, 10%)").is_none());
    assert!(ColorExpr::parse("#12345").is_none());
    assert_eq!("#80ffffff", Argb::of(128, 255, 255, 255).to_string());
}

#[test]
fn values_read() {
    assert_eq!(Some(Inset { top: 7.0, right: 3.0, bottom: 7.0, left: 3.0 }), values::inset("7dp 3dp"));
    assert_eq!(Some(Inset { top: 1.0, right: 2.0, bottom: 3.0, left: 4.0 }), values::inset("1dp 2dp 3dp 4dp"));
    assert_eq!(Some(vec![4.0; 4]), values::radius("4dp").map(|r: Radius| r.corners.to_vec()));
    assert_eq!(Some(true), values::radius("50%").map(|r| r.half));
    assert_eq!(Some(0.0), values::radius("0").map(|r| r.corners[0]));
    assert_eq!(Some(Value::Word("systemui".into())), values::read("font", "systemui"));
    assert_eq!(Some(Value::Word("system".into())), values::read("font", "system"));
    assert_eq!(Some(1.0), values::shadow("0 1dp 0 @keyShadow").map(|s| s.dy));
    assert_eq!(Some(0.0), values::shadow("none").map(|s| s.dy));
    assert!(matches!(values::fill("linear(90deg, @a 0%, @b 100%)"), Some(Fill::Linear { .. })));
    let image = |fallback: Option<&str>, px| Fill::Image {
        file: "key.png".into(),
        insets: vec![1, 2, 3, 4],
        px_per_dp: px,
        fallback: fallback.and_then(ColorExpr::parse),
    };
    assert_eq!(Some(image(None, 3)), values::fill("image(key.png, 1 2 3 4, 3x)"));
    assert!(matches!(values::fill("picture"), Some(Fill::Picture { .. })));
    let picture =
        |over: &str| Fill::Picture { blur_dp: Some(10.0), brightness: Some(80.0), over: ColorExpr::parse(over) };
    assert_eq!(Some(picture("@key")), values::fill("picture(10dp, 80%, @key)"));
    assert_eq!(Some(picture("#4d465a6b")), values::fill("picture(10dp, 80%, #4d465a6b)"));
    assert_eq!(Some(image(Some("@altKey"), 3)), values::fill("image(key.png, 1 2 3 4, 3x, @altKey)"));
    assert_eq!(Some(image(Some("@key"), 1)), values::fill("image(key.png, 1 2 3 4, @key)"));
    assert_eq!(None, values::fill("picture(10dp, 80%, no colour)"));
    assert_eq!(None, values::fill("image(key.png, 1 2 3 4, 3x, no colour)"));
    assert_eq!(Some(Value::Number(700.0)), values::read("weight", "700"));
    assert_eq!(None, values::read("weight", "heavy"));
    assert_eq!(None, values::read("no-such", "1"));
}

// Kotlin cuts a key's name at a dot before a letter by Char.isLetter: a number letter, a combining mark or a letter
// past the basic plane (a surrogate there) is the name's own
#[test]
fn a_dot_starts_a_class_only_before_a_letter_as_kotlin_has_it() {
    use youmo_scene::theme::selector::Selector;
    let key = |t: &str| Selector::parse(t).and_then(|s| s.key);
    assert_eq!(Some("x".to_string()), key("qwerty/x.letter"));
    for name in ["x.Ⅻ", "x.\u{345}", "x.𝐀", "x.1"] {
        assert_eq!(Some(name.to_string()), key(&format!("qwerty/{name}")), "{name}");
    }
}

// Kotlin ThemeImportGuardsTest: an imported theme's guards
#[test]
fn a_font_or_icon_named_twice_is_a_problem() {
    let s = source();
    let with = |x: &str| problems(&s.replace("</theme>", &format!("{x}</theme>")));
    assert!(
        with(r#"<font name="f" src="a.ttf"/><font name="f" src="b.ttf"/>"#)
            .iter()
            .any(|p| p.contains("font f is given twice"))
    );
    assert!(
        with(r#"<icon name="i" src="a.png"/><icon name="i" src="b.png"/>"#)
            .iter()
            .any(|p| p.contains("icon i is given twice"))
    );
    assert!(
        with(r#"<font name="f" src="a.ttf"/><font name="g" src="b.ttf"/>"#).iter().all(|p| !p.contains("given twice"))
    );
}

#[test]
fn fonts_are_counted() {
    let fonts: String = (1..=5).map(|i| format!("<font name=\"f{i}\" src=\"f{i}.ttf\"/>")).collect();
    assert!(
        problems(&source().replace("</theme>", &format!("{fonts}</theme>"))).iter().any(|p| p.contains("over 4 fonts"))
    );
}

#[test]
fn a_files_name_is_not_dots_alone_nor_controls() {
    use youmo_scene::pat;
    for bad in [".", "..", "...", "a\u{1}b.png"] {
        assert!(!pat::theme_file(bad), "{bad:?}");
    }
    for good in ["a.png", "a.b.png", ".a.png"] {
        assert!(pat::theme_file(good), "{good}");
    }
    assert!(values::fill("image(k.png, 0 0 0 0)").is_some());
    assert!(values::fill("image(.., 0 0 0 0)").is_none());
}

#[test]
fn decimals_read_in_sizes_pictures_and_gradients() {
    assert!(values::read("size", "15.25sp").is_some());
    assert!(values::fill("picture(2.5dp, 72.5%)").is_some());
    assert!(values::fill("linear(22.5deg, #000000 0%, #FFFFFF 100%)").is_some());
}

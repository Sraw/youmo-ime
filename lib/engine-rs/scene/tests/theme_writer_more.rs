//! The rest of Kotlin ThemeWriterTest: what is written reads back as itself.
mod common;
use common::{ok, test_data};
use std::rc::Rc;
use youmo_scene::kt::OMap;
use youmo_scene::theme::Theme;
use youmo_scene::theme::colors::{self, Argb, ColorExpr};
use youmo_scene::theme::model::Style;
use youmo_scene::theme::reader::{self, theme_plain};
use youmo_scene::theme::selector::{Selector, Set};
use youmo_scene::theme::shape_path;
use youmo_scene::theme::values::{self, Border, Fill, Inset, Shadow, Value};
use youmo_scene::theme::writer;

const THEMES: [&str; 4] = ["material-light.xml", "material-dark.xml", "reserved.xml", "writer-every.xml"];

fn read(name: &str) -> Theme {
    ok(theme_plain(&test_data(name)))
}

fn write(t: &Theme) -> String {
    writer::write(t).expect("writes")
}

fn rewritten(t: &Theme) -> Theme {
    ok(theme_plain(&write(t)))
}

fn sorted<V: Clone>(m: &OMap<String, V>) -> OMap<String, V> {
    let mut v = m.clone();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// Kotlin `assertSameTheme`: its maps compared as maps, the styles that set something in order.
fn assert_same_theme(e: &Theme, a: &Theme, what: &str) {
    assert_eq!(e.name, a.name, "{what}: name");
    assert_eq!(e.dark, a.dark, "{what}: dark");
    assert_eq!(e.version, a.version, "{what}: version");
    assert_eq!(e.variants, a.variants, "{what}: variants");
    assert_eq!(sorted(&e.colors), sorted(&a.colors), "{what}: colors");
    assert_eq!(sorted(&e.base_colors), sorted(&a.base_colors), "{what}: baseColors");
    assert_eq!(e.dark_colors.as_ref().map(sorted), a.dark_colors.as_ref().map(sorted), "{what}: darkColors");
    assert_eq!(sorted(&e.fonts), sorted(&a.fonts), "{what}: fonts");
    assert_eq!(sorted(&e.icons), sorted(&a.icons), "{what}: icons");
    assert_eq!(e.meta, a.meta, "{what}: meta");
    assert_eq!(e.sound_files, a.sound_files, "{what}: soundFiles");
    let pic = |t: &Theme| t.picture.as_ref().map(|p| (p.src.clone(), p.brightness, p.blur_dp, sorted(&p.cuts)));
    assert_eq!(pic(e), pic(a), "{what}: picture");
    let styles = |t: &Theme| -> Vec<(Vec<Selector>, OMap<String, Value>)> {
        t.styles.iter().filter(|s| !s.values.is_empty()).map(|s| (s.selectors.clone(), sorted(&s.values))).collect()
    };
    let (es, as_) = (styles(e), styles(a));
    for (i, (x, y)) in es.iter().zip(as_.iter()).enumerate() {
        assert_eq!(x, y, "{what}: style {i}");
    }
    assert_eq!(es.len(), as_.len(), "{what}: styles");
}

fn with_style(t: &Theme, s: Style) -> Theme {
    let mut styles = (*t.styles).clone();
    styles.push(s);
    Theme { styles: Rc::new(styles), ..t.clone() }
}

// every theme of the tests, the one of every form among them: read back, the theme written
#[test]
fn a_theme_written_reads_back_as_itself() {
    for name in THEMES {
        let theme = read(name);
        assert_same_theme(&theme, &rewritten(&theme), name);
    }
}

// a control or U+FFFF in a name: left out as written, so what is written reads back; and a file written with one as
// it is, as before 0.6.1, still reads, the control dropped
#[test]
fn a_character_xml_has_none_for_is_left_out_and_a_file_with_one_still_reads() {
    let named = Theme { name: "a\u{1}b\u{FFFF}c".into(), ..read("material-light.xml") };
    let text = write(&named);
    assert!(!text.contains("a\u{1}b") && !text.contains('\u{FFFF}'), "{text}");
    assert_eq!("abc", ok(theme_plain(&text)).name);
    let old = test_data("material-light.xml").replacen("name=\"MaterialLight\"", "name=\"Material\u{1}Light\"", 1);
    assert_eq!("MaterialLight", ok(theme_plain(&old)).name);
}

// <sounds> written back as read, a later version's class too, in its order
#[test]
fn sounds_are_written_as_read() {
    let sounds = "<sounds><sound key=\"space\" src=\"s.ogg\"/><sound key=\"future\" src=\"f.wav\"/><sound key=\"letter\" src=\"t.mp3\"/></sounds>";
    let theme = ok(theme_plain(&test_data("material-light.xml").replace("</theme>", &format!("{sounds}\n</theme>"))));
    let text = write(&theme);
    assert!(
        text.contains("  <sounds>\n    <sound key=\"space\" src=\"s.ogg\"/>\n    <sound key=\"future\" src=\"f.wav\"/>\n    <sound key=\"letter\" src=\"t.mp3\"/>\n  </sounds>\n</theme>"),
        "{text}"
    );
    assert_eq!(theme.sound_files, rewritten(&theme).sound_files);
    assert!(!write(&read("material-light.xml")).contains("<sounds>"));
}

// the 24 colours, `background` as [background], `keyboard` #eceff1
fn colors(background: &str) -> String {
    reader::REQUIRED_COLORS
        .iter()
        .map(|name| {
            let value = match *name {
                "background" => background,
                "keyboard" => "#eceff1",
                _ => "#000000",
            };
            format!("<color name=\"{name}\" value=\"{value}\"/>")
        })
        .collect()
}

// the other version picked, the same file; two files of one theme written apart, one text
#[test]
fn the_text_is_canonical_across_versions_and_orders() {
    for name in THEMES {
        assert_eq!(write(&read(name)), write(&read(name).variant(true)), "{name}");
    }
    // attributes, scenes, classes and states in another order, a colour of six digits, a variable for a colour, a
    // zero with its unit
    let a = format!(
        "<theme xmlns=\"{}\" name=\"T\" dark=\"false\" version=\"4.0\"><colors>{}</colors>\n<style select=\"@flat @dark key.function.alt-text:pressed:locked\" radius=\"0dp\" fill=\"#ffffff\"/></theme>",
        reader::NAMESPACE,
        colors("#eceff1")
    );
    let b = format!(
        "<theme version=\"4.0\" variants=\"light\" name=\"T\" xmlns=\"{}\"><colors>{}</colors>\n<style fill=\"#ffffffff\" radius=\"0\" select=\"@dark @flat key.alt-text.function:locked:pressed\"/></theme>",
        reader::NAMESPACE,
        colors("@keyboard")
    );
    assert_eq!(write(&ok(theme_plain(&a))), write(&ok(theme_plain(&b))));
}

fn set(s: &[&str]) -> Set {
    s.iter().map(|s| s.to_string()).collect()
}

fn parse(s: &str) -> Selector {
    Selector::parse(s).unwrap()
}

#[test]
fn a_keys_name_has_what_a_selector_reads_escaped() {
    for name in [",", ".", ":", "[x", "*", "a b", "\\", "/", ".a", "q", "a*", "x:y.z"] {
        let s = Selector {
            scenes: Set::new(),
            widget: "key".into(),
            board: Some("zhuyin".into()),
            key: Some(name.into()),
            star_role: None,
            classes: Set::new(),
            roles: Set::new(),
            states: set(&["pressed"]),
            part: None,
        };
        let written = writer::selector(&s);
        assert_eq!(Some(vec![s]), Selector::parse_list(&written), "{written}");
    }
    assert_eq!("zhuyin/\\,", writer::selector(&parse("zhuyin/\\,")));
    assert_eq!("qwerty/*", writer::selector(&parse("qwerty/*")));
    assert_eq!("*/enter:on", writer::selector(&parse("*/enter:on")));
    assert_eq!("@dark @flat key", writer::selector(&parse("@flat @dark key")));
    assert_eq!("@flat @field=password @im=wubi key", writer::selector(&parse("@im=wubi @flat @field=password key")));
}

fn value(property: &str, v: &Value) -> String {
    writer::value(property, v).expect("writes")
}

// values a theme read never has but one made may: written as what draws alike
#[test]
fn values_made_not_read_are_written_as_what_they_draw() {
    assert_eq!("none", value("shadow", &Value::OfShadow(Shadow { dx: 0.0, dy: 1.0, blur: 0.0, color: None })));
    assert_eq!("none", value("border", &Value::OfBorder(Border { width: 1.0, color: None })));
    let black = Some(ColorExpr::Literal(Argb(0xff000000u32 as i32)));
    assert_eq!(
        "0 0 0 #000000",
        value("shadow", &Value::OfShadow(Shadow { dx: 0.0, dy: 0.0, blur: 0.0, color: black }))
    );
    assert_eq!(
        "1dp 2dp 3dp 4dp",
        value("inset", &Value::OfInset(Inset { top: 1.0, right: 2.0, bottom: 3.0, left: 4.0 }))
    );
    // a style that sets nothing (a later stage's properties alone) is not written: a file of it would not read
    let t = read("material-light.xml");
    let nothing =
        Style { selectors: vec![parse("preview")], values: Vec::new(), order: t.styles.len() as i32, line: 0 };
    assert_eq!(write(&t), write(&with_style(&t, nothing)));
}

// a colour near the longest the reader takes, functions nested, in its shortest form: written as it is, and read
// back; one as an author may write it (spaces, `transparent`, an opaque alpha) shorter
#[test]
fn a_long_colour_is_written_no_longer() {
    let system = "system(surface-container-highest,#80abcdef)";
    let mut long = "darker(#80123456,10%)".to_string();
    for _ in 0..4 {
        long = format!("mix({long},{system},100%)");
    }
    assert!((colors::MAX_LENGTH - 30..=colors::MAX_LENGTH).contains(&long.len()), "{}", long.len());
    let c = ColorExpr::parse(&long).unwrap();
    assert_eq!(long, writer::color(&c));
    // in a theme, as a style's fill: written and read back the same
    let t = read("material-light.xml");
    let style = Style {
        selectors: vec![parse("key")],
        values: vec![("fill".into(), Value::OfFill(Fill::Solid(c)))],
        order: t.styles.len() as i32,
        line: 0,
    };
    let more = with_style(&t, style);
    assert_same_theme(&more, &rewritten(&more), "a long colour");
    let spaced = "mix( darker(#FF123456, 10%) , system(primary, transparent), 50% )";
    let written = writer::color(&ColorExpr::parse(spaced).unwrap());
    assert_eq!("mix(darker(#123456,10%),system(primary,#00000000),50%)", written);
    assert_eq!(ColorExpr::parse(spaced), ColorExpr::parse(&written));
    assert_eq!("#80123456", writer::color(&ColorExpr::parse("#80123456").unwrap()));
}

fn read_value(property: &str, raw: &str) -> Value {
    values::read(property, raw).unwrap_or_else(|| panic!("{raw}"))
}

// a path, the bubble's size in % and its offset and tail, an inner shadow, a cap's depth and its colour; each written
// as the reader takes it, and read back the same
#[test]
fn a_caps_and_a_bubbles_values_are_written_and_read_back() {
    let every: Vec<(String, Value)> = read("writer-every.xml").styles.iter().flat_map(|s| s.values.clone()).collect();
    for p in ["inner-shadow", "depth", "depth-color", "tail", "offset"] {
        assert!(every.iter().any(|(k, _)| k == p), "{p}");
    }
    assert!(every.iter().any(|(_, v)| matches!(v, Value::OfPath(_))));
    assert!(every.iter().any(|(_, v)| matches!(v, Value::Percent(_))));
    let written = [
        ("shape", "path(M0.1 0 L0.9 0 Q1 0 1 0.1 C0 0.05 0.5 0.5 0.1 1 Z L0.3 0.3 Z)"),
        ("size", "125.5%"),
        ("offset", "-3.25dp"),
        ("offset", "0"),
        ("depth", "2.5dp"),
        ("depth", "0"),
        ("inner-shadow", "0 -1.5dp 2dp #66c0c3c4"),
        ("inner-shadow", "none"),
        ("depth-color", "darker(@key,20%)"),
        ("tail", "false"),
    ];
    for (property, raw) in written {
        let v = read_value(property, raw);
        assert_eq!(raw, value(property, &v));
        assert_eq!(Some(v.clone()), values::read(property, &value(property, &v)), "{raw}");
    }
    // as an author may write them: relative, H and V, a second Z, digits past six decimals; -0dp
    let path = read_value("shape", "path(m.1 0 h.8 q.1 0 .1 .1 Z z L.1234567 .2 v.1 z)");
    assert_eq!("path(M0.1 0 L0.9 0 Q1 0 1 0.1 Z L0.123457 0.2 L0.123457 0.3 Z)", value("shape", &path));
    assert_eq!(Some(path.clone()), values::read("shape", &value("shape", &path)));
    assert_eq!("0", value("offset", &read_value("offset", "-0dp")));
}

// the panels' and the handwriting pad's, the blur and the ink's width dp; read back the same
#[test]
fn the_panels_values_are_written_and_read_back() {
    let theme = read("writer-every.xml");
    let text = write(&theme);
    assert!(text.contains("<style select=\"voice\" fill=\"#c0000000\" blur=\"12.5dp\"/>"), "{text}");
    assert!(
        text.contains("ink-color=\"#ff0000\" ink-width=\"1dp\" grid-color=\"alpha(@divider,50%)\" grid=\"true\""),
        "{text}"
    );
    assert!(text.contains("<style select=\"@dark picker:selected categories\""), "{text}");
    for (property, raw) in [("blur", "0"), ("blur", "25dp"), ("ink-width", "8dp"), ("grid", "false")] {
        assert_eq!(raw, value(property, &read_value(property, raw)));
    }
    let back = ok(theme_plain(&text));
    let values = |t: &Theme| t.styles.iter().map(|s| sorted(&s.values)).collect::<Vec<_>>();
    assert_eq!(values(&theme), values(&back));
}

fn grip(t: &Theme) -> OMap<String, Value> {
    let g: Vec<&Style> = t.styles.iter().filter(|s| s.selectors.iter().all(|x| x.widget == "handle")).collect();
    assert_eq!(1, g.len());
    g[0].values.clone()
}

// a handle's grip (dp, a number of a handle alone), the navigation bar's follow; read back the same
#[test]
fn the_windows_values_are_written_and_read_back() {
    let theme = read("writer-every.xml");
    let grip_values = grip(&theme);
    let wh: OMap<String, Value> = grip_values.iter().filter(|(k, _)| k == "width" || k == "height").cloned().collect();
    assert_eq!(
        sorted(&vec![("width".into(), Value::Number(40.5)), ("height".into(), Value::Number(0.0))]),
        sorted(&wh)
    );
    let text = write(&theme);
    assert!(text.contains("width=\"40.5dp\" height=\"0\""), "{text}");
    assert!(text.contains("<style select=\"navbar\" color=\"follow\"/>"), "{text}");
    assert_eq!(sorted(&grip_values), sorted(&grip(&ok(theme_plain(&text)))));
    assert_eq!(values::read("offset", "0"), values::read("offset", "-0dp"));
}

// the longest path, its points past six decimals, a Z after every third: written no longer than a path is read, and
// read back
#[test]
fn the_longest_path_written_reads_back() {
    let raw: Vec<String> = (0..shape_path::MAX_POINTS)
        .map(|i| {
            let x = (123_457 + i * 3001).to_string();
            let y = format!("{}{}", if i % 2 == 0 { "8" } else { "2" }, 12_345 + i * 37);
            format!("{}0.{x}9 0.{y}1{}", if i == 0 { 'M' } else { 'L' }, if i % 3 == 2 { " Z" } else { "" })
        })
        .collect();
    let path = read_value("shape", &format!("path({})", raw.join(" ")));
    let written = value("shape", &path);
    let inner = written.strip_prefix("path(").and_then(|w| w.strip_suffix(')')).unwrap();
    assert!(inner.len() <= shape_path::MAX_LENGTH, "{}", written.len());
    assert_eq!(Some(path), values::read("shape", &written));
}

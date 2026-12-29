//! The written theme text, byte for byte.
use youmo_scene::theme::Theme;
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::writer;

fn path(name: &str) -> String {
    format!("{}/../../keyboard-scene/src/commonTest/data/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn data(name: &str) -> String {
    std::fs::read_to_string(path(name)).expect(name)
}

fn read(text: &str) -> Theme {
    theme_plain(text).or_null().expect("reads")
}

const THEMES: [&str; 4] = ["material-light.xml", "material-dark.xml", "reserved.xml", "writer-every.xml"];

#[test]
fn the_canonical_text_is_the_snapshots() {
    for name in ["material-light.xml", "writer-every.xml"] {
        let text = writer::write(&read(&data(name))).expect("writes");
        youmo_golden::hold_bytes(path(&format!("writer/{name}")), text.as_bytes());
    }
}

#[test]
fn the_text_is_canonical() {
    for name in THEMES {
        let text = writer::write(&read(&data(name))).expect("writes");
        assert_eq!(text, writer::write(&read(&text)).expect("writes"), "{name}");
    }
    for (name, source) in youmo_scene::built_in::THEMES {
        let text = writer::write(&read(source)).expect("writes");
        assert_eq!(text, writer::write(&read(&text)).expect("writes"), "{name}");
    }
}

#[test]
fn numbers_are_plain_decimals() {
    for (want, n) in [
        ("4", 4.0),
        ("0.5", 0.5),
        ("-1.25", -1.25),
        ("0", 0.0),
        ("0.0001", 0.0001),
        ("0.00000125", 1.25e-6),
        ("-0.0000001", -1e-7),
        ("1000000000000000000000", 1e21),
        ("120", 120.0),
    ] {
        assert_eq!(want, writer::number(n));
    }
}

// a picture() of the <picture>'s blur and brightness with a colour over it: no text says it, and no theme read or made
// has one; written, it is refused, not guessed (Kotlin aPictureOfTheThemesBlurWithAColourIsRefused)
#[test]
fn a_picture_of_the_themes_blur_with_a_colour_is_refused() {
    use youmo_scene::theme::colors::ColorExpr;
    use youmo_scene::theme::model::Style;
    use youmo_scene::theme::selector::Selector;
    use youmo_scene::theme::values::{Fill, Value};
    let picture = |b: Option<f64>, br: Option<f64>, over: Option<&str>| {
        Value::OfFill(Fill::Picture { blur_dp: b, brightness: br, over: over.map(|k| ColorExpr::Ref(k.into())) })
    };
    assert_eq!(Ok("picture".to_string()), writer::value("fill", &picture(None, None, None)));
    assert_eq!(
        Ok("picture(4dp, 90%, @key)".to_string()),
        writer::value("fill", &picture(Some(4.0), Some(90.0), Some("key")))
    );
    for half in [picture(None, None, Some("key")), picture(Some(4.0), None, None), picture(None, Some(90.0), None)] {
        assert!(writer::value("fill", &half).is_err(), "{half:?}");
        // the whole theme with it is refused too, with the value's reason
        let t = read(&data("material-light.xml"));
        let mut styles = (*t.styles).clone();
        let n = styles.len() as i32;
        styles.push(Style {
            selectors: vec![Selector::parse("preview").unwrap()],
            values: vec![("fill".to_string(), half.clone())],
            order: n,
            line: 0,
        });
        let more = Theme { styles: std::rc::Rc::new(styles), ..t };
        let refused = writer::write(&more).expect_err("refused");
        assert!(refused.contains("picture(): picture() names both"), "{refused}");
    }
}

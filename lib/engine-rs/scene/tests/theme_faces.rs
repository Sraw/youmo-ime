//! Kotlin ThemeTest's theCapAndTheBubbleRead and theTextOnAKeyReads: a key's face and its text as read and cascaded.
mod common;
use common::{material_light, material_light_source, ok, problems, warnings, with_style};
use std::rc::Rc;
use youmo_scene::icons;
use youmo_scene::kt::{OMap, oget};
use youmo_scene::scene_text;
use youmo_scene::theme::cascade::{Cascade, KeyLook, TextLook};
use youmo_scene::theme::colors::{Argb, ColorExpr};
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::selector::{Set, Target};
use youmo_scene::theme::values::{self, Border, Fill, Shadow, Shown, Value};

fn last_values(source: &str) -> OMap<String, Value> {
    ok(theme_plain(source)).styles.last().unwrap().values.clone()
}

fn styled(attr: &str, select: &str) -> OMap<String, Value> {
    last_values(&with_style(&[&format!("<style select=\"{select}\" {attr}/>")]))
}

fn get(v: &OMap<String, Value>, k: &str) -> Option<Value> {
    oget(v, k).cloned()
}

fn color(s: &str) -> Option<ColorExpr> {
    ColorExpr::parse(s)
}

fn letter_a() -> Target {
    Target {
        widget: "key".into(),
        board: Some("qwerty".into()),
        key: Some("a".into()),
        role: Some("letter".into()),
        classes: ["letter".to_string()].into(),
        ..Default::default()
    }
}

#[test]
fn the_cap_and_the_bubble_read() {
    let read = |attr: &str| styled(attr, "key");
    let preview = |attr: &str| styled(attr, "preview");
    match get(&read("shape=\"path(M0 0 H1 V1 H0 Z)\""), "shape") {
        Some(Value::OfPath(p)) => assert_eq!(5, p.segments.len(), "M H V H Z"),
        v => panic!("{v:?}"),
    }
    assert_eq!(Some(Value::Word("bubble".into())), get(&preview("shape=\"bubble\""), "shape"));
    assert_eq!(
        Some(Value::OfShadow(Shadow { dx: 0.0, dy: 1.0, blur: 2.0, color: color("#40000000") })),
        get(&read("inner-shadow=\"0 1dp 2dp #40000000\""), "inner-shadow")
    );
    assert_eq!(Some(Value::OfShadow(Shadow::NONE)), get(&read("inner-shadow=\"none\""), "inner-shadow"));
    for dp in [0.0, 2.5, 8.0] {
        assert_eq!(Some(Value::Number(dp)), get(&read(&format!("depth=\"{}dp\"", scene_text::n(dp))), "depth"));
    }
    assert_eq!(
        Some(Value::OfColor(color("@keyShadow").unwrap())),
        get(&read("depth-color=\"@keyShadow\""), "depth-color")
    );
    assert_eq!(Some(Value::Flag(false)), get(&preview("tail=\"false\""), "tail"));
    assert_eq!(Some(Value::Flag(true)), get(&preview("tail=\"true\""), "tail"));
    for dp in [-24.0, 0.0, 24.0] {
        assert_eq!(Some(Value::Number(dp)), get(&preview(&format!("offset=\"{}dp\"", scene_text::n(dp))), "offset"));
    }
    for pct in [100.0, 120.0, 160.0] {
        assert_eq!(Some(Value::Percent(pct)), get(&preview(&format!("size=\"{}%\"", scene_text::n(pct))), "size"));
    }
    assert_eq!(Some(Value::Number(14.0)), get(&read("size=\"14sp\""), "size"), "a text's size as ever");
    for attr in [
        "shape=\"path()\"",
        "shape=\"path(L1 1 L0 1 Z)\"",
        "shape=\"path(M0 0 L2 0 L1 1 Z)\"",
        "shape=\"blob\"",
        "inner-shadow=\"0 17dp 0 #000000\"",
        "inner-shadow=\"0 1dp\"",
        "depth=\"9dp\"",
        "depth=\"-1dp\"",
        "depth=\"2px\"",
        "depth-color=\"nonsense(x)\"",
        "tail=\"yes\"",
        "offset=\"25dp\"",
        "offset=\"-25dp\"",
        "size=\"99%\"",
        "size=\"161%\"",
        "size=\"12\"",
    ] {
        let p = problems(&with_style(&[&format!("<style select=\"preview\" {attr}/>")]));
        assert!(p.iter().any(|p| p.contains(attr)), "{attr}: {p:?}");
    }
    assert_eq!(
        vec!["<style>: @keyShadw is no colour".to_string()],
        problems(&with_style(&["<style select=\"key\" depth-color=\"@keyShadw\"/>"]))
    );
    let w = |s: &str| warnings(&with_style(&[s]));
    assert!(w("<style select=\"preview\" shape=\"bubble\" tail=\"false\" size=\"120%\" offset=\"-4dp\"/>").is_empty());
    let on_a_key = w("<style select=\"key\" shape=\"bubble\" tail=\"false\" size=\"120%\" offset=\"-4dp\"/>");
    assert_eq!(3, on_a_key.iter().filter(|x| x.contains("only the preview")).count(), "{on_a_key:?}");
    assert_eq!(1, on_a_key.iter().filter(|x| x.starts_with("size= in % is ignored")).count(), "{on_a_key:?}");
    let one = |v: Vec<String>, has: &str| assert!(v.len() == 1 && v[0].contains(has), "{has}: {v:?}");
    one(w("<style select=\"preview\" depth=\"2dp\"/>"), "only a key has a cap");
    one(w("<style select=\"key\" shape=\"path(M0 0 H1 V1 Z)\" radius=\"4dp\"/>"), "radius= does nothing");
    for shape in ["rect", "path(M0 0 H1 V1 Z)"] {
        one(w(&format!("<style select=\"preview\" shape=\"{shape}\" tail=\"true\"/>")), "only a bubble has a tail");
    }
    let faced = |widget: &str| {
        w(&format!("<style select=\"{widget}\" shape=\"path(M0 0 H1 V1 Z)\" inner-shadow=\"0 1dp 0 #40000000\"/>"))
    };
    for widget in ["keyboard", "bar", "candidate", "handle", "panel"] {
        let faceless = faced(widget);
        let says = format!("on {widget} does nothing: only a key, a popup, the preview and a menu have a face drawn");
        assert_eq!(2, faceless.iter().filter(|x| x.contains(&says)).count(), "{widget}: {faceless:?}");
    }
    for widget in ["key", "popup", "preview", "menu"] {
        assert!(faced(widget).is_empty(), "{widget}");
    }
    // the key's sp size a % size would knock out is kept
    let sized = Rc::new(ok(theme_plain(&with_style(&[
        "<style select=\"key\" size=\"14sp\"/><style select=\"preview, key.letter\" size=\"120%\"/>",
    ]))));
    assert_eq!(None, get(&sized.styles.last().unwrap().values, "size"), "dropped");
    let sized_a = Cascade::new(sized.clone(), &Set::new()).of(&letter_a());
    assert_eq!(Some(Value::Number(14.0)), get(&sized_a, "size"), "the key's sp kept");
    let t = Rc::new(ok(theme_plain(&with_style(&[
        "<style select=\"key\" depth=\"3dp\"/><style select=\"key.letter\" fill=\"linear(90deg, @key 0%, @altKey 100%)\"/>",
    ]))));
    let v = Cascade::new(t.clone(), &Set::new()).of(&letter_a());
    let letter = KeyLook { v: &v, theme: &t };
    assert_eq!(3.0, letter.depth());
    assert_eq!(Argb(0x40000000), letter.depth_color(), "a gradient: a translucent black");
    let untouched = Rc::new(ok(theme_plain(&material_light_source())));
    let pv = Cascade::new(untouched.clone(), &Set::new()).of(&letter_a());
    let plain = KeyLook { v: &pv, theme: &untouched };
    assert_eq!(0.0, plain.depth());
    assert!(plain.path().is_none());
    assert!(plain.inner_shadow().is_none());
    assert_eq!(1.0, plain.size());
    assert_eq!(0.0, plain.offset());
    assert!(plain.tail());
    let key_fill = match plain.fill() {
        Some(Fill::Solid(c)) => c.clone(),
        f => panic!("{f:?}"),
    };
    assert_eq!(
        t.color(&ColorExpr::Fn { name: "darker".into(), args: vec![key_fill], percent: 20.0 }),
        plain.depth_color(),
        "the fill's 20% darker"
    );
}

fn q(part: &str) -> Target {
    Target {
        widget: "key".into(),
        board: Some("qwerty".into()),
        key: Some("q".into()),
        classes: ["letter".to_string()].into(),
        part: Some(part.into()),
        ..Default::default()
    }
}

#[test]
fn the_text_on_a_key_reads() {
    let fonts = material_light_source().replace("</colors>", "</colors>\n<font name=\"kai\" src=\"kai.ttf\"/>");
    let read =
        |attr: &str| last_values(&fonts.replace("</theme>", &format!("<style select=\"key\" {attr}/>\n</theme>")));
    let at = |attr: &str, k: &str| get(&read(attr), k);
    for a in ["center", "top-left", "top-center"] {
        assert_eq!(Some(Value::Word(a.into())), at(&format!("align=\"{a}\""), "align"));
    }
    assert_eq!(Some(Value::Number(0.1)), at("letter-spacing=\"0.1em\"", "letter-spacing"));
    assert_eq!(Some(Value::Number(-0.1)), at("letter-spacing=\"-0.1em\"", "letter-spacing"));
    assert_eq!(Some(Value::Number(0.5)), at("letter-spacing=\"0.5em\"", "letter-spacing"));
    assert_eq!(
        Some(Value::OfBorder(Border { width: 1.5, color: color("#000000") })),
        at("stroke=\"1.5dp #000000\"", "stroke")
    );
    assert_eq!(
        Some(Value::OfBorder(Border { width: 3.0, color: color("@keyText") })),
        at("stroke=\"3dp @keyText\"", "stroke")
    );
    assert_eq!(
        Some(Value::OfShadow(Shadow { dx: 0.0, dy: 1.0, blur: 2.0, color: color("#80000000") })),
        at("text-shadow=\"0 1dp 2dp #80000000\"", "text-shadow")
    );
    assert_eq!(Some(Value::OfShadow(Shadow::NONE)), at("text-shadow=\"none\"", "text-shadow"));
    assert_eq!(Some(Value::Word("kai".into())), at("font-han=\"kai\"", "font-han"));
    assert_eq!(Some(Value::Word("system".into())), at("font-latin=\"system\"", "font-latin"));
    let shown = |s: Shown| Some(Value::OfShown(s));
    assert_eq!(shown(Shown::ImeName), at("space-content=\"ime-name\"", "space-content"));
    assert_eq!(shown(Shown::None), at("space-content=\"none\"", "space-content"));
    assert_eq!(shown(Shown::Text("空格".into())), at("space-content=\"text(空格)\"", "space-content"));
    assert_eq!(shown(Shown::Icon("space".into())), at("space-content=\"icon(space)\"", "space-content"));
    for action in values::RETURN_ACTIONS {
        let k = format!("return-icon-{action}");
        assert_eq!(shown(Shown::Text("发送".into())), at(&format!("{k}=\"text(发送)\""), &k));
        assert_eq!(shown(Shown::Icon("send".into())), at(&format!("{k}=\"icon(send)\""), &k));
    }
    let t = Rc::new(ok(theme_plain(&with_style(&["<style select=\"key\" stroke=\"1dp #000000\" hidden=\"true\"/>"]))));
    let c = Cascade::new(t.clone(), &Set::new());
    let (mark, label, hint) = (c.of(&q("mark")), c.of(&q("label")), c.of(&q("hint")));
    assert_eq!(Some(Border { width: 1.0, color: color("#000000") }), TextLook::new(&mark, &t).stroke());
    assert!(TextLook::new(&label, &t).hidden());
    assert!(!TextLook::new(&hint, &t).hidden());
    let own = Rc::new(ok(theme_plain(&with_style(&["<style select=\"key hint\" hidden=\"true\"/>"]))));
    let own_hint = Cascade::new(own.clone(), &Set::new()).of(&q("hint"));
    assert!(TextLook::new(&own_hint, &own).hidden());
    let ml = material_light();
    let nv = Cascade::new(ml.clone(), &Set::new()).of(&q("label"));
    let none = TextLook::new(&nv, &ml);
    assert_eq!(values::CENTER, none.align());
    assert_eq!(0.0, none.letter_spacing());
    assert_eq!(None, none.font_han());
    assert_eq!(None, none.font_latin());
    assert_eq!(None, none.stroke());
    assert_eq!(None, none.text_shadow());
    assert_eq!(None, none.space_content());
    assert_eq!(None, none.return_icon("send"));
    for attr in [
        "align=\"middle\"",
        "align=\"top-right\"",
        "letter-spacing=\"0.6em\"",
        "letter-spacing=\"-0.2em\"",
        "letter-spacing=\"0.1\"",
        "letter-spacing=\"1px\"",
        "stroke=\"4dp #000000\"",
        "stroke=\"none\"",
        "stroke=\"1dp\"",
        "stroke=\"1dp nonsense\"",
        "text-shadow=\"0 1dp 2dp\"",
        "text-shadow=\"0 17dp 0 #000000\"",
        "text-shadow=\"0 1dp -2dp #000000\"",
        "space-content=\"text()\"",
        &format!("space-content=\"text({})\"", "x".repeat(33)),
        "space-content=\"icon(Send)\"",
        "space-content=\"send\"",
        "return-icon-send=\"none\"",
        "return-icon-done=\"ime-name\"",
        "font-han=\"1kai\"",
    ] {
        let p = problems(
            &fonts.replace("</theme>", &format!("<style select=\"key\" color=\"#000000\" {attr}/>\n</theme>")),
        );
        assert!(p.len() == 1 && p[0].contains("is not a value of"), "{attr}: {p:?}");
    }
    let problem = |s: &str| problems(&with_style(&[s]));
    assert!(
        problem("<style select=\"key\" return-icon-previous=\"icon(send)\"/>")
            .iter()
            .any(|p| p.contains("unknown attribute return-icon-previous="))
    );
    for font in ["font-han", "font-latin"] {
        let p = problem(&format!("<style select=\"key\" {font}=\"fancy\"/>"));
        assert!(p.len() == 1 && p[0].contains(&format!("{font}=\"fancy\" is no <font>")), "{p:?}");
    }
    assert_eq!(Some(Value::Number(0.0)), at("letter-spacing=\"-0em\"", "letter-spacing"));
    let all = icons::RETURN
        .iter()
        .chain(&icons::KEYS)
        .chain(&[icons::SHORT_TEXT])
        .chain(&icons::COMMANDS)
        .chain(&icons::TOOLBAR)
        .chain(&icons::PANEL);
    for name in all {
        assert_eq!(
            shown(Shown::Icon(name.to_string())),
            at(&format!("space-content=\"icon({name})\""), "space-content")
        );
    }
    assert_eq!(
        vec![
            "<style>: return-icon-send=\"icon(rocket)\" is no icon of the app's nor an <icon> of the theme's"
                .to_string()
        ],
        problem("<style select=\"key\" return-icon-send=\"icon(rocket)\"/>")
    );
    let elsewhere = warnings(&with_style(&[
        "<style select=\"key mark, */enter label\" align=\"top-left\" space-content=\"none\" return-icon-go=\"text(Go)\"/>",
    ]));
    assert_eq!(
        vec![
            "align= on a key's mark does nothing: it is read from its label",
            "space-content= on a key's mark does nothing: it is read from its label",
            "return-icon-go= on a key's mark does nothing: it is read from its icon",
            "return-icon-go= on a key's label does nothing: it is read from its icon",
        ],
        elsewhere
    );
    assert!(
        warnings(&with_style(&[
            "<style select=\"key label\" align=\"top-left\"/><style select=\"*/enter icon\" return-icon-go=\"text(Go)\"/>"
        ]))
        .is_empty()
    );
}

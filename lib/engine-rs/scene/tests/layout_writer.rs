//! A layout as the maker saves it and the app exports it: its canonical text, and what is read back of it.
mod common;

use common::{forms, material_light, ok};
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::layout::model::{Cell, Layout, Part};
use youmo_scene::layout::{reader, writer};
use youmo_scene::scene_text;

fn data(name: &str) -> String {
    let src = format!("{}/../../keyboard-scene/src", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(format!("{src}/commonTest/data/{name}"))
        .or_else(|_| std::fs::read_to_string(format!("{src}/commonMain/layouts/{name}")))
        .expect(name)
}

fn written(source: &str) -> String {
    writer::write(&reader::layout(source).or_null().expect("reads"))
}

#[test]
fn the_canonical_text_is_the_snapshots() {
    for name in ["layout-every", "k18"] {
        let held = concat!(env!("CARGO_MANIFEST_DIR"), "/../../keyboard-scene/src/commonTest/data/writer");
        youmo_golden::hold_bytes(format!("{held}/{name}.layout"), written(&data(&format!("{name}.xml"))).as_bytes());
    }
}

#[test]
fn every_built_in_layout_rewrites_to_itself() {
    for (name, source) in youmo_scene::built_in::LAYOUTS {
        // fragments (grouped-bottom) are not keyboards of their own
        let Some(layout) = reader::layout(source).or_null() else { continue };
        let text = writer::write(&layout);
        assert_eq!(text, written(&text), "{name}");
    }
}

/// A board of `family` with one row of `cells`.
fn one_row(family: &str, cells: &str) -> String {
    let ns = reader::NAMESPACE;
    format!("<keyboard xmlns=\"{ns}\" id=\"t\" name=\"t\" family=\"{family}\"><row>{cells}</row></keyboard>")
}

#[test]
fn every_built_in_layout_written_draws_as_its_file() {
    // a key's line is where it was written: not the layout
    let drawn = |l: &Layout, board: &str, form: &youmo_scene::engine::env::Env| {
        let env = forms::env(board, form);
        let b = SceneBuilder::new(material_light(), &env, &FixedMeasurer, &Material, None);
        let text = scene_text::of(&ok(b.build(l, &forms::fragments())));
        let at = |w: &str| w.strip_prefix("line=").is_some_and(|n| n.parse::<i32>().is_ok());
        text.split(' ').filter(|w| !at(w)).collect::<Vec<_>>().join(" ")
    };
    for (name, source) in youmo_scene::built_in::LAYOUTS {
        let Some(file) = reader::layout(source).or_null() else { continue };
        let again = ok(reader::layout(&writer::write(&file)));
        for (form, env) in forms::all() {
            assert_eq!(drawn(&file, name, &env), drawn(&again, name, &env), "{name} {form}");
        }
    }
}

// a control in a name (pasted on the maker's page), as the reader drops one
#[test]
fn a_character_xml_has_none_for_is_left_out() {
    let named = Layout { name: "26\u{1}键\u{FFFE}".into(), ..ok(reader::layout(&data("qwerty.xml"))) };
    let text = writer::write(&named);
    assert!(!text.contains(['\u{1}', '\u{FFFE}']));
    assert_eq!("26键", ok(reader::layout(&text)).name);
}

#[test]
fn a_scroll_slots_look_is_written_where_it_is_not_a_columns_own() {
    let slot = |attrs: &str| {
        let cells = format!("<slot kind=\"scroll\" list=\"number\"{attrs}/><key id=\"a\" label=\"a\"/>");
        let text = written(&one_row("number", &cells));
        text.lines().find(|l| l.contains("<slot")).expect("a slot").trim().to_string()
    };
    assert_eq!("<slot kind=\"scroll\" list=\"number\"/>", slot(" look=\"function\" face=\"keep\""));
    let other = "<slot kind=\"scroll\" list=\"number\" face=\"default\" look=\"letter\"/>";
    assert_eq!(other, slot(" look=\"letter\" face=\"default\""));
}

#[test]
fn a_gaps_look_is_not_written() {
    let gap = "<gap width=\"1\" look=\"function\" class=\"blank\"/><key id=\"a\" label=\"a\"/>";
    let text = written(&one_row("symbols", gap));
    assert!(!text.contains("look=") && !text.contains("class=") && text.contains("<gap/>"), "{text}");
}

// bare, fn/a/b would read back as the character key a/b
#[test]
fn a_function_keys_name_with_a_slash_is_written_whole() {
    let keys = "<key id=\"a\" label=\"a\" shortcut=\"fn/a/b\"/><key id=\"c\" label=\"c\" shortcut=\"comma\"/>";
    let text = written(&one_row("symbols", keys));
    assert!(text.contains("shortcut=\"fn/a/b\"") && text.contains("shortcut=\"comma\""), "{text}");
    let Some(Part::Row(row)) = ok(reader::layout(&text)).parts.into_iter().next() else { panic!("{text}") };
    let name = |c: &Cell| if let Cell::Key(k) = c { k.attrs.shortcut.clone() } else { None };
    let names: Vec<_> = row.cells.iter().filter_map(name).collect();
    assert_eq!(["fn/a/b", "fn/comma"], names.as_slice());
}

#[test]
fn a_number_is_written_without_an_exponent() {
    for (v, s) in [
        (0.0001, "0.0001"),
        (1e-7, "0.0000001"),
        (0.000012345, "0.000012345"),
        (-0.0005, "-0.0005"),
        (-1e-7, "-0.0000001"),
        (-2.5e-6, "-0.0000025"),
        (0.5, "0.5"),
        (1.25, "1.25"),
        (12345678.9, "12345678.9"),
        (3.0, "3"),
    ] {
        assert_eq!(s, writer::number(v), "{v}");
        assert_eq!(v, s.parse::<f64>().expect("a number"));
    }
    let mut w = 0.0001;
    while w < 20.0 {
        let s = writer::number(w);
        assert!(s.chars().all(|c| c.is_ascii_digit() || c == '.'), "{s}");
        assert_eq!(w, s.parse::<f64>().expect("a number"));
        w *= 1.37;
    }
}

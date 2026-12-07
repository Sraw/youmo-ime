//! Kotlin LayoutWriterTest: the written layout text, byte for byte the Kotlin writer's.
use youmo_scene::layout::{reader, writer};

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
        assert_eq!(data(&format!("writer/{name}.layout")), written(&data(&format!("{name}.xml"))), "{name}");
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

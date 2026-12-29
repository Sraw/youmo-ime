//! What the app's boards do with a key held or swiped, made of the built-in layouts: a line a key, so that a layout's
//! change is seen here for every key it changes.
use std::fmt::Write;
use youmo_scene::layout::key_data::{self, Held};

fn keys(out: &mut String, board: &str, named: &[(String, Held)]) {
    let mut keys: Vec<_> = named.iter().collect();
    keys.sort_by(|a, b| a.0.cmp(&b.0));
    for (key, held) in keys {
        writeln!(out, "{board}\t{key}\t{held:?}").unwrap();
    }
}

#[test]
fn the_built_in_boards_hold_what_they_held() {
    let mut out = String::new();
    for (id, b) in key_data::built_in_boards() {
        writeln!(out, "{id}\tpopups {}\tplaces {:?}", b.popups, b.places).unwrap();
        keys(&mut out, id, &b.named);
        keys(&mut out, &format!("{id} unnamed"), &b.unnamed);
    }
    youmo_golden::hold(concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/keys/built-in-boards.tsv"), &out);
}

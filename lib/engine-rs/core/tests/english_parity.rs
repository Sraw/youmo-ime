// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin engine's English over a small made-up `english.data` (`parity/english/`, recorded by ime-eval's
//! EnglishParityTest), held to the Rust engine's byte for byte.

use std::path::PathBuf;
use youmo_engine::english::{EnglishData, dump};

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/english").join(name)
}

fn check(dump_name: &str) {
    let buf = std::fs::read(parity("fixture.data")).expect("parity/english/fixture.data");
    let data = EnglishData::open(&buf, true).expect("the fixture opens, checksums and all");
    assert!(data.key_error().is_none());
    let expected = std::fs::read_to_string(parity(dump_name)).expect(dump_name);
    // the script back: inputs and the settings between them
    let inputs: Vec<&str> =
        expected.lines().filter_map(|l| l.strip_prefix('#').or_else(|| l.starts_with('@').then_some(l))).collect();
    let mut actual = String::new();
    dump::run(&data, &inputs, &mut actual);
    // the first line that differs, not the whole file
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{dump_name} line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "{dump_name}: lines");
    assert!(expected.lines().count() > 1000, "{dump_name}: too few lines to say much");
}

#[test]
fn reads_typed_keys_as_kotlin() {
    check("typed.tsv");
}

#[test]
fn reads_the_nine_keys_as_kotlin() {
    check("nine-keys.tsv");
}

#[test]
fn reads_glides_as_kotlin() {
    check("glide.tsv");
}

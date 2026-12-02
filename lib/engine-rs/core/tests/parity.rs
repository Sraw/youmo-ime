// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin decoder's candidates over a small made-up dictionary (`parity/`, recorded by ime-eval's
//! RustParityTest), held to the Rust decoder's byte for byte.

use std::path::PathBuf;
use youmo_engine::{PinyinData, dump};

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
}

fn check(dump_name: &str, typos: bool) {
    let buf = std::fs::read(parity("fixture.data")).expect("parity/fixture.data");
    let data = PinyinData::open(&buf, true).expect("the fixture opens, checksums and all");
    let expected = std::fs::read_to_string(parity(dump_name)).expect(dump_name);
    // the script back: inputs and the settings between them
    let inputs: Vec<&str> =
        expected.lines().filter_map(|l| l.strip_prefix('#').or_else(|| l.starts_with('@').then_some(l))).collect();
    let mut actual = String::new();
    dump::run(&data, &inputs, typos, &mut actual);
    // the first line that differs, not the whole file
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{dump_name} line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "{dump_name}: lines");
    assert!(expected.lines().count() > 1000, "{dump_name}: too few lines to say much");
}

#[test]
fn decodes_as_kotlin_with_typos() {
    check("typos.tsv", true);
}

#[test]
fn decodes_as_kotlin_without_typos() {
    check("no-typos.tsv", false);
}

#[test]
fn decodes_as_kotlin_on_every_feature() {
    check("features.tsv", true);
}

#[test]
fn decodes_as_kotlin_in_every_shuangpin_scheme() {
    check("shuangpin.tsv", true);
}

#[test]
fn decodes_as_kotlin_on_grouped_keys() {
    check("keyed.tsv", true);
}

#[test]
fn decodes_as_kotlin_in_shuangpin_on_grouped_keys() {
    check("grouped-shuangpin.tsv", true);
}

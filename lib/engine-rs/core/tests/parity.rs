// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin decoder's candidates over a small made-up dictionary (`parity/`, recorded by ime-eval's
//! RustParityTest), held to the Rust decoder's byte for byte.

use std::path::PathBuf;
use youmo_engine::data::NO_WORD;
use youmo_engine::{Decoder, PinyinData, PinyinSegmenter, dump};

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
}

fn check(dump_name: &str, typos: bool) {
    let buf = std::fs::read(parity("fixture.data")).expect("parity/fixture.data");
    let data = PinyinData::open(&buf, true).expect("the fixture opens, checksums and all");
    let expected = std::fs::read_to_string(parity(dump_name)).expect(dump_name);
    let segmenter = PinyinSegmenter::with_typos(typos);
    let mut decoder = Decoder::new(&data);
    let mut actual = String::new();
    for input in expected.lines().filter_map(|l| l.strip_prefix('#')) {
        dump::write(&mut actual, input, &decoder.decode(&segmenter.segment(input), NO_WORD, NO_WORD));
    }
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

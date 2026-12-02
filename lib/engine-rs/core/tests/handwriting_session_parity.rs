// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin HandwritingSession's steps, alone and under an InkOver (`parity/handwriting-session/`, recorded by
//! ime-eval's HandwritingSessionParityTest over the handwriting goldens' made-up data, the recognizer's readings
//! made up), held to the Rust session's byte for byte.

use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::handwriting::session_dump;

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
}

/// The script back from a dump: settings and questions as they are, actions without their `>`.
fn script(dump: &str) -> String {
    let lines: Vec<&str> =
        dump.lines().filter_map(|l| l.strip_prefix('>').or_else(|| l.starts_with(['@', '?']).then_some(l))).collect();
    lines.join("\n")
}

fn check(name: &str) {
    let pinyin = std::fs::read(parity("handwriting/pinyin.data")).expect("parity/handwriting/pinyin.data");
    let data = PinyinData::open(&pinyin, true).expect("the data opens");
    let file = format!("handwriting-session/{name}.tsv");
    let expected = std::fs::read_to_string(parity(&file)).expect(&file);
    let mut actual = String::new();
    session_dump::run(&data, &script(&expected), &mut actual);
    // the first line that differs, not the whole file
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{file} line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "{file}: lines");
    assert!(expected.lines().count() > 1000, "{file}: too few lines to say much");
}

#[test]
fn writes_as_kotlin_alone() {
    check("alone");
}

#[test]
fn writes_as_kotlin_under_ink_over() {
    check("over");
}

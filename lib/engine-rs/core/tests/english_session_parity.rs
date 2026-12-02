// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin English session driven by scripts over the made-up `english.data` (`parity/english-session/`,
//! recorded by ime-eval's EnglishSessionParityTest), held to the Rust session's byte for byte.

use std::path::PathBuf;
use youmo_engine::english::{EnglishData, session_dump};

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
}

fn check(name: &str) {
    let buf = std::fs::read(parity("english/fixture.data")).expect("parity/english/fixture.data");
    let data = EnglishData::open(&buf, true).expect("the fixture opens, checksums and all");
    let expected = std::fs::read_to_string(parity("english-session").join(name)).expect(name);
    // the script back: settings, questions and actions
    let script: String = expected
        .lines()
        .filter(|l| l.starts_with(['@', '?', '>']))
        .map(|l| format!("{}\n", l.strip_prefix('>').unwrap_or(l)))
        .collect();
    let mut actual = String::new();
    session_dump::run(&data, &script, &mut actual);
    // the first line that differs, not the whole file
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{name} line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "{name}: lines");
    assert!(expected.lines().count() > 1000, "{name}: too few lines to say much");
}

#[test]
fn takes_the_rules_one_at_a_time_as_kotlin() {
    check("curated.tsv");
}

#[test]
fn types_as_kotlin() {
    check("typing.tsv");
}

#[test]
fn types_on_the_nine_keys_as_kotlin() {
    check("nine-keys.tsv");
}

#[test]
fn glides_as_kotlin() {
    check("glide.tsv");
}

#[test]
fn learns_the_users_words_as_kotlin() {
    check("learning.tsv");
}

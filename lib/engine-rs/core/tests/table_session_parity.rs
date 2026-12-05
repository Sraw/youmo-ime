// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin table session's every snapshot and answer over scripts of a typist on the made-up tables of
//! `parity/table/` (`parity/table-session/`, recorded by ime-eval's TableSessionParityTest with the decoder's fixture
//! as the word model and pinyin), held to the Rust session's byte for byte.

use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::data::CodeTable;
use youmo_engine::table::TableDictionary;
use youmo_engine::table_session_dump;

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
}

fn check(kind: &str) {
    let pinyin = std::fs::read(parity("fixture.data")).expect("parity/fixture.data");
    let data = PinyinData::open(&pinyin, true).expect("the fixture opens");
    let buf = std::fs::read(parity(&format!("table/{kind}.data"))).expect(kind);
    let table =
        TableDictionary::new(CodeTable::open(&buf, true).expect("the table opens, checksums and all")).expect(kind);
    let name = format!("table-session/{kind}.tsv");
    let expected = std::fs::read_to_string(parity(&name)).expect(&name);
    // the script back: settings, questions and actions
    let script: String = expected
        .lines()
        .filter_map(|l| match l.as_bytes().first() {
            Some(b'@' | b'?') => Some(l),
            Some(b'>') => Some(&l[1..]),
            _ => None,
        })
        .flat_map(|l| [l, "\n"])
        .collect();
    let mut actual = String::new();
    table_session_dump::run(std::rc::Rc::new(table), &data, &script, &mut actual);
    // the first line that differs, not the whole file
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{name} line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "{name}: lines");
    assert!(expected.lines().count() > 1000, "{name}: too few lines to say much");
}

#[test]
fn types_as_kotlin_in_wubi() {
    check("wubi");
}

#[test]
fn types_as_kotlin_in_cangjie() {
    check("cangjie");
}

#[test]
fn types_as_kotlin_in_erbi() {
    check("erbi");
}

#[test]
fn types_as_kotlin_in_ziranma() {
    check("zrm");
}

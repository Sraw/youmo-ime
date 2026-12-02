// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin table session's candidates and slips over small made-up tables (`parity/table/`, recorded by
//! ime-eval's TableParityTest with the decoder's fixture as the word model), held to the Rust lookup's byte for byte.

use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::data::{CodeTable, WordIndex};
use youmo_engine::lattice::{ModelScores, TextWords};
use youmo_engine::table::TableDictionary;
use youmo_engine::table_dump;

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
}

fn check(kind: &str) {
    let pinyin = std::fs::read(parity("fixture.data")).expect("parity/fixture.data");
    let data = PinyinData::open(&pinyin, true).expect("the fixture opens");
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let words = TextWords::new(&data.model, &index, ModelScores(&data.model));
    let buf = std::fs::read(parity(&format!("table/{kind}.data"))).expect(kind);
    let table =
        TableDictionary::new(CodeTable::open(&buf, true).expect("the table opens, checksums and all")).expect(kind);
    let name = format!("table/{kind}.tsv");
    let expected = std::fs::read_to_string(parity(&name)).expect(&name);
    // the script back: codes and the settings between them
    let script: Vec<&str> =
        expected.lines().filter_map(|l| l.strip_prefix('#').or_else(|| l.starts_with('@').then_some(l))).collect();
    let mut actual = String::new();
    table_dump::run(&table, Some(&words), &script, &mut actual);
    // the first line that differs, not the whole file
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{name} line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "{name}: lines");
    assert!(expected.lines().count() > 1000, "{name}: too few lines to say much");
}

#[test]
fn ranks_as_kotlin_in_wubi() {
    check("wubi");
}

#[test]
fn ranks_as_kotlin_in_cangjie() {
    check("cangjie");
}

#[test]
fn ranks_as_kotlin_in_erbi() {
    check("erbi");
}

#[test]
fn ranks_as_kotlin_in_ziranma() {
    check("zrm");
}

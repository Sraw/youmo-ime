// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin engine's readings (candidates' pinyin and zhuyin, character and word cards, tones) over small made-up
//! files (`parity/reading/`, recorded by ime-eval's ReadingParityTest), held to the Rust port's byte for byte.

use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::data::{CharInfo, CodeTable, WordIndex};
use youmo_engine::reading::dump::ReadingDump;
use youmo_engine::stroke::Strokes;

fn read(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/reading").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn check(dump_name: &str, at_least: usize) {
    let (data_buf, info_buf, stroke_buf) = (read("pinyin.data"), read("charinfo.data"), read("stroke.data"));
    let data = PinyinData::open(&data_buf, true).expect("the fixture opens, checksums and all");
    let info = CharInfo::open(&info_buf, true).expect("charinfo.data opens");
    let table = CodeTable::open(&stroke_buf, true).expect("stroke.data opens");
    let strokes = Strokes::new(table, Box::new(|_| 0.0)).expect("the strokes");
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let expected = String::from_utf8(read(dump_name)).expect("UTF-8");
    // the script back: inputs and the settings between them
    let script: Vec<&str> =
        expected.lines().filter_map(|l| l.strip_prefix('#').or_else(|| l.starts_with('@').then_some(l))).collect();
    let mut actual = String::new();
    ReadingDump::new(&data, &index, &info, Some(&strokes)).run(&script.join("\n"), &mut actual);
    // the first line that differs, not the whole file
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{dump_name} line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "{dump_name}: lines");
    assert!(expected.lines().count() > at_least, "{dump_name}: too few lines to say much");
}

#[test]
fn reads_candidates_as_kotlin() {
    check("readings.tsv", 10000);
}

#[test]
fn makes_cards_as_kotlin() {
    check("cards.tsv", 5000);
}

#[test]
fn knows_tones_and_examples_as_kotlin() {
    check("tones.tsv", 2000);
}

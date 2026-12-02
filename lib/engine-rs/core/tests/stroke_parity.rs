// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin engine's 笔画 lists over a small made-up `stroke.data` (`parity/stroke/`, recorded by ime-eval's
//! StrokeParityTest), held to the Rust port's byte for byte.

use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::data::{CharInfo, CodeTable, WordIndex};
use youmo_engine::stroke::dump::{StrokeParts, char_score, run};
use youmo_engine::stroke::{StrokeWords, Strokes};

fn read(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/stroke").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn check(dump_name: &str) {
    let (data_buf, table_buf, info_buf) = (read("pinyin.data"), read("stroke.data"), read("charinfo.data"));
    let data = PinyinData::open(&data_buf, true).expect("the fixture opens, checksums and all");
    let char_info = CharInfo::open(&info_buf, true).expect("charinfo.data opens");
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let table = CodeTable::open(&table_buf, true).expect("stroke.data opens");
    let strokes = Strokes::new(table, char_score(&data, &index)).expect("a table of strokes");
    let words = StrokeWords::of(&strokes, &data, &index);
    let parts =
        StrokeParts { data: &data, index: &index, strokes: &strokes, words: &words, char_info: Some(&char_info) };
    let expected = String::from_utf8(read(dump_name)).expect("UTF-8");
    // the script back: inputs and the settings between them
    let script: Vec<&str> =
        expected.lines().filter_map(|l| l.strip_prefix('#').or_else(|| l.starts_with('@').then_some(l))).collect();
    let mut actual = String::new();
    run(&parts, &script, &mut actual).expect("the script runs");
    // the first line that differs, not the whole file
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{dump_name} line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "{dump_name}: lines");
    assert!(expected.lines().count() > 1000, "{dump_name}: too few lines to say much");
}

#[test]
fn ranks_a_sessions_characters_as_kotlin() {
    check("session.tsv");
}

#[test]
fn ranks_a_sessions_words_as_kotlin() {
    check("words.tsv");
}

#[test]
fn looks_up_as_kotlin() {
    check("lookup.tsv");
}

#[test]
fn filters_another_lists_as_kotlin() {
    check("filter.tsv");
}

#[test]
fn indexes_as_kotlin() {
    check("index.tsv");
}

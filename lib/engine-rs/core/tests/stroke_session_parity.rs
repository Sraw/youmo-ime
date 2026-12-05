// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin 笔画 sessions driven by scripts over parity/stroke's made-up data (`parity/stroke-session/`,
//! recorded by ime-eval's StrokeSessionParityTest), held to the Rust port's byte for byte.

use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::data::{CharInfo, CodeTable, WordIndex};
use youmo_engine::lattice::{ModelScores, TextWords};
use youmo_engine::stroke::dump::char_score;
use youmo_engine::stroke::session_dump::{StrokeSessionData, run};
use youmo_engine::stroke::{StrokeIndex, StrokeWords, Strokes};

fn read(dir: &str, name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(dir).join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn check(dump_name: &str) {
    let (data_buf, table_buf, info_buf) =
        (read("stroke", "pinyin.data"), read("stroke", "stroke.data"), read("stroke", "charinfo.data"));
    let data = PinyinData::open(&data_buf, true).expect("the fixture opens, checksums and all");
    let char_info = CharInfo::open(&info_buf, true).expect("charinfo.data opens");
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let table = CodeTable::open(&table_buf, true).expect("stroke.data opens");
    let strokes = Strokes::new(table, char_score(&data, &index)).expect("a table of strokes");
    let words = StrokeWords::of(&strokes, &data, &index);
    let text_words = TextWords::new(&data.model, &index, ModelScores(&data.model));
    let (with_mainland, without) = (StrokeIndex::new(&strokes, &char_info), StrokeIndex::new(&strokes, &()));
    let d = StrokeSessionData {
        data: &data,
        index: &index,
        strokes: &strokes,
        words: std::rc::Rc::new(words),
        text_words: &text_words,
        with_mainland: std::rc::Rc::new(with_mainland),
        without: std::rc::Rc::new(without),
        char_info: Some(&char_info),
    };
    let expected = String::from_utf8(read("stroke-session", dump_name)).expect("UTF-8");
    // the script back: settings, questions and actions
    let script: Vec<&str> = expected
        .lines()
        .filter_map(|l| l.strip_prefix('>').or_else(|| (l.starts_with('@') || l.starts_with('?')).then_some(l)))
        .collect();
    let mut actual = String::new();
    run(&d, &script.join("\n"), &mut actual);
    // the first line that differs, not the whole file
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{dump_name} line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "{dump_name}: lines");
    assert!(expected.lines().count() > 1000, "{dump_name}: too few lines to say much");
}

#[test]
fn types_strokes_as_kotlin() {
    check("session.tsv");
}

#[test]
fn filters_by_strokes_as_kotlin() {
    check("filter.tsv");
}

#[test]
fn looks_up_by_strokes_as_kotlin() {
    check("lookup.tsv");
}

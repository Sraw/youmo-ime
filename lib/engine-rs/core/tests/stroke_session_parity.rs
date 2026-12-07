// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin 笔画 sessions driven by scripts over parity/stroke's made-up data (`parity/stroke-session/`,
//! recorded by ime-eval's StrokeSessionParityTest), held to the Rust port's byte for byte.

use std::path::PathBuf;
use std::time::{Duration, Instant};
use youmo_engine::PinyinData;
use youmo_engine::data::{CharInfo, CodeTable, WordIndex};
use youmo_engine::lattice::{ModelScores, TextWords};
use youmo_engine::stroke::char_score;
use youmo_engine::stroke::session_dump::{StrokeSessionData, run};
use youmo_engine::stroke::{StrokeIndex, StrokeWords, Strokes};

fn read(dir: &str, name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(dir).join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn check(dump_name: &str) {
    let expected = String::from_utf8(read("stroke-session", dump_name)).expect("UTF-8");
    // the script back: settings, questions and actions
    let script: Vec<&str> = expected
        .lines()
        .filter_map(|l| l.strip_prefix('>').or_else(|| (l.starts_with('@') || l.starts_with('?')).then_some(l)))
        .collect();
    let actual = running(&script.join("\n"));
    // the first line that differs, not the whole file
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{dump_name} line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "{dump_name}: lines");
    assert!(expected.lines().count() > 1000, "{dump_name}: too few lines to say much");
}

fn running(script: &str) -> String {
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
    let mut actual = String::new();
    run(&d, script, &mut actual);
    actual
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

// a count the door passes on as given: all there are, without a step per count; one past an Int answers in both runs
// alike, checked for no panic only (no golden holds what it answers)
#[test]
fn a_huge_count_is_all_there_are_and_a_wrapping_one_no_panic() {
    for name in ["filter.tsv", "lookup.tsv"] {
        let expected = String::from_utf8(read("stroke-session", name)).expect("UTF-8");
        let script = |count: &str| -> String {
            let mut out = Vec::new();
            for l in expected.lines() {
                if let Some(q) = l.strip_prefix("?cand\t") {
                    let from = q.split('\t').next().expect("from");
                    out.push(format!("?cand\t{from}\t{count}"));
                    out.push(format!("?cand\t1\t{}", i32::MAX));
                } else if let Some(a) = l.strip_prefix('>') {
                    out.push(a.to_string());
                } else if l.starts_with(['@', '?']) {
                    out.push(l.to_string());
                }
            }
            out.join("\n")
        };
        let huge = running(&script(&i32::MAX.to_string()));
        let many = running(&script("100000"));
        let same = |s: &str| s.replace(&format!("\t{}\n", i32::MAX), "\t100000\n");
        assert_eq!(same(&huge), same(&many), "{name}");
    }
}

// a from near i32::MIN walks none of the indexes below 0 to its first, where a step each took seconds a question on the
// key thread; asking it changes nothing after
#[test]
fn a_from_far_below_zero_is_answered_at_once() {
    let far = format!("?cand\t{}\t{}", i32::MIN, i32::MAX);
    for name in ["filter.tsv", "lookup.tsv"] {
        let expected = String::from_utf8(read("stroke-session", name)).expect("UTF-8");
        let mut script = Vec::new();
        for l in expected.lines() {
            if let Some(a) = l.strip_prefix('>') {
                script.push(a.to_string());
            } else if l.starts_with(['@', '?']) {
                script.push(l.to_string());
                if l.starts_with("?cand\t") {
                    script.push(far.clone());
                }
            }
        }
        let start = Instant::now();
        let actual = running(&script.join("\n"));
        let took = start.elapsed();
        // without the far questions and their answers, a line a candidate
        let mut asked_far = false;
        let rest: Vec<&str> = actual
            .lines()
            .filter(|l| {
                asked_far = *l == far || asked_far && l.starts_with("Q\t");
                !asked_far
            })
            .collect();
        assert_eq!(expected.lines().collect::<Vec<_>>(), rest, "{name}");
        // the walk it replaced took 89 s here: loose enough for a loaded box
        assert!(took < Duration::from_secs(10), "{name}: {took:?}");
    }
}

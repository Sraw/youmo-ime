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

/// Rust's alone, no golden: 符号候选 in a table, among the candidates and after a word the code put in by itself.
#[test]
fn a_symbol_named_follows_its_word_and_after_a_word_put_in_alone_leads_the_predictions() {
    let pinyin = std::fs::read(parity("fixture.data")).expect("parity/fixture.data");
    let data = PinyinData::open(&pinyin, true).expect("the fixture opens");
    let buf = std::fs::read(parity("table/wubi.data")).expect("wubi");
    let table =
        std::rc::Rc::new(TableDictionary::new(CodeTable::open(&buf, true).expect("the table opens")).expect("wubi"));
    let script = |symbols: &str| {
        format!(
            "@preset\tWUBI\n@im\twubi\n@opt\tpinyinKey=z\n@slips\toff\n@emoji\t亖=😀\n{symbols}@new\n\
             key\tk\nkey\tx\nkey\tr\nkey\tf\nselect\t0\n"
        )
    };
    let run = |script: &str| {
        let mut out = String::new();
        table_session_dump::run(table.clone(), &data, script, &mut out);
        out
    };
    let lists = |out: &str| -> Vec<String> {
        out.lines().filter(|l| l.starts_with("c\t")).map(|l| l[2..].to_string()).collect()
    };
    let on = run(&script("@symbols\t亖=+,＋\n"));
    let off = run(&script(""));
    let (on_lists, off_lists) = (lists(&on), lists(&off));
    // kx: after the first two, before the emoji
    assert_eq!(off_lists[1], "亖\t亨\t😀\t亞\t九也");
    assert_eq!(on_lists[1], "亖\t亨\t+\t＋\t😀");
    // kxrf puts 亖 in by itself: its symbols lead what follows, and a tap puts the symbol in its place as an emoji's does
    assert_eq!(off_lists[3], "😀");
    assert_eq!(on_lists[3], "+\t＋\t😀");
    let commits = |out: &str| -> Vec<String> {
        out.lines().filter(|l| l.starts_with("=\t") && !l.starts_with("=\t\t")).map(str::to_string).collect()
    };
    let (on_commits, off_commits) = (commits(&on), commits(&off));
    assert_eq!(on_commits.len(), 2, "{on}");
    assert!(on_commits[1].starts_with("=\t+\t"), "{on}");
    assert_eq!(on_commits[1].replacen('+', "😀", 1), off_commits[1]);
}

/// Rust's alone, no golden: an entry read ahead for its emoji names none when the first page will not show it.
#[test]
fn a_name_read_ahead_blocked_or_demoted_brings_no_emoji() {
    let pinyin = std::fs::read(parity("fixture.data")).expect("parity/fixture.data");
    let data = PinyinData::open(&pinyin, true).expect("the fixture opens");
    let buf = std::fs::read(parity("table/wubi.data")).expect("wubi");
    let table =
        std::rc::Rc::new(TableDictionary::new(CodeTable::open(&buf, true).expect("the table opens")).expect("wubi"));
    // k typed again after the action: 事, third, is read ahead of the emoji's place
    let again = |action: &str| -> String {
        let script = format!(
            "@preset\tWUBI\n@im\twubi\n@opt\tpinyinKey=z\n@slips\toff\n@emoji\t事=😀\n@new\nkey\tk\n{action}reset\nkey\tk\n"
        );
        let mut out = String::new();
        table_session_dump::run(table.clone(), &data, &script, &mut out);
        out.lines().filter(|l| l.starts_with("c\t")).map(|l| l[2..].to_string()).next_back().expect("k's list")
    };
    assert_eq!(again(""), "丈\t丟\t😀\t事\t龃");
    assert_eq!(again("block\t3\n"), "丈\t丟\t龃\t乧乧\t乗乩乞两");
    assert_eq!(again("demote\t3\n"), "丈\t丟\t龃\t乧乧\t乗乩乞两");
}

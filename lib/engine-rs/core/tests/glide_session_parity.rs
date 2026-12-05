// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin GlideSession's steps (`parity/glide-session/`, recorded by ime-eval's GlideSessionParityTest): pinyin
//! and 双拼 glides over the decoder's fixture, 五笔 and 仓颉 ones over the table goldens' tables, each over the same
//! stand-in input method, held to the Rust session's byte for byte.

use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::data::CodeTable;
use youmo_engine::glide::dump;
use youmo_engine::table::TableDictionary;

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
}

/// The script back from a dump: settings and questions as they are, actions without their `>`.
fn script(dump: &str) -> String {
    let lines: Vec<&str> =
        dump.lines().filter_map(|l| l.strip_prefix('>').or_else(|| l.starts_with(['@', '?']).then_some(l))).collect();
    lines.join("\n")
}

fn check(name: &str, table: Option<&str>) {
    let pinyin = std::fs::read(parity("fixture.data")).expect("parity/fixture.data");
    let data = PinyinData::open(&pinyin, true).expect("the fixture opens");
    let buf = table.map(|t| std::fs::read(parity(&format!("table/{t}.data"))).expect(t));
    let dictionary = buf
        .as_ref()
        .map(|b| TableDictionary::new(CodeTable::open(b, true).expect("the table opens")).expect("a table dictionary"));
    let file = format!("glide-session/{name}.tsv");
    let expected = std::fs::read_to_string(parity(&file)).expect(&file);
    let mut actual = String::new();
    dump::run(&data, dictionary.map(std::rc::Rc::new), table.unwrap_or(""), &script(&expected), &mut actual);
    // the first line that differs, not the whole file
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{file} line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "{file}: lines");
    assert!(expected.lines().count() > 1000, "{file}: too few lines to say much");
}

#[test]
fn glides_as_kotlin_in_pinyin() {
    check("pinyin", None);
}

#[test]
fn glides_as_kotlin_in_shuangpin() {
    check("shuangpin", None);
}

#[test]
fn glides_as_kotlin_in_wubi() {
    check("wubi", Some("wubi"));
}

#[test]
fn glides_as_kotlin_in_cangjie() {
    check("cangjie", Some("cangjie"));
}

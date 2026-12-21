// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the user model and the decoder over it make of made-up learning logs and scripts (`parity/user`), byte for
//! byte.

use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::data::WordIndex;
use youmo_engine::user::{DictionaryFile, dump};

const CASES: usize = 6;

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
}

#[test]
fn learning_is_used_as_recorded() {
    let buf = std::fs::read(parity("fixture.data")).expect("parity/fixture.data");
    let data = PinyinData::open(&buf, true).expect("the fixture opens");
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let merged_bytes = std::fs::read(parity("user/merged.ymd")).expect("parity/user/merged.ymd");
    let merged = DictionaryFile::open(&merged_bytes, true).expect("the merged dictionary opens");
    youmo_golden::each(0..CASES, |n| {
        let name = format!("user/case-{n}.tsv");
        let expected = std::fs::read_to_string(parity(&name)).expect(&name);
        let log = std::fs::read(parity(&format!("user/case-{n}.fxlr"))).expect("a log");
        let script: Vec<&str> = expected.lines().filter(|l| l.starts_with('#') || l.starts_with('@')).collect();
        let actual = dump::run(&data, &index, (n % 2 == 1).then_some(&merged), &log, &script);
        youmo_golden::hold(parity(&name), &actual);
    });
    youmo_golden::no_more(parity(&format!("user/case-{CASES}.tsv")));
}

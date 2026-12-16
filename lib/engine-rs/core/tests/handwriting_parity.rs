// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin engine's handwriting over a small made-up `pinyin.data` (`parity/handwriting/`, recorded by ime-eval's
//! HandwritingParityTest): the decoder's sentences for made-up recognizer readings, and the recognizers' inputs
//! for made-up ink, held to the Rust port's byte for byte.

use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::handwriting::dump::run;

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/handwriting").join(name)
}

fn read(name: &str) -> Vec<u8> {
    let path = parity(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn check(dump_name: &str) {
    let data_buf = read("pinyin.data");
    let data = PinyinData::open(&data_buf, true).expect("the fixture opens, checksums and all");
    let expected = String::from_utf8(read(dump_name)).expect("UTF-8");
    // the script back: inputs and the settings between them
    let script: Vec<&str> =
        expected.lines().filter_map(|l| l.strip_prefix('#').or_else(|| l.starts_with('@').then_some(l))).collect();
    let mut actual = String::new();
    run(&data, &script, &mut actual);
    youmo_golden::hold(parity(dump_name), &actual);
    assert!(expected.lines().count() > 1000, "{dump_name}: too few lines to say much");
}

#[test]
fn decodes_as_kotlin() {
    check("decode.tsv");
}

#[test]
fn decodes_with_user_words_as_kotlin() {
    check("user.tsv");
}

#[test]
fn makes_the_recognizers_inputs_as_kotlin() {
    check("ink.tsv");
}

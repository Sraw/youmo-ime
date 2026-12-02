// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin engine's phrase answers (拆字, custom phrases, common words, emoji, character info) over small
//! made-up files (`parity/phrase/`, recorded by ime-eval's PhraseParityTest), held to the Rust port's byte for byte.

use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::data::CharInfo;
use youmo_engine::phrase::dump::{PhraseData, PhraseDump, PhraseTexts};

fn read(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/phrase").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn text(name: &str) -> String {
    String::from_utf8(read(name)).expect("UTF-8")
}

fn check(dump_name: &str, at_least: usize) {
    let (data_buf, info_buf) = (read("pinyin.data"), read("charinfo.data"));
    let data = PinyinData::open(&data_buf, true).expect("the fixture opens, checksums and all");
    let char_info = CharInfo::open(&info_buf, true).expect("charinfo.data opens");
    let texts = PhraseTexts {
        chaizi: text("chaizi.txt"),
        emoji: text("emoji.txt"),
        phrases: text("phrases.txt"),
        common: text("common.txt"),
        guesses: text("guesses.tsv"),
    };
    let phrase_data = PhraseData::read(&texts);
    let expected = text(dump_name);
    // the script back: inputs and the settings between them
    let script: Vec<&str> =
        expected.lines().filter_map(|l| l.strip_prefix('#').or_else(|| l.starts_with('@').then_some(l))).collect();
    let mut actual = String::new();
    PhraseDump::new(&phrase_data, Some(&char_info), Some(&data)).run(&script.join("\n"), &mut actual);
    // the first line that differs, not the whole file
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{dump_name} line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "{dump_name}: lines");
    assert!(expected.lines().count() > at_least, "{dump_name}: too few lines to say much");
}

#[test]
fn reads_characters_as_kotlin() {
    check("charinfo.tsv", 300);
}

#[test]
fn spells_by_parts_as_kotlin() {
    check("parts.tsv", 3000);
}

#[test]
fn spells_by_parts_on_grouped_keys_as_kotlin() {
    check("keyed.tsv", 3000);
}

#[test]
fn offers_phrases_as_kotlin() {
    check("phrases.tsv", 300);
}

#[test]
fn offers_common_words_as_kotlin() {
    check("common.tsv", 1000);
}

#[test]
fn places_emoji_and_parts_as_kotlin() {
    check("emoji.tsv", 3000);
}

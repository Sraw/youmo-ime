// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Words as text, as the Kotlin engine reads them (`parity/user/text.tsv`, recorded by ime-eval's
//! UserTextParityTest from `text-in.txt`): libime dictionary lines, word packs, likeliest readings and a typed
//! history's rows, held to the Rust ones byte for byte.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::data::WordIndex;
use youmo_engine::pinyin::syllables;
use youmo_engine::text::{lossy, u16s};
use youmo_engine::user::imports::word_text;
use youmo_engine::user::source_text::{escape_value, split_values};
use youmo_engine::user::{UserModel, history_lines, word_pack};

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
}

fn spelled(syllables_of: &[i32]) -> String {
    syllables_of.iter().map(|&s| syllables().spelling(s)).collect::<Vec<_>>().join("'")
}

fn libime(line: &str, out: &mut String) {
    let values: Vec<String> = split_values(line).iter().map(|v| escape_value(v)).collect();
    writeln!(out, "V\t{}", values.join("\t")).unwrap();
    writeln!(out, "E\t{}", escape_value(line)).unwrap();
    match word_text::dictionary_entry(line) {
        Some(e) => writeln!(out, "D\t{}\t{}", lossy(&e.text), spelled(&e.syllables)).unwrap(),
        None => out.push_str("D\t-\n"),
    }
    writeln!(out, "T\t{}", word_text::dictionary_text(line).as_deref().unwrap_or("-")).unwrap();
}

fn pack(text: &str, out: &mut String) {
    match word_pack::parse(text.split('¶'), "p.words") {
        Err(e) => writeln!(out, "P\t!{e}").unwrap(),
        Ok(pack) => {
            writeln!(out, "P\t{}\t{}", pack.layer, pack.words.len()).unwrap();
            for w in &pack.words {
                let (t, s) = (lossy(&w.entry.text), spelled(&w.entry.syllables));
                writeln!(out, "p\t{t}\t{s}\t{:08x}", w.score.to_bits()).unwrap();
            }
        }
    }
}

fn readings(data: &PinyinData, texts: &str, stray_first: bool, out: &mut String) {
    let wanted: BTreeSet<Vec<u16>> = texts.split(' ').filter(|t| !t.is_empty()).map(u16s).collect();
    let found = word_text::readings(&data.dictionary, &data.vocabulary, &wanted, stray_first);
    writeln!(out, "R\t{}", found.len()).unwrap();
    // Kotlin sorts the texts as Strings, by UTF-16 units
    for (text, s) in &found {
        writeln!(out, "r\t{}\t{}", lossy(text), spelled(s)).unwrap();
    }
}

fn history(data: &PinyinData, index: &WordIndex, text: &str, out: &mut String) {
    let mut user = UserModel::new(&data.dictionary, &data.vocabulary, Some(index), None, false);
    let lines: Vec<&str> = text.split('¶').collect();
    let rows = history_lines::rows(&mut user, data, &lines);
    writeln!(out, "H\t{}", rows.len()).unwrap();
    for r in &rows {
        let words: Vec<String> =
            r.words.list.iter().map(|w| format!("{}/{}", lossy(&w.text), lossy(&w.reading))).collect();
        let how = char::from_u32(r.how as u32).unwrap();
        let (kind, keys) = (lossy(&r.code.kind), lossy(&r.code.keys));
        writeln!(out, "h\t{}\t{kind}\t{keys}\t{}\t{how}\t{}", r.flags, words.join(" "), r.origin).unwrap();
    }
}

#[test]
fn rust_reads_word_text_as_kotlin_does() {
    let buf = std::fs::read(parity("fixture.data")).expect("parity/fixture.data");
    let data = PinyinData::open(&buf, true).expect("the fixture opens");
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let input = std::fs::read_to_string(parity("user/text-in.txt")).expect("parity/user/text-in.txt");
    let expected = std::fs::read_to_string(parity("user/text.tsv")).expect("parity/user/text.tsv");
    let mut actual = String::new();
    for line in input.lines() {
        let (kind, rest) = line.split_once('\t').unwrap_or((line, ""));
        match kind {
            "L" => libime(rest, &mut actual),
            "P" => pack(rest, &mut actual),
            "R" | "R1" => readings(&data, rest, kind == "R1", &mut actual),
            "H" => history(&data, &index, rest, &mut actual),
            _ => {}
        }
    }
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "text.tsv line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "text.tsv: lines");
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Merged dictionaries both ways (`parity/user/dict-N.src`, `.ymd` and `dict.tsv`, recorded by ime-eval's
//! UserDictionaryParityTest): the Rust compiler makes Kotlin's bytes of the same sources, and the Rust reader reads in
//! Kotlin's bytes what the Kotlin reader does.

use std::fmt::Write;
use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::pinyin::syllables;
use youmo_engine::text::lossy;
use youmo_engine::user::DictionaryFile;
use youmo_engine::user::dictionary_compiler::{compile, in_base, source_words};

const CASES: usize = 6;
// the big case's places and nodes read: every 97th
const BIG_EVERY: usize = 97;

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
}

fn sources(text: &str) -> Vec<(&str, Vec<&str>)> {
    let mut out: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in text.lines() {
        match line.strip_prefix("@@ ") {
            Some(name) => out.push((name, Vec::new())),
            None => out.last_mut().expect("a source first").1.push(line),
        }
    }
    out
}

fn read(bytes: &[u8], every: usize, out: &mut String) {
    let f = DictionaryFile::open(bytes, true).expect("the dictionary opens");
    writeln!(out, "F\t{}\t{}\t{}\t{}\t{}", f.size, f.trie_words, f.nodes, f.stamp, f.base).unwrap();
    let spelled = |s: &[i32]| s.iter().map(|&y| syllables().spelling(y)).collect::<Vec<_>>().join("'");
    for p in (0..f.size).step_by(every) {
        let (text, s) = (f.text(p), f.syllables(p));
        let places: Vec<String> = f.places_of(&text).iter().map(i32::to_string).collect();
        let (t, bits, found) = (lossy(&text), f.score(p).to_bits(), f.find(&text, &s));
        writeln!(out, "w\t{t}\t{}\t{bits:08x}\t{found}\t{}", spelled(&s), places.join(",")).unwrap();
    }
    for node in (0..f.nodes).step_by(every) {
        let (syllable, first, children) = (f.node_syllable(node), f.first_child(node), f.child_count(node));
        writeln!(out, "n\t{syllable}\t{first}\t{children}\t{}", f.word_count(node)).unwrap();
    }
}

#[test]
fn rust_compiles_and_reads_dictionaries_as_kotlin_does() {
    let buf = std::fs::read(parity("fixture.data")).expect("parity/fixture.data");
    let data = PinyinData::open(&buf, true).expect("the fixture opens");
    let base = in_base(&data);
    let mut dump = String::new();
    for n in 0..CASES {
        let text = std::fs::read_to_string(parity(&format!("user/dict-{n}.src"))).expect("a source file");
        let sources = sources(&text);
        let lines: Vec<&[&str]> = sources.iter().map(|(_, l)| l.as_slice()).collect();
        let names: Vec<&str> = sources.iter().map(|(name, _)| *name).collect();
        let made = compile(&lines, "parity\nstamp", "base\r1", &base, &names);
        let expected = std::fs::read(parity(&format!("user/dict-{n}.ymd"))).ok();
        match made {
            Err(e) => {
                writeln!(dump, "!\t{e}").unwrap();
                assert!(expected.is_none(), "dict-{n}: Kotlin compiled it");
            }
            Ok(made) => {
                writeln!(dump, "=\t{}\t{}\t{}", made.words, made.in_base, made.unread).unwrap();
                let expected = expected.expect("Kotlin's bytes");
                assert!(made.bytes == expected, "dict-{n}.ymd: other bytes");
                let words: Vec<String> = source_words(&expected).iter().map(|(k, v)| format!("{k}={v}")).collect();
                writeln!(dump, "S\t{}", words.join("\t")).unwrap();
                read(&expected, if n == CASES - 1 { BIG_EVERY } else { 1 }, &mut dump);
            }
        }
    }
    let expected = std::fs::read_to_string(parity("user/dict.tsv")).expect("parity/user/dict.tsv");
    for (i, (e, a)) in expected.lines().zip(dump.lines()).enumerate() {
        assert_eq!(e, a, "dict.tsv line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), dump.lines().count(), "dict.tsv: lines");
}

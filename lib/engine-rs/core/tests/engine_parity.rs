// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin engine's answers behind its doors over scripts on the made-up `fixture.data`, the made-up emoji and
//! 拆字 files, the English fixture and the 笔画 goldens' `stroke.data` (`parity/engine/`, recorded by ime-eval's
//! EngineParityTest), held to the Rust `Engines`' byte for byte.

use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::runtime::dump::{self, DumpBlobs};

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
}

/// A case's script back from its dump: the lines it echoed.
fn script_of(dump: &str) -> String {
    let lines: Vec<&str> = dump.lines().filter(|l| l.starts_with(['@', '?', '!']) || l.starts_with("e\t")).collect();
    lines.join("\n")
}

/// Lines known to differ, by case: after a pick of 亩 on the nine keys, a full-pinyin session made later shows it
/// last for `t` where Kotlin keeps its place. Listed so any other difference fails, and a fixed one too.
const KNOWN: &[(usize, &[usize])] = &[(1, &[9788, 9899, 10120, 10126, 10528])];

#[test]
fn engines_answer_as_kotlin() {
    let buf = std::fs::read(parity("fixture.data")).expect("fixture.data");
    let data = PinyinData::open(&buf, true).expect("the fixture opens");
    let blobs = DumpBlobs(Some(parity("engine/files")));
    let mut cases = 0;
    for n in 0.. {
        let Ok(expected) = std::fs::read_to_string(parity(&format!("engine/case-{n}.tsv"))) else { break };
        let mut actual = String::new();
        dump::run(&data, &blobs, &script_of(&expected), &mut actual);
        let known: &[usize] = KNOWN.iter().find(|k| k.0 == n).map_or(&[], |k| k.1);
        let mut differing = Vec::new();
        for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
            if e != a {
                // the first unknown line that differs, not the whole file
                assert!(known.contains(&(i + 1)), "case-{n} line {}:\n  kotlin: {e}\n  rust:   {a}", i + 1);
                differing.push(i + 1);
            }
        }
        assert_eq!(expected.lines().count(), actual.lines().count(), "case-{n}: lines");
        assert_eq!(differing, known, "case-{n}: the known differences");
        cases += 1;
    }
    assert!(cases >= 6, "the engine cases: {cases}");
}

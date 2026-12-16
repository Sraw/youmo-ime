// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin engine's answers behind its doors over scripts on the made-up `fixture.data`, the made-up emoji and
//! 拆字 files, the English fixture, the 笔画 goldens' `stroke.data` and the table goldens' tables (`parity/engine/`,
//! recorded by ime-eval's EngineParityTest), held to the Rust `Engines`' byte for byte.

use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::runtime::dump::{self, DumpBlobs};

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
}

/// A case's script back from its dump: the lines it echoed.
fn script_of(dump: &str) -> String {
    let lines: Vec<&str> = dump
        .lines()
        .filter(|l| l.starts_with(['@', '?', '!']) || ["e\t", "g\t", "i\t"].iter().any(|t| l.starts_with(t)))
        .collect();
    lines.join("\n")
}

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
        youmo_golden::hold(parity(&format!("engine/case-{n}.tsv")), &actual);
        cases += 1;
    }
    assert_eq!(cases, 13, "the engine cases: a case-n.tsv missing ends the run early");
}

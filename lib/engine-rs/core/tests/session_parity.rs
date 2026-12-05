// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin pinyin session's snapshots and answers over scripts of actions on the made-up `fixture.data`
//! (`parity/session/`, recorded by ime-eval's SessionParityTest), held to the Rust session's byte for byte.

use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::session::dump;

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
}

/// A case's script back from its dump: the settings, questions and actions it echoed.
fn script_of(dump: &str) -> String {
    let lines: Vec<&str> =
        dump.lines().filter(|l| l.starts_with(['@', '?', '>'])).map(|l| l.strip_prefix('>').unwrap_or(l)).collect();
    lines.join("\n")
}

#[test]
fn sessions_answer_as_kotlin() {
    let buf = std::fs::read(parity("fixture.data")).expect("fixture.data");
    let data = PinyinData::open(&buf, true).expect("the fixture opens");
    let mut cases = 0;
    for n in 0.. {
        let Ok(expected) = std::fs::read_to_string(parity(&format!("session/case-{n}.tsv"))) else { break };
        let mut actual = String::new();
        dump::run_in(&data, &script_of(&expected), &parity(""), &mut actual);
        // the first line that differs, not the whole file
        for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
            assert_eq!(e, a, "case-{n} line {}", i + 1);
        }
        assert_eq!(expected.lines().count(), actual.lines().count(), "case-{n}: lines");
        cases += 1;
    }
    assert_eq!(cases, 9, "the session cases: a case-n.tsv missing ends the run early");
}

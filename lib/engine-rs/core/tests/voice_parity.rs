// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin engine following voice text over hand-written scripts on the made-up `voice.data` (edits asked about,
//! remembered and taken back, the user's words offered and put in, n-best lists reranked, same-sounding writings;
//! `parity/engine-ops/voice-*.tsv`, recorded by ime-eval's VoiceOpsParityTest), held to the Rust `Engines`' byte for
//! byte.

use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::runtime::dump::{self, DumpBlobs};

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/engine-ops").join(name)
}

/// A case's script back from its dump: the lines it echoed.
fn script_of(dump: &str) -> String {
    let lines: Vec<&str> = dump.lines().filter(|l| l.starts_with(['@', '?', '!']) || l.starts_with("e\t")).collect();
    lines.join("\n")
}

fn check(data: &PinyinData, blobs: &DumpBlobs, name: &str) -> bool {
    let Ok(expected) = std::fs::read_to_string(parity(name)) else { return false };
    let mut actual = String::new();
    dump::run(data, blobs, &script_of(&expected), &mut actual);
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{name} line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "{name}: lines");
    true
}

#[test]
fn engines_follow_voice_as_kotlin() {
    let buf = std::fs::read(parity("voice.data")).expect("voice.data");
    let data = PinyinData::open(&buf, true).expect("the voice data opens");
    let none = DumpBlobs(None);
    let cases = (0..).take_while(|n| check(&data, &none, &format!("voice-{n}.tsv"))).count();
    assert_eq!(cases, 8, "the voice cases: a voice-n.tsv missing ends the run early");
    // 生僻字屏蔽's levels decide which characters are common
    assert!(check(&data, &DumpBlobs(Some(parity("files"))), "voice-levels.tsv"));
}

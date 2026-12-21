// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The engines following voice text over hand-written scripts on the made-up `voice.data` (edits asked about,
//! remembered and taken back, the user's words offered and put in, n-best lists reranked, same-sounding writings), held
//! to the golden files (`parity/engine-ops/voice-*.tsv`) byte for byte.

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

fn check(data: &PinyinData, blobs: &DumpBlobs, name: &str) {
    let expected = std::fs::read_to_string(parity(name)).expect(name);
    let mut actual = String::new();
    dump::run(data, blobs, &script_of(&expected), &mut actual);
    youmo_golden::hold(parity(name), &actual);
}

#[test]
fn engines_follow_voice_as_recorded() {
    let buf = std::fs::read(parity("voice.data")).expect("voice.data");
    let data = PinyinData::open(&buf, true).expect("the voice data opens");
    let none = DumpBlobs(None);
    // 生僻字屏蔽's levels decide which characters are common
    let levels = DumpBlobs(Some(parity("files")));
    youmo_golden::each(["0", "1", "2", "3", "4", "5", "6", "7", "levels"], |n| {
        check(&data, if n == "levels" { &levels } else { &none }, &format!("voice-{n}.tsv"));
    });
    youmo_golden::no_more(parity("voice-8.tsv"));
}

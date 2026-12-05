// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin engine's management beyond typing over hand-written scripts on the made-up `fixture.data` (removals,
//! exports, imports, backups and a restore's stash over a user directory, 生僻字屏蔽, the sentence models, English's
//! list, the dictionary's readings; `parity/engine-ops/`, recorded by ime-eval's EngineOpsParityTest), held to the
//! Rust `Engines`' byte for byte.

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

#[test]
fn engines_manage_as_kotlin() {
    let buf = std::fs::read(parity("fixture.data")).expect("fixture.data");
    let data = PinyinData::open(&buf, true).expect("the fixture opens");
    let blobs = DumpBlobs(Some(parity("engine-ops/files")));
    let mut cases = 0;
    for n in 0.. {
        let Ok(expected) = std::fs::read_to_string(parity(&format!("engine-ops/ops-{n}.tsv"))) else { break };
        let mut actual = String::new();
        dump::run(&data, &blobs, &script_of(&expected), &mut actual);
        for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
            assert_eq!(e, a, "ops-{n} line {}", i + 1);
        }
        assert_eq!(expected.lines().count(), actual.lines().count(), "ops-{n}: lines");
        cases += 1;
    }
    assert_eq!(cases, 4, "the ops cases: an ops-n.tsv missing ends the run early");
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What `Engines` manages beyond typing over hand-written scripts on the made-up `fixture.data` (removals, exports,
//! imports, backups and a restore's stash over a user directory, 生僻字屏蔽, the sentence models, English's list, the
//! dictionary's readings), held to the golden files (`parity/engine-ops/`) byte for byte.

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
fn engines_manage_as_recorded() {
    let buf = std::fs::read(parity("fixture.data")).expect("fixture.data");
    let data = PinyinData::open(&buf, true).expect("the fixture opens");
    let blobs = DumpBlobs(Some(parity("engine-ops/files")));
    youmo_golden::each(0..5, |n| {
        let name = format!("engine-ops/ops-{n}.tsv");
        let expected = std::fs::read_to_string(parity(&name)).expect(&name);
        let mut actual = String::new();
        dump::run(&data, &blobs, &script_of(&expected), &mut actual);
        youmo_golden::hold(parity(&name), &actual);
    });
    youmo_golden::no_more(parity("engine-ops/ops-5.tsv"));
}

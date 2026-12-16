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

/// Rust's alone, no golden: 符号候选 through the session (EmojiCandidates' placing, aside_blocks, learning).
#[test]
fn a_symbol_named_is_offered_never_learned_and_blockable() {
    let buf = std::fs::read(parity("fixture.data")).expect("fixture.data");
    let data = PinyinData::open(&buf, true).expect("the fixture opens");
    let run = |script: &str| {
        let mut out = String::new();
        dump::run_in(&data, script, &parity(""), &mut out);
        out
    };
    let ta = "key\tt\nkey\ta\n";
    let answers = |out: &str, start: &str| -> Vec<String> {
        out.lines().filter(|l| l.starts_with(start)).map(|l| l[2..].to_string()).collect()
    };
    let out = run(&format!(
        "@symbols\t亦=+,＋\n@new\n@learning\ton\n{ta}?offers\t2\n?learned\nselect\t2\n?learned\n{ta}select\t1\n?learned\n{ta}block\t2\n"
    ));
    let lists = answers(&out, "c\t");
    let q = answers(&out, "Q\t");
    // after the first two, as emoji, and offered only to block: no pin, no forget
    assert_eq!(lists[1], "亦\t交\t+\t＋\t亨");
    assert_eq!(q[0], "BLOCK");
    let commits: Vec<&str> = out.lines().filter(|l| l.starts_with("=\t") && !l.starts_with("=\t\t")).collect();
    assert!(commits[0].starts_with("=\t+\t"), "{commits:?}");
    // picking it records nothing; a word picked does
    assert_eq!(q[1], q[2], "the symbol was learned");
    assert_ne!(q[2], q[3], "a word picked records nothing either: the check sees nothing");
    assert_eq!(lists[3], lists[1], "the pick changed the list");
    // blocked, it goes; its other symbol stays
    assert_eq!(lists[6], "亦\t交\t＋\t亨\t亩");
    // off, none
    let off = run(&format!("@new\n{ta}"));
    assert_eq!(answers(&off, "c\t")[1], "亦\t交\t亨\t亩\t亥");
}

/// Rust's alone: a name among the first five shown brings its symbols too, by rank, at most three in all.
#[test]
fn a_symbol_name_among_the_first_five_is_offered_by_rank() {
    let buf = std::fs::read(parity("fixture.data")).expect("fixture.data");
    let data = PinyinData::open(&buf, true).expect("the fixture opens");
    let list = |symbols: &str| {
        let mut out = String::new();
        dump::run_in(&data, &format!("{symbols}@new\nkey\tt\nkey\ta\n"), &parity(""), &mut out);
        out.lines().filter(|l| l.starts_with("c\t")).map(|l| l[2..].to_string()).nth(1).expect("ta's list")
    };
    // 亦 交 亨 亩 亥 without any; a name past the first two still puts its symbol third
    assert_eq!(list("@symbols\t亨=＞\n"), "亦\t交\t＞\t亨\t亩");
    // the fifth, the last that counts
    assert_eq!(list("@symbols\t亥=＞\n"), "亦\t交\t＞\t亨\t亩");
    // two names: by rank, the first's before the fourth's
    assert_eq!(list("@symbols\t亨=≥,＞;亦=+,＋\n"), "亦\t交\t+\t＋\t≥");
}

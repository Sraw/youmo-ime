// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the Kotlin `LearnState` makes of made-up `learn.log`s, record by record (`parity/learn`, recorded by
//! ime-eval's LearnParityTest), held to the Rust state's: snapshot bytes, changes, undo rows and versions.

use std::fmt::Write;
use std::path::PathBuf;
use youmo_engine::learn::records::{FORMAT, Reader, SnapshotWriter, encode};
use youmo_engine::learn::{LearnRecord, LearnState};
use youmo_engine::store::crc32;
use youmo_engine::text::lossy;

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/learn").join(name)
}

fn name(r: &LearnRecord) -> &'static str {
    use LearnRecord::*;
    match r {
        Commit(_) => "Commit",
        Undo { .. } => "Undo",
        Pin { .. } => "Pin",
        Demote { .. } => "Demote",
        Forget { .. } => "Forget",
        PhraseForget { .. } => "PhraseForget",
        NoPredict { .. } => "NoPredict",
        TableOrderReset { .. } => "TableOrderReset",
        TableForget { .. } => "TableForget",
        TableBlock { .. } => "TableBlock",
        EnCommit(_) => "EnCommit",
        EnForget { .. } => "EnForget",
        EnAdd { .. } => "EnAdd",
        EnCorrect { .. } => "EnCorrect",
        Restored { .. } => "Restored",
        ImportBatch { .. } => "ImportBatch",
        Imported { .. } => "Imported",
        ImportUndo { .. } => "ImportUndo",
        Absorbed { .. } => "Absorbed",
        Head(_) => "Head",
        StatRow { .. } => "StatRow",
        FirstRow { .. } => "FirstRow",
        PendingRow { .. } => "PendingRow",
        MineRow { .. } => "MineRow",
        PairRow { .. } => "PairRow",
        PinRow { .. } => "PinRow",
        DemoteRow { .. } => "DemoteRow",
        BarRow { .. } => "BarRow",
        EnWordRow { .. } => "EnWordRow",
        EnPairRow { .. } => "EnPairRow",
        TableWordRow { .. } => "TableWordRow",
        NoPredictRow { .. } => "NoPredictRow",
        PhraseRow { .. } => "PhraseRow",
        TableBlockRow { .. } => "TableBlockRow",
        Cut => "Cut",
        BatchRow { .. } => "BatchRow",
        ImportedRow { .. } => "ImportedRow",
        WordUseRow { .. } => "WordUseRow",
        DateRow { .. } => "DateRow",
        Unknown { .. } => "Unknown",
    }
}

/// As LearnParityTest's `replay`: a line a record.
fn replay(log: &[u8]) -> String {
    let mut state = LearnState::new();
    let mut reader = Reader::new();
    let mut out = String::new();
    let mut i = 0;
    FORMAT.read(log, &mut |_| {}, None, &mut |kind, fields| {
        let Some(r) = reader.decode(kind, fields) else { return Ok(()) };
        let befores = state.apply(&r);
        let mut snapshot = Vec::new();
        {
            let mut sink = |b: Vec<u8>| snapshot.extend_from_slice(&b);
            let mut w = SnapshotWriter::new(&mut sink, reader.kinds());
            for row in state.snapshot(state.cut) {
                w.write(&row);
            }
        }
        let c = state.take_changes();
        let undo = match &r {
            LearnRecord::Commit(c) => format!(
                "{:08x}",
                crc32(&encode(&LearnRecord::Undo {
                    undone_seq: c.seq,
                    minute: 0,
                    day: 0,
                    local_day: 0,
                    undone: Box::new(r.clone()),
                    befores,
                }))
            ),
            _ => "-".into(),
        };
        let formed: Vec<String> = c.formed.iter().map(|(t, r)| format!("{}:{}", lossy(t), lossy(r))).collect();
        let removed: Vec<String> = c.removed.iter().map(|(t, r)| format!("{}:{}", lossy(t), lossy(r))).collect();
        let forgotten: Vec<String> = c.forgotten.iter().map(|t| lossy(t)).collect();
        let commits: Vec<String> = c.commits.iter().map(|c| c.seq.to_string()).collect();
        let flags: String =
            [c.recount, c.window, c.imports, c.pins].iter().map(|&b| if b { '1' } else { '0' }).collect();
        writeln!(
            out,
            "{i}\t{}\t{:08x}\t{undo}\tf={} r={} g={} c={} {flags}\t{},{},{},{}\t{}",
            name(&r),
            crc32(&snapshot),
            formed.join(","),
            removed.join(","),
            forgotten.join(","),
            commits.join(","),
            state.version,
            state.english_version,
            state.table_blocks_version,
            state.table_words_version,
            if state.is_empty() { "empty" } else { "-" },
        )
        .unwrap();
        i += 1;
        Ok(())
    });
    out
}

#[test]
fn learns_as_kotlin() {
    for n in 0..8 {
        let log = std::fs::read(parity(&format!("log-{n}.fxlr"))).expect("parity/learn log");
        let expected = std::fs::read_to_string(parity(&format!("log-{n}.tsv"))).expect("parity/learn tsv");
        let actual = replay(&log);
        // the first line that differs, not the whole file
        for (at, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
            assert_eq!(e, a, "log-{n} line {}", at + 1);
        }
        assert_eq!(expected.lines().count(), actual.lines().count(), "log-{n}: lines");
        assert!(expected.lines().count() > 200, "log-{n}: too few records to say much");
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! How the user's acts rewrite the learning log (`LogRewrites`): bytes in, what is kept out; run under
//! [LearnLog::rewrite](crate::learn::LearnLog::rewrite).

use crate::learn::DayCounts;
use crate::learn::log::replay;
use crate::learn::record::{EnCommit, LearnRecord, en_word, kinds};
use crate::learn::records::{FORMAT, Reader, encode};
use crate::learn::state::LearnState;
use crate::store::{EMPTIED, RecordFormat};
use std::collections::HashSet;

/// A restore's day offsets, a record type this build keeps unread (`BackupMerge.ORIGIN`).
pub const ORIGIN: i8 = 73;

/// 清掉最近: [log] without commits at or after [cut], their undos and the words tables remembered then; the
/// snapshot, other user acts (a word deleted stays so) and unknown records stay. False if nothing to take out.
pub fn clear_since(log: &[u8], cut: i32, to: &mut Vec<u8>) -> bool {
    let spans = spans(log);
    let mut reader = Reader::new();
    let records: Vec<Option<LearnRecord>> = spans.iter().map(|&s| decode(log, s, &mut reader)).collect();
    let mut keep = vec![true; spans.len()];
    // a taken-back English correction is a user act, not typing: what it set stays
    let mut kept: Vec<Option<Vec<u8>>> = vec![None; spans.len()];
    let mut gone = HashSet::new();
    let from = records.iter().position(|r| matches!(r, Some(LearnRecord::Cut))).map_or(0, |i| i + 1);
    for i in from..records.len() {
        let r = records[i].as_ref();
        let seq = match r {
            Some(LearnRecord::Commit(c)) if c.minute >= cut => Some(c.seq),
            Some(LearnRecord::EnCommit(c)) if c.minute >= cut => {
                if c.how == EnCommit::REVERTED {
                    kept[i] = Some(never_corrected(c));
                }
                Some(c.seq)
            }
            _ => None,
        };
        if let Some(seq) = seq {
            gone.insert(seq);
        }
        // in the log after the commit it takes back, so that one is known by now
        let undone = matches!(r, Some(LearnRecord::Undo { undone_seq, .. }) if gone.contains(undone_seq));
        keep[i] = seq.is_none() && !undone && !remembered(r, cut);
    }
    if keep.iter().all(|&k| k) {
        return false;
    }
    to.extend_from_slice(&log[..RecordFormat::HEADER_SIZE]);
    for (i, &(start, end)) in spans.iter().enumerate() {
        if keep[i] {
            to.extend_from_slice(&log[start..end]);
        } else if let Some(b) = &kept[i] {
            to.extend_from_slice(b);
        }
    }
    true
}

// a table's word remembered at or after [cut]: a word made then is no longer the user's; one taken in (an older
// build's, an import) looks the same but for the flag, and stays
fn remembered(r: Option<&LearnRecord>, cut: i32) -> bool {
    matches!(r, Some(LearnRecord::Absorbed { remembered: true, minute, .. }) if *minute >= cut)
}

// the flag a reverted English commit set, without the commit
fn never_corrected(c: &EnCommit) -> Vec<u8> {
    let row = LearnRecord::EnWordRow { word: c.word.clone(), flags: en_word::NEVER_CORRECT, uses: DayCounts::new() };
    encode(&LearnRecord::Absorbed { minute: c.minute, added: vec![row], removed: Vec::new(), remembered: false })
}

/// [log] without the import [batch], taken back: its words, its undo, nothing else. False, nothing written, for none,
/// and where the rest would not replay to the same: one still there, or a word of it that another batch has too.
pub fn without_import(log: &[u8], batch: i32, to: &mut Vec<u8>) -> bool {
    use LearnRecord::*;
    let mut reader = Reader::new();
    let mut kept = log[..RecordFormat::HEADER_SIZE].to_vec();
    let mut any = false;
    for span in spans(log) {
        let of = match decode(log, span, &mut reader) {
            Some(ImportBatch { id, .. } | BatchRow { id, .. }) => Some(id),
            Some(Imported { batch, .. } | ImportedRow { batch, .. } | ImportUndo { batch }) => Some(batch),
            _ => None,
        };
        if of == Some(batch) {
            any = true;
        } else {
            kept.extend_from_slice(&log[span.0..span.1]);
        }
    }
    if !any || replay(&kept).snapshot(0) != replay(log).snapshot(0) {
        return false;
    }
    to.append(&mut kept);
    true
}

/// [log] without its last records if they are [records] (the chip's 撤销); false, nothing written, otherwise.
pub fn drop_last(log: &[u8], records: &[LearnRecord], to: &mut Vec<u8>) -> bool {
    let spans = spans(log);
    if records.is_empty() || spans.len() < records.len() {
        return false;
    }
    let from = spans.len() - records.len();
    // acts are events, which name no kind: a reader of their own
    let mut reader = Reader::new();
    for (i, r) in records.iter().enumerate() {
        if decode(log, spans[from + i], &mut reader).as_ref() != Some(r) {
            return false;
        }
    }
    to.extend_from_slice(&log[..RecordFormat::HEADER_SIZE]);
    for &(start, end) in &spans[..from] {
        to.extend_from_slice(&log[start..end]);
    }
    true
}

/// 清空学到的: the snapshot rows that stay. Deliberate user acts stay (own words with uses zeroed, pins, predictions
/// off, a table's saved words and learned order, imports, English flags) and HEAD, so typing days and seqs go on;
/// learned counts go, as does whatever this build does not know. Restore offsets ([ORIGIN]) stay till [all]
/// (「全部清空」), which clears everything.
pub fn cleared(state: &LearnState, cut: i32, all: bool) -> Vec<LearnRecord> {
    use LearnRecord::*;
    state
        .snapshot(cut)
        .into_iter()
        .filter_map(|r| match r {
            // the old firsts' move is not done again: a first learned since with no word before is no 0.7.3 one
            Head(_) | Cut | FirstsMovedRow => Some(r),
            StatRow { ref code, .. } | FirstRow { ref code, .. } => (!all && is_table(&code.kind)).then_some(r),
            PendingRow { .. }
            | PairRow { .. }
            | BarRow { .. }
            | EnPairRow { .. }
            | WordUseRow { .. }
            | DateRow { .. }
            | PhraseRow { .. } => None,
            EnWordRow { word, flags, .. } => {
                (!all && flags != 0).then(|| EnWordRow { word, flags, uses: DayCounts::new() })
            }
            // restore offsets: rows they moved may stay, and the same backup restored again must land on the same days
            Unknown { kind, .. } => (kind == ORIGIN && !all).then_some(r),
            // the user's own acts and events: only 全部清空 clears them. Every type named, no `_`: a new row must
            // decide here
            MineRow { .. }
            | PinRow { .. }
            | DemoteRow { .. }
            | NoPredictRow { .. }
            | BuriedRow { .. }
            | TableBlockRow { .. }
            | TableWordRow { .. }
            | BatchRow { .. }
            | ImportedRow { .. }
            | Commit(_)
            | Undo { .. }
            | Pin { .. }
            | Demote { .. }
            | Forget { .. }
            | PhraseForget { .. }
            | NoPredict { .. }
            | TableOrderReset { .. }
            | TableBlock { .. }
            | TableForget { .. }
            | EnCommit(_)
            | EnForget { .. }
            | EnAdd { .. }
            | EnCorrect { .. }
            | Restored { .. }
            | ImportBatch { .. }
            | Imported { .. }
            | ImportUndo { .. }
            | Absorbed { .. }
            | FirstsMoved { .. } => (!all).then_some(r),
        })
        .collect()
}

fn is_table(kind: &[u16]) -> bool {
    kind.starts_with(&kinds::table(&[]))
}

// each record's start and its end after the CRC
fn spans(log: &[u8]) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    // an emptied mark is RecordStore's, not a record: skipped, as LearnLog's walk does
    FORMAT.spans(log, &mut |start, end| {
        if log[start + 4] as i8 != EMPTIED {
            spans.push((start, end));
        }
    });
    spans
}

// one that does not read is kept as it is; None for a kind's name
fn decode(log: &[u8], (start, end): (usize, usize), reader: &mut Reader) -> Option<LearnRecord> {
    reader.decode(log[start + 4] as i8, &log[start + 5..end - 4])
}

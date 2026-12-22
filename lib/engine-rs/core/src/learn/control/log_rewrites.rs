// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! How the user's acts rewrite the learning log (`LogRewrites`): bytes in, what is kept out; run under
//! [LearnLog::rewrite](crate::learn::LearnLog::rewrite).

use crate::learn::DayCounts;
use crate::learn::log::replay;
use crate::learn::record::{EnCommit, LearnRecord, en_word};
use crate::learn::records::{FORMAT, Reader, encode};
use crate::learn::state::LearnState;
use crate::store::{EMPTIED, RecordFormat};
use std::collections::HashSet;

/// A restore's day offsets, a record type this build keeps unread (`BackupMerge.ORIGIN`).
pub const ORIGIN: i8 = 73;

/// 清掉最近: [log] without commits at or after [cut], their undos, the words tables remembered then and those typed a
/// character at a time; the snapshot, other user acts (a word deleted stays so) and unknown records stay. False if
/// nothing to take out.
pub fn clear_since(log: &[u8], cut: i32, to: &mut Vec<u8>) -> bool {
    let spans = spans(log);
    let mut reader = Reader::new();
    let records: Vec<Option<LearnRecord>> = spans.iter().map(|&s| decode(log, s, &mut reader)).collect();
    let mut keep = vec![true; spans.len()];
    // a taken-back English correction is a user act, not typing: what it set stays
    let mut instead: Vec<Option<Vec<u8>>> = vec![None; spans.len()];
    let mut gone = HashSet::new();
    let from = records.iter().position(|r| matches!(r, Some(LearnRecord::Cut))).map_or(0, |i| i + 1);
    for i in from..records.len() {
        let r = records[i].as_ref();
        let seq = match r {
            Some(LearnRecord::Commit(c)) if c.minute >= cut => Some(c.seq),
            Some(LearnRecord::EnCommit(c)) if c.minute >= cut => {
                if c.how == EnCommit::REVERTED {
                    instead[i] = Some(never_corrected(c));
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
        // one a commit ended goes with it whatever its own minute: with the commit's undo gone, a word backspaced would
        // come back
        let run = matches!(r, Some(LearnRecord::RunTyped { seq, minute, .. }) if *minute >= cut || gone.contains(seq));
        keep[i] = seq.is_none() && !undone && !run && !remembered(r, cut);
    }
    if keep.iter().all(|&k| k) {
        return false;
    }
    // 0.7.3's forgets, told by whose word it was: said now, as what made it the user's may be taken out
    if records.iter().flatten().any(|r| matches!(r, LearnRecord::ForgetUnsaid { .. })) {
        let mut state = LearnState::new();
        for (r, instead) in records.iter().zip(&mut instead) {
            let Some(r) = r else { continue };
            if let Some(said) = state.said(r) {
                *instead = Some(encode(&said));
            }
            state.replay(r);
        }
    }
    to.extend_from_slice(&log[..RecordFormat::HEADER_SIZE]);
    for (i, &(start, end)) in spans.iter().enumerate() {
        if let Some(b) = &instead[i] {
            to.extend_from_slice(b);
        } else if keep[i] {
            to.extend_from_slice(&log[start..end]);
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
/// and where the rest would not replay to the same: one still there, a word of it that another batch has too, or one
/// deleted before it was imported, buried again without it.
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
/// off, a table's saved words, imports, English flags) and HEAD, so typing days and seqs go on;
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
            StatRow { .. }
            | FirstRow { .. }
            | PendingRow { .. }
            | PairRow { .. }
            | BarRow { .. }
            | EnPairRow { .. }
            | WordUseRow { .. }
            | RunRow { .. }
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
            | ForgetUnsaid { .. }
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
            | FirstsMoved { .. }
            | RunTyped { .. } => (!all).then_some(r),
        })
        .collect()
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

#[cfg(test)]
mod tests {
    use super::{clear_since, without_import};
    use crate::learn::log::replay;
    use crate::learn::record::{Code, words};
    use crate::learn::records::{FORMAT, encode};
    use crate::learn::{Commit, LearnRecord, Row};
    use crate::text::{Text, lossy, u16s};

    // contract: no build writes the words it takes in so any more, older ones' records have them
    // @Uat("PR-72")
    #[test]
    fn words_taken_in_during_the_minutes_cleared_stay() {
        let words = |text: &str, minute, remembered| {
            let row = LearnRecord::TableWordRow { im: u16s("wbx"), code: u16s("sbje"), text: u16s(text), since: 1 };
            encode(&LearnRecord::Absorbed { minute, added: vec![row], removed: Vec::new(), remembered })
        };
        let log =
            [FORMAT.header(), words("李明", 99, true), words("王明", 100, true), words("张明", 100, false)].concat();
        let mut cleared = Vec::new();
        assert!(clear_since(&log, 100, &mut cleared));
        let left: Vec<String> = replay(&cleared).table_words.keys().map(|k| lossy(&k.2)).collect();
        assert_eq!(left, ["李明", "张明"]);
    }

    #[test]
    fn a_word_a_cleared_commit_ended_goes_with_it_though_stamped_before() {
        let (rows, takes) = (Vec::new(), Vec::new());
        let commit = Commit { seq: 7, minute: 100, day: 1, local_day: 1, flags: 0, rows, takes, continued: Vec::new() };
        let typed = |text: &str, seq| LearnRecord::RunTyped { seq, minute: 99, day: 1, words: vec![u16s(text)] };
        let log = [LearnRecord::Commit(commit), typed("甲子", 7), typed("乙丑", 0)].map(|r| encode(&r)).concat();
        let mut cleared = Vec::new();
        assert!(clear_since(&[FORMAT.header(), log].concat(), 100, &mut cleared));
        assert_eq!(replay(&cleared).runs.keys().map(|t| lossy(t)).collect::<Vec<_>>(), ["乙丑"]);
    }

    // contract: 0.7.3's forgets, which do not say whose word it was
    #[test]
    fn a_word_made_then_deleted_in_0_7_3_in_the_minutes_cleared_stays_deleted() {
        let forget =
            |minute, text: &str| encode(&LearnRecord::ForgetUnsaid { minute, day: 1, text: u16s(text), older: false });
        let row = Row {
            flags: Row::WHOLE | Row::SPLIT,
            code: Code::new(u16s("tb:stroke"), Text::new()),
            prev: Text::new(),
            words: words("水水", "shui'shui"),
            how: Row::HOW_PICKED,
            origin: Row::NONE,
            shown: Text::new(),
        };
        let (rows, takes) = (vec![row], Vec::new());
        let commit =
            Commit { seq: 7, minute: 100, day: 1, local_day: 1, flags: 0, rows, takes, continued: Text::new() };
        let typed = encode(&LearnRecord::Commit(commit));
        let log = [FORMAT.header(), typed, forget(101, "水水"), forget(102, "山山")].concat();
        let buried = |log: &[u8]| replay(log).buried.iter().map(|t| lossy(t)).collect::<Vec<_>>();
        assert_eq!(buried(&log), ["水水"]);
        let mut cleared = Vec::new();
        assert!(clear_since(&log, 100, &mut cleared));
        assert_eq!(buried(&cleared), ["水水"], "a dictionary's is no deletion still");
        assert!(!clear_since(&cleared, 100, &mut Vec::new()));
        // nothing typed to take out: the record is left as it is
        assert!(!clear_since(&[FORMAT.header(), forget(101, "水水")].concat(), 100, &mut Vec::new()));
    }

    #[test]
    fn an_import_that_lifted_a_deletion_stays_in_the_log_till_it_is_folded() {
        for (deleted, taken_out) in [("妮浩", false), ("尼好", true)] {
            let log = [
                LearnRecord::Forget { minute: 1, day: 1, text: u16s(deleted), older: false, buries: true },
                LearnRecord::ImportBatch { id: 1, file: u16s("a"), local_day: 1, count: 1 },
                LearnRecord::Imported { batch: 1, order: 0, text: u16s("妮浩"), reading: u16s("ni hao") },
                LearnRecord::ImportUndo { batch: 1 },
            ];
            let log = [FORMAT.header(), log.map(|r| encode(&r)).concat()].concat();
            assert_eq!(without_import(&log, 1, &mut Vec::new()), taken_out, "{deleted}");
        }
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! How the user's acts rewrite the learning log (`LogRewrites`): bytes in, what is kept out; run under
//! [LearnLog::rewrite](crate::learn::LearnLog::rewrite).

use crate::learn::DayCounts;
use crate::learn::log::{replay, write_snapshot};
use crate::learn::record::{EnCommit, LearnRecord, en_word};
use crate::learn::records::{FORMAT, Reader, SnapshotWriter, encode};
use crate::learn::state::{Gone, LearnState};
use crate::store::{EMPTIED, RecordFormat};
use crate::text::Text;
use std::collections::{HashMap, HashSet};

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

/// [log] without the last run of [records] after its snapshot, whatever was written since: replayed, what they changed
/// is as if they never were. False, nothing written, where they are not there (folded into the snapshot, or cleared).
pub fn without_run(log: &[u8], records: &[LearnRecord], to: &mut Vec<u8>) -> bool {
    let spans = spans(log);
    let mut reader = Reader::new();
    let read: Vec<Option<LearnRecord>> = spans.iter().map(|&s| decode(log, s, &mut reader)).collect();
    let tail = read.iter().position(|r| matches!(r, Some(LearnRecord::Cut))).map_or(0, |i| i + 1);
    let there = |w: &[Option<LearnRecord>]| w.iter().map(Option::as_ref).eq(records.iter().map(Some));
    let Some(from) = (!records.is_empty()).then(|| read[tail..].windows(records.len()).rposition(there)).flatten()
    else {
        return false;
    };
    let gone = tail + from..tail + from + records.len();
    to.extend_from_slice(&log[..RecordFormat::HEADER_SIZE]);
    for (_, &(start, end)) in spans.iter().enumerate().filter(|(i, _)| !gone.contains(i)) {
        to.extend_from_slice(&log[start..end]);
    }
    true
}

/// [log] with the records the disk refused, each with how many were written after it, in their places: after the
/// snapshot where a fold has taken those in since.
pub fn with_refused(log: &[u8], refused: &[(usize, Vec<u8>)]) -> Vec<u8> {
    let spans = spans(log);
    let mut reader = Reader::new();
    let cut = spans.iter().position(|&s| matches!(decode(log, s, &mut reader), Some(LearnRecord::Cut)));
    let tail = cut.map_or(0, |i| i + 1);
    let mut out = log[..RecordFormat::HEADER_SIZE].to_vec();
    let mut left = refused.iter().peekable();
    for i in 0..=spans.len() {
        while let Some((_, r)) = left.next_if(|(after, _)| spans.len().saturating_sub(*after).max(tail) <= i) {
            out.extend_from_slice(r);
        }
        if let Some(&(start, end)) = spans.get(i) {
            out.extend_from_slice(&log[start..end]);
        }
    }
    out
}

/// [log] with those of [words] its snapshot has deleted there again as [rows] have them ([LearnState::remember]), what
/// was written since as it is, and so the English words of [rows] it has not, which leave no mark deleted. False, nothing
/// written, where it has none of them deleted.
pub fn with_rows(log: &[u8], words: &HashSet<Text>, rows: &[LearnRecord], to: &mut Vec<u8>) -> bool {
    let spans = spans(log);
    let (mut reader, mut state) = (Reader::new(), LearnState::new());
    let tail = spans.iter().find_map(|&span| {
        let r = decode(log, span, &mut reader)?;
        state.replay(&r);
        matches!(r, LearnRecord::Cut).then_some(span.1)
    });
    let Some(tail) = tail else { return false };
    let deleted: HashSet<Text> = words.iter().filter(|t| state.buried.contains(*t)).cloned().collect();
    let english: HashSet<Text> = rows
        .iter()
        .filter_map(|r| match r {
            LearnRecord::EnWordRow { word, .. } if !state.en_words.contains_key(word) => Some(word.clone()),
            _ => None,
        })
        .collect();
    if deleted.is_empty() && english.is_empty() {
        return false;
    }
    state.remember(&Gone::new(deleted), rows);
    state.remember_english(&english, rows);
    to.extend_from_slice(&log[..RecordFormat::HEADER_SIZE]);
    write_snapshot(&state, state.cut, &mut |b| to.extend(b), reader.kinds(), &|_| true);
    to.extend_from_slice(&log[tail..spans.last().map_or(tail, |s| s.1)]);
    true
}

/// [records] as a log of their own, and back; None for one that does not read to its end.
pub fn packed(records: &[LearnRecord]) -> Vec<u8> {
    let mut out = FORMAT.header();
    let (mut write, kinds) = (|b: Vec<u8>| out.extend(b), HashMap::new());
    let mut writer = SnapshotWriter::new(&mut write, &kinds);
    records.iter().for_each(|r| writer.write(r));
    out
}

pub fn unpacked(bytes: &[u8]) -> Option<Vec<LearnRecord>> {
    if !bytes.starts_with(&FORMAT.header()) {
        return None;
    }
    let spans = spans(bytes);
    if spans.last().map_or(RecordFormat::HEADER_SIZE, |s| s.1) != bytes.len() {
        return None;
    }
    let mut reader = Reader::new();
    Some(spans.into_iter().filter_map(|s| decode(bytes, s, &mut reader)).collect())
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
    use super::{clear_since, with_refused, without_import};
    use crate::learn::log::replay;
    use crate::learn::record::{Code, words};
    use crate::learn::records::{FORMAT, encode};
    use crate::learn::{Commit, LearnRecord, Row};
    use crate::text::{Text, lossy, u16s};

    #[test]
    fn a_refused_record_goes_where_it_was_learned_and_never_into_the_snapshot() {
        let day =
            |minute| encode(&LearnRecord::Forget { minute, day: 0, text: u16s("词"), older: false, buries: false });
        let log = [FORMAT.header(), day(1), encode(&LearnRecord::Cut), day(2), day(3)].concat();
        let with = |refused: &[(usize, Vec<u8>)]| with_refused(&log, refused);
        assert_eq!(with(&[]), log);
        let all = with(&[(9, day(4)), (1, day(5)), (1, day(6)), (0, day(7))]);
        let there = [day(1), encode(&LearnRecord::Cut), day(4), day(2), day(5), day(6), day(3), day(7)].concat();
        assert_eq!(all, [FORMAT.header(), there].concat());
    }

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

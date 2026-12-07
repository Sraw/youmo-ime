// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Merges a backup into the phone's learning (`BackupMerge`): counts take the per-day max, user settings (a first,
//! a pin) prefer the phone's, lists are unioned, so merging the same backup again changes nothing.
//!
//! Another install's typing days are shifted so its last is the phone's ([offset]), stored per install ([ORIGIN]) so
//! a later restore of the same backup lands on the same days. Seqs are not shifted: the merged `next_seq` is past
//! both. The backup's rows are applied first, so the phone's win on a shared key.

pub use crate::learn::control::log_rewrites::ORIGIN;

use super::learn_backup::ListedWord;
use crate::learn::DayCounts;
use crate::learn::habit_ranker;
use crate::learn::record::{Code, Head, LearnRecord, Take, Words};
use crate::learn::state::LearnState;
use crate::store::{DataIn, DataOut};
use crate::text::Text;
use crate::util::LinkedMap;
use std::collections::{HashMap, HashSet};
use std::io;

/// [phone] and [backup] as one state restored at [minute]; pins of [blocked] texts are dropped, and new import
/// batches are numbered past [last_batch] (`merge`). An error if a restore offset does not read.
pub fn merge(
    phone: &LearnState,
    backup: &LearnState,
    from: i64,
    same_install: bool,
    minute: i32,
    blocked: &HashSet<Text>,
    last_batch: i32,
) -> io::Result<LearnState> {
    let origins = origins(phone)?;
    let shift = if same_install { 0 } else { offset(phone, backup, origins.get(&from).copied()) };
    let today = phone.day.max(backup.day.wrapping_add(shift));
    // each side swept to its day first, so a day the phone swept is not counted again
    let pin_blocked = |r: &LearnRecord| matches!(r, LearnRecord::PinRow { text, .. } | LearnRecord::DemoteRow { text, .. } if blocked.contains(text));
    let ours: Vec<LearnRecord> =
        swept(phone.snapshot(phone.cut), today).into_iter().filter(|r| !is_origin(r) && !pin_blocked(r)).collect();
    let theirs_rows: Vec<LearnRecord> =
        backup.snapshot(backup.cut).into_iter().filter(|r| !is_origin(r) && !pin_blocked(r)).collect();
    let theirs = swept(
        renumbered(&ours, theirs_rows, phone.imports.last_id.max(last_batch))
            .into_iter()
            .map(|r| shifted(r, shift))
            .collect(),
        today,
    );
    let mut merged = LearnState::new();
    // a snapshot as of the restore; seq past both
    merged.apply(&LearnRecord::Head(Head {
        cut: minute,
        last_minute: phone.last_minute.max(minute),
        day: today,
        local_day: phone.local_day,
        next_seq: phone.next_seq.max(backup.next_seq),
        converted_day: -1,
        restored_minute: minute,
        converted_tables: Text::new(),
    }));
    for row in rows(ours, theirs) {
        if matches!(row, LearnRecord::Head(_) | LearnRecord::Cut) {
            continue;
        }
        merged.apply(&row);
    }
    merged.sweep_to(today);
    // one side's pin of a word the other demoted there: the pin, as a pin ends a demotion
    let pins: Vec<(Code, Words)> = merged.pins.iter().map(|(c, w)| (c.clone(), w.clone())).collect();
    for (code, pin) in pins {
        let Some(set) = merged.demoted.get_mut(&code) else { continue };
        set.retain(|w| !habit_ranker::matches(&pin, w));
        if set.is_empty() {
            merged.demoted.remove(&code);
        }
    }
    let mut all = origins;
    if !same_install {
        all.insert(from, shift);
    }
    for (id, offset) in all.iter() {
        merged.kept.push(origin(*id, *offset));
    }
    Ok(merged)
}

fn swept(rows: Vec<LearnRecord>, today: i32) -> Vec<LearnRecord> {
    let mut s = LearnState::new();
    for r in rows {
        match r {
            LearnRecord::Head(h) => s.apply(&LearnRecord::Head(Head { day: today, ..h })),
            r => s.apply(&r),
        };
    }
    s.sweep_to(today);
    s.snapshot(s.cut)
}

/// The day shift for [backup]: [stored] for its install unless that puts it past the phone's last day, else its
/// last day made the phone's (`offset`).
pub fn offset(phone: &LearnState, backup: &LearnState, stored: Option<i32>) -> i32 {
    stored.filter(|&s| backup.day.wrapping_add(s) <= phone.day).unwrap_or(phone.day.wrapping_sub(backup.day))
}

/// Each install's day offset the [state] keeps, in its order (`origins`); an error for one cut short.
pub fn origins(state: &LearnState) -> io::Result<LinkedMap<i64, i32>> {
    let mut out = LinkedMap::new();
    for r in &state.kept {
        if let LearnRecord::Unknown { kind: ORIGIN, fields } = r {
            let mut i = DataIn::new(fields);
            let read = i.long().and_then(|id| Ok((id, i.int()?)));
            let (id, offset) = read.map_err(|_| io::Error::from(io::ErrorKind::UnexpectedEof))?;
            out.insert(id, offset);
        }
    }
    Ok(out)
}

fn is_origin(r: &LearnRecord) -> bool {
    matches!(r, LearnRecord::Unknown { kind: ORIGIN, .. })
}

/// An install whose days are the log's own (offset 0): written by the install that opens it (`lineage`).
pub fn lineage(install: i64) -> LearnRecord {
    origin(install, 0)
}

fn origin(id: i64, offset: i32) -> LearnRecord {
    let mut out = DataOut::new();
    out.long(id);
    out.int(offset);
    LearnRecord::Unknown { kind: ORIGIN, fields: out.bytes }
}

// the backup's batches as the phone's (same file, day and size match); others get new ids past [last], so a phone
// batch undone and later restored does not lose its words
fn renumbered(ours: &[LearnRecord], theirs: Vec<LearnRecord>, last: i32) -> Vec<LearnRecord> {
    if !theirs.iter().any(|r| matches!(r, LearnRecord::BatchRow { .. })) {
        return theirs;
    }
    let mut known = HashMap::new();
    let mut highest = None;
    for r in ours {
        if let LearnRecord::BatchRow { id, file, local_day, count } = r {
            known.insert((file.clone(), *local_day, *count), *id);
            highest = Some(highest.map_or(*id, |h: i32| h.max(*id)));
        }
    }
    let mut next = highest.unwrap_or(0).max(last).wrapping_add(1);
    let mut ids = HashMap::new();
    for r in &theirs {
        if let LearnRecord::BatchRow { id, file, local_day, count } = r {
            let new = match known.get(&(file.clone(), *local_day, *count)) {
                Some(&k) => k,
                None => {
                    next = next.wrapping_add(1);
                    next.wrapping_sub(1)
                }
            };
            ids.insert(*id, new);
        }
    }
    theirs
        .into_iter()
        .map(|r| match r {
            LearnRecord::BatchRow { id, file, local_day, count } => {
                LearnRecord::BatchRow { id: ids[&id], file, local_day, count }
            }
            LearnRecord::ImportedRow { batch, order, text, reading } => match ids.get(&batch) {
                Some(&b) => LearnRecord::ImportedRow { batch: b, order, text, reading },
                None => LearnRecord::ImportedRow { batch, order, text, reading },
            },
            r => r,
        })
        .collect()
}

// batches first, then the phone's words, then the backup's: no word before its batch, and a shared word keeps the
// phone's batch
fn rows(ours: Vec<LearnRecord>, theirs: Vec<LearnRecord>) -> Vec<LearnRecord> {
    let mut out = Vec::new();
    let mut batch_ids = HashSet::new();
    for r in ours.iter().chain(&theirs) {
        if let LearnRecord::BatchRow { id, .. } = r
            && batch_ids.insert(*id)
        {
            out.push(r.clone());
        }
    }
    out.extend(ours.iter().filter(|r| matches!(r, LearnRecord::ImportedRow { .. })).cloned());
    out.extend(theirs.iter().filter(|r| matches!(r, LearnRecord::ImportedRow { .. })).cloned());
    let mut phone_by_key: LinkedMap<Key, LearnRecord> = LinkedMap::new();
    let mut phone_unkeyed = Vec::new();
    for r in ours {
        if imports(&r) {
            continue;
        }
        match key(&r) {
            Some(k) => {
                phone_by_key.insert(k, r);
            }
            None => phone_unkeyed.push(r),
        }
    }
    // LearnRecord has no Hash: equal records print alike (no float field, where -0.0 == 0.0 would not), so their
    // Debug text buckets them, == decides
    let mut unkeyed_by_text: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, r) in phone_unkeyed.iter().enumerate() {
        unkeyed_by_text.entry(format!("{r:?}")).or_default().push(i);
    }
    for r in theirs {
        if imports(&r) {
            continue;
        }
        let Some(k) = key(&r) else {
            // unkeyed rows (kept, a later build's): both sides', duplicates once
            let ours = unkeyed_by_text.get(&format!("{r:?}"));
            if !ours.is_some_and(|at| at.iter().any(|&i| phone_unkeyed[i] == r)) {
                out.push(r);
            }
            continue;
        };
        out.push(match phone_by_key.remove(&k) {
            None => r,
            Some(our) => both(our, r),
        });
    }
    out.extend(phone_by_key.iter().map(|(_, r)| r.clone()));
    out.extend(phone_unkeyed);
    out
}

fn imports(r: &LearnRecord) -> bool {
    matches!(r, LearnRecord::BatchRow { .. } | LearnRecord::ImportedRow { .. })
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Key {
    Stat(Code, Text, Text),
    Use(Text, Text),
    First(Code, Text),
    Pending(Text),
    Mine(Text),
    Pair(Text, Text, Text),
    Phrase(Text),
    Bar(Take),
    En(Text),
    EnPair(Text, Text),
    Table(Text, Text, Text),
    Pin(Code),
    Date(i32),
}

// every type named, no `_`: a new row type must decide how it merges
fn key(r: &LearnRecord) -> Option<Key> {
    use LearnRecord::*;
    Some(match r {
        StatRow { code, words, .. } => Key::Stat(code.clone(), words.text.clone(), words.reading.clone()),
        WordUseRow { text, reading, .. } => Key::Use(text.clone(), reading.clone()),
        FirstRow { code, prev, .. } => Key::First(code.clone(), prev.clone()),
        PendingRow { text, .. } => Key::Pending(text.clone()),
        MineRow { text, .. } => Key::Mine(text.clone()),
        PairRow { prev, next, next_reading, .. } => Key::Pair(prev.clone(), next.clone(), next_reading.clone()),
        PhraseRow { text, .. } => Key::Phrase(text.clone()),
        BarRow { take, .. } => Key::Bar(take.clone()),
        EnWordRow { word, .. } => Key::En(word.clone()),
        EnPairRow { prev, word, .. } => Key::EnPair(prev.clone(), word.clone()),
        TableWordRow { im, code, text, .. } => Key::Table(im.clone(), code.clone(), text.clone()),
        PinRow { code, .. } => Key::Pin(code.clone()),
        DateRow { day, .. } => Key::Date(*day),
        // equal rows kept once, others from both sides
        NoPredictRow { .. }
        | TableBlockRow { .. }
        | DemoteRow { .. }
        | Unknown { .. }
        | BatchRow { .. }
        | ImportedRow { .. }
        | Head(_)
        | Cut => return None,
        // events: never in a snapshot
        Commit(_)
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
        | Absorbed { .. } => return None,
    })
}

fn both(ours: LearnRecord, theirs: LearnRecord) -> LearnRecord {
    use LearnRecord::*;
    match (ours, theirs) {
        (
            StatRow { code, words, uses, corrections, older, first_seq },
            StatRow { uses: u, corrections: c, older: o, .. },
        ) => StatRow {
            code,
            words,
            uses: max(&uses, &u),
            corrections: max(&corrections, &c),
            older: older.max(o),
            first_seq,
        },
        (WordUseRow { text, reading, uses }, WordUseRow { uses: u, .. }) => {
            WordUseRow { text, reading, uses: max(&uses, &u) }
        }
        (MineRow { text, value: o }, MineRow { value: t, .. }) => {
            // another reading is another word: the phone's
            if t.reading != o.reading {
                MineRow { text, value: o }
            } else {
                let (since, since_seq) =
                    if t.since < o.since { (t.since, t.since_seq) } else { (o.since, o.since_seq) };
                let value = crate::learn::Mine {
                    since,
                    since_seq,
                    last_used_day: o.last_used_day.max(t.last_used_day),
                    last_used_local_day: o.last_used_local_day.max(t.last_used_local_day),
                    ..o
                };
                MineRow { text, value }
            }
        }
        (PairRow { prev, next, next_reading, count, last_day }, PairRow { count: c, last_day: d, .. }) => {
            PairRow { prev, next, next_reading, count: count.max(c), last_day: last_day.max(d) }
        }
        (PhraseRow { text, count, last_day }, PhraseRow { count: c, last_day: d, .. }) => {
            PhraseRow { text, count: count.max(c), last_day: last_day.max(d) }
        }
        (BarRow { take, count, last_day }, BarRow { count: c, last_day: d, .. }) => {
            BarRow { take, count: count.max(c), last_day: last_day.max(d) }
        }
        (EnWordRow { word, flags, uses }, EnWordRow { flags: f, uses: u, .. }) => {
            EnWordRow { word, flags: flags | f, uses: max(&uses, &u) }
        }
        (EnPairRow { prev, word, count, last_day }, EnPairRow { count: c, last_day: d, .. }) => {
            EnPairRow { prev, word, count: count.max(c), last_day: last_day.max(d) }
        }
        (TableWordRow { im, code, text, since }, TableWordRow { since: s, .. }) => {
            TableWordRow { im, code, text, since: since.min(s) }
        }
        (ours, _) => ours,
    }
}

fn max(a: &DayCounts, b: &DayCounts) -> DayCounts {
    let mut out = a.clone();
    for i in 0..b.len() {
        let day = b.day(i);
        let ours = (0..a.len()).find(|&j| a.day(j) == day).map_or(0, |j| a.count(j));
        if b.count(i) > ours {
            out.add(day, b.count(i).wrapping_sub(ours));
        }
    }
    out
}

fn shifted_counts(c: &DayCounts, by: i32) -> DayCounts {
    if by == 0 {
        return c.clone();
    }
    let mut out = DayCounts::new();
    for i in 0..c.len() {
        out.add(c.day(i).wrapping_add(by), c.count(i));
    }
    out
}

// every type named, no `_`: a new row with a typing day must not keep the other install's days
fn shifted(r: LearnRecord, by: i32) -> LearnRecord {
    use LearnRecord::*;
    if by == 0 {
        return r;
    }
    match r {
        StatRow { code, words, uses, corrections, older, first_seq } => StatRow {
            code,
            words,
            uses: shifted_counts(&uses, by),
            corrections: shifted_counts(&corrections, by),
            older,
            first_seq,
        },
        WordUseRow { text, reading, uses } => WordUseRow { text, reading, uses: shifted_counts(&uses, by) },
        FirstRow { code, prev, mut value } => {
            value.last_day = value.last_day.wrapping_add(by);
            FirstRow { code, prev, value }
        }
        PendingRow { text, mut value } => {
            value.first_day = value.first_day.wrapping_add(by);
            PendingRow { text, value }
        }
        MineRow { text, mut value } => {
            value.since = value.since.wrapping_add(by);
            value.last_used_day = value.last_used_day.wrapping_add(by);
            MineRow { text, value }
        }
        PairRow { prev, next, next_reading, count, last_day } => {
            PairRow { prev, next, next_reading, count, last_day: last_day.wrapping_add(by) }
        }
        BarRow { take, count, last_day } => BarRow { take, count, last_day: last_day.wrapping_add(by) },
        PhraseRow { text, count, last_day } => PhraseRow { text, count, last_day: last_day.wrapping_add(by) },
        EnWordRow { word, flags, uses } => EnWordRow { word, flags, uses: shifted_counts(&uses, by) },
        EnPairRow { prev, word, count, last_day } => {
            EnPairRow { prev, word, count, last_day: last_day.wrapping_add(by) }
        }
        TableWordRow { im, code, text, since } => TableWordRow { im, code, text, since: since.wrapping_add(by) },
        DateRow { day, local_day } => DateRow { day: day.wrapping_add(by), local_day },
        // no typing day (a batch's day is a calendar one), or unread
        r @ (Head(_)
        | Cut
        | PinRow { .. }
        | DemoteRow { .. }
        | NoPredictRow { .. }
        | TableBlockRow { .. }
        | BatchRow { .. }
        | ImportedRow { .. }
        | Unknown { .. }) => r,
        r @ (Commit(_)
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
        | Absorbed { .. }) => r,
    }
}

/// Words to add and block so the phone's lists take in the backup's; a word on both of the backup's lists is
/// blocked (`lists`).
pub fn lists(
    phone_added: &[ListedWord],
    phone_blocked: &[ListedWord],
    added: &[ListedWord],
    blocked: &[ListedWord],
) -> (Vec<ListedWord>, Vec<ListedWord>) {
    let ours: HashSet<&ListedWord> = phone_added.iter().chain(phone_blocked).collect();
    let block = distinct(blocked.iter().filter(|w| !ours.contains(w)));
    let blocking: HashSet<&ListedWord> = blocked.iter().collect();
    let add = distinct(added.iter().filter(|w| !ours.contains(w) && !blocking.contains(w)));
    (add, block)
}

fn distinct<'a>(words: impl Iterator<Item = &'a ListedWord>) -> Vec<ListedWord> {
    let mut seen = HashSet::new();
    words.filter(|w| seen.insert(*w)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::u16s;

    #[test]
    fn unkeyed_rows_of_both_sides_come_once_the_backups_new_ones_first() {
        let np = |p: &str, t: &str| LearnRecord::NoPredictRow { prev: u16s(p), text: u16s(t) };
        let tb = |c: &str| LearnRecord::TableBlockRow { im: u16s("wubi"), code: u16s(c), text: u16s("工") };
        let ours = vec![np("a", "b"), tb("a")];
        let theirs = vec![np("a", "b"), np("a", "c"), tb("a"), tb("aa"), np("a", "c")];
        assert_eq!(rows(ours, theirs), vec![np("a", "c"), tb("aa"), np("a", "c"), np("a", "b"), tb("a")]);
    }
}

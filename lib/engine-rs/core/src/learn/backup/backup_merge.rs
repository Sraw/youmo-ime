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
    // deleted there, imported here: wanted again
    let imported =
        |r: &LearnRecord| matches!(r, LearnRecord::BuriedRow { text } if !phone.imports.places_of(text).is_empty());
    let theirs_rows: Vec<LearnRecord> =
        backup.snapshot(backup.cut).into_iter().filter(|r| !is_origin(r) && !pin_blocked(r) && !imported(r)).collect();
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
    Run(Text),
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
        RunRow { text, .. } => Key::Run(text.clone()),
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
        | BuriedRow { .. }
        | TableBlockRow { .. }
        | DemoteRow { .. }
        | FirstsMovedRow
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
        | FirstsMoved { .. }
        | RunTyped { .. }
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
        (WordUseRow { text, reading, uses, last }, WordUseRow { uses: u, .. }) => {
            WordUseRow { text, reading, uses: max(&uses, &u), last }
        }
        (RunRow { text, uses, last }, RunRow { uses: u, .. }) => RunRow { text, uses: max(&uses, &u), last },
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
        WordUseRow { text, reading, uses, last } => WordUseRow { text, reading, uses: shifted_counts(&uses, by), last },
        RunRow { text, uses, last } => RunRow { text, uses: shifted_counts(&uses, by), last },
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
        | FirstsMovedRow
        | NoPredictRow { .. }
        | BuriedRow { .. }
        | TableBlockRow { .. }
        | BatchRow { .. }
        | ImportedRow { .. }
        | Unknown { .. }) => r,
        r @ (Commit(_)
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
        | FirstsMoved { .. }
        | RunTyped { .. }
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
    use crate::learn::record::words;
    use crate::text::u16s;

    #[test]
    fn unkeyed_rows_of_both_sides_come_once_the_backups_new_ones_first() {
        let np = |p: &str, t: &str| LearnRecord::NoPredictRow { prev: u16s(p), text: u16s(t) };
        let tb = |c: &str| LearnRecord::TableBlockRow { im: u16s("wubi"), code: u16s(c), text: u16s("工") };
        let ours = vec![np("a", "b"), tb("a")];
        let theirs = vec![np("a", "b"), np("a", "c"), tb("a"), tb("aa"), np("a", "c")];
        assert_eq!(rows(ours, theirs), vec![np("a", "c"), tb("aa"), np("a", "c"), np("a", "b"), tb("a")]);
    }

    #[test]
    fn a_word_the_backup_has_deleted_and_the_phone_imported_stays_no_deleted_one() {
        let text = |t: &str| u16s(t);
        let imported = || {
            let batch = LearnRecord::BatchRow { id: 1, file: text("a"), local_day: 1, count: 1 };
            vec![batch, LearnRecord::ImportedRow { batch: 1, order: 0, text: text("妮浩"), reading: text("ni hao") }]
        };
        let buried = || ["妮浩", "尼好"].map(|t| LearnRecord::BuriedRow { text: text(t) }).to_vec();
        let merged = merge(&state(9, imported()), &state(9, buried()), 7, false, 1001, &HashSet::new(), 1).unwrap();
        assert_eq!(merged.buried, HashSet::from([text("尼好")]));
        // the phone's own deletion stays, though the backup has it imported
        let merged = merge(&state(9, buried()), &state(9, imported()), 7, false, 1001, &HashSet::new(), 1).unwrap();
        assert_eq!(merged.buried.len(), 2);
    }

    fn state(day: i32, rows: Vec<LearnRecord>) -> LearnState {
        let mut state = LearnState::new();
        state.apply(&LearnRecord::Head(Head {
            cut: -1,
            last_minute: 1000,
            day,
            local_day: 20_000 + day,
            next_seq: 100,
            converted_day: -1,
            restored_minute: -1,
            converted_tables: Text::new(),
        }));
        rows.iter().for_each(|r| {
            state.apply(r);
        });
        state
    }

    fn code(keys: &str) -> Code {
        Code::new(u16s("qp"), u16s(keys))
    }

    fn used(text: &str, uses: &[(i32, i32)]) -> LearnRecord {
        let (uses, corrections) = (DayCounts::of(uses), DayCounts::new());
        LearnRecord::StatRow { code: code("ni"), words: words(text, "ni"), uses, corrections, older: 0, first_seq: 1 }
    }

    fn uses(state: &LearnState, text: &str) -> Vec<(i32, i32)> {
        let text = u16s(text);
        let of = state.stats().iter().find(|(k, _)| k.text == text);
        of.map_or(Vec::new(), |(_, s)| (0..s.uses.len()).map(|i| (s.uses.day(i), s.uses.count(i))).collect())
    }

    fn merged(phone: &LearnState, backup: &LearnState, blocked: &[&str]) -> LearnState {
        let blocked = blocked.iter().map(|t| u16s(t)).collect();
        merge(phone, backup, 2, false, 2000, &blocked, 0).unwrap()
    }

    #[test]
    fn a_word_of_another_reading_is_another_word_and_the_phones_stays() {
        let mine = |text: &str, reading: &str, since: i32, last: i32| LearnRecord::MineRow {
            text: u16s(text),
            value: crate::learn::Mine {
                reading: u16s(reading),
                how: crate::learn::Mine::FORMED,
                since,
                since_seq: since as i64,
                last_used_day: last,
                last_used_local_day: last,
                last_by: 0,
            },
        };
        let phone = state(10, vec![mine("拟好", "ni hao", 5, 9), mine("好星", "hao xing", 6, 6)]);
        let backup = state(10, vec![mine("拟好", "ni hao", 2, 4), mine("好星", "hao xin", 1, 1)]);
        let merged = merged(&phone, &backup, &[]);
        let of = |text: &str| {
            let m = &merged.mine[&u16s(text)];
            (crate::text::lossy(&m.reading), m.since, m.last_used_day)
        };
        assert_eq!(of("拟好"), ("ni hao".into(), 2, 9), "at its earliest and its latest");
        assert_eq!(of("好星"), ("hao xing".into(), 6, 6));
    }

    #[test]
    fn an_installs_backup_restored_again_lands_on_the_same_days_and_a_newer_one_on_the_phones_last() {
        let phone = state(40, vec![used("你", &[(40, 1)])]);
        let backup = state(100, vec![used("拟", &[(95, 2), (100, 1)])]);
        let once = merged(&phone, &backup, &[]);
        assert_eq!(uses(&once, "拟"), [(35, 2), (40, 1)]);
        let mut later = LearnState::new();
        for r in once.snapshot(once.cut) {
            later.apply(&match r {
                LearnRecord::Head(h) => LearnRecord::Head(Head { day: 43, ..h }),
                r => r,
            });
        }
        let twice = merged(&later, &backup, &[]);
        assert_eq!((twice.day, uses(&twice, "拟")), (43, vec![(35, 2), (40, 1)]));
        // one the stored offset would put past the phone's day
        let third = merged(&twice, &state(110, vec![used("拟", &[(110, 5)])]), &[]);
        assert_eq!(uses(&third, "拟"), [(35, 2), (40, 1), (43, 5)]);
        assert_eq!(origins(&third).unwrap().get(&2), Some(&-67));
    }

    #[test]
    fn an_installs_own_backup_puts_its_days_back_and_anothers_are_moved_with_their_dates() {
        let date = |day: i32, local_day: i32| LearnRecord::DateRow { day, local_day };
        let backup = state(100, vec![used("拟", &[(95, 2), (100, 1)]), date(95, 20_370), date(100, 20_380)]);
        // cleared since: its typing days start anew
        let own = merge(&LearnState::new(), &backup, 1, true, 2000, &HashSet::new(), 0).unwrap();
        assert_eq!((own.day, uses(&own, "拟")), (100, vec![(95, 2), (100, 1)]));
        assert_eq!((own.dates.get(&95), own.dates.get(&100)), (Some(&20_370), Some(&20_380)));
        let moved = merged(&state(40, vec![date(40, 20_400)]), &backup, &[]);
        assert_eq!((moved.day, uses(&moved, "拟")), (40, vec![(35, 2), (40, 1)]));
        assert_eq!((moved.dates.get(&35), moved.dates.get(&40)), (Some(&20_370), Some(&20_400)));
    }

    // @Uat("PR-74")
    #[test]
    fn a_pin_ends_the_other_sides_demotion_of_its_word_and_a_blocked_word_is_neither() {
        let pin =
            |keys: &str, text: &str| LearnRecord::PinRow { code: code(keys), text: u16s(text), reading: u16s(keys) };
        let demoted =
            |keys: &str, text: &str| LearnRecord::DemoteRow { code: code(keys), text: u16s(text), reading: u16s(keys) };
        let phone = state(10, vec![demoted("shi", "是"), demoted("ni", "拟"), pin("ni", "你"), pin("huai", "坏")]);
        let theirs = vec![
            demoted("shi", "是"),
            demoted("shi", "时"),
            demoted("ni", "你"),
            demoted("ni", "泥"),
            demoted("hao", "好"),
            pin("ma", "骂"),
        ];
        // one side's alone under a code: none left there
        let phone_pins_hao = {
            let mut phone = phone;
            phone.apply(&pin("hao", "好"));
            phone
        };
        let merged = merged(&phone_pins_hao, &state(100, theirs), &["泥", "坏", "骂"]);
        let left = |keys: &str| merged.demoted.get(&code(keys)).cloned();
        let shi = left("shi").unwrap();
        assert!(shi.len() == 2 && shi.contains(&words("是", "shi")) && shi.contains(&words("时", "shi")), "{shi:?}");
        assert_eq!(left("ni"), Some(vec![words("拟", "ni")]));
        assert_eq!(left("hao"), None);
        assert_eq!(merged.pins.get(&code("ni")), Some(&words("你", "ni")));
        assert!(merged.pins.get(&code("huai")).is_none() && merged.pins.get(&code("ma")).is_none());
    }
}

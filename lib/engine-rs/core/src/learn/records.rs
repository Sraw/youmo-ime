// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `learn.log`'s records as bytes (`LearnRecords`): the same types, fields and order as the Kotlin engine's, so
//! either reads and writes the other's log. See the Kotlin object for the format's rules (types never reused,
//! fields appended only at a type's end, records this build does not read kept as they are).

use super::DayCounts;
use super::record::{Before, Code, First, LearnRecord, Mine, Pending, Row, Take, Word, Words};
use crate::store::{DataIn, DataOut, IoError, IoResult, RecordFormat};
use crate::text::Text;
use std::collections::HashMap;

pub static FORMAT: RecordFormat = RecordFormat::new(b"FXLR", 1);

pub const COMMIT: i8 = 1;
pub const UNDO: i8 = 2;
pub const PIN: i8 = 3;
pub const FORGET: i8 = 4;
pub const NO_PREDICT: i8 = 5;
pub const TABLE_ORDER_RESET: i8 = 6;
pub const EN_COMMIT: i8 = 7;
pub const EN_FORGET: i8 = 8;
pub const EN_ADD: i8 = 9;
pub const RESTORED: i8 = 10;
pub const IMPORT_BATCH: i8 = 11;
pub const IMPORTED: i8 = 12;
pub const IMPORT_UNDO: i8 = 13;
pub const ABSORBED: i8 = 14;
/// The most rows per [ABSORBED] record.
pub const ABSORBED_ROWS: usize = 200;
pub const TABLE_BLOCK: i8 = 15;
pub const PHRASE_FORGET: i8 = 16;
pub const TABLE_FORGET: i8 = 17;
pub const DEMOTE: i8 = 18;
pub const EN_CORRECT: i8 = 28;
pub const HEAD: i8 = 32;
pub const KIND: i8 = 33;
pub const STAT_ROW: i8 = 34;
pub const FIRST_OF: i8 = 35;
pub const PENDING_ROW: i8 = 36;
pub const MINE_ROW: i8 = 37;
pub const PAIR_ROW: i8 = 38;
pub const PIN_ROW: i8 = 39;
pub const BAR_ROW: i8 = 40;
pub const EN_WORD_ROW: i8 = 41;
pub const EN_PAIR_ROW: i8 = 42;
pub const TABLE_WORD_ROW: i8 = 43;
pub const NO_PREDICT_ROW: i8 = 44;
pub const CUT: i8 = 45;
pub const BATCH_ROW: i8 = 46;
pub const IMPORTED_ROW: i8 = 47;
pub const WORD_USE_ROW: i8 = 48;
pub const PHRASE_ROW: i8 = 49;
pub const DEMOTE_ROW: i8 = 50;
pub const TABLE_BLOCK_ROW: i8 = 65;
pub const DATE_ROW: i8 = 80;

/// [record] as one log record; an event, or a row that names no kind. Panics for a row naming a kind, as Kotlin's
/// `error`, and for a text too long to write.
pub fn encode(record: &LearnRecord) -> Vec<u8> {
    try_encode(record).expect("a text too long for a record")
}

/// [encode], or None for a record with a text past 64 KB as UTF-8, where Kotlin's `writeUTF` throws.
pub fn try_encode(record: &LearnRecord) -> Option<Vec<u8>> {
    encode_with(record, &mut |_| panic!("a snapshot row needs its kinds"))
}

fn encode_with(record: &LearnRecord, kind: &mut dyn FnMut(&Text) -> i32) -> Option<Vec<u8>> {
    if let LearnRecord::Unknown { kind: t, fields } = record {
        return Some(FORMAT.record(*t, fields));
    }
    let mut out = DataOut::new();
    fields(&mut out, record, kind);
    (!out.too_long).then(|| FORMAT.record(type_of(record), &out.bytes))
}

fn type_of(record: &LearnRecord) -> i8 {
    use LearnRecord::*;
    match record {
        Commit(_) => COMMIT,
        Undo { .. } => UNDO,
        Pin { .. } => PIN,
        Demote { .. } => DEMOTE,
        Forget { .. } => FORGET,
        PhraseForget { .. } => PHRASE_FORGET,
        NoPredict { .. } => NO_PREDICT,
        TableOrderReset { .. } => TABLE_ORDER_RESET,
        TableBlock { .. } => TABLE_BLOCK,
        TableForget { .. } => TABLE_FORGET,
        EnCommit(_) => EN_COMMIT,
        EnForget { .. } => EN_FORGET,
        EnAdd { .. } => EN_ADD,
        EnCorrect { .. } => EN_CORRECT,
        Restored { .. } => RESTORED,
        ImportBatch { .. } => IMPORT_BATCH,
        Imported { .. } => IMPORTED,
        ImportUndo { .. } => IMPORT_UNDO,
        Absorbed { .. } => ABSORBED,
        _ => row_type(record),
    }
}

fn row_type(record: &LearnRecord) -> i8 {
    use LearnRecord::*;
    match record {
        Head(_) => HEAD,
        StatRow { .. } => STAT_ROW,
        FirstRow { .. } => FIRST_OF,
        PendingRow { .. } => PENDING_ROW,
        MineRow { .. } => MINE_ROW,
        PairRow { .. } => PAIR_ROW,
        PinRow { .. } => PIN_ROW,
        BarRow { .. } => BAR_ROW,
        EnWordRow { .. } => EN_WORD_ROW,
        EnPairRow { .. } => EN_PAIR_ROW,
        TableWordRow { .. } => TABLE_WORD_ROW,
        NoPredictRow { .. } => NO_PREDICT_ROW,
        Cut => CUT,
        BatchRow { .. } => BATCH_ROW,
        ImportedRow { .. } => IMPORTED_ROW,
        WordUseRow { .. } => WORD_USE_ROW,
        DateRow { .. } => DATE_ROW,
        TableBlockRow { .. } => TABLE_BLOCK_ROW,
        PhraseRow { .. } => PHRASE_ROW,
        DemoteRow { .. } => DEMOTE_ROW,
        Unknown { kind, .. } => *kind,
        _ => panic!("not a row: {record:?}"),
    }
}

fn stamp(o: &mut DataOut, seq: i64, minute: i32, day: i32, local_day: i32) {
    o.long(seq);
    o.int(minute);
    o.int(day);
    o.int(local_day);
}

fn fields(o: &mut DataOut, r: &LearnRecord, kind: &mut dyn FnMut(&Text) -> i32) {
    use LearnRecord::*;
    match r {
        Commit(c) => {
            stamp(o, c.seq, c.minute, c.day, c.local_day);
            o.byte(c.flags);
            o.short(c.rows.len() as i32);
            for row in &c.rows {
                write_row(o, row);
            }
            o.byte(c.takes.len() as i32);
            for t in &c.takes {
                take(o, t);
            }
            // only when present: an older reader stops before it
            if !c.continued.is_empty() {
                o.utf(&c.continued);
            }
        }
        Undo { undone_seq, minute, day, local_day, undone, befores } => {
            stamp(o, *undone_seq, *minute, *day, *local_day);
            let nested = encode(undone);
            o.int(nested.len() as i32);
            o.write(&nested);
            o.short(befores.len() as i32);
            for b in befores {
                before(o, b);
            }
        }
        Pin { minute, day, code: c, text, reading, on } | Demote { minute, day, code: c, text, reading, on } => {
            o.int(*minute);
            o.int(*day);
            code(o, c);
            o.utf(text);
            o.utf(reading);
            o.boolean(*on);
        }
        Forget { minute, day, text, older } => {
            o.int(*minute);
            o.int(*day);
            o.utf(text);
            o.boolean(!older);
        }
        PhraseForget { minute, text } | EnForget { minute, word: text } | EnCorrect { minute, word: text } => {
            o.int(*minute);
            o.utf(text);
        }
        NoPredict { minute, prev, text, on } => {
            o.int(*minute);
            o.utf(prev);
            o.utf(text);
            o.boolean(*on);
        }
        TableOrderReset { minute, im } => {
            o.int(*minute);
            o.utf(im);
        }
        TableBlock { minute, im, code, text, on } => {
            o.int(*minute);
            o.utf(im);
            o.utf(code);
            o.utf(text);
            o.boolean(*on);
        }
        TableForget { minute, im, code, text } => {
            o.int(*minute);
            o.utf(im);
            o.utf(code);
            o.utf(text);
        }
        EnCommit(c) => {
            stamp(o, c.seq, c.minute, c.day, c.local_day);
            o.byte(c.flags);
            o.utf(&c.prev);
            o.utf(&c.word);
            o.utf(&c.typed);
            o.byte(c.how);
        }
        EnAdd { minute, word, on } => {
            o.int(*minute);
            o.utf(word);
            o.boolean(*on);
        }
        Restored { minute } => o.int(*minute),
        ImportBatch { id, file, local_day, count } => batch(o, *id, file, *local_day, *count),
        Imported { batch, order, text, reading } => imported(o, *batch, *order, text, reading),
        ImportUndo { batch } => o.int(*batch),
        Absorbed { minute, added, removed, remembered } => {
            o.int(*minute);
            for rows in [added, removed] {
                o.int(rows.len() as i32);
                for row in rows {
                    o.byte(row_type(row) as i32);
                    row_fields(o, row, &mut |_| panic!("an absorbed row names no kind"));
                }
            }
            if *remembered {
                o.boolean(true);
            }
        }
        _ => row_fields(o, r, kind),
    }
}

fn row_fields(o: &mut DataOut, r: &LearnRecord, kind: &mut dyn FnMut(&Text) -> i32) {
    use LearnRecord::*;
    match r {
        Head(h) => {
            o.int(h.cut);
            o.int(h.last_minute);
            o.int(h.day);
            o.int(h.local_day);
            o.long(h.next_seq);
            o.int(h.converted_day);
            o.int(h.restored_minute);
            o.utf(&h.converted_tables);
        }
        StatRow { code, words: w, uses, corrections, older, first_seq } => {
            o.short(kind(&code.kind));
            o.utf(&code.keys);
            words(o, Some(w));
            days(o, uses);
            days(o, corrections);
            o.int(*older);
            o.long(*first_seq);
        }
        FirstRow { code, prev, value } => {
            o.short(kind(&code.kind));
            o.utf(&code.keys);
            o.utf(prev);
            first(o, value);
        }
        PendingRow { text, value } => {
            o.utf(text);
            pending(o, value);
        }
        MineRow { text, value } => {
            o.utf(text);
            mine(o, value);
        }
        PairRow { prev, next, next_reading, count, last_day } => {
            o.utf(prev);
            o.utf(next);
            o.utf(next_reading);
            o.int(*count);
            o.int(*last_day);
        }
        DemoteRow { code: c, text, reading } => {
            code(o, c);
            o.utf(text);
            o.utf(reading);
        }
        PinRow { code, text, reading } => {
            o.short(kind(&code.kind));
            o.utf(&code.keys);
            o.utf(text);
            o.utf(reading);
        }
        BarRow { take: t, count, last_day } => {
            take(o, t);
            o.int(*count);
            o.int(*last_day);
        }
        EnWordRow { word, flags, uses } => {
            o.utf(word);
            o.byte(*flags);
            days(o, uses);
        }
        EnPairRow { prev, word, count, last_day } => {
            o.utf(prev);
            o.utf(word);
            o.int(*count);
            o.int(*last_day);
        }
        TableWordRow { im, code, text, since } => {
            o.utf(im);
            o.utf(code);
            o.utf(text);
            o.int(*since);
        }
        NoPredictRow { prev, text } => {
            o.utf(prev);
            o.utf(text);
        }
        Cut => {}
        BatchRow { id, file, local_day, count } => batch(o, *id, file, *local_day, *count),
        ImportedRow { batch, order, text, reading } => imported(o, *batch, *order, text, reading),
        WordUseRow { text, reading, uses } => {
            o.utf(text);
            o.utf(reading);
            days(o, uses);
        }
        DateRow { day, local_day } => {
            o.int(*day);
            o.int(*local_day);
        }
        TableBlockRow { im, code, text } => {
            o.utf(im);
            o.utf(code);
            o.utf(text);
        }
        PhraseRow { text, count, last_day } => {
            o.utf(text);
            o.int(*count);
            o.int(*last_day);
        }
        Unknown { fields, .. } => o.write(fields),
        _ => panic!("not a row: {r:?}"),
    }
}

fn code(o: &mut DataOut, c: &Code) {
    o.utf(&c.kind);
    o.utf(&c.keys);
}

fn words(o: &mut DataOut, w: Option<&Words>) {
    let list = w.map(|w| w.list.as_slice()).unwrap_or_default();
    o.short(list.len() as i32);
    for w in list {
        o.utf(&w.text);
        o.utf(&w.reading);
    }
}

fn write_row(o: &mut DataOut, r: &Row) {
    o.byte(r.flags);
    code(o, &r.code);
    o.utf(&r.prev);
    words(o, Some(&r.words));
    o.byte(r.how as i32);
    o.byte(r.origin);
    o.utf(&r.shown);
}

fn take(o: &mut DataOut, t: &Take) {
    o.utf(&t.layout);
    o.utf(&t.digits);
    o.utf(&t.syllable);
}

fn days(o: &mut DataOut, d: &DayCounts) {
    o.short(d.len() as i32);
    for i in 0..d.len() {
        o.int(d.day(i));
        o.short(d.count(i));
    }
}

fn first(o: &mut DataOut, f: &First) {
    words(o, f.first.as_ref());
    o.short(f.set.len() as i32);
    for w in &f.set {
        words(o, Some(w));
    }
    o.int(f.last_day);
    o.long(f.last_by);
}

fn pending(o: &mut DataOut, p: &Pending) {
    o.utf(&p.reading);
    o.int(p.first_day);
    o.long(p.last_by);
}

fn mine(o: &mut DataOut, m: &Mine) {
    o.utf(&m.reading);
    o.byte(m.how);
    o.int(m.since);
    o.long(m.since_seq);
    o.int(m.last_used_day);
    o.int(m.last_used_local_day);
    o.long(m.last_by);
}

fn before(o: &mut DataOut, b: &Before) {
    match b {
        Before::OfFirst { code: c, prev, value } => {
            o.byte(FIRST_OF as i32);
            o.boolean(value.is_some());
            code(o, c);
            o.utf(prev);
            if let Some(f) = value {
                first(o, f);
            }
        }
        Before::OfPending { text, value } => {
            o.byte(PENDING_ROW as i32);
            o.boolean(value.is_some());
            o.utf(text);
            if let Some(p) = value {
                pending(o, p);
            }
        }
        Before::OfMine { text, value } => {
            o.byte(MINE_ROW as i32);
            o.boolean(value.is_some());
            o.utf(text);
            if let Some(m) = value {
                mine(o, m);
            }
        }
    }
}

fn batch(o: &mut DataOut, id: i32, file: &[u16], local_day: i32, count: i32) {
    o.int(id);
    o.utf(file);
    o.int(local_day);
    o.int(count);
}

fn imported(o: &mut DataOut, batch: i32, order: i32, text: &[u16], reading: &[u16]) {
    o.int(batch);
    o.int(order);
    o.utf(text);
    o.utf(reading);
}

fn bad<T>(what: &str) -> IoResult<T> {
    Err(IoError(what.into()))
}

/// Kotlin's `List(n) { }`: a negative size throws.
fn list<T>(n: i32, mut each: impl FnMut() -> IoResult<T>) -> IoResult<Vec<T>> {
    if n < 0 {
        return bad("negative size");
    }
    (0..n).map(|_| each()).collect()
}

/// Reads records as one log has them: the kinds a snapshot's rows name, as its [KIND] rows say (`Reader`).
#[derive(Default)]
pub struct Reader {
    named: HashMap<i32, Text>,
}

impl Reader {
    pub fn new() -> Self {
        Reader::default()
    }

    /// The kinds the last snapshot read named, by id.
    pub fn kinds(&self) -> &HashMap<i32, Text> {
        &self.named
    }

    /// None for a [KIND] row; one that does not read is [LearnRecord::Unknown], its fields as they are.
    pub fn decode(&mut self, kind: i8, fields: &[u8]) -> Option<LearnRecord> {
        let mut input = DataIn::new(fields);
        let read = if kind >= HEAD { self.row(kind, &mut input) } else { self.event(kind, &mut input).map(Some) };
        read.unwrap_or_else(|_| Some(LearnRecord::Unknown { kind, fields: fields.to_vec() }))
    }

    fn event(&mut self, kind: i8, i: &mut DataIn) -> IoResult<LearnRecord> {
        use LearnRecord::*;
        Ok(match kind {
            COMMIT => Commit(super::record::Commit {
                seq: i.long()?,
                minute: i.int()?,
                day: i.int()?,
                local_day: i.int()?,
                flags: i.unsigned_byte()?,
                rows: list(i.unsigned_short()?, || read_row(i))?,
                takes: list(i.unsigned_byte()?, || read_take(i))?,
                continued: if i.available() > 0 { i.utf()? } else { Text::new() },
            }),
            UNDO => {
                let (undone_seq, minute, day, local_day) = (i.long()?, i.int()?, i.int()?, i.int()?);
                let n = i.int()?;
                if n < 0 {
                    return bad("negative array size");
                }
                let nested_bytes = i.fully(n as usize)?;
                let undone = Box::new(nested(nested_bytes)?);
                let befores = list(i.unsigned_short()?, || read_before(i))?;
                Undo { undone_seq, minute, day, local_day, undone, befores }
            }
            PIN => Pin {
                minute: i.int()?,
                day: i.int()?,
                code: read_code(i)?,
                text: i.utf()?,
                reading: i.utf()?,
                on: i.boolean()?,
            },
            FORGET => {
                let (minute, day, text) = (i.int()?, i.int()?, i.utf()?);
                let older = i.available() == 0 || !i.boolean()?;
                Forget { minute, day, text, older }
            }
            NO_PREDICT => NoPredict { minute: i.int()?, prev: i.utf()?, text: i.utf()?, on: i.boolean()? },
            TABLE_ORDER_RESET => TableOrderReset { minute: i.int()?, im: i.utf()? },
            EN_COMMIT => EnCommit(super::record::EnCommit {
                seq: i.long()?,
                minute: i.int()?,
                day: i.int()?,
                local_day: i.int()?,
                flags: i.unsigned_byte()?,
                prev: i.utf()?,
                word: i.utf()?,
                typed: i.utf()?,
                how: i.unsigned_byte()?,
            }),
            EN_FORGET => EnForget { minute: i.int()?, word: i.utf()? },
            EN_ADD => EnAdd { minute: i.int()?, word: i.utf()?, on: i.boolean()? },
            RESTORED => Restored { minute: i.int()? },
            IMPORT_BATCH => ImportBatch { id: i.int()?, file: i.utf()?, local_day: i.int()?, count: i.int()? },
            IMPORTED => Imported { batch: i.int()?, order: i.int()?, text: i.utf()?, reading: i.utf()? },
            IMPORT_UNDO => ImportUndo { batch: i.int()? },
            ABSORBED => {
                let minute = i.int()?;
                let added = self.absorbed(i)?;
                let removed = self.absorbed(i)?;
                let remembered = i.available() > 0 && i.boolean()?;
                Absorbed { minute, added, removed, remembered }
            }
            TABLE_BLOCK => {
                TableBlock { minute: i.int()?, im: i.utf()?, code: i.utf()?, text: i.utf()?, on: i.boolean()? }
            }
            PHRASE_FORGET => PhraseForget { minute: i.int()?, text: i.utf()? },
            TABLE_FORGET => TableForget { minute: i.int()?, im: i.utf()?, code: i.utf()?, text: i.utf()? },
            EN_CORRECT => EnCorrect { minute: i.int()?, word: i.utf()? },
            DEMOTE => Demote {
                minute: i.int()?,
                day: i.int()?,
                code: read_code(i)?,
                text: i.utf()?,
                reading: i.utf()?,
                on: i.boolean()?,
            },
            _ => Unknown { kind, fields: i.rest().to_vec() },
        })
    }

    fn absorbed(&mut self, i: &mut DataIn) -> IoResult<Vec<LearnRecord>> {
        let n = i.int()?;
        list(n, || {
            let kind = i.byte()?;
            // checkNotNull: a KIND row here is an error
            self.row(kind, i)?.ok_or_else(|| IoError("a kind in an absorbed record".into()))
        })
    }

    fn row(&mut self, kind: i8, i: &mut DataIn) -> IoResult<Option<LearnRecord>> {
        use LearnRecord::*;
        Ok(Some(match kind {
            HEAD => {
                // a snapshot starts: its kinds are its own
                self.named.clear();
                Head(super::record::Head {
                    cut: i.int()?,
                    last_minute: i.int()?,
                    day: i.int()?,
                    local_day: i.int()?,
                    next_seq: i.long()?,
                    converted_day: if i.available() > 0 { i.int()? } else { -1 },
                    restored_minute: if i.available() > 0 { i.int()? } else { -1 },
                    converted_tables: if i.available() > 0 { i.utf()? } else { Text::new() },
                })
            }
            KIND => {
                let (id, tag) = (i.unsigned_short()?, i.utf()?);
                self.named.insert(id, tag);
                return Ok(None);
            }
            STAT_ROW => StatRow {
                code: Code::new(self.kind(i)?, i.utf()?),
                words: read_words(i)?,
                uses: read_days(i)?,
                corrections: read_days(i)?,
                older: i.int()?,
                first_seq: if i.available() > 0 { i.long()? } else { 0 },
            },
            FIRST_OF => FirstRow { code: Code::new(self.kind(i)?, i.utf()?), prev: i.utf()?, value: read_first(i)? },
            PENDING_ROW => PendingRow { text: i.utf()?, value: read_pending(i)? },
            MINE_ROW => MineRow { text: i.utf()?, value: read_mine(i)? },
            PAIR_ROW => {
                PairRow { prev: i.utf()?, next: i.utf()?, next_reading: i.utf()?, count: i.int()?, last_day: i.int()? }
            }
            PIN_ROW => PinRow { code: Code::new(self.kind(i)?, i.utf()?), text: i.utf()?, reading: i.utf()? },
            BAR_ROW => BarRow { take: read_take(i)?, count: i.int()?, last_day: i.int()? },
            CUT => Cut,
            EN_WORD_ROW => EnWordRow { word: i.utf()?, flags: i.unsigned_byte()?, uses: read_days(i)? },
            EN_PAIR_ROW => EnPairRow { prev: i.utf()?, word: i.utf()?, count: i.int()?, last_day: i.int()? },
            TABLE_WORD_ROW => TableWordRow { im: i.utf()?, code: i.utf()?, text: i.utf()?, since: i.int()? },
            NO_PREDICT_ROW => NoPredictRow { prev: i.utf()?, text: i.utf()? },
            BATCH_ROW => BatchRow { id: i.int()?, file: i.utf()?, local_day: i.int()?, count: i.int()? },
            IMPORTED_ROW => ImportedRow { batch: i.int()?, order: i.int()?, text: i.utf()?, reading: i.utf()? },
            WORD_USE_ROW => WordUseRow { text: i.utf()?, reading: i.utf()?, uses: read_days(i)? },
            DATE_ROW => DateRow { day: i.int()?, local_day: i.int()? },
            TABLE_BLOCK_ROW => TableBlockRow { im: i.utf()?, code: i.utf()?, text: i.utf()? },
            PHRASE_ROW => PhraseRow { text: i.utf()?, count: i.int()?, last_day: i.int()? },
            DEMOTE_ROW => DemoteRow { code: read_code(i)?, text: i.utf()?, reading: i.utf()? },
            _ => Unknown { kind, fields: i.rest().to_vec() },
        }))
    }

    fn kind(&self, i: &mut DataIn) -> IoResult<Text> {
        let id = i.unsigned_short()?;
        self.named.get(&id).cloned().ok_or_else(|| IoError(format!("kind {id} not named")))
    }
}

/// The record [bytes] holds whole; one that does not read is kept as type and fields.
fn nested(bytes: &[u8]) -> IoResult<LearnRecord> {
    // only commits are taken back: an undone undo is kept unread, so a made-up log cannot nest them past the stack
    let undone_undo = bytes.get(4) == Some(&(UNDO as u8));
    if !undone_undo && let Some(r) = decode(bytes, &mut Reader::new()) {
        return Ok(r);
    }
    // a record's length before it, CRC after it, and its type
    if bytes.len() < 4 + 1 + 4 {
        return bad("an undone record too short");
    }
    Ok(LearnRecord::Unknown { kind: bytes[4] as i8, fields: bytes[5..bytes.len() - 4].to_vec() })
}

/// Decodes a whole log record, as [encode] gives it: the last record's, as Kotlin's `decode`.
pub fn decode(bytes: &[u8], reader: &mut Reader) -> Option<LearnRecord> {
    let mut log = FORMAT.header();
    log.extend_from_slice(bytes);
    let mut record = None;
    FORMAT.read(&log, &mut |_| {}, None, &mut |kind, fields| {
        record = reader.decode(kind, fields);
        Ok(())
    });
    record
}

fn read_code(i: &mut DataIn) -> IoResult<Code> {
    Ok(Code::new(i.utf()?, i.utf()?))
}

fn read_words(i: &mut DataIn) -> IoResult<Words> {
    Ok(Words::new(list(i.unsigned_short()?, || Ok(Word::new(i.utf()?, i.utf()?)))?))
}

fn read_row(i: &mut DataIn) -> IoResult<Row> {
    Ok(Row {
        flags: i.unsigned_byte()?,
        code: read_code(i)?,
        prev: i.utf()?,
        words: read_words(i)?,
        how: i.unsigned_byte()? as u16,
        origin: i.unsigned_byte()?,
        shown: i.utf()?,
    })
}

fn read_take(i: &mut DataIn) -> IoResult<Take> {
    Ok(Take { layout: i.utf()?, digits: i.utf()?, syllable: i.utf()? })
}

fn read_days(i: &mut DataIn) -> IoResult<DayCounts> {
    let mut d = DayCounts::new();
    for _ in 0..i.unsigned_short()? {
        let (day, n) = (i.int()?, i.short()?);
        d.add(day, n);
    }
    Ok(d)
}

fn read_first(i: &mut DataIn) -> IoResult<First> {
    let first = Some(read_words(i)?).filter(|w| !w.list.is_empty());
    Ok(First { first, set: list(i.unsigned_short()?, || read_words(i))?, last_day: i.int()?, last_by: i.long()? })
}

fn read_pending(i: &mut DataIn) -> IoResult<Pending> {
    Ok(Pending { reading: i.utf()?, first_day: i.int()?, last_by: i.long()? })
}

fn read_mine(i: &mut DataIn) -> IoResult<Mine> {
    Ok(Mine {
        reading: i.utf()?,
        how: i.unsigned_byte()?,
        since: i.int()?,
        since_seq: i.long()?,
        last_used_day: i.int()?,
        last_used_local_day: i.int()?,
        last_by: i.long()?,
    })
}

fn read_before(i: &mut DataIn) -> IoResult<Before> {
    let (kind, present) = (i.byte()?, i.boolean()?);
    Ok(match kind {
        FIRST_OF => {
            let (code, prev) = (read_code(i)?, i.utf()?);
            Before::OfFirst { code, prev, value: if present { Some(read_first(i)?) } else { None } }
        }
        PENDING_ROW => {
            let text = i.utf()?;
            Before::OfPending { text, value: if present { Some(read_pending(i)?) } else { None } }
        }
        MINE_ROW => {
            let text = i.utf()?;
            Before::OfMine { text, value: if present { Some(read_mine(i)?) } else { None } }
        }
        _ => return bad("a row to put back of an unknown type"),
    })
}

/// Writes a snapshot's rows, each kind named by a [KIND] row before the first row using it (`SnapshotWriter`);
/// [kept]: the folded snapshot's ids, each its old kind.
pub struct SnapshotWriter<'w> {
    write: &'w mut dyn FnMut(Vec<u8>),
    kept: Vec<(i32, Text)>,
    kinds: HashMap<Text, i32>,
    next: i32,
}

impl<'w> SnapshotWriter<'w> {
    pub fn new(write: &'w mut dyn FnMut(Vec<u8>), kept: &HashMap<i32, Text>) -> Self {
        let mut kept: Vec<(i32, Text)> = kept.iter().map(|(&id, t)| (id, t.clone())).collect();
        kept.sort_by_key(|(id, _)| *id);
        let next = kept.last().map(|(id, _)| id + 1).unwrap_or(0);
        SnapshotWriter { write, kept, kinds: HashMap::new(), next }
    }

    pub fn write(&mut self, record: &LearnRecord) {
        let mut rows = Vec::new();
        let (kinds, next) = (&mut self.kinds, &mut self.next);
        let bytes = encode_with(record, &mut |tag| {
            if let Some(&id) = kinds.get(tag) {
                return id;
            }
            let id = *next;
            *next += 1;
            kinds.insert(tag.clone(), id);
            rows.push(kind_row(id, tag));
            id
        });
        for r in rows {
            (self.write)(r);
        }
        // a row the reader would not take ends the log there, losing all after it: left out, as the store leaves one
        if let Some(bytes) = bytes.filter(|b| b.len() <= 4 + RecordFormat::MAX_RECORD + 4) {
            (self.write)(bytes);
        }
        if matches!(record, LearnRecord::Head(_)) {
            for (id, tag) in &self.kept {
                if self.kinds.contains_key(tag) {
                    continue;
                }
                self.kinds.insert(tag.clone(), *id);
                (self.write)(kind_row(*id, tag));
            }
        }
    }
}

fn kind_row(id: i32, tag: &[u16]) -> Vec<u8> {
    let mut o = DataOut::new();
    o.short(id);
    o.utf(tag);
    FORMAT.record(KIND, &o.bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learn::record::{Commit, words};
    use crate::text::u16s;

    #[test]
    fn records_round_trip() {
        let row = Row {
            flags: Row::WHOLE,
            code: Code::new(u16s("qp"), u16s("nihao")),
            prev: Text::new(),
            words: words("你好", "ni hao"),
            how: Row::HOW_FIRST,
            origin: Row::DICTIONARY,
            shown: u16s("你好"),
        };
        let commit = LearnRecord::Commit(Commit {
            seq: 3,
            minute: 100,
            day: 2,
            local_day: 20000,
            flags: 0,
            rows: vec![row],
            takes: vec![],
            continued: Text::new(),
        });
        let undo = LearnRecord::Undo {
            undone_seq: 3,
            minute: 101,
            day: 2,
            local_day: 20000,
            undone: Box::new(commit.clone()),
            befores: vec![Before::OfPending { text: u16s("你好"), value: None }],
        };
        // 往后排 (18) as Pin's fields
        let demote = LearnRecord::Demote {
            minute: 102,
            day: 2,
            code: Code::new(u16s("qp"), u16s("shi")),
            text: u16s("是"),
            reading: u16s("shi"),
            on: false,
        };
        for r in [commit, undo, demote] {
            assert_eq!(decode(&encode(&r), &mut Reader::new()), Some(r));
        }
    }

    // a row the reader would refuse ended the log there for every later reader
    #[test]
    fn a_snapshot_row_too_long_to_read_is_left_out() {
        let mut out: Vec<Vec<u8>> = Vec::new();
        let mut write = |b: Vec<u8>| out.push(b);
        let mut w = SnapshotWriter::new(&mut write, &HashMap::new());
        w.write(&LearnRecord::Unknown { kind: 90, fields: vec![1; RecordFormat::MAX_RECORD + 1] });
        w.write(&LearnRecord::Unknown { kind: 90, fields: vec![1; 3] });
        assert_eq!(out.len(), 1);
        assert_eq!(out[0], FORMAT.record(90, &[1, 1, 1]));
    }

    // an Undo of an Undo of ... as deep as a record holds: read one level, the rest kept as bytes
    #[test]
    fn nested_undos_are_read_one_level() {
        let undo = |undone: LearnRecord| LearnRecord::Undo {
            undone_seq: 1,
            minute: 2,
            day: 3,
            local_day: 4,
            undone: Box::new(undone),
            befores: Vec::new(),
        };
        let mut record = LearnRecord::EnAdd { minute: 1, word: u16s("a"), on: true };
        for _ in 0..1500 {
            let b = try_encode(&undo(record)).expect("fits");
            record = LearnRecord::Unknown { kind: b[4] as i8, fields: b[5..b.len() - 4].to_vec() };
        }
        let LearnRecord::Unknown { fields, .. } = &record else { unreachable!() };
        let mut bytes = FORMAT.header();
        bytes.extend(try_encode(&record).expect("fits"));
        let mut read = Vec::new();
        FORMAT.read(&bytes, &mut |_| {}, None, &mut |kind, f| {
            read.push(Reader::new().decode(kind, f));
            Ok(())
        });
        assert!(fields.len() > 40_000);
        match &read[..] {
            [Some(LearnRecord::Undo { undone, .. })] => {
                assert!(matches!(**undone, LearnRecord::Unknown { kind: UNDO, .. }))
            }
            other => panic!("{other:?}"),
        }
    }
}

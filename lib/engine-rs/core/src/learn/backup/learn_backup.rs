// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A learning backup's file (`LearnBackup`): `learn.log` records under their own header (`FXLB` 1): [HEAD], the
//! learning snapshot, the [ADDED] and [BLOCKED] word lists, [VOICE_ALWAYS], the address bar's data, and last exactly
//! one [END] holding the file's length, so a truncated or spliced file does not read. Evolves like the log.

use super::backup_merge::ORIGIN;
use super::sha256::Sha256;
use crate::learn::log::{replay as replay_log, write_snapshot};
use crate::learn::record::LearnRecord;
use crate::learn::records::{self, Reader};
use crate::learn::state::LearnState;
use crate::store::{DataIn, DataOut, EMPTIED, IoResult, RecordFormat};
use crate::text::Text;
use std::collections::HashMap;
use std::io;

pub static FORMAT: RecordFormat = RecordFormat::new(b"FXLB", 1);

// record types 70–79
pub const HEAD: i8 = 70;
pub const ADDED: i8 = 71;
pub const BLOCKED: i8 = 72;
pub const ADDRESS_COUNTS: i8 = 75;
pub const ADDRESSES: i8 = 76;
/// An added word voice always puts in: its text. An older build drops it as a later build's type.
pub const VOICE_ALWAYS: i8 = 77;
/// The last record: the file's length in bytes (an Int), this record included.
pub const END: i8 = 74;
pub const END_SIZE: usize = 4 + 1 + 4 + 4;
const LAST: i8 = 79;

pub const EXTENSION: &str = ".fxlb";

/// A whole phrase used fewer times is left out of a backup.
pub const MIN_PHRASE_USES: i32 = 2;

/// A backup's first record: where and when it came from (`BackupHead`). [install_id] 0 if unknown (a bare
/// `learn.log`, an older build's files); [day] the typing day reached, what another install's days are shifted by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupHead {
    pub time: i64,
    pub day: i32,
    pub install_id: i64,
    pub kind: i32,
    pub version: Text,
}

impl BackupHead {
    pub const AUTO: i32 = 0;
    /// Saved by the user, or into the settings zip.
    pub const SAVED: i32 = 1;
    pub const BEFORE_RESTORE: i32 = 2;
}

/// A word of a list (`ListedWord`); [code]: syllables joined by `'`, as `words.added` has it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ListedWord {
    pub text: Text,
    pub code: Text,
}

impl ListedWord {
    pub fn new(text: Text, code: Text) -> Self {
        ListedWord { text, code }
    }

    /// `line`: `text code`, `!` first if [blocked].
    pub fn line(&self, blocked: bool) -> Text {
        let mut out = if blocked { vec![b'!' as u16] } else { Vec::new() };
        out.extend_from_slice(&self.text);
        out.push(b' ' as u16);
        out.extend_from_slice(&self.code);
        out
    }
}

/// The address bar's learned data, carried opaquely (`AddressData`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddressData {
    pub counts: Text,
    pub addresses: Text,
}

/// What a backup holds (`Backup`): [origin] the install its days belong to (the head's, else derived from the
/// bytes); [addresses] None in older backups; [voice_always] the added words voice always puts in.
pub struct Backup {
    pub head: Option<BackupHead>,
    pub state: LearnState,
    pub added: Vec<ListedWord>,
    pub blocked: Vec<ListedWord>,
    pub origin: i64,
    pub addresses: Option<AddressData>,
    pub voice_always: Vec<Text>,
}

impl Backup {
    /// With [origin] the head's install, as Kotlin's default.
    pub fn new(head: Option<BackupHead>, state: LearnState, added: Vec<ListedWord>, blocked: Vec<ListedWord>) -> Self {
        let origin = head.as_ref().map_or(0, |h| h.install_id);
        Backup { head, state, added, blocked, origin, addresses: None, voice_always: Vec::new() }
    }
}

fn record(kind: i8, write: impl FnOnce(&mut DataOut)) -> io::Result<Vec<u8>> {
    let mut out = DataOut::new();
    write(&mut out);
    if out.too_long {
        return Err(io::Error::other("encoded string too long"));
    }
    Ok(FORMAT.record(kind, &out.bytes))
}

/// [state], lists and [addresses] as a backup headed by [head]; the pre-restore copy ([BackupHead::BEFORE_RESTORE])
/// takes every row, others only [backed_up] ones (`LearnBackup.bytes`). A word no reader takes
/// ([listed]), and addresses that long, are left out, not the whole backup.
pub fn bytes(
    head: &BackupHead,
    state: &LearnState,
    added: &[ListedWord],
    blocked: &[ListedWord],
    addresses: Option<&AddressData>,
    voice_always: &[Text],
) -> io::Result<Vec<u8>> {
    let mut out = FORMAT.header();
    out.extend(record(HEAD, |o| {
        o.long(head.time);
        o.int(head.day);
        o.long(head.install_id);
        o.byte(head.kind);
        o.utf(&head.version);
    })?);
    // a later build's row of this file's range is dropped (ORIGIN aside): END must be the only 74, and last
    let every = |_: &LearnRecord| true;
    let keeps: &dyn Fn(&LearnRecord) -> bool =
        if head.kind == BackupHead::BEFORE_RESTORE { &every } else { &backed_up };
    write_snapshot(
        state,
        state.cut,
        &mut |r: Vec<u8>| {
            let kind = r[4] as i8;
            if !(HEAD..=LAST).contains(&kind) || kind == ORIGIN {
                out.extend_from_slice(&r);
            }
        },
        &HashMap::new(),
        keeps,
    );
    for w in added {
        out.extend(word(ADDED, w));
    }
    for w in blocked {
        out.extend(word(BLOCKED, w));
    }
    for t in voice_always {
        out.extend(listed(VOICE_ALWAYS, |o| o.utf(t)));
    }
    if let Some(a) = addresses {
        // past writeUTF's 64 KB they are left out, not the whole backup
        if let (Ok(counts), Ok(list)) =
            (record(ADDRESS_COUNTS, |o| o.utf(&a.counts)), record(ADDRESSES, |o| o.utf(&a.addresses)))
        {
            out.extend(counts);
            out.extend(list);
        }
    }
    let size = (out.len() + END_SIZE) as i32;
    out.extend(FORMAT.record(END, &size.to_be_bytes()));
    Ok(out)
}

/// Whether [bytes], as [bytes()] made them, hold anything of the user's, told by their records' kinds alone.
pub fn holds_any(bytes: &[u8]) -> bool {
    let mut any = false;
    FORMAT.read(bytes, &mut |_| {}, None, &mut |kind, fields| {
        any |= match kind {
            ADDED | BLOCKED | VOICE_ALWAYS => true,
            // written with none remembered too
            ADDRESS_COUNTS | ADDRESSES => DataIn::new(fields).utf().is_ok_and(|t| !t.is_empty()),
            // the once-only conversion's mark: kept through a clear, it is nothing learned
            records::HEAD | records::KIND | records::CUT | records::DATE_ROW | records::FIRSTS_MOVED_ROW => false,
            _ => !(HEAD..=LAST).contains(&kind) && !records::retired(kind),
        };
        Ok(())
    });
    any
}

/// A whole phrase used once is left out (most never recur, and the file is handed around); the phone still counts
/// it (`backedUp`).
pub fn backed_up(r: &LearnRecord) -> bool {
    !matches!(r, LearnRecord::PhraseRow { count, .. } if *count < MIN_PHRASE_USES)
}

// nothing for a text past writeUTF's 64 KB, or both past a record's, which would end the file there for its reader
fn listed(kind: i8, write: impl FnOnce(&mut DataOut)) -> Vec<u8> {
    record(kind, write).ok().filter(|r| r.len() <= 4 + RecordFormat::MAX_RECORD + 4).unwrap_or_default()
}

fn word(kind: i8, w: &ListedWord) -> Vec<u8> {
    listed(kind, |o| {
        o.utf(&w.text);
        o.utf(&w.code);
    })
}

/// A backup's or a bare `learn.log`'s header (`isBackup`).
pub fn is_backup(bytes: &[u8]) -> bool {
    FORMAT.has_header(bytes) || records::FORMAT.has_header(bytes)
}

fn read_head(i: &mut DataIn) -> IoResult<BackupHead> {
    Ok(BackupHead {
        time: i.long()?,
        day: i.int()?,
        install_id: i.long()?,
        kind: i.unsigned_byte()?,
        version: i.utf()?,
    })
}

/// The backup [bytes] hold, or a bare `learn.log` (no head, no lists) (`read`). The last record read is noted
/// before parsing and the length starts at -1, as reading skips unparsable records: an unreadable END is none. An
/// error if they are neither, or a backup is not whole or does not end in [END].
pub fn read(bytes: &[u8]) -> io::Result<Backup> {
    if records::FORMAT.has_header(bytes) {
        let mut b = Backup::new(None, replay_log(bytes), Vec::new(), Vec::new());
        b.origin = origin(&[bytes]);
        return Ok(b);
    }
    if !FORMAT.has_header(bytes) {
        return Err(io::Error::other("not a learning backup"));
    }
    let mut head = None;
    let (mut added, mut blocked, mut always) = (Vec::new(), Vec::new(), Vec::new());
    let (mut counts, mut addresses) = (None, None);
    let mut state = LearnState::new();
    let mut reader = Reader::new();
    // a backup is written whole: one ending early was cut, never merged in part
    let mut last_kind = 0i8;
    let mut ended = -1;
    let whole = FORMAT.read(bytes, &mut |_| {}, None, &mut |kind, fields| {
        last_kind = kind;
        let mut i = DataIn::new(fields);
        match kind {
            HEAD => head = Some(read_head(&mut i)?),
            ADDED | BLOCKED => {
                let w = ListedWord::new(i.utf()?, i.utf()?);
                if kind == ADDED { &mut added } else { &mut blocked }.push(w);
            }
            VOICE_ALWAYS => always.push(i.utf()?),
            ADDRESS_COUNTS => counts = Some(i.utf()?),
            ADDRESSES => addresses = Some(i.utf()?),
            END => ended = i.int()?,
            // this file's range: a later build's type, except ORIGIN, kept as the log keeps unknown types
            HEAD..=LAST if kind != ORIGIN => {}
            _ => {
                if let Some(r) = reader.decode(kind, fields) {
                    state.replay(&r);
                }
            }
        }
        Ok(())
    });
    let ends = last_kind == END && ended as i64 == bytes.len() as i64;
    if whole != bytes.len() || head.is_none() || !ends {
        return Err(io::Error::other(format!(
            "a learning backup not whole: {} bytes, whole to {whole}, end {ended}, head {}",
            bytes.len(),
            head.is_some()
        )));
    }
    let book = (counts.is_some() || addresses.is_some())
        .then(|| AddressData { counts: counts.unwrap_or_default(), addresses: addresses.unwrap_or_default() });
    let mut b = Backup::new(head, state, added, blocked);
    b.addresses = book;
    b.voice_always = always;
    Ok(b)
}

/// Reads only the first record from [prefix], which gives a file's first bytes or fails as `readFully` does past
/// its end (`head`); None without a head.
pub fn head(prefix: &dyn Fn(usize) -> io::Result<Vec<u8>>) -> io::Result<Option<BackupHead>> {
    let start = prefix(RecordFormat::HEADER_SIZE + 4)?;
    if !FORMAT.has_header(&start) {
        return Ok(None);
    }
    let length = i32::from_be_bytes(start[RecordFormat::HEADER_SIZE..].try_into().unwrap());
    if !(1..=RecordFormat::MAX_RECORD as i32).contains(&length) {
        return Ok(None);
    }
    let all = prefix(RecordFormat::HEADER_SIZE + 4 + length as usize + 4)?;
    let mut found = None;
    FORMAT.read(&all, &mut |_| {}, None, &mut |kind, fields| {
        if kind == HEAD {
            found = Some(read_head(&mut DataIn::new(fields))?);
        }
        Ok(())
    });
    Ok(found)
}

/// [head] of bytes in memory.
pub fn head_of(bytes: &[u8]) -> io::Result<Option<BackupHead>> {
    head(&|n| bytes.get(..n).map(<[u8]>::to_vec).ok_or_else(|| io::ErrorKind::UnexpectedEof.into()))
}

/// [state] written as a whole log, [kinds] named as [replay] read them (`writeLog`).
pub fn write_log(out: &mut Vec<u8>, state: &LearnState, kinds: &HashMap<i32, Text>) {
    out.extend_from_slice(&records::FORMAT.header());
    write_snapshot(state, state.cut, &mut |b| out.extend_from_slice(&b), kinds, &|_| true);
}

/// As the log's replay, plus the kinds its snapshot named, for [write_log] to keep (`replay`).
pub fn replay(bytes: &[u8]) -> (LearnState, HashMap<i32, Text>) {
    let mut state = LearnState::new();
    let mut reader = Reader::new();
    records::FORMAT.read(bytes, &mut |_| {}, None, &mut |kind, fields| {
        if kind != EMPTIED
            && let Some(r) = reader.decode(kind, fields)
        {
            state.replay(&r);
        }
        Ok(())
    });
    let kinds = reader.kinds().clone();
    (state, kinds)
}

/// An install id derived from [parts] for a headless file: stable, never 0 nor negative (`origin`).
pub fn origin(parts: &[&[u8]]) -> i64 {
    let mut digest = Origin::new();
    for p in parts {
        digest.update(p);
    }
    digest.id()
}

/// [origin] fed a part at a time, so no part need be held past its turn.
pub struct Origin(Sha256);

impl Origin {
    pub fn new() -> Self {
        Origin(Sha256::new())
    }

    pub fn update(&mut self, part: &[u8]) {
        self.0.update(part);
    }

    pub fn id(self) -> i64 {
        let first = i64::from_be_bytes(self.0.digest()[..8].try_into().unwrap()) & i64::MAX;
        if first != 0 { first } else { 1 }
    }
}

impl Default for Origin {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::u16s;

    #[test]
    fn a_word_no_reader_takes_is_left_out_not_the_backup() {
        let word = |t: &str, c: &str| ListedWord::new(u16s(t), u16s(c));
        let head = BackupHead { time: 1, day: 0, install_id: 2, kind: BackupHead::SAVED, version: u16s("1") };
        // past writeUTF's limit, and each under it but the two past a record's
        let long = word(&"你".repeat(22_000), "ni");
        let both = word(&"你".repeat(15_000), &"ni'".repeat(15_000));
        let words = [long, both, word("幽默", "you'mo")];
        let always: Vec<Text> = words.iter().map(|w| w.text.clone()).collect();
        let read = read(&bytes(&head, &LearnState::new(), &words, &words, None, &always).unwrap()).unwrap();
        assert!(read.added == words[2..] && read.blocked == words[2..]);
        assert!(read.voice_always == always[1..]);
    }

    // @Uat("WD-76")
    #[test]
    fn an_address_book_is_the_users_but_not_an_empty_one() {
        let head = BackupHead { time: 1, day: 0, install_id: 2, kind: BackupHead::SAVED, version: u16s("1") };
        let book = |counts: &str, addresses: &str| AddressData { counts: u16s(counts), addresses: u16s(addresses) };
        let holds = |a: &AddressData| holds_any(&bytes(&head, &LearnState::new(), &[], &[], Some(a), &[]).unwrap());
        assert!(!holds(&book("", "")));
        assert!(holds(&book("", "1\tzhang@qq.com")));
        assert!(holds(&book("3\t@qq.com", "")));
    }

    #[test]
    fn the_tables_firsts_moved_once_is_nothing_learned() {
        let head = BackupHead { time: 1, day: 0, install_id: 2, kind: BackupHead::SAVED, version: u16s("1") };
        let mut state = LearnState::new();
        state.firsts_moved = true;
        assert!(!holds_any(&bytes(&head, &state, &[], &[], None, &[]).unwrap()));
    }

    fn saved(state: &LearnState, book: Option<&AddressData>) -> Vec<u8> {
        let head = BackupHead { time: 1, day: 3, install_id: 2, kind: BackupHead::SAVED, version: u16s("1") };
        bytes(&head, state, &[ListedWord::new(u16s("幽默"), u16s("you'mo"))], &[], book, &[]).unwrap()
    }

    fn pinned() -> LearnState {
        let mut state = LearnState::new();
        let (text, reading) = (u16s("你好"), u16s("ni hao"));
        state.apply(&LearnRecord::PinRow { code: crate::learn::Code::new(u16s("qp"), u16s("nh")), text, reading });
        state
    }

    #[test]
    fn a_backup_not_whole_does_not_read() {
        let whole = saved(&pinned(), None);
        assert!(read(&whole).is_ok());
        for size in 0..whole.len() {
            assert!(read(&whole[..size]).is_err(), "cut at {size} of {}", whole.len());
        }
        let body = &whole[..whole.len() - END_SIZE];
        let ended = |body: &[u8], fields: &[u8]| [body, &FORMAT.record(END, fields)].concat();
        for length in [whole.len() as i32 - 1, whole.len() as i32 + 1, 0, -1] {
            assert!(read(&ended(body, &length.to_be_bytes())).is_err(), "an end of {length}");
        }
        assert!(read(&ended(body, &[1])).is_err(), "an end whose length does not read");
        let after = record(ADDED, |o| {
            o.utf(&u16s("好词"));
            o.utf(&u16s("hao'ci"));
        });
        assert!(read(&[whole, after.unwrap()].concat()).is_err(), "a record after the end");
        let headless = FORMAT.header();
        let size = (headless.len() + END_SIZE) as i32;
        assert!(read(&ended(&headless, &size.to_be_bytes())).is_err(), "no head");
        assert!(read("# youmo-words 1\n你好 ni'hao\n".as_bytes()).is_err(), "a file of another kind");
    }

    // rows of a later build the record keeps: a backup's end must be the only one of its type, and last
    #[test]
    fn a_kept_row_of_a_backups_own_types_is_not_written_and_one_of_the_records_is() {
        let mut state = pinned();
        let unknown = |kind: i8| LearnRecord::Unknown { kind, fields: vec![1, 2, 3, 4, 5, 6, 7, 8] };
        for kind in [HEAD, ADDED, BLOCKED, END, 60] {
            state.apply(&unknown(kind));
        }
        let bytes = saved(&state, None);
        let mut kinds = Vec::new();
        FORMAT.spans(&bytes, &mut |start, _| kinds.push(bytes[start + 4] as i8));
        let count = |kind: i8| kinds.iter().filter(|&&k| k == kind).count();
        assert_eq!((count(HEAD), count(ADDED), count(BLOCKED), count(END)), (1, 1, 0, 1));
        assert_eq!(kinds.last(), Some(&END));
        let read = read(&bytes).unwrap();
        assert_eq!((read.head.unwrap().install_id, read.added.len()), (2, 1));
        assert_eq!(read.state.kept, [unknown(60)]);
    }

    // contract: 0.8.0's RUN_TYPED and RUN_ROW, 甜王 typed in 笔画 a character at a time
    // @Uat("TBL-106")
    #[test]
    fn the_words_0_8_0_kept_of_strokes_typed_apart_are_left_out_of_its_backup() {
        let sweet = [&[0, 6][..], "甜王".as_bytes()].concat();
        let typed = [&7i64.to_be_bytes()[..], &[0, 0, 0, 9, 0, 0, 0, 1, 0, 1], &sweet].concat();
        let row = [&sweet[..], &[0, 1, 0, 0, 0, 1, 0, 2], &7i64.to_be_bytes()].concat();
        let mut state = pinned();
        for (kind, fields) in [(records::RUN_TYPED, typed), (records::RUN_ROW, row)] {
            state.apply(&LearnRecord::Unknown { kind, fields });
        }
        let read = read(&saved(&state, None)).unwrap();
        assert_eq!((read.added.len(), read.state.snapshot(0)), (1, pinned().snapshot(0)));
        state.pins = Default::default();
        let head = BackupHead { time: 1, day: 3, install_id: 2, kind: BackupHead::SAVED, version: u16s("1") };
        assert!(!holds_any(&bytes(&head, &state, &[], &[], None, &[]).unwrap()));
    }

    #[test]
    fn addresses_too_long_to_write_are_left_out_not_the_backup() {
        let book = |counts: String| AddressData { counts: u16s(&counts), addresses: u16s("1\ta@qq.com") };
        let short = book("1\t@qq.com".into());
        assert_eq!(read(&saved(&pinned(), Some(&short))).unwrap().addresses, Some(short));
        let read = read(&saved(&pinned(), Some(&book(format!("1\t{}", "a".repeat(70_000)))))).unwrap();
        assert_eq!((read.addresses, read.added.len()), (None, 1));
    }

    #[test]
    fn a_bare_log_is_an_install_of_its_own_told_by_its_bytes() {
        let log = |state: &LearnState| {
            let mut out = Vec::new();
            write_log(&mut out, state, &HashMap::new());
            out
        };
        let one = read(&log(&pinned())).unwrap();
        assert!(one.head.is_none() && one.origin > 0 && one.state.pins.len() == 1);
        assert_eq!(read(&log(&pinned())).unwrap().origin, one.origin);
        assert_ne!(read(&log(&LearnState::new())).unwrap().origin, one.origin);
    }
}

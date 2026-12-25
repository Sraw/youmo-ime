// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The append-only logs the engine keeps (`engine/store`): `learn.log`'s framing, the same bytes
//! as earlier versions wrote, so a phone's log carries over.

mod claim;
mod java_io;
mod record_store;

pub use java_io::{DataIn, DataOut, IoError, IoResult};
pub use record_store::{
    Background, Counts, DEFAULT_COMPACT_AT, EMPTIED, Executor, Fold, KeptAside, OnError, OpenAppend, RecordStore,
    Replay, Unsaved, Writer, check_whole, delete_replaced, is_aside, replace_file,
};

/// A log's record framing (`RecordFormat`): a four-letter magic and a version, then records of length, type,
/// fields and a CRC32; reading stops at a record cut short or garbled.
#[derive(Clone, Copy, Debug)]
pub struct RecordFormat {
    magic: [u8; 4],
    pub version: i32,
}

impl RecordFormat {
    pub const HEADER_SIZE: usize = 8;

    /// A record is a few words; past this a length is garbage.
    pub const MAX_RECORD: usize = 1 << 16;

    pub const fn new(magic: &[u8; 4], version: i32) -> Self {
        RecordFormat { magic: *magic, version }
    }

    pub fn header(&self) -> Vec<u8> {
        let mut h = self.magic.to_vec();
        h.extend_from_slice(&self.version.to_be_bytes());
        h
    }

    pub fn has_header(&self, bytes: &[u8]) -> bool {
        bytes.len() >= Self::HEADER_SIZE && bytes[..4] == self.magic && bytes[4..8] == self.version.to_be_bytes()
    }

    /// One record of [kind] with [fields] as its body.
    pub fn record(&self, kind: i8, fields: &[u8]) -> Vec<u8> {
        let mut body = Vec::with_capacity(1 + fields.len());
        body.push(kind as u8);
        body.extend_from_slice(fields);
        let mut out = Vec::with_capacity(body.len() + 8);
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
        out
    }

    /// Hands each record's type and fields to [replay]; one whose fields do not read ([replay]'s error) is told to
    /// [skipped]. With [garbled], CRC-failing records followed by a whole one are read past; without, reading stops
    /// there. Returns the length of the records read whole. Panics without the header, as Kotlin's `require`.
    pub fn read(
        &self,
        bytes: &[u8],
        skipped: &mut dyn FnMut(IoError),
        mut garbled: Option<&mut dyn FnMut(usize, usize)>,
        replay: &mut dyn FnMut(i8, &[u8]) -> IoResult<()>,
    ) -> usize {
        assert!(self.has_header(bytes), "not a log of this format");
        let mut at = Self::HEADER_SIZE;
        let mut length = whole_record(bytes, at);
        while length.is_none() {
            let Some(g) = garbled.as_deref_mut() else { break };
            let Some(next) = past_garbled(bytes, at, g) else { break };
            at = next;
            length = whole_record(bytes, at);
        }
        while let Some(n) = length {
            let body = &bytes[at + 4..at + 4 + n];
            if let Err(e) = replay(body[0] as i8, &body[1..]) {
                skipped(e);
            }
            at += 4 + n + 4;
            length = whole_record(bytes, at);
            while length.is_none() {
                let Some(g) = garbled.as_deref_mut() else { break };
                let Some(next) = past_garbled(bytes, at, g) else { break };
                at = next;
                length = whole_record(bytes, at);
            }
        }
        at
    }

    /// Each record's span, as [read](Self::read) would read them without garbled ones; returns the length read whole.
    pub fn spans(&self, bytes: &[u8], visit: &mut dyn FnMut(usize, usize)) -> usize {
        assert!(self.has_header(bytes), "not a log of this format");
        let mut at = Self::HEADER_SIZE;
        while let Some(n) = whole_record(bytes, at) {
            visit(at, at + 4 + n + 4);
            at += 4 + n + 4;
        }
        at
    }
}

fn be32(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn whole_record(bytes: &[u8], at: usize) -> Option<usize> {
    let length = sound_length(bytes, at)?;
    (crc32(&bytes[at + 4..at + 4 + length]) == be32(bytes, at + 4 + length)).then_some(length)
}

/// Where the whole record after the garbled ones from [at] starts; None if none follows. Past a garbled length, which
/// says nothing of where the next one is, it is looked for byte by byte: all up to it is told as one.
fn past_garbled(bytes: &[u8], at: usize, garbled: &mut dyn FnMut(usize, usize)) -> Option<usize> {
    let mut ends = Vec::new();
    let mut next = at;
    while whole_record(bytes, next).is_none() {
        let Some(length) = sound_length(bytes, next) else {
            let next = next_whole(bytes, at)?;
            garbled(at, next);
            return Some(next);
        };
        next += 4 + length + 4;
        ends.push(next);
    }
    let mut start = at;
    for end in ends {
        garbled(start, end);
        start = end;
    }
    Some(next)
}

// a length a record there may have, with room for it
fn sound_length(bytes: &[u8], at: usize) -> Option<usize> {
    // a negative Java int is out of range as a huge u32 is
    let length = be32(bytes.get(at..)?.get(..4)?, 0) as usize;
    ((1..=RecordFormat::MAX_RECORD).contains(&length) && bytes.len() - at - 4 >= length + 4).then_some(length)
}

/// Where the first whole record past [at] starts, whatever is at [at]. Not one that is a field of another, its size
/// written before it: an undo has the commit it takes back.
fn next_whole(bytes: &[u8], at: usize) -> Option<usize> {
    let nested = |next: usize, length: usize| be32(bytes, next - 4) as usize == 4 + length + 4;
    (at.max(3) + 1..bytes.len()).find(|&next| whole_record(bytes, next).is_some_and(|length| !nested(next, length)))
}

const fn crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

static CRC_TABLE: [u32; 256] = crc_table();

/// `java.util.zip.CRC32`.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in bytes {
        c = CRC_TABLE[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    !c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_is_zlibs() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn reads_past_garbled_records_only_when_asked() {
        let f = RecordFormat::new(b"TEST", 1);
        let mut log = f.header();
        log.extend(f.record(1, b"a"));
        let mut bad = f.record(2, b"b");
        bad[5] ^= 1;
        log.extend(bad);
        log.extend(f.record(3, b"c"));
        let mut seen = Vec::new();
        let end = f.read(&log, &mut |_| {}, None, &mut |t, _| {
            seen.push(t);
            Ok(())
        });
        assert_eq!((seen.as_slice(), end), (&[1i8][..], 8 + 10));
        seen.clear();
        let mut spans = Vec::new();
        let end = f.read(&log, &mut |_| {}, Some(&mut |s, e| spans.push((s, e))), &mut |t, _| {
            seen.push(t);
            Ok(())
        });
        assert_eq!((seen.as_slice(), spans.as_slice(), end), (&[1i8, 3][..], &[(18, 28)][..], log.len()));
    }
}

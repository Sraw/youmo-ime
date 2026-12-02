// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Java's `DataOutputStream` and `DataInputStream` as the Kotlin engine's records use them: big-endian numbers
//! and `writeUTF`'s modified UTF-8 over UTF-16 text, so a record reads and writes the same bytes on both sides.

use std::fmt;

/// A read past a record's end, or text that is no modified UTF-8 (`IOException`): the record is kept unread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IoError(pub String);

impl fmt::Display for IoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for IoError {}

pub type IoResult<T> = Result<T, IoError>;

fn eof<T>() -> IoResult<T> {
    Err(IoError("EOF".into()))
}

/// `DataOutputStream` over bytes in memory.
#[derive(Default)]
pub struct DataOut {
    pub bytes: Vec<u8>,
    /// A text was past what `writeUTF` takes and left out, where Java throws.
    pub too_long: bool,
}

impl DataOut {
    pub fn new() -> Self {
        DataOut { bytes: Vec::new(), too_long: false }
    }

    pub fn byte(&mut self, v: i32) {
        self.bytes.push(v as u8);
    }

    pub fn boolean(&mut self, v: bool) {
        self.bytes.push(v as u8);
    }

    pub fn short(&mut self, v: i32) {
        self.bytes.extend_from_slice(&(v as u16).to_be_bytes());
    }

    pub fn int(&mut self, v: i32) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    pub fn long(&mut self, v: i64) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    pub fn write(&mut self, b: &[u8]) {
        self.bytes.extend_from_slice(b);
    }

    /// `writeUTF`: a text past 65 535 encoded bytes is left out and marked [too_long](Self::too_long).
    pub fn utf(&mut self, s: &[u16]) {
        let len: usize = s.iter().map(|&c| utf_len(c)).sum();
        if len > 0xFFFF {
            self.too_long = true;
            return;
        }
        self.short(len as i32);
        for &c in s {
            match utf_len(c) {
                1 => self.bytes.push(c as u8),
                2 => self.bytes.extend_from_slice(&[0xC0 | ((c >> 6) & 0x1F) as u8, 0x80 | (c & 0x3F) as u8]),
                _ => self.bytes.extend_from_slice(&[
                    0xE0 | ((c >> 12) & 0x0F) as u8,
                    0x80 | ((c >> 6) & 0x3F) as u8,
                    0x80 | (c & 0x3F) as u8,
                ]),
            }
        }
    }
}

fn utf_len(c: u16) -> usize {
    match c {
        0x0001..=0x007F => 1,
        0 | 0x0080..=0x07FF => 2,
        _ => 3,
    }
}

/// `DataInputStream` over a record's fields.
pub struct DataIn<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> DataIn<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        DataIn { bytes, at: 0 }
    }

    pub fn available(&self) -> usize {
        self.bytes.len() - self.at
    }

    pub fn rest(&mut self) -> &'a [u8] {
        let rest = &self.bytes[self.at..];
        self.at = self.bytes.len();
        rest
    }

    pub fn fully(&mut self, n: usize) -> IoResult<&'a [u8]> {
        if self.available() < n {
            return eof();
        }
        self.at += n;
        Ok(&self.bytes[self.at - n..self.at])
    }

    fn array<const N: usize>(&mut self) -> IoResult<[u8; N]> {
        Ok(self.fully(N)?.try_into().unwrap())
    }

    pub fn byte(&mut self) -> IoResult<i8> {
        Ok(self.array::<1>()?[0] as i8)
    }

    pub fn unsigned_byte(&mut self) -> IoResult<i32> {
        Ok(self.array::<1>()?[0] as i32)
    }

    pub fn boolean(&mut self) -> IoResult<bool> {
        Ok(self.array::<1>()?[0] != 0)
    }

    pub fn short(&mut self) -> IoResult<i32> {
        Ok(i16::from_be_bytes(self.array()?) as i32)
    }

    pub fn unsigned_short(&mut self) -> IoResult<i32> {
        Ok(u16::from_be_bytes(self.array()?) as i32)
    }

    pub fn int(&mut self) -> IoResult<i32> {
        Ok(i32::from_be_bytes(self.array()?))
    }

    pub fn long(&mut self) -> IoResult<i64> {
        Ok(i64::from_be_bytes(self.array()?))
    }

    /// `readUTF`, as lenient and as strict as Java's.
    pub fn utf(&mut self) -> IoResult<Vec<u16>> {
        let len = self.unsigned_short()? as usize;
        let b = self.fully(len)?;
        let mut out = Vec::with_capacity(len);
        let mut i = 0;
        let bad = || Err(IoError("malformed input".into()));
        while i < len {
            let c = b[i] as u16;
            match c >> 4 {
                0..=7 => {
                    out.push(c);
                    i += 1;
                }
                12 | 13 => {
                    i += 2;
                    if i > len || b[i - 1] & 0xC0 != 0x80 {
                        return bad();
                    }
                    out.push(((c & 0x1F) << 6) | (b[i - 1] & 0x3F) as u16);
                }
                14 => {
                    i += 3;
                    if i > len || b[i - 2] & 0xC0 != 0x80 || b[i - 1] & 0xC0 != 0x80 {
                        return bad();
                    }
                    out.push(((c & 0x0F) << 12) | (((b[i - 2] & 0x3F) as u16) << 6) | (b[i - 1] & 0x3F) as u16);
                }
                _ => return bad(),
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modified_utf8_round_trips() {
        let text: Vec<u16> = "a\u{0}é你😀".encode_utf16().chain([0xD800]).collect();
        let mut out = DataOut::new();
        out.utf(&text);
        // NUL in two bytes, the emoji as two three-byte surrogates, the lone one as itself
        assert_eq!(out.bytes.len(), 2 + 1 + 2 + 2 + 3 + 6 + 3);
        assert_eq!(DataIn::new(&out.bytes).utf().unwrap(), text);
        assert!(DataIn::new(&[0, 1, 0x80]).utf().is_err());
        assert!(DataIn::new(&[0, 2, 0xE4, 0xBD]).utf().is_err());
    }
}

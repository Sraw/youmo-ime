// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Bytes read as text as the JVM reads them (`java.nio.charset`): UTF-8, GB18030 (the table [`super::gb18030`],
//! written by `tools/Gb18030.java`), UTF-16LE and UTF-16BE. [`Charset::decode`] is `String(bytes, charset)`: one
//! U+FFFD for each malformed sequence as Java's decoders measure it, and one for a sequence cut off at the end.
//! [`StrictLines`] is a strict `InputStreamReader` under a `BufferedReader`, down to when a malformed byte is met:
//! a line read before it counts, as on the JVM.

use super::Text;
use super::gb18030::{FOUR_END, FOUR_RUNS, TWO};
use std::io::{self, Read};

const REPLACEMENT: u16 = 0xFFFD;

/// The charsets word lists come in (`Charsets.UTF_8`, `WordLists.GB18030`, `Charsets.UTF_16LE`/`BE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Charset {
    Utf8,
    Gb18030,
    Utf16Le,
    Utf16Be,
}

/// One step of a decoder's loop at the start of its input, with room for [room] chars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    One(u16, usize),
    Two(u16, u16, usize),
    Malformed(usize),
    /// More bytes needed: at the end of the input, all that is left is one malformed sequence.
    Underflow,
    Overflow,
}

fn continuation(b: u8) -> bool {
    b & 0xC0 == 0x80
}

impl Charset {
    /// `Charset.name()`.
    pub fn name(self) -> &'static str {
        match self {
            Charset::Utf8 => "UTF-8",
            Charset::Gb18030 => "GB18030",
            Charset::Utf16Le => "UTF-16LE",
            Charset::Utf16Be => "UTF-16BE",
        }
    }

    // the order of each check against the room left is the JDK decoder's: it decides in which buffer of a reader a
    // malformed sequence is met
    pub(crate) fn step(self, src: &[u8], room: usize) -> Step {
        match self {
            Charset::Utf8 => utf8(src, room),
            Charset::Gb18030 => gb18030(src, room),
            Charset::Utf16Le => utf16(src, room, false),
            Charset::Utf16Be => utf16(src, room, true),
        }
    }

    /// `String(bytes, charset)`.
    pub fn decode(self, bytes: &[u8]) -> Text {
        let mut out = Vec::with_capacity(bytes.len());
        let mut sp = 0;
        while sp < bytes.len() {
            match self.step(&bytes[sp..], usize::MAX) {
                Step::One(c, n) => {
                    out.push(c);
                    sp += n;
                }
                Step::Two(h, l, n) => {
                    out.extend([h, l]);
                    sp += n;
                }
                Step::Malformed(n) => {
                    out.push(REPLACEMENT);
                    sp += n;
                }
                Step::Underflow | Step::Overflow => {
                    out.push(REPLACEMENT);
                    break;
                }
            }
        }
        out
    }

    /// [decode](Self::decode) as a String: it never leaves a lone surrogate.
    pub fn string(self, bytes: &[u8]) -> String {
        // well-formed UTF-8 decodes the same either way, without the UTF-16 round trip
        if let (Charset::Utf8, Ok(s)) = (self, std::str::from_utf8(bytes)) {
            return s.to_owned();
        }
        String::from_utf16_lossy(&self.decode(bytes))
    }

    /// GB18030 as Android's `String` reads it: a broken character's lead byte is lost alone, never the `=`, digit or
    /// letter after it, which the JDK's takes with it.
    pub fn gb18030_of_a_file(bytes: &[u8]) -> String {
        let mut out = Vec::with_capacity(bytes.len());
        let mut rest = bytes;
        while !rest.is_empty() {
            let read = match gb18030(rest, usize::MAX) {
                Step::One(c, n) => {
                    out.push(c);
                    n
                }
                Step::Two(h, l, n) => {
                    out.extend([h, l]);
                    n
                }
                _ => {
                    out.push(REPLACEMENT);
                    match rest {
                        [0x81..=0xFE, 0x30..=0x39, 0x81..=0xFE, 0x30..=0x39, ..] => 4,
                        [0x81..=0xFE, 0x30..=0x39, 0x81..=0xFE] => 3,
                        [0x81..=0xFE, 0x30..=0x39] | [0x81..=0xFE, 0x40..=0x7E | 0x80..=0xFF, ..] => 2,
                        _ => 1,
                    }
                }
            };
            rest = &rest[read..];
        }
        String::from_utf16_lossy(&out)
    }

    /// A decoder that reports malformed input: None for any.
    pub fn decode_strict(self, bytes: &[u8]) -> Option<Text> {
        let mut out = Vec::with_capacity(bytes.len());
        let mut sp = 0;
        while sp < bytes.len() {
            match self.step(&bytes[sp..], usize::MAX) {
                Step::One(c, n) => {
                    out.push(c);
                    sp += n;
                }
                Step::Two(h, l, n) => {
                    out.extend([h, l]);
                    sp += n;
                }
                _ => return None,
            }
        }
        Some(out)
    }
}

// sun.nio.cs.UTF_8.Decoder.decodeArrayLoop and its malformedN
fn utf8(s: &[u8], room: usize) -> Step {
    let b1 = s[0];
    let sl = s.len();
    if b1 < 0x80 {
        return if room < 1 { Step::Overflow } else { Step::One(b1 as u16, 1) };
    }
    if (0xC2..=0xDF).contains(&b1) {
        if sl < 2 {
            return Step::Underflow;
        }
        if room < 1 {
            return Step::Overflow;
        }
        if !continuation(s[1]) {
            return Step::Malformed(1);
        }
        return Step::One(((b1 as u16 & 0x1F) << 6) | (s[1] as u16 & 0x3F), 2);
    }
    if b1 & 0xF0 == 0xE0 {
        let malformed3_2 = |b2: u8| b1 == 0xE0 && b2 & 0xE0 == 0x80 || !continuation(b2);
        if sl < 3 || room < 1 {
            if sl > 1 && malformed3_2(s[1]) {
                return Step::Malformed(1);
            }
            return if sl < 3 { Step::Underflow } else { Step::Overflow };
        }
        let (b2, b3) = (s[1], s[2]);
        if malformed3_2(b2) || !continuation(b3) {
            return Step::Malformed(if malformed3_2(b2) { 1 } else { 2 });
        }
        let c = ((b1 as u16 & 0x0F) << 12) | ((b2 as u16 & 0x3F) << 6) | (b3 as u16 & 0x3F);
        return if (0xD800..0xE000).contains(&c) { Step::Malformed(3) } else { Step::One(c, 3) };
    }
    if b1 & 0xF8 == 0xF0 {
        let malformed4_2 =
            |b2: u8| b1 == 0xF0 && !(0x90..=0xBF).contains(&b2) || b1 == 0xF4 && b2 & 0xF0 != 0x80 || !continuation(b2);
        if sl < 4 || room < 2 {
            if b1 > 0xF4 || sl > 1 && malformed4_2(s[1]) {
                return Step::Malformed(1);
            }
            if sl > 2 && !continuation(s[2]) {
                return Step::Malformed(2);
            }
            return if sl < 4 { Step::Underflow } else { Step::Overflow };
        }
        let (b2, b3, b4) = (s[1], s[2], s[3]);
        let uc =
            ((b1 as u32 & 0x07) << 18) | ((b2 as u32 & 0x3F) << 12) | ((b3 as u32 & 0x3F) << 6) | (b4 as u32 & 0x3F);
        if !continuation(b2) || !continuation(b3) || !continuation(b4) || !(0x10000..0x110000).contains(&uc) {
            let n = if b1 > 0xF4 || malformed4_2(b2) {
                1
            } else if !continuation(b3) {
                2
            } else {
                3
            };
            return Step::Malformed(n);
        }
        let v = uc - 0x10000;
        return Step::Two(0xD800 + (v >> 10) as u16, 0xDC00 + (v & 0x3FF) as u16, 4);
    }
    Step::Malformed(1)
}

// sun.nio.cs.GB18030.Decoder, as its answers show it
fn gb18030(s: &[u8], room: usize) -> Step {
    let b1 = s[0];
    if b1 < 0x80 {
        return if room < 1 { Step::Overflow } else { Step::One(b1 as u16, 1) };
    }
    if b1 == 0x80 || b1 == 0xFF {
        return Step::Malformed(1);
    }
    if s.len() < 2 {
        return Step::Underflow;
    }
    let b2 = s[1];
    if b2 < 0x30 {
        return Step::Malformed(1);
    }
    if b2 <= 0x39 {
        if s.len() < 4 {
            return Step::Underflow;
        }
        let (b3, b4) = (s[2], s[3]);
        if !(0x81..=0xFE).contains(&b3) {
            return Step::Malformed(3);
        }
        if !(0x30..=0x39).contains(&b4) {
            return Step::Malformed(4);
        }
        if room < 1 {
            return Step::Overflow;
        }
        let linear = |lead: u8| {
            (((lead as u32 - 0x81) * 10 + (b2 as u32 - 0x30)) * 126 + (b3 as u32 - 0x81)) * 10 + (b4 as u32 - 0x30)
        };
        if (0x90..=0xE3).contains(&b1) {
            let offset = linear(b1 - 0x0F);
            if offset > 0xFFFFF {
                return Step::Malformed(4);
            }
            if room < 2 {
                return Step::Overflow;
            }
            return Step::Two(0xD800 + (offset >> 10) as u16, 0xDC00 + (offset & 0x3FF) as u16, 4);
        }
        if b1 > 0x84 {
            return Step::Malformed(4);
        }
        let index = linear(b1);
        if index >= FOUR_END {
            return Step::Malformed(4);
        }
        let run = FOUR_RUNS.partition_point(|&(start, _)| start <= index) - 1;
        let (start, first) = FOUR_RUNS[run];
        return Step::One(first + (index - start) as u16, 4);
    }
    if b2 < 0x40 || b2 == 0x7F || b2 == 0xFF {
        return Step::Malformed(2);
    }
    if room < 1 {
        return Step::Overflow;
    }
    let trail = if b2 < 0x7F { b2 - 0x40 } else { b2 - 0x41 } as usize;
    Step::One(TWO[(b1 as usize - 0x81) * 190 + trail], 2)
}

// sun.nio.cs.UnicodeDecoder.decodeLoop without a byte order mark
fn utf16(s: &[u8], room: usize, big: bool) -> Step {
    let unit = |i: usize| if big { u16::from_be_bytes([s[i], s[i + 1]]) } else { u16::from_le_bytes([s[i], s[i + 1]]) };
    if s.len() < 2 {
        return Step::Underflow;
    }
    let c = unit(0);
    if (0xD800..0xDC00).contains(&c) {
        if s.len() < 4 {
            return Step::Underflow;
        }
        let low = unit(2);
        if !(0xDC00..0xE000).contains(&low) {
            return Step::Malformed(4);
        }
        return if room < 2 { Step::Overflow } else { Step::Two(c, low, 4) };
    }
    if (0xDC00..0xE000).contains(&c) {
        return Step::Malformed(2);
    }
    if room < 1 { Step::Overflow } else { Step::One(c, 2) }
}

/// A strict decode's failure: `CharacterCodingException`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

const BYTE_BUFFER: usize = 8192;

/// Bytes as `InputStreamReader` reads them through a strict decoder (`StreamDecoder`): its byte buffer refilled
/// whole each time, chars handed out a buffer at a time, a malformed sequence an error when met.
pub struct StrictReader<'r> {
    input: &'r mut dyn Read,
    charset: Charset,
    bb: Vec<u8>,
    at: usize,
    peeked: Option<u8>,
    done: bool,
    eof: bool,
    /// Bytes taken from the input, a call at a time, for progress (the counting stream's `read`).
    pub on_read: Option<&'r mut dyn FnMut(usize) -> io::Result<()>>,
}

impl<'r> StrictReader<'r> {
    pub fn new(input: &'r mut dyn Read, charset: Charset) -> Self {
        StrictReader { input, charset, bb: Vec::new(), at: 0, peeked: None, done: false, eof: false, on_read: None }
    }

    // InputStream.read of up to [n] bytes as a ByteArrayInputStream answers: as many as there are
    fn read_input(&mut self, n: usize) -> io::Result<Vec<u8>> {
        let mut got = Vec::with_capacity(n);
        if let Some(b) = self.peeked.take() {
            got.push(b);
        }
        let mut buf = [0u8; BYTE_BUFFER];
        while got.len() < n && !self.done {
            let want = (n - got.len()).min(BYTE_BUFFER);
            match self.input.read(&mut buf[..want]) {
                Ok(0) => self.done = true,
                Ok(k) => got.extend_from_slice(&buf[..k]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(got)
    }

    // available() > 0
    fn ready(&mut self) -> io::Result<bool> {
        if self.peeked.is_some() {
            return Ok(true);
        }
        let mut one = [0u8; 1];
        while !self.done {
            match self.input.read(&mut one) {
                Ok(0) => self.done = true,
                Ok(_) => {
                    self.peeked = Some(one[0]);
                    return Ok(true);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(false)
    }

    // readBytes: compact, then fill the rest of the buffer; false at the end of the input
    fn read_bytes(&mut self) -> io::Result<bool> {
        self.bb.drain(..self.at);
        self.at = 0;
        let got = self.read_input(BYTE_BUFFER - self.bb.len())?;
        if got.is_empty() {
            return Ok(false);
        }
        if let Some(f) = self.on_read.as_mut() {
            f(got.len())?;
        }
        self.bb.extend_from_slice(&got);
        Ok(true)
    }

    /// `implRead` into up to [capacity] chars: None at the end; Err(Ok(Malformed)) for malformed input met.
    pub fn read(&mut self, capacity: usize) -> Result<Option<Text>, io::Result<Malformed>> {
        let mut cb: Text = Vec::with_capacity(capacity);
        loop {
            // decoder.decode(bb, cb, eof)
            let underflow = loop {
                if self.at == self.bb.len() {
                    break true;
                }
                match self.charset.step(&self.bb[self.at..], capacity - cb.len()) {
                    Step::One(c, n) => {
                        cb.push(c);
                        self.at += n;
                    }
                    Step::Two(h, l, n) => {
                        cb.extend([h, l]);
                        self.at += n;
                    }
                    Step::Malformed(_) => return Err(Ok(Malformed)),
                    Step::Underflow if self.eof => return Err(Ok(Malformed)),
                    Step::Underflow => break true,
                    Step::Overflow => break false,
                }
            };
            if !underflow || self.eof || cb.len() == capacity {
                break;
            }
            if !cb.is_empty() && !self.ready().map_err(Err)? {
                break;
            }
            if !self.read_bytes().map_err(Err)? {
                self.eof = true;
                if cb.is_empty() && self.at == self.bb.len() {
                    break;
                }
            }
        }
        Ok((!cb.is_empty()).then_some(cb))
    }
}

/// `BufferedReader(Capped(InputStreamReader(input, strict decoder)), 64 KiB).readLine()` as DictionaryFormat reads a
/// file: a line over [cap] chars broken there (the char past it becomes the break).
pub struct StrictLines<'r> {
    reader: StrictReader<'r>,
    cb: Text,
    next: usize,
    skip_lf: bool,
    cap: usize,
    run: usize,
}

const CHAR_BUFFER: usize = 64 << 10;

impl<'r> StrictLines<'r> {
    pub fn new(reader: StrictReader<'r>, cap: usize) -> Self {
        StrictLines { reader, cb: Vec::new(), next: 0, skip_lf: false, cap, run: 0 }
    }

    fn fill(&mut self) -> Result<(), io::Result<Malformed>> {
        if let Some(mut chars) = self.reader.read(CHAR_BUFFER)? {
            for c in chars.iter_mut() {
                if *c == b'\n' as u16 || *c == b'\r' as u16 {
                    self.run = 0;
                } else {
                    self.run += 1;
                    if self.run > self.cap {
                        *c = b'\n' as u16;
                        self.run = 0;
                    }
                }
            }
            self.cb = chars;
            self.next = 0;
        }
        Ok(())
    }

    /// `readLine`: None at the end.
    pub fn next_line(&mut self) -> Result<Option<Text>, io::Result<Malformed>> {
        let mut s: Option<Text> = None;
        let mut omit_lf = self.skip_lf;
        loop {
            if self.next >= self.cb.len() {
                self.fill()?;
            }
            if self.next >= self.cb.len() {
                return Ok(s.filter(|s| !s.is_empty()));
            }
            if omit_lf && self.cb[self.next] == b'\n' as u16 {
                self.next += 1;
            }
            self.skip_lf = false;
            omit_lf = false;
            let start = self.next;
            let end = self.cb[start..].iter().position(|&c| c == b'\n' as u16 || c == b'\r' as u16).map(|p| start + p);
            match end {
                Some(i) => {
                    let mut line = s.unwrap_or_default();
                    line.extend_from_slice(&self.cb[start..i]);
                    self.skip_lf = self.cb[i] == b'\r' as u16;
                    self.next = i + 1;
                    return Ok(Some(line));
                }
                None => {
                    s.get_or_insert_with(Vec::new).extend_from_slice(&self.cb[start..]);
                    self.next = self.cb.len();
                }
            }
        }
    }
}

/// `BufferedReader.readLine` over decoded text: lines broken at `\n`, `\r` or `\r\n`, none after a last break.
pub fn java_lines(text: &[u16]) -> Vec<&[u16]> {
    let mut out = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < text.len() {
        let c = text[i];
        if c == b'\n' as u16 || c == b'\r' as u16 {
            out.push(&text[start..i]);
            i += if c == b'\r' as u16 && text.get(i + 1) == Some(&(b'\n' as u16)) { 2 } else { 1 };
            start = i;
        } else {
            i += 1;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(cs: Charset, b: &[u8]) -> String {
        String::from_utf16_lossy(&cs.decode(b))
    }

    // the answers of `String(bytes, GB18030)` on Android 10 and 16
    #[test]
    fn a_broken_character_of_a_file_takes_nothing_after_it() {
        for (bytes, text) in [
            (&[0xD6, 0xD0, b'=', 0x81, b'=', b'1'][..], "中=\u{FFFD}=1"),
            (&[0x81, 0xFF], "\u{FFFD}"),
            (&[0xFF, 0x51, 0xB4, 0xF7], "\u{FFFD}Q戴"),
            (&[0xD8, 0xD1, 0x9D, 0x3F, 0xEC, 0x7C], "匮\u{FFFD}?靯"),
            (&[0x82, 0x30, 0x4F, 0xA1, 0xE7], "\u{FFFD}0O＄"),
            (&[0xB2, 0x35, 0x62, 0xA1], "\u{FFFD}5b\u{FFFD}"),
            (&[0xFF, 0x4B, 0xFE, 0x36, 0x4E], "\u{FFFD}K\u{FFFD}6N"),
            (&[0x81, 0x30], "\u{FFFD}"),
            (&[0x81, 0x30, 0x81], "\u{FFFD}"),
            (&[0x81, 0x30, 0x81, 0x30], "\u{80}"),
        ] {
            assert_eq!(Charset::gb18030_of_a_file(bytes), text, "{bytes:02X?}");
        }
    }

    #[test]
    fn string_of_utf8_is_the_decoders_well_formed_or_not() {
        let rows: [(&str, &[u8]); 5] = [
            (
                "well-formed: a BOM, CJK, a supplementary character and the last code point",
                "a\u{FEFF}中文 ü \u{1F600}\u{10FFFF}".as_bytes(),
            ),
            ("a lone surrogate encoded", &[0xED, 0xA0, 0x80, 0x41]),
            ("a sequence cut off at the end", &[0x41, 0xE4, 0xB8]),
            ("an overlong form", &[0xC0, 0xAF]),
            ("a byte no sequence starts with", &[0xFF]),
        ];
        let failed: Vec<String> = rows
            .iter()
            .filter_map(|&(why, b)| {
                let (got, expected) = (Charset::Utf8.string(b), d(Charset::Utf8, b));
                (got != expected).then(|| format!("{why}: {got:?}, not {expected:?}"))
            })
            .collect();
        assert!(failed.is_empty(), "{failed:?}");
    }

    #[test]
    fn malformed_sequences_as_the_jvm_measures_them() {
        assert_eq!(d(Charset::Utf8, &[0xED, 0xA0, 0x80, 0x41]), "\u{FFFD}A");
        assert_eq!(d(Charset::Utf8, &[0xE0, 0x80, 0x80, 0x41]), "\u{FFFD}\u{FFFD}\u{FFFD}A");
        assert_eq!(d(Charset::Utf8, &[0xF0, 0x9F, 0x98, 0x41]), "\u{FFFD}A");
        assert_eq!(d(Charset::Utf8, &[0x41, 0xE4, 0xB8]), "A\u{FFFD}");
        assert_eq!(d(Charset::Gb18030, &[0x81, 0x30, 0x41, 0x41, 0x41]), "\u{FFFD}AA");
        assert_eq!(d(Charset::Gb18030, &[0x81, 0x3A, 0x41]), "\u{FFFD}A");
        assert_eq!(d(Charset::Gb18030, &[0x81, 0x40, 0xE3, 0x32, 0x9A, 0x35]), "\u{4E02}\u{10FFFF}");
        assert_eq!(d(Charset::Utf16Le, &[0, 0xD8, 0, 0xD8, 0, 0xDC]), "\u{FFFD}\u{FFFD}");
        assert_eq!(d(Charset::Utf16Le, &[0x41, 0, 0x42]), "A\u{FFFD}");
    }
}

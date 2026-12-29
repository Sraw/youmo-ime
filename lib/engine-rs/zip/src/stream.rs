//! A zip read front to back from a stream, as `java.util.zip.ZipInputStream` reads one for ime-core's import: local
//! headers in order; STORED and DEFLATED entries (a pack someone zipped again), with or without a data descriptor;
//! each entry's sizes and CRC checked at its end, failing in the classes Java's does. Lenient where Java is: a backup
//! from anywhere is read through [crate::Strict], which adds the checks this leaves out.

use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZError, MZFlush, MZStatus};
use std::io::{self, Read};

pub(crate) const LOCAL: u32 = 0x0403_4b50;
pub(crate) const DESCRIPTOR: u32 = 0x0807_4b50;
pub(crate) const STORED: u16 = 0;
pub(crate) const DEFLATED: u16 = 8;
pub(crate) const ZIP64_MAGIC: u64 = 0xFFFF_FFFF;

/// How reading failed, in the classes the import tells apart (`ZipException`, other I/O, a name not UTF-8).
#[derive(Debug)]
pub enum ZipError {
    Zip(String),
    Io(io::Error),
    Name(String),
    /// past one of [crate::Limits]: only [crate::Strict] says it
    TooBig(String),
}

impl ZipError {
    /// The stream ended within an entry, as a download cut off does: not a read that failed.
    pub fn cut(&self) -> bool {
        matches!(self, ZipError::Io(e) if e.kind() == io::ErrorKind::UnexpectedEof)
    }
}

impl From<io::Error> for ZipError {
    fn from(e: io::Error) -> Self {
        ZipError::Io(e)
    }
}

#[derive(Debug)]
pub struct Header {
    pub name: String,
    pub size: u64,
    pub method: u16,
}

impl Header {
    pub fn is_dir(&self) -> bool {
        self.name.ends_with('/')
    }
}

const CRC_TABLE: [u32; 256] = {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
};

pub fn crc32_update(crc: u32, data: &[u8]) -> u32 {
    let mut c = !crc;
    for &b in data {
        c = CRC_TABLE[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8);
    }
    !c
}

enum Body {
    Stored { left: u64 },
    Deflated { state: Box<InflateState>, finished: bool },
    // Java takes any method at the header and fails only on reading the entry
    Unsupported,
}

struct Entry {
    body: Body,
    // what the header says; replaced by the data descriptor's where there is one
    size: u64,
    csize: u64,
    crc: u32,
    descriptor: bool,
    // what was read and made
    read: u64,
    written: u64,
    sum: u32,
}

/// An entry read to its end: what its header (or data descriptor) said and what it held.
pub(crate) struct Done {
    pub csize: u64,
    pub crc: u32,
    pub read: u64,
    pub written: u64,
    pub sum: u32,
}

pub struct ZipStream<R: Read> {
    r: R,
    buf: Box<[u8]>,
    pos: usize,
    end: usize,
    entry: Option<Entry>,
    // bytes taken from `r`; what came after the last entry, read as a header that was not one
    taken: u64,
    held: Vec<u8>,
    pub(crate) done: Option<Done>,
}

impl<R: Read> ZipStream<R> {
    pub fn new(r: R) -> Self {
        ZipStream {
            r,
            buf: vec![0u8; 1 << 16].into_boxed_slice(),
            pos: 0,
            end: 0,
            entry: None,
            taken: 0,
            held: Vec::new(),
            done: None,
        }
    }

    pub(crate) fn taken(&self) -> u64 {
        self.taken
    }

    // the open entry's compressed bytes read, or those of the one just ended
    pub(crate) fn entry_read(&self) -> u64 {
        self.entry.as_ref().map(|e| e.read).or(self.done.as_ref().map(|d| d.read)).unwrap_or(0)
    }

    // where the next byte read lies in the stream
    pub(crate) fn position(&self) -> u64 {
        self.taken - (self.end - self.pos) as u64
    }

    /// The stream's bytes after the last entry, the ones read looking for another header first.
    pub(crate) fn raw(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if !self.held.is_empty() {
            let n = self.held.len().min(out.len());
            out[..n].copy_from_slice(&self.held[..n]);
            self.held.drain(..n);
            return Ok(n);
        }
        self.upto(out)
    }

    /// After [next_entry]'s None: the stream ended where a header was due. A whole zip with an entry has more there.
    pub fn cut(&self) -> bool {
        self.held.len() < 30
    }

    // bytes buffered, read more when none; 0 at the stream's end
    fn fill(&mut self) -> io::Result<usize> {
        if self.pos == self.end {
            self.pos = 0;
            self.end = loop {
                match self.r.read(&mut self.buf) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    r => break r?,
                }
            };
            self.taken += self.end as u64;
        }
        Ok(self.end - self.pos)
    }

    // as many as there are, short only where the stream ends
    fn upto(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let mut at = 0;
        while at < out.len() {
            let n = self.fill()?.min(out.len() - at);
            if n == 0 {
                break;
            }
            out[at..at + n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
            self.pos += n;
            at += n;
        }
        Ok(at)
    }

    // false where the stream ends first (Java's readFully meeting EOFException)
    fn exact(&mut self, out: &mut [u8]) -> io::Result<bool> {
        Ok(self.upto(out)? == out.len())
    }

    fn need(&mut self, out: &mut [u8]) -> io::Result<()> {
        if self.exact(out)? { Ok(()) } else { Err(io::Error::new(io::ErrorKind::UnexpectedEof, "unexpected end")) }
    }

    /// The next entry, the rest of the one before read (and checked); None at the end (the central directory, or a
    /// stream that stops within a header, as Java's).
    pub fn next_entry(&mut self) -> Result<Option<Header>, ZipError> {
        if self.entry.is_some() {
            let mut buf = vec![0u8; 1 << 14];
            while self.read(&mut buf)? > 0 {}
        }
        let mut h = [0u8; 30];
        let got = self.upto(&mut h)?;
        if got < h.len() || u32::from_le_bytes([h[0], h[1], h[2], h[3]]) != LOCAL {
            self.held = h[..got].to_vec();
            return Ok(None);
        }
        let u16_at = |i: usize| u16::from_le_bytes([h[i], h[i + 1]]);
        let u32_at = |i: usize| u32::from_le_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]);
        let (flags, method) = (u16_at(6), u16_at(8));
        let mut name = vec![0u8; usize::from(u16_at(26))];
        self.need(&mut name)?;
        let mut extra = vec![0u8; usize::from(u16_at(28))];
        self.need(&mut extra)?;
        let name = String::from_utf8(name).map_err(|_| ZipError::Name("an entry's name is not UTF-8".into()))?;
        if flags & 1 != 0 {
            return Err(ZipError::Zip("encrypted ZIP entry not supported".into()));
        }
        let descriptor = flags & 8 != 0;
        if descriptor && method != DEFLATED {
            return Err(ZipError::Zip("only DEFLATED entries can have EXT descriptor".into()));
        }
        let (mut size, mut csize) = (u64::from(u32_at(22)), u64::from(u32_at(18)));
        if !descriptor && (size == ZIP64_MAGIC || csize == ZIP64_MAGIC) {
            (size, csize) = zip64(&extra, size, csize);
        }
        // a STORED entry is read for its size alone, its compressed size never looked at, as Java's
        let body = match method {
            STORED => Body::Stored { left: size },
            DEFLATED => Body::Deflated { state: InflateState::new_boxed(DataFormat::Raw), finished: false },
            _ => Body::Unsupported,
        };
        self.entry = Some(Entry { body, size, csize, crc: u32_at(14), descriptor, read: 0, written: 0, sum: 0 });
        Ok(Some(Header { name, size, method }))
    }

    /// The entry's bytes; 0 at its end, where sizes or a CRC that do not match fail as Java's do.
    pub fn read(&mut self, out: &mut [u8]) -> Result<usize, ZipError> {
        // nothing asked: inflate would make no progress and loop, a stored entry would end early
        if out.is_empty() {
            return Ok(0);
        }
        let Some(mut e) = self.entry.take() else { return Ok(0) };
        let r = self.read_entry(&mut e, out);
        if matches!(r, Ok(0)) {
            self.done = Some(Done { csize: e.csize, crc: e.crc, read: e.read, written: e.written, sum: e.sum });
        } else {
            self.entry = Some(e);
        }
        r
    }

    fn read_entry(&mut self, e: &mut Entry, out: &mut [u8]) -> Result<usize, ZipError> {
        let n = match &mut e.body {
            Body::Stored { left: 0 } => 0,
            Body::Stored { left } => {
                if self.fill()? == 0 {
                    return Err(ended("unexpected EOF"));
                }
                let n = (self.end - self.pos).min(out.len()).min(usize::try_from(*left).unwrap_or(usize::MAX));
                out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
                self.pos += n;
                *left -= n as u64;
                e.read += n as u64;
                n
            }
            Body::Unsupported => return Err(ZipError::Zip("invalid compression method".into())),
            Body::Deflated { finished: true, .. } => 0,
            Body::Deflated { state, finished } => loop {
                // inflate first: output it still holds comes out even where the stream has ended
                let left = self.fill()?;
                let r = inflate(state, &self.buf[self.pos..self.end], out, MZFlush::None);
                self.pos += r.bytes_consumed;
                e.read += r.bytes_consumed as u64;
                match r.status {
                    Ok(MZStatus::StreamEnd) => *finished = true,
                    Ok(_) | Err(MZError::Buf) => {}
                    Err(err) => return Err(ZipError::Zip(format!("invalid deflate data: {err:?}"))),
                }
                if r.bytes_written > 0 || *finished {
                    break r.bytes_written;
                }
                if left == 0 {
                    return Err(ended("Unexpected end of ZLIB input stream"));
                }
            },
        };
        e.written += n as u64;
        e.sum = crc32_update(e.sum, &out[..n]);
        if n == 0 {
            self.end_of(e)?;
        }
        Ok(n)
    }

    fn end_of(&mut self, e: &mut Entry) -> Result<(), ZipError> {
        // Java checks a STORED entry's CRC only as its last byte is read: an empty one never
        if let Body::Stored { .. } = e.body {
            return if e.written == 0 || e.crc == e.sum {
                Ok(())
            } else {
                Err(ZipError::Zip("invalid entry CRC".into()))
            };
        }
        if e.descriptor {
            let wide = e.written > ZIP64_MAGIC || e.read > ZIP64_MAGIC;
            let mut word = [0u8; 4];
            self.need(&mut word)?;
            if u32::from_le_bytes(word) == DESCRIPTOR {
                self.need(&mut word)?;
            }
            e.crc = u32::from_le_bytes(word);
            let mut sizes = [0u8; 16];
            let sizes = &mut sizes[..if wide { 16 } else { 8 }];
            self.need(sizes)?;
            let half = sizes.len() / 2;
            let le = |b: &[u8]| b.iter().rev().fold(0u64, |n, &x| (n << 8) | u64::from(x));
            (e.csize, e.size) = (le(&sizes[..half]), le(&sizes[half..]));
        }
        if e.size != e.written {
            return Err(ZipError::Zip(format!("invalid entry size (expected {} but got {} bytes)", e.size, e.written)));
        }
        if e.csize != e.read {
            return Err(ZipError::Zip(format!(
                "invalid entry compressed size (expected {} but got {} bytes)",
                e.csize, e.read
            )));
        }
        if e.crc != e.sum {
            return Err(ZipError::Zip("invalid entry CRC".into()));
        }
        Ok(())
    }
}

fn ended(what: &str) -> ZipError {
    ZipError::Io(io::Error::new(io::ErrorKind::UnexpectedEof, what))
}

fn zip64(extra: &[u8], size: u64, csize: u64) -> (u64, u64) {
    let mut at = 0;
    while at + 4 <= extra.len() {
        let id = u16::from_le_bytes([extra[at], extra[at + 1]]);
        let len = usize::from(u16::from_le_bytes([extra[at + 2], extra[at + 3]]));
        let body = &extra[(at + 4).min(extra.len())..(at + 4 + len).min(extra.len())];
        if id == 1 && body.len() >= 16 {
            let le = |b: &[u8]| u64::from_le_bytes(b.try_into().unwrap_or([0; 8]));
            return (le(&body[0..8]), le(&body[8..16]));
        }
        at += 4 + len;
    }
    (size, csize)
}

//! A zip written front to back to any stream: STORED entries from bytes in hand, DEFLATED ones from a reader with a
//! data descriptor after them, so nothing is seeked back over. No zip64, no file modes, every time 1980-01-01 and
//! names flagged UTF-8: the same files give the same bytes.

use crate::stream::{DEFLATED, DESCRIPTOR, LOCAL, STORED, crc32_update};
use miniz_oxide::deflate::core::{CompressorOxide, create_comp_flags_from_zip_params};
use miniz_oxide::deflate::stream::deflate;
use miniz_oxide::{MZFlush, MZStatus};
use std::io::{self, Read, Write};

const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
const UTF8: u16 = 1 << 11;
const WITH_DESCRIPTOR: u16 = 1 << 3;
// MS-DOS, zip 2.0: a unix host would make readers look for a mode in the external attributes
const VERSION: u16 = 20;
const DATE_1980_01_01: u16 = (1 << 5) | 1;

pub struct ZipWriter<W: Write> {
    w: W,
    at: u64,
    central: Vec<u8>,
    count: u16,
}

fn past(what: &str) -> io::Error {
    io::Error::other(format!("{what} past what a zip without zip64 holds"))
}

fn u32_of(n: u64, what: &str) -> io::Result<u32> {
    u32::try_from(n).map_err(|_| past(what))
}

// as many bytes as there are now; 0 at the end
fn some(src: &mut impl Read, buf: &mut [u8]) -> io::Result<usize> {
    loop {
        match src.read(buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            r => return r,
        }
    }
}

/// `src` deflated, each turn's bytes taken and made handed to `turn` until it says false; the bytes taken.
fn compress(mut src: impl Read, mut turn: impl FnMut(&[u8], &[u8]) -> io::Result<bool>) -> io::Result<u64> {
    let mut c = CompressorOxide::new(create_comp_flags_from_zip_params(6, -15, 0));
    let (mut input, mut out) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
    let mut size = 0u64;
    loop {
        let n = some(&mut src, &mut input)?;
        size += n as u64;
        let flush = if n == 0 { MZFlush::Finish } else { MZFlush::None };
        let mut left = &input[..n];
        loop {
            let r = deflate(&mut c, left, &mut out, flush);
            let status = r.status.map_err(|e| io::Error::other(format!("deflate failed: {e:?}")))?;
            let (taken, rest) = left.split_at(r.bytes_consumed);
            left = rest;
            if !turn(taken, &out[..r.bytes_written])? {
                return Ok(size);
            }
            if if n == 0 { status == MZStatus::StreamEnd } else { left.is_empty() } {
                break;
            }
        }
        if n == 0 {
            return Ok(size);
        }
    }
}

/// Whether `src`, `len` bytes, deflates within what [crate::Strict] lets an entry be: never past `ratio` by more than
/// `slack` on the way, nor at all at the end. Stops where that is sure, for most files within a few percent.
pub fn deflates_within(src: impl Read, len: u64, ratio: u64, slack: u64) -> io::Result<bool> {
    let (mut taken, mut made) = (0u64, 0u64);
    compress(src, |read, out| {
        taken += read.len() as u64;
        made += out.len() as u64;
        Ok(made.saturating_mul(ratio) < len && taken <= made.saturating_mul(ratio).saturating_add(slack))
    })?;
    Ok(made.saturating_mul(ratio) >= len)
}

impl<W: Write> ZipWriter<W> {
    pub fn new(w: W) -> Self {
        ZipWriter { w, at: 0, central: Vec::new(), count: 0 }
    }

    fn put(&mut self, b: &[u8]) -> io::Result<()> {
        self.w.write_all(b)?;
        self.at += b.len() as u64;
        Ok(())
    }

    // the local header's start; its fields, the central record's too
    fn header(&mut self, name: &str, flags: u16, method: u16, crc: u32, csize: u32, size: u32) -> io::Result<u64> {
        let len = u16::try_from(name.len()).map_err(|_| past("a name"))?;
        self.count = self.count.checked_add(1).ok_or_else(|| past("the entries"))?;
        let offset = self.at;
        let mut h = Vec::with_capacity(30 + name.len());
        h.extend_from_slice(&LOCAL.to_le_bytes());
        for v in [VERSION, flags, method, 0, DATE_1980_01_01] {
            h.extend_from_slice(&v.to_le_bytes());
        }
        for v in [crc, csize, size] {
            h.extend_from_slice(&v.to_le_bytes());
        }
        h.extend_from_slice(&len.to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes());
        h.extend_from_slice(name.as_bytes());
        self.put(&h)?;
        Ok(offset)
    }

    fn record(
        &mut self,
        name: &str,
        flags: u16,
        method: u16,
        crc: u32,
        csize: u32,
        size: u32,
        offset: u64,
    ) -> io::Result<()> {
        let offset = u32_of(offset, "an entry's offset")?;
        let c = &mut self.central;
        c.extend_from_slice(&CENTRAL.to_le_bytes());
        for v in [VERSION, VERSION, flags, method, 0, DATE_1980_01_01] {
            c.extend_from_slice(&v.to_le_bytes());
        }
        for v in [crc, csize, size] {
            c.extend_from_slice(&v.to_le_bytes());
        }
        // name length; extra, comment, disk, internal attributes none
        for v in [name.len() as u16, 0, 0, 0, 0] {
            c.extend_from_slice(&v.to_le_bytes());
        }
        // external attributes: none, so no mode
        c.extend_from_slice(&0u32.to_le_bytes());
        c.extend_from_slice(&offset.to_le_bytes());
        c.extend_from_slice(name.as_bytes());
        Ok(())
    }

    /// An entry kept as it is (the manifest, read first without inflating); a directory is a name ending in `/`
    /// with no bytes.
    pub fn stored(&mut self, name: &str, data: &[u8]) -> io::Result<()> {
        let size = u32_of(data.len() as u64, "an entry's size")?;
        let crc = crc32_update(0, data);
        let offset = self.header(name, UTF8, STORED, crc, size, size)?;
        self.put(data)?;
        self.record(name, UTF8, STORED, crc, size, size, offset)
    }

    /// [ZipWriter::stored] from a reader: `size` and `crc` known before, another file an error.
    pub fn stored_from(&mut self, name: &str, size: u64, crc: u32, mut src: impl Read) -> io::Result<()> {
        let len = u32_of(size, "an entry's size")?;
        let offset = self.header(name, UTF8, STORED, crc, len, len)?;
        let (mut sum, mut got, mut buf) = (0u32, 0u64, vec![0u8; 1 << 16]);
        loop {
            let n = some(&mut src, &mut buf)?;
            if n == 0 {
                break;
            }
            sum = crc32_update(sum, &buf[..n]);
            got += n as u64;
            self.put(&buf[..n])?;
        }
        if (got, sum) != (size, crc) {
            return Err(io::Error::other(format!("{name} changed while it was written")));
        }
        self.record(name, UTF8, STORED, crc, len, len, offset)
    }

    /// An entry compressed from `src` as it is read.
    pub fn deflated(&mut self, name: &str, src: impl Read) -> io::Result<()> {
        let flags = UTF8 | WITH_DESCRIPTOR;
        let offset = self.header(name, flags, DEFLATED, 0, 0, 0)?;
        let (mut crc, mut csize) = (0u32, 0u64);
        let size = compress(src, |read, out| {
            crc = crc32_update(crc, read);
            csize += out.len() as u64;
            self.put(out).map(|()| true)
        })?;
        let (csize, size) = (u32_of(csize, "an entry's size")?, u32_of(size, "an entry's size")?);
        let mut d = Vec::with_capacity(16);
        for v in [DESCRIPTOR, crc, csize, size] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        self.put(&d)?;
        self.record(name, flags, DEFLATED, crc, csize, size, offset)
    }

    /// The central directory written, the stream flushed and handed back.
    pub fn finish(mut self) -> io::Result<W> {
        let start = u32_of(self.at, "the central directory's offset")?;
        let size = u32_of(self.central.len() as u64, "the central directory")?;
        let central = std::mem::take(&mut self.central);
        self.put(&central)?;
        let mut e = Vec::with_capacity(22);
        e.extend_from_slice(&END.to_le_bytes());
        for v in [0, 0, self.count, self.count] {
            e.extend_from_slice(&v.to_le_bytes());
        }
        e.extend_from_slice(&size.to_le_bytes());
        e.extend_from_slice(&start.to_le_bytes());
        e.extend_from_slice(&0u16.to_le_bytes());
        self.put(&e)?;
        self.w.flush()?;
        Ok(self.w)
    }
}

//! A zip from anywhere (a backup), read front to back through [ZipStream] with what it leaves to Java's leniency
//! checked: every entry STORED or DEFLATED; the limits counted on the bytes read and made, never on what a header
//! (or a data descriptor) says; and at the end the central directory matched one to one against the entries
//! streamed (name, method, CRC, sizes, offset, order), so a short directory cannot hide entries streamed before it.
//! File modes are never read: every entry is plain bytes, a symlink's included.

use crate::stream::{DEFLATED, STORED, ZipError, ZipStream};
use crate::{Header, stream::Done};
use std::io::Read;

const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;

/// What a read may take; the caller (the backup) sets the numbers.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// bytes of the zip itself
    pub file_bytes: u64,
    pub entries: u64,
    /// bytes one entry inflates to
    pub entry_bytes: u64,
    /// bytes all entries inflate to
    pub total_bytes: u64,
    /// an entry's inflated bytes over its compressed ones, checked once it has made `ratio_from` bytes: a small
    /// file of one repeated byte compresses past any ratio without being a bomb
    pub ratio: u64,
    pub ratio_from: u64,
    /// the bytes an entry, or the whole read, may be past `ratio` while it is read: a bomb stops there, not at its end
    pub ratio_slack: u64,
}

struct Seen {
    name: String,
    method: u16,
    offset: u64,
    csize: u64,
    size: u64,
    crc: u32,
}

struct Open {
    name: String,
    method: u16,
    offset: u64,
    written: u64,
}

pub struct Strict<R: Read> {
    z: ZipStream<R>,
    limits: Limits,
    seen: Vec<Seen>,
    open: Option<Open>,
    total: u64,
    ended: bool,
}

fn too_big(what: &str, limit: u64) -> ZipError {
    ZipError::TooBig(format!("{what} past {limit}"))
}

fn bad(what: impl Into<String>) -> ZipError {
    ZipError::Zip(what.into())
}

impl<R: Read> Strict<R> {
    pub fn new(r: R, limits: Limits) -> Self {
        Strict { z: ZipStream::new(r), limits, seen: Vec::new(), open: None, total: 0, ended: false }
    }

    fn check_file(&self) -> Result<(), ZipError> {
        if self.z.taken() > self.limits.file_bytes {
            return Err(too_big("the file's bytes", self.limits.file_bytes));
        }
        Ok(())
    }

    /// The next entry, the rest of the one before read through (and counted); None once the central directory has
    /// been read and found to match. A header's `size` is 0 where a data descriptor follows the entry.
    pub fn next_entry(&mut self) -> Result<Option<Header>, ZipError> {
        if self.ended {
            return Ok(None);
        }
        if self.open.is_some() {
            let mut buf = vec![0u8; 1 << 14];
            while self.read(&mut buf)? > 0 {}
        }
        let offset = self.z.position();
        let h = self.z.next_entry();
        self.check_file()?;
        let Some(h) = h? else {
            self.central(offset)?;
            self.ended = true;
            return Ok(None);
        };
        if h.method != STORED && h.method != DEFLATED {
            return Err(bad(format!("compression method {} not supported", h.method)));
        }
        if self.seen.len() as u64 >= self.limits.entries {
            return Err(too_big("the entries", self.limits.entries));
        }
        self.open = Some(Open { name: h.name.clone(), method: h.method, offset, written: 0 });
        Ok(Some(h))
    }

    /// The entry's bytes; 0 at its end, where it has been checked against its header and the limits.
    pub fn read(&mut self, out: &mut [u8]) -> Result<usize, ZipError> {
        if self.open.is_none() {
            return Ok(0);
        }
        let n = self.z.read(out);
        self.check_file()?;
        let n = n?;
        let Some(open) = self.open.as_mut() else { return Ok(0) };
        open.written += n as u64;
        self.total += n as u64;
        if open.written > self.limits.entry_bytes {
            return Err(too_big(&format!("{}'s bytes", open.name), self.limits.entry_bytes));
        }
        if self.total > self.limits.total_bytes {
            return Err(too_big("all entries' bytes", self.limits.total_bytes));
        }
        let past = |made: u64, read: u64| {
            made > read.saturating_mul(self.limits.ratio).saturating_add(self.limits.ratio_slack)
        };
        // `taken` for the whole: many small entries are each under `ratio_from`
        if past(self.total, self.z.taken()) || past(open.written, self.z.entry_read()) {
            return Err(too_big(&format!("the compression ratio at {}", open.name), self.limits.ratio));
        }
        if n == 0 {
            let open = self.open.take().unwrap_or_else(|| unreachable!());
            let done = self.z.done.take().ok_or_else(|| bad("an entry ended unread"))?;
            self.ended_entry(open, done)?;
        }
        Ok(n)
    }

    fn ended_entry(&mut self, open: Open, d: Done) -> Result<(), ZipError> {
        let l = &self.limits;
        if d.written >= l.ratio_from && d.written > d.read.saturating_mul(l.ratio) {
            return Err(too_big(&format!("{}'s compression ratio", open.name), l.ratio));
        }
        // what ZipStream, as Java's, lets a STORED entry's header get wrong
        if open.method == STORED && (d.csize != d.written || d.crc != d.sum) {
            return Err(bad(format!("{}: the local header's size or CRC is not the entry's", open.name)));
        }
        let Open { name, method, offset, .. } = open;
        self.seen.push(Seen { name, method, offset, csize: d.read, size: d.written, crc: d.sum });
        Ok(())
    }

    fn exact(&mut self, out: &mut [u8], at: &mut u64) -> Result<(), ZipError> {
        let mut got = 0;
        while got < out.len() {
            let n = self.z.raw(&mut out[got..])?;
            if n == 0 {
                return Err(bad("the central directory is cut short"));
            }
            got += n;
        }
        *at += out.len() as u64;
        self.check_file()
    }

    // `start`: where the central directory begins, right after the last entry streamed
    fn central(&mut self, start: u64) -> Result<(), ZipError> {
        let (mut at, mut i) = (0u64, 0usize);
        loop {
            let mut sig = [0u8; 4];
            self.exact(&mut sig, &mut at)?;
            match u32::from_le_bytes(sig) {
                CENTRAL => {
                    let mut f = [0u8; 42];
                    self.exact(&mut f, &mut at)?;
                    let u16_at = |i: usize| u16::from_le_bytes([f[i], f[i + 1]]);
                    let u32_at = |i: usize| u64::from(u32::from_le_bytes([f[i], f[i + 1], f[i + 2], f[i + 3]]));
                    let mut name = vec![0u8; usize::from(u16_at(24))];
                    self.exact(&mut name, &mut at)?;
                    let mut rest = vec![0u8; usize::from(u16_at(26)) + usize::from(u16_at(28))];
                    self.exact(&mut rest, &mut at)?;
                    let Some(s) = self.seen.get(i) else {
                        return Err(bad("the central directory lists more entries than were streamed"));
                    };
                    if name != s.name.as_bytes()
                        || u16_at(6) != s.method
                        || u32_at(12) != u64::from(s.crc)
                        || u32_at(16) != s.csize
                        || u32_at(20) != s.size
                        || u32_at(38) != s.offset
                    {
                        return Err(bad(format!("the central directory does not match entry {} ({})", i, s.name)));
                    }
                    i += 1;
                }
                END => {
                    let size = at - 4;
                    let mut f = [0u8; 18];
                    self.exact(&mut f, &mut at)?;
                    let u16_at = |i: usize| u64::from(u16::from_le_bytes([f[i], f[i + 1]]));
                    let u32_at = |i: usize| u64::from(u32::from_le_bytes([f[i], f[i + 1], f[i + 2], f[i + 3]]));
                    let n = self.seen.len() as u64;
                    if i as u64 != n
                        || u16_at(0) != 0
                        || u16_at(2) != 0
                        || u16_at(4) != n
                        || u16_at(6) != n
                        || u32_at(8) != size
                        || u32_at(12) != start
                    {
                        return Err(bad("the end of the central directory does not match the entries streamed"));
                    }
                    let mut comment = vec![0u8; u16_at(16) as usize];
                    self.exact(&mut comment, &mut at)?;
                    if self.z.raw(&mut [0u8; 1])? != 0 {
                        return Err(bad("bytes after the end of the central directory"));
                    }
                    return Ok(());
                }
                _ => return Err(bad("not a central directory record (or zip64, not supported)")),
            }
        }
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The writers of what the readers beside them read, a piece at a time: a large file is never held whole.

use super::{DataFile, crc32_on};
use std::io::{self, Seek, SeekFrom, Write};

const ENTRY_BYTES: usize = 24;
const BUFFER: usize = 64 << 10;
const SAMPLE: usize = 64;

/// Where a file is written: one on the disk, or a `Cursor` in memory.
pub trait Sink: Write + Seek {}

impl<T: Write + Seek> Sink for T {}

/// The bits that hold every value up to [max].
pub fn width_for(max: i32) -> u32 {
    (32 - max.leading_zeros()).max(1)
}

/// A [BitPacked](super::BitPacked): `u32 width, u32 size`, then the values [width] bits each, in 64-bit words.
pub struct BitWriter<W: Write> {
    out: W,
    width: u32,
    bits: u64,
    used: u32,
}

impl<W: Write> BitWriter<W> {
    pub fn new(mut out: W, width: u32, size: usize) -> io::Result<Self> {
        out.write_all(&width.to_le_bytes())?;
        out.write_all(&(size as u32).to_le_bytes())?;
        Ok(BitWriter { out, width, bits: 0, used: 0 })
    }

    pub fn add(&mut self, value: i32) -> io::Result<()> {
        let v = value as u64;
        self.bits |= v << self.used;
        self.used += self.width;
        if self.used >= 64 {
            self.out.write_all(&self.bits.to_le_bytes())?;
            self.used -= 64;
            self.bits = if self.used == 0 { 0 } else { v >> (self.width - self.used) };
        }
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<()> {
        if self.used > 0 { self.out.write_all(&self.bits.to_le_bytes()) } else { Ok(()) }
    }
}

/// An [EliasFano](super::EliasFano) of values that never decrease: `u32 lowWidth, u32 size, u32 upperWords, u32
/// sampleCount`, low bits, upper bits in unary, then every 64th set bit's position.
pub struct EliasFanoWriter<W: Write> {
    out: W,
    low_width: u32,
    upper: Vec<u64>,
    samples: Vec<u32>,
    count: usize,
    low_used: u32,
    low_word: u64,
}

impl<W: Write> EliasFanoWriter<W> {
    pub fn new(mut out: W, size: usize, max: i32) -> io::Result<Self> {
        let low_width = if size == 0 { 0 } else { 63 - ((max as i64 + 1) / size as i64).max(1).leading_zeros() };
        let upper_bits = size as u64 + ((max as u64) >> low_width) + 1;
        let upper = vec![0u64; upper_bits.div_ceil(64) as usize];
        let samples = vec![0u32; size.div_ceil(SAMPLE)];
        for v in [low_width, size as u32, upper.len() as u32, samples.len() as u32] {
            out.write_all(&v.to_le_bytes())?;
        }
        Ok(EliasFanoWriter { out, low_width, upper, samples, count: 0, low_used: 0, low_word: 0 })
    }

    pub fn add(&mut self, value: i32) -> io::Result<()> {
        let v = value as u64;
        if self.low_width > 0 {
            let bits = v & ((1u64 << self.low_width) - 1);
            self.low_word |= bits << self.low_used;
            self.low_used += self.low_width;
            if self.low_used >= 64 {
                self.out.write_all(&self.low_word.to_le_bytes())?;
                self.low_used -= 64;
                self.low_word = if self.low_used == 0 { 0 } else { bits >> (self.low_width - self.low_used) };
            }
        }
        let bit = (v >> self.low_width) + self.count as u64;
        self.upper[(bit >> 6) as usize] |= 1u64 << (bit & 63);
        if self.count % SAMPLE == 0 {
            self.samples[self.count / SAMPLE] = bit as u32;
        }
        self.count += 1;
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<()> {
        if self.low_used > 0 {
            self.out.write_all(&self.low_word.to_le_bytes())?;
        }
        self.upper.iter().try_for_each(|w| self.out.write_all(&w.to_le_bytes()))?;
        self.samples.iter().try_for_each(|s| self.out.write_all(&s.to_le_bytes()))
    }
}

/// A [DataFile]: room for its header, the sections in the order given, each 8-byte aligned, then the header.
pub struct Container<'t> {
    to: &'t mut dyn Sink,
    header: Vec<u8>,
    at: u64,
}

fn align(n: u64) -> u64 {
    (n + 7) & !7
}

impl<'t> Container<'t> {
    pub fn new(to: &'t mut dyn Sink, kind: u32, kind_version: u32, sections: usize) -> io::Result<Self> {
        let mut header = DataFile::MAGIC.to_vec();
        for v in [DataFile::VERSION, kind, sections as u32, kind_version] {
            header.extend_from_slice(&v.to_le_bytes());
        }
        let at = align((header.len() + sections * ENTRY_BYTES) as u64);
        to.write_all(&vec![0; at as usize])?;
        Ok(Container { to, header, at })
    }

    /// The next section, [id], of what [write] writes.
    pub fn section<E: From<io::Error>>(
        &mut self,
        id: i32,
        write: impl FnOnce(&mut dyn Write) -> Result<(), E>,
    ) -> Result<(), E> {
        let from = align(self.at);
        self.to.write_all(&[0; 8][..(from - self.at) as usize])?;
        let mut section = Section { to: self.to, held: Vec::new(), crc: 0, length: 0 };
        write(&mut section)?;
        section.flush()?;
        let (crc, length) = (section.crc, section.length);
        self.header.extend_from_slice(&id.to_le_bytes());
        self.header.extend_from_slice(&crc.to_le_bytes());
        self.header.extend_from_slice(&from.to_le_bytes());
        self.header.extend_from_slice(&length.to_le_bytes());
        self.at = from + length;
        Ok(())
    }

    pub fn finish(self) -> io::Result<()> {
        self.to.seek(SeekFrom::Start(0))?;
        self.to.write_all(&self.header)?;
        self.to.flush()
    }
}

struct Section<'t> {
    to: &'t mut dyn Sink,
    held: Vec<u8>,
    crc: u32,
    length: u64,
}

impl Write for Section<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.held.len() + bytes.len() > BUFFER {
            self.flush()?;
        }
        self.held.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.to.write_all(&self.held)?;
        self.crc = crc32_on(self.crc, &self.held);
        self.length += self.held.len() as u64;
        self.held.clear();
        Ok(())
    }
}

/// `key=value` lines, refused for a key with `=` or a line break, or too many bytes.
pub fn meta_bytes(meta: &[(String, String)]) -> Result<Vec<u8>, String> {
    let mut out = String::new();
    for (k, v) in meta {
        if k.contains(['=', '\n', '\r']) || v.contains(['\n', '\r']) {
            return Err(format!("bad meta entry {k}={v}"));
        }
        out.push_str(&format!("{k}={v}\n"));
    }
    if out.len() > DataFile::MAX_META_BYTES {
        return Err(format!("meta section of {} bytes, over {}", out.len(), DataFile::MAX_META_BYTES));
    }
    Ok(out.into_bytes())
}

// what is written to memory does not fail
const IN_MEMORY: &str = "written to memory";

/// [sections] as a [DataFile]'s bytes.
pub fn container(kind: u32, kind_version: u32, sections: &[(i32, Vec<u8>)]) -> Vec<u8> {
    let mut out = io::Cursor::new(Vec::new());
    let mut file = Container::new(&mut out, kind, kind_version, sections.len()).expect(IN_MEMORY);
    for (id, bytes) in sections {
        file.section(*id, |to| to.write_all(bytes)).expect(IN_MEMORY);
    }
    file.finish().expect(IN_MEMORY);
    out.into_inner()
}

/// [values], none negative, as a [BitPacked](super::BitPacked)'s bytes.
pub fn packed(values: &[i32]) -> Vec<u8> {
    assert!(values.iter().all(|&v| v >= 0), "values to pack are not negative");
    let mut out = Vec::new();
    let width = width_for(values.iter().copied().max().unwrap_or(0));
    let mut w = BitWriter::new(&mut out, width, values.len()).expect(IN_MEMORY);
    values.iter().for_each(|&v| w.add(v).expect(IN_MEMORY));
    w.finish().expect(IN_MEMORY);
    out
}

/// [values], none below the one before, as an [EliasFano](super::EliasFano)'s bytes.
pub fn elias_fano(values: &[i32]) -> Vec<u8> {
    assert!(values.iter().all(|&v| v >= 0) && values.is_sorted(), "values decrease");
    let mut out = Vec::new();
    let max = values.last().copied().unwrap_or(0);
    let mut w = EliasFanoWriter::new(&mut out, values.len(), max).expect(IN_MEMORY);
    values.iter().for_each(|&v| w.add(v).expect(IN_MEMORY));
    w.finish().expect(IN_MEMORY);
    out
}

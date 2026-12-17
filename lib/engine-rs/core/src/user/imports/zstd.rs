// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `Zstd`: a Zstandard decoder (RFC 8878) for libime's files, step for step as Kotlin's, its errors too.

use crate::data::DataError;
use std::sync::{Arc, OnceLock};

const FRAME_MAGIC: i32 = 0xFD2FB528_u32 as i32;
const SKIPPABLE_MAGIC: i32 = 0x184D2A50;
const SKIPPABLE_MASK: i32 = 0xFFFFFFF0_u32 as i32;

/// `MAX_OUTPUT`: zhwiki's dictionary is 64.5 MiB unpacked, about twice that, for it to grow.
pub const MAX_OUTPUT: i32 = 1 << 27;

// RFC 8878's Block_Maximum_Size
const MAX_BLOCK: i32 = 1 << 17;

// what Kotlin throws: a DataFormatException, or an index out of bounds it reports as cut short
enum Fail {
    Corrupt(String),
    Bounds,
}

type R<T> = Result<T, Fail>;

fn corrupt<T>(message: impl Into<String>) -> R<T> {
    Err(Fail::Corrupt(message.into()))
}

/// `Zstd.decompress`: the frames in [data] from [from] on, decompressed: frames in sequence, skippable ones skipped,
/// dictionary frames refused, size and checksum mismatches corrupt, and past [limit] bytes refused too. Counted
/// first, then written into a buffer of that size.
pub fn decompress(data: &[u8], from: i32, limit: i32) -> Result<Vec<u8>, DataError> {
    if i32::try_from(data.len()).is_err() {
        return Err(DataError("zstd data past 2 GiB".into()));
    }
    let mut count = Output { bytes: None, limit, size: 0, block_start: 0 };
    frames(data, from, &mut count)?;
    let mut out = Output { bytes: Some(vec![0; count.size as usize]), limit, size: 0, block_start: 0 };
    frames(data, from, &mut out)?;
    Ok(out.bytes.unwrap_or_default())
}

fn frames(data: &[u8], from: i32, out: &mut Output) -> Result<i32, DataError> {
    let len = data.len() as i32;
    let mut pos = from;
    let run = |pos: &mut i32, out: &mut Output| -> R<()> {
        while *pos < len {
            let magic = le32(data, *pos)?;
            *pos = if magic == FRAME_MAGIC {
                Frame::new(data, out).read(pos.wrapping_add(4))?
            } else if magic & SKIPPABLE_MASK == SKIPPABLE_MAGIC {
                let size = le32(data, pos.wrapping_add(4))?;
                if size < 0 {
                    return corrupt("zstd skippable frame too large");
                }
                pos.wrapping_add(8).wrapping_add(size)
            } else {
                return corrupt(format!("not zstd at {pos}"));
            };
            if *pos > len || *pos < 0 {
                return corrupt("zstd frame runs past the end");
            }
        }
        Ok(())
    };
    match run(&mut pos, out) {
        Ok(()) => Ok(out.size),
        Err(Fail::Corrupt(m)) => Err(DataError(m)),
        Err(Fail::Bounds) => Err(DataError("zstd data cut short or corrupt".into())),
    }
}

/// `Zstd.Output`: only counted with no [bytes], else written into [bytes], of the size counted.
struct Output {
    bytes: Option<Vec<u8>>,
    limit: i32,
    size: i32,
    block_start: i32,
}

impl Output {
    fn start_block(&mut self) {
        self.block_start = self.size;
    }

    // `literals`: none when only counting, as nothing reads them
    fn literals(&self, count: i32) -> Vec<u8> {
        if self.bytes.is_none() { Vec::new() } else { vec![0; count as usize] }
    }

    fn reserve(&self, extra: i64) -> R<()> {
        if extra > i64::from(self.limit.wrapping_sub(self.size)) {
            return corrupt(format!("zstd output past {} bytes", self.limit));
        }
        Ok(())
    }

    fn ensure(&self, extra: i32) -> R<()> {
        if extra < 0 || extra > self.limit.wrapping_sub(self.size) {
            return corrupt(format!("zstd output past {} bytes", self.limit));
        }
        if extra > MAX_BLOCK - (self.size - self.block_start) {
            return corrupt(format!("zstd block makes more than {MAX_BLOCK} bytes"));
        }
        Ok(())
    }

    fn write(&mut self, src: &[u8], from: i32, length: i32) -> R<()> {
        self.ensure(length)?;
        if let Some(bytes) = &mut self.bytes {
            let to = self.size as usize;
            let piece = range(src.len(), from, length)?;
            bytes.get_mut(to..to + piece.len()).ok_or(Fail::Bounds)?.copy_from_slice(&src[piece]);
        }
        self.size += length;
        Ok(())
    }

    fn fill(&mut self, value: u8, length: i32) -> R<()> {
        self.ensure(length)?;
        if let Some(bytes) = &mut self.bytes {
            let to = self.size as usize;
            bytes.get_mut(to..to + length as usize).ok_or(Fail::Bounds)?.fill(value);
        }
        self.size += length;
        Ok(())
    }

    // [length] bytes from [offset] back, which may overlap what they write
    fn copy_match(&mut self, offset: i32, length: i32, frame_start: i32) -> R<()> {
        if offset <= 0 || offset > self.size - frame_start {
            return corrupt(format!("zstd offset {offset} out of reach"));
        }
        self.ensure(length)?;
        let size = self.size as usize;
        if let Some(bytes) = &mut self.bytes {
            let (from, n) = (size - offset as usize, length as usize);
            if size + n > bytes.len() {
                return Err(Fail::Bounds);
            }
            if offset >= length {
                bytes.copy_within(from..from + n, size);
            } else {
                for i in 0..n {
                    bytes[size + i] = bytes[from + i];
                }
            }
        }
        self.size += length;
        Ok(())
    }
}

// System.arraycopy's source bounds
fn range(len: usize, from: i32, length: i32) -> R<std::ops::Range<usize>> {
    if from < 0 || length < 0 || i64::from(from) + i64::from(length) > len as i64 {
        return Err(Fail::Bounds);
    }
    Ok(from as usize..from as usize + length as usize)
}

/// `Zstd.Frame`.
struct Frame<'a, 'o> {
    src: &'a [u8],
    out: &'o mut Output,
    frame_start: i32,
    repeats: [i32; 3],
    huffman: Option<Huffman>,
    literal_lengths: Option<Arc<Fse>>,
    offsets: Option<Arc<Fse>>,
    match_lengths: Option<Arc<Fse>>,
}

impl<'a, 'o> Frame<'a, 'o> {
    fn new(src: &'a [u8], out: &'o mut Output) -> Self {
        let frame_start = out.size;
        Frame {
            src,
            out,
            frame_start,
            repeats: [1, 4, 8],
            huffman: None,
            literal_lengths: None,
            offsets: None,
            match_lengths: None,
        }
    }

    fn read(&mut self, start: i32) -> R<i32> {
        let src = self.src;
        let mut p = start;
        let descriptor = u8(src, p)?;
        p += 1;
        let content_size_flag = descriptor >> 6;
        let single_segment = descriptor & 0x20 != 0;
        if descriptor & 0x08 != 0 {
            return corrupt("zstd reserved bit set");
        }
        if !single_segment {
            p += 1; // the window: all of the output is kept anyway
        }
        let dictionary_size = [0, 1, 2, 4][(descriptor & 3) as usize];
        if le_n(src, p, dictionary_size)? != 0 {
            return corrupt("zstd frame needs a dictionary");
        }
        p += dictionary_size;
        let content_size_bytes = match content_size_flag {
            0 => i32::from(single_segment),
            1 => 2,
            2 => 4,
            _ => 8,
        };
        let content_size = self.content_size(p, content_size_bytes)?;
        if content_size >= 0 {
            self.out.reserve(content_size)?;
        }
        p = self.blocks(p + content_size_bytes)?;
        let produced = self.out.size - self.frame_start;
        if content_size >= 0 && i64::from(produced) != content_size {
            return corrupt(format!("zstd frame is {produced} bytes, not {content_size}"));
        }
        if descriptor & 0x04 != 0 {
            if let Some(bytes) = &self.out.bytes
                && le32(src, p)? != xxh64(bytes, self.frame_start, produced) as i32
            {
                return corrupt("zstd checksum does not match");
            }
            p = p.wrapping_add(4);
        }
        Ok(p)
    }

    fn content_size(&self, p: i32, bytes: i32) -> R<i64> {
        if bytes == 0 {
            return Ok(-1);
        }
        let size = le_n(self.src, p, bytes)?.wrapping_add(if bytes == 2 { 256 } else { 0 });
        // past a Long, as 8 bytes can say: past any limit too
        Ok(if size < 0 { i64::MAX } else { size })
    }

    fn blocks(&mut self, start: i32) -> R<i32> {
        let src = self.src;
        let mut p = start;
        loop {
            let header = u8(src, p)? | (u8(src, p.wrapping_add(1))? << 8) | (u8(src, p.wrapping_add(2))? << 16);
            p = p.wrapping_add(3);
            let size = header >> 3;
            if size > MAX_BLOCK {
                return corrupt(format!("zstd block of {size} bytes"));
            }
            self.out.start_block();
            match (header >> 1) & 3 {
                0 => {
                    self.out.write(src, p, size)?;
                    p = p.wrapping_add(size);
                }
                1 => {
                    let value = byte(src, p)?;
                    p = p.wrapping_add(1);
                    self.out.fill(value, size)?;
                }
                2 => {
                    if i64::from(p.wrapping_add(size)) > src.len() as i64 {
                        return corrupt("zstd block runs past the end");
                    }
                    self.block(p, p + size)?;
                    p += size;
                }
                _ => return corrupt("zstd reserved block type"),
            }
            if header & 1 != 0 {
                return Ok(p);
            }
        }
    }

    fn block(&mut self, start: i32, end: i32) -> R<()> {
        let src = self.src;
        let mut p = start;
        let b0 = u8(src, p)?;
        let size_format = (b0 >> 2) & 3;
        let owned: Vec<u8>;
        let (literals, literals_from, literals_size): (&[u8], i32, i32);
        match b0 & 3 {
            0 | 1 => {
                let header_size = if size_format & 1 == 0 { 1 } else { size_format / 2 + 2 };
                let size = match header_size {
                    1 => b0 >> 3,
                    2 => (b0 >> 4) + (u8(src, p + 1)? << 4),
                    _ => (b0 >> 4) + (u8(src, p + 1)? << 4) + (u8(src, p + 2)? << 12),
                };
                p += header_size;
                if b0 & 3 == 0 {
                    if p + size > end {
                        return corrupt("zstd literals run past the block");
                    }
                    (literals, literals_from, literals_size) = (src, p, size);
                    p += size;
                } else {
                    let mut l = self.out.literals(size);
                    l.fill(byte(src, p)?);
                    p += 1;
                    owned = l;
                    (literals, literals_from, literals_size) = (&owned, 0, size);
                }
            }
            _ => {
                let (bits, header_size) = match size_format {
                    0 | 1 => (10, 3),
                    2 => (14, 4),
                    _ => (18, 5),
                };
                let header = le_n(src, p, header_size)?;
                let mask = (1i64 << bits) - 1;
                let size = ((header >> 4) & mask) as i32;
                let compressed_size = ((header >> (4 + bits)) & mask) as i32;
                p += header_size;
                let streams_end = p + compressed_size;
                if streams_end > end {
                    return corrupt("zstd literals run past the block");
                }
                let mut q = p;
                if b0 & 3 == 2 {
                    let (table, at) = Huffman::read(src, q, streams_end)?;
                    self.huffman = Some(table);
                    q = at;
                }
                let Some(table) = &self.huffman else { return corrupt("zstd literals repeat no table") };
                let mut l = self.out.literals(size);
                if self.out.bytes.is_some() {
                    if size_format == 0 {
                        table.decode(src, q, streams_end, &mut l, 0, size)?;
                    } else {
                        table.decode4(src, q, streams_end, &mut l)?;
                    }
                }
                owned = l;
                (literals, literals_from, literals_size) = (&owned, 0, size);
                p = streams_end;
            }
        }
        self.sequences(p, end, literals, literals_from, literals_size)
    }

    fn sequences(&mut self, start: i32, end: i32, literals: &[u8], literals_from: i32, literals_size: i32) -> R<()> {
        let src = self.src;
        let mut p = start;
        let b0 = u8(src, p)?;
        p += 1;
        let count = if b0 < 128 {
            b0
        } else if b0 < 255 {
            let c = ((b0 - 128) << 8) + u8(src, p)?;
            p += 1;
            c
        } else {
            let c = u8(src, p)? + (u8(src, p + 1)? << 8) + 0x7F00;
            p += 2;
            c
        };
        let mut literal = literals_from;
        let literals_end = literals_from + literals_size;
        if count > 0 {
            let modes = u8(src, p)?;
            p += 1;
            if modes & 3 != 0 {
                return corrupt("zstd reserved sequence mode bits");
            }
            let d = defaults();
            let (ll, at) = Fse::table(modes >> 6, self.literal_lengths.take(), src, p, end, &d.ll, 35, 9)?;
            p = at;
            self.literal_lengths = Some(ll.clone());
            let (of, at) = Fse::table((modes >> 4) & 3, self.offsets.take(), src, p, end, &d.of, 31, 8)?;
            p = at;
            self.offsets = Some(of.clone());
            let (ml, at) = Fse::table((modes >> 2) & 3, self.match_lengths.take(), src, p, end, &d.ml, 52, 9)?;
            p = at;
            self.match_lengths = Some(ml.clone());
            let mut bits = BackwardBits::new(src, p, end)?;
            let mut ll_state = bits.read(ll.log)?;
            let mut of_state = bits.read(of.log)?;
            let mut ml_state = bits.read(ml.log)?;
            for i in 0..count {
                let of_code = at_int(&of.symbol, of_state)?;
                let ml_code = at_int(&ml.symbol, ml_state)?;
                let ll_code = at_int(&ll.symbol, ll_state)?;
                if of_code > 31 || ml_code > 52 || ll_code > 35 {
                    return corrupt("zstd code out of range");
                }
                let offset_value = (1i64 << of_code) + i64::from(bits.read(of_code)?);
                let match_length = ML_BASE[ml_code as usize] + bits.read(ML_BITS[ml_code as usize])?;
                let literal_length = LL_BASE[ll_code as usize] + bits.read(LL_BITS[ll_code as usize])?;
                let offset = self.offset(offset_value, literal_length == 0)?;
                if i != count - 1 {
                    ll_state = ll.next(ll_state, &mut bits)?;
                    ml_state = ml.next(ml_state, &mut bits)?;
                    of_state = of.next(of_state, &mut bits)?;
                }
                if literal + literal_length > literals_end {
                    return corrupt("zstd sequence past the literals");
                }
                self.out.write(literals, literal, literal_length)?;
                literal += literal_length;
                self.out.copy_match(offset, match_length, self.frame_start)?;
            }
            if !bits.finished() {
                return corrupt("zstd sequences do not end their bitstream");
            }
        } else if p != end {
            return corrupt("zstd block has bytes past its sequences");
        }
        self.out.write(literals, literal, literals_end - literal)
    }

    // the offset [value] stands for, repeat offsets kept as the RFC says
    fn offset(&mut self, value: i64, no_literals: bool) -> R<i32> {
        let repeats = &mut self.repeats;
        if value > 3 {
            let offset = value - 3;
            if offset > i64::from(i32::MAX) {
                return corrupt("zstd offset too far");
            }
            repeats[2] = repeats[1];
            repeats[1] = repeats[0];
            repeats[0] = offset as i32;
            return Ok(repeats[0]);
        }
        let index = value as i32 + i32::from(no_literals);
        if index == 1 {
            return Ok(repeats[0]);
        }
        let offset = if index == 4 { repeats[0].wrapping_sub(1) } else { repeats[(index - 1) as usize] };
        if index != 2 {
            repeats[2] = repeats[1];
        }
        repeats[1] = repeats[0];
        repeats[0] = offset;
        Ok(offset)
    }
}

/// `Zstd.Huffman`.
struct Huffman {
    max_bits: i32,
    symbols: Vec<u8>,
    lengths: Vec<u8>,
}

const HUFFMAN_MAX_BITS: i32 = 11;

impl Huffman {
    fn decode(&self, src: &[u8], start: i32, end: i32, out: &mut [u8], from: i32, to: i32) -> R<()> {
        let mut bits = BackwardBits::new(src, start, end)?;
        for i in from..to {
            let index = bits.peek(self.max_bits)?;
            *out.get_mut(i as usize).ok_or(Fail::Bounds)? = at_byte(&self.symbols, index)?;
            bits.skip(i32::from(at_byte(&self.lengths, index)?));
        }
        if !bits.finished() {
            return corrupt("zstd literals do not end their stream");
        }
        Ok(())
    }

    fn decode4(&self, src: &[u8], start: i32, end: i32, out: &mut [u8]) -> R<()> {
        let s1 = u8(src, start)? | (u8(src, start + 1)? << 8);
        let s2 = u8(src, start + 2)? | (u8(src, start + 3)? << 8);
        let s3 = u8(src, start + 4)? | (u8(src, start + 5)? << 8);
        let p1 = start + 6;
        let p2 = p1 + s1;
        let p3 = p2 + s2;
        let p4 = p3 + s3;
        if p4 >= end {
            return corrupt("zstd literal streams run past their size");
        }
        let size = out.len() as i32;
        let segment = (size + 3) / 4;
        if 3 * segment > size {
            return corrupt("zstd too few literals for four streams");
        }
        self.decode(src, p1, p2, out, 0, segment)?;
        self.decode(src, p2, p3, out, segment, 2 * segment)?;
        self.decode(src, p3, p4, out, 2 * segment, 3 * segment)?;
        self.decode(src, p4, end, out, 3 * segment, size)
    }

    fn read(src: &[u8], start: i32, end: i32) -> R<(Huffman, i32)> {
        let mut p = start;
        let header = u8(src, p)?;
        p += 1;
        let mut weights = [0i32; 256];
        let mut count;
        if header < 128 {
            if p + header > end {
                return corrupt("zstd Huffman weights run past the literals");
            }
            count = fse_weights(src, p, p + header, &mut weights)?;
            p += header;
        } else {
            count = header - 127;
            for i in 0..count {
                let b = u8(src, p + i / 2)?;
                weights[i as usize] = if i % 2 == 0 { b >> 4 } else { b & 15 };
            }
            p += (count + 1) / 2;
        }
        let mut sum = 0;
        for &w in &weights[..count as usize] {
            if w > HUFFMAN_MAX_BITS {
                return corrupt(format!("zstd Huffman weight {w}"));
            }
            if w > 0 {
                sum += 1 << (w - 1);
            }
        }
        if sum == 0 {
            return corrupt("zstd Huffman table empty");
        }
        let max_bits = high_bit(sum) + 1;
        let rest = (1 << max_bits) - sum;
        if max_bits > HUFFMAN_MAX_BITS || rest & (rest - 1) != 0 {
            return corrupt("zstd Huffman weights do not add up");
        }
        *weights.get_mut(count as usize).ok_or(Fail::Bounds)? = high_bit(rest) + 1;
        count += 1;
        // lowest weights first, each symbol taking 2^(weight-1) slots in order
        let mut next = vec![0i32; (max_bits + 2) as usize];
        for &w in &weights[..count as usize] {
            if w > 0 {
                next[(w + 1) as usize] += 1 << (w - 1);
            }
        }
        for w in 1..=max_bits as usize {
            next[w + 1] += next[w];
        }
        let mut symbols = vec![0u8; 1 << max_bits];
        let mut lengths = vec![0u8; 1 << max_bits];
        for (symbol, &w) in weights[..count as usize].iter().enumerate() {
            if w == 0 {
                continue;
            }
            let at = next[w as usize] as usize;
            let length = 1usize << (w - 1);
            symbols.get_mut(at..at + length).ok_or(Fail::Bounds)?.fill(symbol as u8);
            lengths.get_mut(at..at + length).ok_or(Fail::Bounds)?.fill((max_bits + 1 - w) as u8);
            next[w as usize] += length as i32;
        }
        Ok((Huffman { max_bits, symbols, lengths }, p))
    }
}

fn fse_weights(src: &[u8], start: i32, end: i32, weights: &mut [i32; 256]) -> R<i32> {
    let (table, from) = Fse::read(src, start, end, 255, 6)?;
    let mut bits = BackwardBits::new(src, from, end)?;
    let mut states = [bits.read(table.log)?, bits.read(table.log)?];
    let mut n = 0usize;
    let mut turn = 0;
    loop {
        if n >= 254 {
            return corrupt("zstd too many Huffman weights");
        }
        weights[n] = at_int(&table.symbol, states[turn])?;
        n += 1;
        states[turn] = table.next(states[turn], &mut bits)?;
        // the stream read to its start: the other state has the last weight
        if bits.overflowed() {
            break;
        }
        turn = 1 - turn;
    }
    weights[n] = at_int(&table.symbol, states[1 - turn])?;
    Ok(n as i32 + 1)
}

/// `Zstd.Fse`.
struct Fse {
    log: i32,
    symbol: Vec<i32>,
    bits: Vec<i32>,
    base: Vec<i32>,
}

impl Fse {
    fn next(&self, state: i32, stream: &mut BackwardBits) -> R<i32> {
        Ok(at_int(&self.base, state)? + stream.read(at_int(&self.bits, state)?)?)
    }

    #[allow(clippy::too_many_arguments)]
    fn table(
        mode: i32,
        previous: Option<Arc<Fse>>,
        src: &[u8],
        start: i32,
        end: i32,
        default: &Arc<Fse>,
        max_symbol: i32,
        max_log: i32,
    ) -> R<(Arc<Fse>, i32)> {
        match mode {
            0 => Ok((default.clone(), start)),
            1 => {
                let s = u8(src, start)?;
                if s > max_symbol {
                    return corrupt(format!("zstd RLE symbol {s}"));
                }
                Ok((Arc::new(Fse { log: 0, symbol: vec![s], bits: vec![0], base: vec![0] }), start + 1))
            }
            2 => Fse::read(src, start, end, max_symbol, max_log).map(|(t, p)| (Arc::new(t), p)),
            _ => match previous {
                Some(t) => Ok((t, start)),
                None => corrupt("zstd repeats no table"),
            },
        }
    }

    fn read(src: &[u8], start: i32, end: i32, max_symbol: i32, max_log: i32) -> R<(Fse, i32)> {
        let mut bits = ForwardBits { src, start, end, pos: 0 };
        let log = bits.read(4)? + 5;
        if log > max_log {
            return corrupt(format!("zstd FSE accuracy {log}"));
        }
        let mut counts = vec![0i32; (max_symbol + 1) as usize];
        let mut remaining = (1 << log) + 1;
        let mut threshold = 1 << log;
        let mut width = log + 1;
        let mut symbol = 0;
        let mut previous_zero = false;
        while remaining > 1 && symbol <= max_symbol {
            if previous_zero {
                let mut to = symbol;
                while bits.peek(16)? == 0xFFFF {
                    to += 24;
                    bits.skip(16);
                }
                while bits.peek(2)? == 3 {
                    to += 3;
                    bits.skip(2);
                }
                to += bits.read(2)?;
                if to > max_symbol + 1 {
                    return corrupt("zstd FSE zeros past the last symbol");
                }
                symbol = to;
                if symbol > max_symbol {
                    break;
                }
            }
            let max = 2 * threshold - 1 - remaining;
            let value = bits.peek(width)?;
            let mut count;
            if value & (threshold - 1) < max {
                count = value & (threshold - 1);
                bits.skip(width - 1);
            } else {
                count = value & (2 * threshold - 1);
                if count >= threshold {
                    count -= max;
                }
                bits.skip(width);
            }
            count -= 1;
            remaining -= count.abs();
            counts[symbol as usize] = count;
            symbol += 1;
            previous_zero = count == 0;
            while remaining < threshold {
                width -= 1;
                threshold = ((threshold as u32) >> 1) as i32;
            }
        }
        if remaining != 1 {
            return corrupt("zstd FSE counts do not add up");
        }
        let used = bits.bytes_used();
        if start + used > end {
            return corrupt("zstd FSE description runs past its end");
        }
        Ok((Fse::build(&counts, symbol, log)?, start + used))
    }

    fn build(counts: &[i32], symbols: i32, log: i32) -> R<Fse> {
        let size = 1i32 << log;
        let mut symbol = vec![0i32; size as usize];
        let mut next = vec![0i32; symbols as usize];
        let mut high = size - 1;
        for s in 0..symbols as usize {
            if counts[s] == -1 {
                *symbol.get_mut(usize::try_from(high).map_err(|_| Fail::Bounds)?).ok_or(Fail::Bounds)? = s as i32;
                high -= 1;
                next[s] = 1;
            } else {
                next[s] = counts[s];
            }
        }
        let step = (size >> 1) + (size >> 3) + 3;
        let mask = size - 1;
        let mut pos = 0;
        for (s, &count) in counts[..symbols as usize].iter().enumerate() {
            for _ in 0..count.max(0) {
                symbol[pos as usize] = s as i32;
                loop {
                    pos = (pos + step) & mask;
                    if pos <= high {
                        break;
                    }
                }
            }
        }
        if pos != 0 {
            return corrupt("zstd FSE table does not spread");
        }
        let mut bits = vec![0i32; size as usize];
        let mut base = vec![0i32; size as usize];
        for u in 0..size as usize {
            let slot = next.get_mut(symbol[u] as usize).ok_or(Fail::Bounds)?;
            let x = *slot;
            *slot += 1;
            bits[u] = log - high_bit(x);
            base[u] = x.wrapping_shl(bits[u] as u32).wrapping_sub(size);
        }
        Ok(Fse { log, symbol, bits, base })
    }
}

/// `Zstd.BackwardBits`: bits read from the end of a stream back, as zstd writes them: its last 1 bit marks the start.
struct BackwardBits<'a> {
    src: &'a [u8],
    start: i32,
    pos: i32,
}

impl<'a> BackwardBits<'a> {
    fn new(src: &'a [u8], start: i32, end: i32) -> R<Self> {
        if end <= start {
            return corrupt("zstd empty bitstream");
        }
        let last = u8(src, end - 1)?;
        if last == 0 {
            return corrupt("zstd bitstream without its end mark");
        }
        Ok(BackwardBits { src, start, pos: (end - 1 - start) * 8 + high_bit(last) })
    }

    fn finished(&self) -> bool {
        self.pos == 0
    }

    fn overflowed(&self) -> bool {
        self.pos < 0
    }

    fn peek(&self, n: i32) -> R<i32> {
        self.bits(self.pos.wrapping_sub(n), n)
    }

    fn skip(&mut self, n: i32) {
        self.pos = self.pos.wrapping_sub(n);
    }

    fn read(&mut self, n: i32) -> R<i32> {
        if n == 0 {
            return Ok(0);
        }
        self.pos = self.pos.wrapping_sub(n);
        self.bits(self.pos, n)
    }

    fn bits(&self, low: i32, n: i32) -> R<i32> {
        let high = low.wrapping_add(n);
        if high <= 0 {
            return Ok(0);
        }
        let first = if low < 0 { 0 } else { ((low as u32) >> 3) as i32 };
        let last = (((high - 1) as u32) >> 3) as i32;
        let mut acc = 0i64;
        let mut i = last;
        while i >= first {
            acc = acc.wrapping_shl(8) | i64::from(u8(self.src, self.start.wrapping_add(i))?);
            i -= 1;
        }
        let value = if low < 0 {
            acc.wrapping_shl(low.wrapping_neg() as u32)
        } else {
            ((acc as u64) >> ((low - first * 8) & 63)) as i64
        };
        Ok((value & (1i64.wrapping_shl(n as u32) - 1)) as i32)
    }
}

/// `Zstd.ForwardBits`.
struct ForwardBits<'a> {
    src: &'a [u8],
    start: i32,
    end: i32,
    pos: i32,
}

impl ForwardBits<'_> {
    fn peek(&self, n: i32) -> R<i32> {
        let mut acc = 0i64;
        let first = ((self.pos as u32) >> 3) as i32;
        let last = (((self.pos + n - 1) as u32) >> 3) as i32;
        let mut i = last;
        while i >= first {
            let b = if self.start + i < self.end { u8(self.src, self.start + i)? } else { 0 };
            acc = acc.wrapping_shl(8) | i64::from(b);
            i -= 1;
        }
        Ok((((acc as u64) >> ((self.pos - first * 8) & 63)) as i64 & (1i64.wrapping_shl(n as u32) - 1)) as i32)
    }

    fn skip(&mut self, n: i32) {
        self.pos += n;
    }

    fn read(&mut self, n: i32) -> R<i32> {
        let v = self.peek(n)?;
        self.pos += n;
        Ok(v)
    }

    fn bytes_used(&self) -> i32 {
        ((self.pos + 7) as u32 >> 3) as i32
    }
}

const LL_BASE: [i32; 36] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 28, 32, 40, 48, 64, 128, 256, 512, 1024,
    2048, 4096, 8192, 16384, 32768, 65536,
];
const LL_BITS: [i32; 36] =
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 3, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
const ML_BASE: [i32; 53] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32,
    33, 34, 35, 37, 39, 41, 43, 47, 51, 59, 67, 83, 99, 131, 259, 515, 1027, 2051, 4099, 8195, 16387, 32771, 65539,
];
const ML_BITS: [i32; 53] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2,
    3, 3, 4, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
];

const LL_DEFAULT: [i32; 36] =
    [4, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 2, 1, 1, 1, 1, 1, -1, -1, -1, -1];
const ML_DEFAULT: [i32; 53] = [
    1, 4, 3, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1, -1, -1, -1, -1, -1, -1, -1,
];
const OF_DEFAULT: [i32; 29] =
    [1, 1, 1, 1, 1, 1, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, -1, -1, -1, -1, -1];

struct Defaults {
    ll: Arc<Fse>,
    of: Arc<Fse>,
    ml: Arc<Fse>,
}

fn defaults() -> &'static Defaults {
    static D: OnceLock<Defaults> = OnceLock::new();
    D.get_or_init(|| {
        let table = |log, counts: &[i32]| match Fse::build(counts, counts.len() as i32, log) {
            Ok(t) => Arc::new(t),
            Err(_) => unreachable!("RFC 8878's default distributions spread"),
        };
        Defaults { ll: table(6, &LL_DEFAULT), of: table(5, &OF_DEFAULT), ml: table(6, &ML_DEFAULT) }
    })
}

fn byte(src: &[u8], at: i32) -> R<u8> {
    usize::try_from(at).ok().and_then(|i| src.get(i)).copied().ok_or(Fail::Bounds)
}

fn u8(src: &[u8], at: i32) -> R<i32> {
    byte(src, at).map(i32::from)
}

fn at_int(a: &[i32], i: i32) -> R<i32> {
    usize::try_from(i).ok().and_then(|i| a.get(i)).copied().ok_or(Fail::Bounds)
}

fn at_byte(a: &[u8], i: i32) -> R<u8> {
    usize::try_from(i).ok().and_then(|i| a.get(i)).copied().ok_or(Fail::Bounds)
}

fn le32(src: &[u8], at: i32) -> R<i32> {
    Ok(u8(src, at)?
        | (u8(src, at.wrapping_add(1))? << 8)
        | (u8(src, at.wrapping_add(2))? << 16)
        | (u8(src, at.wrapping_add(3))? << 24))
}

fn le_n(src: &[u8], at: i32, n: i32) -> R<i64> {
    let mut v = 0i64;
    for i in (0..n).rev() {
        v = v.wrapping_shl(8) | i64::from(u8(src, at.wrapping_add(i))?);
    }
    Ok(v)
}

const P1: u64 = 0x9E3779B185EBCA87;
const P2: u64 = 0xC2B2AE3D27D4EB4F;
const P3: u64 = 0x165667B19E3779F9;
const P4: u64 = 0x85EBCA77C2B2AE63;
const P5: u64 = 0x27D4EB2F165667C5;

/// `Zstd.xxh64`: XXH64 of [length] bytes of [src] from [from], seed 0: a frame's checksum is its low 32 bits.
pub fn xxh64(src: &[u8], from: i32, length: i32) -> i64 {
    let src = &src[from as usize..(from + length) as usize];
    let le64 = |at: usize| u64::from_le_bytes(src[at..at + 8].try_into().unwrap_or_default());
    let mut p = 0;
    let end = src.len();
    let mut h: u64;
    if end >= 32 {
        let mut v = [P1.wrapping_add(P2), P2, 0, P1.wrapping_neg()];
        while p + 32 <= end {
            for (i, lane) in v.iter_mut().enumerate() {
                *lane = round(*lane, le64(p + 8 * i));
            }
            p += 32;
        }
        h = v[0]
            .rotate_left(1)
            .wrapping_add(v[1].rotate_left(7))
            .wrapping_add(v[2].rotate_left(12))
            .wrapping_add(v[3].rotate_left(18));
        for x in v {
            h = (h ^ round(0, x)).wrapping_mul(P1).wrapping_add(P4);
        }
    } else {
        h = P5;
    }
    h = h.wrapping_add(end as u64);
    while p + 8 <= end {
        h = (h ^ round(0, le64(p))).rotate_left(27).wrapping_mul(P1).wrapping_add(P4);
        p += 8;
    }
    if p + 4 <= end {
        let w = u64::from(u32::from_le_bytes([src[p], src[p + 1], src[p + 2], src[p + 3]]));
        h = (h ^ w.wrapping_mul(P1)).rotate_left(23).wrapping_mul(P2).wrapping_add(P3);
        p += 4;
    }
    while p < end {
        h = (h ^ u64::from(src[p]).wrapping_mul(P5)).rotate_left(11).wrapping_mul(P1);
        p += 1;
    }
    h = (h ^ (h >> 33)).wrapping_mul(P2);
    h = (h ^ (h >> 29)).wrapping_mul(P3);
    (h ^ (h >> 32)) as i64
}

fn round(acc: u64, input: u64) -> u64 {
    acc.wrapping_add(input.wrapping_mul(P2)).rotate_left(31).wrapping_mul(P1)
}

fn high_bit(v: i32) -> i32 {
    31 - (v as u32).leading_zeros() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xxh64_known_values() {
        assert_eq!(xxh64(b"", 0, 0) as u64, 0xEF46DB3751D8E999);
        assert_eq!(xxh64(b"abc", 0, 3) as u64, 0x44BC2CF5AD770999);
    }

    const BLOCK: usize = MAX_BLOCK as usize;

    // a frame of one block after another, each with its kind, size and body, no size or checksum said
    fn frame(blocks: &[(u32, usize, &[u8])]) -> Vec<u8> {
        let mut out = vec![0x28, 0xB5, 0x2F, 0xFD, 0, 0x58];
        for (i, (kind, size, body)) in blocks.iter().enumerate() {
            let header = (*size as u32) << 3 | kind << 1 | u32::from(i + 1 == blocks.len());
            out.extend_from_slice(&header.to_le_bytes()[..3]);
            out.extend_from_slice(body);
        }
        out
    }

    // [blocks] blocks, each [size] bytes of 7
    fn repeated(blocks: usize, size: usize) -> Vec<u8> {
        frame(&vec![(1, size, &[7][..]); blocks])
    }

    // x, then a match of [length] of it, each table one code repeated
    fn matched(length: usize) -> Vec<u8> {
        let more = (length - 65539).to_le_bytes();
        let body = [0x08, b'x', 1, 0x54, 1, 0, 52, more[0], more[1], 1];
        frame(&[(2, body.len(), &body)])
    }

    fn read(data: &[u8]) -> Result<Vec<u8>, String> {
        decompress(data, 0, MAX_OUTPUT).map_err(|e| e.0)
    }

    #[test]
    fn skippable_frames_are_skipped() {
        let skippable = [0x5A, 0x2A, 0x4D, 0x18, 3, 0, 0, 0, 1, 2, 3];
        let data = [&skippable[..], &repeated(1, 5), &skippable].concat();
        assert_eq!(read(&data), Ok(vec![7; 5]));
    }

    // a few bytes of an imported file must not fill the memory
    #[test]
    fn a_few_bytes_make_no_more_than_a_block_and_a_dictionary_may() {
        assert_eq!(read(&repeated(2, BLOCK)), Ok(vec![7; 2 * BLOCK]));
        assert!(read(&repeated(1, BLOCK + 1)).is_err());
        assert_eq!(read(&matched(BLOCK - 1)), Ok(vec![b'x'; BLOCK]));
        assert!(read(&matched(BLOCK)).is_err_and(|e| e.contains("block makes more than")));
        // counted before any of it is made
        assert!(read(&repeated(1025, BLOCK)).is_err_and(|e| e.contains("output past")));
    }
}

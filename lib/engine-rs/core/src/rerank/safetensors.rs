// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::json::{self, Value};
use super::kernel::MatrixKernel;
use super::matrix::Matrix;
use crate::data::{DataError, Result, ensure};
use crate::text::{Text, lossy, u16s};
use std::collections::HashMap;

const HEADER_SIZE_BYTES: usize = 8;
const MAX_HEADER: i64 = 1 << 24;
const MAX_TENSORS: usize = 1024;
const MAX_DIM: f64 = (1 << 16) as f64;

/// `Safetensors.kt`: a safetensors file (F32 and I8 only) read in place. Untrusted: every size is checked
/// against the file before anything is read, the error saying what did not fit in the Kotlin reader's words.
pub struct Safetensors<'a> {
    bytes: &'a [u8],
    header: HashMap<Text, Value>,
    data_start: usize,
    data_size: usize,
    /// `__metadata__`: string keys to string values.
    pub metadata: HashMap<Text, Text>,
}

struct Entry {
    dtype: Text,
    shape: Vec<usize>,
    from: usize,
    to: usize,
}

fn shape_text(shape: &[usize]) -> String {
    format!("[{}]", shape.iter().map(usize::to_string).collect::<Vec<_>>().join(", "))
}

/// Java's `String(bytes, UTF_8)`: each malformed sequence as one U+FFFD where the JDK's decoder puts one, which an
/// error's place in the header counts (an encoded surrogate is one, where Rust's lossy decoding has three).
pub fn java_utf8(src: &[u8]) -> Text {
    const REPL: u16 = 0xFFFD;
    let cont = |b: u8| b & 0xc0 == 0x80;
    let mut out = Vec::with_capacity(src.len());
    let mut sp = 0;
    while sp < src.len() {
        let b1 = src[sp];
        sp += 1;
        let rest = src.len() - sp;
        if b1 < 0x80 {
            out.push(b1 as u16);
        } else if b1 >> 5 == 0b110 && b1 & 0x1e != 0 {
            if rest == 0 {
                out.push(REPL);
                break;
            }
            let b2 = src[sp];
            if cont(b2) {
                out.push((b1 as u16 & 0x1f) << 6 | b2 as u16 & 0x3f);
                sp += 1;
            } else {
                out.push(REPL);
            }
        } else if b1 >> 4 == 0b1110 {
            let bad_second = |b2: u8| b1 == 0xe0 && b2 & 0xe0 == 0x80 || !cont(b2);
            if rest >= 2 {
                let (b2, b3) = (src[sp], src[sp + 1]);
                if bad_second(b2) || !cont(b3) {
                    out.push(REPL);
                    sp += if bad_second(b2) { 0 } else { 1 };
                } else {
                    let c = (b1 as u16 & 0x0f) << 12 | (b2 as u16 & 0x3f) << 6 | b3 as u16 & 0x3f;
                    out.push(if (0xD800..0xE000).contains(&c) { REPL } else { c });
                    sp += 2;
                }
                continue;
            }
            out.push(REPL);
            if rest == 1 && bad_second(src[sp]) {
                continue;
            }
            break;
        } else if b1 >> 3 == 0b11110 {
            let bad_second = |b2: u8| {
                b1 > 0xf4 || b1 == 0xf0 && !(0x90..=0xbf).contains(&b2) || b1 == 0xf4 && b2 & 0xf0 != 0x80 || !cont(b2)
            };
            if rest >= 3 {
                let (b2, b3, b4) = (src[sp], src[sp + 1], src[sp + 2]);
                let c =
                    (b1 as u32 & 0x07) << 18 | (b2 as u32 & 0x3f) << 12 | (b3 as u32 & 0x3f) << 6 | b4 as u32 & 0x3f;
                if !cont(b2) || !cont(b3) || !cont(b4) || !(0x10000..=0x10FFFF).contains(&c) {
                    out.push(REPL);
                    sp += if bad_second(b2) {
                        0
                    } else if !cont(b3) {
                        1
                    } else {
                        2
                    };
                } else {
                    out.push((0xD800 + ((c - 0x10000) >> 10)) as u16);
                    out.push((0xDC00 + (c & 0x3ff)) as u16);
                    sp += 3;
                }
                continue;
            }
            out.push(REPL);
            if b1 > 0xf4 || rest > 0 && bad_second(src[sp]) {
                continue;
            }
            sp += 1;
            if sp < src.len() && !cont(src[sp]) {
                continue;
            }
            break;
        } else {
            out.push(REPL);
        }
    }
    out
}

impl<'a> Safetensors<'a> {
    pub fn new(bytes: &'a [u8]) -> Result<Self> {
        ensure!(bytes.len() >= HEADER_SIZE_BYTES, "truncated");
        let size = i64::from_le_bytes(bytes[..8].try_into().unwrap());
        ensure!(
            (2..=MAX_HEADER).contains(&size) && size <= (bytes.len() - HEADER_SIZE_BYTES) as i64,
            "bad header size {size}"
        );
        let size = size as usize;
        let text = java_utf8(&bytes[HEADER_SIZE_BYTES..HEADER_SIZE_BYTES + size]);
        let header = match json::parse(&text).map_err(DataError)? {
            Value::Object(m) => m,
            _ => return Err(DataError("header is no object".into())),
        };
        ensure!(header.len() <= MAX_TENSORS, "too many tensors");
        let metadata = header
            .get(&u16s("__metadata__"))
            .and_then(Value::as_object)
            .map(|m| {
                m.iter().filter_map(|(k, v)| v.as_string().map(|v| (k.clone(), v.clone()))).collect::<HashMap<_, _>>()
            })
            .unwrap_or_default();
        let data_start = HEADER_SIZE_BYTES + size;
        Ok(Safetensors { bytes, header, data_start, data_size: bytes.len() - data_start, metadata })
    }

    fn entry(&self, name: &str) -> Result<Entry> {
        let e = self.header.get(&u16s(name)).and_then(Value::as_object);
        let Some(e) = e else { return Err(DataError(format!("no tensor {name}"))) };
        let Some(dtype) = e.get(&u16s("dtype")).and_then(Value::as_string) else {
            return Err(DataError(format!("{name}: no dtype")));
        };
        let Some(dims) = e.get(&u16s("shape")).and_then(Value::as_array) else {
            return Err(DataError(format!("{name}: no shape")));
        };
        let mut shape = Vec::with_capacity(dims.len());
        for d in dims {
            match d.as_number() {
                Some(d) if (1.0..=MAX_DIM).contains(&d) && d == d.floor() => shape.push(d as usize),
                _ => return Err(DataError(format!("{name}: bad shape"))),
            }
        }
        let offsets: Vec<f64> = e
            .get(&u16s("data_offsets"))
            .and_then(Value::as_array)
            .unwrap_or(&[])
            .iter()
            .map(|v| v.as_number().filter(|d| *d == d.floor()).unwrap_or(-1.0))
            .collect();
        ensure!(
            offsets.len() == 2 && offsets[0] >= 0.0 && offsets[0] <= offsets[1] && offsets[1] <= self.data_size as f64,
            "{name}: bad offsets"
        );
        let item_size: i64 = if *dtype == u16s("F32") {
            4
        } else if *dtype == u16s("I8") {
            1
        } else {
            return Err(DataError(format!("{name}: dtype {}", lossy(dtype))));
        };
        // Long arithmetic, wrapping as the Kotlin reader's does
        let count = shape.iter().fold(1i64, |a, &d| a.wrapping_mul(d as i64));
        ensure!(count.wrapping_mul(item_size) == (offsets[1] - offsets[0]) as i64, "{name}: size does not match shape");
        Ok(Entry { dtype: dtype.clone(), shape, from: offsets[0] as usize, to: offsets[1] as usize })
    }

    /// `floats`: an F32 tensor of `shape`, copied out.
    pub fn floats(&self, name: &str, shape: &[usize]) -> Result<Vec<f32>> {
        let e = self.entry(name)?;
        ensure!(
            e.dtype == u16s("F32") && e.shape == shape,
            "{name}: expected F32 {}, got {} {}",
            shape_text(shape),
            lossy(&e.dtype),
            shape_text(&e.shape)
        );
        let bytes = &self.bytes[self.data_start + e.from..self.data_start + e.to];
        Ok(bytes.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect())
    }

    /// `matrix`: I8 with an F32 `.scale` per row, read in place and multiplied by `kernel`; or F32.
    pub fn matrix(
        &self,
        name: &str,
        rows: usize,
        columns: usize,
        kernel: &'static dyn MatrixKernel,
    ) -> Result<Matrix<'a>> {
        let e = self.entry(name)?;
        ensure!(e.shape == [rows, columns], "{name}: expected [{rows}, {columns}], got {}", shape_text(&e.shape));
        if e.dtype == u16s("F32") {
            return Ok(Matrix::Floats { rows, columns, w: self.floats(name, &[rows, columns])? });
        }
        let q = &self.bytes[self.data_start + e.from..self.data_start + e.to];
        let scales = self.floats(&format!("{name}.scale"), &[rows])?;
        Ok(Matrix::Quantized { rows, columns, q, scales, kernel })
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::json::{self, Value};
use super::kernel::MatrixKernel;
use super::matrix::Matrix;
use crate::data::{DataError, Result, ensure};
use crate::text::lossy;
use std::collections::HashMap;

const HEADER_SIZE_BYTES: usize = 8;
const MAX_HEADER: i64 = 1 << 24;
const MAX_TENSORS: usize = 1024;
const MAX_DIM: f64 = (1 << 16) as f64;

/// `Safetensors.kt`: a safetensors file (F32 and I8 only) read in place. Untrusted: every size is checked
/// against the file before anything is read, the error saying what did not fit.
pub struct Safetensors<'a> {
    bytes: &'a [u8],
    header: HashMap<String, Value>,
    data_start: usize,
    data_size: usize,
    /// `__metadata__`: string keys to string values.
    pub metadata: HashMap<String, String>,
}

struct Entry {
    dtype: String,
    shape: Vec<usize>,
    from: usize,
    to: usize,
}

fn shape_text(shape: &[usize]) -> String {
    format!("[{}]", shape.iter().map(usize::to_string).collect::<Vec<_>>().join(", "))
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
        let text = std::str::from_utf8(&bytes[HEADER_SIZE_BYTES..HEADER_SIZE_BYTES + size])
            .map_err(|_| DataError("header is not UTF-8".into()))?;
        let header = match json::parse(text).map_err(DataError)? {
            Value::Object(m) => m,
            _ => return Err(DataError("header is no object".into())),
        };
        ensure!(header.len() <= MAX_TENSORS, "too many tensors");
        let metadata = header
            .get("__metadata__")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter().filter_map(|(k, v)| v.as_string().map(|v| (k.clone(), lossy(v)))).collect::<HashMap<_, _>>()
            })
            .unwrap_or_default();
        let data_start = HEADER_SIZE_BYTES + size;
        Ok(Safetensors { bytes, header, data_start, data_size: bytes.len() - data_start, metadata })
    }

    fn entry(&self, name: &str) -> Result<Entry> {
        let e = self.header.get(name).and_then(Value::as_object);
        let Some(e) = e else { return Err(DataError(format!("no tensor {name}"))) };
        let Some(dtype) = e.get("dtype").and_then(Value::as_string).map(|d| lossy(d)) else {
            return Err(DataError(format!("{name}: no dtype")));
        };
        let Some(dims) = e.get("shape").and_then(Value::as_array) else {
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
            .get("data_offsets")
            .and_then(Value::as_array)
            .unwrap_or(&[])
            .iter()
            .map(|v| v.as_number().filter(|d| *d == d.floor()).unwrap_or(-1.0))
            .collect();
        ensure!(
            offsets.len() == 2 && offsets[0] >= 0.0 && offsets[0] <= offsets[1] && offsets[1] <= self.data_size as f64,
            "{name}: bad offsets"
        );
        let item_size: i64 = if dtype == "F32" {
            4
        } else if dtype == "I8" {
            1
        } else {
            return Err(DataError(format!("{name}: dtype {dtype}")));
        };
        // Long arithmetic, wrapping as the Kotlin reader's does
        let count = shape.iter().fold(1i64, |a, &d| a.wrapping_mul(d as i64));
        ensure!(count.wrapping_mul(item_size) == (offsets[1] - offsets[0]) as i64, "{name}: size does not match shape");
        Ok(Entry { dtype, shape, from: offsets[0] as usize, to: offsets[1] as usize })
    }

    /// `floats`: an F32 tensor of `shape`, copied out.
    pub fn floats(&self, name: &str, shape: &[usize]) -> Result<Vec<f32>> {
        let e = self.entry(name)?;
        ensure!(
            e.dtype == "F32" && e.shape == shape,
            "{name}: expected F32 {}, got {} {}",
            shape_text(shape),
            e.dtype,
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
        if e.dtype == "F32" {
            return Ok(Matrix::Floats { rows, columns, w: self.floats(name, &[rows, columns])? });
        }
        let q = &self.bytes[self.data_start + e.from..self.data_start + e.to];
        let scales = self.floats(&format!("{name}.scale"), &[rows])?;
        Ok(Matrix::Quantized { rows, columns, q, scales, kernel })
    }
}

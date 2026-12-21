// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::kernel::{MatrixKernel, dot_f, dot_q8};

/// `Matrix.kt`: a row-major weight matrix, int8 with a scale per row read in place (multiplied on int8-rounded
/// vectors by its kernel), or floats (`Matrix.Floats`, whose column-major layout in Kotlin is for the JIT: each row
/// sums in [`dot_f`]'s order either way).
pub enum Matrix<'a> {
    Quantized { rows: usize, columns: usize, q: &'a [u8], scales: Vec<f32>, kernel: &'static dyn MatrixKernel },
    Floats { rows: usize, columns: usize, w: Vec<f32> },
}

impl<'a> Matrix<'a> {
    pub fn rows(&self) -> usize {
        match self {
            Matrix::Quantized { rows, .. } | Matrix::Floats { rows, .. } => *rows,
        }
    }

    pub fn columns(&self) -> usize {
        match self {
            Matrix::Quantized { columns, .. } | Matrix::Floats { columns, .. } => *columns,
        }
    }

    /// `dot`: row `r` times `x`, as that row of [`Matrix::times_many`] gives it.
    pub fn dot(&self, x: &[f32], r: usize) -> f32 {
        match self {
            Matrix::Quantized { columns, q, scales, .. } => dot_q8(q, scales, *columns, x, r),
            Matrix::Floats { columns, w, .. } => dot_f(w, *columns, x, r),
        }
    }

    pub fn times(&self, x: &[f32], y: &mut [f32]) {
        self.times_many(x, 1, y);
    }

    /// `timesMany`: `m` vectors laid one after another in `x`, into `y` likewise.
    pub fn times_many(&self, x: &[f32], m: usize, y: &mut [f32]) {
        match self {
            Matrix::Quantized { rows, columns, q, scales, kernel } => {
                kernel.times_many_q8(q, scales, *rows, *columns, x, m, y)
            }
            Matrix::Floats { rows, columns, w } => {
                for v in 0..m {
                    let xv = &x[v * columns..(v + 1) * columns];
                    for r in 0..*rows {
                        y[v * rows + r] = dot_f(w, *columns, xv, r);
                    }
                }
            }
        }
    }

    /// `applyMany`: [`Matrix::times_many`], then the bias added.
    pub fn apply_many(&self, x: &[f32], m: usize, bias: &[f32], y: &mut [f32]) {
        self.times_many(x, m, y);
        let rows = self.rows();
        for v in 0..m {
            for o in 0..rows {
                y[v * rows + o] += bias[o];
            }
        }
    }

    pub fn apply(&self, x: &[f32], bias: &[f32], y: &mut [f32]) {
        self.apply_many(x, 1, bias, y);
    }

    /// `row`: row `r` as floats.
    pub fn row(&self, r: usize, out: &mut [f32]) {
        match self {
            Matrix::Quantized { columns, q, scales, .. } => {
                let scale = scales[r];
                for (i, o) in out[..*columns].iter_mut().enumerate() {
                    *o = q[r * columns + i] as i8 as f32 * scale;
                }
            }
            Matrix::Floats { columns, w, .. } => out[..*columns].copy_from_slice(&w[r * columns..(r + 1) * columns]),
        }
    }

    /// `unpacked`: as floats, four times the memory, not the app's numbers.
    pub fn unpacked(self) -> Matrix<'a> {
        match self {
            Matrix::Quantized { rows, columns, .. } => {
                let mut w = vec![0f32; rows * columns];
                for r in 0..rows {
                    self.row(r, &mut w[r * columns..(r + 1) * columns]);
                }
                Matrix::Floats { rows, columns, w }
            }
            floats => floats,
        }
    }
}

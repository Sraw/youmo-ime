// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! ARMv8.2's SDOT: youmo-matrix's `dotsQ8Sdot`. Its instructions are SIGILL on a CPU without them, so only a
//! [`crate::Kind::Sdot`] kernel, made where the CPU runs them, calls in here.

use std::arch::aarch64::*;

#[inline]
#[target_feature(enable = "neon,dotprod")]
unsafe fn block<const R: usize, const V: usize>(
    q: *const i8,
    columns: usize,
    xq: *const i8,
    rows: usize,
    dots: *mut i32,
) {
    // SAFETY: rows r < R of q and vectors v < V of xq and dots, as the caller sized them
    unsafe {
        let mut a = [[vdupq_n_s32(0); V]; R];
        let mut i = 0;
        while i < columns {
            let mut w = [vdupq_n_s8(0); R];
            for (r, w) in w.iter_mut().enumerate() {
                *w = vld1q_s8(q.add(r * columns + i));
            }
            for v in 0..V {
                let x = vld1q_s8(xq.add(v * columns + i));
                for r in 0..R {
                    a[r][v] = vdotq_s32(a[r][v], w[r], x);
                }
            }
            i += 16;
        }
        for r in 0..R {
            for v in 0..V {
                *dots.add(v * rows + r) = vaddvq_s32(a[r][v]);
            }
        }
    }
}

#[inline]
#[target_feature(enable = "neon,dotprod")]
unsafe fn rows_of<const V: usize>(q: *const i8, columns: usize, xq: *const i8, rows: usize, dots: *mut i32) {
    let mut r = 0;
    // SAFETY: each block's rows are below `rows`
    unsafe {
        while r + 4 <= rows {
            block::<4, V>(q.add(r * columns), columns, xq, rows, dots.add(r));
            r += 4;
        }
        while r < rows {
            block::<1, V>(q.add(r * columns), columns, xq, rows, dots.add(r));
            r += 1;
        }
    }
}

/// `dotsQ8Sdot`.
///
/// # Safety
/// The CPU runs SDOT; `columns` is a multiple of 16; `q` is `rows × columns`, `xq` is `m × columns`, `dots` is
/// `m × rows`.
#[target_feature(enable = "neon,dotprod")]
pub unsafe fn dots(q: &[u8], columns: usize, xq: &[i8], m: usize, rows: usize, dots: &mut [i32]) {
    let (q, xq, dots) = (q.as_ptr() as *const i8, xq.as_ptr(), dots.as_mut_ptr());
    let mut v = 0;
    // SAFETY: each group of vectors is below `m`
    unsafe {
        while v + 4 <= m {
            rows_of::<4>(q, columns, xq.add(v * columns), rows, dots.add(v * rows));
            v += 4;
        }
        while v + 2 <= m {
            rows_of::<2>(q, columns, xq.add(v * columns), rows, dots.add(v * rows));
            v += 2;
        }
        while v < m {
            rows_of::<1>(q, columns, xq.add(v * columns), rows, dots.add(v * rows));
            v += 1;
        }
    }
}

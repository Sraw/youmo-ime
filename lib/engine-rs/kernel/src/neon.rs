// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! ARMv8.0 NEON: youmo-matrix's `dotsMlal` and float `rowBlockMany`. The callers hand in slices of exactly the
//! sizes read, so every pointer below stays inside them.

use std::arch::aarch64::*;

/// `blockMlal<R, V>`: SMULL and SMLAL2 add two int8 products in int16, SADALP pairs of those into int32. With
/// activations in [-127, 127] two products stay within ±32512, so the int16 never overflows and the sums are exact.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn block_mlal<const R: usize, const V: usize>(
    q: *const i8,
    columns: usize,
    xq: *const i8,
    rows: usize,
    dots: *mut i32,
) {
    // SAFETY: rows r < R of q and vectors v < V of xq and dots, as the caller sized them
    unsafe {
        let mut a = [[vdupq_n_s32(0); V]; R];
        // the end known before the loop: testing `i + 16 <= columns` kept a copy of every row's pointer live across
        // iterations for the tail, a third more instructions in the one-vector block
        let end = columns - columns % 16;
        let mut i = 0;
        while i < end {
            let mut w = [vdupq_n_s8(0); R];
            for (r, w) in w.iter_mut().enumerate() {
                *w = vld1q_s8(q.add(r * columns + i));
            }
            for v in 0..V {
                let x = vld1q_s8(xq.add(v * columns + i));
                for r in 0..R {
                    let p = vmull_s8(vget_low_s8(w[r]), vget_low_s8(x));
                    let p = vmlal_high_s8(p, w[r], x);
                    a[r][v] = vpadalq_s16(a[r][v], p);
                }
            }
            i += 16;
        }
        for r in 0..R {
            for v in 0..V {
                let mut s = vaddvq_s32(a[r][v]);
                for j in i..columns {
                    s = s.wrapping_add(*q.add(r * columns + j) as i32 * *xq.add(v * columns + j) as i32);
                }
                *dots.add(v * rows + r) = s;
            }
        }
    }
}

#[inline]
#[target_feature(enable = "neon")]
unsafe fn rows_mlal<const V: usize>(q: *const i8, columns: usize, xq: *const i8, rows: usize, dots: *mut i32) {
    let mut r = 0;
    // SAFETY: each block's rows are below `rows`
    unsafe {
        while r + 4 <= rows {
            block_mlal::<4, V>(q.add(r * columns), columns, xq, rows, dots.add(r));
            r += 4;
        }
        while r < rows {
            block_mlal::<1, V>(q.add(r * columns), columns, xq, rows, dots.add(r));
            r += 1;
        }
    }
}

/// `dotsMlal`.
///
/// # Safety
/// `q` is `rows × columns`, `xq` is `m × columns` with no -128, `dots` is `m × rows`.
#[target_feature(enable = "neon")]
pub unsafe fn dots_mlal(q: &[u8], columns: usize, xq: &[i8], m: usize, rows: usize, dots: &mut [i32]) {
    let (q, xq, dots) = (q.as_ptr() as *const i8, xq.as_ptr(), dots.as_mut_ptr());
    let mut v = 0;
    // SAFETY: each group of vectors is below `m`
    unsafe {
        while v + 3 <= m {
            rows_mlal::<3>(q, columns, xq.add(v * columns), rows, dots.add(v * rows));
            v += 3;
        }
        while v + 2 <= m {
            rows_mlal::<2>(q, columns, xq.add(v * columns), rows, dots.add(v * rows));
            v += 2;
        }
        while v < m {
            rows_mlal::<1>(q, columns, xq.add(v * columns), rows, dots.add(v * rows));
            v += 1;
        }
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! ARMv8.0 NEON: youmo-matrix's `dotsMlal` and float `rowBlockMany`. The callers hand in slices of exactly the
//! sizes read, so every pointer below stays inside them.

use std::arch::aarch64::*;

/// Floats as clang's `__builtin_convertvector` of 8 int8s gives them: exact.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn floats8(q: *const i8) -> (float32x4_t, float32x4_t) {
    // SAFETY: the caller's 8 bytes
    let w = vmovl_s8(unsafe { vld1_s8(q) });
    (vcvtq_f32_s32(vmovl_s16(vget_low_s16(w))), vcvtq_f32_s32(vmovl_high_s16(w)))
}

#[inline]
#[target_feature(enable = "neon")]
fn sum4(v: float32x4_t) -> f32 {
    (vgetq_lane_f32::<0>(v) + vgetq_lane_f32::<1>(v)) + (vgetq_lane_f32::<2>(v) + vgetq_lane_f32::<3>(v))
}

/// `rowBlockMany<N, V>`: N rows times V vectors, eight columns at a time in two sums of four lanes each, so each
/// (row, vector) adds up as `lanes` in the scalar kernel. Multiply and add apart: a fused one would change the bits.
#[inline]
#[target_feature(enable = "neon")]
unsafe fn row_block_many<const N: usize, const V: usize>(
    q: *const i8,
    columns: usize,
    x: *const f32,
    rows: usize,
    y: *mut f32,
) {
    // SAFETY: rows r < N of q and vectors v < V of x and y, as the caller sized them
    unsafe {
        let mut a = [[[vdupq_n_f32(0.0); 2]; V]; N];
        let end = columns - columns % 8;
        let mut i = 0;
        while i < end {
            let mut w = [[vdupq_n_f32(0.0); 2]; N];
            for (r, w) in w.iter_mut().enumerate() {
                let (w0, w1) = floats8(q.add(r * columns + i));
                *w = [w0, w1];
            }
            for v in 0..V {
                let x0 = vld1q_f32(x.add(v * columns + i));
                let x1 = vld1q_f32(x.add(v * columns + i + 4));
                for r in 0..N {
                    a[r][v][0] = vaddq_f32(a[r][v][0], vmulq_f32(x0, w[r][0]));
                    a[r][v][1] = vaddq_f32(a[r][v][1], vmulq_f32(x1, w[r][1]));
                }
            }
            i += 8;
        }
        for v in 0..V {
            for r in 0..N {
                let mut s = sum4(a[r][v][0]) + sum4(a[r][v][1]);
                for j in i..columns {
                    s += *x.add(v * columns + j) * *q.add(r * columns + j) as f32;
                }
                *y.add(v * rows + r) = s;
            }
        }
    }
}

#[inline]
#[target_feature(enable = "neon")]
unsafe fn rows_many<const V: usize>(q: *const i8, columns: usize, x: *const f32, rows: usize, y: *mut f32) {
    let mut r = 0;
    // SAFETY: each block's rows are below `rows`
    unsafe {
        while r + 4 <= rows {
            row_block_many::<4, V>(q.add(r * columns), columns, x, rows, y.add(r));
            r += 4;
        }
        while r < rows {
            row_block_many::<1, V>(q.add(r * columns), columns, x, rows, y.add(r));
            r += 1;
        }
    }
}

/// `times`/`timesMany` before the scales: `y[v * rows + r]` = row `r` · vector `v` in floats.
///
/// # Safety
/// `q` is `rows × columns`, `x` is `m × columns`, `y` is `m × rows`.
#[target_feature(enable = "neon")]
pub unsafe fn times_many(q: &[u8], columns: usize, x: &[f32], m: usize, rows: usize, y: &mut [f32]) {
    let (q, x, y) = (q.as_ptr() as *const i8, x.as_ptr(), y.as_mut_ptr());
    let mut v = 0;
    // SAFETY: each pair or single vector is below `m`
    unsafe {
        while v + 2 <= m {
            rows_many::<2>(q, columns, x.add(v * columns), rows, y.add(v * rows));
            v += 2;
        }
        while v < m {
            rows_many::<1>(q, columns, x.add(v * columns), rows, y.add(v * rows));
            v += 1;
        }
    }
}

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

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! x86-64's int8 products: SSE4.1 and AVX2 by 16-bit pairs, VNNI by its sums of four. Each needs its CPU feature, so
//! only a kernel made where the CPU has it calls in here. 256 bits at most: 512-bit loops lower some CPUs' clocks.

use std::arch::x86_64::*;
use youmo_engine::rerank::kernel;

/// `$name`: `dots[v * rows + r]` = row `r` of `q` · vector `v` of `xq`, the rows in tiles of `$n`. Every vector meets a
/// tile before the next one is read: the vocabulary's matrix outgrows the L2 cache, so it is read once.
macro_rules! dots {
    (
        $(#[$doc:meta])*
        $name:ident, $tile:ident, $tail:ident, $step:literal, $features:literal, $alone:literal, [$($n:literal),+]
    ) => {
        $(#[$doc])*
        ///
        /// # Safety
        /// The CPU has the features; `q` is `rows × columns`, `xq` is `m × columns`, `dots` is `m × rows`.
        #[target_feature(enable = $features)]
        pub unsafe fn $name(q: &[u8], columns: usize, xq: &[i8], m: usize, rows: usize, dots: &mut [i32]) {
            let whole = columns - columns % $step;
            let (w, x, d) = (q.as_ptr() as *const i8, xq.as_ptr(), dots.as_mut_ptr());
            let mut r = 0;
            // SAFETY: a tile's rows are below `rows`, its vectors below `m`, its columns below `whole`
            unsafe {
                while m == 1 && rows - r >= $alone {
                    $tile::<$alone, 1>(w.add(r * columns), columns, whole, x, rows, d.add(r));
                    r += $alone;
                }
                $(while rows - r >= $n {
                    let w = w.add(r * columns);
                    let mut v = 0;
                    while v + 2 <= m {
                        $tile::<$n, 2>(w, columns, whole, x.add(v * columns), rows, d.add(v * rows + r));
                        v += 2;
                    }
                    if v < m {
                        $tile::<$n, 1>(w, columns, whole, x.add(v * columns), rows, d.add(v * rows + r));
                    }
                    r += $n;
                })+
            }
            if whole < columns {
                $tail(q, columns, whole, xq, m, rows, dots);
            }
        }
    };
}

/// The columns from `whole` on, for every loop.
#[inline(always)]
fn tail(q: &[u8], columns: usize, whole: usize, xq: &[i8], m: usize, rows: usize, dots: &mut [i32]) {
    for v in 0..m {
        let x = &xq[v * columns + whole..(v + 1) * columns];
        for r in 0..rows {
            let d = &mut dots[v * rows + r];
            *d = d.wrapping_add(kernel::dot_i8(&q[r * columns + whole..(r + 1) * columns], x));
        }
    }
}

#[inline(never)]
#[target_feature(enable = "sse4.1")]
fn tail_sse41(q: &[u8], columns: usize, whole: usize, xq: &[i8], m: usize, rows: usize, dots: &mut [i32]) {
    tail(q, columns, whole, xq, m, rows, dots);
}

// never inlined, as take_off below: avx512vl brings avx512f, with which the compiler turns a plain loop inside
// avx512_vnni into 512-bit ones
#[inline(never)]
#[target_feature(enable = "avx2")]
fn tail_avx2(q: &[u8], columns: usize, whole: usize, xq: &[i8], m: usize, rows: usize, dots: &mut [i32]) {
    tail(q, columns, whole, xq, m, rows, dots);
}

/// 128 × each vector's sum over its first `whole` columns, off its dots: what the weights as w + 128 added.
#[inline(never)]
#[target_feature(enable = "avx2")]
fn take_off(columns: usize, whole: usize, xq: &[i8], m: usize, rows: usize, dots: &mut [i32]) {
    for v in 0..m {
        let x = &xq[v * columns..v * columns + whole];
        let over = x.iter().fold(0i32, |s, &x| s.wrapping_add(x as i32)).wrapping_mul(128);
        for d in &mut dots[v * rows..(v + 1) * rows] {
            *d = d.wrapping_sub(over);
        }
    }
}

/// Each of the registers' sum, one after another into `out`.
#[inline]
#[target_feature(enable = "sse4.1")]
unsafe fn sums128<const R: usize>(a: [__m128i; R], out: *mut i32) {
    let at = |r: usize| if r < R { a[r] } else { _mm_setzero_si128() };
    for r in (0..R).step_by(4) {
        let s = _mm_hadd_epi32(_mm_hadd_epi32(at(r), at(r + 1)), _mm_hadd_epi32(at(r + 2), at(r + 3)));
        let mut four = [0i32; 4];
        // SAFETY: `four` holds the register, `out` the caller's R sums
        unsafe {
            _mm_storeu_si128(four.as_mut_ptr() as *mut __m128i, s);
            std::ptr::copy_nonoverlapping(four.as_ptr(), out.add(r), 4.min(R - r));
        }
    }
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn sums256<const R: usize>(a: [__m256i; R], out: *mut i32) {
    let at = |r: usize| if r < R { a[r] } else { _mm256_setzero_si256() };
    for r in (0..R).step_by(4) {
        let s = _mm256_hadd_epi32(_mm256_hadd_epi32(at(r), at(r + 1)), _mm256_hadd_epi32(at(r + 2), at(r + 3)));
        let s = _mm_add_epi32(_mm256_castsi256_si128(s), _mm256_extracti128_si256::<1>(s));
        let mut four = [0i32; 4];
        // SAFETY: `four` holds the register, `out` the caller's R sums
        unsafe {
            _mm_storeu_si128(four.as_mut_ptr() as *mut __m128i, s);
            std::ptr::copy_nonoverlapping(four.as_ptr(), out.add(r), 4.min(R - r));
        }
    }
}

// |w| × (x with w's sign): one side unsigned as PMADDUBSW wants, and with x in [-127, 127] a pair is at most 128 × 127
// × 2, so its int16 never saturates
#[inline]
#[target_feature(enable = "sse4.1")]
unsafe fn tile_sse41<const R: usize, const V: usize>(
    q: *const i8,
    columns: usize,
    whole: usize,
    xq: *const i8,
    rows: usize,
    dots: *mut i32,
) {
    let one = _mm_set1_epi16(1);
    let mut a = [[_mm_setzero_si128(); R]; V];
    // SAFETY: R rows of q, V vectors of xq and R of each one's dots, as the caller sized them
    unsafe {
        for i in (0..whole).step_by(16) {
            for r in 0..R {
                let w = _mm_loadu_si128(q.add(r * columns + i) as *const __m128i);
                let size = _mm_abs_epi8(w);
                for v in 0..V {
                    let x = _mm_sign_epi8(_mm_loadu_si128(xq.add(v * columns + i) as *const __m128i), w);
                    a[v][r] = _mm_add_epi32(a[v][r], _mm_madd_epi16(_mm_maddubs_epi16(size, x), one));
                }
            }
        }
        for v in 0..V {
            sums128(a[v], dots.add(v * rows));
        }
    }
}

// as tile_sse41, 32 columns at a time
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn tile_avx2<const R: usize, const V: usize>(
    q: *const i8,
    columns: usize,
    whole: usize,
    xq: *const i8,
    rows: usize,
    dots: *mut i32,
) {
    let one = _mm256_set1_epi16(1);
    let mut a = [[_mm256_setzero_si256(); R]; V];
    // SAFETY: R rows of q, V vectors of xq and R of each one's dots, as the caller sized them
    unsafe {
        for i in (0..whole).step_by(32) {
            for r in 0..R {
                let w = _mm256_loadu_si256(q.add(r * columns + i) as *const __m256i);
                let size = _mm256_abs_epi8(w);
                for v in 0..V {
                    let x = _mm256_sign_epi8(_mm256_loadu_si256(xq.add(v * columns + i) as *const __m256i), w);
                    a[v][r] = _mm256_add_epi32(a[v][r], _mm256_madd_epi16(_mm256_maddubs_epi16(size, x), one));
                }
            }
        }
        for v in 0..V {
            sums256(a[v], dots.add(v * rows));
        }
    }
}

dots!(
    /// 16 columns at a time, for activations with no -128.
    sse41,
    tile_sse41,
    tail_sse41,
    16,
    "sse4.1",
    4,
    [4, 1]
);
dots!(
    /// 32 columns at a time, for activations with no -128.
    avx2,
    tile_avx2,
    tail_avx2,
    32,
    "avx2",
    4,
    [4, 1]
);

/// VPDPBUSD takes one side unsigned: the weights as w + 128, and 128 × the vector's sum taken off after, once a vector
/// for all rows. Its int32 sums do not saturate. One loop in the instruction's two encodings: many CPUs have only one.
macro_rules! vnni {
    ($name:ident, $raised:ident, $tile:ident, $dpbusd:ident, $features:literal) => {
        #[inline]
        #[target_feature(enable = $features)]
        unsafe fn $tile<const R: usize, const V: usize>(
            q: *const i8,
            columns: usize,
            whole: usize,
            xq: *const i8,
            rows: usize,
            dots: *mut i32,
        ) {
            let raise = _mm256_set1_epi8(-128);
            let mut a = [[_mm256_setzero_si256(); R]; V];
            // SAFETY: R rows of q, V vectors of xq and R of each one's dots, as the caller sized them
            unsafe {
                for i in (0..whole).step_by(32) {
                    let mut x = [raise; V];
                    for (v, x) in x.iter_mut().enumerate() {
                        *x = _mm256_loadu_si256(xq.add(v * columns + i) as *const __m256i);
                    }
                    for r in 0..R {
                        let w = _mm256_loadu_si256(q.add(r * columns + i) as *const __m256i);
                        let w = _mm256_xor_si256(w, raise);
                        for v in 0..V {
                            a[v][r] = $dpbusd(a[v][r], w, x[v]);
                        }
                    }
                }
                for v in 0..V {
                    sums256(a[v], dots.add(v * rows));
                }
            }
        }

        // a vector alone has 12 rows at once: with 4, the next product would wait for the sum it adds to
        dots!(
            /// The products of w + 128.
            $raised,
            $tile,
            tail_avx2,
            32,
            $features,
            12,
            [4, 1]
        );

        /// 32 columns at a time, for any activations.
        ///
        /// # Safety
        /// The CPU has the features; `q` is `rows × columns`, `xq` is `m × columns`, `dots` is `m × rows`.
        #[target_feature(enable = $features)]
        pub unsafe fn $name(q: &[u8], columns: usize, xq: &[i8], m: usize, rows: usize, dots: &mut [i32]) {
            // SAFETY: the caller's
            unsafe { $raised(q, columns, xq, m, rows, dots) };
            take_off(columns, columns - columns % 32, xq, m, rows, dots);
        }
    };
}

vnni!(avx_vnni, raised_avx, tile_avx_vnni, _mm256_dpbusd_avx_epi32, "avx2,avxvnni");
vnni!(avx512_vnni, raised_avx512, tile_avx512_vnni, _mm256_dpbusd_epi32, "avx2,avx512vnni,avx512vl");

/// The core's own float formulas compiled for a CPU feature, so the same operations and bits: eight lanes or four at a
/// time, and `floor` an instruction where plain x86-64 calls a function for each number.
macro_rules! floats {
    ($times:ident, $gelu:ident, $log_sums:ident, $features:literal) => {
        /// # Safety
        /// The CPU has the features.
        #[target_feature(enable = $features)]
        pub unsafe fn $times(
            q: &[u8],
            scales: &[f32],
            rows: usize,
            columns: usize,
            x: &[f32],
            m: usize,
            y: &mut [f32],
            dots: impl FnOnce(&[u8], usize, &[i8], usize, usize, &mut [i32]),
        ) {
            kernel::times_many_q8_by(q, scales, rows, columns, x, m, y, dots);
        }

        /// # Safety
        /// The CPU has the features.
        #[target_feature(enable = $features)]
        pub unsafe fn $gelu(x: &mut [f32]) {
            kernel::gelu_all(x);
        }

        /// # Safety
        /// The CPU has the features.
        #[target_feature(enable = $features)]
        pub unsafe fn $log_sums(logits: &[f32], m: usize, vocab: usize, out: &mut [f32]) {
            kernel::log_sums_f(logits, m, vocab, out);
        }
    };
}

floats!(times_many_q8_sse41, gelu_all_sse41, log_sums_sse41, "sse4.1");
floats!(times_many_q8_avx2, gelu_all_avx2, log_sums_avx2, "avx2");

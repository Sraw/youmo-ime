// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `MatrixKernel.kt`: the matrix products and the float formulas of the sentence model. Every one is a fixed
//! sequence of IEEE single (or double) operations with no fused multiply-add and no libm, so the Kotlin
//! engine's JVM kernel, its C++ one and these give the same bits.

const Q8: f32 = 127.0;
const LANES: usize = 8;

/// Java's `Math.max(float, float)`, Kotlin's `maxOf`: NaN wins, and +0 is above -0.
#[inline(always)]
pub fn java_max(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        return a;
    }
    if a == 0.0 && b == 0.0 && a.is_sign_negative() {
        return b;
    }
    if a >= b { a } else { b }
}

/// Kotlin's `Float.coerceIn`: NaN passes through.
#[inline(always)]
fn coerce_in(x: f32, min: f32, max: f32) -> f32 {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

/// A whole float within ±2^22 as an int, read from the bits of its sum with 1.5 × 2^23: Rust's `as` saturates, for
/// which x86-64 takes the numbers one by one.
#[inline(always)]
fn whole(x: f32) -> i32 {
    (x + 12582912.0).to_bits() as i32 - 0x4b40_0000
}

/// `quantize`: `x` as int8 into `out`, scaled by its largest magnitude; returns the scale back.
// inlined where it is called, as are the other loops over floats: a SIMD kernel compiles them for its CPU's features
#[inline(always)]
pub fn quantize(x: &[f32], out: &mut [i8]) -> f32 {
    // the largest is the same in any order, and a NaN anywhere wins
    let eights = x.chunks_exact(LANES);
    let rest = eights.remainder();
    let mut largest = [0f32; LANES];
    for eight in eights {
        for (m, v) in largest.iter_mut().zip(eight) {
            *m = java_max(*m, v.abs());
        }
    }
    let max = largest.iter().chain(rest).fold(0f32, |m, v| java_max(m, v.abs()));
    let out = &mut out[..x.len()];
    if max == 0.0 {
        out.fill(0);
        return 0.0;
    }
    let inv = Q8 / max;
    for (o, &v) in out.iter_mut().zip(x) {
        let t = (v * inv + 0.5).floor();
        // Java's conversion takes NaN to 0
        let t = if t.is_nan() { 0.0 } else { t };
        *o = whole(coerce_in(t, -Q8, Q8)) as i8;
    }
    max / Q8
}

/// `MatrixKernel.kt`: the int8 matrix products, which hold nearly all of a sentence model's time. Every kernel
/// gives [`Scalar`]'s bits; one in another crate may use SIMD (core has no `unsafe`), and a binding passes it
/// to [`super::SentenceModel::load_with`].
pub trait MatrixKernel: Send + Sync {
    /// `times`: `y[r] = scales[r] × (row r · x)` in floats, summed as [`dot_q`].
    fn times(&self, q: &[u8], scales: &[f32], rows: usize, columns: usize, x: &[f32], y: &mut [f32]) {
        for (r, y) in y[..rows].iter_mut().enumerate() {
            *y = dot_q(q, scales, columns, x, r);
        }
    }

    /// `timesMany`: [`MatrixKernel::times`] for `m` vectors laid one after another in `x`, into `y` likewise.
    fn times_many(&self, q: &[u8], scales: &[f32], rows: usize, columns: usize, x: &[f32], m: usize, y: &mut [f32]) {
        for v in 0..m {
            self.times(q, scales, rows, columns, &x[v * columns..(v + 1) * columns], &mut y[v * rows..(v + 1) * rows]);
        }
    }

    /// `timesManyQ8`: as [`MatrixKernel::times_many`] with each vector rounded to int8 first; see [`times_many_q8`].
    fn times_many_q8(&self, q: &[u8], scales: &[f32], rows: usize, columns: usize, x: &[f32], m: usize, y: &mut [f32]) {
        times_many_q8_by(q, scales, rows, columns, x, m, y, dots_q8);
    }

    /// `geluF`: [`gelu_all`].
    fn gelu_all(&self, x: &mut [f32]) {
        gelu_all(x);
    }

    /// `logSumsF`: [`log_sums_f`].
    fn log_sums(&self, logits: &[f32], m: usize, vocab: usize, out: &mut [f32]) {
        log_sums_f(logits, m, vocab, out);
    }
}

/// `MatrixKernel.JVM`: the kernel in plain loops, the reference every other kernel is held to.
pub struct Scalar;

impl MatrixKernel for Scalar {}

/// The integer dot product of an int8 row and an int8-rounded vector: exact in any order, wrapping as Java's `Int`.
#[inline]
pub fn dot_i8(row: &[u8], x: &[i8]) -> i32 {
    row.iter().zip(x).fold(0i32, |s, (&a, &b)| s.wrapping_add(a as i8 as i32 * b as i32))
}

/// youmo-matrix's `dotsQ8` as its portable loop: `dots[v * rows + r]` = row `r` of `q` · vector `v` of `xq`, each
/// row read once for all vectors. Integers, so every kernel's sums are these.
pub fn dots_q8(q: &[u8], columns: usize, xq: &[i8], m: usize, rows: usize, dots: &mut [i32]) {
    for r in 0..rows {
        let row = &q[r * columns..(r + 1) * columns];
        for v in 0..m {
            dots[v * rows + r] = dot_i8(row, &xq[v * columns..(v + 1) * columns]);
        }
    }
}

/// `MatrixKernel.timesManyQ8`: `m` vectors of `x`, each rounded to int8 ([`quantize`]), times the int8 rows of `q`
/// and their `scales`, into `y`; `dots` takes the integer products as [`dots_q8`] does, so a SIMD kernel shares the
/// float steps around them.
#[inline(always)]
pub fn times_many_q8_by(
    q: &[u8],
    scales: &[f32],
    rows: usize,
    columns: usize,
    x: &[f32],
    m: usize,
    y: &mut [f32],
    dots: impl FnOnce(&[u8], usize, &[i8], usize, usize, &mut [i32]),
) {
    let mut xq = vec![0i8; m * columns];
    let mut sx = vec![0f32; m];
    for v in 0..m {
        sx[v] = quantize(&x[v * columns..(v + 1) * columns], &mut xq[v * columns..(v + 1) * columns]);
    }
    let mut d = vec![0i32; m * rows];
    dots(&q[..rows * columns], columns, &xq, m, rows, &mut d);
    for v in 0..m {
        for r in 0..rows {
            y[v * rows + r] = d[v * rows + r] as f32 * scales[r] * sx[v];
        }
    }
}

/// [`Scalar`]'s `timesManyQ8`.
pub fn times_many_q8(q: &[u8], scales: &[f32], rows: usize, columns: usize, x: &[f32], m: usize, y: &mut [f32]) {
    Scalar.times_many_q8(q, scales, rows, columns, x, m, y);
}

/// `Matrix.Quantized.dot`: one row's logit, the same sum as that row in [`times_many_q8`].
pub fn dot_q8(q: &[u8], scales: &[f32], columns: usize, x: &[f32], r: usize) -> f32 {
    let mut xq = vec![0i8; columns];
    let sx = quantize(&x[..columns], &mut xq);
    dot_i8(&q[r * columns..(r + 1) * columns], &xq) as f32 * scales[r] * sx
}

/// Eight sums, added as `((s0 + s1) + (s2 + s3)) + ((s4 + s5) + (s6 + s7))`, then the tail one by one.
#[inline(always)]
fn lanes(columns: usize, term: impl Fn(usize) -> f32) -> f32 {
    let mut s = [0f32; LANES];
    let end = columns - columns % LANES;
    let mut i = 0;
    while i < end {
        for (k, lane) in s.iter_mut().enumerate() {
            *lane += term(i + k);
        }
        i += LANES;
    }
    let mut sum = (s[0] + s[1]) + (s[2] + s[3]) + ((s[4] + s[5]) + (s[6] + s[7]));
    while i < columns {
        sum += term(i);
        i += 1;
    }
    sum
}

/// `dotQ`: row `r` of int8 `q` times float `x`, in float, times its scale (the `MatrixKernel.JVM`'s `times`).
pub fn dot_q(q: &[u8], scales: &[f32], columns: usize, x: &[f32], r: usize) -> f32 {
    let base = r * columns;
    lanes(columns, |i| x[i] * (q[base + i] as i8 as f32)) * scales[r]
}

/// `dotF`: row `r` of row-major `w` times `x`.
pub fn dot_f(w: &[f32], columns: usize, x: &[f32], r: usize) -> f32 {
    let base = r * columns;
    lanes(columns, |i| x[i] * w[base + i])
}

/// `expF`: e^x in floats, Cephes' expf; within 2 ulp of e^x on [-87, 88].
#[allow(clippy::approx_constant)]
#[inline(always)]
pub fn exp_f(x0: f32) -> f32 {
    let x1 = coerce_in(x0, -87.3, 88.3);
    let fx = (x1 * 1.442695 + 0.5).floor();
    let mut x = x1 - fx * 0.6933594;
    x -= fx * -2.1219444e-4;
    let z = x * x;
    let mut y = 1.9875691e-4f32;
    y = y * x + 1.3981999e-3;
    y = y * x + 8.333452e-3;
    y = y * x + 4.1665796e-2;
    y = y * x + 0.16666666;
    y = y * x + 0.5;
    y = y * z + x + 1.0;
    y * f32::from_bits((whole(fx).wrapping_add(127) << 23) as u32)
}

/// `geluF`: GELU with Abramowitz–Stegun 7.1.26's erf on [`exp_f`].
#[inline(always)]
pub fn gelu_f(x: f32) -> f32 {
    let z = (x * 0.70710677).abs();
    let t = 1.0 / (1.0 + 0.3275911 * z);
    let mut p = 1.0614054f32;
    p = p * t + -1.4531521;
    p = p * t + 1.4214138;
    p = p * t + -0.28449672;
    p = p * t + 0.2548296;
    let e = 1.0 - p * t * exp_f(-(z * z));
    let erf = if x >= 0.0 { e } else { -e };
    0.5 * x * (1.0 + erf)
}

/// `logF`: ln x in floats, Cephes' logf.
pub fn log_f(x0: f32) -> f32 {
    if x0.is_nan() || x0 < 0.0 {
        return f32::NAN;
    }
    if x0 == 0.0 {
        return f32::NEG_INFINITY;
    }
    if x0 == f32::INFINITY {
        return x0;
    }
    let mut bits = x0.to_bits() as i32;
    let mut e = -126;
    if bits < MIN_NORMAL_BITS {
        bits = (x0 * 8388608.0).to_bits() as i32;
        e -= 23;
    }
    e += ((bits as u32) >> 23) as i32;
    // the mantissa in [0.5, 1), as frexpf gives it
    let mut x = f32::from_bits(((bits & 0x007f_ffff) | 0x3f00_0000) as u32);
    if x < 0.70710677 {
        e -= 1;
        x = x + x - 1.0;
    } else {
        x -= 1.0;
    }
    let z = x * x;
    let mut y = 0.070376836f32;
    y = y * x + -0.1151461;
    y = y * x + 0.116769984;
    y = y * x + -0.12420141;
    y = y * x + 0.14249323;
    y = y * x + -0.16668057;
    y = y * x + 0.20000714;
    y = y * x + -0.24999994;
    y = y * x + 0.3333333;
    y = y * x * z;
    let fe = e as f32;
    y += -2.1219444e-4 * fe;
    y += -0.5 * z;
    x += y;
    x += 0.6933594 * fe;
    x
}

const MIN_NORMAL_BITS: i32 = 0x0080_0000;

/// `logSumF`: log Σ e^l over `logits`, the max plus [`log_f`] of the sum in doubles of [`exp_f`] terms.
#[inline(always)]
pub fn log_sum_f(logits: &[f32]) -> f32 {
    // a NaN is never the larger; of 0 and -0 either may win, log_f being above -0 then
    let larger = |a: f32, b: f32| if b > a { b } else { a };
    let eights = logits.chunks_exact(LANES);
    let rest = eights.remainder();
    let mut largest = [f32::NEG_INFINITY; LANES];
    for eight in eights {
        for (m, &l) in largest.iter_mut().zip(eight) {
            *m = larger(*m, l);
        }
    }
    let max = largest.iter().chain(rest).fold(f32::NEG_INFINITY, |m, &l| larger(m, l));
    let mut sum = 0f64;
    // the terms some at a time, the sum in their order
    for some in logits.chunks(64) {
        let mut terms = [0f32; 64];
        for (t, &l) in terms.iter_mut().zip(some) {
            *t = exp_f(l - max);
        }
        for &t in &terms[..some.len()] {
            sum += t as f64;
        }
    }
    max + log_f(sum as f32)
}

/// `MatrixKernel.geluF` over a run of floats in place.
#[inline(always)]
pub fn gelu_all(x: &mut [f32]) {
    for v in x {
        *v = gelu_f(*v);
    }
}

/// `MatrixKernel.logSumsF`: each of `m` rows of `vocab` logits' [`log_sum_f`].
#[inline(always)]
pub fn log_sums_f(logits: &[f32], m: usize, vocab: usize, out: &mut [f32]) {
    for v in 0..m {
        out[v] = log_sum_f(&logits[v * vocab..(v + 1) * vocab]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_is_javas() {
        assert!(java_max(0.0, f32::NAN).is_nan());
        assert!(java_max(f32::NAN, 1.0).is_nan());
        assert!(java_max(-0.0, 0.0).is_sign_positive());
        assert!(java_max(0.0, -0.0).is_sign_positive());
    }

    #[test]
    fn formulas_are_close_to_libm() {
        for i in -400..400 {
            let x = i as f32 / 10.0;
            let e = exp_f(x);
            assert!(((e as f64 - (x as f64).exp()) / (x as f64).exp()).abs() < 1e-6, "{x}");
            if x > 0.0 {
                assert!((log_f(x) as f64 - (x as f64).ln()).abs() < 1e-6, "{x}");
            }
        }
        assert_eq!(log_f(0.0), f32::NEG_INFINITY);
        assert!(log_f(-1.0).is_nan());
        assert!((log_sum_f(&[0.0, 0.0]) - 2f32.ln()).abs() < 1e-6);
    }

    // contract: the formulas one number after another, which the loops above only rearrange for the compiler
    mod plain {
        use super::super::{Q8, java_max, log_f};

        pub fn quantize(x: &[f32], out: &mut [i8]) -> f32 {
            let max = x.iter().fold(0f32, |m, v| java_max(m, v.abs()));
            if max == 0.0 {
                out.fill(0);
                return 0.0;
            }
            let inv = Q8 / max;
            for (o, &v) in out.iter_mut().zip(x) {
                *o = (((v * inv + 0.5) as f64).floor() as i32).clamp(-127, 127) as i8;
            }
            max / Q8
        }

        #[allow(clippy::approx_constant)]
        pub fn exp(x0: f32) -> f32 {
            let x1 = x0.clamp(-87.3, 88.3);
            let fx = ((x1 * 1.442695 + 0.5) as f64).floor() as f32;
            let x = x1 - fx * 0.6933594 - fx * -2.1219444e-4;
            let powers = [1.3981999e-3, 8.333452e-3, 4.1665796e-2, 0.16666666, 0.5];
            let y = powers.iter().fold(1.9875691e-4f32, |y, c| y * x + c);
            (y * (x * x) + x + 1.0) * f32::from_bits((((fx as i32) + 127) << 23) as u32)
        }

        pub fn gelu(x: f32) -> f32 {
            let z = (x * 0.70710677).abs();
            let t = 1.0 / (1.0 + 0.3275911 * z);
            let p = [-1.4531521, 1.4214138, -0.28449672, 0.2548296].iter().fold(1.0614054f32, |p, c| p * t + c);
            let e = 1.0 - p * t * exp(-(z * z));
            0.5 * x * (1.0 + if x >= 0.0 { e } else { -e })
        }

        pub fn log_sum(logits: &[f32]) -> f32 {
            let max = logits.iter().fold(f32::NEG_INFINITY, |m, &l| if l > m { l } else { m });
            let sum = logits.iter().fold(0f64, |s, &l| s + exp(l - max) as f64);
            max + log_f(sum as f32)
        }
    }

    // to the bit, and a NaN as any NaN
    fn same(a: f32, b: f32) -> bool {
        a.to_bits() == b.to_bits() || a.is_nan() && b.is_nan()
    }

    #[test]
    fn the_formulas_are_the_plain_ones() {
        let mut seed = 1u32;
        let mut random = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed ^ seed >> 16
        };
        // NaNs whose payloads' low bits are not 0, which a conversion by the number's bits must not let through
        let special = [0x7fc0_0001, 0xffc1_2345, 0x7f80_0055, 0x7f80_0000, 0xff80_0000, 0x8000_0000, 1, 0x7f7f_ffff];
        for n in (0..=200).chain([8192]) {
            for kind in 0..5 {
                let x: Vec<f32> = (0..n)
                    .map(|i| match (kind, i % 13) {
                        (0, _) => (random() >> 8) as f32 / (1 << 22) as f32 - 2.0,
                        (1, _) => (random() >> 8) as f32 / (1 << 17) as f32 - 64.0,
                        // a NaN among ordinary numbers, at any place
                        (2, _) if i == n / 2 => f32::from_bits(special[n % 3]),
                        (3, 5) => f32::from_bits(special[(i / 13 + n) % special.len()]),
                        (2 | 3, _) => (random() >> 8) as f32 / (1 << 20) as f32 - 8.0,
                        _ => f32::from_bits(random()),
                    })
                    .collect();
                let (mut expected, mut actual) = (vec![1i8; n], vec![1i8; n]);
                let scales = (plain::quantize(&x, &mut expected), quantize(&x, &mut actual));
                assert!(same(scales.0, scales.1), "quantize's scale, {n} kind {kind}: {scales:?}");
                assert_eq!(expected, actual, "quantize, {n} kind {kind}");
                let sums = (plain::log_sum(&x), log_sum_f(&x));
                assert!(same(sums.0, sums.1), "log sum, {n} kind {kind}: {sums:?}");
                let mut gelu = x.clone();
                gelu_all(&mut gelu);
                for (&x, &g) in x.iter().zip(&gelu) {
                    assert!(same(plain::gelu(x), g), "gelu {x} ({:#x})", x.to_bits());
                    assert!(same(plain::exp(x), exp_f(x)), "exp {x} ({:#x})", x.to_bits());
                }
            }
        }
    }

    // the doubles' sum rounds to a float, which hides its order but for a sum halfway between two floats: 1 and a term
    // that makes it so, then terms that are each lost beside 1 and that count when they are added to one another first
    #[test]
    fn the_log_sum_adds_the_terms_in_their_order() {
        let halfway = (0..4000)
            .filter_map(|i| {
                let term = (4 * i + 1) as f32 * f32::EPSILON / 2.0;
                let near = term.ln().to_bits();
                (near - 8..near + 8).map(f32::from_bits).find(|&x| exp_f(x) == term)
            })
            .next()
            .expect("a logit whose term is halfway");
        for n in [10, 64, 65, 130, 200] {
            let mut logits = vec![-37.5; n];
            logits[..2].copy_from_slice(&[0.0, halfway]);
            assert_eq!(plain::log_sum(&logits).to_bits(), log_sum_f(&logits).to_bits(), "{n}");
            logits.reverse();
            assert_eq!(plain::log_sum(&logits).to_bits(), log_sum_f(&logits).to_bits(), "{n} reversed");
        }
    }

    #[test]
    fn rows_agree_with_the_batch() {
        let q: Vec<u8> = (0..3 * 10).map(|i| (i * 37 % 255) as u8).collect();
        let scales = [0.5, 0.25, 2.0];
        let x: Vec<f32> = (0..20).map(|i| (i as f32 - 7.5) / 3.0).collect();
        let mut y = [0f32; 6];
        times_many_q8(&q, &scales, 3, 10, &x, 2, &mut y);
        for v in 0..2 {
            for r in 0..3 {
                assert_eq!(y[v * 3 + r].to_bits(), dot_q8(&q, &scales, 10, &x[v * 10..], r).to_bits());
            }
        }
        let mut z = [1i8; 4];
        assert_eq!(quantize(&[0.0; 4], &mut z), 0.0);
        assert_eq!(z, [0; 4]);
    }
}

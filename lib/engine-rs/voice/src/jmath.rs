// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Java's `Math.max`, `min` and `round`: a NaN wins, -0 is under +0. Rust's `f64::max` drops a NaN instead.

pub fn max64(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == b {
        return if a.is_sign_negative() { b } else { a };
    }
    if a > b { a } else { b }
}

pub fn min64(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == b {
        return if a.is_sign_negative() { a } else { b };
    }
    if a < b { a } else { b }
}

pub fn fmax32(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    if a == b {
        return if a.is_sign_negative() { b } else { a };
    }
    if a > b { a } else { b }
}

pub fn fmin32(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    if a == b {
        return if a.is_sign_negative() { a } else { b };
    }
    if a < b { a } else { b }
}

/// `Double.roundToInt()`: half up, saturating; a NaN throws in Kotlin, so it is the caller's to keep out.
pub fn round_to_int(x: f64) -> i32 {
    assert!(!x.is_nan(), "roundToInt of NaN");
    let f = x.floor();
    let r = if x - f >= 0.5 { f + 1.0 } else { f };
    r.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

/// `Float.roundToInt()`.
pub fn round_to_int32(x: f32) -> i32 {
    assert!(!x.is_nan(), "roundToInt of NaN");
    let f = x.floor();
    let r = if x - f >= 0.5 { f + 1.0 } else { f };
    if r >= 2_147_483_648.0 {
        i32::MAX
    } else if r <= -2_147_483_648.0 {
        i32::MIN
    } else {
        r as i32
    }
}

/// Bits as Kotlin's `toBits()` writes them: every NaN the canonical one.
pub fn bits32(v: f32) -> u32 {
    if v.is_nan() { f32::NAN.to_bits() } else { v.to_bits() }
}

pub fn bits64(v: f64) -> u64 {
    if v.is_nan() { f64::NAN.to_bits() } else { v.to_bits() }
}

/// `Float.compare`: a NaN over everything, -0 under +0.
pub fn compare32(a: f32, b: f32) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    if a < b {
        return Ordering::Less;
    }
    if a > b {
        return Ordering::Greater;
    }
    let (x, y) = (bits32(a) as i32, bits32(b) as i32);
    x.cmp(&y)
}

/// Kotlin's `maxBy` over [n] indices by a float: the first of the greatest.
pub fn max_by_index(n: usize, value: impl Fn(usize) -> f32) -> usize {
    let mut at = 0;
    let mut max = value(0);
    for i in 1..n {
        let v = value(i);
        if compare32(v, max).is_gt() {
            at = i;
            max = v;
        }
    }
    at
}

/// `Arrays.binarySearch` on ints, as Java answers it on any array.
pub fn binary_search(a: &[i32], key: i32) -> i32 {
    let (mut low, mut high) = (0i32, a.len() as i32 - 1);
    while low <= high {
        let mid = ((low + high) as u32 >> 1) as i32;
        let v = a[mid as usize];
        if v < key {
            low = mid + 1;
        } else if v > key {
            high = mid - 1;
        } else {
            return mid;
        }
    }
    -(low + 1)
}

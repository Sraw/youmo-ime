// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `InkFeatures`: the recognizers' inputs computed exactly as the training code (`portable.py`) does, a
//! skeletonised raster with 8 gradient maps, and a path. Strokes are x, y pixel pairs, at least one point.

use super::fdlibm;
use crate::data::java_max;

pub const RASTER: usize = 128;
pub const SIZE: usize = 64;
pub const DIRS: usize = 8;
pub const CHAR_PATH_DIM: usize = 7;

const PAD: usize = 8;
const RADIUS: f64 = 2.5;
const SEQ_STEP: f64 = 0.04;

/// Ink that is not strokes of x, y pairs, or none at all (`InkFeatures.check`'s `require`s).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InkError {
    /// "a stroke is x, y pairs"
    OddStroke,
    /// "no ink"
    NoInk,
}

impl std::fmt::Display for InkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            InkError::OddStroke => "a stroke is x, y pairs",
            InkError::NoInk => "no ink",
        })
    }
}

fn check(strokes: &[Vec<f32>]) -> Result<(), InkError> {
    if !strokes.iter().all(|s| s.len() % 2 == 0) {
        return Err(InkError::OddStroke);
    }
    if !strokes.iter().any(|s| !s.is_empty()) {
        return Err(InkError::NoInk);
    }
    Ok(())
}

/// `Math.min(double, double)`: NaN wins, -0 below +0.
#[inline]
fn min_d(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        a
    } else if a == 0.0 && b == 0.0 && b.is_sign_negative() {
        b
    } else if a <= b {
        a
    } else {
        b
    }
}

/// `Math.max(double, double)`: NaN wins, +0 above -0.
#[inline]
fn max_d(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        a
    } else if a == 0.0 && b == 0.0 && a.is_sign_negative() {
        b
    } else if a >= b {
        a
    } else {
        b
    }
}

/// `Math.min(float, float)`.
#[inline]
fn min_f(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        a
    } else if a == 0.0 && b == 0.0 && b.is_sign_negative() {
        b
    } else if a <= b {
        a
    } else {
        b
    }
}

/// `InkFeatures.charImage`: [planes] of [rasterize].
pub fn char_image(strokes: &[Vec<f32>]) -> Result<Vec<f32>, InkError> {
    Ok(planes(&rasterize(strokes, RASTER)?, RASTER, SIZE))
}

/// `InkFeatures.rasterize`: the strokes scaled into [size] square, PAD from the edges, drawn RADIUS thick.
pub fn rasterize(strokes: &[Vec<f32>], size: usize) -> Result<Vec<bool>, InkError> {
    check(strokes)?;
    let (mut lo_x, mut lo_y, mut hi_x, mut hi_y) = (f64::MAX, f64::MAX, -f64::MAX, -f64::MAX);
    for s in strokes {
        for p in s.chunks_exact(2) {
            lo_x = min_d(lo_x, p[0] as f64);
            hi_x = max_d(hi_x, p[0] as f64);
            lo_y = min_d(lo_y, p[1] as f64);
            hi_y = max_d(hi_y, p[1] as f64);
        }
    }
    let span = max_d(max_d(hi_x - lo_x, hi_y - lo_y), 1e-3);
    let k = (size as i32 - 2 * PAD as i32 - 1) as f64 / span;
    let off_x = (size as f64 - (hi_x - lo_x) * k) / 2.0;
    let off_y = (size as f64 - (hi_y - lo_y) * k) / 2.0;
    let mut img = vec![false; size * size];
    for s in strokes {
        let n = s.len() / 2;
        let qx: Vec<f64> = (0..n).map(|i| (s[2 * i] as f64 - lo_x) * k + off_x).collect();
        let qy: Vec<f64> = (0..n).map(|i| (s[2 * i + 1] as f64 - lo_y) * k + off_y).collect();
        if n == 1 {
            segment(&mut img, size, qx[0], qy[0], qx[0], qy[0]);
        } else {
            for i in 0..n.saturating_sub(1) {
                segment(&mut img, size, qx[i], qy[i], qx[i + 1], qy[i + 1]);
            }
        }
    }
    Ok(img)
}

fn segment(img: &mut [bool], size: usize, ax: f64, ay: f64, bx: f64, by: f64) {
    let x0 = max_d(0.0, (min_d(ax, bx) - RADIUS).floor()) as i32;
    let x1 = min_d(size as f64 - 1.0, (max_d(ax, bx) + RADIUS).ceil()) as i32;
    let y0 = max_d(0.0, (min_d(ay, by) - RADIUS).floor()) as i32;
    let y1 = min_d(size as f64 - 1.0, (max_d(ay, by) + RADIUS).ceil()) as i32;
    let dx = bx - ax;
    let dy = by - ay;
    let n = dx * dx + dy * dy;
    for y in y0..=y1 {
        for x in x0..=x1 {
            // clamp lets NaN through, as coerceIn does
            let t = if n > 0.0 { (((x as f64 - ax) * dx + (y as f64 - ay) * dy) / n).clamp(0.0, 1.0) } else { 0.0 };
            let ex = x as f64 - ax - t * dx;
            let ey = y as f64 - ay - t * dy;
            if ex * ex + ey * ey <= RADIUS * RADIUS {
                img[y as usize * size + x as usize] = true;
            }
        }
    }
}

// scikit-image's Zhang-Suen table (BSD-3): 8 neighbours from upper left clockwise, to 1/2 (removed in that pass),
// 3 (either), 0 (kept)
#[rustfmt::skip]
const THIN: [u8; 256] = [
    0, 0, 0, 1, 0, 0, 1, 3, 0, 0, 3, 1, 1, 0, 1, 3, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 2, 0, 3, 0, 3, 3,
    0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 3, 0, 2, 2,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    2, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 3, 0, 2, 0,
    0, 0, 3, 1, 0, 0, 1, 3, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1,
    3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    2, 3, 1, 3, 0, 0, 1, 3, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    2, 3, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 3, 3, 0, 1, 0, 0, 0, 0, 2, 2, 0, 0, 2, 0, 0, 0,
];

/// `InkFeatures.thin`: thins to one-pixel lines (scikit-image's `skeletonize`).
pub fn thin(img: &[bool], w: usize, h: usize) -> Vec<bool> {
    let pw = w + 2;
    let mut a = vec![0u8; pw * (h + 2)];
    for y in 0..h {
        for x in 0..w {
            if img[y * w + x] {
                a[(y + 1) * pw + x + 1] = 1;
            }
        }
    }
    let mut kill = vec![false; a.len()];
    let mut removed = true;
    while removed {
        removed = false;
        for pass in 1..=2 {
            if thin_pass(&mut a, &mut kill, w, h, pass) {
                removed = true;
            }
        }
    }
    (0..w * h).map(|i| a[(i / w + 1) * pw + i % w + 1] != 0).collect()
}

fn thin_pass(a: &mut [u8], kill: &mut [bool], w: usize, h: usize, pass: u8) -> bool {
    let pw = w + 2;
    let mut any = false;
    for y in 1..=h {
        for x in 1..=w {
            let i = y * pw + x;
            let kind = if a[i] == 0 {
                0
            } else {
                let code = a[i - pw - 1] as usize
                    + 2 * a[i - pw] as usize
                    + 4 * a[i - pw + 1] as usize
                    + 8 * a[i + 1] as usize
                    + 16 * a[i + pw + 1] as usize
                    + 32 * a[i + pw] as usize
                    + 64 * a[i + pw - 1] as usize
                    + 128 * a[i - 1] as usize;
                THIN[code]
            };
            kill[i] = kind == 3 || kind == pass;
            any = any || kill[i];
        }
    }
    if any {
        for (v, &k) in a.iter_mut().zip(kill.iter()) {
            if k {
                *v = 0;
            }
        }
    }
    any
}

/// `InkFeatures.planes`: ink and [DIRS] gradient maps of a skeleton: OpenCV's 3 x 3 dilate, 5 x 5 Gaussian
/// (sigma 1), Sobel split between the two nearest directions, halved to [out].
pub fn planes(ink: &[bool], size: usize, out: usize) -> Vec<f32> {
    let dil = widen(&thin(ink, size, size), size);
    let g = gaussian5();
    let blur = correlate(&dil, size, size, &g, &g);
    let gx = correlate(&blur, size, size, &[-1.0, 0.0, 1.0], &[1.0, 2.0, 1.0]);
    let gy = correlate(&blur, size, size, &[1.0, 2.0, 1.0], &[-1.0, 0.0, 1.0]);
    let mut full = vec![vec![0f32; size * size]; 1 + DIRS];
    full[0].copy_from_slice(&blur);
    let turn = (2.0 * std::f64::consts::PI) as f32;
    for i in 0..size * size {
        let (x, y) = (gx[i], gy[i]);
        if x == 0.0 && y == 0.0 {
            continue;
        }
        let mag = ((x * x + y * y) as f64).sqrt() as f32;
        let mut angle = fdlibm::atan2(y as f64, x as f64) as f32 % turn;
        if angle < 0.0 {
            angle += turn;
        }
        let a = angle / turn * DIRS as f32;
        let lo = (a as i32 % DIRS as i32) as usize;
        let w = a - a.floor();
        full[1 + lo][i] += mag * (1.0 - w);
        full[1 + (lo + 1) % DIRS][i] += mag * w;
    }
    let plane = out * out;
    let mut res = vec![0f32; (1 + DIRS) * plane];
    for (p, f) in full.iter().enumerate() {
        shrink(f, size, out, &mut res, p * plane);
    }
    let ink_max = java_max(1e-6, peak(&res[..plane]));
    for v in &mut res[..plane] {
        *v /= ink_max;
    }
    let dir_max = java_max(1e-6, peak(&res[plane..]));
    for v in &mut res[plane..] {
        *v /= dir_max;
    }
    res
}

fn peak(v: &[f32]) -> f32 {
    v[1..].iter().fold(v[0], |m, &x| java_max(m, x))
}

fn widen(sk: &[bool], size: usize) -> Vec<f32> {
    let mut out = vec![0f32; size * size];
    for (i, _) in sk.iter().enumerate().filter(|(_, s)| **s) {
        let (x, y) = (i % size, i / size);
        for yy in y.saturating_sub(1)..=(y + 1).min(size - 1) {
            for xx in x.saturating_sub(1)..=(x + 1).min(size - 1) {
                out[yy * size + xx] = 1.0;
            }
        }
    }
    out
}

fn shrink(plane: &[f32], size: usize, out: usize, res: &mut [f32], at: usize) {
    let f = size / out;
    for y in 0..out {
        for x in 0..out {
            let mut s = 0f32;
            for dy in 0..f {
                for dx in 0..f {
                    s += plane[(y * f + dy) * size + x * f + dx];
                }
            }
            res[at + y * out + x] = s / (f * f) as f32;
        }
    }
}

// Math.exp of -2 and -0.5, the kernel's only exponentials besides exp(0): as the JVM's bits, which another libm
// could round otherwise
const EXP_TWO: f64 = f64::from_bits(0x3FC1_52AA_A3BF_81CC);
const EXP_HALF: f64 = f64::from_bits(0x3FE3_68B2_FC6F_960A);

fn gaussian5() -> [f32; 5] {
    // exp(-((i - 2)^2) / 2)
    let k = [EXP_TWO, EXP_HALF, 1.0, EXP_HALF, EXP_TWO];
    let mut sum = 0.0;
    for v in k {
        sum += v;
    }
    k.map(|v| (v / sum) as f32)
}

/// Separable correlation with OpenCV's default border: reflected, the edge pixel not repeated.
fn correlate(a: &[f32], w: usize, h: usize, kx: &[f32], ky: &[f32]) -> Vec<f32> {
    let r = (kx.len() / 2) as i32;
    let reflect = |i: i32, n: i32| -> usize {
        (if i < 0 {
            -i
        } else if i >= n {
            2 * n - 2 - i
        } else {
            i
        }) as usize
    };
    let mut tmp = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut s = 0f32;
            for (i, &k) in kx.iter().enumerate() {
                s += k * a[y * w + reflect(x as i32 + i as i32 - r, w as i32)];
            }
            tmp[y * w + x] = s;
        }
    }
    let mut res = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut s = 0f32;
            for (i, &k) in ky.iter().enumerate() {
                s += k * tmp[reflect(y as i32 + i as i32 - r, h as i32) * w + x];
            }
            res[y * w + x] = s;
        }
    }
    res
}

/// `InkFeatures.charPath`: points every SEQ_STEP along each stroke, each x, y, the move, its direction, and 1
/// at pen-down.
pub fn char_path(strokes: &[Vec<f32>]) -> Result<Vec<f32>, InkError> {
    check(strokes)?;
    let (mut lo_x, mut lo_y, mut hi_x, mut hi_y) = (f32::MAX, f32::MAX, -f32::MAX, -f32::MAX);
    for s in strokes {
        for p in s.chunks_exact(2) {
            lo_x = min_f(lo_x, p[0]);
            hi_x = java_max(hi_x, p[0]);
            lo_y = min_f(lo_y, p[1]);
            hi_y = java_max(hi_y, p[1]);
        }
    }
    let span = java_max(java_max(hi_x - lo_x, hi_y - lo_y), 1e-3);
    let cx = (lo_x + hi_x) / 2.0;
    let cy = (lo_y + hi_y) / 2.0;
    let mut out = Vec::new();
    let (mut px, mut py) = (0f32, 0f32);
    let mut started = false;
    for s in strokes {
        let moved: Vec<f32> =
            s.iter().enumerate().map(|(i, &v)| if i % 2 == 0 { (v - cx) / span } else { (v - cy) / span }).collect();
        let q = resample(&moved, SEQ_STEP);
        for i in (0..q.len()).step_by(2) {
            let dx = if started { q[i] - px } else { 0.0 };
            let dy = if started { q[i + 1] - py } else { 0.0 };
            let n = (fdlibm::hypot(dx as f64, dy as f64) as f32 as f64 + 1e-6) as f32;
            out.extend_from_slice(&[q[i], q[i + 1], dx, dy, dx / n, dy / n, if i == 0 { 1.0 } else { 0.0 }]);
            px = q[i];
            py = q[i + 1];
            started = true;
        }
    }
    Ok(out)
}

/// `InkFeatures.resample`: points every [step] along a polyline, its last too (numpy's `interp`).
pub fn resample(pts: &[f32], step: f64) -> Vec<f32> {
    let n = pts.len() / 2;
    if n < 2 {
        return pts.to_vec();
    }
    let mut dist = vec![0f64; n];
    let mut acc = 0f32;
    for i in 1..n {
        let dx = pts[2 * i] - pts[2 * i - 2];
        let dy = pts[2 * i + 1] - pts[2 * i - 1];
        acc += ((dx * dx + dy * dy) as f64).sqrt() as f32;
        dist[i] = acc as f64;
    }
    let total = dist[n - 1];
    if total < 1e-6 {
        return vec![pts[0], pts[1]];
    }
    let count = (total / step).ceil() as i32;
    let mut out = vec![0f32; 2 * (count as usize + 1)];
    let mut j = 0;
    for k in 0..=count {
        let t = if k < count { k as f64 * step } else { total };
        while j < n - 2 && dist[j + 1] <= t {
            j += 1;
        }
        out[2 * k as usize] = interp(t, &dist, pts, j, 0);
        out[2 * k as usize + 1] = interp(t, &dist, pts, j, 1);
    }
    out
}

fn interp(t: f64, dist: &[f64], pts: &[f32], j: usize, axis: usize) -> f32 {
    let last = dist.len() - 1;
    if t >= dist[last] {
        return pts[2 * last + axis];
    }
    let f0 = pts[2 * j + axis] as f64;
    let f1 = pts[2 * j + 2 + axis] as f64;
    let slope = (f1 - f0) / (dist[j + 1] - dist[j]);
    let mut v = slope * (t - dist[j]) + f0;
    if v.is_nan() {
        v = slope * (t - dist[j + 1]) + f1;
        if v.is_nan() && f0 == f1 {
            v = f0;
        }
    }
    v as f32
}

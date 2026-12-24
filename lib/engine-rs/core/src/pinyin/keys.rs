// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Keys slipped onto their neighbours: QWERTY's neighbours, tap places ([`Touch`]) and what a slip costs
//! (`KeyNeighbours.kt`, `Touch.kt`, `Slips.kt`).

use crate::data::java_min0;
use std::sync::OnceLock;

/// Letters a finger may hit instead of the one meant on the app's QWERTY (`KeyNeighbours`): either side and
/// the touching keys above and below (rows offset half a key and a key and a half).
pub fn key_neighbours(c: u16) -> &'static [u8] {
    static TABLE: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        const ROWS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];
        const OFFSETS: [f64; 3] = [0.0, 0.5, 1.5];
        let mut out = vec![Vec::new(); 128];
        for (r, row) in ROWS.iter().enumerate() {
            for (i, c) in row.bytes().enumerate() {
                let x = OFFSETS[r] + i as f64;
                let mut near = Vec::new();
                for other in r.saturating_sub(1)..=(r + 1).min(ROWS.len() - 1) {
                    for (j, d) in ROWS[other].bytes().enumerate() {
                        let dx = (OFFSETS[other] + j as f64 - x).abs();
                        if d != c && (if other == r { dx <= 1.0 } else { dx < 1.0 }) {
                            near.push(d);
                        }
                    }
                }
                out[c as usize] = near;
            }
        }
        out
    });
    table.get(c as usize).map(|v| v.as_slice()).unwrap_or(&[])
}

/// A neighbouring key: what it types, its centre and size in the tapped key's units (`Near`).
#[derive(Clone, Debug, PartialEq)]
pub struct Near {
    pub char: u16,
    pub nx: f32,
    pub ny: f32,
    pub nw: f32,
    pub nh: f32,
    /// A layout puts its letters one over another, so places along them run down.
    pub stacked: bool,
}

/// Where a key was tapped (`Touch`): [dx], [dy] from its centre in key widths/heights (±0.5 its edges), its
/// size in dp, and its neighbours.
#[derive(Clone, Debug, PartialEq)]
pub struct Touch {
    pub dx: f32,
    pub dy: f32,
    pub width_dp: f32,
    pub height_dp: f32,
    /// As [Near::stacked], of the key hit.
    pub stacked: bool,
    pub near: Vec<Near>,
}

impl Touch {
    pub fn near(&self, c: u16) -> Option<&Near> {
        self.near.iter().find(|n| n.char == c)
    }

    /// `Touch.parse`: `dx,dy,w,h`, then `|` and per neighbour its character and `,nx,ny,nw,nh`; None if not so.
    pub fn parse(text: &str) -> Option<Touch> {
        fn fours(text: &str) -> Option<[f32; 4]> {
            let v: Vec<f32> = text.split(',').map(|p| p.parse::<f32>().ok()).collect::<Option<_>>()?;
            v.try_into().ok()
        }
        let mut parts = text.split('|');
        let t = fours(parts.next()?)?;
        let mut near = Vec::new();
        for p in parts {
            let mut chars = p.chars();
            let c = chars.next()?;
            if chars.next()? != ',' {
                return None;
            }
            let n = fours(chars.as_str())?;
            let mut unit = [0u16; 2];
            if c.encode_utf16(&mut unit).len() != 1 {
                return None;
            }
            near.push(Near { char: unit[0], nx: n[0], ny: n[1], nw: n[2], nh: n[3], stacked: false });
        }
        Some(Touch { dx: t[0], dy: t[1], width_dp: t[2], height_dp: t[3], stacked: false, near })
    }
}

/// The log10 cost of reading a tap as a neighbour (`SlipCost`): how much likelier the tap is aimed at the
/// neighbour than at the key hit, under a round Gaussian of [sigma_dp]; never above 0, [legal] more where the
/// keys as typed read too, none below [floor]. [fixed]: for a key without a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlipCost {
    pub sigma_dp: f32,
    pub floor: f32,
    pub legal: f32,
    pub fixed: f32,
}

impl Default for SlipCost {
    fn default() -> Self {
        SlipCost { sigma_dp: 10.0, floor: -4.0, legal: -2.0, fixed: -2.0 }
    }
}

const HALF_LOG10_E: f32 = (0.5 * std::f64::consts::LOG10_E) as f32;

impl SlipCost {
    /// NaN where below [floor].
    pub fn of(&self, touch: &Touch, near: &Near, legal: bool) -> f32 {
        let sx = self.sigma_dp / touch.width_dp;
        let sy = self.sigma_dp / touch.height_dp;
        let ex = touch.dx - near.nx;
        let ey = touch.dy - near.ny;
        let raw =
            -HALF_LOG10_E * ((ex * ex - touch.dx * touch.dx) / (sx * sx) + (ey * ey - touch.dy * touch.dy) / (sy * sy));
        let cost = java_min0(raw) + if legal { self.legal } else { 0.0 };
        if cost >= self.floor { cost } else { f32::NAN }
    }

    /// A legal slip's cost from its [illegal] cost (NaN already below [floor]).
    pub fn legal(&self, illegal: f32) -> f32 {
        let c = illegal + self.legal;
        if c >= self.floor { c } else { f32::NAN }
    }
}

/// An edge's matches read with one key slipped (`Slips`): each one's cost (log10) and which key it reads as
/// which letter, or as [no key](Slips::TWICE).
#[derive(Clone, Debug, Default)]
pub struct Slips {
    cost: Vec<f32>,
    keys: Vec<i32>,
}

impl PartialEq for Slips {
    fn eq(&self, other: &Self) -> bool {
        self.keys == other.keys
            && self.cost.len() == other.cost.len()
            && self.cost.iter().zip(&other.cost).all(|(a, b)| same_bits(*a, *b))
    }
}

/// Java's `Float.equals`: NaN equals NaN, -0 is not +0.
pub(crate) fn same_bits(a: f32, b: f32) -> bool {
    let canon = |x: f32| if x.is_nan() { 0x7fc0_0000 } else { x.to_bits() };
    canon(a) == canon(b)
}

// what a second press costs (log10): at -3 it turns a sentence tapped at σ 0.15 wrong on the 14 keys, at -3.5 one with
// the sentence model, and now and then what shows between a pair's two keys (小鹤 hhd: 还, not 行 and a d)
const TWICE: f32 = -4.0;

/// The place in [input] of the second press where the three keys from [at], all tapped, may be two with one pressed
/// twice; only after whole pairs of keys ([key]), as a key alone before them would leave few keys read as typed.
pub(super) fn pressed_twice(
    input: &[u16],
    at: usize,
    touches: Option<&[Option<Touch>]>,
    key: impl Fn(u16) -> bool,
) -> Option<usize> {
    let &[a, b, c] = input.get(at..at + 3)? else { return None };
    if input[..at].iter().rev().take_while(|&&c| key(c)).count() % 2 != 0 {
        return None;
    }
    let tapped = |t: &[Option<Touch>]| t.get(at..at + 3).is_some_and(|t| t.iter().all(Option::is_some));
    if !touches.is_some_and(tapped) {
        return None;
    }
    [(a, b), (b, c)].iter().position(|(first, second)| first == second).map(|i| at + 1 + i)
}

impl Slips {
    /// [meant](Slips::meant) of a second press by mistake: no key.
    pub const TWICE: u16 = 0;

    /// [n] matches of an edge whose key at [at] is a second press.
    pub(super) fn twice(n: usize, at: usize) -> Slips {
        let mut slips = Slips::default();
        (0..n).for_each(|_| slips.add(TWICE, at, Slips::TWICE));
        slips
    }

    pub fn len(&self) -> usize {
        self.cost.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cost.is_empty()
    }

    pub fn cost(&self, i: usize) -> f32 {
        self.cost[i]
    }

    /// Places into the edge of the slipped key.
    pub fn at(&self, i: usize) -> usize {
        (self.keys[i] as u32 >> 16) as usize
    }

    pub fn meant(&self, i: usize) -> u16 {
        (self.keys[i] & 0xffff) as u16
    }

    pub fn add(&mut self, cost: f32, at: usize, meant: u16) {
        self.cost.push(cost);
        self.keys.push(((at as i32) << 16) | meant as i32);
    }
}

/// Kotlin's `TouchBoxes` for tests: rows of keys on a 400 dp phone, a QWERTY key 40 by 56.
#[cfg(test)]
pub(crate) mod boxes {
    use super::{Near, Touch};

    /// Each row's keys, its start and key width in QWERTY keys.
    pub(crate) type Rows = [(Vec<u16>, f32, f32)];

    pub(crate) fn qwerty() -> Vec<(Vec<u16>, f32, f32)> {
        [("qwertyuiop", 0.0, 1.0), ("asdfghjkl", 0.5, 1.0), ("zxcvbnm", 1.5, 1.0)]
            .map(|(keys, offset, width)| (keys.encode_utf16().collect(), offset, width))
            .into()
    }

    // key, left, top, right, bottom in dp
    type KeyBox = (u16, f32, f32, f32, f32);

    fn boxes(rows: &Rows) -> Vec<Vec<KeyBox>> {
        rows.iter()
            .enumerate()
            .map(|(r, (keys, offset, width))| {
                let top = r as f32 * 56.0;
                keys.iter()
                    .enumerate()
                    .map(|(i, &c)| {
                        let left = (offset + i as f32 * width) * 40.0;
                        (c, left, top, left + width * 40.0, top + 56.0)
                    })
                    // a space is a gap: a key with no place among its neighbours
                    .filter(|k| k.0 != b' ' as u16)
                    .collect()
            })
            .collect()
    }

    /// `TouchBoxes.tap`: [dx], [dy] from the centre of key [c], its neighbours as `KeyBoxes` finds them.
    pub(crate) fn tap(rows: &Rows, c: u16, dx: f32, dy: f32) -> Touch {
        let rows = boxes(rows);
        let r = rows.iter().position(|row| row.iter().any(|k| k.0 == c)).expect("a key");
        let &(_, l, t, rt, b) = rows[r].iter().find(|k| k.0 == c).expect("a key");
        let (cx, cy, w, h) = ((l + rt) / 2.0, (t + b) / 2.0, rt - l, b - t);
        let near = |k: &KeyBox| Near {
            char: k.0,
            nx: ((k.1 + k.3) / 2.0 - cx) / w,
            ny: ((k.2 + k.4) / 2.0 - cy) / h,
            nw: (k.3 - k.1) / w,
            nh: (k.4 - k.2) / h,
            stacked: false,
        };
        let mut out: Vec<Near> = Vec::new();
        out.extend(rows[r].iter().rev().find(|k| (k.1 + k.3) / 2.0 < cx).map(near));
        out.extend(rows[r].iter().find(|k| (k.1 + k.3) / 2.0 > cx).map(near));
        for other in [r.checked_sub(1), Some(r + 1)].into_iter().flatten().filter_map(|o| rows.get(o)) {
            out.extend(other.iter().filter(|k| k.3.min(rt) - k.1.max(l) > 0.01 * w).map(near));
        }
        Touch { dx, dy, width_dp: w, height_dp: h, stacked: false, near: out }
    }

    /// `touchesAt`: [n] places, [touch] at [at] alone.
    pub(crate) fn touches_at(n: usize, at: usize, touch: Touch) -> Vec<Option<Touch>> {
        let mut out = vec![None; n];
        out[at] = Some(touch);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_touch_on_qwerty() {
        assert_eq!(key_neighbours(b'g' as u16), b"tyfhv");
        assert_eq!(key_neighbours(b'q' as u16), b"wa");
        assert_eq!(key_neighbours(b'm' as u16), b"kn");
        assert!(key_neighbours(b'1' as u16).is_empty());
    }

    #[test]
    fn parses_touches() {
        let t = Touch::parse("0.4,-0.1,36.0,48.0|o,1.0,0.0,1.0,1.0").unwrap();
        assert_eq!(t.near(b'o' as u16).unwrap().nx, 1.0);
        assert!(Touch::parse("0.3,-0.1").is_none());
        let c = SlipCost::default().of(&t, t.near(b'o' as u16).unwrap(), false);
        assert!(c < 0.0 && c > -1.0, "{c}");
        let far = Touch::parse("0.4,-0.1,36.0,48.0|o,-1.0,0.0,1.0,1.0").unwrap();
        assert!(SlipCost::default().of(&far, far.near(b'o' as u16).unwrap(), false).is_nan());
    }
}

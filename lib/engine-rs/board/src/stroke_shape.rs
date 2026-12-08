// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Which of 横竖撇捺折 a stroke drawn on the keyboard is (ime-core's `StrokeShape`, 笔画筛选), by its shape alone
//! (触宝's CN101620480B). One that bends (strays past [BENT], or turns past [TURN] where it strays most, both arms ≥ [ARM]
//! and each [STRAIGHT] or bending) is 折; a curve turns all along, so a bowed 撇 with a tick is not. Else by direction:
//! within [FLAT] of level (or up-right to [RISE], 提) 横, within [STEEP] of down 竖, down-left 撇, down-right 捺; up: none.

use crate::recognizer::distance;

/// As a share of the line between its ends.
const BENT: f32 = 0.35;
const TURN: f64 = 60.0;
/// As a share of the longer: a hook at a stroke's end is no bend.
const ARM: f32 = 0.25;
/// As a share of the turn's longer arm, not the arm's own: a short arm takes half a round corner, as much as the long
/// one.
const STRAIGHT: f32 = 0.15;
// 竖折折钩's three corners
const DEPTH: u32 = 2;

const FLAT: f64 = 30.0;
/// 提.
const RISE: f64 = 75.0;
const STEEP: f64 = 20.0;
const DOWN: f64 = -90.0;

type Place = [f32; 2];

/// A straight line from one place of the path to another.
#[derive(Clone, Copy)]
struct Line {
    from: Place,
    to: Place,
    length: f32,
}

impl Line {
    fn new(from: Place, to: Place) -> Self {
        Self { from, to, length: distance(to[0] - from[0], to[1] - from[1]) }
    }

    fn strays(&self, [x, y]: Place) -> f32 {
        let ([x0, y0], [x1, y1]) = (self.from, self.to);
        ((x1 - x0) * (y0 - y) - (x0 - x) * (y1 - y0)).abs() / self.length
    }

    /// The place of `path` farthest from it, the first of equals, and how far.
    fn farthest(&self, path: &[Place]) -> Option<(usize, f32)> {
        let mut far: Option<(usize, f32)> = None;
        for (k, &p) in path.iter().enumerate() {
            let d = self.strays(p);
            if d > far.map_or(-1.0, |(_, d)| d) {
                far = Some((k, d));
            }
        }
        far
    }
}

/// `h s p n z` or None; places as x and y in turn, in key widths, y down.
pub fn classify(path: &[f32]) -> Option<char> {
    assert!(path.len() % 2 == 0, "x and y pairs: {}", path.len());
    let places: Vec<Place> = path.chunks_exact(2).map(|p| [p[0], p[1]]).collect();
    let [from, .., to] = places[..] else { return None };
    let line = Line::new(from, to);
    // back where it began: no direction to read
    if line.length <= 0.0 {
        return None;
    }
    if bent(&places, line, DEPTH) {
        return Some('z');
    }
    // degrees from level to the right, up positive
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let angle = (-f64::from(dy)).atan2(f64::from(dx)).to_degrees();
    if angle.abs() <= FLAT || angle.abs() >= 180.0 - FLAT || angle > 0.0 && angle <= RISE {
        Some('h')
    } else if angle > 0.0 {
        None
    } else if (angle - DOWN).abs() <= STEEP {
        Some('s')
    } else if angle < DOWN {
        Some('p')
    } else {
        Some('n')
    }
}

fn bent(path: &[Place], line: Line, depth: u32) -> bool {
    let Some((at, far)) = line.farthest(path).filter(|&(_, far)| far > 0.0) else { return false };
    if far > BENT * line.length {
        return true;
    }
    let corner = path[at];
    let (ax, ay) = (corner[0] - line.from[0], corner[1] - line.from[1]);
    let (bx, by) = (line.to[0] - corner[0], line.to[1] - corner[1]);
    let (a, b) = (distance(ax, ay), distance(bx, by));
    // each arm against the longer: a short arm carries half a round corner, which strays far for its own length
    let longer = a.max(b);
    if a <= 0.0 || b <= 0.0 || a.min(b) < ARM * longer {
        return false;
    }
    let cos = ((ax * bx + ay * by) / (a * b)).clamp(-1.0, 1.0);
    if f64::from(cos).acos().to_degrees() <= TURN {
        return false;
    }
    arm(&path[..=at], depth, longer) && arm(&path[at..], depth, longer)
}

// near straight as `longer` measures it, or turning at a corner of its own
fn arm(path: &[Place], depth: u32, longer: f32) -> bool {
    let [from, _, .., to] = *path else { return true };
    let line = Line::new(from, to);
    if line.length <= 0.0 || line.farthest(path).is_none_or(|(_, far)| far <= STRAIGHT * longer) {
        return true;
    }
    depth > 0 && bent(path, line, depth - 1)
}

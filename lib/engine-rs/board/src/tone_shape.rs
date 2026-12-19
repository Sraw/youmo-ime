// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Which tone a line drawn on the keys is (声调筛选), measured as [crate::stroke_shape] measures a stroke: in key
//! widths, y down. ˉ level either way (within [FLAT]), ˊ up to the right, ˋ down to the right (each to [STEEP] of
//! upright), ˇ down then up, each arm rising at least [RISE] of the longer. Straight down, up or to the left: none, so a
//! slip of a tap filters nothing; 轻声 has no key on the bar either.

use crate::recognizer::distance;

/// Degrees from level.
const FLAT: f64 = 22.5;
/// Degrees from level: steeper is straight up or down.
const STEEP: f64 = 80.0;
/// ˇ's arms, each its rise against the longer arm.
const RISE: f32 = 0.3;

/// 1–4 or None; places as x and y in turn, in key widths, y down.
pub fn classify(path: &[f32]) -> Option<i32> {
    assert!(path.len() % 2 == 0, "x and y pairs: {}", path.len());
    let places: Vec<[f32; 2]> = path.chunks_exact(2).map(|p| [p[0], p[1]]).collect();
    let [from, .., to] = places[..] else { return None };
    if dipped(&places) {
        return Some(3);
    }
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    if distance(dx, dy) <= 0.0 {
        return None;
    }
    // degrees from level to the right, up positive
    let angle = (-f64::from(dy)).atan2(f64::from(dx)).to_degrees();
    if angle.abs() <= FLAT || angle.abs() >= 180.0 - FLAT {
        Some(1)
    } else if angle > FLAT && angle <= STEEP {
        Some(2)
    } else if (-STEEP..-FLAT).contains(&angle) {
        Some(4)
    } else {
        None
    }
}

// ˇ: its lowest place well below both ends, each arm rising a share of the longer
fn dipped(places: &[[f32; 2]]) -> bool {
    let Some((at, low)) = places.iter().enumerate().max_by(|a, b| a.1[1].total_cmp(&b.1[1])) else { return false };
    let (from, to) = (places[0], places[places.len() - 1]);
    if at == 0 || at == places.len() - 1 {
        return false;
    }
    let arm = |p: [f32; 2]| distance(low[0] - p[0], low[1] - p[1]);
    let longer = arm(from).max(arm(to));
    longer > 0.0 && low[1] - from[1] >= RISE * longer && low[1] - to[1] >= RISE * longer
}

#[cfg(test)]
mod tests {
    use super::*;

    // a line through `corners` in `steps` pieces each, wobbling a little across, as a finger does
    fn drawn(corners: &[[f32; 2]], steps: usize, wobble: f32) -> Vec<f32> {
        let mut path = vec![corners[0][0], corners[0][1]];
        for pair in corners.windows(2) {
            let ([x0, y0], [x1, y1]) = (pair[0], pair[1]);
            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                let w = if i % 2 == 0 { wobble } else { -wobble };
                path.extend([x0 + (x1 - x0) * t + w * 0.3, y0 + (y1 - y0) * t + w]);
            }
        }
        path
    }

    #[test]
    fn each_tone_as_drawn_on_the_keys() {
        let cases: [(&[[f32; 2]], Option<i32>); 15] = [
            (&[[0.0, 0.0], [1.2, 0.1]], Some(1)),
            // ˉ either way
            (&[[1.2, 0.0], [0.0, -0.2]], Some(1)),
            (&[[0.0, 1.0], [0.8, 0.0]], Some(2)),
            (&[[0.0, 0.6], [1.0, 0.1]], Some(2)),
            (&[[0.0, 0.0], [0.9, 0.9]], Some(4)),
            (&[[0.0, 0.0], [1.0, 0.5]], Some(4)),
            (&[[0.0, 0.0], [0.4, 0.6], [0.9, 0.0]], Some(3)),
            // a ˇ with a long rise, as a √
            (&[[0.0, 0.0], [0.3, 0.5], [0.8, -0.4]], Some(3)),
            // a short dip before a long rise: ˊ drawn from below
            (&[[0.0, 0.2], [0.25, 0.5], [0.8, -0.5]], Some(2)),
            // straight down, straight up, down and up to the left: none
            (&[[0.0, 0.0], [0.05, 1.0]], None),
            (&[[0.0, 1.0], [0.05, 0.0]], None),
            (&[[1.0, 0.0], [0.0, 0.8]], None),
            (&[[1.0, 1.0], [0.0, 0.0]], None),
            // down then right, as 竖折: no ˇ, and down-right as a whole
            (&[[0.0, 0.0], [0.0, 0.8], [0.9, 0.8]], Some(4)),
            // ˋ with a hook up at its end: still ˋ
            (&[[0.0, 0.0], [0.8, 0.8], [0.9, 0.7]], Some(4)),
        ];
        for (corners, tone) in cases {
            assert_eq!(classify(&drawn(corners, 6, 0.02)), tone, "{corners:?}");
        }
    }

    #[test]
    fn a_point_or_a_line_back_to_its_start_is_none() {
        assert_eq!(classify(&[0.5, 0.5]), None);
        assert_eq!(classify(&[0.5, 0.5, 0.5, 0.5]), None);
        assert_eq!(classify(&drawn(&[[0.0, 0.0], [1.0, 0.0], [0.0, 0.0]], 4, 0.0)), None);
    }
}

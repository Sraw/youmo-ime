// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Which tone a line drawn on the keys is (声调筛选), measured as [crate::stroke_shape] measures a stroke: in key
//! widths, y down. By its slant, from either end: ˉ level (within [FLAT]), ˊ lower left to upper right, ˋ upper left to
//! lower right (each to [STEEP] of upright), ˇ down then up, each arm rising at least [RISE] of the longer. Straight down
//! or up: none, so a key's own swipe filters nothing; 轻声 has no key on the bar either.

use crate::recognizer::distance;

/// Degrees from level.
const FLAT: f64 = 22.5;
/// Degrees from level: steeper is straight up or down.
const STEEP: f64 = 80.0;
/// ˇ's arms, each its rise against the longer arm.
const RISE: f32 = 0.3;
/// ˊ and ˋ drawn leftwards dip no more than this: with a dip it is a ˇ from its right end, one arm too short, and filters
/// nothing rather than by a wrong tone.
const LEAST_DIP: f32 = 0.1;

/// 1–4 or None; places as x and y in turn, in key widths, y down.
pub fn classify(path: &[f32]) -> Option<i32> {
    assert!(path.len() % 2 == 0, "x and y pairs: {}", path.len());
    let places: Vec<[f32; 2]> = path.chunks_exact(2).map(|p| [p[0], p[1]]).collect();
    let [from, .., to] = places[..] else { return None };
    let dip = dip(&places);
    if dip >= RISE {
        return Some(3);
    }
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    if distance(dx, dy) <= 0.0 {
        return None;
    }
    // degrees from level to the right, up positive
    let angle = (-f64::from(dy)).atan2(f64::from(dx)).to_degrees();
    let leftwards = angle.abs() > 90.0;
    let slope = if leftwards { angle - 180.0 * angle.signum() } else { angle };
    if slope.abs() <= FLAT {
        Some(1)
    } else if slope.abs() > STEEP || leftwards && dip > LEAST_DIP {
        None
    } else {
        Some(if slope > 0.0 { 2 } else { 4 })
    }
}

// how far its lowest place is below the nearer of its ends, as a share of the longer arm: a ˇ's, 0 where it has none
fn dip(places: &[[f32; 2]]) -> f32 {
    let Some((at, low)) = places.iter().enumerate().max_by(|a, b| a.1[1].total_cmp(&b.1[1])) else { return 0.0 };
    let (from, to) = (places[0], places[places.len() - 1]);
    if at == 0 || at == places.len() - 1 {
        return 0.0;
    }
    let arm = |p: [f32; 2]| distance(low[0] - p[0], low[1] - p[1]);
    let longer = arm(from).max(arm(to));
    if longer > 0.0 { (low[1] - from[1]).min(low[1] - to[1]) / longer } else { 0.0 }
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
        let cases: [(&[[f32; 2]], Option<i32>); 21] = [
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
            // ˊ and ˋ from their other end
            (&[[1.0, 0.0], [0.0, 0.8]], Some(2)),
            (&[[0.8, 0.0], [0.0, 0.4]], Some(2)),
            (&[[1.0, 1.0], [0.0, 0.0]], Some(4)),
            (&[[0.9, 0.5], [0.0, 0.0]], Some(4)),
            // ˇ from its right end
            (&[[0.9, 0.0], [0.4, 0.6], [0.0, 0.0]], Some(3)),
            // one arm of it too short for ˇ: neither ˊ nor ˋ
            (&[[0.9, 0.0], [0.3, 0.6], [0.15, 0.45]], None),
            (&[[0.8, -0.5], [0.25, 0.5], [0.0, 0.25]], None),
            (&[[0.8, 0.3], [0.65, 0.45], [0.0, -0.4]], None),
            // straight down, straight up: none
            (&[[0.0, 0.0], [0.05, 1.0]], None),
            (&[[0.0, 1.0], [0.05, 0.0]], None),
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

    /// A hand's marks, the same each run: its slant, bow, length and tremble vary as a normal does (12 uniforms summed).
    struct Hand(u64);

    impl Hand {
        fn uniform(&mut self) -> f64 {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as f64 / (1u64 << 31) as f64
        }

        fn normal(&mut self, mean: f64, spread: f64) -> f64 {
            mean + spread * ((0..12).map(|_| self.uniform()).sum::<f64>() - 6.0)
        }

        fn arm(&mut self, path: &mut Vec<f32>, degrees: f64, length: f64) {
            let (x0, y0) = (f64::from(path[path.len() - 2]), f64::from(path[path.len() - 1]));
            let (dx, dy) = (length * degrees.to_radians().cos(), -length * degrees.to_radians().sin());
            let bow = self.normal(0.0, 0.05);
            for i in 1..=8 {
                let t = f64::from(i) / 8.0;
                let off = bow * 4.0 * t * (1.0 - t);
                let (x, y) = (x0 + dx * t - dy * off, y0 + dy * t + dx * off);
                path.extend([self.normal(x, 0.012) as f32, self.normal(y, 0.012) as f32]);
            }
        }

        /// As written or, `back`, from its other end.
        fn mark(&mut self, tone: i32, back: bool) -> Vec<f32> {
            let mut path = vec![0.0, 0.0];
            let turned = if back { 180.0 } else { 0.0 };
            let length = self.normal(1.2, 0.25).max(0.4);
            match tone {
                1 => {
                    let a = self.normal(0.0, 8.0);
                    self.arm(&mut path, turned + a, length)
                }
                2 => {
                    let a = self.normal(45.0, 12.0);
                    self.arm(&mut path, turned + a, length)
                }
                4 => {
                    let a = self.normal(-45.0, 12.0);
                    self.arm(&mut path, turned + a, length)
                }
                _ => {
                    let (a, b) = (self.normal(-55.0, 12.0), self.normal(55.0, 12.0));
                    let share = self.normal(0.45, 0.12).clamp(0.05, 0.95);
                    let (first, second) = if back { (180.0 - a, 180.0 - b) } else { (a, b) };
                    self.arm(&mut path, first, length * share);
                    self.arm(&mut path, second, length * (1.0 - share));
                }
            }
            path
        }
    }

    // in shares of a hundred, a little over what they are: ˇ's mostly by an arm drawn short
    #[test]
    fn no_mark_is_taken_for_another_more_from_its_other_end() {
        const DRAWN: i32 = 20_000;
        // [tone, most taken for another as written, from its other end]
        for (tone, written, back) in [(1, 0.6, 0.6), (2, 3.5, 3.5), (3, 10.5, 2.0), (4, 3.5, 3.5)] {
            for (from_other_end, most) in [(false, written), (true, back)] {
                let mut hand = Hand(7);
                let mut read = [0; 5];
                for _ in 0..DRAWN {
                    read[classify(&hand.mark(tone, from_other_end)).unwrap_or(0) as usize] += 1;
                }
                let others = DRAWN - read[0] - read[tone as usize];
                let share = 100.0 * f64::from(others) / f64::from(DRAWN);
                assert!(share <= most, "{tone}, from its other end {from_other_end}: {share}%, none and 1-4 {read:?}");
                assert!(read[tone as usize] * 100 >= DRAWN * 89, "{tone}, {from_other_end}: {read:?}");
                // the two slants never for each other
                assert!(![2, 4].contains(&tone) || read[6 - tone as usize] == 0, "{tone}: {read:?}");
            }
        }
    }
}

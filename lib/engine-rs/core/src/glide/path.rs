// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::layout::{GlideLayout, LETTERS};

/// `GlidePath.Weights`, against model log10: [ends] and [edges] count more because a finger starts and lifts on
/// a word's ends far more surely than it turns on its middle keys; [corner] costs a turn at no key of the word.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weights {
    pub near: f32,
    pub ends: f32,
    pub shape: f32,
    pub proximity: f32,
    pub edges: f32,
    pub corner: f32,
    pub turn: f32,
}

impl Default for Weights {
    fn default() -> Self {
        Weights { near: 1.0, ends: 1.2, shape: 4.0, proximity: 5.0, edges: 2.0, corner: 2.0, turn: 0.8 }
    }
}

/// `GlidePath.SAMPLES`.
pub const SAMPLES: usize = 32;
/// `GlidePath.MAX_STEPS`: bounds a scribble's search, not a word's.
pub const MAX_STEPS: u32 = 1_000_000;
// points looked at over a whole search, 32 a step on average: a scribble's thousands of points would otherwise make
// each of its million steps scan as many
const MAX_PROBES: u32 = 32 * MAX_STEPS;
// close enough that no key passed is missed, far enough that many touch points don't slow the search
const STEP: f32 = 0.25;
// a segment's points at most: 1024 keys long, past any keyboard; an infinite or huge one (no app path makes one)
// would otherwise ask billions, a failed allocation that aborts
const MAX_PARTS: i32 = 4096;
const CORNER_REACH: i32 = 3;
const ARM: usize = 2;

/// A glide as a decoder walks its words' keys (`GlidePath`): [step](Self::step), then [cost](Self::cost). A key
/// continues only where the path passes near it, in order, the first and last near its ends; a doubled letter is
/// passed once. The cost is SHARK²'s location channel plus how near the keys come.
pub struct GlidePath<'l> {
    layout: &'l GlideLayout,
    weights: Weights,
    resampled: Vec<f32>,
    pub points: usize,
    // each point's distance from each letter's nearest key, computed once for thousands of prefixes
    distances: Vec<f32>,
    sampled: Vec<f32>,
    corners: Corners,
    at: Vec<usize>,
    cost: Vec<f32>,
    distinct: Vec<i32>,
    keys: Vec<u16>,
    line: Vec<f32>,
    ideal: Vec<f32>,
    /// Steps taken, capped at [MAX_STEPS].
    pub steps: u32,
    probes: u32,
}

impl<'l> GlidePath<'l> {
    pub fn new(path: &[f32], layout: &'l GlideLayout, weights: Weights, max_keys: usize) -> Self {
        let resampled = dense(&thin(path));
        let points = if path.len() < 4 { 0 } else { resampled.len() / 2 };
        let mut distances = vec![0.0; points * LETTERS];
        for (k, d) in distances.iter_mut().enumerate() {
            let p = k / LETTERS;
            *d = layout.distance(b'a' as u16 + (k % LETTERS) as u16, resampled[2 * p], resampled[2 * p + 1]);
        }
        let mut sampled = vec![0.0; SAMPLES * 2];
        resample(&resampled, resampled.len() / 2, SAMPLES, &mut sampled);
        let corners = Corners::new(&resampled, points, weights.turn);
        GlidePath {
            layout,
            weights,
            resampled,
            points,
            distances,
            sampled,
            corners,
            at: vec![0; max_keys + 1],
            cost: vec![0.0; max_keys + 1],
            distinct: vec![0; max_keys + 1],
            keys: vec![0; max_keys + 1],
            line: vec![0.0; (max_keys + 1) * 2],
            ideal: vec![0.0; SAMPLES * 2],
            steps: 0,
            probes: 0,
        }
    }

    #[inline]
    fn distance(&self, i: usize, c: u16) -> f32 {
        self.distances[i * LETTERS + (c - b'a' as u16) as usize]
    }

    pub fn step(&mut self, depth: usize, c: u16) -> bool {
        // lowercase only: the layout finds 'A' too, but a dictionary's capitals are no keys
        if !(b'a' as u16..=b'z' as u16).contains(&c) || !self.layout.contains(c) {
            return false;
        }
        if self.points == 0 {
            return false;
        }
        self.steps += 1;
        if self.steps > MAX_STEPS {
            return false;
        }
        self.keys[depth] = c;
        if depth == 0 {
            let d = self.distance(0, c);
            if d > self.weights.ends {
                return false;
            }
            self.at[0] = 0;
            self.cost[0] = d;
            self.distinct[0] = 1;
            return true;
        }
        let from = self.at[depth - 1];
        // a doubled letter, or another on the same key (the nine keys): where the path was
        if c == self.keys[depth - 1] || self.layout.same_key(c, self.keys[depth - 1]) {
            self.at[depth] = from;
            self.cost[depth] = self.cost[depth - 1];
            self.distinct[depth] = self.distinct[depth - 1];
            return true;
        }
        let points = self.points;
        let mut j = from + 1;
        while j < points && self.distance(j, c) > self.weights.near {
            j += 1;
        }
        // a scribble's thousands of points would otherwise make each of its million steps look at as many
        self.probes += (j - from) as u32;
        if self.probes > MAX_PROBES {
            return false;
        }
        if j >= points {
            // not passed near: the last letter may still be where the path ends, as a finger lifts short of a key
            // more often than it turns short of one
            if from == points - 1 || self.distance(points - 1, c) > self.weights.ends {
                return false;
            }
            j = points - 1;
        }
        let nearest = j;
        while j + 1 < points && self.distance(j + 1, c) <= self.distance(j, c) {
            j += 1;
        }
        self.probes += (j - nearest) as u32;
        self.at[depth] = j;
        self.cost[depth] = self.cost[depth - 1] + self.distance(j, c);
        self.distinct[depth] = self.distinct[depth - 1] + 1;
        true
    }

    pub fn cost(&mut self, length: usize) -> Option<f32> {
        let end = self.distance(self.points - 1, self.keys[length - 1]);
        if end > self.weights.ends {
            return None;
        }
        // every key after the first on the path's first point: a tap, not a glide
        if length > 1 && self.at[length - 1] == 0 {
            return None;
        }
        let near = (self.cost[length - 1] + end) / (self.distinct[length - 1] + 1) as f32;
        let shape = self.shape_distance(length);
        let w = self.weights;
        Some(
            w.shape * shape * shape
                + w.proximity * near
                + w.edges * (self.cost[0] + end)
                + w.corner * self.unexplained(length),
        )
    }

    fn unexplained(&self, length: usize) -> f32 {
        let mut sum = 0.0;
        let mut i = 0;
        for (&k, &turn) in self.corners.at.iter().zip(&self.corners.turn) {
            while i < length && (self.at[i] as i32) < k - CORNER_REACH {
                i += 1;
            }
            if i >= length || self.at[i] as i32 > k + CORNER_REACH {
                sum += turn;
            }
        }
        sum
    }

    fn shape_distance(&mut self, length: usize) -> f32 {
        let mut k = 0;
        for i in 0..length {
            if i > 0 && self.keys[i] == self.keys[i - 1] {
                continue;
            }
            let p = self.at[i];
            self.layout.nearest(self.keys[i], self.resampled[2 * p], self.resampled[2 * p + 1], &mut self.line, k);
            k += 2;
        }
        resample(&self.line, k / 2, SAMPLES, &mut self.ideal);
        let mut sum = 0.0f32;
        for i in 0..SAMPLES {
            let dx = self.ideal[2 * i] - self.sampled[2 * i];
            let dy = self.ideal[2 * i + 1] - self.sampled[2 * i + 1];
            sum += (dx * dx + dy * dy).sqrt();
        }
        sum / SAMPLES as f32
    }
}

/// `GlidePath.Corners`: where a path's first [n] points turn past [cutoff] (a cosine): the sharpest of each run,
/// and by how much (1 - cosine).
struct Corners {
    at: Vec<i32>,
    turn: Vec<f32>,
}

impl Corners {
    fn new(p: &[f32], n: usize, cutoff: f32) -> Self {
        let (mut at, mut turn) = (Vec::new(), Vec::new());
        let mut best: i32 = -1;
        let mut best_cos = 1.0f32;
        for k in ARM..n.saturating_sub(ARM) {
            let cos = cosine(p, k);
            if cos < cutoff {
                if cos < best_cos {
                    best = k as i32;
                    best_cos = cos;
                }
            } else if best >= 0 {
                at.push(best);
                turn.push(1.0 - best_cos);
                best = -1;
                best_cos = 1.0;
            }
        }
        if best >= 0 {
            at.push(best);
            turn.push(1.0 - best_cos);
        }
        Corners { at, turn }
    }
}

fn cosine(p: &[f32], k: usize) -> f32 {
    let ax = p[2 * k] - p[2 * (k - ARM)];
    let ay = p[2 * k + 1] - p[2 * (k - ARM) + 1];
    let bx = p[2 * (k + ARM)] - p[2 * k];
    let by = p[2 * (k + ARM) + 1] - p[2 * k + 1];
    let norm = ((ax * ax + ay * ay) * (bx * bx + by * by)).sqrt();
    if norm == 0.0 { 1.0 } else { (ax * bx + ay * by) / norm }
}

/// `GlidePath.thin`: points closer than half a step to the last kept dropped, the last point kept.
pub fn thin(path: &[f32]) -> Vec<f32> {
    let points = path.len() / 2;
    if points <= 2 {
        return path.to_vec();
    }
    let mut out: Vec<f32> = Vec::with_capacity(path.len());
    for i in 0..points {
        let last = i == points - 1;
        if !out.is_empty() && !last {
            let dx = path[2 * i] - out[out.len() - 2];
            let dy = path[2 * i + 1] - out[out.len() - 1];
            if dx * dx + dy * dy < STEP * STEP / 4.0 {
                continue;
            }
        }
        out.push(path[2 * i]);
        out.push(path[2 * i + 1]);
    }
    out
}

/// `GlidePath.dense`: points put between any two a step or more apart.
pub fn dense(path: &[f32]) -> Vec<f32> {
    let mut out: Vec<f32> = Vec::with_capacity(path.len() * 2);
    for i in 0..path.len() / 2 {
        if i > 0 {
            let px = path[2 * i - 2];
            let py = path[2 * i - 1];
            let dx = path[2 * i] - px;
            let dy = path[2 * i + 1] - py;
            let parts = (((dx * dx + dy * dy).sqrt() / STEP) as i32).min(MAX_PARTS);
            for k in 1..=parts {
                let t = k as f32 / (parts as f32 + 1.0);
                out.push(px + dx * t);
                out.push(py + dy * t);
            }
        }
        out.push(path[2 * i]);
        out.push(path[2 * i + 1]);
    }
    out
}

/// `GlidePath.resample`: [line]'s first [points] as [count] points evenly along it, into [out].
pub fn resample(line: &[f32], points: usize, count: usize, out: &mut [f32]) {
    if points == 0 {
        return;
    }
    let mut total = 0.0f32;
    for i in 1..points {
        total += segment(line, i);
    }
    let mut seg = 1;
    let mut before = 0.0f32;
    for k in 0..count {
        let target = if count == 1 { 0.0 } else { total * k as f32 / (count - 1) as f32 };
        if points == 1 || total == 0.0 {
            out[2 * k] = line[0];
            out[2 * k + 1] = line[1];
            continue;
        }
        while seg < points - 1 && before + segment(line, seg) < target {
            before += segment(line, seg);
            seg += 1;
        }
        let span = segment(line, seg);
        let t = if span == 0.0 { 0.0 } else { ((target - before) / span).clamp(0.0, 1.0) };
        out[2 * k] = line[2 * seg - 2] + (line[2 * seg] - line[2 * seg - 2]) * t;
        out[2 * k + 1] = line[2 * seg - 1] + (line[2 * seg + 1] - line[2 * seg - 1]) * t;
    }
}

fn segment(line: &[f32], i: usize) -> f32 {
    let dx = line[2 * i] - line[2 * i - 2];
    let dy = line[2 * i + 1] - line[2 * i - 1];
    (dx * dx + dy * dy).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_puts_a_point_a_step_and_caps_a_segment_past_any_keyboard() {
        assert_eq!(dense(&[0.0, 0.0, 1.0, 0.0]).len(), 2 * (2 + 4));
        for far in [f32::INFINITY, 1e30, f32::NAN] {
            assert!(dense(&[0.0, 0.0, far, 0.0]).len() <= 2 * (2 + MAX_PARTS as usize), "{far}");
        }
    }

    // each step here looks at the scribble's points up to p: the search stops on those, long before its steps run out
    #[test]
    fn a_scribble_looks_at_at_most_its_budget_of_points() {
        let layout = GlideLayout::qwerty();
        let path: Vec<f32> = "qwqwqwqwqwqwqwqwp"
            .bytes()
            .flat_map(|c| {
                let (x, y) = layout.centre(u16::from(c));
                [x, y]
            })
            .collect();
        let mut g = GlidePath::new(&path, &layout, Weights::default(), 30);
        assert!(g.step(0, u16::from(b'q')));
        let mut taken = 0;
        while g.step(1, u16::from(b'p')) {
            taken += 1;
        }
        assert!((1..MAX_STEPS / 2).contains(&taken), "{taken}");
        assert!(g.probes > MAX_PROBES, "stopped by the budget of points, not by the path: {}", g.probes);
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `InkRecognizer`: a written character from its two models' scores. The models run on the platform ([`InkNets`]).

use super::features::{CHAR_PATH_DIM, DIRS, InkError, SIZE, char_image, char_path};
use super::{InkReading, Text};
use crate::learn::imported::java_double_cmp;

const IMAGE: f64 = 0.7;
const PRIOR: f64 = 0.2;

pub const CHARACTERS: usize = 20;

/// The platform's two models, each run on `x` of `shape` for a score per class, `classes` of them.
pub trait InkNets {
    fn image(&mut self, x: &[f32], shape: [i64; 4], classes: usize) -> Result<Vec<f32>, String>;
    fn path(&mut self, x: &[f32], shape: [i64; 3], classes: usize) -> Result<Vec<f32>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecognizerError {
    /// The characters and their frequencies are not one pack's.
    Frequencies,
    Ink(InkError),
    /// Not a score for each character.
    Scores,
    /// What the platform said.
    Net(String),
}

impl std::fmt::Display for RecognizerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RecognizerError::Frequencies => f.write_str("a frequency for each character"),
            RecognizerError::Ink(e) => e.fmt(f),
            RecognizerError::Scores => f.write_str("a score for each character"),
            RecognizerError::Net(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for RecognizerError {}

/// The recognizers run as the training code (`diag.py`) does: image and path log-softmaxes weighed [IMAGE] to
/// 1 − [IMAGE], plus log frequency times [PRIOR].
pub struct InkRecognizer<N> {
    nets: N,
    classes: Vec<char>,
    prior: Vec<f32>,
}

impl<N: InkNets> InkRecognizer<N> {
    /// `chars` (chars.txt): a class each code point, a line break ending it none. `prior`: each one's log frequency.
    pub fn new(nets: N, chars: &str, prior: Vec<f32>) -> Result<Self, RecognizerError> {
        let classes: Vec<char> = chars.trim_end_matches(['\r', '\n']).chars().collect();
        if prior.len() != classes.len() {
            return Err(RecognizerError::Frequencies);
        }
        Ok(InkRecognizer { nets, classes, prior })
    }

    /// The `count` likeliest, best first; [CHARACTERS] for the keyboard. Strokes are x, y pairs.
    pub fn character<S: AsRef<[f32]>>(&mut self, strokes: &[S], count: usize) -> Result<InkReading, RecognizerError> {
        let strokes: Vec<Vec<f32>> = strokes.iter().map(|s| s.as_ref().to_vec()).collect();
        let n = self.classes.len();
        let x = char_image(&strokes).map_err(RecognizerError::Ink)?;
        let shape = [1, 1 + DIRS as i64, SIZE as i64, SIZE as i64];
        let mut a = self.nets.image(&x, shape, n).map_err(RecognizerError::Net)?;
        let x = char_path(&strokes).map_err(RecognizerError::Ink)?;
        let shape = [1, (x.len() / CHAR_PATH_DIM) as i64, CHAR_PATH_DIM as i64];
        let mut b = self.nets.path(&x, shape, n).map_err(RecognizerError::Net)?;
        if a.len() != n || b.len() != n {
            return Err(RecognizerError::Scores);
        }
        log_softmax(&mut a);
        log_softmax(&mut b);
        let s: Vec<f64> =
            (0..n).map(|i| IMAGE * a[i] as f64 + (1.0 - IMAGE) * b[i] as f64 + PRIOR * self.prior[i] as f64).collect();
        let best = top(&s, count);
        let text = |&i: &usize| -> Text { self.classes[i].encode_utf16(&mut [0; 2]).to_vec() };
        Ok(InkReading::new(best.iter().map(text).collect(), best.iter().map(|&i| s[i]).collect()))
    }
}

/// Indices of the `count` largest, ties in index order, in one pass rather than sorting thousands per stroke.
fn top(s: &[f64], count: usize) -> Vec<usize> {
    let count = count.min(s.len());
    let mut best: Vec<usize> = Vec::with_capacity(count + 1);
    for i in 0..s.len() {
        // Double.compareTo's order: NaN above all
        let at = best.partition_point(|&b| java_double_cmp(s[b], s[i]).is_ge());
        if at < count {
            best.insert(at, i);
            best.truncate(count);
        }
    }
    best
}

// a last bit another platform's exp or ln rounds otherwise is gone in the float
fn log_softmax(v: &mut [f32]) {
    let max = v.iter().fold(f32::NEG_INFINITY, |max, &x| if x > max { x } else { max });
    let sum: f64 = v.iter().map(|&x| ((x - max) as f64).exp()).sum();
    let log = max as f64 + sum.ln();
    for x in v {
        *x = (*x as f64 - log) as f32;
    }
}

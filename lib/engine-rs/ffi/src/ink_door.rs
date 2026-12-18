// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The handwriting recognizer for Android (engine-binding's `InkRecognizer`): the features and the reading are the
//! core's (`handwriting/recognizer.rs`), the two models the app's to run (onnxruntime) through [InkNetsDoor].

use crate::convert::RsInkReading;
use crate::text::Utf16;
use crate::voice_door::Samples;
use std::fmt;
use std::sync::{Arc, Mutex};
use youmo_engine::handwriting::recognizer::{InkNets, InkRecognizer, RecognizerError};

/// The app's models, each run on `x` of `shape` for a score per class; none where it failed (the app keeps why).
#[uniffi::export(with_foreign)]
pub trait InkNetsDoor: Send + Sync {
    fn image(&self, x: Samples, shape: Vec<i64>) -> Option<Samples>;
    fn path(&self, x: Samples, shape: Vec<i64>) -> Option<Samples>;
}

struct Nets(Arc<dyn InkNetsDoor>);

impl InkNets for Nets {
    fn image(&mut self, x: &[f32], shape: [i64; 4], _classes: usize) -> Result<Vec<f32>, String> {
        self.0.image(Samples(x.to_vec()), shape.to_vec()).map(|s| s.0).ok_or_else(|| "image".into())
    }

    fn path(&mut self, x: &[f32], shape: [i64; 3], _classes: usize) -> Result<Vec<f32>, String> {
        self.0.path(Samples(x.to_vec()), shape.to_vec()).map(|s| s.0).ok_or_else(|| "path".into())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Error)]
pub enum RsInkError {
    /// Not the recognizer's input: no ink, a stroke not pairs, a frequency or a score short.
    Refused { reason: String },
    /// A model failed: what it threw is the app's.
    Net,
}

impl fmt::Display for RsInkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RsInkError::Refused { reason } => f.write_str(reason),
            RsInkError::Net => f.write_str("a model failed"),
        }
    }
}

impl std::error::Error for RsInkError {}

fn refused(e: RecognizerError) -> RsInkError {
    match e {
        RecognizerError::Net(_) => RsInkError::Net,
        e => RsInkError::Refused { reason: e.to_string() },
    }
}

#[derive(uniffi::Object)]
pub struct RsInkRecognizer(Mutex<InkRecognizer<Nets>>);

#[uniffi::export]
impl RsInkRecognizer {
    /// [chars] (chars.txt): a class each code point, a line break ending it none; [prior]: each one's log frequency.
    #[uniffi::constructor]
    pub fn new(nets: Arc<dyn InkNetsDoor>, chars: String, prior: Samples) -> Result<Arc<Self>, RsInkError> {
        let r = InkRecognizer::new(Nets(nets), &chars, prior.0).map_err(refused)?;
        Ok(Arc::new(RsInkRecognizer(Mutex::new(r))))
    }

    /// The [count] likeliest of [strokes] (x, y pairs), best first.
    pub fn character(&self, strokes: Vec<Samples>, count: u32) -> Result<RsInkReading, RsInkError> {
        let strokes: Vec<Vec<f32>> = strokes.into_iter().map(|s| s.0).collect();
        // a net's failure mid-read leaves nothing half done: read on, not every character refused till the pack changes
        let mut r = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let read = r.character(&strokes, count as usize).map_err(refused)?;
        Ok(RsInkReading { texts: read.texts.into_iter().map(Utf16).collect(), scores: read.scores })
    }
}

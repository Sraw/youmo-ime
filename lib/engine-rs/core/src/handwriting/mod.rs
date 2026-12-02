// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Handwriting (`engine/handwriting`): the decoder that reads characters written one at a time as a sentence, and
//! the recognizers' inputs. The recognizers themselves run on the platform (onnxruntime); their readings come in
//! as [`InkReading`]s.

mod decoder;
pub mod dump;
pub mod fdlibm;
pub mod features;
pub mod ink_over;
pub mod session;
pub mod session_dump;

pub use decoder::{ALTERNATIVES, BEAM, BEST, Decoding, HandwritingDecoder, Held, INK_WEIGHT, Memory, Sentence};
pub use ink_over::InkOver;
pub use session::{HandwritingParts, HandwritingSession};

use crate::data::{PinyinDictionary, Vocabulary};
use crate::text::Text;
use std::collections::HashMap;

/// `InkReading`: a written position's characters, best first; [scores] are log-probabilities.
#[derive(Debug, Clone, PartialEq)]
pub struct InkReading {
    pub texts: Vec<Text>,
    pub scores: Vec<f64>,
}

impl InkReading {
    /// `InkReading.NONE`.
    pub const NONE: InkReading = InkReading { texts: Vec::new(), scores: Vec::new() };

    pub fn new(texts: Vec<Text>, scores: Vec<f64>) -> Self {
        assert_eq!(texts.len(), scores.len(), "a score for each reading");
        InkReading { texts, scores }
    }
}

/// `UserModel.Entry`: a word and the syllables it is read with.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Entry {
    pub text: Text,
    pub syllables: Vec<i32>,
}

/// Each character's syllables by code point, as `Predictor.charReadingsOf` makes them.
pub type CharReadings = HashMap<i32, Vec<i32>>;

/// `Predictor.charReadingsOf`: the readings of each one-character word, in the dictionary's order.
pub fn char_readings_of(dictionary: &PinyinDictionary, vocabulary: &Vocabulary) -> CharReadings {
    let mut readings = CharReadings::new();
    let root = PinyinDictionary::ROOT;
    let first = dictionary.first_child(root);
    for node in first..first + dictionary.child_count(root) {
        for k in 0..dictionary.word_count(node) {
            let text = vocabulary.utf16(dictionary.word(node, k) as usize);
            let Some(cp) = first_code_point(&text) else { continue };
            if char_count(cp) != text.len() {
                continue;
            }
            readings.entry(cp).or_default().push(dictionary.syllable(node));
        }
    }
    readings
}

/// `String.codePointAt(0)`; None for empty text.
pub(crate) fn first_code_point(text: &[u16]) -> Option<i32> {
    crate::text::code_points(text).next().map(|c| c as i32)
}

fn char_count(cp: i32) -> usize {
    if cp >= 0x10000 { 2 } else { 1 }
}

/// `lastCharacter`: the text's last code point.
pub fn last_character(text: &[u16]) -> &[u16] {
    let n = text.len();
    let pair = n >= 2 && (0xDC00..0xE000).contains(&text[n - 1]) && (0xD800..0xDC00).contains(&text[n - 2]);
    &text[n - if pair { 2 } else { 1.min(n) }..]
}

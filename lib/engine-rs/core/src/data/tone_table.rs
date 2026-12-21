// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{BitPacked, Result, ensure};
use crate::pinyin::syllables;
use crate::reading::{MAINLAND, ReadingTable, ToneMark};

/// Tones per character and syllable (key code point * [KEY_SPAN](Self::KEY_SPAN) + syllable, sorted), and per word
/// where they differ from the characters' usual ones (爱好 ài hào): `ToneTable.kt`.
pub struct ToneTable<'a> {
    char_keys: BitPacked<'a>,
    char_tones: &'a [u8],
    words: BitPacked<'a>,
    word_start: BitPacked<'a>,
    syllables: BitPacked<'a>,
    tones: &'a [u8],
}

impl ToneTable<'_> {
    /// Above every syllable id; code points up to CJK Extension H times this still fit an i32.
    pub const KEY_SPAN: i32 = 512;
    pub const MAX_CODE_POINT: i32 = 0x40000;
    /// A character's byte: usual tone in the low three bits, then one bit per tone 1-5.
    pub const USUAL_MASK: i32 = 7;
    pub const MASK_SHIFT: i32 = 3;
}

impl<'a> ToneTable<'a> {
    pub fn new(
        char_keys: BitPacked<'a>,
        char_tones: &'a [u8],
        words: BitPacked<'a>,
        word_start: BitPacked<'a>,
        syllable_ids: BitPacked<'a>,
        tones: &'a [u8],
    ) -> Result<Self> {
        ensure!(char_tones.len() == char_keys.size, "tones disagree with their characters");
        ensure!(word_start.size == words.size + 1, "tone exceptions disagree on their sizes");
        word_start.check_runs("tone exceptions", 0, syllable_ids.size as i32)?;
        ensure!(tones.len() == syllable_ids.size, "exception tones disagree with their syllables");
        syllable_ids.check_below("exception syllables", syllables().count() as i32)?;
        for (i, &t) in tones.iter().enumerate() {
            ensure!((t as i8) >= 0 && t as i32 <= ToneMark::NEUTRAL, "exception tone at {i}");
        }
        Ok(ToneTable { char_keys, char_tones, words, word_start, syllables: syllable_ids, tones })
    }

    fn packed(&self, code_point: i32, syllable: i32) -> i32 {
        if !(0..Self::MAX_CODE_POINT).contains(&code_point) || !(0..Self::KEY_SPAN).contains(&syllable) {
            return 0;
        }
        let key = code_point * Self::KEY_SPAN + syllable;
        let at = self.char_keys.lower_bound(0, self.char_keys.size, key);
        if at < self.char_keys.size && self.char_keys.get(at) == key { self.char_tones[at] as i32 } else { 0 }
    }

    pub fn usual(&self, code_point: i32, syllable: i32) -> i32 {
        self.packed(code_point, syllable) & Self::USUAL_MASK
    }

    fn exception(&self, word: i32, reading: &[i32]) -> Option<Vec<i32>> {
        let mut at = self.words.lower_bound(0, self.words.size, word);
        while at < self.words.size && self.words.get(at) == word {
            let (from, to) = (self.word_start.get(at) as usize, self.word_start.get(at + 1) as usize);
            if to - from == reading.len() && reading.iter().enumerate().all(|(k, &s)| self.syllables.get(from + k) == s)
            {
                return Some((0..reading.len()).map(|k| self.tones[from + k] as i8 as i32).collect());
            }
            at += 1;
        }
        None
    }

    pub fn characters(&self) -> usize {
        self.char_keys.size
    }

    pub fn exceptions(&self) -> usize {
        self.words.size
    }
}

impl ReadingTable for ToneTable<'_> {
    fn name(&self) -> &str {
        MAINLAND
    }

    fn tones(&self, text: &str, syllables: &[i32], word: i32) -> Option<Vec<i32>> {
        if text.chars().count() != syllables.len() {
            return None;
        }
        if word >= 0
            && let Some(t) = self.exception(word, syllables)
        {
            return Some(t);
        }
        Some(text.chars().zip(syllables).map(|(c, &s)| self.usual(c as i32, s)).collect())
    }

    fn allows(&self, code_point: i32, syllable: i32, tone: i32) -> bool {
        let p = self.packed(code_point, syllable);
        p == 0 || (1..=ToneMark::NEUTRAL).contains(&tone) && p & (1 << (tone - 1 + Self::MASK_SHIFT)) != 0
    }
}

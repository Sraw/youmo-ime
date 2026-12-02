// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Reading, ToneMark};
use crate::data::{BitPacked, DataError, Vocabulary};
use crate::pinyin::syllables;

type Result<T> = std::result::Result<T, DataError>;

fn ensure(ok: bool, what: impl FnOnce() -> String) -> Result<()> {
    if ok { Ok(()) } else { Err(DataError(what())) }
}

/// A character's readings as its card and handwriting candidates list them (order and selection from the
/// compile), with the commonest words per reading (行 xíng 行走 进行, háng 银行): `CharReadings.kt`. Unlike
/// [`ReadingTable`](super::ReadingTable) (which tone a reading has), this says which readings exist.
pub struct CharReadings<'a> {
    chars: BitPacked<'a>,
    start: BitPacked<'a>,
    syllables: BitPacked<'a>,
    tones: &'a [u8],
    example_start: BitPacked<'a>,
    examples: BitPacked<'a>,
}

impl<'a> CharReadings<'a> {
    /// In a reading's tone byte: only the card lists it.
    pub const CARD_ONLY: i32 = 0x10;

    pub fn new(
        chars: BitPacked<'a>,
        start: BitPacked<'a>,
        syllable_ids: BitPacked<'a>,
        tones: &'a [u8],
        example_start: BitPacked<'a>,
        examples: BitPacked<'a>,
        vocabulary_size: usize,
    ) -> Result<Self> {
        ensure(start.size == chars.size + 1, || "character readings disagree with their characters".into())?;
        start.check_runs("character readings", 0, syllable_ids.size as i32)?;
        ensure(tones.len() == syllable_ids.size, || "reading tones disagree with their syllables".into())?;
        syllable_ids.check_below("reading syllables", syllables().count() as i32)?;
        for (i, &t) in tones.iter().enumerate() {
            let t = t as i8 as i32 & !Self::CARD_ONLY;
            ensure((1..=ToneMark::NEUTRAL).contains(&t), || format!("reading tone at {i}"))?;
        }
        ensure(example_start.size == syllable_ids.size + 1, || "reading examples disagree with the readings".into())?;
        example_start.check_runs("reading examples", 0, examples.size as i32)?;
        examples.check_below("reading examples", vocabulary_size as i32)?;
        Ok(CharReadings { chars, start, syllables: syllable_ids, tones, example_start, examples })
    }

    fn at(&self, code_point: i32) -> Option<usize> {
        let i = self.chars.lower_bound(0, self.chars.size, code_point);
        (i < self.chars.size && self.chars.get(i) == code_point).then_some(i)
    }

    /// `of`: commonest first; with [card], the dictionaries' neutral tones the candidates omit (子 zi) come after.
    pub fn of(&self, code_point: i32, card: bool) -> Vec<Reading> {
        let Some(i) = self.at(code_point) else { return Vec::new() };
        (self.start.get(i) as usize..self.start.get(i + 1) as usize)
            .filter_map(|r| {
                let t = self.tones[r] as i8 as i32;
                (card || t & Self::CARD_ONLY == 0)
                    .then(|| Reading { syllable: self.syllables.get(r), tone: t & !Self::CARD_ONLY })
            })
            .collect()
    }

    /// `examples`: at most two; none for a character of one reading.
    pub fn examples(&self, vocabulary: &Vocabulary, code_point: i32, reading: usize) -> Vec<String> {
        let Some(i) = self.at(code_point) else { return Vec::new() };
        let (from, to) = (self.start.get(i) as usize, self.start.get(i + 1) as usize);
        if reading >= to - from {
            return Vec::new();
        }
        let r = from + reading;
        (self.example_start.get(r) as usize..self.example_start.get(r + 1) as usize)
            .map(|k| vocabulary.word(self.examples.get(k) as usize))
            .collect()
    }

    /// For a walk of them all, by code point.
    pub fn code_point_at(&self, index: usize) -> i32 {
        self.chars.get(index)
    }

    pub fn characters(&self) -> usize {
        self.chars.size
    }
}

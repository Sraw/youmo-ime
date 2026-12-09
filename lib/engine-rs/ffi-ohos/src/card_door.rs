//! A held candidate's card ([youmo_typist::card]) through N-API.

use crate::ohos::{Engine, failed, lossy};
use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::{Result, Utf16String};
use youmo_typist::card;

#[napi(object)]
pub struct CardReading {
    pub pinyin: String,
    pub zhuyin: String,
    pub examples: String,
    pub in_word: bool,
}

#[napi(object)]
pub struct CharCard {
    pub text: String,
    pub readings: Vec<CardReading>,
    pub lines: Vec<String>,
    pub spoken: String,
}

#[napi(object)]
pub struct WordCardRow {
    pub text: String,
    pub pinyin: String,
    pub zhuyin: String,
    pub about: String,
    pub spoken: String,
}

#[napi(object)]
pub struct WordCard {
    pub text: String,
    pub readings: Vec<String>,
    pub rows: Vec<WordCardRow>,
    pub spoken: String,
}

/// [card::CardHead].
#[napi(object)]
pub struct CardHead {
    pub text: String,
    pub line: String,
    pub wraps: bool,
    pub opens: String,
    pub character: Option<CharCard>,
    pub word: Option<WordCard>,
    /// The word gone back to; none on a card that is no word's character's.
    pub back: Option<String>,
    pub back_line: String,
    pub commits: bool,
    pub copy: String,
    pub copied: String,
}

impl From<card::CharShown> for CharCard {
    fn from(c: card::CharShown) -> Self {
        let reading = |r: card::ReadingShown| CardReading {
            pinyin: r.pinyin,
            zhuyin: r.zhuyin,
            examples: r.examples,
            in_word: r.in_word,
        };
        CharCard {
            text: c.text,
            readings: c.readings.into_iter().map(reading).collect(),
            lines: c.lines,
            spoken: c.spoken,
        }
    }
}

impl From<card::WordShown> for WordCard {
    fn from(w: card::WordShown) -> Self {
        let row = |r: card::RowShown| WordCardRow {
            text: r.text,
            pinyin: r.pinyin,
            zhuyin: r.zhuyin,
            about: r.about,
            spoken: r.spoken,
        };
        WordCard { text: w.text, readings: w.readings, rows: w.rows.into_iter().map(row).collect(), spoken: w.spoken }
    }
}

impl From<card::CardHead> for CardHead {
    fn from(h: card::CardHead) -> Self {
        let (back, back_line) = h.back.map_or((None, String::new()), |(word, line)| (Some(word), line));
        CardHead {
            text: h.text,
            line: h.line,
            wraps: h.wraps,
            opens: h.opens,
            character: h.character.map(Into::into),
            word: h.word.map(Into::into),
            back,
            back_line,
            commits: h.commits,
            copy: h.copy,
            copied: h.copied,
        }
    }
}

#[napi]
impl Engine {
    /// The head of a held candidate's menu, as `menu` takes it; none where its title is all.
    #[napi(catch_unwind)]
    pub fn card(&mut self, index: i32, text: Utf16String, paged: bool) -> Result<Option<CardHead>> {
        let text = lossy(Some(text)).unwrap_or_default();
        Ok(self.typist.card(index, &text, paged).map_err(failed)?.map(Into::into))
    }

    #[napi(catch_unwind)]
    pub fn card_open(&mut self) -> Option<CardHead> {
        self.typist.card_open().map(Into::into)
    }

    #[napi(catch_unwind)]
    pub fn card_pick(&mut self, row: u32) -> Result<Option<CardHead>> {
        Ok(self.typist.card_pick(row as usize).map_err(failed)?.map(Into::into))
    }

    #[napi(catch_unwind)]
    pub fn card_back(&mut self) -> Option<CardHead> {
        self.typist.card_back().map(Into::into)
    }
}

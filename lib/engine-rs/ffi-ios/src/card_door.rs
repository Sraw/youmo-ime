//! A held candidate's card ([youmo_typist::card]) for Swift: the head of its menu, as HarmonyOS's `card_door` has it.

use crate::panics::calm;
use crate::{Keyboard, TypingError, failed};
use youmo_typist::card;

#[derive(uniffi::Record)]
pub struct CardReading {
    pub pinyin: String,
    pub zhuyin: String,
    pub examples: String,
    /// The reading it has in the word it was opened from.
    pub in_word: bool,
}

#[derive(uniffi::Record)]
pub struct CharCard {
    pub text: String,
    pub readings: Vec<CardReading>,
    /// 部首 and strokes, 拆字, 笔顺: those known.
    pub lines: Vec<String>,
    pub spoken: String,
}

/// A character of the word, its card a tap away ([Keyboard::card_pick]).
#[derive(uniffi::Record)]
pub struct WordCardRow {
    pub text: String,
    pub pinyin: String,
    pub zhuyin: String,
    pub about: String,
    pub spoken: String,
}

#[derive(uniffi::Record)]
pub struct WordCard {
    pub text: String,
    pub readings: Vec<String>,
    pub rows: Vec<WordCardRow>,
    pub spoken: String,
}

/// [card::CardHead]: [character] or [word], else the [line] beside [text] ([wraps] under it), a tap on it [opens]
/// (empty: nothing); [back] the word gone back to; 上屏 where [commits]; [copy]'s label copying [copied].
#[derive(uniffi::Record)]
pub struct CardHead {
    pub text: String,
    pub line: String,
    pub wraps: bool,
    pub opens: String,
    pub character: Option<CharCard>,
    pub word: Option<WordCard>,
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

#[uniffi::export]
impl Keyboard {
    /// The head of the menu of the candidate [index] shown as [text], as [Keyboard::menu] takes them; none where its
    /// title is all. It teaches nothing: shown in a private field too.
    pub fn card(&self, index: i32, text: String, paged: bool) -> Result<Option<CardHead>, TypingError> {
        Ok(self.typist().card(index, &text, paged).map_err(failed)?.map(Into::into))
    }

    /// A tap on the card's line.
    pub fn card_open(&self) -> Option<CardHead> {
        calm(|| None, || self.typist().card_open().map(Into::into))
    }

    /// A tap on the word card's [row].
    pub fn card_pick(&self, row: u32) -> Result<Option<CardHead>, TypingError> {
        Ok(self.typist().card_pick(row as usize).map_err(failed)?.map(Into::into))
    }

    pub fn card_back(&self) -> Option<CardHead> {
        calm(|| None, || self.typist().card_back().map(Into::into))
    }
}

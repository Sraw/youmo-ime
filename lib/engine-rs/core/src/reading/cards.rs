// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::tone_mark::has_tone_mark;
use super::{CandidateReadings, CharReadings, Reading, ReadingStyle, ToneMark, Zhuyin};
use crate::data::{CharInfo, Vocabulary};
use crate::phrase::{kt_is_blank, kt_trim};
use crate::pinyin::syllables;
use crate::stroke::{StrokeShape, Strokes};
use crate::text::is_ideographic;

/// A candidate's reading of a character, for its word-card row or card's first row; [tone] None where unknown
/// (囖 lo): `CardReading`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardReading {
    pub syllable: i32,
    pub tone: Option<i32>,
}

/// `CharCard.Row`: [zhuyin] is empty for an unwritable syllable or unknown tone; [in_word]: the reading in the
/// word the card was opened from, drawn first in accent colour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharRow {
    pub pinyin: String,
    pub zhuyin: String,
    pub examples: Vec<String>,
    pub in_word: bool,
}

/// `CharCard.Part`: [pinyin] is the commonest reading, None for none (丅).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub text: String,
    pub pinyin: Option<String>,
}

/// `CharCard.Words`: the app-language labels [`CharCard::spoken`] reads, [stroke] a shape's name (竖钩).
pub struct Words<'w> {
    pub readings: String,
    pub radical: String,
    pub parts: String,
    pub order: String,
    pub between: String,
    pub comma: String,
    pub strokes: &'w dyn Fn(i32) -> String,
    pub stroke: &'w dyn Fn(StrokeShape) -> String,
}

/// A character's card (`CharCard.kt`): its readings in pinyin and zhuyin with up to two example words each, in
/// candidate order; radical, strokes, parts with readings, and stroke order by shape. Unknown fields are None.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharCard {
    pub text: String,
    pub readings: Vec<CharRow>,
    pub radical: Option<String>,
    pub strokes: Option<i32>,
    pub parts: Option<Vec<Part>>,
    pub stroke_order: Option<Vec<StrokeShape>>,
}

const UNKNOWN: &str = "—";

impl CharCard {
    /// `spoken`: one TalkBack sentence (行，读音 xíng、háng，部首 彳，6 画，拆字 彳 亍，笔顺 撇、撇、竖、横、横、竖钩).
    pub fn spoken(&self, words: &Words) -> String {
        let mut out = vec![self.text.clone()];
        if !self.readings.is_empty() {
            let r: Vec<&str> = self.readings.iter().map(|r| r.pinyin.as_str()).collect();
            out.push(format!("{}{}", words.readings, r.join(&words.between)));
        }
        if let Some(r) = &self.radical {
            out.push(format!("{}{r}", words.radical));
        }
        if let Some(s) = self.strokes {
            out.push((words.strokes)(s));
        }
        if let Some(p) = &self.parts {
            out.push(format!("{}{}", words.parts, p.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(" ")));
        }
        if let Some(o) = &self.stroke_order {
            let named: Vec<String> = o.iter().map(|&s| (words.stroke)(s)).collect();
            out.push(format!("{}{}", words.order, named.join(&words.between)));
        }
        out.join(&words.comma)
    }

    /// `orderShown`: 丿丿丨一一亅; None for none.
    pub fn order_shown(&self) -> Option<String> {
        self.stroke_order.as_ref().map(|o| StrokeShape::shown_all(o))
    }

    /// `partsShown`: 彳 亍（chì chù）, — for a part without reading; None for none.
    pub fn parts_shown(&self) -> Option<String> {
        let p = self.parts.as_ref()?;
        let read: Vec<&str> = p.iter().map(|p| p.pinyin.as_deref().unwrap_or(UNKNOWN)).collect();
        let texts: Vec<&str> = p.iter().map(|p| p.text.as_str()).collect();
        let tail = if read.iter().all(|r| *r == UNKNOWN) { String::new() } else { format!("（{}）", read.join(" ")) };
        Some(texts.join(" ") + &tail)
    }

    /// `of`: the card of [text], one Han character, readings ordered after [before]; None otherwise. [first], the
    /// reading a candidate has it in, comes first marked [`CharRow::in_word`]; if the card lacks it, a wordless row
    /// of it is put first, so the word's card and the character's never disagree.
    #[allow(clippy::too_many_arguments)]
    pub fn of<'s>(
        text: &str,
        before: &str,
        readings: &CandidateReadings,
        char_readings: &CharReadings,
        vocabulary: &Vocabulary,
        info: Option<&CharInfo>,
        strokes: impl FnOnce() -> Option<&'s Strokes<'s>>,
        first: Option<CardReading>,
    ) -> Option<CharCard> {
        let mut chars = text.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else { return None };
        let cp = c as i32;
        if !is_ideographic(cp as u32) {
            return None;
        }
        let ordered = readings.ordered(cp, before, true);
        // a traditional character's words are its simplified one's
        let from = readings.read_from(cp);
        let own = char_readings.of(from, true);
        let mut rows: Vec<CharRow> = ordered
            .iter()
            .map(|r| {
                let examples = match own.iter().position(|o| o == r) {
                    Some(i) => char_readings.examples(vocabulary, from, i),
                    None => Vec::new(),
                };
                CharRow { pinyin: r.pinyin(), zhuyin: r.zhuyin(), examples, in_word: false }
            })
            .collect();
        if let Some(first) = first {
            rows = Self::first_of(rows, &ordered, first);
        }
        let entry = info.and_then(|i| i.of(cp));
        let parts = entry.as_ref().and_then(|e| e.parts.as_ref()).map(|ps| {
            ps.iter()
                .map(|p| {
                    let pc = p.chars().next().map_or(0, |c| c as i32);
                    Part { text: p.clone(), pinyin: readings.ordered(pc, "", false).first().map(Reading::pinyin) }
                })
                .collect()
        });
        // the shapes where known; else the stroke table's order (only the five kinds). The table is a pack file,
        // read only then
        let order = match entry.as_ref().and_then(|e| e.order.clone()) {
            Some(o) => Some(o),
            None => strokes().and_then(|s| Self::table_order(cp, entry.as_ref().map(|e| e.strokes), s)),
        };
        let count = Self::count(order.as_deref(), entry.as_ref().map(|e| e.strokes));
        Some(CharCard {
            text: text.to_string(),
            readings: rows,
            radical: entry.map(|e| e.radical),
            strokes: count,
            parts,
            stroke_order: order,
        })
    }

    fn first_of(rows: Vec<CharRow>, ordered: &[Reading], first: CardReading) -> Vec<CharRow> {
        let i =
            first.tone.and_then(|t| ordered.iter().position(|r| *r == Reading { syllable: first.syllable, tone: t }));
        if let Some(i) = i {
            let mut out = vec![CharRow { in_word: true, ..rows[i].clone() }];
            out.extend(rows.into_iter().enumerate().filter(|(j, _)| *j != i).map(|(_, r)| r));
            return out;
        }
        let tone = first.tone.unwrap_or(ToneMark::NONE);
        let zhuyin = match first.tone {
            None => String::new(),
            Some(_) => Zhuyin::of(first.syllable)
                .map_or(String::new(), |z| ToneMark::zhuyin(&String::from_utf16_lossy(z), tone)),
        };
        let pinyin = ToneMark::pinyin(syllables().spelling(first.syllable), tone);
        let mut out = vec![CharRow { pinyin, zhuyin, examples: Vec::new(), in_word: true }];
        out.extend(rows);
        out
    }

    // counted as the order shown: Unihan's [strokes] may be Taiwan's glyph's (范 9, mainland order 8)
    fn count(order: Option<&[StrokeShape]>, strokes: Option<i32>) -> Option<i32> {
        order.map(|o| o.len() as i32).or(strokes.filter(|&s| s > 0))
    }

    fn table_order(c: i32, count: Option<i32>, strokes: &Strokes) -> Option<Vec<StrokeShape>> {
        let all = strokes.orders_of(c);
        let pick = all.iter().find(|o| Some(o.len() as i32) == count).or_else(|| all.first())?;
        Some(pick.iter().map(|&k| StrokeShape::of_key(k).expect("a stroke key")).collect())
    }
}

/// `WordCard.Row`: [reading], what its card puts first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordRow {
    pub text: String,
    pub pinyin: String,
    pub zhuyin: String,
    pub radical: Option<String>,
    pub strokes: Option<i32>,
    pub reading: Option<CardReading>,
}

impl WordRow {
    /// `spoken`: 银，yín，部首 钅，11 画.
    pub fn spoken(&self, words: &Words) -> String {
        let mut out = vec![self.text.clone()];
        if !self.pinyin.is_empty() {
            out.push(self.pinyin.clone());
        }
        if let Some(r) = &self.radical {
            out.push(format!("{}{r}", words.radical));
        }
        if let Some(s) = self.strokes {
            out.push((words.strokes)(s));
        }
        out.join(&words.comma)
    }
}

/// A word's card (`WordCard.kt`, two to [MAX_CHARS](Self::MAX_CHARS) Han characters): its reading per code
/// point in pinyin and zhuyin, and a row per Han character opening that character's card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordCard {
    pub text: String,
    pub pinyin: Vec<String>,
    pub zhuyin: Vec<String>,
    pub rows: Vec<WordRow>,
}

const ERHUA: &str = "r";
const NEUTRAL: char = '˙';

impl WordCard {
    /// Longer candidates get a reading line alone, no card.
    pub const MAX_CHARS: usize = 8;
    /// A [`CandidateCard::Line`] reads about this many Han characters, then …
    pub const LINE_CHARS: usize = 64;

    /// `spoken`: 银行，读音 yín háng; always pinyin, since TalkBack reads zhuyin a symbol at a time.
    pub fn spoken(&self, words: &Words) -> String {
        let line = self.line(ReadingStyle::Pinyin);
        let mut out = vec![self.text.clone()];
        if !line.is_empty() {
            out.push(format!("{}{line}", words.readings));
        }
        out.join(&words.comma)
    }

    pub fn line(&self, style: ReadingStyle) -> String {
        Self::line_of(&self.text, if style == ReadingStyle::Zhuyin { &self.zhuyin } else { &self.pinyin })
    }

    /// `firstHan`: [text] up to its [count]th Han character.
    pub fn first_han(text: &str, count: usize) -> String {
        let mut han = 0;
        let mut end = 0;
        for c in text.chars() {
            if han >= count {
                break;
            }
            if is_ideographic(c as u32) {
                han += 1;
            }
            end += c.len_utf8();
        }
        text[..end].to_string()
    }

    pub fn han_count(text: &str) -> usize {
        text.chars().filter(|&c| is_ideographic(c as u32)).count()
    }

    /// `line`: each Han character's reading space-separated, non-Han runs as they are (卡拉OK kǎ lā OK); unknown
    /// readings left out.
    pub fn line_of(text: &str, readings: &[String]) -> String {
        let mut out: Vec<String> = Vec::new();
        let mut run = String::new();
        for (i, c) in text.chars().enumerate() {
            if is_ideographic(c as u32) {
                if !kt_is_blank(&run) {
                    out.push(kt_trim(&run).to_string());
                }
                run.clear();
                if let Some(r) = readings.get(i).filter(|r| !r.is_empty()) {
                    out.push(r.clone());
                }
            } else {
                run.push(c);
            }
        }
        if !kt_is_blank(&run) {
            out.push(kt_trim(&run).to_string());
        }
        // nothing read: no line, not the text again
        if readings.iter().all(String::is_empty) { String::new() } else { out.join(" ") }
    }

    /// `of`: [pinyin] and [zhuyin] are per code point of what [text] was read as; radical and strokes from [info]
    /// for the shown form, counted as the char card counts them.
    pub fn of<'s>(
        text: &str,
        pinyin: &[String],
        zhuyin: &[String],
        info: Option<&CharInfo>,
        strokes: impl Fn() -> Option<&'s Strokes<'s>>,
    ) -> WordCard {
        let mut rows = Vec::new();
        for (i, c) in text.chars().enumerate() {
            if !is_ideographic(c as u32) {
                continue;
            }
            let entry = info.and_then(|i| i.of(c as i32));
            let p = pinyin.get(i).cloned().unwrap_or_default();
            let z = zhuyin.get(i).cloned().unwrap_or_default();
            let known = entry.as_ref().map(|e| e.strokes);
            let strokes = match entry.as_ref().and_then(|e| e.order.as_deref()) {
                Some(o) => CharCard::count(Some(o), known),
                None => {
                    let order = strokes().and_then(|s| CharCard::table_order(c as i32, known, s));
                    CharCard::count(order.as_deref(), known)
                }
            };
            let reading = Self::reading_of(&p, &z);
            rows.push(WordRow {
                text: c.to_string(),
                pinyin: p,
                zhuyin: z,
                radical: entry.map(|e| e.radical),
                strokes,
                reading,
            });
        }
        WordCard { text: text.to_string(), pinyin: pinyin.to_vec(), zhuyin: zhuyin.to_vec(), rows }
    }

    /// `readingOf`: a character's syllable and tone from its candidate pinyin and zhuyin; tone None where neither
    /// marks it (囖 lo); None for none, or 儿化's r.
    pub fn reading_of(pinyin: &str, zhuyin: &str) -> Option<CardReading> {
        let (spelling, tone) = ToneMark::parse(pinyin)?;
        let syllable = syllables().id(&spelling);
        if syllable < 0 || spelling == ERHUA {
            return None;
        }
        // a tone mark, not ü's diaeresis; parse read it lowercased, so the marks are the same
        let tone = if has_tone_mark(&pinyin.to_lowercase()) {
            Some(tone)
        } else if zhuyin.starts_with(NEUTRAL) {
            Some(ToneMark::NEUTRAL)
        } else {
            None
        };
        Some(CardReading { syllable, tone })
    }
}

/// What a candidate's reading opens (`CandidateCard`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CandidateCard {
    /// Handwriting's character, or one looked up by parts or strokes: its card at once.
    Looked(CharCard),
    /// One Han character: [line] (háng / xíng…), its card a tap away.
    Char { line: String, card: CharCard },
    /// Two to [`WordCard::MAX_CHARS`] Han characters: [line] (yín háng), its card a tap away.
    Word { line: String, card: WordCard },
    /// More Han characters than that: [line] alone, wrapped.
    Line { text: String, line: String },
}

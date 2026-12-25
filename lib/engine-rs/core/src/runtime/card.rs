// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a held candidate's menu heads with (`Engines.card`, `Engines.charCardOf`).

use super::engines::Engines;
use super::im;
use crate::reading::MORE;
use crate::reading::{CandidateCard, CardReading, CharCard, ReadingStyle, WordCard};
use crate::session::Choice;
use crate::text::lossy;

impl<'d> Engines<'d> {
    /// `card`: what the menu of [im]'s [index]th candidate heads with; [text] as the app shows it ([shown] converts,
    /// e.g. 繁體). None if gone or without Han. Looked-up characters get their card; others their reading; past
    /// [`WordCard::MAX_CHARS`] the line alone.
    pub fn card(
        &mut self,
        im: &str,
        index: i32,
        text: &str,
        paged: bool,
        shown: &dyn Fn(&mut Engines<'d>, &str) -> String,
    ) -> Option<CandidateCard> {
        let id = self.shown_session(im);
        let at = index.saturating_add(if paged { self.desk.keyboards.get(&id).map_or(0, |k| k.first()) } else { 0 });
        let c = self.desk.sessions.get_mut(&id)?.candidates(at, 1).into_iter().next()?;
        let engine_text = lossy(&c.text);
        // the engine lent to the host's conversion, which asks its blocks again
        if engine_text != text && shown(self, &engine_text) != text {
            return None;
        }
        // the text first: what lookedUp reads is what candidates read up to
        if let Some(before) = self.desk.sessions.get_mut(&id).and_then(|s| s.looked_up(at))
            && let Some(card) = self.char_card(text, &lossy(&before), None)
        {
            return Some(CandidateCard::Looked(card));
        }
        let han = WordCard::han_count(&engine_text);
        if han == 0 {
            return None;
        }
        // the shown characters if they match the engine's one for one (国 國), else the engine's
        let chars = if text.chars().count() == engine_text.chars().count() { text } else { engine_text.as_str() };
        let style = self.line_style(&id);
        if han > WordCard::MAX_CHARS {
            return Some(CandidateCard::Line {
                text: text.to_string(),
                line: self.long_line(im, at, &c, chars, style),
            });
        }
        let pinyin = self.readings_of(im, at, &c, ReadingStyle::Pinyin);
        let zhuyin = self.readings_of(im, at, &c, ReadingStyle::Zhuyin);
        let word = WordCard::of(chars, &pinyin, &zhuyin, self.parts.assets.char_info(), || self.parts.assets.strokes());
        let line = word.line(style);
        if han > 1 || chars.chars().count() > 1 {
            return Some(CandidateCard::Word { line, card: word });
        }
        // Kotlin's `rows.single()`: one character, one row
        debug_assert!(word.rows.len() <= 1, "rows of one character: {}", word.rows.len());
        let row = word.rows.first()?;
        let card = self.char_card_of(chars, row.reading)?;
        let first = if style == ReadingStyle::Zhuyin { &row.zhuyin } else { &row.pinyin };
        let line = self.parts.assets.candidate_readings().line_of(&engine_text, first, style);
        Some(CandidateCard::Char { line, card })
    }

    /// `charCardOf`: a word card's row tapped, from the data alone, not the session.
    pub fn char_card_of(&self, char: &str, reading: Option<CardReading>) -> Option<CharCard> {
        self.char_card(char, "", reading)
    }

    fn char_card(&self, text: &str, before: &str, first: Option<CardReading>) -> Option<CharCard> {
        let assets = &self.parts.assets;
        let data = assets.pinyin;
        CharCard::of(
            text,
            before,
            assets.candidate_readings(),
            &data.char_readings,
            &data.vocabulary,
            assets.char_info(),
            || assets.strokes(),
            first,
        )
    }

    // `readingsOf`: the bar's reading with 候选词注音 on in [style], so a held candidate's card and the bar agree
    fn readings_of(&mut self, im: &str, at: i32, c: &Choice, style: ReadingStyle) -> Vec<String> {
        let above = self.above(im, at, &c.text, &c.hint, style);
        let read = if above.is_empty() { self.read(im, at, &c.text, style) } else { above };
        read.iter().map(|r| lossy(r)).collect()
    }

    // `lineStyle`: 候选词注音's; when off, zhuyin on zhuyin keyboards, else pinyin
    fn line_style(&self, session: &str) -> ReadingStyle {
        match self.settings().candidate_reading {
            ReadingStyle::Off if session == im::ZHUYIN || session == im::ZHUYIN_NINE => ReadingStyle::Zhuyin,
            ReadingStyle::Off => ReadingStyle::Pinyin,
            s => s,
        }
    }

    // `longLine`: past `LINE_CHARS` Han characters only the first whole words, then …, since reading is what costs
    fn long_line(&mut self, im: &str, at: i32, c: &Choice, chars: &str, style: ReadingStyle) -> String {
        let engine_text = lossy(&c.text);
        if WordCard::han_count(&engine_text) <= WordCard::LINE_CHARS {
            return WordCard::line_of(chars, &self.readings_of(im, at, c, style));
        }
        // the session's words wholly within the cut; none known, read by text
        let id = self.shown_session(im);
        let words = self
            .desk
            .sessions
            .get_mut(&id)
            .and_then(|s| s.reading_of(at))
            .filter(|w| w.iter().map(|r| r.text.as_str()).collect::<String>() == engine_text);
        let kept = words.and_then(|w| {
            let mut han = 0;
            let kept: Vec<_> = w
                .into_iter()
                .take_while(|r| {
                    han += WordCard::han_count(&r.text);
                    han <= WordCard::LINE_CHARS
                })
                .collect();
            (!kept.is_empty()).then_some(kept)
        });
        let cut = kept.as_ref().map_or_else(
            || WordCard::first_han(&engine_text, WordCard::LINE_CHARS),
            |k| k.iter().map(|r| r.text.as_str()).collect(),
        );
        let count = cut.chars().count();
        let shown: String = chars.chars().take(count).collect();
        // a hint's readings are one per code point of an all-Han text: take the cut part's
        let above: Vec<String> =
            self.above(im, at, &c.text, &c.hint, style).iter().take(count).map(|r| lossy(r)).collect();
        let readings = if above.is_empty() {
            self.parts.assets.candidate_readings().of(&cut, style, kept.as_deref())
        } else {
            above
        };
        format!("{} {MORE}", WordCard::line_of(&shown, &readings))
    }
}

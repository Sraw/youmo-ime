// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What Android's pages of long lists ask of them: the user's words, the rare characters' cells and the emoji's words. Each is
//! made once with its list and then asked by any thread.

use crate::convert::{RsGridReading, RsRareGrid};
use crate::dictionary_door::DictionaryError;
use crate::text::Utf16;
use crate::words_door::{RsCharLevels, RsRareChoice};
use std::sync::Arc;
use youmo_engine::data::Level;
use youmo_engine::learn::control::lexicon_view::{Ask, WordPlaces};
use youmo_engine::phrase::EmojiData;
use youmo_engine::pinyin::syllables;
use youmo_engine::reading::Reading;
use youmo_engine::user::rare_edits::Found;
use youmo_engine::user::{RareEdits, RareGrid};

fn places(of: &[usize]) -> Vec<i32> {
    of.iter().map(|&i| i as i32).collect()
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsPageWord {
    pub text: Utf16,
    pub pinyin: Utf16,
    pub order: i64,
    pub idle: i32,
}

/// [youmo_engine::learn::control::lexicon_view::Listed].
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsListedWords {
    pub places: Vec<i32>,
    pub all: i32,
    pub searched: bool,
}

#[derive(uniffi::Object)]
pub struct RsWordPlaces(WordPlaces);

#[uniffi::export]
impl RsWordPlaces {
    #[uniffi::constructor]
    pub fn new(words: Vec<RsPageWord>) -> Arc<Self> {
        let words = words.iter().map(|w| (w.text.lossy(), w.pinyin.lossy(), w.order, w.idle));
        Arc::new(RsWordPlaces(WordPlaces::new(words)))
    }

    pub fn listed(&self, query: Utf16, recent_first: bool, unused_only: bool) -> RsListedWords {
        let listed = self.0.listed(Ask { query: &query.lossy(), recent_first, unused_only });
        RsListedWords {
            places: listed.places.into_iter().map(|i| i as i32).collect(),
            all: listed.all as i32,
            searched: listed.searched,
        }
    }
}

/// [youmo_engine::user::rare_edits::Found], a level by its place.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum RsRareFound {
    Cells { cells: Vec<i32> },
    Common { code_point: i32 },
    NotOurs { code_point: i32 },
    NoCell { code_point: i32, level: i32 },
}

#[derive(uniffi::Object)]
pub struct RsRareCells {
    grid: RareGrid,
    levels: Arc<RsCharLevels>,
    sorted: Vec<(Level, Vec<usize>)>,
}

#[uniffi::export]
impl RsRareCells {
    #[uniffi::constructor]
    pub fn new(grid: RsRareGrid, levels: Arc<RsCharLevels>) -> Result<Arc<Self>, DictionaryError> {
        let grid =
            grid_of(grid).ok_or_else(|| DictionaryError::Damaged { reason: "the rare characters' grid".into() })?;
        Ok(Arc::new(RsRareCells { sorted: grid.sorted(), grid, levels }))
    }

    /// Each group's cells, the groups as [Level::GRID] has them.
    pub fn sorted(&self) -> Vec<Vec<i32>> {
        self.sorted.iter().map(|(_, cells)| places(cells)).collect()
    }

    pub fn search(&self, query: Utf16) -> Result<RsRareFound, DictionaryError> {
        let levels = self.levels.table()?;
        Ok(match RareEdits::search(&query.lossy(), &self.grid, &levels, &self.sorted) {
            Found::Cells(cells) => RsRareFound::Cells { cells: places(&cells) },
            Found::Common(code_point) => RsRareFound::Common { code_point },
            Found::NotOurs(code_point) => RsRareFound::NotOurs { code_point },
            Found::NoCell(code_point, level) => RsRareFound::NoCell { code_point, level: level.ordinal() as i32 },
        })
    }

    /// How many cells of each level [choice] holds back, on or off.
    pub fn held(&self, choice: RsRareChoice) -> Vec<i32> {
        places(&RareEdits::new(choice.into()).held_in(&self.grid))
    }
}

fn grid_of(g: RsRareGrid) -> Option<RareGrid> {
    let read = |r: &RsGridReading| {
        let syllable = syllables().id(&r.spelling);
        (syllable >= 0).then_some(Reading { syllable, tone: r.tone })
    };
    let known = g.readings.iter().map(read).collect::<Option<Vec<_>>>()?;
    let readings = g.reading.iter().map(|&r| known.get(r as usize).copied()).collect::<Option<Vec<_>>>()?;
    let levels = g.levels.iter().map(|&l| Level::ALL.get(l as usize).copied()).collect::<Option<Vec<_>>>()?;
    let start: Vec<usize> = g.reading_start.iter().map(|&r| r as usize).collect();
    // every cell read as something, in order
    let whole =
        start.len() == g.chars.len() + 1 && start.last() == Some(&readings.len()) && start.is_sorted_by(|a, b| a < b);
    let fits = whole && levels.len() == g.chars.len();
    fits.then(|| RareGrid::of(g.chars, &levels, start, &readings, g.unread.try_into().unwrap_or_default()))
}

#[derive(uniffi::Object)]
pub struct RsEmojiWords(EmojiData);

#[uniffi::export]
impl RsEmojiWords {
    /// [text]: `emoji.data`'s.
    #[uniffi::constructor]
    pub fn new(text: String) -> Arc<Self> {
        Arc::new(RsEmojiWords(EmojiData::read(&text)))
    }

    pub fn search(&self, query: Utf16) -> Vec<String> {
        self.0.search(&query.lossy(), EmojiData::SEARCH_LIMIT)
    }
}

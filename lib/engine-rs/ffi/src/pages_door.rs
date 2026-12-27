// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What Android's pages of long lists ask of them, each made once with its list and then asked by any thread.

use crate::text::Utf16;
use std::sync::Arc;
use youmo_engine::learn::control::lexicon_view::{Ask, WordPlaces};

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

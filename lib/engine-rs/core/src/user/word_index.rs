// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::data::{NO_WORD, PinyinData, Vocabulary};
use crate::text::Text;
use std::collections::HashMap;

/// The vocabulary's ids by text, the model's words only (`WordIndex`, `PinyinData.wordIndex`): a duplicate word keeps
/// its first id, the model's likelier.
pub struct WordIndex {
    ids: HashMap<Text, i32>,
}

impl WordIndex {
    pub fn new(vocabulary: &Vocabulary, size: usize) -> Self {
        let mut ids = HashMap::with_capacity(size);
        for id in 0..size {
            ids.entry(vocabulary.utf16(id)).or_insert(id as i32);
        }
        WordIndex { ids }
    }

    pub fn of(data: &PinyinData) -> Self {
        Self::new(&data.vocabulary, data.model.vocabulary_size as usize)
    }

    /// Or [NO_WORD].
    pub fn find(&self, text: &[u16]) -> i32 {
        self.ids.get(text).copied().unwrap_or(NO_WORD)
    }
}

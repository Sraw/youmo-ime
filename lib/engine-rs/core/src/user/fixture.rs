// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user model's tests' data: `parity/user/words.data` (你 好 吗 你好 解, 了 read le and liao, 行 hang and xing; 好 after
//! 你 and 吗 after both seen), made by youmo-dict's `user_words`.

use super::dictionary_compiler::{compile, in_base};
use super::{DictionaryFile, Entry, UserModel};
use crate::data::{PinyinData, WordIndex};
use crate::learn::imported::{ImportedWords, Incoming, plan};
use crate::pinyin::syllables;
use crate::text::u16s;
use std::sync::Arc;

pub struct Words {
    pub data: &'static PinyinData<'static>,
    pub index: &'static WordIndex<'static, 'static>,
}

pub fn words() -> Words {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/user/words.data");
    let buf: &'static [u8] = std::fs::read(file).expect("parity/user/words.data").leak();
    let data = &*Box::leak(Box::new(PinyinData::open(buf, true).expect("the words open")));
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    Words { data, index: Box::leak(Box::new(index)) }
}

impl Words {
    pub fn model(&self) -> UserModel<'static> {
        self.model_with(None, false)
    }

    /// With the user's dictionary of [lines] merged, none of its words the base has taken in again.
    pub fn merged(&self, lines: &[&str]) -> UserModel<'static> {
        self.model_with(Some(self.file(lines, true)), false)
    }

    /// The same made over a base that had none of its words: [stale] as the base changed since.
    pub fn merged_before(&self, lines: &[&str], stale: bool) -> UserModel<'static> {
        self.model_with(Some(self.file(lines, false)), stale)
    }

    fn file(&self, lines: &[&str], with_base: bool) -> Arc<DictionaryFile<'static>> {
        let base = in_base(self.data);
        let has = |text: &[u16], path: &[i32]| with_base && base(text, path);
        let made = compile(&[lines], "made-up", "", &has, &["made-up"]).expect("compiled");
        Arc::new(DictionaryFile::open(made.bytes.leak(), true).expect("the dictionary opens"))
    }

    fn model_with(&self, merged: Option<Arc<DictionaryFile<'static>>>, stale: bool) -> UserModel<'static> {
        UserModel::new(&self.data.dictionary, &self.data.vocabulary, Some(self.index), merged, stale)
    }
}

/// [text] read [reading], its syllables apart by spaces.
pub fn entry(text: &str, reading: &str) -> Entry {
    Entry::new(u16s(text), reading.split(' ').map(|s| syllables().id(s)).collect())
}

pub fn import(to: &mut ImportedWords, batch: i32, all: &[(&str, &str)]) {
    let all: Vec<Incoming> =
        all.iter().map(|&(t, r)| Incoming { text: u16s(t), reading: u16s(r), frequency: None }).collect();
    for record in plan(batch, &u16s("a.txt"), 20000, &all, &mut |_, _| false) {
        to.apply(&record);
    }
}

pub fn imports(all: &[(&str, &str)]) -> ImportedWords {
    let mut out = ImportedWords::new();
    import(&mut out, 1, all);
    out
}

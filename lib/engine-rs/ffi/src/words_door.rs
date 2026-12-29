// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's own files as Android's pages edit them, read and written by the engine's rules: 常用词, 自定义短语 and
//! 生僻字屏蔽. The app keeps the files and who writes them when.

use crate::dictionary_door::DictionaryError;
use crate::listener::Opened;
use crate::owner::map_opened;
use std::cell::RefCell;
use std::collections::HashMap;
use youmo_engine::data::{CharLevels, Level};
use youmo_engine::phrase::{CommonWords, CustomPhrases, MAX_PHRASES, Phrase, Word};
use youmo_engine::pinyin::syllables;
use youmo_engine::user::rare_choice::{Change, RareChoice};
use youmo_engine::user::word_lists;

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsCommonWord {
    pub text: String,
    pub syllables: Vec<i32>,
    pub replacements: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsCommonWords {
    pub words: Vec<RsCommonWord>,
    pub unread: Vec<String>,
    pub newer: bool,
}

/// A line left out, [problem] by its Kotlin enum's place.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsSkipped {
    pub line: u32,
    pub text: String,
    pub problem: i32,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsCommonRead {
    pub words: RsCommonWords,
    pub skipped: Vec<RsSkipped>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsCommonImported {
    pub words: RsCommonWords,
    pub added: u32,
    pub updated: u32,
    pub full: Vec<RsCommonWord>,
}

/// Which of a word's keys one is, by its Kotlin enum's place.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsCommonKey {
    pub kind: i32,
    pub key: String,
}

impl From<Word> for RsCommonWord {
    fn from(w: Word) -> Self {
        RsCommonWord { text: w.text, syllables: w.syllables, replacements: w.replacements }
    }
}

impl From<RsCommonWord> for Word {
    fn from(w: RsCommonWord) -> Self {
        Word { text: w.text, syllables: w.syllables, replacements: w.replacements }
    }
}

impl From<CommonWords> for RsCommonWords {
    fn from(w: CommonWords) -> Self {
        RsCommonWords { words: w.words.into_iter().map(Into::into).collect(), unread: w.unread, newer: w.newer }
    }
}

impl From<RsCommonWords> for CommonWords {
    fn from(w: RsCommonWords) -> Self {
        let mut words = CommonWords::of(w.words.into_iter().map(Into::into).collect());
        (words.unread, words.newer) = (w.unread, w.newer);
        words
    }
}

/// The words of [text] with no reading of their own, for [common_words_read] to be given one.
#[uniffi::export]
pub fn common_words_unread(text: String) -> Vec<String> {
    let asked = RefCell::new(Vec::new());
    CommonWords::parse(&text, &|words| {
        asked.borrow_mut().extend_from_slice(words);
        HashMap::new()
    });
    asked.into_inner()
}

#[uniffi::export]
pub fn common_words_read(text: String, guessed: HashMap<String, String>) -> RsCommonRead {
    let read = CommonWords::parse(&text, &|_| guessed.iter().map(|(w, p)| (w.clone(), Some(p.clone()))).collect());
    let skipped = read.skipped.into_iter();
    let skipped = skipped.map(|s| RsSkipped { line: s.line as u32, text: s.text, problem: s.problem as i32 });
    RsCommonRead { words: read.words.into(), skipped: skipped.collect() }
}

#[uniffi::export]
pub fn common_words_format(words: RsCommonWords) -> String {
    CommonWords::from(words).format()
}

/// The file's text with [mine]'s changes since [base] made to it as it is now, [theirs] ([CustomPhrases::merged]).
#[uniffi::export]
pub fn custom_phrases_merged(base: String, mine: String, theirs: String) -> String {
    let of = |text: &str| CustomPhrases::parse(text);
    CustomPhrases::format(&CustomPhrases::merged(&of(&base), &of(&mine), &of(&theirs)).all())
}

/// [mine]'s changes since [base] laid over [theirs].
#[uniffi::export]
pub fn common_words_merged(base: RsCommonWords, mine: RsCommonWords, theirs: RsCommonWords) -> RsCommonWords {
    CommonWords::merged(&base.into(), &mine.into(), &theirs.into()).into()
}

#[uniffi::export]
pub fn common_words_importing(words: RsCommonWords, file: RsCommonWords) -> RsCommonImported {
    let made = CommonWords::from(words).importing(&file.into());
    RsCommonImported {
        words: made.words.into(),
        added: made.added as u32,
        updated: made.updated as u32,
        full: made.full.into_iter().map(Into::into).collect(),
    }
}

/// What types [word], in full pinyin.
#[uniffi::export]
pub fn common_word_keys(word: RsCommonWord) -> Vec<RsCommonKey> {
    let spell = |id| Some(syllables().spelling(id).to_string());
    let keys = CommonWords::keys(&word.into(), &spell, true, &|_| None);
    keys.into_iter().map(|(kind, key)| RsCommonKey { kind: kind as i32, key }).collect()
}

/// Why a word is none to keep, by its Kotlin enum's place; none where it is one.
#[uniffi::export]
pub fn common_word_problem(text: String, syllables: Option<Vec<i32>>, replacements: Vec<String>) -> Option<i32> {
    CommonWords::problem(&text, syllables.as_deref(), &replacements).map(|p| p as i32)
}

#[uniffi::export]
pub fn common_word_clean(replacements: Vec<String>) -> Vec<String> {
    CommonWords::clean(&replacements)
}

/// [text]'s syllables as [pinyin] spells them, one a character; none where it does not.
#[uniffi::export]
pub fn word_syllables(text: String, pinyin: String) -> Option<Vec<i32>> {
    CommonWords::syllables(&text, &pinyin)
}

/// [ids] as a word's pinyin is written: `ni'hao`.
#[uniffi::export]
pub fn syllables_pinyin(ids: Vec<i32>) -> String {
    spelled(&ids)
}

/// [text] typed in by hand as [pinyin] is read (`WordLists.entry`): its pinyin as [syllables_pinyin] writes it; none if it does not fit.
#[uniffi::export]
pub fn typed_word_pinyin(text: String, pinyin: String) -> Option<String> {
    word_lists::entry(&text, &pinyin).map(|e| spelled(&e.syllables))
}

fn spelled(ids: &[i32]) -> String {
    ids.iter().map(|id| syllables().spelling(*id)).collect::<Vec<_>>().join("'")
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsPhrase {
    pub key: String,
    pub order: i32,
    pub value: String,
}

impl From<Phrase> for RsPhrase {
    fn from(p: Phrase) -> Self {
        RsPhrase { key: p.key, order: p.order, value: p.value }
    }
}

fn phrases(list: Vec<RsPhrase>) -> Vec<Phrase> {
    list.into_iter().map(|p| Phrase { key: p.key, order: p.order, value: p.value }).collect()
}

#[uniffi::export]
pub fn custom_phrases_read(text: String) -> Vec<RsPhrase> {
    CustomPhrases::parse(&text).all().into_iter().map(Into::into).collect()
}

#[uniffi::export]
pub fn custom_phrases_format(list: Vec<RsPhrase>) -> String {
    CustomPhrases::format(&phrases(list))
}

/// [youmo_engine::phrase::ImportedPhrases], and the most a list holds.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsPhrasesImported {
    pub added: Vec<RsPhrase>,
    pub over: i32,
    pub most: i32,
}

/// [text], a file's, over the user's [list].
#[uniffi::export]
pub fn custom_phrases_imported(list: Vec<RsPhrase>, text: String) -> RsPhrasesImported {
    let made = CustomPhrases::imported(&phrases(list), &text);
    let added = made.added.into_iter().map(Into::into).collect();
    RsPhrasesImported { added, over: made.over as i32, most: MAX_PHRASES as i32 }
}

#[uniffi::export]
pub fn custom_phrase_key_typed(typed: String) -> String {
    CustomPhrases::key_typed(&typed)
}

#[uniffi::export]
pub fn custom_phrase_order_typed(typed: String) -> i32 {
    CustomPhrases::order_typed(&typed)
}

/// 生僻字屏蔽's choice, its groups by [Level]'s names.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsRareChoice {
    pub on: bool,
    pub groups: Vec<String>,
    pub allow: Vec<i32>,
    pub block: Vec<i32>,
    pub other_groups: Vec<String>,
    pub other_lines: Vec<String>,
    pub newer: bool,
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum RsRareChange {
    On { on: bool },
    Group { level: String, held: bool },
    One { code_point: i32, held: bool },
    Reset,
}

impl From<RareChoice> for RsRareChoice {
    fn from(c: RareChoice) -> Self {
        RsRareChoice {
            on: c.on,
            groups: c.groups.iter().map(|l| l.name().to_string()).collect(),
            allow: c.allow.into_iter().collect(),
            block: c.block.into_iter().collect(),
            other_groups: c.other_groups,
            other_lines: c.other_lines,
            newer: c.newer,
        }
    }
}

impl From<RsRareChoice> for RareChoice {
    fn from(c: RsRareChoice) -> Self {
        RareChoice {
            on: c.on,
            groups: c.groups.iter().filter_map(|g| Level::named(g)).collect(),
            allow: c.allow.into_iter().collect(),
            block: c.block.into_iter().collect(),
            other_groups: c.other_groups,
            other_lines: c.other_lines,
            newer: c.newer,
        }
    }
}

#[uniffi::export]
pub fn rare_choice_read(text: String) -> RsRareChoice {
    RareChoice::parse(&text).into()
}

#[uniffi::export]
pub fn rare_choice_format(choice: RsRareChoice) -> String {
    RareChoice::from(choice).format()
}

/// The levels of the characters: those listed, then what a range is.
#[derive(uniffi::Object)]
pub struct RsCharLevels {
    bytes: youmo_engine::data::Bytes,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsLevelRange {
    pub first: i32,
    pub last: i32,
    pub level: String,
}

#[uniffi::export]
impl RsCharLevels {
    #[uniffi::constructor]
    pub fn open(file: Opened) -> Result<std::sync::Arc<Self>, DictionaryError> {
        let bytes = map_opened(file, "character levels");
        let bytes = bytes.map_err(|e| DictionaryError::Io { reason: format!("character levels: {e}") })?;
        CharLevels::open(&bytes, false).map_err(|e| DictionaryError::Damaged { reason: e.to_string() })?;
        Ok(std::sync::Arc::new(RsCharLevels { bytes }))
    }

    /// The characters listed, rising.
    pub fn chars(&self) -> Vec<i32> {
        self.read().map_or_else(Vec::new, |l| (0..l.size()).map(|i| l.code_point_at(i)).collect())
    }

    /// Each of [chars](Self::chars)' level, by its Kotlin enum's place.
    pub fn levels(&self) -> Vec<u8> {
        self.read().map_or_else(Vec::new, |l| (0..l.size()).map(|i| l.level_at(i).ordinal() as u8).collect())
    }

    /// What a character not listed is.
    pub fn ranges(&self) -> Vec<RsLevelRange> {
        let range = |(first, last): (u32, u32), level: Level| RsLevelRange {
            first: first as i32,
            last: last as i32,
            level: level.name().into(),
        };
        let out = CharLevels::OUT_RANGES.into_iter().map(|r| range(r, Level::Out));
        out.chain([range(CharLevels::EXT_RANGE, Level::Ext)]).collect()
    }

    /// [choice] with [changes] applied in turn; an error for one a later version wrote.
    pub fn changed(&self, choice: RsRareChoice, changes: Vec<RsRareChange>) -> Result<RsRareChoice, DictionaryError> {
        let levels = self.table()?;
        let change = |c: RsRareChange| match c {
            RsRareChange::On { on } => Some(Change::On(on)),
            RsRareChange::Group { level, held } => Level::named(&level).map(|l| Change::Group(l, held)),
            RsRareChange::One { code_point, held } => Some(Change::One(code_point, held)),
            RsRareChange::Reset => Some(Change::Reset),
        };
        let changes: Vec<Change> = changes.into_iter().filter_map(change).collect();
        let made = RareChoice::from(choice).with(&changes, &levels);
        made.map(Into::into).map_err(|reason| DictionaryError::Damaged { reason })
    }
}

impl RsCharLevels {
    pub(crate) fn table(&self) -> Result<CharLevels<'_>, DictionaryError> {
        self.read().ok_or_else(|| DictionaryError::Damaged { reason: "character levels".into() })
    }

    fn read(&self) -> Option<CharLevels<'_>> {
        CharLevels::open(&self.bytes, false).ok()
    }
}

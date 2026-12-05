// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The read-only data the input methods share (`EngineAssets.kt`): pinyin's data, word index and latin words, English's
//! data and the strokes, which the owner makes and hands in since the sessions borrow them for as long, and the
//! optional files read through [Blobs] at first need, each falling back to none with the error told once.

use super::latin_sync::UserLatin;
pub use crate::data::Bytes;

/// Maps the merged dictionaries' files for as long as the engines' data lives: each mapped is kept, as a remade user
/// model may still read an earlier one.
pub trait MergedFiles {
    /// The file at [path] now: the app makes it again under the same name, so an earlier mapping is handed back only
    /// for that same file. Bytes, not a slice: a table's index of the file is built on another thread from a handle
    /// of its own.
    fn map(&self, path: &str) -> io::Result<&Bytes>;
}

/// A [MergedFiles]' mappings, appended only, so a reference handed out lives as long as this: each with what tells
/// its file from another under the same path.
pub struct Mappings<K> {
    first: OnceCell<Box<Mapping<K>>>,
}

struct Mapping<K> {
    key: K,
    bytes: Bytes,
    next: OnceCell<Box<Mapping<K>>>,
}

impl<K> Default for Mappings<K> {
    fn default() -> Self {
        Mappings { first: OnceCell::new() }
    }
}

impl<K> Mappings<K> {
    /// The first kept that [same] takes, else [mapped] appended.
    pub fn get_or_add(
        &self,
        same: impl Fn(&K, &Bytes) -> bool,
        mapped: impl FnOnce() -> io::Result<(K, Bytes)>,
    ) -> io::Result<&Bytes> {
        let mut slot = &self.first;
        while let Some(m) = slot.get() {
            if same(&m.key, &m.bytes) {
                return Ok(&m.bytes);
            }
            slot = &m.next;
        }
        let (key, bytes) = mapped()?;
        let m = Box::new(Mapping { key, bytes, next: OnceCell::new() });
        Ok(&slot.get_or_init(|| m).bytes)
    }

    /// How many are kept.
    pub fn len(&self) -> usize {
        std::iter::successors(self.first.get(), |m| m.next.get()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.first.get().is_none()
    }
}
use crate::data::{CharInfo, PinyinData, PinyinDictionary, WordIndex};
use crate::english::EnglishData;
use crate::phrase::{Chaizi, EmojiData, KeyedParts};
use crate::pinyin::{LatinWords, NineKeyLetters, ShuangpinScheme, syllables};
use crate::reading::CandidateReadings;
use crate::stroke::Strokes;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

/// `InputMethodCatalog`'s data names, as the text pack lays them out.
pub mod files {
    pub const PINYIN_DATA: &str = "engine/pinyin.data";
    pub const ENGLISH_DATA: &str = "engine/english.data";
    pub const STROKE_DATA: &str = "engine/stroke.data";
    pub const EMOJI_DATA: &str = "engine/emoji.data";
    pub const CHAIZI_DATA: &str = "engine/chaizi.data";
    pub const CHAR_INFO_DATA: &str = "engine/charinfo.data";
    pub const CHAR_LEVELS_DATA: &str = "engine/charlevels.data";
    pub const SENTENCE_MODEL: &str = "engine/sentence-model.safetensors";
    pub const LARGE_MODEL: &str = "engine/sentence-model-large.safetensors";
}

/// `platform.Blobs`: the app's read-only files by name.
pub trait Blobs {
    fn load(&self, name: &str) -> io::Result<Bytes>;
}

/// Files under a directory, by their names as paths below it: the unpacked text pack.
pub struct DirBlobs(pub PathBuf);

impl Blobs for DirBlobs {
    fn load(&self, name: &str) -> io::Result<Bytes> {
        std::fs::read(self.0.join(name)).map(Bytes::from)
    }
}

/// Named texts in memory: a test's or a dump's made-up files.
#[derive(Default)]
pub struct MemoryBlobs(pub HashMap<String, Vec<u8>>);

impl Blobs for MemoryBlobs {
    fn load(&self, name: &str) -> io::Result<Bytes> {
        self.0
            .get(name)
            .cloned()
            .map(Bytes::from)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, name.to_string()))
    }
}

// a grouped keyboard's tag and its 双拼 scheme's name
type PartsKey = (String, Option<&'static str>);

/// Told an optional file's failure, once.
pub type OnError = Box<dyn Fn(io::Error)>;

// the most readings a part's hint shows
const MAX_READINGS: usize = 3;

/// `EngineAssets`: the pinyin data the owner opened, and the rest read at first need.
pub struct EngineAssets<'d> {
    pub pinyin: &'d PinyinData<'d>,
    pub index: &'d WordIndex<'d, 'd>,
    blobs: &'d dyn Blobs,
    on_error: OnError,
    emoji_shows: Box<dyn Fn(&str) -> bool>,
    text_shows: Box<dyn Fn(&str) -> bool>,
    latin: &'d LatinWords<'d, 'd>,
    english: Option<&'d EnglishData<'d>>,
    user_latin: Option<&'d UserLatin>,
    strokes: Option<&'d Strokes<'d>>,
    char_info: Option<&'d CharInfo<'d>>,
    shelf: Option<super::shelf::Shelf<'d>>,
    emoji: OnceCell<EmojiData>,
    chaizi: OnceCell<Chaizi>,
    char_readings: OnceCell<HashMap<String, String>>,
    readings: OnceCell<CandidateReadings<'d>>,
    char_levels: OnceCell<Option<Bytes>>,
    models: Option<&'d crate::rerank::SentenceModel<'d>>,
    large: Option<&'d crate::rerank::SentenceModel<'d>>,
    emoji_shown: RefCell<HashMap<String, bool>>,
    drawn: RefCell<HashMap<String, bool>>,
    keyed_parts: RefCell<HashMap<PartsKey, Rc<KeyedParts<'static>>>>,
    reads_ahead: bool,
    merged_files: Option<&'d dyn MergedFiles>,
    // voice's copy of each character's readings, made at the first homophones
    voice_chars: OnceCell<Arc<crate::voice::homophones::CharTable>>,
    /// `simplified`: traditional to simplified as learning reads it, set by the engine's start.
    pub simplified: Rc<super::factory::Simplified>,
    // the rerankers made reading ahead, while a session keeps them
    reading_ahead: RefCell<Vec<std::rc::Weak<RefCell<crate::rerank::Reading<'d, 'd>>>>>,
}

impl<'d> EngineAssets<'d> {
    pub fn new(
        pinyin: &'d PinyinData<'d>,
        index: &'d WordIndex<'d, 'd>,
        latin: &'d LatinWords<'d, 'd>,
        blobs: &'d dyn Blobs,
        on_error: OnError,
    ) -> Self {
        EngineAssets {
            pinyin,
            index,
            latin,
            english: None,
            user_latin: None,
            strokes: None,
            char_info: None,
            shelf: None,
            blobs,
            on_error,
            emoji_shows: Box::new(|_| true),
            text_shows: Box::new(|_| true),
            emoji: OnceCell::new(),
            chaizi: OnceCell::new(),
            char_readings: OnceCell::new(),
            readings: OnceCell::new(),
            char_levels: OnceCell::new(),
            models: None,
            large: None,
            emoji_shown: RefCell::default(),
            drawn: RefCell::default(),
            keyed_parts: RefCell::default(),
            reads_ahead: false,
            merged_files: None,
            voice_chars: OnceCell::new(),
            simplified: Rc::default(),
            reading_ahead: RefCell::default(),
        }
    }

    /// `contextReads`: a prewarm after a commit leaves the reading to the owner's [EngineAssets::read_ahead] between
    /// keys, rather than holding the key that committed.
    pub fn with_reads_ahead(mut self, on: bool) -> Self {
        self.reads_ahead = on;
        self
    }

    /// Reads ahead what the rerankers' last prewarms asked, till [stop] says so between steps; whether some is left.
    pub fn read_ahead(&self, stop: &mut dyn FnMut() -> bool) -> bool {
        let live: Vec<_> = {
            let mut readings = self.reading_ahead.borrow_mut();
            readings.retain(|r| r.strong_count() > 0);
            readings.iter().filter_map(std::rc::Weak::upgrade).collect()
        };
        live.iter().any(|r| r.borrow_mut().read_ahead(stop))
    }

    /// `stopReading`: nothing left to read ahead.
    pub fn stop_reading(&self) {
        for r in self.reading_ahead.borrow().iter().filter_map(std::rc::Weak::upgrade) {
            r.borrow_mut().stop_reading();
        }
    }

    // a reranker over [model], reading ahead where the owner does
    fn reranker(&self, model: &'d crate::rerank::SentenceModel<'d>) -> crate::rerank::Reranker<'d, 'd> {
        use crate::rerank::Reranker;
        use crate::rerank::reranker::{LIMIT, WEIGHT};
        if !self.reads_ahead {
            return Reranker::new(model, WEIGHT, LIMIT);
        }
        let (r, reading) = Reranker::ahead(model, WEIGHT, LIMIT);
        self.reading_ahead.borrow_mut().push(reading);
        r
    }

    /// The phone's fonts: emoji and rare characters it cannot draw are no candidates.
    pub fn with_shows(mut self, emoji: Box<dyn Fn(&str) -> bool>, text: Box<dyn Fn(&str) -> bool>) -> Self {
        self.emoji_shows = emoji;
        self.text_shows = text;
        self
    }

    /// `englishData`: opened by the owner (English's data outlives the engine); None: English offers what is typed.
    pub fn with_english(mut self, english: Option<&'d EnglishData<'d>>) -> Self {
        self.english = english;
        self
    }

    /// The sentence models (`engine/sentence-model.safetensors`, `-large`), read by the owner as the data is.
    pub fn with_models(
        mut self,
        small: Option<&'d crate::rerank::SentenceModel<'d>>,
        large: Option<&'d crate::rerank::SentenceModel<'d>>,
    ) -> Self {
        self.models = small;
        self.large = large;
        self
    }

    /// `picker`: none at low or without the small model; at medium the small one; at high the small one, the large
    /// deciding where the small is unsure (by the nine keys' gate where [nine_keys]).
    pub fn picker(
        &self,
        level: super::settings::ModelLevel,
        nine_keys: bool,
    ) -> Option<Box<dyn crate::rerank::SentencePicker + 'd>> {
        use super::settings::ModelLevel;
        use crate::rerank::GatedPicker;
        let model = self.models?;
        if level == ModelLevel::Low {
            return None;
        }
        let small = self.reranker(model);
        match level {
            ModelLevel::Low => None,
            ModelLevel::Medium => Some(Box::new(small)),
            ModelLevel::High => {
                let large = self.large.map(|m| self.reranker(m));
                Some(Box::new(GatedPicker::of(small, large, nine_keys)))
            }
        }
    }

    pub fn english(&self) -> Option<&'d EnglishData<'d>> {
        self.english
    }

    /// `strokes()`: `stroke.data` opened by the owner, characters scored by the word model; None: no 笔画查字.
    pub fn with_strokes(mut self, strokes: Option<&'d Strokes<'d>>) -> Self {
        self.strokes = strokes;
        self
    }

    pub fn strokes(&self) -> Option<&'d Strokes<'d>> {
        self.strokes
    }

    /// `charInfo`: `charinfo.data` opened by the owner; None: no mainland stroke orders known.
    pub fn with_char_info(mut self, char_info: Option<&'d CharInfo<'d>>) -> Self {
        self.char_info = char_info;
        self
    }

    pub fn char_info(&self) -> Option<&'d CharInfo<'d>> {
        self.char_info
    }

    /// The tables, 笔画's index and words and the model's words, kept by the owner; None: no table nor 笔画 session.
    pub fn with_shelf(mut self, shelf: Option<super::shelf::Shelf<'d>>) -> Self {
        self.shelf = shelf;
        self
    }

    /// Voice's copy of each character's readings ([`crate::voice::homophones::char_table`]), made once.
    pub fn voice_chars(&self) -> Arc<crate::voice::homophones::CharTable> {
        self.voice_chars.get_or_init(|| Arc::new(crate::voice::homophones::char_table(self.pinyin))).clone()
    }

    /// Where the merged dictionaries the additions name are mapped; None: none opens.
    pub fn with_merged_files(mut self, files: Option<&'d dyn MergedFiles>) -> Self {
        self.merged_files = files;
        self
    }

    pub fn merged_files(&self) -> Option<&'d dyn MergedFiles> {
        self.merged_files
    }

    pub fn blobs(&self) -> &'d dyn Blobs {
        self.blobs
    }

    pub fn shelf(&self) -> Option<&super::shelf::Shelf<'d>> {
        self.shelf.as_ref()
    }

    pub fn dictionary(&self) -> &'d PinyinDictionary<'d> {
        &self.pinyin.dictionary
    }

    /// `latinWords`.
    pub fn latin_words(&self) -> &'d LatinWords<'d, 'd> {
        self.latin
    }

    /// English's learned words as 中英混输 spells them, kept by the owner ([UserLatin]); None: not spelled.
    pub fn with_user_latin(mut self, words: &'d UserLatin) -> Self {
        self.user_latin = Some(words);
        self
    }

    pub fn user_latin(&self) -> Option<&'d UserLatin> {
        self.user_latin
    }

    /// Tells the owner of a file that could not be read.
    pub(super) fn tell(&self, e: io::Error) {
        (self.on_error)(e)
    }

    // `readOr`: [read], or [fallback] with the error told
    fn read_or<T>(&self, name: &str, message: &str, fallback: T, read: impl FnOnce(&str) -> T) -> T {
        match self.blobs.load(name) {
            Ok(bytes) => read(&String::from_utf8_lossy(&bytes)),
            Err(e) => {
                (self.on_error)(io::Error::new(e.kind(), format!("cannot read {name}: {message}")));
                fallback
            }
        }
    }

    fn emoji(&self) -> &EmojiData {
        self.emoji
            .get_or_init(|| self.read_or(files::EMOJI_DATA, "no emoji candidates", EmojiData::empty(), EmojiData::read))
    }

    /// `emojiOf`: leaving out those the phone cannot draw.
    pub fn emoji_of(&self, word: &str) -> Vec<String> {
        let mut shown = self.emoji_shown.borrow_mut();
        let all = self.emoji().of(word);
        all.iter().filter(|e| *shown.entry((*e).clone()).or_insert_with(|| (self.emoji_shows)(e))).cloned().collect()
    }

    fn chaizi(&self) -> &Chaizi {
        self.chaizi.get_or_init(|| {
            self.read_or(files::CHAIZI_DATA, "no characters by their parts", Chaizi::empty(), Chaizi::read)
        })
    }

    fn shows(&self, text: &str) -> bool {
        *self.drawn.borrow_mut().entry(text.to_string()).or_insert_with(|| (self.text_shows)(text))
    }

    /// `chaiziOf`: leaving out those the phone cannot draw, each with its reading hint.
    pub fn chaizi_of(&self, letters: &str) -> Vec<(String, String)> {
        let found = self.chaizi().of(letters).to_vec();
        found.into_iter().filter(|c| self.shows(c)).map(|c| (c.clone(), self.char_reading(&c))).collect()
    }

    /// `keyedParts`: a grouped keyboard's 拆字 table, by its tag and 双拼 scheme, built at first need.
    /// `chaiziChars`: every character the parts give.
    pub fn chaizi_chars(&self) -> Vec<String> {
        self.chaizi().spellings().values().flatten().cloned().collect()
    }

    pub fn keyed_parts(
        &self,
        letters: &NineKeyLetters,
        scheme: Option<&'static ShuangpinScheme>,
    ) -> Rc<KeyedParts<'static>> {
        let key = (letters.tag(), scheme.map(scheme_name));
        if let Some(p) = self.keyed_parts.borrow().get(&key) {
            return p.clone();
        }
        let weights = KeyedParts::weights(self.pinyin);
        let weight = |c: &str| weights.get(c).copied().unwrap_or(f32::NEG_INFINITY);
        let made = Rc::new(KeyedParts::of(self.chaizi(), letters, scheme, &weight));
        self.keyed_parts.borrow_mut().insert(key, made.clone());
        made
    }

    /// `shownParts`: [found] leaving out those the phone cannot draw, at most [KeyedParts::MAX], with their hints.
    pub fn shown_parts(&self, found: Vec<String>) -> Vec<(String, String)> {
        found
            .into_iter()
            .filter(|c| self.shows(c))
            .take(KeyedParts::MAX)
            .map(|c| (c.clone(), self.char_reading(&c)))
            .collect()
    }

    /// `charReading`: a character's readings, likeliest first, `/` between, for part hints.
    pub fn char_reading(&self, c: &str) -> String {
        self.char_readings.get_or_init(|| char_readings(self.pinyin)).get(c).cloned().unwrap_or_default()
    }

    /// `candidateReadings`, the factory's: made at first ask.
    /// `charLevels`: 生僻字屏蔽's groups; None (told once) if unreadable, which turns blocking off rather than guess.
    pub fn char_levels(&self) -> Option<crate::data::CharLevels<'_>> {
        let bytes = self.char_levels.get_or_init(|| {
            let read = self.blobs.load(files::CHAR_LEVELS_DATA).and_then(|b| {
                crate::data::CharLevels::open(&b, false)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
                Ok(b)
            });
            read.map_err(|e| {
                let message = format!("cannot read {}: 生僻字屏蔽 off: {e}", files::CHAR_LEVELS_DATA);
                (self.on_error)(io::Error::new(e.kind(), message))
            })
            .ok()
        });
        bytes.as_deref().and_then(|b| crate::data::CharLevels::open(b, false).ok())
    }

    pub fn candidate_readings(&self) -> &CandidateReadings<'d> {
        let (data, index) = (self.pinyin, self.index);
        self.readings.get_or_init(|| {
            let simplified = self.simplified.clone();
            let simplify =
                Box::new(move |t: &str| crate::text::lossy(&simplified.get().simplify(&crate::text::u16s(t))));
            CandidateReadings::new(data, index, &data.tones, simplify)
        })
    }
}

fn scheme_name(s: &'static ShuangpinScheme) -> &'static str {
    ["ZIRANMA", "MICROSOFT", "XIAOHE", "SHOUDAO", "LUAN17"]
        .into_iter()
        .find(|n| ShuangpinScheme::named(n).is_some_and(|k| std::ptr::eq(k, s)))
        .unwrap_or("")
}

// `charReadings`: single characters' readings by weight, likeliest first (stable among equals), at most three
fn char_readings(data: &PinyinData) -> HashMap<String, String> {
    let (dictionary, vocabulary) = (&data.dictionary, &data.vocabulary);
    let mut readings: HashMap<String, Vec<(f32, &'static str)>> = HashMap::new();
    let first = dictionary.first_child(PinyinDictionary::ROOT);
    for node in first..first + dictionary.child_count(PinyinDictionary::ROOT) {
        for i in 0..dictionary.word_count(node) {
            let word = dictionary.word(node, i);
            if vocabulary.length(word as usize) != 1 {
                continue;
            }
            readings
                .entry(vocabulary.word(word as usize))
                .or_default()
                .push((dictionary.weight(node, i), syllables().spelling(dictionary.syllable(node))));
        }
    }
    readings
        .into_iter()
        .map(|(c, mut r)| {
            r.sort_by(|a, b| crate::phrase::java_compare(b.0, a.0));
            let mut seen: Vec<&str> = Vec::new();
            for (_, s) in r {
                if !seen.contains(&s) {
                    seen.push(s);
                }
            }
            seen.truncate(MAX_READINGS);
            (c, seen.join("/"))
        })
        .collect()
}

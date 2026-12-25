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
use crate::data::{CharInfo, PinyinData, PinyinDictionary, Vocabulary, WordIndex};
use crate::english::EnglishData;
use crate::phrase::{Chaizi, EmojiData, KeyedParts};
use crate::pinyin::{LatinWords, NineKeyLetters, ShuangpinScheme, syllables};
use crate::platform::UserFiles;
use crate::reading::CandidateReadings;
use crate::stroke::Strokes;
use crate::stroke::aux_code::{AuxFile, AuxScheme, AuxTable};
use std::cell::{Cell, OnceCell, RefCell};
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
    /// 笔画's words ready ranked ([`WordFile`](crate::stroke::word_file::WordFile)); older text packs have none.
    pub const STROKE_WORDS: &str = "engine/table/stroke-words.data";
    pub const EMOJI_DATA: &str = "engine/emoji.data";
    pub const CHAIZI_DATA: &str = "engine/chaizi.data";
    pub const AUX_CODE_DATA: &str = crate::stroke::aux_code::BUILT_IN;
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
type PartsKey = (String, Vec<u16>, Option<*const ShuangpinScheme>);

// two keyboards may group alike, each on codes of its own
fn parts_key(letters: &NineKeyLetters, scheme: Option<&'static ShuangpinScheme>) -> PartsKey {
    (letters.tag(), letters.codes.clone(), scheme.map(std::ptr::from_ref))
}

/// Told an optional file's failure, once.
pub type OnError = Box<dyn Fn(io::Error)>;

// the most readings a part's hint shows
const MAX_READINGS: usize = 3;

/// A file the owner opens at its first ask and keeps, as Kotlin's `by lazy`: none where missing or unreadable.
pub struct Lazy<'d, T> {
    open: Box<dyn Fn() -> Option<&'d T> + 'd>,
    got: OnceCell<Option<&'d T>>,
}

impl<'d, T> Lazy<'d, T> {
    pub fn new(open: impl Fn() -> Option<&'d T> + 'd) -> Rc<Self> {
        Rc::new(Lazy { open: Box::new(open), got: OnceCell::new() })
    }

    /// One the owner opened already, or none.
    pub fn of(value: Option<&'d T>) -> Rc<Self> {
        Rc::new(Lazy { open: Box::new(|| None), got: OnceCell::from(value) })
    }

    /// Opened now if not yet.
    pub fn get(&self) -> Option<&'d T> {
        *self.got.get_or_init(|| (self.open)())
    }

    /// Without opening: none if not yet asked or not there.
    pub fn opened(&self) -> Option<&'d T> {
        self.got.get().copied().flatten()
    }

    pub fn asked(&self) -> bool {
        self.got.get().is_some()
    }
}

// a piece of [EngineAssets::warm_up]
enum Warm<'d> {
    Index,
    Small,
    Large,
    Strokes(&'d Strokes<'d>),
    StrokeWords(Rc<crate::stroke::StrokeWords<'d, 'd>>),
    English(&'d EnglishData<'d>),
    Chaizi,
    KeyedParts(NineKeyLetters, Option<&'static ShuangpinScheme>),
}

type Readings<'d> = Rc<RefCell<Vec<std::rc::Weak<RefCell<crate::rerank::Reading<'d, 'd>>>>>>;

// a reranker over [model], reading ahead where the owner does
fn reranker_of<'d>(
    model: &'d crate::rerank::SentenceModel<'d>,
    reads_ahead: bool,
    readings: &Readings<'d>,
) -> crate::rerank::Reranker<'d, 'd> {
    use crate::rerank::Reranker;
    use crate::rerank::reranker::{LIMIT, WEIGHT};
    if !reads_ahead {
        return Reranker::new(model, WEIGHT, LIMIT);
    }
    let (r, reading) = Reranker::ahead(model, WEIGHT, LIMIT);
    readings.borrow_mut().push(reading);
    r
}

// `LargeHandle`: the large model's reranker, made where it was read already, else at the first pick it decides
struct LargeAtNeed<'d> {
    model: Rc<Lazy<'d, crate::rerank::SentenceModel<'d>>>,
    reads_ahead: bool,
    readings: Readings<'d>,
    made: Option<Option<crate::rerank::Reranker<'d, 'd>>>,
}

impl<'d> crate::rerank::LargeHandle for LargeAtNeed<'d> {
    fn get(&mut self) -> Option<&mut dyn crate::rerank::SentencePicker> {
        let (model, ahead, readings) = (&self.model, self.reads_ahead, &self.readings);
        let made = self.made.get_or_insert_with(|| model.get().map(|m| reranker_of(m, ahead, readings)));
        made.as_mut().map(|p| p as &mut dyn crate::rerank::SentencePicker)
    }

    fn loaded(&mut self) -> Option<&mut dyn crate::rerank::SentencePicker> {
        self.made.as_mut().and_then(Option::as_mut).map(|p| p as &mut dyn crate::rerank::SentencePicker)
    }
}

/// `EngineAssets`: the pinyin data the owner opened, and the rest read at first need.
pub struct EngineAssets<'d> {
    pub pinyin: &'d PinyinData<'d>,
    pub index: &'d WordIndex<'d, 'd>,
    blobs: &'d dyn Blobs,
    on_error: OnError,
    emoji_shows: Box<dyn Fn(&str) -> bool>,
    text_shows: Box<dyn Fn(&str) -> bool>,
    latin: &'d LatinWords<'d, 'd>,
    english: Rc<Lazy<'d, EnglishData<'d>>>,
    user_latin: Option<&'d UserLatin>,
    strokes: Option<&'d Strokes<'d>>,
    // 笔画's order warmed only once its input method was in a field, as Kotlin's `wantStrokes`
    strokes_wanted: Cell<bool>,
    char_info: Rc<Lazy<'d, CharInfo<'d>>>,
    shelf: Option<super::shelf::Shelf<'d>>,
    emoji: OnceCell<EmojiData>,
    chaizi: OnceCell<Chaizi>,
    aux_code: RefCell<Option<(AuxScheme, Option<Rc<AuxTable>>)>>,
    aux_imported: RefCell<AuxFile>,
    char_readings: OnceCell<PartReadings>,
    readings: OnceCell<CandidateReadings<'d>>,
    char_levels: OnceCell<Option<Bytes>>,
    models: Rc<Lazy<'d, crate::rerank::SentenceModel<'d>>>,
    large: Rc<Lazy<'d, crate::rerank::SentenceModel<'d>>>,
    emoji_shown: RefCell<HashMap<String, bool>>,
    drawn: RefCell<HashMap<String, bool>>,
    keyed_parts: RefCell<HashMap<PartsKey, Rc<KeyedParts<'static>>>>,
    // the grouped keyboard typed on, whose 拆字 table is warmed
    parts_wanted: RefCell<Option<(NineKeyLetters, Option<&'static ShuangpinScheme>)>>,
    reads_ahead: bool,
    merged_files: Option<&'d dyn MergedFiles>,
    // voice's copy of each character's readings, made at the first homophones
    voice_chars: OnceCell<Arc<crate::voice::homophones::CharTable>>,
    /// `simplified`: traditional to simplified as learning reads it, set by the engine's start.
    pub simplified: Rc<super::factory::Simplified>,
    // the rerankers made reading ahead, while a session keeps them
    reading_ahead: Readings<'d>,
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
            english: Lazy::of(None),
            user_latin: None,
            strokes: None,
            strokes_wanted: Cell::new(false),
            char_info: Lazy::of(None),
            shelf: None,
            blobs,
            on_error,
            emoji_shows: Box::new(|_| true),
            text_shows: Box::new(|_| true),
            emoji: OnceCell::new(),
            chaizi: OnceCell::new(),
            aux_code: RefCell::new(None),
            aux_imported: RefCell::default(),
            char_readings: OnceCell::new(),
            readings: OnceCell::new(),
            char_levels: OnceCell::new(),
            models: Lazy::of(None),
            large: Lazy::of(None),
            emoji_shown: RefCell::default(),
            drawn: RefCell::default(),
            keyed_parts: RefCell::default(),
            parts_wanted: RefCell::default(),
            reads_ahead: false,
            merged_files: None,
            voice_chars: OnceCell::new(),
            simplified: Rc::default(),
            reading_ahead: Rc::default(),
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

    /// The phone's fonts: emoji and rare characters it cannot draw are no candidates.
    pub fn with_shows(mut self, emoji: Box<dyn Fn(&str) -> bool>, text: Box<dyn Fn(&str) -> bool>) -> Self {
        self.emoji_shows = emoji;
        self.text_shows = text;
        self
    }

    /// `englishData`: opened by the owner at the first ask (English's data outlives the engine); None: English
    /// offers what is typed.
    pub fn with_english(mut self, english: Rc<Lazy<'d, EnglishData<'d>>>) -> Self {
        self.english = english;
        self
    }

    /// The sentence models (`engine/sentence-model.safetensors`, `-large`), read by the owner at the first ask.
    pub fn with_models(
        mut self,
        small: Rc<Lazy<'d, crate::rerank::SentenceModel<'d>>>,
        large: Rc<Lazy<'d, crate::rerank::SentenceModel<'d>>>,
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
        // as Kotlin's: no model read below medium, the large one not till high asks it
        if level == ModelLevel::Low {
            return None;
        }
        let model = self.models.get()?;
        let small = reranker_of(model, self.reads_ahead, &self.reading_ahead);
        match level {
            ModelLevel::Low => None,
            ModelLevel::Medium => Some(Box::new(small)),
            ModelLevel::High => {
                let large = LargeAtNeed {
                    made: self.large.opened().map(|m| Some(reranker_of(m, self.reads_ahead, &self.reading_ahead))),
                    model: self.large.clone(),
                    reads_ahead: self.reads_ahead,
                    readings: self.reading_ahead.clone(),
                };
                Some(Box::new(GatedPicker::of(small, large, nine_keys)))
            }
        }
    }

    /// Opened now if not yet.
    pub fn english(&self) -> Option<&'d EnglishData<'d>> {
        self.english.get()
    }

    /// `wantStrokes`: 笔画 was in a field, so [warm_up] makes its order.
    pub fn want_strokes(&self) {
        self.strokes_wanted.set(true);
    }

    /// `dropStrokes`: another input method types; 笔画's ranks and word buckets let go, the table's order kept.
    pub fn drop_strokes(&self) {
        self.strokes_wanted.set(false);
        if let Some(s) = &self.shelf {
            s.drop_strokes();
        }
    }

    /// `strokes()`: `stroke.data` opened by the owner, characters scored by the word model; None: no 笔画查字.
    pub fn with_strokes(mut self, strokes: Option<&'d Strokes<'d>>) -> Self {
        self.strokes = strokes;
        self
    }

    pub fn strokes(&self) -> Option<&'d Strokes<'d>> {
        self.strokes
    }

    /// `warmUp`: one piece of what the next keys would otherwise make, as Kotlin's warm-ups after a field starts:
    /// the word index, the sentence models [level] runs, 笔画's order once it was in a field, English's keys and
    /// index once its data was asked, the grouped keyboard's 拆字 table; whether some is left.
    pub fn warm_up(&self, level: super::settings::ModelLevel) -> bool {
        match self.next_warm_up(level) {
            Some(Warm::Index) => self.index.warm_up(),
            Some(Warm::Small) => drop(self.models.get()),
            Some(Warm::Large) => drop(self.large.get()),
            Some(Warm::Strokes(s)) => s.warm_up(),
            Some(Warm::StrokeWords(w)) => _ = w.warm_up_some(),
            Some(Warm::English(e)) => e.warm_up(),
            Some(Warm::Chaizi) => _ = self.chaizi(),
            Some(Warm::KeyedParts(letters, scheme)) => _ = self.keyed_parts(&letters, scheme),
            None => return false,
        }
        self.next_warm_up(level).is_some()
    }

    fn next_warm_up(&self, level: super::settings::ModelLevel) -> Option<Warm<'d>> {
        use super::settings::ModelLevel;
        if !self.index.is_made() {
            return Some(Warm::Index);
        }
        if level >= ModelLevel::Medium && !self.models.asked() {
            return Some(Warm::Small);
        }
        if level == ModelLevel::High && self.models.opened().is_some() && !self.large.asked() {
            return Some(Warm::Large);
        }
        if let Some(s) = self.strokes.filter(|s| self.strokes_wanted.get() && !s.is_made()) {
            return Some(Warm::Strokes(s));
        }
        if self.strokes_wanted.get()
            && let Some(w) = self.shelf.as_ref().and_then(|s| s.stroke_words()).filter(|w| !w.is_built())
        {
            return Some(Warm::StrokeWords(w));
        }
        if let Some(e) = self.english.opened().filter(|e| !e.is_warm()) {
            return Some(Warm::English(e));
        }
        let (letters, scheme) = self.parts_wanted.borrow().clone()?;
        if self.keyed_parts.borrow().contains_key(&parts_key(&letters, scheme)) {
            return None;
        }
        Some(if self.chaizi.get().is_none() { Warm::Chaizi } else { Warm::KeyedParts(letters, scheme) })
    }

    /// `charInfo`: `charinfo.data` opened by the owner at the first ask; None: no character cards.
    pub fn with_char_info(mut self, char_info: Rc<Lazy<'d, CharInfo<'d>>>) -> Self {
        self.char_info = char_info;
        self
    }

    /// Opened now if not yet.
    pub fn char_info(&self) -> Option<&'d CharInfo<'d>> {
        self.char_info.get()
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
    fn read_or<T>(&self, name: &str, message: &str, fallback: T, read: impl FnOnce(Bytes) -> T) -> T {
        match self.blobs.load(name) {
            Ok(bytes) => read(bytes),
            Err(e) => {
                (self.on_error)(io::Error::new(e.kind(), format!("cannot read {name}: {message}")));
                fallback
            }
        }
    }

    fn emoji(&self) -> &EmojiData {
        self.emoji
            .get_or_init(|| self.read_or(files::EMOJI_DATA, "no emoji candidates", EmojiData::empty(), EmojiData::open))
    }

    /// `emojiOf`: leaving out those the phone cannot draw.
    pub fn emoji_of(&self, word: &str) -> Vec<String> {
        let mut shown = self.emoji_shown.borrow_mut();
        let all = self.emoji().of(word);
        all.into_iter().filter(|e| *shown.entry(e.clone()).or_insert_with(|| (self.emoji_shows)(e))).collect()
    }

    /// What the phone's fonts draw is asked again.
    pub fn fonts_told(&self) {
        self.emoji_shown.borrow_mut().clear();
        self.drawn.borrow_mut().clear();
    }

    /// 符号候选: [word]'s symbols the phone can draw.
    pub fn symbols_of(&self, word: &str) -> Vec<String> {
        crate::phrase::Symbols::drawn(word, |c| self.shows(c))
    }

    /// A built-in 辅助码's table, read at first need, the last scheme's kept; None where it does not read, as a scheme
    /// newer than the text pack; any other failure is told.
    pub fn aux_code(&self, scheme: AuxScheme) -> Option<Rc<AuxTable>> {
        if let Some((_, table)) = self.aux_code.borrow().as_ref().filter(|(s, _)| *s == scheme) {
            return table.clone();
        }
        let read = |name: &str| {
            let read = AuxTable::parse(&self.blobs.load(name)?);
            read.map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{e:?}")))
        };
        let table = scheme.file().and_then(|name| match read(name) {
            Ok(r) => Some(Rc::new(r.table)),
            Err(e) if e.kind() == io::ErrorKind::NotFound && scheme != AuxScheme::Ziranma => None,
            Err(e) => {
                (self.on_error)(io::Error::new(e.kind(), format!("cannot read {name}: no aux codes: {e}")));
                None
            }
        });
        *self.aux_code.borrow_mut() = Some((scheme, table.clone()));
        table
    }

    /// The user's imported aux code table in [files], read again where it changed.
    pub fn imported_aux_code(&self, files: &dyn UserFiles) -> Option<Rc<AuxTable>> {
        let file = files.file(crate::stroke::aux_code::IMPORTED);
        let stat = || file.exists().then(|| (file.length(), file.last_modified()));
        self.aux_imported.borrow_mut().now(stat, || file.read().ok())
    }

    fn chaizi(&self) -> &Chaizi {
        self.chaizi.get_or_init(|| {
            self.read_or(files::CHAIZI_DATA, "no characters by their parts", Chaizi::empty(), Chaizi::open)
        })
    }

    fn shows(&self, text: &str) -> bool {
        *self.drawn.borrow_mut().entry(text.to_string()).or_insert_with(|| (self.text_shows)(text))
    }

    /// `chaiziOf`: leaving out those the phone cannot draw, each with its reading hint.
    pub fn chaizi_of(&self, letters: &str) -> Vec<(String, String)> {
        let found = self.chaizi().of(letters);
        found.into_iter().filter(|c| self.shows(c)).map(|c| (c.clone(), self.char_reading(&c))).collect()
    }

    /// `chaiziChars`: every character the parts give.
    pub fn chaizi_chars(&self) -> Vec<String> {
        self.chaizi().spellings().flat_map(|(_, chars)| chars.map(str::to_string)).collect()
    }

    /// A grouped keyboard's 拆字 is on: [warm_up](Self::warm_up) makes its table, tens of ms on a phone at the first U.
    pub fn want_parts(&self, letters: &NineKeyLetters, scheme: Option<&'static ShuangpinScheme>) {
        *self.parts_wanted.borrow_mut() = Some((letters.clone(), scheme));
    }

    /// `keyedParts`: a grouped keyboard's 拆字 table, by its tag and 双拼 scheme, built at first need.
    pub fn keyed_parts(
        &self,
        letters: &NineKeyLetters,
        scheme: Option<&'static ShuangpinScheme>,
    ) -> Rc<KeyedParts<'static>> {
        let key = parts_key(letters, scheme);
        if let Some(p) = self.keyed_parts.borrow().get(&key) {
            return p.clone();
        }
        let weights = KeyedParts::weights(self.pinyin);
        let made = Rc::new(KeyedParts::of(self.chaizi(), letters, scheme, &|c| weights.of(c)));
        // a user's scheme is remade at each edit: its last table goes
        let mut tables = self.keyed_parts.borrow_mut();
        tables.retain(|(_, _, s), _| s.is_none_or(|s| Some(s) == key.2 || ShuangpinScheme::is_built_in(s)));
        tables.insert(key, made.clone());
        made
    }

    #[cfg(test)]
    pub(super) fn parts_made(&self) -> usize {
        self.keyed_parts.borrow().len()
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
        self.char_readings.get_or_init(|| PartReadings::new(self.pinyin)).of(c)
    }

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
        bytes.as_deref().and_then(|b| crate::data::CharLevels::reopen(b).ok())
    }

    /// `candidateReadings`, the factory's: made at first ask.
    pub fn candidate_readings(&self) -> &CandidateReadings<'d> {
        let (data, index) = (self.pinyin, self.index);
        self.readings.get_or_init(|| {
            let simplified = self.simplified.clone();
            let simplify =
                Box::new(move |t: &str| crate::text::lossy(&simplified.get().simplify(&crate::text::u16s(t))));
            let readings = CandidateReadings::new(data, index, &data.tones, simplify);
            match &self.shelf {
                Some(shelf) => readings.with_char_readings(shelf.char_readings_held()),
                None => readings,
            }
        })
    }
}

/// `charReadings`: single characters' readings by weight, likeliest first (stable among equals), at most three. Flat
/// arrays, as a map of strings over the 42,834 characters took several MB of an iOS keyboard's 77 (iPhone 11).
struct PartReadings {
    // sorted code points and each one's syllables, NO_SYLLABLE past its last
    chars: Vec<u32>,
    syllables: Vec<[u16; MAX_READINGS]>,
}

const NO_SYLLABLE: u16 = u16::MAX;

// [word] if it is one character, of one unit or two
fn one_char(vocabulary: &Vocabulary, word: usize) -> Option<char> {
    let units = vocabulary.length(word);
    if units > 2 {
        return None;
    }
    let mut chars = char::decode_utf16((0..units).map(|i| vocabulary.char_at(word, i)));
    match (chars.next(), chars.next()) {
        (Some(c), None) => Some(c.unwrap_or(char::REPLACEMENT_CHARACTER)),
        _ => None,
    }
}

impl PartReadings {
    fn new(data: &PinyinData) -> Self {
        let (dictionary, vocabulary) = (&data.dictionary, &data.vocabulary);
        let first = dictionary.first_child(PinyinDictionary::ROOT);
        let nodes = first..first + dictionary.child_count(PinyinDictionary::ROOT);
        let singles = || {
            nodes.clone().flat_map(|node| (0..dictionary.word_count(node)).map(move |i| (node, i))).filter_map(
                |(node, i)| {
                    let word = dictionary.word(node, i) as usize;
                    one_char(vocabulary, word).map(|c| (c, node, i))
                },
            )
        };
        // counted first: a list grown by doubling leaves its smaller copies' pages in the heap
        let mut all: Vec<(u32, f32, u16)> = Vec::with_capacity(singles().count());
        all.extend(
            singles().map(|(c, node, i)| (c as u32, dictionary.weight(node, i), dictionary.syllable(node) as u16)),
        );
        all.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| crate::phrase::java_compare(b.1, a.1)));
        let runs = || all.chunk_by(|a, b| a.0 == b.0);
        let count = runs().count();
        let (mut chars, mut syllables) = (Vec::with_capacity(count), Vec::with_capacity(count));
        for run in runs() {
            let mut kept = [NO_SYLLABLE; MAX_READINGS];
            let mut n = 0;
            for &(_, _, s) in run {
                if n < MAX_READINGS && !kept[..n].contains(&s) {
                    kept[n] = s;
                    n += 1;
                }
            }
            chars.push(run[0].0);
            syllables.push(kept);
        }
        PartReadings { chars, syllables }
    }

    /// [c]'s readings, `/` between; empty for none.
    fn of(&self, c: &str) -> String {
        let mut chars = c.chars();
        let (Some(one), None) = (chars.next(), chars.next()) else { return String::new() };
        let Ok(at) = self.chars.binary_search(&(one as u32)) else { return String::new() };
        let read = self.syllables[at].iter().take_while(|&&s| s != NO_SYLLABLE);
        read.map(|&s| syllables().spelling(i32::from(s))).collect::<Vec<_>>().join("/")
    }
}

#[cfg(test)]
mod flat_tests {
    use super::*;
    use std::time::Instant;

    // the readings as a map of strings, as the Kotlin builds them
    fn map_of_readings(data: &PinyinData) -> HashMap<String, String> {
        let (dictionary, vocabulary) = (&data.dictionary, &data.vocabulary);
        let mut readings: HashMap<String, Vec<(f32, &'static str)>> = HashMap::new();
        let first = dictionary.first_child(PinyinDictionary::ROOT);
        for node in first..first + dictionary.child_count(PinyinDictionary::ROOT) {
            for i in 0..dictionary.word_count(node) {
                let word = dictionary.word(node, i);
                if one_char(vocabulary, word as usize).is_none() {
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

    fn same_readings(buf: &[u8]) {
        let data = PinyinData::open(buf, true).expect("it opens");
        let at = Instant::now();
        let map = map_of_readings(&data);
        let map_built = at.elapsed();
        let at = Instant::now();
        let flat = PartReadings::new(&data);
        let flat_built = at.elapsed();
        assert_eq!(flat.chars.len(), map.len());
        assert!(map.iter().all(|(c, r)| flat.of(c) == *r), "every character reads the same");
        for c in (0..=char::MAX as u32).filter_map(char::from_u32).map(String::from) {
            assert_eq!(flat.of(&c), map.get(&c).cloned().unwrap_or_default(), "{c}");
        }
        for none in ["", "中国", "a"] {
            assert_eq!(flat.of(none), "", "{none}");
        }
        let keys: Vec<&String> = map.keys().collect();
        let per = |f: &dyn Fn(&str) -> String| {
            let at = Instant::now();
            keys.iter().for_each(|k| drop(std::hint::black_box(f(k))));
            at.elapsed().as_nanos() / keys.len().max(1) as u128
        };
        let (m, f) = (per(&|k| map.get(k).cloned().unwrap_or_default()), per(&|k| flat.of(k)));
        println!("readings of {}: map {map_built:?}, {m} ns each; flat {flat_built:?}, {f} ns each", keys.len());
    }

    #[test]
    fn readings_are_the_maps() {
        for d in ["phrase", "reading", "stroke", "handwriting"] {
            let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(d).join("pinyin.data");
            same_readings(&std::fs::read(file).expect("the fixture"));
        }
    }

    // the same over the app's own data, with the time each lookup takes; `YOUMO_GENERATED=<app/build/generated> cargo
    // test --release -p youmo-engine --lib flat_tests -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_readings_are_the_maps() {
        let dir = PathBuf::from(std::env::var("YOUMO_GENERATED").expect("YOUMO_GENERATED"));
        same_readings(&std::fs::read(dir.join("engine-assets/engine/pinyin.data")).expect("pinyin.data"));
    }
}

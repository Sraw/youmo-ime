// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The few words the engines are typed at over, and the engines made of them.

use crate::char_readings::ReadingSource;
use crate::container::Writer;
use crate::ngram::Ngrams;
use crate::pinyin::PinyinBuilder;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{self, Write};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use youmo_engine::PinyinData;
use youmo_engine::data::{Bytes, CharInfo, CodeTable, WordIndex, code_table_sections as section};
use youmo_engine::english::{EnglishData, text::START};
use youmo_engine::glide::dump::qwerty;
use youmo_engine::learn::clock::LearnClock;
use youmo_engine::learn::control::learning_op::{CandidateAct, LearningOp, LearningResult, OnCandidate};
use youmo_engine::learn::log::{self, LogOptions};
use youmo_engine::learn::records::{FORMAT, Reader};
use youmo_engine::learn::{LearnLog, LearnRecord};
use youmo_engine::pinyin::{LatinWords, NineKeyLetters, syllables};
use youmo_engine::platform::{LogFile, LogOutput, StdFiles, UserFiles};
use youmo_engine::rerank::SentenceModel;
use youmo_engine::runtime::assets::{EngineAssets, Lazy, MemoryBlobs, MergedFiles, files};
use youmo_engine::runtime::factory::NoSeams;
use youmo_engine::runtime::keyboard::{GLIDE, event};
use youmo_engine::runtime::latin_sync::UserLatin;
use youmo_engine::runtime::lexicon::{Additions, MergedRef};
use youmo_engine::runtime::settings::{EngineSettings, TableSettings};
use youmo_engine::runtime::shelf::{Shelf, TABLE_DIR};
use youmo_engine::runtime::upkeep::Start;
use youmo_engine::runtime::{Engines, UserWord, UserWordKind, im};
use youmo_engine::session::{Action, Clock, Context, GlidePath, Offer, Snapshot};
use youmo_engine::stroke::{Strokes, dump::char_score};
use youmo_engine::text::u16s;
use youmo_engine::user::dictionary_compiler::compile;

/// Pinyin's data a word at a time.
pub struct Pinyin(PinyinBuilder, Vec<(String, String)>);

impl Pinyin {
    /// With `<unk>` alone.
    pub fn new() -> Pinyin {
        let mut b = PinyinBuilder::new(&["base".into()]).unwrap();
        b.model.unigram("<unk>", -7.0, 0.0).unwrap();
        Pinyin(b, Vec::new())
    }

    /// [word] scoring [p], read as [reading].
    pub fn word(self, word: &str, p: f32, reading: &str) -> Self {
        self.scored(word, p).read(word, reading, 0.0)
    }

    pub fn scored(mut self, word: &str, p: f32) -> Self {
        self.0.model.unigram(word, p, 0.0).unwrap();
        self
    }

    pub fn read(mut self, word: &str, reading: &str, weight: f32) -> Self {
        self.0.entry(word, ids(reading), weight, 0).unwrap();
        self
    }

    pub fn after(mut self, before: &str, word: &str, p: f32) -> Self {
        self.0.model.ngram(&[before, word], p, 0.0).unwrap();
        self
    }

    pub fn tone(mut self, c: char, syllable: &str, tone: i32) -> Self {
        self.0.char_tone(c as i32, syllables().id(syllable), tone).unwrap();
        self
    }

    /// [tone], and listed as a reading of the character's.
    pub fn listed(mut self, c: char, syllable: &str, tone: i32) -> Self {
        self.0.readings.add(ReadingSource::Mandarin, c as i32, syllables().id(syllable), tone);
        self.tone(c, syllable, tone)
    }

    pub fn with(mut self, f: impl FnOnce(&mut PinyinBuilder)) -> Self {
        f(&mut self.0);
        self
    }

    pub fn meta(mut self, key: &str, value: &str) -> Self {
        self.1.push((key.into(), value.into()));
        self
    }

    pub fn bytes(self) -> Vec<u8> {
        self.0.build(&self.1).unwrap()
    }
}

pub fn ids(reading: &str) -> Vec<i32> {
    reading.split(' ').map(|s| syllables().id(s)).collect()
}

/// 你 and 拟 (ni), 好 (hao), 角色 read jue se and, weighed down, jiao se.
pub fn pinyin() -> Pinyin {
    Pinyin::new()
        .word("你", -2.0, "ni")
        .word("拟", -3.0, "ni")
        .word("好", -2.5, "hao")
        .after("好", "拟", -0.5)
        .tone('你', "ni", 3)
        .tone('拟', "ni", 3)
        .tone('好', "hao", 3)
        .tone('好', "hao", 4)
        .word("角色", -3.0, "jue se")
        .read("角色", "jiao se", -1.0)
        .word("角", -4.0, "jiao")
        .read("角", "jue", 0.0)
        .word("色", -4.0, "se")
        .tone('角', "jue", 2)
        .tone('角', "jiao", 3)
        .tone('色', "se", 4)
        .meta("misread.角色", "jué sè\tjiao'se")
}

/// A code table of [entries] (code, text) on [keys], codes of at most [length].
pub fn table(keys: &str, length: usize, rules: &[(&str, &str)], entries: &[(&str, &str)]) -> Vec<u8> {
    let mut sorted = entries.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    let mut out = Writer::new(CodeTable::KIND, CodeTable::VERSION);
    let mut meta = vec![("header.键码".to_string(), keys.to_string()), ("header.码长".into(), length.to_string())];
    meta.extend(rules.iter().map(|(k, v)| (format!("rule.{k}"), v.to_string())));
    out.meta(section::META, &meta).unwrap();
    out.strings(section::CODE_OFFSETS, section::CODE_CHARS, sorted.iter().map(|e| e.0));
    out.strings(section::TEXT_OFFSETS, section::TEXT_CHARS, sorted.iter().map(|e| e.1));
    out.bytes()
}

/// 五笔's keys, length and two-character rule over [entries].
pub fn wubi(entries: &[(&str, &str)]) -> Vec<u8> {
    table("abcdefghijklmnopqrstuvwxy", 4, &[("e2", "p11+p12+p21+p22")], entries)
}

pub const WUBI86: &[(&str, &str)] = &[
    ("wqiy", "你"),
    ("vbg", "好"),
    ("vbgf", "妤"),
    ("jjad", "日期"),
    ("vava", "七上八下"),
    ("kkkk", "叫"),
    ("kkkk", "员"),
    ("vaaa", "一"),
    ("vaba", "二"),
    ("vaca", "三"),
    ("vada", "四"),
    ("vaea", "五"),
    ("vafa", "六"),
    ("vaga", "七"),
];

// 你's code here is its own, so a lookup's hint tells which version's table gave it
const WUBI98: &[(&str, &str)] = &[("tgj", "年"), ("trny", "我"), ("wqi", "你"), ("kkkk", "叫"), ("kkkk", "员")];

/// Each character's strokes, one order each.
pub fn strokes(orders: &[(&str, &str)]) -> Vec<u8> {
    let longest = orders.iter().map(|o| o.1.len()).max().unwrap();
    let entries: Vec<(&str, &str)> = orders.iter().map(|&(c, order)| (order, c)).collect();
    table("hspnz", longest, &[], &entries)
}

/// English's data of `the`, `you` and [more].
pub fn english(more: &[&str]) -> Vec<u8> {
    let mut m = Ngrams::default();
    for (w, p, b) in [("<unk>", -7.0, 0.0), (START, -9.0, -0.5), ("the", -1.3, 0.0), ("you", -1.8, 0.0)] {
        m.unigram(w, p, b).unwrap();
    }
    for w in more {
        m.unigram(w, -3.0, 0.0).unwrap();
    }
    crate::english::build(&m).unwrap()
}

/// The time learning stamps its records with.
pub struct Now(pub AtomicI64);

pub const DAY: i64 = 86_400_000;
const NOW: i64 = 1_765_000_000_000;

impl LearnClock for Now {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn offset(&self, _: i64) -> i32 {
        8 * 3_600_000
    }
}

/// The merged dictionaries compiled for a world, by path.
#[derive(Default)]
struct Merged(HashMap<String, Bytes>);

impl MergedFiles for Merged {
    fn map(&self, path: &str) -> io::Result<&Bytes> {
        self.0.get(path).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, path.to_string()))
    }
}

/// What the engines are made over; each [run](World::run) is a new start over the same files.
pub struct World {
    pub blobs: MemoryBlobs,
    pub settings: EngineSettings,
    pub files: Option<Arc<dyn UserFiles>>,
    pub additions: Option<Additions>,
    merged: Merged,
    // the tables' indexes of the merged
    indexes: Disk,
    pub now: Arc<Now>,
    pub errors: Arc<Mutex<Vec<String>>>,
    pub start: RefCell<Start>,
    /// English's data opened, in any start.
    pub english_read: Cell<bool>,
    /// The large sentence model opened, in any start.
    pub large_read: Cell<bool>,
}

impl World {
    /// Over [pinyin]'s words, 五笔's two versions, [english]'s, and the strokes of 你 and 好; learning in memory.
    pub fn new() -> World {
        let mut w = World {
            blobs: MemoryBlobs::default(),
            settings: EngineSettings::default(),
            files: None,
            additions: None,
            merged: Merged::default(),
            indexes: Disk::new(),
            now: Arc::new(Now(AtomicI64::new(NOW))),
            errors: Arc::default(),
            start: RefCell::default(),
            english_read: Cell::default(),
            large_read: Cell::default(),
        };
        w.put(files::PINYIN_DATA, pinyin().bytes());
        w.put(files::ENGLISH_DATA, english(&[]));
        w.put(files::STROKE_DATA, strokes(&[("你", "psnpzsn"), ("好", "zphzsh")]));
        // none of a word: there, so that no start tells of a file missing
        w.put(files::EMOJI_DATA, Vec::new());
        w.put(files::CHAIZI_DATA, Vec::new());
        w.put_table("wbx.data", wubi(WUBI86));
        w.put_table("wbx98.data", wubi(WUBI98));
        w
    }

    /// [World::new] with [pinyin]'s data in place of its own.
    pub fn of(pinyin: Pinyin) -> World {
        let mut w = World::new();
        w.put(files::PINYIN_DATA, pinyin.bytes());
        w
    }

    pub fn put(&mut self, name: &str, bytes: Vec<u8>) {
        self.blobs.0.insert(name.into(), bytes);
    }

    pub fn put_table(&mut self, file: &str, bytes: Vec<u8>) {
        self.put(&format!("{TABLE_DIR}/{file}"), bytes);
    }

    /// 五笔 shown, not a code's one candidate committing itself.
    pub fn wubi_shown(mut self) -> World {
        self.settings = wubi_settings(TableSettings { auto_select: Some(false), ..TableSettings::default() });
        self
    }

    pub fn on(mut self, files: Arc<dyn UserFiles>) -> World {
        self.files = Some(files);
        self
    }

    /// The additions of a merged dictionary of [lines], compiled anew under [name].
    pub fn dictionary(&mut self, name: &str, lines: &[&str]) -> Additions {
        let made = compile(&[lines], name, "", &|_, _| false, &[name]).unwrap();
        self.merged.0.insert(name.into(), made.bytes.into());
        Additions {
            dictionaries: name.into(),
            dictionary: Some(MergedRef { path: name.into(), stamp: name.into() }),
            indexes: Some(self.indexes.files()),
            ..Additions::default()
        }
    }

    pub fn told(&self) -> Vec<String> {
        self.errors.lock().unwrap().clone()
    }

    pub fn run<R>(&self, f: impl FnOnce(&mut Engines<'_>) -> R) -> R {
        let bytes = &self.blobs.0;
        let data = PinyinData::open(&bytes[files::PINYIN_DATA], true).unwrap();
        let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
        let latin = LatinWords::of(&data.dictionary);
        let words = Shelf::words_of(&data, &index);
        let english = bytes.get(files::ENGLISH_DATA).map(|b| EnglishData::open(b, true).unwrap());
        let strokes = bytes
            .get(files::STROKE_DATA)
            .map(|b| Strokes::new(CodeTable::open(b, true).unwrap(), char_score(&data, &index)).unwrap());
        let char_info = bytes.get(files::CHAR_INFO_DATA).map(|b| CharInfo::open(b, true).unwrap());
        let model = |name| bytes.get(name).map(|b| SentenceModel::load(b, false).unwrap());
        let (small, large) = (model(files::SENTENCE_MODEL), model(files::LARGE_MODEL));
        let user_latin = UserLatin::default();
        let errors = self.errors.clone();
        let told = move |e: io::Error| errors.lock().unwrap().push(e.to_string());
        let shelf = Shelf::new(&data, &index, &self.blobs, strokes.as_ref(), &words);
        let assets = EngineAssets::new(&data, &index, &latin, &self.blobs, Box::new(told.clone()))
            .with_english(Lazy::new(|| {
                self.english_read.set(true);
                english.as_ref()
            }))
            .with_models(
                Lazy::of(small.as_ref()),
                Lazy::new(|| {
                    self.large_read.set(true);
                    large.as_ref()
                }),
            )
            .with_reads_ahead(true)
            .with_strokes(strokes.as_ref())
            .with_char_info(Lazy::of(char_info.as_ref()))
            .with_user_latin(&user_latin)
            .with_shelf(Some(shelf))
            .with_merged_files(Some(&self.merged));
        let mut engines = Engines::unstarted(
            Rc::new(assets),
            self.files.clone(),
            self.additions.clone(),
            self.now.clone(),
            Clock::shared(),
            Arc::new(told),
            Box::new(NoSeams),
        )
        .started(self.start.take());
        engines.set_settings(self.settings.clone());
        f(&mut engines)
    }
}

pub fn wubi_settings(table: TableSettings) -> EngineSettings {
    EngineSettings { tables: [("Wubi".to_string(), table)].into(), ..EngineSettings::default() }
}

/// What a disk refuses of what is appended to a file.
#[derive(Default)]
pub struct Refusing {
    pub full: AtomicBool,
    pub next: AtomicBool,
    pub opens: AtomicBool,
}

/// A directory of its own for the user's files, its record's writes refused as told.
pub struct Disk {
    pub dir: PathBuf,
    pub refusing: Arc<Refusing>,
}

impl Disk {
    pub fn new() -> Disk {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let n = MADE.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("youmo-runtime-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Disk { dir, refusing: Arc::default() }
    }

    pub fn files(&self) -> Arc<dyn UserFiles> {
        Arc::new(OnDisk { real: Arc::new(StdFiles::new(&self.dir)), refusing: self.refusing.clone() })
    }

    /// The learning record's bytes, to tell a rewrite by.
    pub fn record(&self) -> Vec<u8> {
        std::fs::read(self.dir.join(log::FILE)).unwrap()
    }

    /// The learning record, each record read.
    pub fn records(&self) -> Vec<LearnRecord> {
        let (mut records, mut reader) = (Vec::new(), Reader::new());
        FORMAT.read(&self.record(), &mut |_| {}, None, &mut |kind, fields| {
            records.extend(reader.decode(kind, fields));
            Ok(())
        });
        records
    }

    /// [write] to the record, as an engine before this one did.
    pub fn earlier(&self, write: impl FnOnce(&mut LearnLog)) -> &Disk {
        let file = StdFiles::new(&self.dir).file(log::FILE);
        let now = Arc::new(Now(AtomicI64::new(NOW)));
        let mut log = LearnLog::new(Some(file), now, LogOptions::default());
        log.open();
        write(&mut log);
        log.close();
        self
    }

    /// Words 五笔 had remembered by code, as an older build converted them.
    pub fn remembered(&self, words: &[(&str, &str)]) -> &Disk {
        let row = |&(code, text): &(&str, &str)| LearnRecord::TableWordRow {
            im: u16s(WUBI),
            code: u16s(code),
            text: u16s(text),
            since: 1,
        };
        self.earlier(|l| assert!(l.absorb(&words.iter().map(row).collect::<Vec<_>>())))
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

struct OnDisk<T: ?Sized> {
    real: Arc<T>,
    refusing: Arc<Refusing>,
}

impl UserFiles for OnDisk<StdFiles> {
    fn file(&self, name: &str) -> Arc<dyn LogFile> {
        Arc::new(OnDisk { real: self.real.file(name), refusing: self.refusing.clone() })
    }
    fn dir(&self, name: &str) -> Arc<dyn UserFiles> {
        self.real.dir(name)
    }
    fn exists(&self) -> bool {
        self.real.exists()
    }
    fn mkdirs(&self) -> bool {
        self.real.mkdirs()
    }
    fn files(&self) -> Vec<String> {
        self.real.files()
    }
    fn dirs(&self) -> Vec<String> {
        self.real.dirs()
    }
    fn size(&self) -> u64 {
        self.real.size()
    }
    fn delete(&self) -> bool {
        self.real.delete()
    }
    fn delete_all(&self) -> bool {
        self.real.delete_all()
    }
    fn rename_to(&self, dest: &dyn UserFiles) -> bool {
        self.real.rename_to(dest)
    }
    fn path(&self) -> String {
        self.real.path()
    }
}

impl LogFile for OnDisk<dyn LogFile> {
    fn name(&self) -> String {
        self.real.name()
    }
    fn exists(&self) -> bool {
        self.real.exists()
    }
    fn taken(&self) -> bool {
        self.real.taken()
    }
    fn length(&self) -> u64 {
        self.real.length()
    }
    fn read(&self) -> io::Result<Vec<u8>> {
        self.real.read()
    }
    fn read_prefix(&self, length: usize) -> io::Result<Vec<u8>> {
        self.real.read_prefix(length)
    }
    fn last_modified(&self) -> i64 {
        self.real.last_modified()
    }
    fn set_last_modified(&self, time: i64) -> bool {
        self.real.set_last_modified(time)
    }
    fn create(&self) -> io::Result<Box<dyn LogOutput>> {
        self.real.create()
    }
    fn append(&self) -> io::Result<Box<dyn LogOutput>> {
        if self.refusing.opens.load(Ordering::SeqCst) {
            return Err(io::Error::other("refused"));
        }
        Ok(Box::new(Appended { real: self.real.append()?, refusing: self.refusing.clone() }))
    }
    fn truncate(&self, length: u64) -> io::Result<()> {
        self.real.truncate(length)
    }
    fn rename_to(&self, dest: &dyn LogFile) -> bool {
        self.real.rename_to(dest)
    }
    fn delete(&self) -> bool {
        self.real.delete()
    }
    fn create_new(&self) -> io::Result<bool> {
        self.real.create_new()
    }
    fn mkdirs(&self) {
        self.real.mkdirs()
    }
    fn beside(&self, suffix: &str) -> Arc<dyn LogFile> {
        Arc::new(OnDisk { real: self.real.beside(suffix), refusing: self.refusing.clone() })
    }
    fn path(&self) -> String {
        self.real.path()
    }
}

struct Appended {
    real: Box<dyn LogOutput>,
    refusing: Arc<Refusing>,
}

impl Write for Appended {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.refusing.full.load(Ordering::SeqCst) {
            return Err(io::Error::other("full"));
        }
        if self.refusing.next.swap(false, Ordering::SeqCst) {
            return Err(io::Error::other("refused"));
        }
        self.real.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.real.flush()
    }
}

impl LogOutput for Appended {
    fn sync(&mut self) -> io::Result<()> {
        self.real.sync()
    }
}

pub fn text(t: &[u16]) -> String {
    String::from_utf16_lossy(t)
}

pub fn user_word(text: &str, pinyin: &str, kind: UserWordKind) -> UserWord {
    UserWord::new(u16s(text), u16s(pinyin), kind)
}

/// The candidates a snapshot lists, as text.
pub fn listed(s: &Snapshot) -> Vec<String> {
    s.candidates.iter().map(|t| text(t)).collect()
}

/// The engines' doors as a test types at them.
pub trait Typed {
    fn press(&mut self, im: &str, event: i32, arg: i32) -> Snapshot;
    fn sent(&mut self, im: &str, code: i32, payload: &Action) -> Snapshot;
    fn keys(&mut self, im: &str, keys: &str) -> Snapshot;
    fn codes(&mut self, im: &str, codes: &[i32]) -> Snapshot;
    /// [keys] after a reset: the candidates.
    fn afresh(&mut self, im: &str, keys: &str) -> Vec<String>;
    fn reset(&mut self, im: &str);
    fn listed(&mut self, im: &str) -> Vec<String>;
    fn at(&mut self, im: &str, text: &str) -> i32;
    /// The candidate of that text picked: what is committed.
    fn pick(&mut self, im: &str, text: &str) -> String;
    fn offered(&mut self, im: &str, index: i32, offer: Offer) -> bool;
    fn act(&mut self, im: &str, act: CandidateAct, index: i32, text: &str) -> LearningResult;
    fn before(&mut self, im: &str, text: &str);
    /// [letters] glided over the full keyboard.
    fn glided(&mut self, im: &str, letters: &str) -> Snapshot;
    fn words(&mut self, kind: UserWordKind) -> Vec<String>;
}

impl Typed for Engines<'_> {
    fn press(&mut self, im: &str, event: i32, arg: i32) -> Snapshot {
        self.on_event(im, event, arg, true, None)
    }
    fn sent(&mut self, im: &str, code: i32, payload: &Action) -> Snapshot {
        self.on_event(im, event::CHAR, code, true, Some(payload))
    }
    fn keys(&mut self, im: &str, keys: &str) -> Snapshot {
        keys.chars().map(|c| self.press(im, event::CHAR, c as i32)).last().unwrap()
    }
    fn codes(&mut self, im: &str, codes: &[i32]) -> Snapshot {
        codes.iter().map(|&c| self.press(im, event::CHAR, c)).last().expect("a key")
    }
    fn afresh(&mut self, im: &str, keys: &str) -> Vec<String> {
        self.reset(im);
        self.keys(im, keys);
        self.listed(im)
    }
    fn reset(&mut self, im: &str) {
        self.press(im, event::RESET, 0);
    }
    fn listed(&mut self, im: &str) -> Vec<String> {
        self.candidates(im, 0, 100).iter().map(|c| text(&c.text)).collect()
    }
    fn at(&mut self, im: &str, text: &str) -> i32 {
        let shown = self.listed(im);
        shown.iter().position(|t| t == text).unwrap_or_else(|| panic!("{text} in {shown:?}")) as i32
    }
    fn pick(&mut self, im: &str, t: &str) -> String {
        let i = self.at(im, t);
        text(&self.press(im, event::PICK, i).commit)
    }
    fn offered(&mut self, im: &str, index: i32, offer: Offer) -> bool {
        self.offers(im, index).has(offer)
    }
    fn act(&mut self, im: &str, act: CandidateAct, index: i32, text: &str) -> LearningResult {
        self.apply(Some(im), &LearningOp::OnCandidate(OnCandidate::new(act, index, u16s(text))))
    }
    fn before(&mut self, im: &str, text: &str) {
        self.context(im, &Context::of(u16s(text)), true);
    }
    fn glided(&mut self, im: &str, letters: &str) -> Snapshot {
        let keys = qwerty();
        let centre = |c: char| keys.iter().find(|k| k.0 == c as u16).unwrap().1;
        let path = letters.chars().map(centre).flat_map(|(x, y)| [x, y]).collect();
        let read = self.glide(im, &GlidePath { path, keys: keys.clone(), shift: false, caps_lock: false }).unwrap();
        self.sent(im, GLIDE, &read)
    }
    fn words(&mut self, kind: UserWordKind) -> Vec<String> {
        self.user_words(kind).iter().map(|w| text(&w.text)).collect()
    }
}

pub const PINYIN: &str = im::PINYIN;
pub const WUBI: &str = im::WUBI;

/// [keys] as the codes of [letters]' keys, as a grouped keyboard sends them.
pub fn codes(letters: &NineKeyLetters, keys: &str) -> Vec<i32> {
    keys.encode_utf16().map(|c| letters.key(c) as i32).collect()
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A few words in pinyin, 五笔 and English, read by [Engines] as the app's files are.

use crate::container::Writer;
use crate::pinyin::PinyinBuilder;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use youmo_engine::PinyinData;
use youmo_engine::data::{Bytes, CharInfo, CodeTable, Misreading, WordIndex};
use youmo_engine::english::EnglishData;
use youmo_engine::glide::GlideLayout;
use youmo_engine::learn::LearnState;
use youmo_engine::learn::clock::LearnClock;
use youmo_engine::learn::control::learning_op::{
    CandidateAct, Listed, ListedItem, Menu, NO_UNDO, OnCandidate, Overview,
};
use youmo_engine::learn::control::{BackupOp, BackupResult, LearningOp, LearningResult};
use youmo_engine::learn::log::{FILE, replay};
use youmo_engine::pinyin::{LatinWords, syllables};
use youmo_engine::platform::{StdFiles, UserFiles};
use youmo_engine::rerank::SentenceModel;
use youmo_engine::runtime::assets::{Blobs, EngineAssets, Lazy, MergedFiles, files};
use youmo_engine::runtime::factory::NoSeams;
use youmo_engine::runtime::im::PINYIN;
use youmo_engine::runtime::keyboard::{AGAIN, GLIDE, event};
use youmo_engine::runtime::latin_sync::UserLatin;
use youmo_engine::runtime::lexicon::{Additions, MergedRef};
use youmo_engine::runtime::settings::{EngineSettings, ModelLevel};
use youmo_engine::runtime::shelf::{Shelf, TABLE_DIR};
use youmo_engine::runtime::upkeep::Start;
use youmo_engine::runtime::{Engines, UserWordKind};
use youmo_engine::session::{Clock, Context, GlidePath, Snapshot};
use youmo_engine::stroke::Strokes;
use youmo_engine::stroke::dump::char_score;
use youmo_engine::text::{Text, lossy, u16s};
use youmo_engine::user::dictionary_compiler::compile;

/// A file of lib/engine-rs/parity.
pub fn parity(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)).unwrap()
}

/// The ids of [pinyin]'s syllables, apart by spaces.
pub fn ids(pinyin: &str) -> Vec<i32> {
    pinyin.split(' ').map(|s| syllables().id(s)).collect()
}

/// A code table of [entries] (code, text) on the letters but z, with the two-character 组词规则.
pub fn table(entries: &[(&str, &str)]) -> Vec<u8> {
    table_on("abcdefghijklmnopqrstuvwxy", entries)
}

/// [table] on [keys].
pub fn table_on(keys: &str, entries: &[(&str, &str)]) -> Vec<u8> {
    let mut sorted = entries.to_vec();
    sorted.sort_by_key(|e| e.0);
    let mut out = Writer::new(CodeTable::KIND, CodeTable::VERSION);
    let meta = [("header.键码", keys), ("header.码长", "4"), ("rule.e2", "p11+p12+p21+p22")];
    out.meta(1, &meta.map(|(k, v)| (k.to_string(), v.to_string()))).unwrap();
    out.strings(2, 3, sorted.iter().map(|e| e.0));
    out.strings(4, 5, sorted.iter().map(|e| e.1));
    out.bytes()
}

/// `stroke.data` of [orders] (character, strokes).
pub fn strokes(orders: &[(&str, &str)]) -> Vec<u8> {
    let mut sorted: Vec<(&str, &str)> = orders.iter().map(|(c, s)| (*s, *c)).collect();
    sorted.sort();
    let mut out = Writer::new(CodeTable::KIND, CodeTable::VERSION);
    out.meta(1, &[]).unwrap();
    out.strings(2, 3, sorted.iter().map(|e| e.0));
    out.strings(4, 5, sorted.iter().map(|e| e.1));
    out.bytes()
}

/// 你 拟 (ni), 好 (hao), and 角色, often misread jiao se.
pub fn pinyin() -> PinyinBuilder {
    let mut b = PinyinBuilder::new(&["base".into()]).unwrap();
    for (word, prob) in
        [("<unk>", -7.0), ("你", -2.0), ("拟", -3.0), ("好", -2.5), ("角色", -3.0), ("角", -4.0), ("色", -4.0)]
    {
        b.model.unigram(word, prob, 0.0).unwrap();
    }
    b.model.ngram(&["好", "拟"], -0.5, 0.0).unwrap();
    for (word, reading, weight) in [
        ("你", "ni", 0.0),
        ("拟", "ni", 0.0),
        ("好", "hao", 0.0),
        ("角色", "jue se", 0.0),
        ("角色", "jiao se", MISREAD),
        ("角", "jiao", 0.0),
        ("角", "jue", 0.0),
        ("色", "se", 0.0),
    ] {
        b.entry(word, ids(reading), weight, 0).unwrap();
    }
    for (c, syllable, tone) in [
        ('你', "ni", 3),
        ('拟', "ni", 3),
        ('好', "hao", 3),
        ('好', "hao", 4),
        ('角', "jue", 2),
        ('角', "jiao", 3),
        ('色', "se", 4),
    ] {
        b.char_tone(c as i32, syllables().id(syllable), tone).unwrap();
    }
    b
}

/// The words alone (text, probability, reading).
pub fn words(words: &[(&str, f32, &str)]) -> PinyinBuilder {
    let mut b = PinyinBuilder::new(&["base".into()]).unwrap();
    b.model.unigram("<unk>", -7.0, 0.0).unwrap();
    for (word, prob, reading) in words {
        b.model.unigram(word, *prob, 0.0).unwrap();
        b.entry(word, ids(reading), 0.0, 0).unwrap();
    }
    b
}

// what a misreading weighs against the true reading (youmo-dict's)
const MISREAD: f32 = -1.0;

pub const WUBI: [(&str, &str); 14] = [
    ("wqiy", "你"),
    ("vbg", "好"),
    ("vbgf", "妤"),
    ("jjad", "日期"),
    // alone under the code any two of 一…七 make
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

/// 98's: codes 86 has not, and 86's 重码 kkkk, whose learning is each version's.
const WUBI98: [(&str, &str); 5] = [("tgj", "年"), ("trny", "我"), ("wqi", "你"), ("kkkk", "叫"), ("kkkk", "员")];

pub fn english(words: &[&str]) -> Vec<u8> {
    let mut m = crate::ngram::Ngrams::default();
    m.unigram("<unk>", -7.0, 0.0).unwrap();
    m.unigram(youmo_engine::english::text::START, -9.0, -0.5).unwrap();
    m.unigram("the", -1.3, 0.0).unwrap();
    m.unigram("you", -1.8, 0.0).unwrap();
    for w in words {
        m.unigram(w, -3.0, 0.0).unwrap();
    }
    crate::english::build(&m).unwrap()
}

/// The files by the names the app's have; a name taken out reads as missing.
#[derive(Clone)]
pub struct Files(pub HashMap<String, Vec<u8>>);

pub const WBX: &str = "wbx.data";
pub const WBX98: &str = "wbx98.data";

impl Default for Files {
    fn default() -> Self {
        let mut f = Files(HashMap::new());
        f.pinyin(pinyin());
        f.table(WBX, &WUBI);
        f.table(WBX98, &WUBI98);
        f.put(files::ENGLISH_DATA, english(&[]));
        f.put(files::STROKE_DATA, strokes(&[("你", "psnpzsn"), ("好", "zphzsh")]));
        f.put(files::EMOJI_DATA, Vec::new());
        f.put(files::CHAIZI_DATA, Vec::new());
        f
    }
}

/// The path over [keys]' centres on [layout].
pub fn path(keys: &str, layout: &GlideLayout) -> GlidePath {
    let all = (b'a'..=b'z').map(u16::from).filter(|&c| layout.contains(c));
    GlidePath {
        path: keys.encode_utf16().flat_map(|c| [layout.centre(c).0, layout.centre(c).1]).collect(),
        keys: all.map(|c| (c, layout.centre(c))).collect(),
        shift: false,
        caps_lock: false,
    }
}

impl Files {
    /// The default files with [words] for pinyin's.
    pub fn with_words(words: &[(&str, f32, &str)]) -> Self {
        let mut f = Files::default();
        f.pinyin(self::words(words));
        f
    }

    pub fn put(&mut self, name: &str, bytes: impl Into<Vec<u8>>) -> &mut Self {
        self.0.insert(name.to_string(), bytes.into());
        self
    }

    pub fn without(mut self, name: &str) -> Self {
        self.0.remove(name);
        self
    }

    pub fn pinyin(&mut self, b: PinyinBuilder) -> &mut Self {
        let misread = [(format!("{}角色", Misreading::META_PREFIX), "jué sè\tjiao'se".to_string())];
        self.put(files::PINYIN_DATA, b.build(&misread).unwrap())
    }

    pub fn table(&mut self, file: &str, entries: &[(&str, &str)]) -> &mut Self {
        self.put(&format!("{TABLE_DIR}/{file}"), table(entries))
    }
}

/// The files and which were asked for, in order.
struct Loaded<'f>(&'f Files, RefCell<Vec<String>>);

impl Loaded<'_> {
    /// [opened] as [name]'s, asked for.
    fn told<T>(&self, name: &str, opened: Option<T>) -> Option<T> {
        self.1.borrow_mut().push(name.to_string());
        opened
    }
}

impl Blobs for Loaded<'_> {
    fn load(&self, name: &str) -> io::Result<Bytes> {
        self.1.borrow_mut().push(name.to_string());
        match self.0.0.get(name) {
            Some(b) => Ok(b.clone().into()),
            None => Err(io::Error::new(io::ErrorKind::NotFound, name.to_string())),
        }
    }
}

/// The learning's time, moved by the test.
pub struct At(pub AtomicI64);

pub const DAY: i64 = 24 * 3_600_000;

impl LearnClock for At {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn offset(&self, _: i64) -> i32 {
        0
    }
}

/// A user's directory on disk, gone with it.
pub struct Dir(pub PathBuf);

impl Dir {
    pub fn new() -> Dir {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let n = MADE.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("youmo-engines-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    pub fn files(&self) -> Arc<dyn UserFiles> {
        Arc::new(StdFiles::new(self.path()))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Whether the phone draws a text.
pub type Draws = fn(&str) -> bool;

/// What an engine is made with beside its data.
#[derive(Default)]
pub struct With<'a> {
    pub dir: Option<&'a Dir>,
    pub additions: Option<Additions>,
    pub settings: Option<EngineSettings>,
    pub start: Start,
    /// What the phone draws, of the emoji and of other texts; none told: everything.
    pub draws: Option<(Draws, Draws)>,
    /// The sentence models read on between keys ([Engines::read_ahead]).
    pub reads_ahead: bool,
    /// The lines of the one dictionary turned on.
    pub merged: &'a [&'a str],
}

impl<'a> With<'a> {
    pub fn dir(dir: &'a Dir) -> Self {
        With { dir: Some(dir), ..With::default() }
    }

    pub fn settings(settings: EngineSettings) -> Self {
        With { settings: Some(settings), ..With::default() }
    }
}

/// The turned-on dictionaries' one file, whatever its path.
struct Merged(Bytes);

impl MergedFiles for Merged {
    fn map(&self, _: &str) -> io::Result<&Bytes> {
        Ok(&self.0)
    }
}

/// An engine and what a test sees round it.
pub struct World<'d, 'w> {
    pub engines: Engines<'d>,
    pub assets: Rc<EngineAssets<'d>>,
    pub time: Arc<At>,
    errors: Arc<Mutex<Vec<String>>>,
    missing: Rc<RefCell<Vec<String>>>,
    loaded: &'w Loaded<'w>,
}

/// The settings with no sentence model, 五笔 showing a code's lone candidate rather than committing it.
pub fn shown() -> EngineSettings {
    let mut s = EngineSettings { model_level: ModelLevel::Low, ..EngineSettings::default() };
    s.tables.entry("Wubi".to_string()).or_default().auto_select = Some(false);
    s
}

/// [f] on an engine over [files], closed after.
pub fn run<R>(files: &Files, with: With<'_>, f: impl FnOnce(&mut World<'_, '_>) -> R) -> R {
    let loaded = Loaded(files, RefCell::default());
    let data_buf = loaded.load(files::PINYIN_DATA).unwrap();
    let data = PinyinData::open(&data_buf, true).unwrap();
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let latin = LatinWords::of(&data.dictionary);
    let words = Shelf::words_of(&data, &index);
    let user_latin = UserLatin::default();
    let buf = |name: &str| files.0.get(name).cloned();
    let (english_buf, stroke_buf, info_buf) =
        (buf(files::ENGLISH_DATA), buf(files::STROKE_DATA), buf(files::CHAR_INFO_DATA));
    let (small_buf, large_buf) = (buf(files::SENTENCE_MODEL), buf(files::LARGE_MODEL));
    let english = english_buf.as_deref().map(|b| EnglishData::open(b, true).unwrap());
    let strokes = stroke_buf
        .as_deref()
        .map(|b| Strokes::new(CodeTable::open(b, true).unwrap(), char_score(&data, &index)).unwrap());
    let info = info_buf.as_deref().map(|b| CharInfo::open(b, true).unwrap());
    let small = small_buf.as_deref().map(|b| SentenceModel::load(b, true).unwrap());
    let large = large_buf.as_deref().map(|b| SentenceModel::load(b, true).unwrap());
    let merged = (!with.merged.is_empty())
        .then(|| Merged(compile(&[with.merged], "stamp", "", &|_, _| false, &["d"]).unwrap().bytes.into()));
    // where a table keeps its index of them
    let indexes = merged.as_ref().map(|_| Dir::new());
    let additions = with.additions.or_else(|| {
        indexes.as_ref().map(|d| Additions {
            indexes: Some(d.files()),
            dictionary: Some(MergedRef { path: "merged".into(), stamp: "stamp".into() }),
            dictionaries: "d".into(),
            ..Additions::default()
        })
    });
    let missing: Rc<RefCell<Vec<String>>> = Rc::default();
    let told = missing.clone();
    let shelf = Shelf::new(&data, &index, &loaded, strokes.as_ref(), &words);
    let assets =
        EngineAssets::new(&data, &index, &latin, &loaded, Box::new(move |e| told.borrow_mut().push(e.to_string())))
            .with_english(Lazy::of(english.as_ref()))
            .with_strokes(strokes.as_ref())
            .with_char_info(Lazy::of(info.as_ref()))
            .with_models(
                Lazy::new(|| loaded.told(files::SENTENCE_MODEL, small.as_ref())),
                Lazy::new(|| loaded.told(files::LARGE_MODEL, large.as_ref())),
            )
            .with_reads_ahead(with.reads_ahead)
            .with_user_latin(&user_latin)
            .with_merged_files(merged.as_ref().map(|m| m as &dyn MergedFiles))
            .with_shelf(Some(shelf));
    let assets = match with.draws {
        Some((emoji, text)) => assets.with_shows(Box::new(emoji), Box::new(text)),
        None => assets,
    };
    let assets = Rc::new(assets);
    let time = Arc::new(At(AtomicI64::new(1_765_000_000_000)));
    let errors: Arc<Mutex<Vec<String>>> = Arc::default();
    let heard = errors.clone();
    let mut engines = Engines::unstarted(
        assets.clone(),
        with.dir.map(Dir::files),
        additions,
        time.clone(),
        Clock::shared(),
        Arc::new(move |e| heard.lock().unwrap().push(e.to_string())),
        Box::new(NoSeams),
    )
    .started(with.start);
    engines.set_settings(with.settings.unwrap_or_else(shown));
    let mut w = World { engines, assets, time, errors, missing, loaded: &loaded };
    let out = f(&mut w);
    w.engines.close();
    out
}

pub fn menu(r: LearningResult) -> Menu {
    match r {
        LearningResult::Menu(m) => m,
        other => panic!("{other:?}"),
    }
}

/// The token that takes a done act back.
pub fn done(r: LearningResult) -> i64 {
    match r {
        LearningResult::Done(token) => token,
        other => panic!("{other:?}"),
    }
}

/// The learning record under [dir].
pub fn record(dir: &Dir) -> LearnState {
    replay(&std::fs::read(dir.path().join(FILE)).unwrap())
}

pub fn strings(list: &[Text]) -> Vec<String> {
    list.iter().map(|t| lossy(t)).collect()
}

impl World<'_, '_> {
    pub fn event(&mut self, im: &str, event: i32, arg: i32) -> Snapshot {
        self.engines.on_event(im, event, arg, true, None)
    }

    /// [keys] typed in [im]: what the last shows.
    pub fn keys(&mut self, im: &str, keys: &str) -> Snapshot {
        keys.chars().map(|c| self.event(im, event::CHAR, c as i32)).last().expect("a key")
    }

    /// The candidates [keys] show.
    pub fn typed(&mut self, im: &str, keys: &str) -> Vec<String> {
        strings(&self.keys(im, keys).candidates)
    }

    /// The candidates [keys] show in a field just cleared, cleared again after.
    pub fn offered(&mut self, im: &str, keys: &str) -> Vec<String> {
        self.reset(im);
        let out = self.typed(im, keys);
        self.reset(im);
        out
    }

    pub fn reset(&mut self, im: &str) -> Snapshot {
        self.event(im, event::RESET, 0)
    }

    /// [keys] typed and the first shown picked: what it commits.
    pub fn commit(&mut self, im: &str, keys: &str) -> String {
        self.keys(im, keys);
        self.pick(im, 0)
    }

    pub fn pick(&mut self, im: &str, index: i32) -> String {
        lossy(&self.event(im, event::PICK, index).commit)
    }

    pub fn context(&mut self, im: &str, before: &str) -> bool {
        self.engines.context(im, &Context::of(u16s(before)), true)
    }

    /// Nothing typed, nothing before.
    pub fn afresh(&mut self, im: &str) {
        self.reset(im);
        self.context(im, "");
    }

    /// What a glide over [keys] shows in [im].
    pub fn glided(&mut self, im: &str, keys: &str) -> Snapshot {
        self.glided_on(im, keys, &GlideLayout::qwerty())
    }

    pub fn glided_on(&mut self, im: &str, keys: &str, layout: &GlideLayout) -> Snapshot {
        let read = self.engines.glide(im, &path(keys, layout)).expect("the input method glides");
        self.engines.on_event(im, event::CHAR, GLIDE, true, Some(&read))
    }

    /// The candidates a glide over [keys] shows with nothing before it.
    pub fn glides(&mut self, im: &str, keys: &str) -> Vec<String> {
        self.reset(im);
        strings(&self.glided(im, keys).candidates)
    }

    /// A field the app says is empty, what was typed gone from it.
    pub fn cleared(&mut self, im: &str) {
        self.engines.context(im, &Context { cleared: true, ..Context::of(Text::new()) }, true);
    }

    /// The candidates shown.
    pub fn all(&mut self, im: &str) -> Vec<String> {
        self.engines.candidates(im, 0, 100).iter().map(|c| lossy(&c.text)).collect()
    }

    /// Where [text] is among the candidates shown.
    pub fn at(&mut self, im: &str, text: &str) -> i32 {
        let all = self.all(im);
        all.iter().position(|t| t == text).unwrap_or_else(|| panic!("{text} in {all:?}")) as i32
    }

    /// [keys] typed after nothing and [text] picked.
    pub fn picked(&mut self, im: &str, keys: &str, text: &str) {
        self.afresh(im);
        self.keys(im, keys);
        let at = self.at(im, text);
        assert_eq!(self.pick(im, at), text);
    }

    /// 拟好, which no dictionary has, typed a character at a time twice: the user's own.
    pub fn typed_ni_hao(&mut self) {
        for _ in 0..2 {
            self.afresh(PINYIN);
            self.keys(PINYIN, "nihao");
            for (text, committed) in [("拟", ""), ("好", "拟好")] {
                let at = self.at(PINYIN, text);
                assert_eq!(self.pick(PINYIN, at), committed);
            }
        }
        self.afresh(PINYIN);
    }

    pub fn learning(&mut self, im: &str, op: &LearningOp) -> LearningResult {
        self.engines.apply(Some(im), op)
    }

    /// A long press's [act] on [text] among the candidates shown.
    pub fn press(&mut self, im: &str, act: CandidateAct, text: &str) -> LearningResult {
        let at = self.at(im, text);
        self.learning(im, &LearningOp::OnCandidate(OnCandidate::new(act, at, u16s(text))))
    }

    /// A long press's menu of [text].
    pub fn menu(&mut self, im: &str, text: &str) -> Menu {
        menu(self.press(im, CandidateAct::Menu, text))
    }

    /// The candidates after the session is asked again for what it shows, as after an act.
    pub fn again(&mut self, im: &str) -> Vec<String> {
        strings(&self.event(im, event::CHAR, AGAIN).candidates)
    }

    pub fn listed(&mut self, list: Listed) -> Vec<ListedItem> {
        match self.engines.apply(None, &LearningOp::ListItems(list)) {
            LearningResult::Listed(items) => items,
            other => panic!("{other:?}"),
        }
    }

    pub fn overview(&mut self) -> Overview {
        match self.engines.apply(None, &LearningOp::Overview) {
            LearningResult::Overview(o) => o,
            other => panic!("{other:?}"),
        }
    }

    /// The act of [token], done in [im], taken back by its chip.
    pub fn undo(&mut self, im: &str, token: i64) {
        assert_eq!(self.learning(im, &LearningOp::Undo(token)), LearningResult::Done(NO_UNDO));
    }

    /// The user's words of [kind], as texts.
    pub fn words(&mut self, kind: UserWordKind) -> Vec<String> {
        self.engines.user_words(kind).iter().map(|w| lossy(&w.text)).collect()
    }

    pub fn backup(&mut self, op: BackupOp) -> BackupResult {
        match self.engines.apply(None, &LearningOp::Backup(op)) {
            LearningResult::Backup(r) => r,
            other => panic!("{other:?}"),
        }
    }

    pub fn errors(&self) -> Vec<String> {
        std::mem::take(&mut *self.errors.lock().unwrap())
    }

    /// The optional files told as missing or unreadable.
    pub fn missing(&self) -> Vec<String> {
        std::mem::take(&mut *self.missing.borrow_mut())
    }

    /// The files read since the last ask.
    pub fn loaded(&self) -> Vec<String> {
        std::mem::take(&mut *self.loaded.1.borrow_mut())
    }

    pub fn pass(&self, ms: i64) {
        self.time.0.fetch_add(ms, Ordering::SeqCst);
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the sessions share, made at first need: 笔画's index and words (`EngineAssets.strokeIndex`, `strokeWords`)
//! and the characters' readings; and the tables, read anew for the registry to keep (`TableRegistry.table`). The
//! assets own the [Shelf]; what it makes is shared, so an owner holding the data and the engine together can hold it.

use super::LoadError;
use super::assets::{Blobs, files};
use crate::data::{CodeTable, PinyinData, WordIndex};
use crate::lattice::{CharReadings, ModelScores, TextWords, char_readings_of};
use crate::platform::{LogFile, UserFiles};
use crate::session::predictions::ModelWords;
use crate::store::Executor;
use crate::stroke::word_file::WordFile;
use crate::stroke::{StrokeIndex, StrokeWords, Strokes, WordFiles};
use crate::table::{TableDictionary, TableOptions};
use std::cell::{OnceCell, RefCell};
use std::io;
use std::rc::Rc;
use std::sync::Arc;

/// `InputMethodCatalog.TABLE_DIR`.
pub const TABLE_DIR: &str = "engine/table";

/// `TableMethod`: a table input method, its file under [TABLE_DIR], its settings group and its options.
pub struct TableMethod {
    pub im: &'static str,
    pub file: &'static str,
    pub group: &'static str,
    pub options: fn() -> TableOptions,
}

/// `InputMethodCatalog.TABLES`, in its order, then its `VERSIONS` (五笔 98's, typed by 86's sessions).
pub const TABLES: [TableMethod; 7] = [
    TableMethod { im: super::im::WUBI, file: "wbx.data", group: "Wubi", options: TableOptions::wubi },
    TableMethod { im: super::im::CANGJIE, file: "cj.data", group: "Cangjie", options: TableOptions::cangjie },
    TableMethod { im: super::im::ZIRANMA, file: "zrm.data", group: "Ziranma", options: TableOptions::ziranma },
    TableMethod { im: super::im::ERBI, file: "erbi.data", group: "Erbi", options: TableOptions::erbi },
    TableMethod {
        im: super::im::WUBI_PINYIN,
        file: "wbpy.data",
        group: "WubiPinyin",
        options: TableOptions::wubi_pinyin,
    },
    TableMethod { im: super::im::WUBI98, file: "wbx98.data", group: "Wubi", options: TableOptions::wubi98 },
    TableMethod {
        im: super::im::WUBI_PINYIN98,
        file: "wbpy98.data",
        group: "WubiPinyin",
        options: TableOptions::wubi_pinyin98,
    },
];

/// `tableMethod`: a listed table's or a version's method by its id, None for other input methods.
pub fn table_method(im: &str) -> Option<&'static TableMethod> {
    TABLES.iter().find(|m| m.im == im)
}

/// 笔画's index and words and the model's words, made at first need; the tables, read at each ask.
pub struct Shelf<'d> {
    data: &'d PinyinData<'d>,
    index: &'d WordIndex<'d, 'd>,
    blobs: &'d dyn Blobs,
    strokes: Option<&'d Strokes<'d>>,
    // let go while another input method types ([drop_strokes](Self::drop_strokes))
    stroke_index: RefCell<Option<Rc<StrokeIndex<'d, 'd>>>>,
    stroke_words: RefCell<Option<Rc<StrokeWords<'d, 'd>>>>,
    char_readings: Rc<OnceCell<Rc<CharReadings>>>,
    word_files: Rc<StrokeWordFiles<'d>>,
    /// The model's words of a text, as tables and 笔画 weigh them where no user is.
    pub words: &'d ModelWords<'d>,
}

impl<'d> Shelf<'d> {
    /// [words] made by [Shelf::words_of].
    pub fn new(
        data: &'d PinyinData<'d>,
        index: &'d WordIndex<'d, 'd>,
        blobs: &'d dyn Blobs,
        strokes: Option<&'d Strokes<'d>>,
        words: &'d ModelWords<'d>,
    ) -> Self {
        Shelf {
            data,
            index,
            blobs,
            strokes,
            stroke_index: RefCell::new(None),
            stroke_words: RefCell::new(None),
            char_readings: Rc::default(),
            word_files: Rc::new(StrokeWordFiles {
                blobs,
                cache: RefCell::default(),
                background: RefCell::default(),
                mapped: OnceCell::new(),
            }),
            words,
        }
    }

    /// Where 笔画's words are kept once ranked, beside the tables' indexes, where the text pack has them not.
    pub fn keep_stroke_words(&self, indexes: Option<&dyn UserFiles>) {
        *self.word_files.cache.borrow_mut() = indexes.map(|d| d.file(STROKE_WORDS_CACHE));
    }

    /// The thread they are written on.
    pub fn keep_on(&self, executor: Option<Arc<dyn Executor>>) {
        *self.word_files.background.borrow_mut() = executor;
    }

    /// The model's words the shelf is made with, which the owner keeps beside the data.
    pub fn words_of(data: &'d PinyinData<'d>, index: &'d WordIndex<'d, 'd>) -> ModelWords<'d> {
        TextWords::new(&data.model, index, ModelScores(&data.model))
    }

    /// `TableRegistry.table`'s reading: [im]'s table read anew, owning its bytes, for the registry to keep and let go;
    /// None for no table, Err for one that cannot be read.
    pub fn table(&self, im: &str) -> Result<Option<TableDictionary<'static>>, LoadError> {
        let Some(m) = table_method(im) else { return Ok(None) };
        let file = format!("{TABLE_DIR}/{}", m.file);
        let bytes = self.blobs.load(&file).map_err(|error| LoadError::Io { file: file.clone(), error })?;
        let read = CodeTable::owning(bytes, false).and_then(TableDictionary::new);
        read.map(Some).map_err(|error| LoadError::Format { file, error })
    }

    pub fn strokes(&self) -> Option<&'d Strokes<'d>> {
        self.strokes
    }

    /// `strokeIndex()`: None without the strokes.
    pub fn stroke_index(&self) -> Option<Rc<StrokeIndex<'d, 'd>>> {
        let strokes = self.strokes?;
        let mut held = self.stroke_index.borrow_mut();
        Some(held.get_or_insert_with(|| Rc::new(StrokeIndex::new(strokes))).clone())
    }

    /// `strokeWords()`: None without the strokes; their buckets made at the first 分词 or the warm-up.
    pub fn stroke_words(&self) -> Option<Rc<StrokeWords<'d, 'd>>> {
        let strokes = self.strokes?;
        let mut held = self.stroke_words.borrow_mut();
        Some(
            held.get_or_insert_with(|| {
                Rc::new(StrokeWords::of(strokes, self.data, self.index).with_files(self.word_files.clone()))
            })
            .clone(),
        )
    }

    /// `dropStrokes`: 笔画's ranks and word buckets (megabytes) let go while another input method types, made again
    /// as it returns; a session still holding them keeps its own.
    pub fn drop_strokes(&self) {
        self.stroke_index.borrow_mut().take();
        self.stroke_words.borrow_mut().take();
    }

    /// `strokesHeld`.
    pub fn strokes_held(&self) -> bool {
        self.stroke_index.borrow().is_some() || self.stroke_words.borrow().is_some()
    }

    /// `charSyllables`: each character's readings, as 联想 reads a learned word.
    pub fn char_readings(&self) -> Rc<CharReadings> {
        self.char_readings
            .get_or_init(|| Rc::new(char_readings_of(&self.data.dictionary, &self.data.vocabulary)))
            .clone()
    }

    /// Where [char_readings](Self::char_readings) are kept, for 候选词注音 to read by the same.
    pub fn char_readings_held(&self) -> Rc<OnceCell<Rc<CharReadings>>> {
        self.char_readings.clone()
    }

    pub fn data(&self) -> &'d PinyinData<'d> {
        self.data
    }

    /// `beyondBasic`: the table files' characters beyond the BMP, each table read and let go whether or not it is in
    /// use; unreadable ones told and skipped, a missing 98 one (an older text pack) quietly.
    pub fn beyond_basic(&self, into: &mut std::collections::HashSet<i32>, on_error: &dyn Fn(io::Error)) {
        for m in &TABLES {
            let read = self.blobs.load(&format!("{TABLE_DIR}/{}", m.file)).and_then(|b| {
                CodeTable::owning(b, false).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
            });
            let t = match read {
                Ok(t) => t,
                Err(e) if e.kind() == io::ErrorKind::NotFound && !super::im::TABLES.contains(&m.im) => continue,
                Err(e) => {
                    let message = format!("cannot read {}: its characters not in 生僻字屏蔽's grid: {e}", m.file);
                    on_error(io::Error::new(e.kind(), message));
                    continue;
                }
            };
            for i in 0..t.size() {
                super::queries::beyond_basic(&t.text(i), into);
            }
        }
    }
}

// named as the tables' indexes, which backups leave out
const STROKE_WORDS_CACHE: &str = "stroke-words.ymc";

// 笔画's words ready ranked: the text pack's, or the cache made for an older one
struct StrokeWordFiles<'d> {
    blobs: &'d dyn Blobs,
    cache: RefCell<Option<Arc<dyn LogFile>>>,
    // where the cache is written, on the caller's thread without
    background: RefCell<Option<Arc<dyn Executor>>>,
    // kept through every switch: opening the cache reads it whole, and the system pages a mapped file out by itself
    mapped: OnceCell<Rc<WordFile>>,
}

impl StrokeWordFiles<'_> {
    fn held(&self, file: WordFile) -> Rc<WordFile> {
        let file = Rc::new(file);
        if file.is_mapped() {
            let _ = self.mapped.set(file.clone());
        }
        file
    }
}

impl WordFiles for StrokeWordFiles<'_> {
    fn ready(&self, key: &str, words: usize) -> Option<Rc<WordFile>> {
        if let Some(file) = self.mapped.get() {
            return Some(file.clone());
        }
        // an unreadable one is as none: the words are ranked here, as with a pack that has it not
        let packed = self.blobs.load(files::STROKE_WORDS).ok();
        if let Some(file) = packed.and_then(|b| WordFile::open(b, key, words, false).ok()) {
            if let Some(cache) = self.cache.borrow().as_ref().filter(|c| c.exists()) {
                cache.delete();
            }
            return Some(self.held(file));
        }
        WordFile::cached(&**self.cache.borrow().as_ref()?, key, words).map(|f| self.held(f))
    }

    fn keep(&self, key: &str, words: usize, made: Arc<Vec<u8>>) {
        let Some(dest) = self.cache.borrow().clone() else { return };
        let key = key.to_string();
        // not written, for want of room say: made again next time
        let write = move || _ = WordFile::keep(&*dest, &key, words, &made);
        match &*self.background.borrow() {
            Some(e) => _ = e.execute(Box::new(write)),
            None => write(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::path::PathBuf;

    fn parity(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
    }

    // the engine goldens' files, each read counted; [also] serves another file's bytes under a name
    struct Counted {
        files: super::super::dump::DumpBlobs,
        also: Vec<(&'static str, &'static str)>,
        gone: Vec<&'static str>,
        loaded: RefCell<Vec<String>>,
    }

    impl Counted {
        fn new(also: Vec<(&'static str, &'static str)>, gone: Vec<&'static str>) -> Self {
            let files = super::super::dump::DumpBlobs(Some(parity("engine/files")));
            Counted { files, also, gone, loaded: RefCell::default() }
        }

        fn reads(&self, file: &str) -> usize {
            self.loaded.borrow().iter().filter(|l| *l == &format!("{TABLE_DIR}/{file}")).count()
        }
    }

    impl Blobs for Counted {
        fn load(&self, name: &str) -> io::Result<super::super::assets::Bytes> {
            self.loaded.borrow_mut().push(name.to_string());
            if self.gone.iter().any(|g| name.ends_with(g)) {
                return Err(io::Error::new(io::ErrorKind::NotFound, name.to_string()));
            }
            match self.also.iter().find(|(as_, _)| name.ends_with(as_)) {
                Some((_, of)) => self.files.load(&format!("{TABLE_DIR}/{of}")),
                None => self.files.load(name),
            }
        }
    }

    fn key_line(im: &str, keys: &str) -> String {
        keys.chars().map(|c| format!("e\t{im}\t0\t{}\t1\n", c as u32)).collect()
    }

    // `EnginesWubi98Test.theVersionLeftIsLetGo`
    #[test]
    fn the_version_left_is_let_go() {
        let buf = std::fs::read(parity("fixture.data")).expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        let blobs = Counted::new(vec![("wbx98.data", "wbx.data"), ("wbpy98.data", "wbpy.data")], vec![]);
        let wubi = super::super::im::WUBI;
        let typed = key_line(wubi, "tgj");
        let switches =
            format!("@wubi98\ton\n@settings\n{typed}@wubi98\toff\n@settings\n{typed}@wubi98\ton\n@settings\n{typed}");
        let mut out = String::new();
        super::super::dump::run(&data, &blobs, &switches, &mut out);
        assert_eq!(blobs.reads("wbx98.data"), 2, "{:?}", blobs.loaded.borrow());
        blobs.loaded.borrow_mut().clear();
        let reset = super::super::keyboard::event::RESET;
        let then = format!("{switches}e\t{wubi}\t{reset}\t0\t1\n@page\t4\n@settings\n{typed}");
        super::super::dump::run(&data, &blobs, &then, &mut out);
        // another setting changed: the table stays
        assert_eq!(blobs.reads("wbx98.data"), 2, "{:?}", blobs.loaded.borrow());
    }

    // half a MB on a phone's keyboard, and 20 ms on a key to make the second
    #[test]
    fn one_table_of_readings_serves_the_readings_beside_candidates_and_the_sessions() {
        let buf = std::fs::read(parity("fixture.data")).expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        super::super::dump::with_engines(&data, &Counted::new(vec![], vec![]), |e| {
            let assets = &e.parts.assets;
            let held = assets.shelf().expect("a shelf").char_readings_held();
            let word = (0..data.vocabulary.size()).find(|&w| data.vocabulary.length(w) == 2).expect("a word");
            assert!(held.get().is_none());
            let text = crate::text::lossy(&data.vocabulary.utf16(word));
            assert!(!assets.candidate_readings().of(&text, crate::reading::ReadingStyle::Pinyin, None).is_empty());
            assert!(held.get().is_some(), "{text} read by the shelf's");
        });
    }

    #[test]
    fn the_grouped_keyboards_parts_are_made_as_the_keyboard_idles() {
        use super::super::im;
        let buf = std::fs::read(parity("fixture.data")).expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        super::super::dump::with_engines(&data, &Counted::new(vec![], vec![]), |e| {
            let made = |e: &super::super::Engines| e.parts.assets.parts_made();
            while e.warm_up() {}
            assert_eq!(made(e), 0, "none on the full keyboard");
            for (im, tables) in [(im::T9, 1), (im::PINYIN_KEYS18, 2)] {
                e.make(im).expect("a session");
                assert_eq!(made(e), tables - 1);
                while e.warm_up() {}
                assert_eq!(made(e), tables, "{im}");
            }
        });
    }

    #[test]
    fn beyond_basic_reads_each_table_and_lets_go() {
        let buf = std::fs::read(parity("fixture.data")).expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
        let blobs = Counted::new(vec![("wbx98.data", "wbx.data"), ("wbpy98.data", "wbpy.data")], vec![]);
        let words = Shelf::words_of(&data, &index);
        let shelf = Shelf::new(&data, &index, &blobs, None, &words);
        let told = RefCell::new(Vec::new());
        let mut into = std::collections::HashSet::new();
        shelf.beyond_basic(&mut into, &|e| told.borrow_mut().push(e.to_string()));
        shelf.beyond_basic(&mut into, &|e| told.borrow_mut().push(e.to_string()));
        for m in &TABLES {
            assert_eq!(blobs.reads(m.file), 2, "{}", m.file);
        }
        assert!(told.borrow().is_empty(), "{:?}", told.borrow());
    }

    // a table's file cut short
    struct Cut(Counted);

    impl Blobs for Cut {
        fn load(&self, name: &str) -> io::Result<super::super::assets::Bytes> {
            let b = self.0.load(name)?;
            Ok(if name.ends_with("wbx.data") { b[..b.len() / 2].to_vec().into() } else { b })
        }
    }

    // `EngineBridgeTest`'s latch, from the engine's side: what cannot be read reaches the door, nothing kept
    #[test]
    fn a_table_that_cannot_be_read_is_told_at_the_door() {
        let buf = std::fs::read(parity("fixture.data")).expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        let (wubi, pinyin) = (super::super::im::WUBI, super::super::im::PINYIN);
        let missing = Counted::new(vec![], vec!["wbx.data"]);
        super::super::dump::with_engines(&data, &missing, |e| {
            let err = e.make(wubi).expect_err("no table");
            assert!(matches!(&err, LoadError::Io { error, .. } if error.kind() == io::ErrorKind::NotFound), "{err}");
            assert_eq!(err.file(), "engine/table/wbx.data");
            assert!(e.make(wubi).is_err(), "asked again, read again");
            assert_eq!(missing.reads("wbx.data"), 2);
            assert!(e.make(pinyin).is_ok());
            // `sameCodes` throws in Kotlin: not the table skipped as if it had no words
            let same = e.same_codes(&[crate::text::u16s("甲乙")], &[wubi]).map(|_| ()).expect_err("no table");
            assert_eq!(same.file(), "engine/table/wbx.data");
        });
        let cut = Cut(Counted::new(vec![], vec![]));
        super::super::dump::with_engines(&data, &cut, |e| {
            let err = e.make(wubi).expect_err("a damaged table");
            assert!(matches!(err, LoadError::Format { .. }), "{err}");
            // a key sent anyway, unasked, finds no session rather than failing
            let s = e.on_event(wubi, 0, 'g' as i32, true, None);
            assert!(s.candidates.is_empty());
        });
        let whole = Counted::new(vec![], vec![]);
        super::super::dump::with_engines(&data, &whole, |e| assert!(e.make(wubi).is_ok()));
    }

    // `missing98TablesAreNoErrorForTheRareGrid`: a v1 text pack has no 98 tables
    #[test]
    fn missing_98_tables_are_no_error_for_the_rare_grid() {
        let buf = std::fs::read(parity("fixture.data")).expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
        let blobs = Counted::new(vec![], vec!["98.data", "cj.data"]);
        let words = Shelf::words_of(&data, &index);
        let shelf = Shelf::new(&data, &index, &blobs, None, &words);
        let told = RefCell::new(Vec::new());
        shelf.beyond_basic(&mut std::collections::HashSet::new(), &|e| told.borrow_mut().push(e.to_string()));
        let told = told.into_inner();
        assert!(told.iter().any(|t| t.contains("cj.data")), "{told:?}");
        assert!(told.iter().all(|t| !t.contains("98")), "{told:?}");
        assert_eq!(blobs.reads("wbx.data"), 1);
    }
}

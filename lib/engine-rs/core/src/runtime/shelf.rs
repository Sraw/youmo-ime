// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the sessions borrow for as long as the data, made at first need: the tables' files and dictionaries
//! (`TableRegistry.table`), 笔画's index and words (`EngineAssets.strokeIndex`, `strokeWords`) and the model's
//! words. The owner keeps [TableFiles] and [Shelf] as it keeps the data, so the sessions can borrow them.

use super::assets::Blobs;
use crate::data::{CharInfo, CodeTable, PinyinData, WordIndex};
use crate::lattice::{CharReadings, ModelScores, TextWords, char_readings_of};
use crate::session::predictions::ModelWords;
use crate::stroke::{Mainland, StrokeIndex, StrokeWords, Strokes};
use crate::table::{TableDictionary, TableOptions};
use std::cell::OnceCell;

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

/// The tables' files, each read at its first need and kept.
pub struct TableFiles<'d> {
    blobs: &'d dyn Blobs,
    read: [OnceCell<Option<Vec<u8>>>; 7],
}

impl<'d> TableFiles<'d> {
    pub fn new(blobs: &'d dyn Blobs) -> Self {
        TableFiles { blobs, read: Default::default() }
    }

    /// The [at]th table's file; None if it cannot be read.
    fn bytes(&self, at: usize) -> Option<&[u8]> {
        self.read[at].get_or_init(|| self.blobs.load(&format!("{TABLE_DIR}/{}", TABLES[at].file)).ok()).as_deref()
    }
}

/// The tables' dictionaries, 笔画's index and words and the model's words, made at first need.
pub struct Shelf<'d> {
    data: &'d PinyinData<'d>,
    index: &'d WordIndex<'d, 'd>,
    files: &'d TableFiles<'d>,
    tables: [OnceCell<Option<TableDictionary<'d>>>; 7],
    strokes: Option<&'d Strokes<'d>>,
    mainland: &'d dyn Mainland,
    stroke_index: OnceCell<Option<StrokeIndex<'d, 'd>>>,
    stroke_words: OnceCell<Option<StrokeWords<'d, 'd>>>,
    char_readings: OnceCell<CharReadings>,
    /// The model's words of a text, as tables and 笔画 weigh them where no user is.
    pub words: ModelWords<'d>,
}

impl<'d> Shelf<'d> {
    /// [char_info]: the mainland's stroke orders 笔画's index puts first, where known.
    pub fn new(
        data: &'d PinyinData<'d>,
        index: &'d WordIndex<'d, 'd>,
        files: &'d TableFiles<'d>,
        strokes: Option<&'d Strokes<'d>>,
        char_info: Option<&'d CharInfo<'d>>,
    ) -> Self {
        let mainland: &'d dyn Mainland = match char_info {
            Some(c) => c,
            None => &(),
        };
        Shelf {
            data,
            index,
            files,
            tables: Default::default(),
            strokes,
            mainland,
            stroke_index: OnceCell::new(),
            stroke_words: OnceCell::new(),
            char_readings: OnceCell::new(),
            words: TextWords::new(&data.model, index, ModelScores(&data.model)),
        }
    }

    /// `tables.table(im).dictionary`: None for no table or one that cannot be read.
    pub fn table(&'d self, im: &str) -> Option<&'d TableDictionary<'d>> {
        let at = TABLES.iter().position(|m| m.im == im)?;
        self.tables[at]
            .get_or_init(|| {
                let bytes = self.files.bytes(at)?;
                TableDictionary::new(CodeTable::open(bytes, false).ok()?).ok()
            })
            .as_ref()
    }

    /// `strokeIndex()`: None without the strokes.
    pub fn stroke_index(&'d self) -> Option<&'d StrokeIndex<'d, 'd>> {
        self.stroke_index.get_or_init(|| self.strokes.map(|s| StrokeIndex::new(s, self.mainland))).as_ref()
    }

    /// `strokeWords()`: None without the strokes.
    pub fn stroke_words(&'d self) -> Option<&'d StrokeWords<'d, 'd>> {
        self.stroke_words.get_or_init(|| self.strokes.map(|s| StrokeWords::of(s, self.data, self.index))).as_ref()
    }

    /// `charSyllables`: each character's readings, as 联想 reads a learned word.
    pub fn char_readings(&'d self) -> &'d CharReadings {
        self.char_readings.get_or_init(|| char_readings_of(&self.data.dictionary, &self.data.vocabulary))
    }

    pub fn data(&self) -> &'d PinyinData<'d> {
        self.data
    }

    /// The table files' characters beyond the BMP, each table read whether or not it is in use (`beyondBasic`).
    pub fn beyond_basic(&'d self, into: &mut std::collections::HashSet<i32>) {
        for m in &TABLES {
            let Some(t) = self.table(m.im) else { continue };
            for i in 0..t.size() {
                super::queries::beyond_basic(&t.text(i), into);
            }
        }
    }
}

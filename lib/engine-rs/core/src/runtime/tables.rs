// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The table input methods' state that outlives their sessions (`TableRegistry.kt`): each table's remembered words
//! and the user's words coded by its rules, shared by every session of it; and the 拼 key's state per table. Words
//! are coded at once, as the Kotlin registry does with an in-place executor; a merged dictionary's index
//! ([CodedIndex]) is opened or built on the warm-up executor, in place without one.

use super::factory::Parts;
use super::learner::Learner;
use super::lexicon::Lexicon;
use super::shelf::Shelf;
use crate::data::{Bytes, CodeTable, DataError};
use crate::platform::UserFiles;
use crate::stroke::Strokes;
use crate::stroke::word_file::{Making, WordFile};
use crate::table::Coded;
use crate::table::coded_index::{self, CodedIndex, Indexing, Make};
use crate::table::{CodedWords, SavedPhrases, SharedWords, TableDictionary, TableOptions, coded_words};
use crate::text::{Text, code_point_count};
use crate::user::UserModel;
use crate::user::dictionary_file::DictionaryFile;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::{Arc, Weak};

/// `TableRegistry.Table`: a table's dictionary and remembered words, and its user's words as last coded. The dictionary
/// owns its file's bytes: letting go of the table frees them once its sessions are gone.
pub struct Table<'d> {
    pub dictionary: Rc<TableDictionary<'d>>,
    pub saved: Rc<SavedPhrases<'d>>,
    coded: Rc<RefCell<Coding>>,
    im: String,
    // the merged file's words coded for this table
    indexing: RefCell<Indexing<Weak<DictionaryFile<'d>>>>,
}

// what [Table] keeps of the user's words coded for it, and the counts they were coded at
struct Coding {
    // the dictionaries' words per model: the model made, its listings less add()s, and what that made
    made: Option<Listed>,
    listed: Option<Rc<CodedWords>>,
    later: Option<Rc<CodedWords>>,
    own: Option<Rc<CodedWords>>,
    // added by hand, coded apart from the listed: whether a lone code commits itself must not wait on them
    added: Option<Rc<CodedWords>>,
    added_at: i32,
    added_places: HashMap<Text, usize>,
    coded_for: Option<u64>,
    listed_at: i32,
    listed_from: usize,
    later_to: Option<usize>,
    own_at: i32,
    // kept over the table being let go, and not asked since
    back: bool,
}

impl Default for Coding {
    fn default() -> Self {
        Coding {
            made: None,
            listed: None,
            later: None,
            own: None,
            added: None,
            added_at: -1,
            added_places: HashMap::new(),
            coded_for: None,
            listed_at: -1,
            listed_from: 0,
            later_to: None,
            own_at: -1,
            back: false,
        }
    }
}

// `Listed`: the coded words, keyed by the model made and its listings less add()s, and the listings and add()s read at
struct Listed {
    key: (u64, i32),
    words: Rc<CodedWords>,
    at: i32,
    from: usize,
}

/// `TableRegistry`: each table read at first need and kept with its remembered words.
#[derive(Default)]
pub struct TableRegistry<'d> {
    tables: RefCell<BTreeMap<String, Rc<Table<'d>>>>,
    // the last table let go, with the user's words as it had them coded: 100 000 are 2.5 MB, and 100 ms to code again.
    // No other table's, which an iPhone's keyboard has no room for
    coded: RefCell<Option<(String, Rc<RefCell<Coding>>)>>,
    look_ups: RefCell<HashMap<String, Rc<Cell<bool>>>>,
    warm_ups: RefCell<Option<Arc<dyn crate::store::Executor>>>,
    // the merged file's words by their characters' strokes, for 笔画; None where there is no file to open
    by_strokes: RefCell<Indexing<Weak<DictionaryFile<'d>>, Option<Arc<WordFile>>>>,
    // the record's id and table words' version each table's old words were last converted at
    converted: RefCell<HashMap<String, (u64, i64)>>,
}

impl<'d> TableRegistry<'d> {
    /// `table(im)`: None where the shelf has no such table, Err where it cannot be read.
    pub fn table(
        &self,
        im: &str,
        shelf: &Shelf<'d>,
        learner: &mut Learner,
        reading_of: &dyn Fn(&[u16]) -> Option<crate::text::Text>,
    ) -> Result<Option<Rc<Table<'d>>>, super::LoadError> {
        let im16 = crate::text::u16s(im);
        // again whenever the old words change: a restored backup brings them
        let convert = |log: &crate::learn::control::learning_control::SharedLog, d: &TableDictionary<'d>| {
            let mut l = super::learner::locked(log);
            let at = |l: &crate::learn::LearnLog| (l.state().id, l.state().table_words_version);
            if self.converted.borrow().get(im) == Some(&at(&l)) {
                return;
            }
            let codes = |k: &crate::learn::state::TableWordKey| k.0 == im16 && d.encode(&k.2).is_some_and(|c| c == k.1);
            l.convert_table_words(&codes, reading_of);
            self.converted.borrow_mut().insert(im.to_string(), at(&l));
        };
        let cached = self.tables.borrow().get(im).cloned();
        if let Some(t) = cached {
            convert(&learner.log(), &t.dictionary);
            return Ok(Some(t));
        }
        let Some(read) = shelf.table(im)? else { return Ok(None) };
        let dictionary: Rc<TableDictionary<'d>> = Rc::new(read);
        let log = learner.log();
        convert(&log, &dictionary);
        let saved = Rc::new(SavedPhrases::new(dictionary.clone(), crate::text::u16s(im), Some(log)));
        let kept = self.coded.borrow_mut().take().filter(|(k, _)| k == im);
        let coded = kept.map(|(_, c)| c).unwrap_or_default();
        let t = Rc::new(Table { dictionary, saved, coded, im: im.to_string(), indexing: RefCell::default() });
        self.tables.borrow_mut().insert(im.to_string(), t.clone());
        Ok(Some(t))
    }

    /// [im]'s table if read already.
    pub fn loaded(&self, im: &str) -> Option<Rc<Table<'d>>> {
        self.tables.borrow().get(im).cloned()
    }

    /// `versionChosen`: lets go of the other 五笔 version's tables once [wubi98] chose: their coded user words are tens
    /// of MB.
    pub fn version_chosen(&self, wubi98: bool) {
        let typed: std::collections::HashSet<&str> =
            super::im::TABLES.iter().map(|t| super::im::table_of(t, wubi98)).collect();
        self.tables.borrow_mut().retain(|k, _| typed.contains(k.as_str()));
        self.coded.borrow_mut().take_if(|(k, _)| !typed.contains(k.as_str()));
    }

    /// Lets go of [im]'s table, read anew at its next key; the user's words stay coded for it.
    pub fn let_go(&self, im: &str) {
        if let Some(t) = self.tables.borrow_mut().remove(im) {
            t.coded.borrow_mut().back = true;
            *self.coded.borrow_mut() = Some((im.to_string(), t.coded.clone()));
        }
    }

    /// `lookUpMode(im)`: the 拼 key's state, kept across remade sessions.
    pub fn look_up_mode(&self, im: &str) -> Rc<Cell<bool>> {
        self.look_ups.borrow_mut().entry(im.to_string()).or_default().clone()
    }

    /// Whether [im]'s 拼 is on now.
    pub fn looking_up(&self, im: &str) -> bool {
        self.look_ups.borrow().get(im).is_some_and(|c| c.get())
    }

    /// `closed`: each table loads again; an index being built is let go, writing nothing more.
    pub fn closed(&self) {
        self.let_go_indexes();
        self.tables.borrow_mut().clear();
        *self.coded.borrow_mut() = None;
    }

    /// Each merged file's index is asked for again at its next use.
    pub fn let_go_indexes(&self) {
        for t in self.tables.borrow().values() {
            t.indexing.borrow_mut().stop();
        }
        self.by_strokes.borrow_mut().stop();
    }

    /// Where a merged dictionary's index is built; in place for None.
    pub fn set_warm_ups(&self, executor: Option<Arc<dyn crate::store::Executor>>) {
        *self.warm_ups.borrow_mut() = executor;
    }

    /// `merged(table, im, model)`: [table]'s index of [file] in [dir], opened or built; None till then.
    fn merged(
        &self,
        table: &Table<'d>,
        file: &Arc<DictionaryFile<'d>>,
        bytes: Option<&'d Bytes>,
        dir: Indexes,
        on_error: &dyn Fn(std::io::Error),
    ) -> Option<Arc<CodedIndex>> {
        let name = index_name(&table.im);
        let executor = self.warm_ups.borrow().clone();
        let mut indexing = table.indexing.borrow_mut();
        let work = || match (&executor, table.dictionary.table().kept(), bytes) {
            // its own handles of both files: the work outlives this borrow
            (Some(_), Some(data), Some(merged)) => {
                let (data, merged) = (data.clone(), merged.clone());
                Make::Sent(Box::new(move |still: &dyn Fn() -> bool| {
                    let table =
                        CodeTable::owning(data.clone(), false).and_then(TableDictionary::new).map_err(invalid)?;
                    let file = DictionaryFile::open(&merged, false).map_err(invalid)?;
                    open_or_build(&table, &data, &file, &dir, &name, still)
                }))
            }
            _ => Make::Here(Box::new(move |still: &dyn Fn() -> bool| {
                let data = table.dictionary.table().bytes();
                open_or_build(&table.dictionary, data, file, &dir, &name, still)
            })),
        };
        indexing.get(Arc::downgrade(file), Weak::ptr_eq, executor.as_deref(), work, on_error)
    }

    /// 笔画's session is made: the index tried again if it could not be written.
    pub(super) fn retry_by_strokes(&self) {
        self.by_strokes.borrow_mut().retry();
    }

    /// The words of [file] by [strokes], for 笔画: opened or made in [dir] as a table's index; None till then.
    pub(super) fn merged_by_strokes(
        &self,
        strokes: &Strokes,
        file: &Arc<DictionaryFile<'d>>,
        bytes: Option<&'d Bytes>,
        dir: Indexes,
        on_error: &dyn Fn(std::io::Error),
    ) -> Option<Arc<WordFile>> {
        let executor = self.warm_ups.borrow().clone();
        let work = || {
            let (key, making) = (strokes_key(strokes, file), Making::new(strokes, file.size as usize));
            match (&executor, bytes) {
                (Some(_), Some(merged)) => {
                    let merged = merged.clone();
                    Make::Sent(Box::new(move |still: &dyn Fn() -> bool| {
                        let file = DictionaryFile::open(&merged, false).map_err(invalid)?;
                        by_strokes(making, &key, &file, &dir, still)
                    }))
                }
                _ => Make::Here(Box::new(move |still: &dyn Fn() -> bool| by_strokes(making, &key, file, &dir, still))),
            }
        };
        let mut indexing = self.by_strokes.borrow_mut();
        let made = indexing.get(Arc::downgrade(file), Weak::ptr_eq, executor.as_deref(), work, on_error)?;
        Option::clone(&made)
    }
}

/// Where the merged dictionaries' indexes are kept: files of [dir], [made] by the app where the keyboard has not the
/// memory for it, nor may write there (iPhone): it then opens those that fit and goes without the others.
#[derive(Clone)]
pub struct Indexes {
    pub dir: Arc<dyn UserFiles>,
    pub made: bool,
}

/// 笔画's index of the merged file, beside the tables' ([index_name]).
pub const STROKES_INDEX: &str = "merged.strokes.ymc";

/// Table [im]'s index of the merged file.
pub fn index_name(im: &str) -> String {
    format!("merged.{im}.ymc")
}

fn invalid(e: DataError) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, e.0)
}

/// [im]'s index of [file] in [dir], opened or built from the table's data.
pub fn make_index(im: &str, table: &[u8], file: &DictionaryFile, dir: Arc<dyn UserFiles>) -> std::io::Result<()> {
    let read = CodeTable::open(table, false).and_then(TableDictionary::new).map_err(invalid)?;
    open_or_build(&read, table, file, &Indexes { dir, made: false }, &index_name(im), &|| true).map(|_| ())
}

/// 笔画's index of [file] in [dir], opened or made.
pub fn make_strokes_index(strokes: &Strokes, file: &DictionaryFile, dir: Arc<dyn UserFiles>) -> std::io::Result<()> {
    let making = Making::new(strokes, file.size as usize);
    by_strokes(making, &strokes_key(strokes, file), file, &Indexes { dir, made: false }, &|| true).map(|_| ())
}

/// What [make_index] or [make_strokes_index] makes an index by, besides the merged file: with another table data or format,
/// the one there does not fit.
pub fn index_mark(im: &str, table: &[u8]) -> Result<String, DataError> {
    Ok(if im == super::im::STROKE {
        format!("{}-{:08x}", WordFile::VERSION, CodeTable::open(table, false)?.identity())
    } else {
        format!("{}-{:08x}", coded_index::VERSION, crate::data::crc32(table))
    })
}

fn strokes_key(strokes: &Strokes, file: &DictionaryFile) -> String {
    format!("{:08x}/{}/{}", strokes.table.identity(), file.size, file.stamp)
}

// words scored between two looks at whether the file is still wanted
const SCORED_AT_ONCE: usize = 1 << 16;

fn by_strokes(
    mut making: Making,
    key: &str,
    file: &DictionaryFile,
    dir: &Indexes,
    still: &dyn Fn() -> bool,
) -> std::io::Result<Option<Arc<WordFile>>> {
    let (dest, words) = (dir.dir.file(STROKES_INDEX), file.size as usize);
    if let Some(ready) = WordFile::cached(&*dest, key, words) {
        return Ok(Some(Arc::new(ready)));
    }
    if dir.made {
        return Ok(None);
    }
    loop {
        if !still() {
            return Ok(None);
        }
        if making.is_done() {
            break;
        }
        making.work(file, SCORED_AT_ONCE, |place| file.score(place as i32));
    }
    WordFile::keep(&*dest, key, words, &making.file(file, key)).map(|made| Some(Arc::new(made)))
}

// the index if built for this table data and file, else built; stopped or not to be built here, none
fn open_or_build(
    table: &TableDictionary,
    data: &[u8],
    file: &DictionaryFile,
    dir: &Indexes,
    name: &str,
    still: &dyn Fn() -> bool,
) -> std::io::Result<CodedIndex> {
    let key = format!("{}/{}/{}", crate::data::crc32(data), file.size, file.stamp);
    if let Some(index) = CodedIndex::open(&*dir.dir.file(name), &key) {
        return Ok(index);
    }
    if dir.made {
        return Ok(CodedIndex::none());
    }
    Ok(CodedIndex::build(table, file, &*dir.dir, name, &key, still)?.unwrap_or_else(CodedIndex::none))
}

/// `shared(table, im)` and, while habits are off, `dictionariesOnly`: blocks and forgets as the user's lexicon has
/// them, and with habits on the user's words coded for [Table]: theirs, the listed, those added since.
pub struct Shared<'d> {
    table: Rc<Table<'d>>,
    parts: Parts<'d>,
    // habits off: none of the user's own
    dictionaries_only: bool,
}

impl<'d> Shared<'d> {
    pub fn new(table: Rc<Table<'d>>, parts: Parts<'d>, dictionaries_only: bool) -> Self {
        Shared { table, parts, dictionaries_only }
    }

    /// `prepare`: at a session's making, not on the key reaching a lone code.
    pub fn prepare(&self) {
        if !self.dictionaries_only {
            self.coded();
            self.added();
        }
        self.table.indexing.borrow_mut().retry();
        self.merged_now();
    }

    /// `mergedNow()`: the table's index of the merged file the user model has (the fresh one while habits are off).
    fn merged_now(&self) -> Option<(Arc<CodedIndex>, Arc<DictionaryFile<'d>>)> {
        let (file, bytes, dir, on_error) = {
            let mut learner = self.parts.learner.borrow_mut();
            let mut lexicon = self.parts.lexicon.borrow_mut();
            let home =
                if self.dictionaries_only { lexicon.fresh_user(&mut learner) } else { lexicon.user(&mut learner) };
            let file = home.borrow().as_ref()?.model.merged()?.clone();
            let dir = lexicon.indexes()?;
            (file.clone(), lexicon.merged_bytes(&file), dir, lexicon.on_error())
        };
        let index = self.parts.tables.merged(&self.table, &file, bytes, dir, &|e| on_error(e))?;
        Some((index, file))
    }

    // [f] over the model as installed, what was coded for another model let go (`model()`); None while it is lent
    fn with_model<T>(&self, f: impl FnOnce(&UserModel<'d>, &Lexicon<'d>, &mut Coding) -> T) -> Option<T> {
        let mut learner = self.parts.learner.borrow_mut();
        let mut lexicon = self.parts.lexicon.borrow_mut();
        let home = lexicon.user(&mut learner);
        let side = home.borrow();
        let model = &side.as_ref()?.model;
        let made = lexicon.made();
        let mut c = self.table.coded.borrow_mut();
        if c.coded_for != Some(made) {
            c.listed = None;
            c.own = None;
            c.coded_for = Some(made);
        }
        Some(f(model, &lexicon, &mut c))
    }

    // `own()`: the user's typed and made words as of the model's changes; only the texts changed since coded anew,
    // all of them past what the model keeps (a word made must not cost its next key 30 ms with 50,000 of them)
    fn own_in(&self, model: &UserModel<'d>, c: &mut Coding) -> Rc<CodedWords> {
        let at = model.own_texts_changed();
        let changed = if c.own_at == at { Some(Vec::new()) } else { model.own_texts_changed_since(c.own_at) };
        match (c.own.as_mut(), changed) {
            (Some(o), Some(texts)) if !texts.is_empty() => {
                Rc::make_mut(o).recode(&self.table.dictionary, &texts, |t| model.own_text_at(t))
            }
            (Some(_), Some(_)) => {}
            _ => {
                let own = CodedWords::new(&self.table.dictionary, |put| model.own_texts().iter().for_each(|t| put(t)));
                c.own = Some(Rc::new(own));
            }
        }
        c.own_at = at;
        c.own.clone().expect("coded")
    }

    fn none(&self) -> Rc<CodedWords> {
        Rc::default()
    }

    // own, listed and later, as the registry codes them for the model now
    fn coded(&self) -> [Rc<CodedWords>; 3] {
        // asked first: the model is borrowed below
        let index = self.merged_now();
        self.with_model(|model, lexicon, c| self.coded_in(model, lexicon, c, index.as_ref()))
            .unwrap_or_else(|| [self.none(), self.none(), self.none()])
    }

    fn coded_in(
        &self,
        model: &UserModel<'d>,
        lexicon: &Lexicon<'d>,
        c: &mut Coding,
        index: Option<&(Arc<CodedIndex>, Arc<DictionaryFile<'d>>)>,
    ) -> [Rc<CodedWords>; 3] {
        let made = lexicon.made();
        let since = lexicon.listed_since();
        let dictionary = &*self.table.dictionary;
        let own = self.own_in(model, c);
        // a table read anew has the words added since among the others by place, not after them
        if std::mem::take(&mut c.back) && c.made.as_ref().is_some_and(|l| l.from != since.len()) {
            (c.made, c.listed) = (None, None);
        }
        // recoded only once words were listed other than by add()
        let unchanged = model.listings - c.listed_at == since.len() as i32 - c.listed_from as i32;
        let listed = match &c.listed {
            Some(l) if unchanged => l.clone(),
            _ => {
                let key = (made, model.listings - since.len() as i32);
                let (words, at, from) = match &c.made {
                    Some(l) if l.key == key => (l.words.clone(), l.at, l.from),
                    _ => {
                        // before the new, not beside it
                        (c.made, c.listed) = (None, None);
                        let w = Rc::new(CodedWords::new(dictionary, |put| model.for_each_listed(put)));
                        c.made = Some(Listed { key, words: w.clone(), at: model.listings, from: since.len() });
                        (w, model.listings, since.len())
                    }
                };
                if c.listed_at != at || c.listed_from != from {
                    c.listed_at = at;
                    c.listed_from = from;
                    c.later = None;
                }
                c.listed = Some(words.clone());
                words
            }
        };
        let later = match &c.later {
            Some(l) if c.later_to == Some(since.len()) => l.clone(),
            _ => {
                let elsewhere = |t: &[u16]| {
                    dictionary.encode(t).is_some_and(|code| {
                        listed.has(&code, t) || index.is_some_and(|(i, file)| i.has(&code, t, file))
                    })
                };
                let texts = &since[c.listed_from.min(since.len())..];
                let l = Rc::new(CodedWords::new(dictionary, |put| {
                    texts.iter().filter(|t| !elsewhere(t)).for_each(|t| put(t))
                }));
                c.later = Some(l.clone());
                c.later_to = Some(since.len());
                l
            }
        };
        [own, listed, later]
    }

    // the hand-added words, coded at once
    fn added(&self) -> Rc<CodedWords> {
        let lexicon = self.parts.lexicon.borrow();
        let mut c = self.table.coded.borrow_mut();
        let at = lexicon.added_changes();
        if let Some(a) = &c.added
            && c.added_at == at
        {
            return a.clone();
        }
        let texts = lexicon.added_texts();
        let a = Rc::new(CodedWords::new(&self.table.dictionary, |put| texts.iter().for_each(|t| put(t))));
        c.added_places = texts.into_iter().enumerate().map(|(i, t)| (t, i)).collect();
        c.added = Some(a.clone());
        c.added_at = at;
        a
    }

    // [words] under [code] or longer ones, and the merged file's under [code] itself
    fn with_exact(&self, code: &[u16], mut words: Vec<Coded>) -> Vec<Coded> {
        let merged = self.merged_now().map(|(i, file)| i.exact(code, &file)).unwrap_or_default();
        if !merged.is_empty() {
            words.extend(merged);
            let mut seen = std::collections::HashSet::new();
            words.retain(|w| seen.insert(w.clone()));
        }
        words
    }

    fn own(&self) -> Rc<CodedWords> {
        self.with_model(|model, _, c| self.own_in(model, c)).unwrap_or_else(|| self.none())
    }
}

impl SharedWords for Shared<'_> {
    // an added word also in the file comes from both: offered once
    fn words(&self, prefix: &[u16]) -> Vec<Coded> {
        let words = if self.dictionaries_only {
            Vec::new()
        } else {
            self.coded().iter().flat_map(|c| c.words(prefix)).collect()
        };
        self.with_exact(prefix, words)
    }

    // the user's own copied, as a ranking that held them would have them all copied for a word learned
    fn by_length<'a>(&self, prefix: &[u16]) -> (Vec<Coded>, Box<dyn Iterator<Item = Coded> + 'a>)
    where
        Self: 'a,
    {
        let longer = self.longer(prefix, true);
        if self.dictionaries_only {
            return (self.words(prefix), longer);
        }
        let (words, listed) = coded_words::by_length(self.coded(), prefix);
        (self.with_exact(prefix, words), coded_words::merged(listed, longer))
    }

    // never a dictionary's or an import's
    fn mine(&self, code: &[u16]) -> Vec<Coded> {
        if self.dictionaries_only {
            return Vec::new();
        }
        let mut out: Vec<Text> = self.own().under(code).map(<[u16]>::to_vec).collect();
        for t in self.added().under(code) {
            if !out.iter().any(|o| o == t) {
                out.push(t.to_vec());
            }
        }
        out.into_iter().map(|t| (code.to_vec(), t)).collect()
    }

    fn added_at(&self, text: &[u16]) -> Option<usize> {
        if self.dictionaries_only {
            return None;
        }
        self.added();
        self.table.coded.borrow().added_places.get(text).copied()
    }

    fn longer<'a>(&self, prefix: &[u16], by_length: bool) -> Box<dyn Iterator<Item = Coded> + 'a>
    where
        Self: 'a,
    {
        match self.merged_now() {
            Some((index, file)) => index.longer(prefix, by_length, file),
            None => Box::new(std::iter::empty()),
        }
    }

    fn leads_anywhere(&self, prefix: &[u16]) -> bool {
        (!self.dictionaries_only && self.coded().iter().any(|c| c.leads_anywhere(prefix)))
            || self.merged_now().is_some_and(|(i, _)| i.leads_anywhere(prefix))
    }

    fn held(&self) -> usize {
        self.merged_now().map_or(0, |(index, _)| Arc::as_ptr(&index) as usize)
    }

    fn each_leads(&self, prefixes: &[Text]) -> Vec<bool> {
        if prefixes.is_empty() {
            return Vec::new();
        }
        let coded = (!self.dictionaries_only).then(|| self.coded());
        let merged = self.merged_now();
        let leads = |p: &Text| {
            coded.iter().flatten().any(|c| c.leads_anywhere(p))
                || merged.as_ref().is_some_and(|(i, _)| i.leads_anywhere(p))
        };
        prefixes.iter().map(leads).collect()
    }

    fn under(&self, codes: &[Text]) -> Vec<Coded> {
        let coded = (!self.dictionaries_only).then(|| self.coded());
        let merged = self.merged_now();
        let mut seen = std::collections::HashSet::new();
        let of = |code: &Text| -> Vec<Coded> {
            let own = coded.iter().flatten().flat_map(|c| c.under(code)).map(|t| (code.clone(), t.to_vec()));
            own.chain(merged.iter().flat_map(|(i, file)| i.exact(code, file))).collect()
        };
        codes.iter().flat_map(of).filter(|w| seen.insert(w.clone())).collect()
    }

    fn mine_under(&self, codes: &[Text]) -> Vec<Coded> {
        if self.dictionaries_only {
            return Vec::new();
        }
        let (own, added) = (self.own(), self.added());
        let of = |code: &Text| -> Vec<Coded> {
            let added = added.under(code).filter(|t| !own.has(code, t));
            own.under(code).chain(added).map(|t| (code.clone(), t.to_vec())).collect()
        };
        codes.iter().flat_map(of).collect()
    }

    fn going_on<'a>(&self, prefixes: &[Text]) -> Vec<Box<dyn Iterator<Item = Coded> + 'a>>
    where
        Self: 'a,
    {
        let coded = (!self.dictionaries_only).then(|| self.coded());
        let merged = self.merged_now();
        let mut out = Vec::new();
        for p in prefixes {
            let words = coded.iter().flatten().flat_map(|c| c.words(p)).collect();
            out.push(crate::table::longer_first(words, p.len()));
            out.extend(merged.iter().map(|(i, file)| i.longer(p, true, file.clone())));
        }
        out
    }

    // the gate besides isBlockedWord (two characters at least): a lone held character is held too
    fn blocked(&self, text: &[u16]) -> bool {
        let mut lexicon = self.parts.lexicon.borrow_mut();
        lexicon.is_blocked_word(text) || lexicon.gate().holds(text)
    }

    fn blockable(&self, text: &[u16]) -> bool {
        code_point_count(text) >= 2 && super::factory::pinyin_of(&self.parts.assets, text).is_some()
    }
}

/// `sameCode`: of [texts], those [table] cannot type, each with the table word that commits first: a shorter code
/// of theirs is a lone, whole, self-committing entry under [options], not [hidden] there and joined by none of the
/// user's, so typing stops there. In [texts]' order, each once.
pub fn same_code(
    table: &Table<'_>,
    shared: &dyn SharedWords,
    options: &TableOptions,
    texts: &[Text],
    hidden: &dyn Fn(&[u16], &[u16]) -> bool,
) -> Vec<(Text, Text)> {
    if !options.auto_select || options.auto_select_length == 0 {
        return Vec::new();
    }
    let dictionary = &*table.dictionary;
    if dictionary.rules.is_empty() {
        return Vec::new();
    }
    // a blocked word joins nothing: the session leaves it out before a lone entry commits
    let joined = |code: &[u16]| -> Vec<Text> {
        let saved = table.saved.saved(code).into_iter().map(|(_, t)| t);
        let mine = shared.mine(code).into_iter().map(|(_, t)| t);
        saved.chain(mine).filter(|t| !shared.blocked(t)).collect()
    };
    let mut out: Vec<(Text, Text)> = Vec::new();
    for text in texts {
        if let Some(word) = cut_short(dictionary, options, text, hidden, &joined, &|t| shared.blocked(t)) {
            // toMap: a text again keeps its place, its last word
            match out.iter_mut().find(|(t, _)| t == text) {
                Some(e) => e.1 = word,
                None => out.push((text.clone(), word)),
            }
        }
    }
    out
}

// `cutShort`: the lone word under a self-committing code shorter than [text]'s; None if none. A whole code's lone
// word is no bar: the user's word joins it
fn cut_short(
    dictionary: &TableDictionary<'_>,
    options: &TableOptions,
    text: &[u16],
    hidden: &dyn Fn(&[u16], &[u16]) -> bool,
    joined: &dyn Fn(&[u16]) -> Vec<Text>,
    blocked: &dyn Fn(&[u16]) -> bool,
) -> Option<Text> {
    if code_point_count(text) < 2 {
        return None;
    }
    let code = dictionary.encode(text)?;
    if (1..=code.len()).any(|n| dictionary.contains(&code[..n], text)) {
        return None;
    }
    let from = if options.auto_select_length < 0 { 1 } else { options.auto_select_length as usize };
    let until = code.len().min(dictionary.max_length + 1);
    for n in from..until {
        let prefix = &code[..n];
        if !dictionary.match_pinyin(prefix, true).is_empty() {
            continue;
        }
        let coded = dictionary.matches(prefix, None);
        if coded.iter().any(|&i| dictionary.code(i) != prefix) {
            continue;
        }
        let mut texts: Vec<Text> = Vec::new();
        for &i in &coded {
            let t = dictionary.text(i);
            if !texts.contains(&t) {
                texts.push(t);
            }
        }
        texts.retain(|t| !hidden(prefix, t));
        if texts.len() != 1 {
            continue;
        }
        let lone = texts.remove(0);
        // blocked everywhere it commits no more, though nothing joins it
        if blocked(&lone) {
            continue;
        }
        if joined(prefix).iter().all(|t| *t == lone || hidden(prefix, t)) {
            return Some(lone);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::StdFiles;

    #[test]
    fn an_index_no_more_wanted_is_not_written_wherever_it_stops() {
        let read = |f: &str| std::fs::read(format!("{}/../parity/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let (table, merged) = (read("engine/files/engine/stroke.data"), read("user/merged.ymd"));
        let strokes = Strokes::new(CodeTable::open(&table, true).unwrap(), Box::new(|_| 0.0)).unwrap();
        let file = DictionaryFile::open(&merged, true).unwrap();
        let at = std::env::temp_dir().join(format!("youmo-by-strokes-{}", std::process::id()));
        std::fs::create_dir_all(&at).unwrap();
        let dir = Indexes { dir: Arc::new(StdFiles::new(&at)), made: false };
        let mut stopped = 0;
        loop {
            let asked = Cell::new(0);
            let still = || asked.replace(asked.get() + 1) < stopped;
            let making = Making::new(&strokes, file.size as usize);
            if by_strokes(making, "k", &file, &dir, &still).unwrap().is_some() {
                break;
            }
            assert_eq!(std::fs::read_dir(&at).unwrap().count(), 0, "stopped at the {stopped}th asking");
            stopped += 1;
        }
        // before each of the four pieces, and before it is written
        assert_eq!(stopped, 5);
        assert!(at.join(STROKES_INDEX).exists());
        std::fs::remove_dir_all(&at).unwrap();
    }
}

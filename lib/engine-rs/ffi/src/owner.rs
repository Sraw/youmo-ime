//! What the binding owns, as layered self-cells: the app's files mapped from the descriptors it hands over with
//! pinyin's data read over them (the rest read at its first ask), the indexes over the data, what borrows the
//! indexes, and the engine over all of it. Only the last layer has a lifetime the compiler cannot shorten, so it
//! alone is not covariant.

use crate::error::{EngineError, Unavailable, io_error};
use crate::listener::{EngineListener, Opened as Answer};
use memmap2::{Mmap, MmapOptions};
use self_cell::self_cell;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};
use youmo_engine::PinyinData;
use youmo_engine::data::{Bytes, CharInfo, CodeTable, WordIndex};
use youmo_engine::english::EnglishData;
use youmo_engine::learn::clock::LearnClock;
use youmo_engine::pinyin::LatinWords;
use youmo_engine::platform::UserFiles;
use youmo_engine::rerank::SentenceModel;
use youmo_engine::rerank::kernel::MatrixKernel;
use youmo_engine::runtime::Engines;
use youmo_engine::runtime::assets::{Blobs, EngineAssets, Lazy, Mappings, MergedFiles, files};
use youmo_engine::runtime::latin_sync::UserLatin;
use youmo_engine::runtime::learner::OnError;
use youmo_engine::runtime::lexicon::Additions;
use youmo_engine::runtime::shelf::Shelf;
use youmo_engine::runtime::upkeep::Start;
use youmo_engine::session::Clock;
use youmo_engine::session::predictions::ModelWords;
use youmo_engine::stroke::Strokes;
use youmo_engine::stroke::char_score;
use youmo_os_file::FileId;

/// [path] through the listener, mapped: the descriptor is owned from the first step, so it closes however this ends.
pub fn map(listener: &dyn EngineListener, path: &str) -> io::Result<Bytes> {
    let region = open_region(listener, path)?;
    region.map(path)
}

/// [length] bytes of [file] at [offset], mapped: the text pack's `pinyin.data` for a compile outside the engine.
pub fn map_region(file: File, offset: u64, length: u64, path: &str) -> io::Result<Bytes> {
    Region { file, offset, length }.map(path)
}

/// The whole file at [path], mapped.
pub fn map_file(path: &Path) -> io::Result<Bytes> {
    let file = File::open(path)?;
    let length = file.metadata()?.len();
    map_region(file, 0, length, &path.to_string_lossy())
}

// a file as the listener opened it: the descriptor owned, and where in the file the data is
struct Region {
    file: File,
    offset: u64,
    length: u64,
}

/// A file the app [opened], mapped.
#[cfg(feature = "binding")]
pub(crate) fn map_opened(opened: Answer, path: &str) -> io::Result<Bytes> {
    region_of(opened, path)?.map(path)
}

fn open_region(listener: &dyn EngineListener, path: &str) -> io::Result<Region> {
    region_of(listener.open(path.to_string()), path)
}

fn region_of(opened: Answer, path: &str) -> io::Result<Region> {
    match opened {
        Answer::Region { fd, offset, length } => {
            if fd < 0 {
                return Err(io::Error::new(io::ErrorKind::NotFound, format!("{path}: no descriptor")));
            }
            // SAFETY: the listener hands the descriptor over; nothing else closes or uses it
            let file = unsafe { youmo_os_file::from_descriptor(fd) };
            Ok(Region { file, offset, length })
        }
        Answer::Missing { message } => Err(io::Error::new(io::ErrorKind::NotFound, format!("{path}: {message}"))),
        Answer::Unavailable { kind, status } => Err(io::Error::other(Unavailable { kind, status })),
    }
}

impl Region {
    fn map(&self, path: &str) -> io::Result<Bytes> {
        Ok(self.mapping(path)?.map_or_else(|| Bytes::Owned(Vec::new()), |m| Bytes::Shared(m)))
    }

    // none for an empty region, which maps nothing
    fn mapping(&self, path: &str) -> io::Result<Option<Arc<Mmap>>> {
        if self.length == 0 {
            return Ok(None);
        }
        // a page past the file's end faults when read (SIGBUS, no unwinding): the length may come from a file
        // since renamed over the one the descriptor holds
        let size = self.file.metadata()?.len();
        if self.offset.checked_add(self.length).is_none_or(|end| end > size) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{path}: {} bytes at {} past the file's {size}", self.length, self.offset),
            ));
        }
        let length = usize::try_from(self.length).map_err(|_| io::Error::other(format!("{path}: too long")))?;
        // SAFETY: the app's data files are read-only, replaced only by a new file, never written in place; the
        // region lies within the file, checked above
        let map = unsafe { MmapOptions::new().offset(self.offset).len(length).map(&self.file) }?;
        Ok(Some(Arc::new(map)))
    }

    // the file and the region of it: equal only for the same file, unchanged, the same part of it
    fn identity(&self) -> io::Result<Identity> {
        let m = self.file.metadata()?;
        Ok((FileId::of(&self.file)?, m.len(), m.modified().ok(), self.offset, self.length))
    }
}

type Identity = (FileId, u64, Option<SystemTime>, u64, u64);

type Shared = dyn AsRef<[u8]> + Send + Sync;

/// The optional files read at need (`Blobs`): each mapping handed out again while the engine holds it, let go with
/// the engine's last hold (a table switched away from, a scan's file); a failure not kept, so the next ask tries again.
pub struct FdBlobs {
    listener: Arc<dyn EngineListener>,
    // every name mapped so far, for the self-check; none for an empty file
    mapped: RefCell<HashMap<String, Option<Weak<Shared>>>>,
}

impl FdBlobs {
    pub fn new(listener: Arc<dyn EngineListener>) -> Self {
        FdBlobs { listener, mapped: RefCell::default() }
    }

    /// The names mapped so far, for the app's self-check.
    pub fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.mapped.borrow().keys().cloned().collect();
        v.sort();
        v
    }
}

impl Blobs for FdBlobs {
    fn load(&self, name: &str) -> io::Result<Bytes> {
        if let Some(b) = self.mapped.borrow().get(name).and_then(|w| w.as_ref()?.upgrade()) {
            return Ok(Bytes::Shared(b));
        }
        let b = map(&*self.listener, name)?;
        let held = match &b {
            Bytes::Shared(a) => Some(Arc::downgrade(a)),
            Bytes::Owned(_) => None,
        };
        self.mapped.borrow_mut().insert(name.to_string(), held);
        Ok(b)
    }
}

#[cfg(test)]
impl FdBlobs {
    /// Whether [name]'s mapping is still held.
    pub fn holds(&self, name: &str) -> bool {
        self.mapped.borrow().get(name).is_some_and(|w| w.as_ref().is_some_and(|w| w.strong_count() > 0))
    }
}

/// The merged dictionaries' files, each mapped at its first ask and kept: a remade user model may still read one.
/// Known by the file, not the path: the app makes the file again under the same name, so an ask maps what is
/// there now and hands back an earlier mapping only of that same file. A file made again lets the earlier one's
/// pages go; its disk space, the old file being unlinked, comes back only as the engine closes.
pub struct Merged {
    listener: Arc<dyn EngineListener>,
    mapped: Mappings<(String, Identity)>,
    // each path's latest mapping, whose pages its successor lets go
    latest: RefCell<HashMap<String, Arc<Mmap>>>,
    released: Cell<usize>,
}

impl Merged {
    fn new(listener: Arc<dyn EngineListener>) -> Merged {
        Merged { listener, mapped: Mappings::default(), latest: RefCell::default(), released: Cell::new(0) }
    }
}

impl MergedFiles for Merged {
    fn map(&self, path: &str) -> io::Result<&Bytes> {
        let region = open_region(&*self.listener, path)?;
        let key = (path.to_string(), region.identity()?);
        let mut fresh = None;
        let bytes = self.mapped.get_or_add(
            |k, _| *k == key,
            || {
                let m = region.mapping(path)?;
                fresh = m.clone();
                Ok((key.clone(), m.map_or_else(|| Bytes::Owned(Vec::new()), |m| Bytes::Shared(m))))
            },
        )?;
        if let Some(m) = fresh
            && let Some(old) = self.latest.borrow_mut().insert(path.to_string(), m)
        {
            // SAFETY: a read-only shared mapping of a file never written in place: a page dropped is read from the
            // file again at its next touch, so the bytes a reader holds do not change
            #[cfg(unix)]
            let _ = unsafe { old.unchecked_advise(memmap2::UncheckedAdvice::DontNeed) };
            // Windows has no such advice for a file's pages: they go with the old mapping's last reader
            #[cfg(not(unix))]
            drop(old);
            self.released.set(self.released.get() + 1);
        }
        Ok(bytes)
    }
}

#[cfg(test)]
impl Merged {
    pub fn over(listener: Arc<dyn EngineListener>) -> Merged {
        Merged::new(listener)
    }

    pub fn count(&self) -> usize {
        self.mapped.len()
    }

    /// The mappings whose pages a later one let go.
    pub fn released(&self) -> usize {
        self.released.get()
    }
}

/// The files the engine is made over, mapped as it starts; nothing in them read yet.
pub struct Files {
    pinyin: Bytes,
    english: Option<Bytes>,
    stroke: Option<Bytes>,
    char_info: Option<Bytes>,
    small: Option<Bytes>,
    large: Option<Bytes>,
    blobs: FdBlobs,
    merged: Merged,
    kernel: &'static dyn MatrixKernel,
    tell: OnError,
    small_ahead: Option<JoinHandle<ModelRead>>,
}

// the small model read on a thread of its own: its error as told; a panic as it was, to unwind where it is asked
type ModelRead = Result<ModelFile, String>;

impl Files {
    /// pinyin.data must be there; the others are none when missing, told when they fail otherwise, as Kotlin's
    /// `readOr`.
    pub fn open(
        listener: Arc<dyn EngineListener>,
        kernel: &'static dyn MatrixKernel,
        tell: OnError,
    ) -> Result<Files, EngineError> {
        let pinyin = map(&*listener, files::PINYIN_DATA).map_err(|e| io_error(files::PINYIN_DATA, &e))?;
        let optional = |name: &str| match map(&*listener, name) {
            Ok(b) => Some(b),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => {
                tell(io::Error::new(e.kind(), format!("{name}: {e}")));
                None
            }
        };
        Ok(Files {
            english: optional(files::ENGLISH_DATA),
            stroke: optional(files::STROKE_DATA),
            char_info: optional(files::CHAR_INFO_DATA),
            small: optional(files::SENTENCE_MODEL),
            large: optional(files::LARGE_MODEL),
            blobs: FdBlobs::new(listener.clone()),
            merged: Merged::new(listener),
            pinyin,
            kernel,
            tell,
            small_ahead: None,
        })
    }

    /// The small model read from now on a thread of its own, its first ask waiting for it: the read (~80 ms on a
    /// phone) is then off the engine's thread, where it would hold the first key. Once; nothing without the model.
    pub fn read_small_ahead(&mut self) {
        let (Some(bytes), None) = (&self.small, &self.small_ahead) else { return };
        let (bytes, kernel) = (bytes.clone(), self.kernel);
        let read = move || {
            ModelFile::try_new(bytes, |b| SentenceModel::load_with(b, false, kernel)).map_err(|e| e.to_string())
        };
        self.small_ahead = std::thread::Builder::new().name("engine-model".to_string()).spawn(read).ok();
    }

    /// The small model's read ahead given up: its model let go once read, as a level that reads none keeps none.
    pub fn unread_small(&mut self) {
        self.small_ahead = None;
    }

    #[cfg(test)]
    pub fn reads_small_ahead(&self) -> bool {
        self.small_ahead.is_some()
    }

    /// pinyin.data's bytes, for [PinyinFile::read] on any thread.
    pub fn pinyin(&self) -> Bytes {
        self.pinyin.clone()
    }

    /// The files mapped so far by name, those mapped at the start that were there and the blobs read since: G12's
    /// self-check through the switch's `get`.
    pub fn names(&self) -> Vec<String> {
        let opened = [
            (files::ENGLISH_DATA, self.english.is_some()),
            (files::STROKE_DATA, self.stroke.is_some()),
            (files::CHAR_INFO_DATA, self.char_info.is_some()),
            (files::SENTENCE_MODEL, self.small.is_some()),
            (files::LARGE_MODEL, self.large.is_some()),
        ];
        let mut v: Vec<String> = std::iter::once(files::PINYIN_DATA)
            .chain(opened.iter().filter(|(_, at)| *at).map(|(n, _)| *n))
            .map(str::to_string)
            .chain(self.blobs.names())
            .collect();
        v.sort();
        v.dedup();
        v
    }
}

self_cell!(
    /// pinyin's data over its file: read apart from the rest, on a thread of its own as the engine starts.
    pub struct PinyinFile {
        owner: Bytes,
        #[covariant]
        dependent: PinyinData,
    }
);

impl PinyinFile {
    /// Unverified, as the app's `EngineAssets.pinyinData`: the pack is signed and checked as it is imported.
    pub fn read(bytes: Bytes) -> Result<PinyinFile, EngineError> {
        PinyinFile::try_new(bytes, |b| PinyinData::open(b, false))
            .map_err(|e| EngineError::Data { file: files::PINYIN_DATA.to_string(), reason: e.to_string() })
    }
}

self_cell!(
    struct EnglishFile {
        owner: Bytes,
        #[covariant]
        dependent: EnglishData,
    }
);

self_cell!(
    struct CharInfoFile {
        owner: Bytes,
        #[covariant]
        dependent: CharInfo,
    }
);

self_cell!(
    struct ModelFile {
        owner: Bytes,
        #[covariant]
        dependent: SentenceModel,
    }
);

// a file mapped at the start, read at its first ask and kept, as Kotlin's `by lazy` reads; a failure told once
struct AtNeed<C> {
    bytes: Option<Bytes>,
    read: OnceCell<Option<C>>,
    // the read begun on another thread, waited for at the first ask
    ahead: Cell<Option<JoinHandle<Result<C, String>>>>,
}

impl<C> AtNeed<C> {
    fn of(bytes: Option<Bytes>) -> Self {
        AtNeed { bytes, read: OnceCell::new(), ahead: Cell::new(None) }
    }

    fn ahead(bytes: Option<Bytes>, ahead: Option<JoinHandle<Result<C, String>>>) -> Self {
        AtNeed { ahead: Cell::new(ahead), ..AtNeed::of(bytes) }
    }

    fn get<E: std::fmt::Display>(
        &self,
        name: &str,
        tell: &OnError,
        read: impl FnOnce(Bytes) -> Result<C, E>,
    ) -> Option<&C> {
        let read = || {
            let r = match self.ahead.take() {
                Some(ahead) => ahead.join().unwrap_or_else(|p| std::panic::resume_unwind(p)),
                None => read(self.bytes.clone()?).map_err(|e| e.to_string()),
            };
            r.inspect_err(|e| tell(io::Error::new(io::ErrorKind::InvalidData, format!("{name}: {e}")))).ok()
        };
        self.read.get_or_init(read).as_ref()
    }
}

static LARGE_MODELS: AtomicU32 = AtomicU32::new(0);

/// How many large sentence models this process's engines have read and not let go of: a host short of memory asks
/// before one is read in the middle of a word.
pub fn large_models() -> u32 {
    LARGE_MODELS.load(Ordering::Relaxed)
}

struct LargeRead;

impl LargeRead {
    fn new() -> LargeRead {
        LARGE_MODELS.fetch_add(1, Ordering::Relaxed);
        LargeRead
    }
}

impl Drop for LargeRead {
    fn drop(&mut self) {
        LARGE_MODELS.fetch_sub(1, Ordering::Relaxed);
    }
}

/// The files and what is read from them: pinyin's data, the rest at its first ask.
pub struct Mapped {
    pinyin: PinyinFile,
    english: AtNeed<EnglishFile>,
    char_info: AtNeed<CharInfoFile>,
    small: AtNeed<ModelFile>,
    large: AtNeed<ModelFile>,
    large_read: OnceCell<LargeRead>,
    stroke: Option<Bytes>,
    names: Files,
    user_latin: UserLatin,
}

impl Mapped {
    fn new(mut files: Files, pinyin: PinyinFile) -> Mapped {
        Mapped {
            pinyin,
            english: AtNeed::of(files.english.clone()),
            char_info: AtNeed::of(files.char_info.clone()),
            small: AtNeed::ahead(files.small.clone(), files.small_ahead.take()),
            large: AtNeed::of(files.large.clone()),
            large_read: OnceCell::new(),
            stroke: files.stroke.clone(),
            names: files,
            user_latin: UserLatin::default(),
        }
    }

    fn english(&self) -> Option<&EnglishData<'_>> {
        let tell = self.names.tell.clone();
        let read = |b| {
            EnglishFile::try_new(b, |b| {
                let data = EnglishData::open(b, false)?;
                // read without its checksums: a broken key order is told as Kotlin's data tells it
                data.on_key_error(Box::new(move |e| {
                    tell(io::Error::new(io::ErrorKind::InvalidData, format!("{}: {e}", files::ENGLISH_DATA)))
                }));
                Ok::<_, youmo_engine::DataError>(data)
            })
        };
        self.english.get(files::ENGLISH_DATA, &self.names.tell, read).map(EnglishFile::borrow_dependent)
    }

    fn char_info(&self) -> Option<&CharInfo<'_>> {
        let read = |b| CharInfoFile::try_new(b, |b| CharInfo::open(b, false));
        self.char_info.get(files::CHAR_INFO_DATA, &self.names.tell, read).map(CharInfoFile::borrow_dependent)
    }

    fn model(&self, large: bool) -> Option<&SentenceModel<'_>> {
        let kernel = self.names.kernel;
        let read = |b| ModelFile::try_new(b, |b| SentenceModel::load_with(b, false, kernel));
        let (file, name) = if large { (&self.large, files::LARGE_MODEL) } else { (&self.small, files::SENTENCE_MODEL) };
        let model = file.get(name, &self.names.tell, read).map(ModelFile::borrow_dependent);
        if large && model.is_some() {
            self.large_read.get_or_init(LargeRead::new);
        }
        model
    }

    /// What a key costs that both sentence models are asked of, its context read before: five readings on the small one,
    /// two on the large. None without the small.
    pub fn time_models(&self) -> Option<Duration> {
        let context: Vec<u16> = "今天下午我们一起去".encode_utf16().collect();
        let readings = ["公园里散散步", "公元里散散步", "公园里三三部", "公员里散散布", "攻员里三散步"];
        let readings = readings.map(|r| r.encode_utf16().collect::<Vec<_>>());
        let time = |large: bool, count: usize| {
            let mut scorer = self.model(large)?.scorer(false);
            scorer.prewarm(&context);
            let start = Instant::now();
            scorer.score(&context, &readings[..count], true);
            Some(start.elapsed())
        };
        Some(time(false, 5)? + time(true, 2).unwrap_or_default())
    }

    pub fn blobs(&self) -> &FdBlobs {
        &self.names.blobs
    }

    pub fn merged(&self) -> &Merged {
        &self.names.merged
    }

    /// See [Files::names]: files mapped, read or not.
    pub fn names(&self) -> Vec<String> {
        self.names.names()
    }

    /// Which of English, character info, the small and the large model were read (or tried).
    #[cfg(test)]
    pub fn read(&self) -> [bool; 4] {
        let (s, l) = (self.small.read.get().is_some(), self.large.read.get().is_some());
        [self.english.read.get().is_some(), self.char_info.read.get().is_some(), s, l]
    }
}

pub struct Indexed<'a> {
    index: WordIndex<'a, 'a>,
    latin: LatinWords<'a, 'a>,
}

self_cell!(
    pub struct L2 {
        owner: Mapped,
        #[covariant]
        dependent: Indexed,
    }
);

/// What borrows the index: 笔画's characters scored by the model, and the model's words of a text.
pub struct Scored<'a> {
    strokes: Option<Strokes<'a>>,
    words: ModelWords<'a>,
}

self_cell!(
    pub struct L2b {
        owner: L2,
        #[covariant]
        dependent: Scored,
    }
);

pub struct Live<'a> {
    pub engines: Engines<'a>,
}

self_cell!(
    pub struct L3 {
        owner: L2b,
        #[not_covariant]
        dependent: Live,
    }
);

impl L3 {
    pub fn mapped(&self) -> &Mapped {
        self.borrow_owner().borrow_owner().borrow_owner()
    }
}

/// What the engine starts with beyond its data.
pub struct Made {
    pub files: Option<Arc<dyn UserFiles>>,
    pub additions: Option<Additions>,
    pub learn_clock: Arc<dyn LearnClock>,
    pub clock: Rc<Clock>,
    pub on_error: OnError,
    pub start: Start,
    pub emoji_shows: Box<dyn Fn(&str) -> bool>,
    pub text_shows: Box<dyn Fn(&str) -> bool>,
    pub reads_ahead: bool,
}

/// The engine over [files] and pinyin's data read from them; the other files read at their first ask.
pub fn open(files: Files, pinyin: PinyinFile, made: Made) -> L3 {
    let l2 = L2::new(Mapped::new(files, pinyin), |m| {
        let data = m.pinyin.borrow_dependent();
        Indexed {
            index: WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize),
            latin: LatinWords::of(&data.dictionary),
        }
    });
    let unread = made.on_error.clone();
    let l2b = L2b::new(l2, |o| {
        let (data, index) = (o.borrow_owner().pinyin.borrow_dependent(), &o.borrow_dependent().index);
        let stroke = o.borrow_owner().stroke.as_deref();
        let read = |b| {
            let table = CodeTable::open(b, false).map_err(|e| e.to_string())?;
            Strokes::new(table, char_score(data, index))
        };
        Scored {
            strokes: stroke.and_then(|b| {
                read(b).inspect_err(|e| unread(std::io::Error::other(format!("{}: {e}", files::STROKE_DATA)))).ok()
            }),
            words: Shelf::words_of(data, index),
        }
    });
    L3::new(l2b, move |o| {
        let scored = o.borrow_dependent();
        let indexed = o.borrow_owner().borrow_dependent();
        let mapped = o.borrow_owner().borrow_owner();
        let data = mapped.pinyin.borrow_dependent();
        let blobs: &dyn Blobs = mapped.blobs();
        let shelf = Shelf::new(data, &indexed.index, blobs, scored.strokes.as_ref(), &scored.words);
        let errors = made.on_error.clone();
        let assets = EngineAssets::new(data, &indexed.index, &indexed.latin, blobs, Box::new(move |e| errors(e)))
            .with_english(Lazy::new(move || mapped.english()))
            .with_strokes(scored.strokes.as_ref())
            .with_char_info(Lazy::new(move || mapped.char_info()))
            .with_models(Lazy::new(move || mapped.model(false)), Lazy::new(move || mapped.model(true)))
            .with_user_latin(&mapped.user_latin)
            .with_shelf(Some(shelf))
            .with_merged_files(Some(mapped.merged() as &dyn MergedFiles))
            .with_shows(made.emoji_shows, made.text_shows)
            .with_reads_ahead(made.reads_ahead);
        let engines = Engines::unstarted(
            Rc::new(assets),
            made.files,
            made.additions,
            made.learn_clock,
            made.clock,
            made.on_error,
        )
        .started(made.start);
        Live { engines }
    })
}

//! What the binding owns, as layered self-cells: the app's files mapped from the descriptors it hands over, the
//! data opened over them, the indexes over the data, what borrows the indexes, and the engine over all of it. Only
//! the last layer has a lifetime the compiler cannot shorten, so it alone is not covariant.

use crate::error::{EngineError, Unavailable, io_error};
use crate::listener::{EngineListener, Opened as Answer};
use memmap2::MmapOptions;
use self_cell::self_cell;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::os::fd::{FromRawFd, OwnedFd};
use std::rc::Rc;
use std::sync::Arc;
use youmo_engine::PinyinData;
use youmo_engine::data::{Bytes, CharInfo, CodeTable, WordIndex};
use youmo_engine::english::EnglishData;
use youmo_engine::learn::clock::LearnClock;
use youmo_engine::pinyin::LatinWords;
use youmo_engine::platform::UserFiles;
use youmo_engine::rerank::SentenceModel;
use youmo_engine::rerank::kernel::MatrixKernel;
use youmo_engine::runtime::Engines;
use youmo_engine::runtime::assets::{Blobs, EngineAssets, Mappings, MergedFiles, files};
use youmo_engine::runtime::factory::NoSeams;
use youmo_engine::runtime::latin_sync::UserLatin;
use youmo_engine::runtime::learner::OnError;
use youmo_engine::runtime::lexicon::Additions;
use youmo_engine::runtime::shelf::Shelf;
use youmo_engine::runtime::upkeep::Start;
use youmo_engine::session::Clock;
use youmo_engine::session::predictions::ModelWords;
use youmo_engine::stroke::Strokes;
use youmo_engine::stroke::dump::char_score;

/// [path] through the listener, mapped: the descriptor is owned from the first step, so it closes however this ends.
pub fn map(listener: &dyn EngineListener, path: &str) -> io::Result<Bytes> {
    let region = open_region(listener, path)?;
    region.map(path)
}

// a file as the listener opened it: the descriptor owned, and where in the file the data is
struct Region {
    file: File,
    offset: u64,
    length: u64,
}

fn open_region(listener: &dyn EngineListener, path: &str) -> io::Result<Region> {
    match listener.open(path.to_string()) {
        Answer::Region { fd, offset, length } => {
            if fd < 0 {
                return Err(io::Error::new(io::ErrorKind::NotFound, format!("{path}: no descriptor")));
            }
            // SAFETY: the listener hands the descriptor over; nothing else closes or uses it
            let file = File::from(unsafe { OwnedFd::from_raw_fd(fd) });
            Ok(Region { file, offset, length })
        }
        Answer::Missing { message } => Err(io::Error::new(io::ErrorKind::NotFound, format!("{path}: {message}"))),
        Answer::Unavailable { kind, status } => Err(io::Error::other(Unavailable { kind, status })),
    }
}

impl Region {
    fn map(&self, path: &str) -> io::Result<Bytes> {
        if self.length == 0 {
            return Ok(Bytes::Owned(Vec::new()));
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
        Ok(Bytes::Shared(Arc::new(map)))
    }

    // the file and the region of it: equal only for the same file, unchanged, the same part of it
    fn identity(&self) -> io::Result<Identity> {
        use std::os::unix::fs::MetadataExt;
        let m = self.file.metadata()?;
        Ok((m.dev(), m.ino(), m.size(), m.mtime(), m.mtime_nsec(), self.offset, self.length))
    }
}

type Identity = (u64, u64, u64, i64, i64, u64, u64);

/// The optional files read at need (`Blobs`): each mapped once and kept, a failure not, so the next ask tries again.
pub struct FdBlobs {
    listener: Arc<dyn EngineListener>,
    mapped: RefCell<HashMap<String, Bytes>>,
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
        if let Some(b) = self.mapped.borrow().get(name) {
            return Ok(b.clone());
        }
        let b = map(&*self.listener, name)?;
        self.mapped.borrow_mut().insert(name.to_string(), b.clone());
        Ok(b)
    }
}

/// The merged dictionaries' files, each mapped at its first ask and kept: a remade user model may still read one.
/// Known by the file, not the path: the app makes the file again under the same name, so an ask maps what is
/// there now and hands back an earlier mapping only of that same file.
pub struct Merged {
    listener: Arc<dyn EngineListener>,
    mapped: Mappings<(String, Identity)>,
}

impl MergedFiles for Merged {
    fn map(&self, path: &str) -> io::Result<&Bytes> {
        let region = open_region(&*self.listener, path)?;
        let key = (path.to_string(), region.identity()?);
        self.mapped.get_or_add(|k, _| *k == key, || Ok((key.clone(), region.map(path)?)))
    }
}

#[cfg(test)]
impl Merged {
    pub fn count(&self) -> usize {
        self.mapped.len()
    }
}

/// The files the engine is made over, mapped.
pub struct Mapped {
    pinyin: Bytes,
    english: Option<Bytes>,
    stroke: Option<Bytes>,
    char_info: Option<Bytes>,
    small: Option<Bytes>,
    large: Option<Bytes>,
    pub blobs: FdBlobs,
    pub merged: Merged,
    user_latin: UserLatin,
    kernel: &'static dyn MatrixKernel,
}

impl Mapped {
    /// pinyin.data must open; the others are none when missing, told when they fail otherwise, as Kotlin's `readOr`.
    pub fn open(
        listener: Arc<dyn EngineListener>,
        kernel: &'static dyn MatrixKernel,
        tell: &dyn Fn(io::Error),
    ) -> Result<Mapped, EngineError> {
        let pinyin = map(&*listener, files::PINYIN_DATA).map_err(|e| io_error(files::PINYIN_DATA, &e))?;
        let optional = |name: &str| match map(&*listener, name) {
            Ok(b) => Some(b),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => {
                tell(io::Error::new(e.kind(), format!("{name}: {e}")));
                None
            }
        };
        Ok(Mapped {
            english: optional(files::ENGLISH_DATA),
            stroke: optional(files::STROKE_DATA),
            char_info: optional(files::CHAR_INFO_DATA),
            small: optional(files::SENTENCE_MODEL),
            large: optional(files::LARGE_MODEL),
            blobs: FdBlobs::new(listener.clone()),
            merged: Merged { listener, mapped: Mappings::default() },
            pinyin,
            user_latin: UserLatin::default(),
            kernel,
        })
    }
}

pub struct Opened<'a> {
    pinyin: PinyinData<'a>,
    english: Option<EnglishData<'a>>,
    char_info: Option<CharInfo<'a>>,
    small: Option<SentenceModel<'a>>,
    large: Option<SentenceModel<'a>>,
}

self_cell!(
    pub struct L1 {
        owner: Mapped,
        #[covariant]
        dependent: Opened,
    }
);

pub struct Indexed<'a> {
    index: WordIndex<'a, 'a>,
    latin: LatinWords<'a, 'a>,
}

self_cell!(
    pub struct L2 {
        owner: L1,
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
        self.borrow_owner().borrow_owner().borrow_owner().borrow_owner()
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

/// The engine over [mapped]: Err if pinyin's data does not open.
pub fn open(mapped: Mapped, made: Made) -> Result<L3, EngineError> {
    let tell = made.on_error.clone();
    let l1 = L1::try_new(mapped, |m| -> Result<Opened, EngineError> {
        let opened = |name: &str, e: &dyn std::fmt::Display| {
            tell(io::Error::new(io::ErrorKind::InvalidData, format!("{name}: {e}")));
        };
        Ok(Opened {
            pinyin: PinyinData::open(&m.pinyin, false)
                .map_err(|e| EngineError::Data { file: files::PINYIN_DATA.to_string(), reason: e.to_string() })?,
            english: m
                .english
                .as_deref()
                .and_then(|b| EnglishData::open(b, false).inspect_err(|e| opened(files::ENGLISH_DATA, e)).ok()),
            char_info: m
                .char_info
                .as_deref()
                .and_then(|b| CharInfo::open(b, false).inspect_err(|e| opened(files::CHAR_INFO_DATA, e)).ok()),
            small: m.small.as_deref().and_then(|b| {
                SentenceModel::load_with(b, false, m.kernel).inspect_err(|e| opened(files::SENTENCE_MODEL, e)).ok()
            }),
            large: m.large.as_deref().and_then(|b| {
                SentenceModel::load_with(b, false, m.kernel).inspect_err(|e| opened(files::LARGE_MODEL, e)).ok()
            }),
        })
    })?;
    let l2 = L2::new(l1, |o| {
        let data = &o.borrow_dependent().pinyin;
        Indexed {
            index: WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize),
            latin: LatinWords::of(&data.dictionary),
        }
    });
    let l2b = L2b::new(l2, |o| {
        let (data, index) = (&o.borrow_owner().borrow_dependent().pinyin, &o.borrow_dependent().index);
        let stroke = o.borrow_owner().borrow_owner().stroke.as_deref();
        Scored {
            strokes: stroke
                .and_then(|b| CodeTable::open(b, false).ok())
                .and_then(|t| Strokes::new(t, char_score(data, index)).ok()),
            words: Shelf::words_of(data, index),
        }
    });
    Ok(L3::new(l2b, move |o| {
        let scored = o.borrow_dependent();
        let indexed = o.borrow_owner().borrow_dependent();
        let opened = o.borrow_owner().borrow_owner().borrow_dependent();
        let mapped = o.borrow_owner().borrow_owner().borrow_owner();
        let data = &opened.pinyin;
        let blobs: &dyn Blobs = &mapped.blobs;
        let shelf =
            Shelf::new(data, &indexed.index, blobs, scored.strokes.as_ref(), opened.char_info.as_ref(), &scored.words);
        let errors = made.on_error.clone();
        let assets = EngineAssets::new(data, &indexed.index, &indexed.latin, blobs, Box::new(move |e| errors(e)))
            .with_english(opened.english.as_ref())
            .with_strokes(scored.strokes.as_ref())
            .with_char_info(opened.char_info.as_ref())
            .with_models(opened.small.as_ref(), opened.large.as_ref())
            .with_user_latin(&mapped.user_latin)
            .with_shelf(Some(shelf))
            .with_merged_files(Some(&mapped.merged as &dyn MergedFiles))
            .with_shows(made.emoji_shows, made.text_shows)
            .with_reads_ahead(made.reads_ahead);
        let engines = Engines::unstarted(
            Rc::new(assets),
            made.files,
            made.additions,
            made.learn_clock,
            made.clock,
            made.on_error,
            Box::new(NoSeams),
        )
        .started(made.start);
        Live { engines }
    }))
}

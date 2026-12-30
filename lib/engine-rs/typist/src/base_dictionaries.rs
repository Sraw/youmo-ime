//! 并入基础词库 for the platforms past Android: a picked dictionary read through for the base ([prepare]), kept gzipped
//! under the host data's `pinyin/dictionaries/` as Android keeps it (so backups carry it both ways), turned on and
//! off, deleted, and the ones on compiled into one mapped `merged.ymd` the engine reads beside the base
//! ([Dictionaries::make], the app's, off the main thread; [Dictionaries::seen] and [Typist::set_additions_merged], the
//! keyboard's). Android's `PinyinDictManager` (its base half), `ImportedDictionaries`, `SourceNames` and
//! `MergedDictionary`, without their threads: the platform runs [Dictionaries::make] where it likes.

use crate::import_work::{ImportWork, Step};
use crate::typist::Typist;
use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZFlush, MZStatus};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use youmo_engine::PinyinData;
use youmo_engine::data::{Bytes, CodeTable, DataFile, crc32_on};
use youmo_engine::pinyin::syllables;
use youmo_engine::platform::{StdFiles, UserFiles};
use youmo_engine::runtime::assets::files::{PINYIN_DATA, STROKE_DATA};
use youmo_engine::runtime::shelf::{TABLE_DIR, TABLES};
use youmo_engine::runtime::{im, tables};
use youmo_engine::store::crc32;
use youmo_engine::stroke::Strokes;
pub use youmo_engine::user::dictionary_compiler::Made;
use youmo_engine::user::dictionary_compiler::{self, CANCELLED, CompileError, Compiler, MAX_WORDS};
use youmo_engine::user::dictionary_file::{self, DictionaryFile, KIND_USER_DICTIONARY, META};
use youmo_engine::user::dictionary_format::{
    self, AnalyseError, Analysis, Cancelled, Detected, GuessFailure, MAX_KEPT_LINE, MAX_KEPT_TEXT, Options, Reason,
};
use youmo_engine::user::import_files::scel;
use youmo_engine::user::imports::libime_files;
use youmo_engine::user::word_list_files;
use youmo_engine_ffi::{RsAdditions, RsMergedRef, map_file, map_region};
use youmo_pack::DataSource;

/// A word's reading where its list gives none.
pub type Guess<'a> = dyn FnMut(&str) -> Option<String> + 'a;

/// The compiled file, beside the sources.
pub const FILE: &str = "merged.ymd";
/// `PinyinDictManager.MAX_TEXT`, `MAX_SCEL`, `MAX_LIBIME`: past them refused before reading on.
pub const MAX_TEXT: u64 = 512 << 20;
pub const MAX_SCEL: u64 = 32 << 20;
pub const MAX_LIBIME: u64 = 64 << 20;

const GZ: &str = ".txt.gz";
const TEXT: &str = ".txt";
const OFF: &str = ".disable";
const TMP: &str = ".tmp";
// bump when compiling changes so older files are rebuilt (Android's MergedDictionary.REVISION)
const REVISION: i32 = 2;
// Android's marks (MergedDictionary.FAILED, ONCE): a stamp whose work failed, or with ONCE after it is begun and not ended
const FAILED: &str = ".merged.failed";
const ONCE: &str = "\tonce";
// the compiled file's stamp, then each index of its words made ([Dictionaries::typing]), one a line
const INDEXED: &str = ".merged.indexed";
// the compiled file's stamp, then the names of its sources found damaged, one a line
const UNREAD: &str = ".merged.damaged";
// how much text is read between two looks at 取消
const TOLD: u64 = 256 << 10;
const FINGERPRINT_BYTES: usize = 64 << 10;
const MAX_NAME: usize = 200;
const INDEX: &str = ".ymc";
const INDEX_TMP: &str = ".ymc.tmp";
// DataFile's layout and caps: a header, then a 24-byte entry per section
const HEAD: usize = 24;
const ENTRY: usize = 24;
const MAX_SECTIONS: usize = 256;
const MAX_META: u64 = 64 << 10;

/// The text pack's pinyin data the merged words are split from, and which tells a compile for another pack apart.
pub struct Base {
    /// Its length and a CRC of its ends (`MergedDictionary.textPackBase`).
    pub fingerprint: String,
    bytes: Bytes,
    // the pack's tables and strokes by input method, for the indexes of the merged words
    tables: Vec<(&'static str, Bytes)>,
}

impl Base {
    /// The pinyin data of the text pack at [pack], mapped.
    pub fn of_pack(pack: &Path) -> io::Result<Base> {
        Self::of_source(&DataSource::open(pack)?)
    }

    /// The pinyin data of the text pack [source] opens (a HAP's rawfile), mapped.
    pub fn of_source(source: &DataSource) -> io::Result<Base> {
        let map = |name: &str| {
            let (file, region) = source.open_region(name)?;
            map_region(file, region.offset, region.length, name)
        };
        let mut base = Self::of(map(PINYIN_DATA)?);
        // an older pack lacks some: no index of theirs
        let tables = TABLES.iter().map(|t| (t.im, format!("{TABLE_DIR}/{}", t.file)));
        let all = tables.chain([(im::STROKE, STROKE_DATA.to_string())]);
        base.tables = all.filter_map(|(im, name)| Some((im, map(&name).ok()?))).collect();
        Ok(base)
    }

    pub fn of(bytes: Bytes) -> Base {
        let n = bytes.len();
        let mut ends = bytes[..n.min(FINGERPRINT_BYTES)].to_vec();
        ends.extend_from_slice(&bytes[n.saturating_sub(FINGERPRINT_BYTES)..]);
        Base { fingerprint: format!("{PINYIN_DATA} {n} {}", crc32(&ends)), bytes, tables: Vec::new() }
    }

    fn data(&self) -> Option<PinyinData<'_>> {
        PinyinData::open(&self.bytes, false).ok()
    }
}

/// Why a dictionary is not imported or turned on; nothing was changed.
#[derive(Debug)]
pub enum Refusal {
    /// `dict_refused`, its reason (`TooMany`: the dictionaries on would hold more than the compiler takes).
    Format(Reason),
    /// The user's own export: the user dictionary takes it, the base does not (`startsInUser`).
    OwnExport,
    /// `exception_dict_filename`: no name a file can be kept under.
    Name,
    /// `dict_already_exists`.
    Taken,
    /// `exception_dict_no_words`.
    NoWords,
    /// Kept, it did not compile in, and is gone again.
    Unmade(String),
    /// By its 取消: nothing of it stays.
    Cancelled,
    Io(io::Error),
}

impl From<io::Error> for Refusal {
    fn from(e: io::Error) -> Self {
        Refusal::Io(e)
    }
}

/// A dictionary as the 词库 page lists it; [words] from the compiled file's header where it is on and compiled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseDictionary {
    pub name: String,
    pub on: bool,
    pub words: i32,
    pub missing: Missing,
}

/// What of a dictionary is not in the base though its file is there (Android's `Missing`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Missing {
    #[default]
    None,
    /// Its gzip is damaged: the words counted are those before the damage.
    Unreadable,
    /// An older build's text not gzipped, for want of room most likely.
    Unconverted,
}

/// What the keyboard tells the engine (`MergedDictionary.current`'s `Seen`): the file and the token naming it, or the
/// sources' names while none is compiled; [stale]: compiled against another pack; [pending]: the sources changed
/// since or a text on is not converted, the app's [Dictionaries::make] owed.
#[derive(Clone, Debug)]
pub struct Merged {
    pub dictionary: Option<RsMergedRef>,
    pub token: String,
    pub stale: bool,
    pub pending: bool,
    /// An index of its words is not made ([Dictionaries::typing]), owed too.
    pub unindexed: bool,
}

fn now_name(name: &str, on: bool) -> String {
    format!("{name}{GZ}{}", if on { "" } else { OFF })
}

fn text_name(name: &str, on: bool) -> String {
    format!("{name}{TEXT}{}", if on { "" } else { OFF })
}

/// `SourceNames.nameOf`: what `.txt.gz` or `.txt` (and `.disable`) leave.
fn name_of(file: &str) -> &str {
    let f = file.strip_suffix(OFF).unwrap_or(file);
    let f = f.strip_suffix(".gz").unwrap_or(f);
    f.strip_suffix(TEXT).unwrap_or(f)
}

fn is_source(file: &str) -> bool {
    file.ends_with(GZ) || file.ends_with(&format!("{GZ}{OFF}"))
}

fn is_text(file: &str) -> bool {
    file.ends_with(TEXT) || file.ends_with(&format!("{TEXT}{OFF}"))
}

fn is_on(file: &str) -> bool {
    !file.ends_with(OFF)
}

const RIME: &str = ".dict.yaml";

/// A name a dictionary can be kept under: the picked file's own, its extension off (`PinyinDictManager.dictionaryName`).
pub fn dictionary_name(file_name: &str) -> Option<String> {
    let base = file_name.rsplit('/').next().unwrap_or(file_name);
    // a Rime dictionary's whole extension, as on Android
    let rime = base
        .len()
        .checked_sub(RIME.len())
        .filter(|&i| base.is_char_boundary(i) && base[i..].eq_ignore_ascii_case(RIME));
    let name = rime.or_else(|| base.rfind('.')).map_or(base, |i| &base[..i]).trim();
    let fits = !name.is_empty() && !name.starts_with('.') && name.len() <= MAX_NAME && !name.contains(['/', '\0']);
    fits.then(|| name.to_string())
}

fn is_index(file: &str) -> bool {
    file.starts_with("merged.") && file.ends_with(INDEX)
}

fn index_of(im: &str, table: &[u8], file: &DictionaryFile, dir: Arc<dyn UserFiles>) -> io::Result<()> {
    if im != im::STROKE {
        return tables::make_index(im, table, file, dir);
    }
    let table = CodeTable::open(table, false).map_err(|e| e.0);
    let strokes = table.and_then(|t| Strokes::new(t, Box::new(|_| 0.0)));
    tables::make_strokes_index(&strokes.map_err(io::Error::other)?, file, dir)
}

// [im]'s index of the merged words
fn index_file(im: &str) -> String {
    if im == im::STROKE { tables::STROKES_INDEX.to_string() } else { tables::index_name(im) }
}

fn modified_ms(m: &fs::Metadata) -> i64 {
    let t = m.modified().unwrap_or(UNIX_EPOCH);
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// The gzip member Android's `GZIPOutputStream` writes.
fn gzip(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
    out.extend(miniz_oxide::deflate::compress_to_vec(data, 6));
    out.extend(crc32(data).to_le_bytes());
    out.extend((data.len() as u32).to_le_bytes());
    out
}

/// A gzip's text handed to [take] a piece at a time, none of it held, till [take] says enough (then damaged) or the
/// stream ends; whether it was damaged.
fn inflated(bytes: &[u8], take: &mut dyn FnMut(&[u8]) -> bool) -> bool {
    let damaged = true;
    if bytes.len() < 10 || bytes[..3] != [0x1f, 0x8b, 8] {
        return damaged;
    }
    let flags = bytes[3];
    let mut at = 10;
    if flags & 4 != 0 {
        let Some(n) = bytes.get(at..at + 2) else { return damaged };
        at += 2 + usize::from(u16::from_le_bytes([n[0], n[1]]));
    }
    for flag in [8, 16] {
        if flags & flag != 0 {
            let Some(end) = bytes.get(at..).and_then(|b| b.iter().position(|&c| c == 0)) else { return damaged };
            at += end + 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    let Some(body) = bytes.get(at..) else { return damaged };
    let mut state = InflateState::new_boxed(DataFormat::Raw);
    let (mut buf, mut input, mut total, mut crc) = (vec![0; 1 << 16], body, 0u32, 0);
    loop {
        let r = inflate(&mut state, input, &mut buf, MZFlush::None);
        let more = take(&buf[..r.bytes_written]);
        input = &input[r.bytes_consumed..];
        total = total.wrapping_add(r.bytes_written as u32);
        crc = crc32_on(crc, &buf[..r.bytes_written]);
        match r.status {
            Ok(MZStatus::StreamEnd) => {
                return input.get(..8) != Some(&[crc.to_le_bytes(), total.to_le_bytes()].concat()[..]);
            }
            Ok(_) if r.bytes_consumed > 0 || r.bytes_written > 0 => {}
            _ => return true,
        }
        if !more {
            return true;
        }
    }
}

/// A source's lines, counted as far as a compile reads ([max] of text, then the piece that passed it): a restored gzip
/// bomb is not inflated on every look at the page. And whether it is damaged.
fn source_lines(bytes: &[u8], max: usize) -> (usize, bool) {
    let (mut lines, mut read) = (LineCount::default(), 0);
    let damaged = inflated(bytes, &mut |piece| {
        lines.take(piece);
        read += piece.len();
        read <= max
    });
    (lines.total(), damaged)
}

/// [text]'s lines as `String::from_utf8_lossy(text).lines()` has them, counted where not blank (trimmed) nor `#` nor
/// past [MAX_KEPT_LINE], a piece at a time: the 词库 page counts a restored source's lines without holding its text,
/// which may inflate to a gigabyte.
#[derive(Default)]
struct LineCount {
    count: usize,
    // this line's bytes so far
    length: usize,
    // this line's first byte, none before it has one
    first: Option<u8>,
    // something not white space seen on this line
    seen: bool,
    // this line's bytes not yet told white space or not: a character's, or white space after one
    held: Vec<u8>,
}

impl LineCount {
    fn take(&mut self, text: &[u8]) {
        for &b in text {
            if b == b'\n' {
                self.end();
            } else {
                self.length += 1;
                self.first.get_or_insert(b);
                if self.seen {
                    continue;
                }
                if b.is_ascii() && self.held.is_empty() {
                    // char's white space, as trim's: is_ascii_whitespace leaves out U+000B
                    self.seen = !(b as char).is_whitespace();
                } else {
                    self.held.push(b);
                    self.settle(false);
                }
            }
        }
    }

    // [held] read so far: a character not white space (or bytes not UTF-8, read as U+FFFD) settles the line; else
    // only a character cut by the piece's end is kept
    fn settle(&mut self, at_end: bool) {
        let (text, rest) = match std::str::from_utf8(&self.held) {
            Ok(t) => (t, 0),
            Err(e) if e.error_len().is_none() && !at_end => (
                std::str::from_utf8(&self.held[..e.valid_up_to()]).unwrap_or_default(),
                self.held.len() - e.valid_up_to(),
            ),
            Err(_) => {
                self.seen = true;
                self.held.clear();
                return;
            }
        };
        if !text.trim().is_empty() {
            self.seen = true;
            self.held.clear();
        } else {
            self.held.drain(..self.held.len() - rest);
        }
    }

    fn end(&mut self) {
        if !self.seen && !self.held.is_empty() {
            self.settle(true);
        }
        if self.seen && self.first != Some(b'#') && self.length <= MAX_KEPT_LINE {
            self.count += 1;
        }
        *self = LineCount { count: self.count, ..LineCount::default() };
    }

    fn total(mut self) -> usize {
        if self.first.is_some() {
            self.end();
        }
        self.count
    }
}

/// Synced before the rename: a power cut never leaves a name on an empty file.
fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut f = File::create(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

/// A picked dictionary read for the base: converted where it is Sogou's or libime's, analysed, its words written to
/// [out] as the base keeps them; [guess] gives a word without pinyin its reading (the engine's `pinyin_of`). The
/// detection says what it is, for the confirming dialog; refused before anything is kept.
pub fn prepare(
    input: &mut dyn Picked,
    file_name: &str,
    out: &Path,
    base: Option<&Base>,
    guess: Option<&mut Guess>,
) -> Result<Detected, Refusal> {
    prepare_told(input, file_name, out, base, guess, &ImportWork::default())
}

/// A picked file, or what was converted of it.
pub trait Picked: Read + Seek {}

impl<T: Read + Seek> Picked for T {}

// one reading of the file, from where it was wound back to
struct Again<'a, 'f>(&'a RefCell<&'f mut dyn Picked>);

impl Read for Again<'_, '_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.0.borrow_mut().read(out)
    }
}

/// [prepare] for a page that shows [work] and may cancel it.
pub fn prepare_told(
    input: &mut dyn Picked,
    file_name: &str,
    out: &Path,
    base: Option<&Base>,
    guess: Option<&mut Guess>,
    work: &ImportWork,
) -> Result<Detected, Refusal> {
    let lower = file_name.to_lowercase();
    let max = if lower.ends_with(".scel") {
        MAX_SCEL
    } else if lower.ends_with(".dict") {
        MAX_LIBIME
    } else {
        MAX_TEXT
    };
    let size = input.seek(SeekFrom::End(0))?;
    if size > max {
        return Err(Refusal::Format(Reason::TooLarge));
    }
    input.rewind()?;
    if (lower.ends_with(".scel") || lower.ends_with(".dict")) && !work.began(Step::Converting) {
        return Err(Refusal::Cancelled);
    }
    let text = if lower.ends_with(".scel") {
        let (mut text, mut bytes) = (String::new(), Vec::new());
        input.read_to_end(&mut bytes)?;
        scel::read(&bytes, &mut |w| {
            text.push_str(&w.line());
            text.push('\n');
            Ok(())
        })
        .map_err(|e| Refusal::Format(scel::refusal(&e)))?;
        Some(text)
    } else if lower.ends_with(".dict") {
        let (mut text, mut bytes) = (String::new(), Vec::new());
        input.read_to_end(&mut bytes)?;
        libime_files::pinyin_lines(&bytes, &mut |l| {
            text.push_str(&l);
            text.push('\n');
        })
        .map_err(|_| Refusal::Format(Reason::Unreadable))?;
        Some(text)
    } else {
        None
    };
    // a text as large as [MAX_TEXT] is read where it is, over again, never held
    let mut converted = text.map(io::Cursor::new);
    let (size, input): (u64, &mut dyn Picked) = match converted.as_mut() {
        Some(t) => (t.get_ref().len() as u64, t),
        None => (size, input),
    };
    let mut head = Vec::new();
    input.take(64 << 10).read_to_end(&mut head)?;
    if word_list_files::is_own_export(&head) {
        return Err(Refusal::OwnExport);
    }
    let data = base.and_then(Base::data);
    let mut knows = data.as_ref().map(|d| {
        let has = dictionary_compiler::in_base(d);
        move |t: &str, path: &[i32]| has(&t.encode_utf16().collect::<Vec<_>>(), path)
    });
    let mut guessing = guess.map(|g| {
        move |texts: &[String]| {
            let mut read = std::collections::HashMap::new();
            for t in texts {
                if work.cancelled() {
                    return Err(GuessFailure::Cancelled);
                }
                read.insert(t.clone(), g(t));
            }
            Ok(read)
        }
    });
    let mut w = BufWriter::new(File::create(out)?);
    let mut failed: Option<io::Error> = None;
    let mut write = |line: &str| {
        if failed.is_none()
            && let Err(e) = w.write_all(line.as_bytes()).and_then(|_| w.write_all(b"\n"))
        {
            failed = Some(e);
        }
    };
    let mut progress = |share| if work.went(Step::Analysing, share) { Ok(()) } else { Err(Cancelled) };
    let options = Options {
        size,
        write: Some(&mut write),
        knows: knows.as_mut().map(|k| k as &mut dictionary_format::Knows),
        guess: guessing.as_mut().map(|g| g as &mut dictionary_format::Guess),
        progress: Some(&mut progress),
    };
    let input = RefCell::new(input);
    let mut open = || {
        input.borrow_mut().rewind()?;
        Ok(Box::new(Again(&input)) as Box<dyn Read>)
    };
    let analysed = dictionary_format::analyse(&mut open, options);
    drop(write);
    if let Some(e) = failed {
        return Err(e.into());
    }
    w.flush()?;
    match analysed {
        Ok(Analysis::Detected(d)) => match d.refused_for_base() {
            Some(r) => Err(Refusal::Format(r)),
            None => Ok(d),
        },
        Ok(Analysis::Refused(r)) => Err(Refusal::Format(r)),
        Err(AnalyseError::Cancelled) => Err(Refusal::Cancelled),
        Err(_) => Err(Refusal::Format(Reason::Unreadable)),
    }
}

/// The base's dictionaries in [dir] (the host data's `pinyin/dictionaries`, Android's `pinyinDicDir`).
pub struct Dictionaries {
    dir: PathBuf,
    // the input methods whose indexes of the merged words are made
    typing: Vec<String>,
}

impl Dictionaries {
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.to_path_buf(), typing: Vec::new() }
    }

    /// The merged words are typed in [ims] too, the input methods the user has on: the code tables' and 笔画's need an
    /// index of them, which the app makes as the keyboard may have neither the memory nor the right to write it.
    pub fn typing(mut self, ims: Vec<String>) -> Self {
        self.typing = ims;
        self
    }

    // the input methods among [Self::typing], 98's tables with 86's, that [base]'s pack has a table for
    fn indexed_ims(&self, base: Option<&Base>) -> Vec<&'static str> {
        let on = |im: &str| self.typing.iter().any(|t| t == im);
        let wanted = |im: &str| match im {
            im::WUBI98 => on(im::WUBI),
            im::WUBI_PINYIN98 => on(im::WUBI_PINYIN),
            _ => on(im),
        };
        base.map_or(&[][..], |b| &b.tables).iter().map(|t| t.0).filter(|im| wanted(im)).collect()
    }

    // the note's lines on the compiled file [stamp]'s indexes ([Self::index_line])
    fn indexed(&self, stamp: &str) -> Vec<String> {
        let note = fs::read_to_string(self.path(INDEXED)).unwrap_or_default();
        let mut lines = note.lines();
        if lines.next() == Some(stamp) { lines.map(str::to_string).collect() } else { Vec::new() }
    }

    // [im]'s index as the note has it: what it is made by, and the file there now, its size and time; None for no file
    fn index_line(&self, im: &str, table: &[u8]) -> Option<String> {
        let m = fs::metadata(self.path(&index_file(im))).ok().filter(fs::Metadata::is_file)?;
        Some(format!("{im} {} {} {}", tables::index_mark(im, table).ok()?, m.len(), modified_ms(&m)))
    }

    // whether the compiled file [stamp] lacks an index, or has one of another table's data, of another format or cut short
    fn index_owed(&self, stamp: &str, base: Option<&Base>) -> bool {
        let (made, ims) = (self.indexed(stamp), self.indexed_ims(base));
        base.map_or(&[][..], |b| &b.tables)
            .iter()
            .filter(|t| ims.contains(&t.0))
            .any(|(im, table)| self.index_line(im, table).is_none_or(|line| !made.contains(&line)))
    }

    // the indexes of the compiled file [stamp]'s words: each there checked whole, or made, then noted. One that fails (no
    // room) costs its input method these words alone
    fn index(&self, stamp: &str, base: Option<&Base>) -> Result<(), String> {
        let ims = self.indexed_ims(base);
        let kept: Vec<String> = ims.iter().map(|im| index_file(im)).collect();
        let left = self.files(|f| f.ends_with(INDEX_TMP) || is_index(f) && !kept.iter().any(|k| k == f));
        let left = left.unwrap_or_default();
        if left.iter().any(|f| is_index(f)) {
            // first: killed between, it would name what is gone
            let _ = fs::remove_file(self.path(INDEXED));
        }
        left.iter().for_each(|f| _ = fs::remove_file(self.path(f)));
        let Some((base, bytes)) = base.zip(self.compiled()) else { return Ok(()) };
        let file = DictionaryFile::open(&bytes, false).map_err(|e| format!("{FILE}: {e}"))?;
        let dir: Arc<dyn UserFiles> = Arc::new(StdFiles::new(&self.dir));
        let mut note = vec![stamp.to_string()];
        let mut failed = Ok(());
        for (im, table) in base.tables.iter().filter(|t| ims.contains(&t.0)) {
            match index_of(im, table, &file, dir.clone()) {
                Ok(()) => note.extend(self.index_line(im, table)),
                Err(e) => failed = Err(format!("{}: {e}", index_file(im))),
            }
        }
        let note = note.join("\n");
        if fs::read_to_string(self.path(INDEXED)).ok().as_ref() != Some(&note) {
            write_synced(&self.path(INDEXED), note.as_bytes()).map_err(|e| format!("{INDEXED}: {e}"))?;
        }
        failed
    }

    fn files(&self, keep: impl Fn(&str) -> bool) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        let read = match fs::read_dir(&self.dir) {
            Ok(r) => r,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(names),
            Err(e) => return Err(e),
        };
        for e in read {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            if e.file_type()?.is_file() && keep(&name) {
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    }

    fn path(&self, file: &str) -> PathBuf {
        self.dir.join(file)
    }

    // its files, an older build's text first: it wins over a kept one
    fn files_of(&self, name: &str) -> [PathBuf; 4] {
        [text_name(name, true), text_name(name, false), now_name(name, true), now_name(name, false)]
            .map(|f| self.path(&f))
    }

    pub fn has(&self, name: &str) -> bool {
        self.files_of(name).iter().any(|p| p.exists())
    }

    /// Each kept both on and off (a backup restored over the other state): the newer stays, the on one on a tie.
    fn settle(&self) -> io::Result<()> {
        let names: std::collections::BTreeSet<String> =
            self.files(|f| is_source(f) || is_text(f))?.iter().map(|f| name_of(f).to_string()).collect();
        for name in names {
            for [on, off] in
                [[text_name(&name, true), text_name(&name, false)], [now_name(&name, true), now_name(&name, false)]]
            {
                let (on, off) = (self.path(&on), self.path(&off));
                if let (Ok(a), Ok(b)) = (fs::metadata(&on), fs::metadata(&off)) {
                    fs::remove_file(if modified_ms(&b) > modified_ms(&a) { &on } else { &off })?;
                }
            }
        }
        Ok(())
    }

    /// An older build's texts (a restored backup's) gzipped as they are kept now, with the text's time.
    fn convert_texts(&self) -> io::Result<()> {
        for text in self.files(is_text)? {
            let name = name_of(&text).to_string();
            let dest = self.path(&now_name(&name, is_on(&text)));
            let from = self.path(&text);
            let bytes = fs::read(&from)?;
            let temp = self.path(&format!("{}{TMP}", now_name(&name, true)));
            write_synced(&temp, &gzip(&bytes))?;
            File::options().write(true).open(&temp)?.set_modified(fs::metadata(&from)?.modified()?)?;
            youmo_os_file::rename(&temp, &dest)?;
            fs::remove_file(&from)?;
        }
        Ok(())
    }

    fn compiled(&self) -> Option<Bytes> {
        map_file(&self.path(FILE)).ok()
    }

    // words of each on: the compiled header's, else its lines
    fn words_on(&self, header: &[(String, i32)], damaged: &[String], file: &str) -> io::Result<(i32, Missing)> {
        let name = name_of(file);
        let unread = |damaged| if damaged { Missing::Unreadable } else { Missing::None };
        if is_on(file)
            && let Some((_, n)) = header.iter().find(|(h, _)| h == name)
        {
            return Ok((*n, unread(damaged.iter().any(|d| d == name))));
        }
        let bytes = fs::read(self.path(file))?;
        let (lines, missing) = if is_source(file) {
            let (lines, damaged) = source_lines(&bytes, MAX_KEPT_TEXT);
            (lines, unread(damaged))
        } else {
            let mut lines = LineCount::default();
            lines.take(&bytes);
            // only once its converting failed: the page lists it before too
            let failed = self.marked().is_some_and(|m| !m.ends_with(ONCE));
            (lines.total(), if failed { Missing::Unconverted } else { Missing::None })
        };
        Ok((i32::try_from(lines).unwrap_or(i32::MAX), missing))
    }

    // of the sources compiled, the ones damaged, with its stamp: noted as they were, looked for once where an older
    // build compiled them
    fn damaged(&self, header: &[(String, i32)]) -> Option<(String, Vec<String>)> {
        let (stamp, _) = compiled_header(&self.path(FILE))?;
        let note = fs::read_to_string(self.path(UNREAD)).unwrap_or_default();
        let mut lines = note.lines();
        if lines.next() == Some(&stamp) {
            let names = lines.map(str::to_string).collect();
            return Some((stamp, names));
        }
        let damaged: Vec<String> = header
            .iter()
            .map(|(name, _)| name)
            .filter(|n| fs::read(self.path(&now_name(n, true))).is_ok_and(|b| source_lines(&b, MAX_KEPT_TEXT).1))
            .cloned()
            .collect();
        self.note_damaged(&stamp, &damaged);
        Some((stamp, damaged))
    }

    fn note_damaged(&self, stamp: &str, names: &[String]) {
        let note: String =
            std::iter::once(stamp).chain(names.iter().map(String::as_str)).map(|l| format!("{l}\n")).collect();
        // not written, it is looked for again
        let _ = fs::write(self.path(UNREAD), note);
    }

    fn header(&self) -> Vec<(String, i32)> {
        self.compiled().map(|b| dictionary_compiler::source_words(&b)).unwrap_or_default()
    }

    /// The 词库 page's list, by name.
    pub fn list(&self) -> io::Result<Vec<BaseDictionary>> {
        self.settle()?;
        let header = self.header();
        let damaged = self.damaged(&header).map_or_else(Vec::new, |d| d.1);
        let mut out: Vec<BaseDictionary> = Vec::new();
        for file in self.files(|f| is_source(f) || is_text(f))? {
            let name = name_of(&file).to_string();
            if out.iter().any(|d| d.name == name) {
                continue;
            }
            let (words, missing) = self.words_on(&header, &damaged, &file)?;
            out.push(BaseDictionary { name, on: is_on(&file), words, missing });
        }
        Ok(out)
    }

    // the words of the dictionaries on: a text and its gzip of one name counted once
    fn merged_words(&self) -> io::Result<i64> {
        Ok(self.list()?.iter().filter(|d| d.on).map(|d| i64::from(d.words)).sum())
    }

    /// [prepare]'s [lines] ([words] of them, its detection's) kept as dictionary [name], on; the app's
    /// [Dictionaries::make] then compiles them in.
    pub fn import(&self, lines: &Path, name: &str, words: i32) -> Result<(), Refusal> {
        if dictionary_name(&format!("{name}.txt")).as_deref() != Some(name) {
            return Err(Refusal::Name);
        }
        if words <= 0 {
            return Err(Refusal::NoWords);
        }
        fs::create_dir_all(&self.dir)?;
        if self.has(name) {
            return Err(Refusal::Taken);
        }
        if self.merged_words()? + i64::from(words) > MAX_WORDS as i64 {
            return Err(Refusal::Format(Reason::TooMany));
        }
        let temp = self.path(&format!("{}{TMP}", now_name(name, true)));
        let made = write_synced(&temp, &gzip(&fs::read(lines)?)).and_then(|_| {
            // one of its name came meanwhile: never renamed over it
            if self.has(name) {
                return Err(io::Error::new(io::ErrorKind::AlreadyExists, "taken"));
            }
            youmo_os_file::rename(&temp, self.path(&now_name(name, true)))
        });
        let _ = fs::remove_file(&temp);
        match made {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(Refusal::Taken),
            other => Ok(other?),
        }
    }

    /// [import](Self::import) and its compile as one import, [work] told: cancelled or not compiled in, the dictionary
    /// goes again and the base is as it was; [Refusal::Io] where it cannot go.
    pub fn import_made(
        &self,
        lines: &Path,
        name: &str,
        words: i32,
        base: Option<&Base>,
        work: &ImportWork,
    ) -> Result<(), Refusal> {
        if !work.began(Step::Saving) {
            return Err(Refusal::Cancelled);
        }
        self.import(lines, name, words)?;
        let made = self.make_told(base, work);
        if made.is_ok() && work.settle() {
            return Ok(());
        }
        self.removed(name)?;
        // the mark is of a list with the one just gone in it
        if self.make(base).is_ok() {
            let _ = fs::remove_file(self.path(FAILED));
        }
        Err(match made {
            Err(e) if !work.cancelled() => Refusal::Unmade(e),
            _ => Refusal::Cancelled,
        })
    }

    // an import's own, so that one said to be undone is
    fn removed(&self, name: &str) -> Result<(), Refusal> {
        match self.delete(name) {
            Ok(true) => Ok(()),
            _ => {
                Err(Refusal::Io(io::Error::other(format!("「{name}」的文件没能删掉，它还在基础词库里，请在那里删除"))))
            }
        }
    }

    /// [name] turned [on] or off; false where it is not there. One past what the compiler takes is refused and left
    /// off: its compile would fail at every start.
    pub fn turn(&self, name: &str, on: bool) -> Result<bool, Refusal> {
        self.settle()?;
        let list = self.list()?;
        let Some(d) = list.iter().find(|d| d.name == name) else { return Ok(false) };
        if d.on == on {
            return Ok(true);
        }
        if on && self.merged_words()? + i64::from(d.words) > MAX_WORDS as i64 {
            return Err(Refusal::Format(Reason::TooMany));
        }
        for (from, to) in [(text_name(name, !on), text_name(name, on)), (now_name(name, !on), now_name(name, on))] {
            let from = self.path(&from);
            if from.exists() {
                youmo_os_file::rename(from, self.path(&to))?;
            }
        }
        Ok(true)
    }

    /// [name]'s files, text first so the two never part; false where one of them stays.
    pub fn delete(&self, name: &str) -> io::Result<bool> {
        // one imported again under its name, not compiled yet, is another
        let (stamp, mut damaged) = self.damaged(&self.header()).unwrap_or_default();
        if let Some(i) = damaged.iter().position(|d| d == name) {
            damaged.remove(i);
            self.note_damaged(&stamp, &damaged);
        }
        let mut all = true;
        for p in self.files_of(name) {
            all &= match fs::remove_file(&p) {
                Ok(()) => true,
                Err(e) => e.kind() == io::ErrorKind::NotFound,
            };
        }
        Ok(all)
    }

    fn sources(&self) -> io::Result<Vec<String>> {
        self.files(|f| f.ends_with(GZ))
    }

    /// The sources on as they are now, with the base: an app update with a new pack is another stamp.
    fn stamp_of(&self, sources: &[String], base: Option<&Base>) -> io::Result<String> {
        let mut d = Sha256::new();
        let fingerprint = base.map_or("null", |b| b.fingerprint.as_str());
        d.update(format!("{REVISION} {fingerprint}\n"));
        for f in sources {
            let m = fs::metadata(self.path(f))?;
            d.update(format!("{f}\u{0}{}\u{0}{}\n", m.len(), modified_ms(&m)));
        }
        Ok(d.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }

    /// For the keyboard's additions: the compiled file as its header names it (a stale one is used till the next
    /// compile); the rest is not read here.
    pub fn seen(&self, base: Option<&Base>) -> io::Result<Merged> {
        let sources = self.sources()?;
        let path = self.path(FILE);
        let stamp = if sources.is_empty() { None } else { Some(self.stamp_of(&sources, base)?) };
        let texts = !self.files(|f| f.ends_with(TEXT))?.is_empty();
        Ok(match compiled_header(&path) {
            Some((compiled, of)) => Merged {
                dictionary: Some(RsMergedRef { path: path.to_string_lossy().into_owned(), stamp: compiled.clone() }),
                // told again once an index is made, or a damaged file made again of the same dictionaries
                token: [&format!("{FILE} {compiled} {}", fs::metadata(&path).map_or(0, |m| modified_ms(&m)))]
                    .into_iter()
                    .chain(&self.indexed(&compiled))
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(" "),
                unindexed: self.index_owed(&compiled, base),
                stale: of != base.map_or("", |b| b.fingerprint.as_str()),
                pending: texts || stamp.as_deref() != Some(compiled.as_str()),
            },
            None => Merged {
                dictionary: None,
                token: sources.join(" "),
                unindexed: false,
                stale: false,
                pending: texts || !sources.is_empty(),
            },
        })
    }

    /// Whether [Dictionaries::make] is owed. [unasked] (a start, a restore; not the 词库 page): not where it failed on
    /// these files before, or ended its process twice (its memory, most likely), which it would do at every start; what
    /// that left goes then, so never asked while [Dictionaries::make] runs.
    pub fn owed(&self, base: Option<&Base>, unasked: bool) -> io::Result<bool> {
        let seen = self.seen(base)?;
        if !(seen.pending || seen.stale || seen.unindexed) {
            return Ok(false);
        }
        let given_up = unasked && self.marked() == Some(self.work_stamp(base)?);
        if given_up {
            self.sweep();
        }
        Ok(!given_up)
    }

    // the files [make] works on as they are now, unconverted texts too: the sources' stamp where there are none
    fn work_stamp(&self, base: Option<&Base>) -> io::Result<String> {
        self.stamp_of(&self.files(|f| f.ends_with(GZ) || f.ends_with(TEXT))?, base)
    }

    fn marked(&self) -> Option<String> {
        fs::read_to_string(self.path(FAILED)).ok()
    }

    /// [work] marked while it runs, as Android's begin and fail: one a kill ended is done once more, and a second kill
    /// is its failure.
    fn marking<T>(&self, base: Option<&Base>, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let stamp = self.work_stamp(base).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let once = format!("{stamp}{ONCE}");
        let mark = self.path(FAILED);
        // a mark not written (no room) keeps nothing from being done
        let _ = fs::write(&mark, if self.marked().as_ref() == Some(&once) { &stamp } else { &once });
        let done = work();
        let _ = if done.is_ok() { fs::remove_file(&mark) } else { fs::write(&mark, &stamp) };
        done
    }

    /// The dictionaries on compiled into [FILE] where it is not of them already (none: nothing to do, or none on, the
    /// file then deleted). A damaged gzip's words up to the damage are kept. Slow for a large one: off the main thread,
    /// the keyboard's engine told after ([Typist::set_additions_merged]).
    pub fn make(&self, base: Option<&Base>) -> Result<Option<Made>, String> {
        self.make_told(base, &ImportWork::default())
    }

    fn make_told(&self, base: Option<&Base>, work: &ImportWork) -> Result<Option<Made>, String> {
        let at = |e: io::Error| format!("{}: {e}", self.dir.display());
        self.settle().map_err(at)?;
        self.sweep();
        if !self.files(is_text).map_err(at)?.is_empty() {
            self.marking(base, || self.convert_texts().map_err(at))?;
        }
        let sources = self.sources().map_err(at)?;
        let dest = self.path(FILE);
        if sources.is_empty() {
            for of_it in self.files(|f| f == INDEXED || is_index(f)).map_err(at)? {
                let _ = fs::remove_file(self.path(&of_it));
            }
            match fs::remove_file(&dest) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(at(e)),
                _ => return Ok(None),
            }
        }
        let stamp = self.stamp_of(&sources, base).map_err(at)?;
        if self.compiled().is_some_and(|b| DictionaryFile::open(&b, true).is_ok_and(|f| f.stamp == stamp)) {
            // those there opened too: one damaged is as long as it was
            if !self.indexed_ims(base).is_empty() || self.path(INDEXED).exists() {
                let _ = self.marking(base, || self.index(&stamp, base));
            } else {
                // a kill may have come between the file and its mark's end
                let _ = fs::remove_file(self.path(FAILED));
            }
            return Ok(None);
        }
        let made = self.marking(base, || self.compile(&sources, &stamp, base, work))?;
        // the import stands without them
        let _ = self.marking(base, || self.index(&stamp, base));
        Ok(Some(made))
    }

    // a killed compile's files, as large as the words, which one not done again would leave
    fn sweep(&self) {
        let _ = fs::remove_dir_all(self.path(&format!(".{FILE}.build")));
        let _ = fs::remove_file(self.path(&format!("{FILE}{TMP}")));
    }

    fn compile(&self, sources: &[String], stamp: &str, base: Option<&Base>, work: &ImportWork) -> Result<Made, String> {
        let names: Vec<&str> = sources.iter().map(|f| name_of(f)).collect();
        let data = base.and_then(Base::data);
        let none = |_: &[u16], _: &[i32]| false;
        let has = data.as_ref().map(dictionary_compiler::in_base);
        let in_base: &dyn Fn(&[u16], &[i32]) -> bool = match &has {
            Some(h) => h,
            None => &none,
        };
        let fingerprint = base.map_or("", |b| b.fingerprint.as_str());
        let failed = |e| format!("{FILE}: {e}");
        let mut compiler = Compiler::beside(&names, &self.path(FILE));
        compiler.rename = |from, to| youmo_os_file::rename(from, to);
        let mut damaged = Vec::new();
        let all: u64 = sources.iter().map(|f| self.unpacked(f)).sum::<u64>().max(1);
        let (mut read, mut told) = (0u64, 0u64);
        for (i, f) in sources.iter().enumerate() {
            let source = map_file(&self.path(f)).map_err(|e| format!("{}: {e}", self.dir.display()))?;
            let line = &mut |l: &str| {
                read += l.len() as u64 + 1;
                if read >= told {
                    told = read + TOLD;
                    if !work.went(Step::Compiling, read as f32 / all as f32) {
                        return Err(CompileError(CANCELLED.into()));
                    }
                }
                compiler.line(i, l)
            };
            if text_lines(&source, line).map_err(failed)? {
                damaged.push(names[i].to_string());
            }
        }
        let mut went = |share: f32| match share {
            s if s < 1.0 => work.went(Step::Merging, s),
            s => work.went(Step::Writing, s - 1.0),
        };
        let made = compiler.finish(stamp, fingerprint, in_base, &mut went).map_err(failed)?;
        self.note_damaged(stamp, &damaged);
        Ok(made)
    }

    // the text's length as [file], a gzip, ends with it: for a share alone, as one cut short ends with anything
    fn unpacked(&self, file: &str) -> u64 {
        let end = || {
            let mut f = File::open(self.path(file)).ok()?;
            f.seek(SeekFrom::End(-4)).ok()?;
            let mut size = [0; 4];
            f.read_exact(&mut size).ok()?;
            Some(u64::from(u32::from_le_bytes(size)))
        };
        end().unwrap_or(0)
    }
}

/// A gzip's lines as `str::lines` has them, a piece of its text held at a time, one past [MAX_KEPT_LINE] skipped; a
/// damaged one's as far as it read. Whether it was damaged.
fn text_lines<E>(gzip: &[u8], take: &mut dyn FnMut(&str) -> Result<(), E>) -> Result<bool, E> {
    let (mut rest, mut read, mut long) = (Vec::new(), 0, false);
    let mut take = |text: &[u8]| {
        String::from_utf8_lossy(text).lines().filter(|l| l.len() <= MAX_KEPT_LINE).try_for_each(&mut *take)
    };
    let mut taken = Ok(());
    let damaged = inflated(gzip, &mut |mut piece| {
        read += piece.len();
        if long {
            let end = piece.iter().position(|&b| b == b'\n');
            long = end.is_none();
            piece = end.map_or(&[], |e| &piece[e + 1..]);
        }
        match piece.iter().rposition(|&b| b == b'\n') {
            None => rest.extend_from_slice(piece),
            Some(end) => {
                rest.extend_from_slice(&piece[..=end]);
                taken = take(&rest);
                rest.clear();
                rest.extend_from_slice(&piece[end + 1..]);
            }
        }
        if rest.len() > MAX_KEPT_LINE {
            long = true;
            rest.clear();
        }
        taken.is_ok() && read <= MAX_KEPT_TEXT
    });
    taken?;
    take(&rest).map(|()| damaged)
}

/// The compiled file's stamp and the base it was compiled against, from its header and meta alone: the keyboard
/// (77 MB on iOS) cannot hold a large file twice, and the engine maps it and checks it through when told.
fn compiled_header(path: &Path) -> Option<(String, String)> {
    let mut f = File::open(path).ok()?;
    let mut head = [0u8; HEAD];
    f.read_exact(&mut head).ok()?;
    let count = u32::from_le_bytes(head[16..20].try_into().ok()?) as usize;
    if count > MAX_SECTIONS {
        return None;
    }
    let mut entries = vec![0u8; count * ENTRY];
    f.read_exact(&mut entries).ok()?;
    let entry =
        entries.as_chunks::<ENTRY>().0.iter().find(|e| i32::from_le_bytes(e[..4].try_into().unwrap()) == META)?;
    let offset = u64::from_le_bytes(entry[8..16].try_into().ok()?);
    let length = u64::from_le_bytes(entry[16..24].try_into().ok()?);
    if length > MAX_META {
        return None;
    }
    let mut meta = vec![0u8; length as usize];
    f.seek(SeekFrom::Start(offset)).ok()?;
    f.read_exact(&mut meta).ok()?;
    // the real header with the meta its one section, so DataFile checks magic, kind and versions as for the whole
    let mut one = head.to_vec();
    one[16..20].copy_from_slice(&1u32.to_le_bytes());
    one.extend_from_slice(&entry[..8]);
    one.extend_from_slice(&((HEAD + ENTRY) as u64).to_le_bytes());
    one.extend_from_slice(&length.to_le_bytes());
    one.extend_from_slice(&meta);
    let meta = DataFile::open(&one, KIND_USER_DICTIONARY, dictionary_file::VERSION, false).ok()?.meta(META).ok()?;
    // as DictionaryFile::open: a file of other syllables is not this build's
    let count = meta.get("syllableCount").and_then(|v| v.parse::<i32>().ok())?;
    let checksum = meta.get("syllableChecksum").and_then(|v| v.parse::<i64>().ok()).unwrap_or(-1);
    if !syllables().matches(count as i64, checksum) {
        return None;
    }
    Some((meta.get("stamp").cloned().unwrap_or_default(), meta.get("base").cloned().unwrap_or_default()))
}

impl Typist {
    /// [Typist::set_additions] with the base's dictionaries as [Dictionaries::seen] found them.
    pub fn set_additions_merged(
        &self,
        phrases: &str,
        common_words: &str,
        rare_chars: &str,
        merged: &Merged,
    ) -> Result<(), String> {
        let additions = RsAdditions {
            phrases: phrases.to_string(),
            common_words: common_words.to_string(),
            rare_chars: rare_chars.to_string(),
            dictionaries: merged.token.clone(),
            dictionary: merged.dictionary.clone(),
            dictionary_stale: merged.stale,
            indexes: merged.dictionary.as_ref().and_then(|d| Some(Path::new(&d.path).parent()?.to_str()?.to_string())),
            indexes_made: true,
            ..Default::default()
        };
        self.reload(additions)
    }
}

#[cfg(test)]
#[path = "base_dictionaries_tests.rs"]
mod tests;

// the clock a test sets a source's time with
#[cfg(test)]
fn set_time(path: &Path, ms: u64) {
    let t = UNIX_EPOCH + std::time::Duration::from_millis(ms);
    File::options().write(true).open(path).unwrap().set_modified(t).unwrap();
}

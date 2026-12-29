// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 并入基础词库 for Android: a picked dictionary told apart and read through, and the ones kept compiled into the one
//! file the engine maps. The app keeps the files, its threads and what it shows.

use crate::listener::Opened;
use crate::owner::{map_file, map_opened};
use std::cell::Cell;
use std::collections::HashMap;
use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use youmo_engine::PinyinData;
use youmo_engine::data::{Bytes, DataFile};
use youmo_engine::phrase::kt_lines;
use youmo_engine::text::charset::Charset;
use youmo_engine::user::dictionary_compiler::{self, CANCELLED, Compiler};
use youmo_engine::user::dictionary_file::{DictionaryFile, VERSION};
use youmo_engine::user::dictionary_format::{self, AnalyseError, Analysis, Cancelled, GuessFailure, Options, Reason};
use youmo_engine::user::import_files::scel;
use youmo_engine::user::imports::{libime_files, word_text};
use youmo_engine::user::{word_list_files, word_lists};

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Error)]
pub enum DictionaryError {
    Cancelled,
    /// Not read or not written.
    Io {
        reason: String,
    },
    /// Read, and not what its name says.
    Damaged {
        reason: String,
    },
    /// Its words past what a dictionary of its kind makes.
    TooLarge {
        reason: String,
    },
}

impl fmt::Display for DictionaryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DictionaryError::Cancelled => f.write_str(CANCELLED),
            DictionaryError::Io { reason }
            | DictionaryError::Damaged { reason }
            | DictionaryError::TooLarge { reason } => f.write_str(reason),
        }
    }
}

impl std::error::Error for DictionaryError {}

type Result<T> = std::result::Result<T, DictionaryError>;

fn io(path: &str) -> impl Fn(io::Error) -> DictionaryError + '_ {
    move |e| DictionaryError::Io { reason: format!("{path}: {e}") }
}

// a cell dictionary that did not read, or whose words are past their limit
fn unread(path: &str) -> impl Fn(io::Error) -> DictionaryError + '_ {
    move |e| match scel::refusal(&e) {
        Reason::TooLarge => DictionaryError::TooLarge { reason: format!("{path}: {e}") },
        _ => io(path)(e),
    }
}

fn damaged(reason: impl fmt::Display) -> DictionaryError {
    DictionaryError::Damaged { reason: reason.to_string() }
}

/// What a file was read as, each by its Kotlin enum's place, the charset by its name ([dictionary_analyse]).
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum RsAnalysis {
    Refused {
        reason: String,
    },
    Detected {
        charset: String,
        source: i32,
        order: Option<i32>,
        reading: i32,
        weight: i32,
        words: i32,
        text_only: i32,
        unread: i32,
        guessed: i32,
        unguessed: i32,
        /// Why the base refuses it; none if it takes it.
        refused_for_base: Option<String>,
    },
}

/// The readings of words with none of their own.
#[derive(Clone, Debug, uniffi::Enum)]
pub enum RsGuessed {
    Read { readings: HashMap<String, String> },
    Failed,
    Cancelled,
}

#[uniffi::export(with_foreign)]
pub trait DictionaryWork: Send + Sync {
    /// Told how far the work is, 0 to 1 (a compile: [DictionaryCompile::finish]); false stops it.
    fn went(&self, share: f32) -> bool;
    fn guess(&self, texts: Vec<String>) -> RsGuessed;
}

/// The base the words are held to: the text pack's pinyin data, mapped.
#[derive(uniffi::Object)]
pub struct DictionaryBase {
    bytes: Bytes,
}

#[uniffi::export]
impl DictionaryBase {
    #[uniffi::constructor]
    pub fn open(file: Opened) -> Result<Arc<Self>> {
        let bytes = map_opened(file, "pinyin data").map_err(io("pinyin data"))?;
        PinyinData::open(&bytes, false).map_err(damaged)?;
        Ok(Arc::new(DictionaryBase { bytes }))
    }
}

/// What [text] is, its words written to [lines] as `text pin'yin weight` as the base keeps them; [guesses]: words with
/// no reading are asked of [work].
#[uniffi::export]
pub fn dictionary_analyse(
    text: String,
    lines: String,
    base: Option<Arc<DictionaryBase>>,
    guesses: bool,
    work: Arc<dyn DictionaryWork>,
) -> Result<RsAnalysis> {
    let data = base.as_ref().map(|b| PinyinData::open(&b.bytes, false)).transpose().map_err(damaged)?;
    let has = data.as_ref().map(|d| dictionary_compiler::in_base(d));
    let mut knows = has.map(|has| move |t: &str, path: &[i32]| has(&t.encode_utf16().collect::<Vec<_>>(), path));
    let mut guess = |texts: &[String]| match work.guess(texts.to_vec()) {
        RsGuessed::Read { readings } => Ok(texts.iter().map(|t| (t.clone(), readings.get(t).cloned())).collect()),
        RsGuessed::Failed => Err(GuessFailure::Failed),
        RsGuessed::Cancelled => Err(GuessFailure::Cancelled),
    };
    let mut out = BufWriter::new(File::create(&lines).map_err(io(&lines))?);
    let mut failed = None;
    // the rest is not read once a write failed (a full disk)
    let stopped = Cell::new(false);
    let mut write = |line: &str| {
        if failed.is_none() {
            failed = out.write_all(line.as_bytes()).and_then(|_| out.write_all(b"\n")).err();
            stopped.set(failed.is_some());
        }
    };
    let mut progress = |share: f32| if !stopped.get() && work.went(share) { Ok(()) } else { Err(Cancelled) };
    let options = Options {
        size: std::fs::metadata(&text).map_err(io(&text))?.len(),
        write: Some(&mut write),
        knows: knows.as_mut().map(|k| k as &mut dictionary_format::Knows),
        guess: guesses.then_some(&mut guess as &mut dictionary_format::Guess),
        progress: Some(&mut progress),
    };
    let mut open = || Ok(Box::new(BufReader::new(File::open(&text)?)) as _);
    let analysed = dictionary_format::analyse(&mut open, options);
    if let Some(e) = failed {
        return Err(io(&lines)(e));
    }
    out.flush().map_err(io(&lines))?;
    match analysed {
        Err(AnalyseError::Io(e)) => Err(io(&text)(e)),
        Err(AnalyseError::Cancelled) => Err(DictionaryError::Cancelled),
        Ok(Analysis::Refused(r)) => Ok(RsAnalysis::Refused { reason: r.name().into() }),
        Ok(Analysis::Detected(d)) => Ok(RsAnalysis::Detected {
            charset: d.charset.name().into(),
            source: d.source as i32,
            order: d.order.map(|o| o as i32),
            reading: d.reading as i32,
            weight: d.weight as i32,
            words: d.words,
            text_only: d.text_only,
            unread: d.unread,
            guessed: d.guessed,
            unguessed: d.unguessed,
            refused_for_base: d.refused_for_base().map(|r| r.name().into()),
        }),
    }
}

/// A 搜狗 `.scel` ([sogou]) or a libime `.dict` as a text dictionary's lines, written to [out].
#[uniffi::export]
pub fn dictionary_text(file: String, sogou: bool, out: String) -> Result<()> {
    // not read in: a libime file's words may take more than its size beside it
    let bytes = map_file(Path::new(&file)).map_err(io(&file))?;
    let mut w = BufWriter::new(File::create(&out).map_err(io(&out))?);
    if sogou {
        scel::write_text_dictionary(&bytes, &mut w).map_err(unread(&file))?;
    } else {
        let mut failed = None;
        let mut line = |l: String| {
            if failed.is_none() {
                failed = writeln!(w, "{l}").err();
            }
        };
        libime_files::pinyin_lines(&bytes, &mut line).map_err(damaged)?;
        if let Some(e) = failed {
            return Err(io(&out)(e));
        }
    }
    w.flush().map_err(io(&out))
}

/// A `.scel`'s lines as the user dictionary takes them.
#[uniffi::export]
pub fn scel_lines(bytes: Vec<u8>) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    let read = scel::read(&bytes, &mut |w| {
        lines.push(w.line());
        Ok(())
    });
    read.map(|_| lines).map_err(unread("scel"))
}

/// What is read of a kept dictionary, the same on every platform: bytes of text, inflated, and of a line.
#[derive(Clone, Copy, Debug, uniffi::Record)]
pub struct RsKeptLimits {
    pub text: u64,
    pub line: u32,
}

#[uniffi::export]
pub fn dictionary_kept_limits() -> RsKeptLimits {
    RsKeptLimits { text: dictionary_format::MAX_KEPT_TEXT as u64, line: dictionary_format::MAX_KEPT_LINE as u32 }
}

/// Those of [lines], a libime text dictionary's, that read: `text pin'yin cost`.
#[uniffi::export]
pub fn dictionary_lines(lines: Vec<String>) -> Vec<String> {
    lines.iter().filter_map(|l| word_text::dictionary_text(l)).collect()
}

/// An export of the user dictionary at [file], its words written to [out] as the base takes them.
#[uniffi::export]
pub fn export_as_dictionary(file: String, out: String) -> Result<()> {
    let mut open = || Ok(Box::new(File::open(&file)?) as _);
    let charset = word_list_files::charset(&mut open).map_err(io(&file))?;
    let mut w = BufWriter::new(File::create(&out).map_err(io(&out))?);
    let mut unread = None;
    let lines: Box<dyn Iterator<Item = String>> = if charset == Charset::Utf8 {
        // as this app writes one: a line at a time, whatever its size
        let mut input = BufReader::new(File::open(&file).map_err(io(&file))?);
        let unread = &mut unread;
        Box::new(std::iter::from_fn(move || {
            let mut line = String::new();
            let read = input.read_line(&mut line).map_err(|e| *unread = Some(e)).ok()?;
            (read > 0).then_some(line)
        }))
    } else {
        Box::new(std::iter::once(word_lists::decode(&std::fs::read(&file).map_err(io(&file))?)))
    };
    let lines = lines.flat_map(|text| kt_lines(&text).into_iter().map(String::from).collect::<Vec<_>>());
    let written = word_list_files::base_lines(lines).try_for_each(|l| writeln!(w, "{l}")).and_then(|_| w.flush());
    unread.map_or(Ok(()), |e| Err(io(&file)(e)))?;
    written.map_err(io(&out))
}

/// A text file's characters, whichever encoding it is in: a BOM's, UTF-8, else GB18030.
#[uniffi::export]
pub fn imported_text(bytes: Vec<u8>) -> String {
    word_lists::decode(&bytes)
}

/// [imported_text] of a file the user picked; None for one that is no text.
#[uniffi::export]
pub fn picked_text(bytes: Vec<u8>) -> Option<String> {
    word_lists::picked_text(&bytes).ok()
}

/// Whether a file that starts with [head] is an export of the user dictionary this app wrote.
#[uniffi::export]
pub fn is_own_export(head: Vec<u8>) -> bool {
    word_list_files::is_own_export(&head)
}

/// Whether a file that starts with [head] is a backup of what is learned, or its journal alone.
#[uniffi::export]
pub fn is_learning_backup(head: Vec<u8>) -> bool {
    youmo_engine::learn::backup::learn_backup::is_backup(&head)
}

/// Whether a file that starts with [head] is an export of the user dictionary, the old ones' too.
#[uniffi::export]
pub fn is_user_export(head: Vec<u8>) -> bool {
    word_list_files::is_user_export(&head)
}

/// A compiled file's stamp and the base it was split from.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsCompiledFile {
    pub stamp: String,
    pub base: String,
    pub words: i32,
    pub in_base: i32,
}

/// How [text] scores at each reading the compiled file at [path] has it by; none where it has it not, or there is no file.
/// For the app's tests alone: it reads the file whole.
#[uniffi::export]
pub fn dictionary_scores(path: String, text: String) -> Vec<f32> {
    let Ok(bytes) = std::fs::read(&path) else { return Vec::new() };
    let Ok(file) = DictionaryFile::open(&bytes, false) else { return Vec::new() };
    let text: Vec<u16> = text.encode_utf16().collect();
    file.places_of(&text).into_iter().map(|p| file.score(p)).collect()
}

/// The compiled file at [path]; [verify]: its sections' checksums too, which reads it all.
#[uniffi::export]
pub fn dictionary_compiled(path: String, verify: bool) -> Result<RsCompiledFile> {
    let length = std::fs::metadata(&path).map_err(io(&path))?.len();
    let bytes = File::open(&path).and_then(|f| crate::owner::map_region(f, 0, length, &path)).map_err(io(&path))?;
    let file = DictionaryFile::open(&bytes, verify).map_err(damaged)?;
    Ok(RsCompiledFile {
        stamp: file.stamp.clone(),
        base: file.base.clone(),
        words: file.size,
        in_base: file.size - file.trie_words,
    })
}

/// Which format the compiled file at [path] is in; none if it is no engine data file.
#[uniffi::export]
pub fn dictionary_version(path: String) -> Option<u32> {
    let mut head = Vec::new();
    File::open(&path).ok()?.take(64).read_to_end(&mut head).ok()?;
    DataFile::kind_version(&head)
}

/// The format a compile writes and the engine reads.
#[uniffi::export]
pub fn dictionary_version_now() -> u32 {
    VERSION
}

/// How many words each source of the compiled file at [path] read, by name.
#[uniffi::export]
pub fn dictionary_sources(path: String) -> HashMap<String, i32> {
    let mapped = map_file(Path::new(&path));
    mapped.map(|b| dictionary_compiler::source_words(&b).into_iter().collect()).unwrap_or_default()
}

/// What a compile made: its words, those the base has, and the lines not read.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RsMade {
    pub words: i32,
    pub in_base: i32,
    pub unread: i32,
}

/// A compile in the making: each source's lines handed over as they are read.
#[derive(uniffi::Object)]
pub struct DictionaryCompile {
    compiler: Mutex<Option<Compiler>>,
}

impl DictionaryCompile {
    fn with<T>(&self, f: impl FnOnce(&mut Option<Compiler>) -> Result<T>) -> Result<T> {
        f(&mut self.compiler.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

fn compile_error(e: dictionary_compiler::CompileError) -> DictionaryError {
    if e.0 == CANCELLED { DictionaryError::Cancelled } else { DictionaryError::Io { reason: e.0 } }
}

fn finished() -> DictionaryError {
    damaged("the compile is over")
}

#[uniffi::export]
impl DictionaryCompile {
    /// Of the sources of those [names], into the file [dest].
    #[uniffi::constructor]
    pub fn new(names: Vec<String>, dest: String) -> Arc<Self> {
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        Arc::new(DictionaryCompile { compiler: Mutex::new(Some(Compiler::beside(&names, Path::new(&dest)))) })
    }

    /// Whole lines of the source of that place among the names.
    pub fn lines(&self, source: u32, text: String) -> Result<()> {
        self.with(|c| {
            let c = c.as_mut().ok_or_else(finished)?;
            kt_lines(&text).iter().try_for_each(|l| c.line(source as usize, l)).map_err(compile_error)
        })
    }

    /// The file at its place, whole or not at all; [work] is told 0 to 1 of the words merged, then 1 to 2 of the file
    /// written.
    pub fn finish(
        &self,
        stamp: String,
        base: Option<Arc<DictionaryBase>>,
        fingerprint: String,
        work: Arc<dyn DictionaryWork>,
    ) -> Result<RsMade> {
        let compiler = self.with(|c| c.take().ok_or_else(finished))?;
        let data = base.as_ref().map(|b| PinyinData::open(&b.bytes, false)).transpose().map_err(damaged)?;
        let has = data.as_ref().map(|d| dictionary_compiler::in_base(d));
        let in_base = |text: &[u16], path: &[i32]| has.as_ref().is_some_and(|h| h(text, path));
        let made = compiler.finish(&stamp, &fingerprint, &in_base, &mut |share| work.went(share));
        made.map(|m| RsMade { words: m.words, in_base: m.in_base, unread: m.unread }).map_err(compile_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // [content] exported as a dictionary: its lines
    fn exported(name: &str, content: &[u8]) -> Vec<String> {
        let dir = std::env::temp_dir().join(format!("youmo-export-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (file, out) = (dir.join("in").display().to_string(), dir.join("out").display().to_string());
        std::fs::write(&file, content).unwrap();
        export_as_dictionary(file, out.clone()).unwrap();
        let lines = std::fs::read_to_string(&out).unwrap().lines().map(String::from).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        lines
    }

    #[test]
    fn an_exports_words_read_the_same_whichever_its_charset_and_line_ends() {
        let text = "你好 ni'hao 100\n\n绿 lv 3\n";
        let words = exported("lf", text.as_bytes());
        assert_eq!(words.len(), 2, "{words:?}");
        assert_eq!(exported("crlf", text.replace('\n', "\r\n").as_bytes()), words);
        assert_eq!(exported("cr", text.replace('\n', "\r").as_bytes()), words);
        assert_eq!(exported("bom", format!("\u{feff}{}", text.trim_end()).as_bytes()), words);
        let utf16: Vec<u8> = "\u{feff}".encode_utf16().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect();
        assert_eq!(exported("utf16", &utf16), words);
    }

    #[test]
    fn an_empty_libime_file_is_damaged_not_unread() {
        let file = std::env::temp_dir().join(format!("youmo-empty-{}.dict", std::process::id()));
        std::fs::write(&file, []).unwrap();
        let out = file.with_extension("out").display().to_string();
        let read = dictionary_text(file.display().to_string(), false, out.clone());
        assert!(matches!(read, Err(DictionaryError::Damaged { .. })), "{read:?}");
        for f in [file.display().to_string(), out] {
            std::fs::remove_file(f).unwrap();
        }
    }
}

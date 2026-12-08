//! The word library in and out of files, as Android's 导入词库 and 导出: an export is a learning backup (`.fxlb`); a
//! picked file is one, or a word list (text, Rime, libime's `.dict`, Sogou's `.scel`). The app reads a picked file
//! through ([prepare]: bounded, refused before anything changes) and hands the keyboard what came of it.

use crate::typist::{Typist, describe};
use std::fs::File;
use std::io::{self, ErrorKind, Read, Write};
use std::path::Path;
use std::sync::atomic::Ordering;
use youmo_engine::learn::backup::learn_backup;
use youmo_engine::text::charset::Charset;
use youmo_engine::user::dictionary_format::{self, Analysis, MAX_LINE, Options};
pub use youmo_engine::user::dictionary_format::{Detected, Order, Reason, Source};
use youmo_engine::user::import_files::scel;
use youmo_engine::user::imports::libime_files;
use youmo_engine::user::{word_list_files, word_lists};
use youmo_engine_ffi::{RsBackupOp, RsBackupResult, RsLearningOp, RsLearningResult};

/// `LearningRestore.MAX_BACKUP`.
pub const MAX_BACKUP: usize = 64 << 20;
/// `ImportFiles.MAX_IMPORTED`, `PinyinDictManager.MAX_SCEL` and `MAX_LIBIME`.
pub const MAX_TEXT: usize = 8 << 20;
pub const MAX_SCEL: usize = 32 << 20;
pub const MAX_LIBIME: usize = 64 << 20;
/// `USER_MAX_WORDS`: imported words are held in memory.
pub const MAX_WORDS: usize = 100_000;
/// Lines handed to the keyboard of one list, the user's own export (which [MAX_WORDS] does not count) among them: its
/// thread imports them and lists the words again (99,000 of another's take 0.3 s on an M6, a phone some 4 times that).
pub const MAX_LINES: usize = 120_000;
/// `~` lines among them, the slowest: 60,000 take 0.5 s there, 119,000 take 1.2 s.
pub const MAX_LEARNED: usize = 60_000;
// what a list's lines, made from a file under its own bound, may come to
const MAX_PREPARED: usize = 32 << 20;
// a file system's own bound on a name; the record keeps it with each batch
const MAX_NAME: usize = 255;
const HEAD: usize = 64 << 10;

/// Why a file is not imported; nothing was written.
#[derive(Debug)]
pub enum Refusal {
    /// `learning_backup_failed`: named or begun as a backup, not a whole one.
    Backup,
    /// `dict_refused`, its reason.
    Format(Reason),
    /// `dict_too_large_for_user`: over [MAX_WORDS].
    Words,
    /// Not read, or what came of it not written.
    Io(io::Error),
}

impl From<io::Error> for Refusal {
    fn from(e: io::Error) -> Self {
        Refusal::Io(e)
    }
}

/// An export made: [install] this install's id, which it carries; [empty] when the library had nothing in it.
#[derive(Debug)]
pub struct Exported {
    pub install: i64,
    pub empty: bool,
}

/// A file that can be imported, as the app asks about it.
#[derive(Clone, Debug, PartialEq)]
pub enum Prepared {
    /// When it was made (ms) and by which install; none for a bare log, an older build's.
    Backup { made: Option<(i64, i64)> },
    /// [words] counted to the limit; [detected] none for the user's own export or lines of no one layout.
    Words { words: usize, detected: Option<Detected> },
}

// at most [max] bytes after [head], else TooLarge
fn read_whole(input: &mut dyn Read, head: Vec<u8>, max: usize) -> Result<Vec<u8>, Refusal> {
    let mut all = head;
    let left = (max + 1).saturating_sub(all.len());
    input.take(left as u64).read_to_end(&mut all)?;
    if all.len() > max { Err(Refusal::Format(Reason::TooLarge)) } else { Ok(all) }
}

/// Reads [input], a picked file named [name], through and writes [out] for [Typist::import_prepared]: a backup as it
/// is, a list as UTF-8 lines. On a refusal [out] is not to be used.
pub fn prepare(input: &mut dyn Read, name: &str, out: &Path) -> Result<Prepared, Refusal> {
    let mut head = Vec::new();
    input.take(HEAD as u64).read_to_end(&mut head)?;
    let name = name.to_lowercase();
    // whatever its name: a chat app or cloud drive may rename it
    if learn_backup::is_backup(&head) {
        let bytes = read_whole(input, head, MAX_BACKUP).map_err(|r| match r {
            Refusal::Format(_) => Refusal::Backup,
            other => other,
        })?;
        let backup = learn_backup::read(&bytes).map_err(|_| Refusal::Backup)?;
        write(out, &bytes)?;
        return Ok(Prepared::Backup { made: backup.head.map(|h| (h.time, h.install_id)) });
    }
    if name.ends_with(learn_backup::EXTENSION) {
        return Err(Refusal::Backup);
    }
    let text = if name.ends_with(".scel") {
        let bytes = read_whole(input, head, MAX_SCEL)?;
        let mut lines = Lines::default();
        scel::read(&bytes, &mut |w| {
            lines.push(&w.line());
            Ok(())
        })
        .map_err(|_| Refusal::Format(Reason::Unreadable))?;
        lines.text()?
    } else if name.ends_with(".dict") {
        let bytes = read_whole(input, head, MAX_LIBIME)?;
        let mut lines = Lines::default();
        libime_files::pinyin_lines(&bytes, &mut |l| lines.push(&l)).map_err(|_| Refusal::Format(Reason::Unreadable))?;
        lines.text()?
    } else {
        let bytes = read_whole(input, head, MAX_TEXT)?;
        let (found, text) = list(&bytes)?;
        write(out, text.as_bytes())?;
        return Ok(found);
    };
    let (found, text) = list(text.as_bytes())?;
    write(out, text.as_bytes())?;
    Ok(found)
}

// a converted dictionary's lines, kept only to the limits
#[derive(Default)]
struct Lines {
    text: String,
    count: usize,
}

impl Lines {
    fn push(&mut self, line: &str) {
        self.count += 1;
        if !self.over() {
            self.text.push_str(line);
            self.text.push('\n');
        }
    }

    fn over(&self) -> bool {
        self.count > MAX_LINES || self.text.len() > MAX_PREPARED
    }

    fn text(self) -> Result<String, Refusal> {
        if self.over() { Err(Refusal::Words) } else { Ok(self.text) }
    }
}

// what the list [bytes] is, by Android's rules for the user dictionary: only what is no text with words is refused
// outright, the rest read line by line; and the lines the keyboard is to read
fn list(bytes: &[u8]) -> Result<(Prepared, String), Refusal> {
    let analysed = dictionary_format::analyse(&mut || Ok(Box::new(bytes)), Options::default());
    let (mut text, mut lines, mut learned, mut own) = (String::new(), 0, 0, None);
    for line in word_lists::decode(bytes).split(['\n', '\r']) {
        let long = line.len() > MAX_LINE && line.encode_utf16().nth(MAX_LINE).is_some();
        if own.is_none() {
            // the first line with anything on it says whose the list is, a comment or not
            own = word_list_files::export_mark(line, true);
            if own.is_none() {
                continue;
            }
        } else if !long && word_lists::line(line).is_none() {
            continue;
        }
        lines += 1;
        learned += usize::from(line.trim_start().starts_with(word_list_files::LEARNED_MARK));
        if lines > MAX_LINES || learned > MAX_LEARNED {
            return Err(Refusal::Words);
        }
        // a number alone is no word: a line too long to be one is still counted unread
        text.push_str(if long { "0" } else { line });
        text.push('\n');
    }
    let own = own == Some(true);
    let (words, detected) = match analysed {
        _ if own => (0, None),
        Ok(Analysis::Refused(r @ (Reason::Encoding | Reason::Binary | Reason::NoWords))) => {
            return Err(Refusal::Format(r));
        }
        Ok(Analysis::Refused(_)) => (lines, None),
        Ok(Analysis::Detected(d)) => (usize::try_from(d.words.saturating_add(d.text_only)).unwrap_or(0), Some(d)),
        Err(_) => return Err(Refusal::Format(Reason::Unreadable)),
    };
    if words > MAX_WORDS { Err(Refusal::Words) } else { Ok((Prepared::Words { words, detected }, text)) }
}

/// A charset as the page names it (GBK, UTF-16), none for UTF-8.
pub fn charset_shown(c: Charset) -> Option<&'static str> {
    match c {
        Charset::Utf8 => None,
        Charset::Gb18030 => Some("GBK"),
        Charset::Utf16Le | Charset::Utf16Be => Some("UTF-16"),
    }
}

// beside [to] then renamed over it: whole or not there, on the disk before it is told of
fn write(to: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut temp = to.as_os_str().to_owned();
    temp.push(".tmp");
    let temp = Path::new(&temp);
    let done = (|| {
        let mut f = File::create(temp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(temp, to)?;
        // the name too, where a directory syncs: a clear after an export must not outlast it
        let _ = to.parent().map_or(Ok(()), |d| File::open(d)?.sync_all());
        Ok(())
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(temp);
    }
    done
}

/// What an import did; nothing changed but by `Words`, `Restored` and `Unsaved`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportDone {
    /// `import_words_done`'s counts.
    Words {
        imported: u64,
        added: u64,
        blocked: u64,
        unread: u64,
    },
    Restored,
    /// Some of it is in memory alone. Importing again writes it only on an engine opened anew: this one has the words.
    Unsaved,
    /// `dict_user_imports_full`: with those imported before, over [MAX_WORDS].
    Full,
    /// The prepared file is not there (done before, or removed).
    Gone,
}

/// `ImportLayer.Batch`: a list imported, [day] days since the epoch, [left] of its words not the user's yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchRow {
    pub id: i32,
    pub file: String,
    pub day: i32,
    pub left: i32,
}

impl Typist {
    fn backup(&self, op: RsBackupOp) -> Result<RsBackupResult, String> {
        match self.engine.learning(self.time(), None, RsLearningOp::Backup { op }, None, None) {
            Ok(RsLearningResult::Backup { result }) if result.ok => Ok(result),
            Ok(RsLearningResult::Backup { result }) => Err(result.error.unwrap_or_else(|| "not done".to_string())),
            Ok(_) => Err("the learning is not open".to_string()),
            Err(e) => Err(describe(&e)),
        }
    }

    // whether the last append to the learning record reached the disk
    fn record_saved(&self) -> Result<bool, String> {
        let saving = self.engine.learning(self.time(), None, RsLearningOp::Saving, None, None);
        Ok(matches!(saving.map_err(|e| describe(&e))?, RsLearningResult::Saving { saving: true, .. }))
    }

    /// Android's 导出 (`BackupOp.Copy`): the whole user library as a learning backup into [to].
    pub fn export_words(&self, to: &Path) -> Result<Exported, String> {
        let bytes = self.backup(RsBackupOp::Copy)?.bytes.ok_or("no copy made")?;
        let head = learn_backup::head_of(&bytes).map_err(|e| e.to_string())?;
        write(to, &bytes).map_err(|e| e.to_string())?;
        Ok(Exported { install: head.map_or(0, |h| h.install_id), empty: !learn_backup::holds_any(&bytes) })
    }

    /// Imports [from], which [prepare] wrote of the file named [name] and said holds [words] (none for a backup). An
    /// error may leave part of it done; importing it again does the rest.
    pub fn import_prepared(&self, from: &Path, name: &str, words: Option<usize>) -> Result<ImportDone, String> {
        let max = if words.is_some() { MAX_PREPARED } else { MAX_BACKUP };
        let mut bytes = Vec::new();
        match File::open(from).and_then(|f| f.take(max as u64 + 1).read_to_end(&mut bytes)) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(ImportDone::Gone),
            Err(e) => return Err(e.to_string()),
            Ok(_) if bytes.len() > max => return Err("too large".to_string()),
            Ok(_) => {}
        }
        let unsaved = self.listener.unsaved.load(Ordering::Relaxed);
        let lists_saved = || self.listener.unsaved.load(Ordering::Relaxed) == unsaved;
        let Some(words) = words else {
            // the record is written or it is an error
            self.backup(RsBackupOp::Restore { bytes })?;
            return Ok(if lists_saved() { ImportDone::Restored } else { ImportDone::Unsaved });
        };
        let already: usize = self.import_batches()?.iter().map(|b| usize::try_from(b.left).unwrap_or(0)).sum();
        // the user's own export (0) is never refused for those
        if words > 0 && already + words > MAX_WORDS {
            return Ok(ImportDone::Full);
        }
        let text = String::from_utf8(bytes).map_err(|_| "not UTF-8")?;
        let lines: Vec<String> = text.split('\n').map(str::to_string).collect();
        let name = name.chars().take(MAX_NAME).collect();
        let done = self.engine.import_words(self.time(), lines, name).map_err(|e| describe(&e))?;
        if !lists_saved() || (done.imported + done.learned > 0 && !self.record_saved()?) {
            return Ok(ImportDone::Unsaved);
        }
        Ok(ImportDone::Words {
            imported: done.imported,
            added: done.added + done.learned,
            blocked: done.blocked,
            unread: done.unread,
        })
    }

    /// Android's 导入的词 (`shownBatches`): the newest first, those with nothing left to undo left out.
    pub fn import_batches(&self) -> Result<Vec<BatchRow>, String> {
        let mut rows: Vec<BatchRow> = (self.engine.import_batches().map_err(|e| describe(&e))?)
            .into_iter()
            .filter(|b| b.left > 0)
            .map(|b| BatchRow { id: b.id, file: b.file.lossy(), day: b.local_day, left: b.left })
            .collect();
        rows.sort_by_key(|b| std::cmp::Reverse(b.id));
        Ok(rows)
    }

    /// 撤掉这批: [batch] as listed (a clear starts the ids anew), the user's own words staying. How many went; 0 for
    /// no such batch.
    pub fn drop_import(&self, batch: &BatchRow) -> Result<u64, String> {
        let same = |b: &BatchRow| (b.id, &b.file, b.day) == (batch.id, &batch.file, batch.day);
        if !self.import_batches()?.iter().any(same) {
            return Ok(0);
        }
        Ok(self.engine.drop_import(self.time(), batch.id).map_err(|e| describe(&e))?.unwrap_or(0))
    }
}

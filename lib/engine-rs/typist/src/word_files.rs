//! The word library in and out of files, as Android's 导入词库 and 导出: an export is a learning backup (`.fxlb`); a
//! picked file is one, or a word list (text, Rime, libime's `.dict`, Sogou's `.scel`). The app reads a picked file
//! through ([prepare]: bounded, refused before anything changes) and hands the keyboard what came of it.

use crate::import_work::{ImportWork, Step};
use crate::typist::{Removed, Typist, describe};
use std::fs::File;
use std::io::{self, ErrorKind, Read, Write};
use std::path::Path;
use std::sync::atomic::Ordering;
use youmo_engine::learn::backup::{backups, learn_backup, restore_stash};
use youmo_engine::text::charset::Charset;
use youmo_engine::user::dictionary_format::{self, AnalyseError, Analysis, Cancelled, MAX_LINE, Options};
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
    /// By its 取消.
    Cancelled,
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
    prepare_told(input, name, out, &ImportWork::default())
}

/// [prepare] for a page that shows [work] and may cancel it.
pub fn prepare_told(input: &mut dyn Read, name: &str, out: &Path, work: &ImportWork) -> Result<Prepared, Refusal> {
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
    if (name.ends_with(".scel") || name.ends_with(".dict")) && !work.began(Step::Converting) {
        return Err(Refusal::Cancelled);
    }
    let text = if name.ends_with(".scel") {
        let bytes = read_whole(input, head, MAX_SCEL)?;
        let mut lines = Lines::default();
        scel::read(&bytes, &mut |w| {
            lines.push(&w.line());
            Ok(())
        })
        .map_err(|e| Refusal::Format(scel::refusal(&e)))?;
        lines.text()?
    } else if name.ends_with(".dict") {
        let bytes = read_whole(input, head, MAX_LIBIME)?;
        let mut lines = Lines::default();
        libime_files::pinyin_lines(&bytes, &mut |l| lines.push(&l)).map_err(|_| Refusal::Format(Reason::Unreadable))?;
        lines.text()?
    } else {
        let bytes = read_whole(input, head, MAX_TEXT)?;
        let (found, text) = list(&bytes, work)?;
        write(out, text.as_bytes())?;
        return Ok(found);
    };
    let (found, text) = list(text.as_bytes(), work)?;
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
fn list(bytes: &[u8], work: &ImportWork) -> Result<(Prepared, String), Refusal> {
    let mut progress = |share| if work.went(Step::Analysing, share) { Ok(()) } else { Err(Cancelled) };
    let options = Options { size: bytes.len() as u64, progress: Some(&mut progress), ..Options::default() };
    let analysed = dictionary_format::analyse(&mut || Ok(Box::new(bytes)), options);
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
        Err(AnalyseError::Cancelled) => return Err(Refusal::Cancelled),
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
    /// The disk did not take all of it: importing again once there is room does the rest.
    Unsaved,
    /// A restore all saved, but of its imported words past the keyboard's memory the disk let none go: 导入的词 takes
    /// them back once there is room. Not one to try again, which would no longer go back to before it.
    Undropped,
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

/// Beside the learning: what [Typist::trim_restored] is still to look at, a line of the restores merged as the engine
/// opened, then one of each batch there after them (id, day).
const MERGED: &str = "learn.restored";

/// The restores left in [user_dir] for the engine to merge as it opens.
pub(crate) fn restores_waiting(user_dir: &Path) -> Vec<String> {
    let Ok(dirs) = std::fs::read_dir(user_dir.join(restore_stash::DIR)) else { return Vec::new() };
    dirs.filter_map(|d| d.ok()?.file_name().into_string().ok()).filter(|n| n.parse::<i64>().is_ok()).collect()
}

/// The batches to take back so that [now] holds [max] words at most, the largest first: only those a restore
/// [brought], even where that is not enough.
fn past(max: usize, now: Vec<BatchRow>, brought: impl Fn(&BatchRow) -> bool) -> Vec<BatchRow> {
    let words = |b: &BatchRow| usize::try_from(b.left).unwrap_or(0);
    let mut left: usize = now.iter().map(words).sum();
    let mut brought: Vec<BatchRow> = now.into_iter().filter(brought).collect();
    brought.sort_by_key(|b| std::cmp::Reverse(b.left));
    brought
        .into_iter()
        .take_while(|b| {
            let over = left > max;
            left = left.saturating_sub(words(b));
            over
        })
        .collect()
}

impl Typist {
    pub(crate) fn backup(&self, op: RsBackupOp) -> Result<RsBackupResult, String> {
        match self.engine.learning(self.time(), None, RsLearningOp::Backup { op }, None, None) {
            Ok(RsLearningResult::Backup { result }) if result.ok => Ok(result),
            Ok(RsLearningResult::Backup { result }) => Err(result.error.unwrap_or_else(|| "not done".to_string())),
            Ok(_) => Err("the learning is not open".to_string()),
            Err(e) => Err(describe(&e)),
        }
    }

    // whether the record takes what is learned, all of it so far is on the disk, and the changes refused
    fn saving(&self) -> Result<(bool, bool, i32), String> {
        match self.engine.learning(self.time(), None, RsLearningOp::Saving, None, None).map_err(|e| describe(&e))? {
            RsLearningResult::Saving { saving, whole, refused, .. } => Ok((saving, saving && whole, refused)),
            _ => Ok((false, false, 0)),
        }
    }

    /// The changes the disk did not take so far, the lists' too: more after one than before it, and that one is in memory
    /// alone or not done.
    pub fn refused(&self) -> i32 {
        self.saving().map_or(0, |s| s.2)
    }

    /// Whether all this engine learned reached the disk: the last append may have fitted where those before it did not.
    /// False too for a record that did not open or a list that did not read, which list as empty.
    pub fn record_saved(&self) -> Result<bool, String> {
        Ok(self.saving()?.1)
    }

    /// Whether the record opened and is written: 全部清空 needs no more, deleting a list that did not read.
    pub fn record_open(&self) -> Result<bool, String> {
        Ok(self.saving()?.0)
    }

    /// Whether what is learned now reaches the disk, for the line on top of ⋯; one that cannot be asked says nothing.
    pub fn learning_saved(&self) -> bool {
        self.saving().map_or(true, |s| s.0)
    }

    /// [change], for a page that says it is done; none where the disk did not take all of it.
    pub fn kept<T>(&self, change: impl FnOnce(&Typist) -> Result<T, String>) -> Result<Option<T>, String> {
        let unsaved = self.listener.unsaved.load(Ordering::Relaxed);
        let refused = self.saving()?.2;
        let done = change(self)?;
        let (_, whole, now) = self.saving()?;
        let lists = self.listener.unsaved.load(Ordering::Relaxed) == unsaved;
        Ok((lists && whole && now == refused).then_some(done))
    }

    /// Android's 导出 (`BackupOp.Copy`): the whole user library as a learning backup into [to].
    pub fn export_words(&self, to: &Path) -> Result<Exported, String> {
        let bytes = self.backup(RsBackupOp::Copy)?.bytes.ok_or("no copy made")?;
        let head = learn_backup::head_of(&bytes).map_err(|e| e.to_string())?;
        write(to, &bytes).map_err(|e| e.to_string())?;
        Ok(Exported { install: head.map_or(0, |h| h.install_id), empty: !learn_backup::holds_any(&bytes) })
    }

    /// Android's 退回恢复前 (`BackupOp.Revert`).
    pub fn revert_words(&self) -> Result<(), String> {
        self.backup(RsBackupOp::Revert).map(|_| ())
    }

    /// Imports [from], which [prepare] wrote of the file named [name] and said holds [words] (none for a backup). An
    /// error may leave part of it done; importing it again does the rest.
    pub fn import_prepared(&self, from: &Path, name: &str, words: Option<usize>) -> Result<ImportDone, String> {
        self.import_up_to(from, name, words, MAX_WORDS)
    }

    /// [Typist::import_prepared] where the keyboard's memory holds [most] imported words: a backup's past them are taken
    /// back, how many told.
    pub fn import_within(
        &self,
        from: &Path,
        name: &str,
        words: Option<usize>,
        most: usize,
    ) -> Result<(ImportDone, u64), String> {
        if words.is_some() {
            return Ok((self.import_up_to(from, name, words, most)?, 0));
        }
        self.restored_within(most, || self.import_up_to(from, name, None, most))
    }

    pub(crate) fn restored_within(
        &self,
        most: usize,
        restore: impl FnOnce() -> Result<ImportDone, String>,
    ) -> Result<(ImportDone, u64), String> {
        let had = self.import_batches()?;
        let done = restore()?;
        if !matches!(done, ImportDone::Restored | ImportDone::Unsaved) {
            return Ok((done, 0));
        }
        let mine = |b: &BatchRow| had.iter().any(|h| (&h.file, h.day) == (&b.file, b.day));
        let dropped = self.kept(|t| t.purge_past(most, |b| !mine(b)))?;
        Ok(match (dropped, done) {
            (Some(n), done) => (done, n),
            (None, ImportDone::Restored) => (ImportDone::Undropped, 0),
            (None, done) => (done, 0),
        })
    }

    // [past]'s, and again while the words another batch had too leave more
    fn purge_past(&self, most: usize, brought: impl Fn(&BatchRow) -> bool) -> Result<u64, String> {
        let mut gone = 0;
        loop {
            let now = self.import_batches()?;
            let over = past(most, now.clone(), &brought);
            gone += self.purge_imports(&over)?;
            if over.is_empty() || self.import_batches()? == now {
                return Ok(gone);
            }
        }
    }

    /// [stashes] merged as this engine opened on [user_dir], noted for [Typist::trim_restored]: the keyboard may be the
    /// one that merges them, and the user may import more before the app opens.
    pub(crate) fn note_restored(&self, user_dir: &Path, stashes: &[String]) -> Result<(), String> {
        let rows = self.import_batches()?.into_iter().map(|b| format!("{} {}\n", b.id, b.day));
        let note = format!("{}\n{}", stashes.join(" "), rows.collect::<String>());
        std::fs::write(user_dir.join(MERGED), note).map_err(|e| e.to_string())
    }

    /// [Typist::import_within]'s end for a restore merged as an engine opened on [user_dir], once: what the phone had
    /// before is in the copy kept for a revert. An error where the disk refused, to be tried again.
    pub fn trim_restored(&self, user_dir: &Path, most: usize) -> Result<u64, String> {
        let read = |path: &Path| match std::fs::read(path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        };
        let note = user_dir.join(MERGED);
        let Some(noted) = read(&note)? else { return Ok(0) };
        let noted = String::from_utf8_lossy(&noted).into_owned();
        let (stashes, rows) = noted.split_once('\n').unwrap_or_default();
        let copies = user_dir.join(backups::DIR);
        let since_copy = read(&copies.join(backups::BEFORE_RESTORE_STASHES))?.unwrap_or_default();
        let since_copy: Vec<String> = backups::parse_stashes(&since_copy).iter().map(i64::to_string).collect();
        // an older restore's copy says nothing of these
        let theirs = stashes.split(' ').any(|s| since_copy.iter().any(|c| c == s));
        let dropped = match read(&copies.join(backups::BEFORE_RESTORE))?.filter(|_| theirs) {
            None => 0,
            Some(copy) => {
                let before = learn_backup::read(&copy).map_err(|e| e.to_string())?.state.imports.batches();
                let row =
                    |id, file: &[u16], day, left| BatchRow { id, file: String::from_utf16_lossy(file), day, left };
                let mut had: Vec<BatchRow> = before.iter().map(|b| row(b.id, &b.file, b.local_day, b.count)).collect();
                let now = self.import_batches()?;
                let since = |b: &&BatchRow| !rows.lines().any(|r| r == format!("{} {}", b.id, b.day));
                had.extend(now.iter().filter(since).cloned());
                let mine = |b: &BatchRow| had.iter().any(|h| (&h.file, h.day) == (&b.file, b.day));
                self.kept(|t| t.purge_past(most, |b| !mine(b)))?.ok_or("not all of it saved")?
            }
        };
        std::fs::remove_file(&note).map_err(|e| e.to_string())?;
        Ok(dropped)
    }

    /// Restored, or Unsaved where the engine left the restore to be tried again: what decides that try, not the page.
    pub(crate) fn restored(&self, op: RsBackupOp) -> Result<ImportDone, String> {
        Ok(if self.backup(op)?.pending { ImportDone::Unsaved } else { ImportDone::Restored })
    }

    fn import_up_to(&self, from: &Path, name: &str, words: Option<usize>, most: usize) -> Result<ImportDone, String> {
        let max = if words.is_some() { MAX_PREPARED } else { MAX_BACKUP };
        let mut bytes = Vec::new();
        match File::open(from).and_then(|f| f.take(max as u64 + 1).read_to_end(&mut bytes)) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(ImportDone::Gone),
            Err(e) => return Err(e.to_string()),
            Ok(_) if bytes.len() > max => return Err("too large".to_string()),
            Ok(_) => {}
        }
        let Some(words) = words else { return self.restored(RsBackupOp::Restore { bytes }) };
        let unsaved = self.listener.unsaved.load(Ordering::Relaxed);
        let lists_saved = || self.listener.unsaved.load(Ordering::Relaxed) == unsaved;
        let already: usize = self.import_batches()?.iter().map(|b| usize::try_from(b.left).unwrap_or(0)).sum();
        // the user's own export (0) is never refused for those
        if words > 0 && already + words > most {
            return Ok(ImportDone::Full);
        }
        let text = String::from_utf8(bytes).map_err(|_| "not UTF-8")?;
        let lines: Vec<String> = text.split('\n').map(str::to_string).collect();
        let name = name.chars().take(MAX_NAME).collect();
        let refused = self.refused();
        let done = self.engine.import_words(self.time(), lines, name).map_err(|e| describe(&e))?;
        if !lists_saved() || !self.record_saved()? || self.refused() > refused {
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

    /// 撤掉这批: [batch] as listed (a clear starts the ids anew), the user's own words and another batch's staying. How
    /// many went; None for no such batch, or where the disk refused it.
    pub fn drop_import(&self, batch: &BatchRow) -> Result<Option<u64>, String> {
        let same = |b: &BatchRow| (b.id, &b.file, b.day) == (batch.id, &batch.file, batch.day);
        if !self.import_batches()?.iter().any(same) {
            return Ok(None);
        }
        self.engine.drop_import(self.time(), batch.id).map_err(|e| describe(&e))
    }

    /// [drop_import](Self::drop_import), and out of the record's file: for a keyboard short of memory, which would hold
    /// the dropped words till a fold. Reads the whole record, so not for the keyboard's own process.
    pub fn purge_import(&self, batch: &BatchRow) -> Result<u64, String> {
        self.purge_imports(std::slice::from_ref(batch))
    }

    /// [purge_import](Self::purge_import), undone by [Typist::undo_removal].
    pub fn remove_import(&self, batch: &BatchRow) -> Result<Removed, String> {
        let Some(count) = self.drop_import(batch)? else { return Ok(Removed { count: 0, undo: None }) };
        // before the purge, after which the record holds none of it
        let undo = self.engine.dropped_import(batch.id).map_err(|e| describe(&e))?;
        self.engine.purge_import(self.time(), batch.id).map_err(|e| describe(&e))?;
        Ok(Removed { count: usize::try_from(count).unwrap_or(usize::MAX), undo })
    }

    /// [purge_import](Self::purge_import) of each, all dropped first.
    pub fn purge_imports(&self, batches: &[BatchRow]) -> Result<u64, String> {
        let mut dropped = Vec::new();
        for b in batches {
            dropped.extend(self.drop_import(b)?.map(|n| (b.id, n)));
        }
        for (id, _) in &dropped {
            self.engine.purge_import(self.time(), *id).map_err(|e| describe(&e))?;
        }
        Ok(dropped.iter().map(|(_, n)| n).sum())
    }
}

#[cfg(test)]
mod past_tests {
    use super::*;

    #[test]
    fn a_restore_past_the_keyboards_memory_leaves_out_only_what_it_brought() {
        let batch = |id, file: &str, left| BatchRow { id, file: file.into(), day: 1, left };
        // a restore may number them anew
        let now = || vec![batch(1, "small", 2), batch(2, "mine", 8), batch(3, "large", 50)];
        let files = |max| past(max, now(), |b| b.file != "mine").into_iter().map(|b| b.file).collect::<Vec<_>>();
        assert_eq!(files(60), Vec::<String>::new());
        assert_eq!(files(10), ["large"]);
        assert_eq!(files(9), ["large", "small"]);
        assert_eq!(files(7), ["large", "small"], "the phone's own stays, past it alone or not");
    }
}

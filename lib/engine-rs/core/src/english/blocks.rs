// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! English words the user blocked (`EnglishBlocks`), a file of their own.

use super::chars::{is_upper, lower, lowercase};
use super::text::is_word;
use crate::platform::{UserFiles, write as write_file};
use crate::store::{OnError, Unsaved, replace_file};
use crate::text::charset::{Charset, java_lines};
use crate::text::{Text, u16s};
use crate::user::source_text::trim;
use crate::util::LinkedMap;
use std::io;
use std::sync::Arc;

/// `EnglishBlocks.FILE`.
pub const FILE: &str = "words.en.blocked";

fn unsaved(message: String) -> io::Error {
    io::Error::other(Unsaved(message))
}

/// What the file holds (`EnglishBlocks.read`): the words, the lines this build cannot read (a later build's), and
/// whether it did not read.
pub struct Read {
    pub words: LinkedMap<Text, ()>,
    pub unknown: Vec<String>,
    pub unread: bool,
}

/// `EnglishBlocks.read`: trimmed words a line, each once; other lines kept as they were, blank ones dropped.
pub fn read(dir: Option<&dyn UserFiles>, on_error: &dyn Fn(io::Error)) -> Read {
    let mut out = Read { words: LinkedMap::new(), unknown: Vec::new(), unread: false };
    let Some(file) = dir.map(|d| d.file(FILE)) else { return out };
    if !file.taken() {
        return out;
    }
    match file.read() {
        Ok(bytes) => {
            for line in java_lines(&Charset::Utf8.decode(&bytes)) {
                let line = trim(&String::from_utf16_lossy(line)).to_string();
                if line.is_empty() {
                    continue;
                }
                let t = u16s(&line);
                if is_word(&t) {
                    out.words.insert(t, ());
                } else {
                    out.unknown.push(line);
                }
            }
        }
        Err(e) => {
            on_error(e);
            out.unread = true;
        }
    }
    out
}

/// English words the user blocked (`EnglishBlocks`), in [FILE] (pinyin's need readings). Lower case blocks any case
/// (the: The); a capital only as written (US, not us).
pub struct EnglishBlocks {
    dir: Option<Arc<dyn UserFiles>>,
    on_error: OnError,
    // a file that did not read is not written over: memory is not all of it
    unread: bool,
    // in memory alone since the disk refused it
    unwritten: bool,
    refused: usize,
    /// As [LearnLog::only_kept](crate::learn::LearnLog::only_kept), for what is unblocked.
    pub only_kept: bool,
    // lines this build cannot read (a later build's) are written back as they were
    unknown: Vec<String>,
    words: LinkedMap<Text, ()>,
}

impl EnglishBlocks {
    pub fn new(dir: Option<Arc<dyn UserFiles>>, on_error: OnError) -> Self {
        let r = read(dir.as_deref(), &*on_error);
        EnglishBlocks {
            dir,
            on_error,
            unread: r.unread,
            unwritten: false,
            refused: 0,
            only_kept: false,
            unknown: r.unknown,
            words: r.words,
        }
    }

    /// In memory alone.
    pub fn in_memory() -> Self {
        Self::new(None, Arc::new(|_| {}))
    }

    /// Writes the disk did not take, so far.
    pub fn refused(&self) -> usize {
        self.refused
    }

    /// Whether the file read: one that did not is listed as empty.
    pub fn read_whole(&self) -> bool {
        !self.unread
    }

    /// Writes again what the disk refused; whether all is written.
    pub fn save(&mut self) -> bool {
        if self.unwritten {
            self.write();
        }
        !self.unwritten
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    pub fn blocked(&self) -> Vec<Text> {
        self.words.keys().cloned().collect()
    }

    pub fn has(&self, text: &[u16]) -> bool {
        !self.words.is_empty()
            && (self.words.contains_key(text)
                || text.iter().any(|&c| is_upper(c)) && self.words.contains_key(lowercase(text).as_slice()))
    }

    /// `block`: those newly blocked.
    pub fn block(&mut self, texts: &[Text]) -> Vec<Text> {
        let added: Vec<Text> =
            texts.iter().filter(|t| is_word(t) && self.words.insert((*t).clone(), ()).is_none()).cloned().collect();
        if !added.is_empty() {
            self.write();
        }
        added
    }

    /// `blockShown`: blocks the first form of [shown] that [known] has: as shown, first letter lowered, all lowered.
    pub fn block_shown(&mut self, shown: &[u16], known: impl Fn(&[u16]) -> bool) -> Vec<Text> {
        let mut first = shown.to_vec();
        if let Some(c) = first.first_mut() {
            *c = lower(*c);
        }
        let forms = [shown.to_vec(), first, lowercase(shown)];
        let form = forms.iter().find(|f| known(f)).cloned().unwrap_or_else(|| shown.to_vec());
        self.block(&[form])
    }

    /// `unblock`: those that were blocked.
    pub fn unblock(&mut self, texts: &[Text]) -> Vec<Text> {
        let was = self.only_kept.then(|| (self.words.clone(), self.unwritten));
        let gone: Vec<Text> = texts.iter().filter(|t| self.words.remove(*t).is_some()).cloned().collect();
        if gone.is_empty() {
            return gone;
        }
        self.write();
        if let Some(was) = was.filter(|_| self.unwritten) {
            (self.words, self.unwritten) = was;
            return Vec::new();
        }
        gone
    }

    /// `clear`: all, unknown lines too; a file that did not read is deleted unread.
    pub fn clear(&mut self) {
        if self.unread {
            self.words = LinkedMap::new();
            self.unknown.clear();
            let file = self.dir.as_ref().map(|d| d.file(FILE));
            match file {
                Some(f) if f.taken() && !f.delete() => {
                    (self.on_error)(unsaved(format!("{} did not read: not cleared", f.path())))
                }
                _ => (self.unread, self.unwritten) = (false, false),
            }
            return;
        }
        if self.words.is_empty() && self.unknown.is_empty() {
            return;
        }
        self.words = LinkedMap::new();
        self.unknown.clear();
        self.write();
    }

    fn write(&mut self) {
        let Some(dir) = &self.dir else { return };
        let file = dir.file(FILE);
        self.unwritten = true;
        if self.unread {
            return self.not_written(format!("{} did not read: not written over", file.path()));
        }
        // a set: an unknown line is written once
        let mut lines: LinkedMap<String, ()> = LinkedMap::new();
        for w in self.words.keys() {
            lines.insert(String::from_utf16_lossy(w), ());
        }
        for u in &self.unknown {
            lines.insert(u.clone(), ());
        }
        let out: String = lines.keys().map(|l| format!("{l}\n")).collect();
        dir.mkdirs();
        // the whole list or the one before it, never half
        let temp = dir.file(&format!("{FILE}.new"));
        match replace_file(&*file, &*temp, |t| write_file(t, out.as_bytes())) {
            Ok(()) => self.unwritten = false,
            Err(e) => self.not_written(format!("{} not written: {e}", file.path())),
        }
    }

    // in memory alone, or where [only_kept](Self::only_kept) not done, which the caller says
    fn not_written(&mut self, message: String) {
        self.refused += 1;
        (self.on_error)(if self.only_kept { io::Error::other(message) } else { unsaved(message) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::StdFiles;
    use std::sync::Mutex;

    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("youmo-en-blocks-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn u(s: &str) -> Text {
        u16s(s)
    }

    fn files(d: &std::path::Path) -> Option<Arc<dyn UserFiles>> {
        Some(Arc::new(StdFiles::new(d)))
    }

    #[test]
    fn a_line_that_does_not_read_is_kept_through_a_block() {
        let d = temp("kept");
        std::fs::write(d.join(FILE), "the\n!later form\n!later form\n").unwrap();
        let mut blocks = EnglishBlocks::new(files(&d), Arc::new(|_| {}));
        assert_eq!(blocks.blocked(), [u("the")]);
        blocks.block(&[u("US")]);
        assert_eq!(std::fs::read_to_string(d.join(FILE)).unwrap(), "the\nUS\n!later form\n");
        blocks.clear();
        assert!(blocks.blocked().is_empty());
        assert_eq!(std::fs::read_to_string(d.join(FILE)).unwrap(), "");
    }

    #[test]
    fn lower_case_blocks_any_case_a_capital_only_as_written() {
        let mut blocks = EnglishBlocks::in_memory();
        blocks.block(&[u("the"), u("US")]);
        assert!(blocks.has(&u("the")) && blocks.has(&u("The")) && blocks.has(&u("THE")) && blocks.has(&u("US")));
        assert!(!blocks.has(&u("us")) && !blocks.has(&u("Us")));
        let d = temp("case");
        EnglishBlocks::new(files(&d), Arc::new(|_| {})).block(&[u("US"), u("the")]);
        let mut again = EnglishBlocks::new(files(&d), Arc::new(|_| {}));
        assert_eq!(again.blocked(), [u("US"), u("the")]);
        assert_eq!(again.unblock(&[u("US"), u("us")]), [u("US")]);
        assert_eq!(again.block_shown(&u("Hello"), |w| w == u("hello").as_slice()), [u("hello")]);
    }

    #[test]
    fn a_list_that_did_not_read_is_not_written_over() {
        let d = temp("unread");
        std::fs::create_dir_all(d.join(FILE).join("x")).unwrap();
        let errors = Arc::new(Mutex::new(0));
        let e = errors.clone();
        let mut blocks = EnglishBlocks::new(files(&d), Arc::new(move |_| *e.lock().unwrap() += 1));
        assert_eq!(*errors.lock().unwrap(), 1);
        assert_eq!(blocks.block(&[u("the")]), [u("the")]);
        assert!(blocks.has(&u("The")));
        assert_eq!(*errors.lock().unwrap(), 2);
        assert!(d.join(FILE).join("x").exists());
    }
}

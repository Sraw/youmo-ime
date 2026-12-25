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

    /// `clear`: all, unknown lines too; a file that did not read is deleted unread. Whether none is left on the disk.
    pub fn clear(&mut self) -> bool {
        self.clear_list();
        // what a write killed halfway left has the words too
        if let Some(half) = self.dir.as_ref().map(|d| d.file(&format!("{FILE}.new")))
            && half.taken()
            && !half.delete()
        {
            (self.on_error)(unsaved(format!("{} not cleared", half.path())));
            return false;
        }
        !self.unread && !self.unwritten
    }

    fn clear_list(&mut self) {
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
        if self.words.is_empty() && self.unknown.is_empty() && !self.unwritten {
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::platform::StdFiles;
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::PathBuf;
    use std::sync::Mutex;

    // whether each error told is one the keyboard says as a change not kept
    type Told = Arc<Mutex<Vec<bool>>>;

    struct Disk(PathBuf);

    impl Disk {
        fn new(name: &str) -> Disk {
            let dir = std::env::temp_dir().join(format!("youmo-english-blocks-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("lists")).unwrap();
            Disk(dir)
        }

        fn lists(&self) -> PathBuf {
            self.0.join("lists")
        }

        fn writable(&self, writable: bool) {
            let mode = if writable { 0o755 } else { 0o555 };
            fs::set_permissions(self.lists(), fs::Permissions::from_mode(mode)).unwrap();
        }

        fn text(&self) -> String {
            fs::read_to_string(self.lists().join(FILE)).unwrap()
        }

        fn with(&self, text: &str) -> (EnglishBlocks, Told) {
            fs::write(self.lists().join(FILE), text).unwrap();
            self.open()
        }

        // in the list's place what no read takes for a file, yet a rename could go over
        fn unreadable(&self) -> (EnglishBlocks, Told) {
            symlink(&self.0, self.lists().join(FILE)).unwrap();
            self.open()
        }

        fn open(&self) -> (EnglishBlocks, Told) {
            let told = Told::default();
            let t = told.clone();
            let on_error = move |e: io::Error| t.lock().unwrap().push(e.get_ref().is_some_and(|r| r.is::<Unsaved>()));
            (EnglishBlocks::new(Some(Arc::new(StdFiles::new(self.lists()))), Arc::new(on_error)), told)
        }
    }

    impl Drop for Disk {
        fn drop(&mut self) {
            let _ = fs::set_permissions(self.lists(), fs::Permissions::from_mode(0o755));
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn words(of: &[&str]) -> Vec<Text> {
        of.iter().map(|w| u16s(w)).collect()
    }

    #[test]
    fn a_list_that_did_not_read_is_not_written_over() {
        let disk = Disk::new("unread");
        let (mut blocks, told) = disk.unreadable();
        assert!(!blocks.read_whole() && blocks.is_empty());
        assert_eq!(*told.lock().unwrap(), [false]);
        assert_eq!(blocks.block(&words(&["the"])), words(&["the"]));
        assert!(blocks.has(&u16s("The")), "blocked till the process ends");
        assert_eq!((blocks.refused(), blocks.save()), (1, false));
        assert_eq!(*told.lock().unwrap(), [false, true, true]);
        assert!(fs::symlink_metadata(disk.lists().join(FILE)).unwrap().is_symlink());
    }

    #[test]
    fn a_line_that_does_not_read_is_kept_through_a_block() {
        let disk = Disk::new("later");
        let (mut blocks, _) = disk.with(" the \n\n!later form\nthe\n");
        assert_eq!(blocks.blocked(), words(&["the"]));
        blocks.block(&words(&["US", "!no word"]));
        assert_eq!(disk.text(), "the\nUS\n!later form\n");
        assert_eq!(blocks.unblock(&words(&["the", "us"])), words(&["the"]));
        assert_eq!(disk.text(), "US\n!later form\n");
    }

    #[test]
    fn a_block_the_disk_refuses_stands_in_memory_and_is_written_by_a_save() {
        let disk = Disk::new("refused");
        let (mut blocks, told) = disk.with("US\n");
        disk.writable(false);
        assert_eq!(blocks.block(&words(&["the"])), words(&["the"]));
        assert!(blocks.has(&u16s("the")) && blocks.refused() == 1);
        assert!(!blocks.save());
        assert_eq!((disk.text().as_str(), &told.lock().unwrap()[..]), ("US\n", &[true, true][..]));
        disk.writable(true);
        assert!(blocks.save() && blocks.save());
        assert_eq!(disk.text(), "US\nthe\n");
    }

    #[test]
    fn an_unblock_the_disk_refuses_is_undone_only_where_none_but_kept_ones_are_wanted() {
        let disk = Disk::new("only-kept");
        let (mut blocks, told) = disk.with("the\nUS\n");
        disk.writable(false);
        blocks.only_kept = true;
        assert!(blocks.unblock(&words(&["the"])).is_empty());
        assert_eq!(blocks.blocked(), words(&["the", "US"]));
        assert!(blocks.save(), "nothing is left to write");
        blocks.only_kept = false;
        assert_eq!(blocks.unblock(&words(&["the"])), words(&["the"]));
        assert!(!blocks.has(&u16s("the")) && !blocks.save());
        assert_eq!(told.lock().unwrap()[..2], [false, true]);
    }

    #[test]
    fn a_clear_empties_the_list_and_a_later_versions_lines() {
        let disk = Disk::new("clear");
        for text in ["the\n!later form\n", "!later form\n", "the\n"] {
            let (mut blocks, _) = disk.with(text);
            blocks.clear();
            assert!(blocks.is_empty());
            assert_eq!(disk.text(), "", "{text}");
            blocks.block(&words(&["US"]));
            assert_eq!(disk.text(), "US\n", "{text}");
        }
    }

    #[test]
    fn a_clear_takes_what_a_write_killed_halfway_left() {
        let disk = Disk::new("half");
        for text in ["", "the\n"] {
            let half = disk.lists().join(format!("{FILE}.new"));
            fs::write(&half, "US\n").unwrap();
            let (mut blocks, told) = disk.with(text);
            blocks.clear();
            assert!(!half.exists() && told.lock().unwrap().is_empty(), "{text:?}");
        }
    }

    #[test]
    fn a_clear_the_disk_refused_is_done_by_the_next() {
        let disk = Disk::new("clear-refused");
        let (mut blocks, _) = disk.with("the\n");
        disk.writable(false);
        assert!(!blocks.clear() && blocks.is_empty());
        assert_eq!(disk.text(), "the\n");
        disk.writable(true);
        assert!(blocks.clear());
        assert_eq!(disk.text(), "");
    }

    #[test]
    fn a_clear_deletes_a_list_that_did_not_read_or_says_it_could_not() {
        let disk = Disk::new("clear-unread");
        let (mut blocks, told) = disk.unreadable();
        blocks.block(&words(&["the"]));
        disk.writable(false);
        blocks.clear();
        assert!(blocks.is_empty() && !blocks.read_whole());
        assert_eq!(*told.lock().unwrap(), [false, true, true]);
        disk.writable(true);
        blocks.clear();
        assert!(blocks.read_whole() && blocks.save());
        blocks.block(&words(&["US"]));
        assert_eq!(disk.text(), "US\n");
    }

    #[test]
    fn lower_case_blocks_any_case_a_capital_only_as_written() {
        let mut blocks = EnglishBlocks::in_memory();
        blocks.block(&[u16s("the"), u16s("US")]);
        assert!(
            blocks.has(&u16s("the")) && blocks.has(&u16s("The")) && blocks.has(&u16s("THE")) && blocks.has(&u16s("US"))
        );
        assert!(!blocks.has(&u16s("us")) && !blocks.has(&u16s("Us")));
        let disk = Disk::new("case");
        disk.open().0.block(&[u16s("US"), u16s("the")]);
        let mut again = disk.open().0;
        assert_eq!(again.blocked(), [u16s("US"), u16s("the")]);
        assert_eq!(again.unblock(&[u16s("US"), u16s("us")]), [u16s("US")]);
        assert_eq!(again.block_shown(&u16s("Hello"), |w| w == u16s("hello").as_slice()), [u16s("hello")]);
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The word lists as the learning's backups read them, through the user model's own decoders.

use super::source_text::trim;
use super::{word_list_files, word_lists};
use crate::english::text::is_word;
use crate::learn::backup::{ListedWord, StashLists, WordListText};
use crate::phrase::kt_lines;
use crate::platform::UserFiles;
use crate::text::charset::{Charset, java_lines};
use crate::text::{Text, u16s};
use crate::util::LinkedMap;
use std::io;

/// `EnglishBlocks.FILE`.
pub const ENGLISH_BLOCKED: &str = "words.en.blocked";

/// `WordListFiles.isUserExport` and `WordLists.decode(..).lineSequence()`; `WordLists(dir)` and
/// `EnglishBlocks(dir).blocked` as `RestoreStash` reads a stash.
pub struct BackupLists;

impl WordListText for BackupLists {
    fn is_user_export(&self, head: &[u8]) -> bool {
        word_list_files::is_user_export(head)
    }

    fn decode_lines(&self, bytes: &[u8]) -> Vec<Text> {
        kt_lines(&word_lists::decode(bytes)).into_iter().map(u16s).collect()
    }
}

impl StashLists for BackupLists {
    fn word_lists(
        &self,
        dir: &dyn UserFiles,
        on_error: &dyn Fn(io::Error),
    ) -> (Vec<ListedWord>, Vec<ListedWord>, Vec<Text>) {
        let (added, blocked, always) = word_lists::WordLists::read(dir, on_error);
        let listed = |e: &super::Entry| ListedWord::new(e.text.clone(), e.apostrophed());
        (
            added.iter().map(listed).collect(),
            blocked.iter().map(listed).collect(),
            always.iter().map(|t| u16s(t)).collect(),
        )
    }

    fn english_blocked(&self, dir: &dyn UserFiles, on_error: &dyn Fn(io::Error)) -> Vec<Text> {
        english_blocked(dir, on_error)
    }
}

/// `EnglishBlocks(dir).blocked`: trimmed words a line, first of each kept; a line not a word is left out.
pub fn english_blocked(dir: &dyn UserFiles, on_error: &dyn Fn(io::Error)) -> Vec<Text> {
    let mut out: LinkedMap<Text, ()> = LinkedMap::new();
    let file = dir.file(ENGLISH_BLOCKED);
    if !file.taken() {
        return Vec::new();
    }
    match file.read() {
        Ok(bytes) => {
            for line in java_lines(&Charset::Utf8.decode(&bytes)) {
                let t = u16s(trim(&String::from_utf16_lossy(line)));
                if is_word(&t) {
                    out.insert(t, ());
                }
            }
        }
        Err(e) => on_error(e),
    }
    out.keys().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::StdFiles;
    use std::cell::Cell;

    fn temp() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("youmo-backup-lists-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn s(t: &[u16]) -> String {
        String::from_utf16_lossy(t)
    }

    #[test]
    fn reads_a_stash_as_the_lists_do() {
        let d = temp();
        std::fs::write(d.join(word_lists::ADDED), "你好 nihao\n世界\tshi'jie 3\n你好 ni'hao\n?? later\n").unwrap();
        std::fs::write(d.join(word_lists::BLOCKED), "坏词 huai'ci\n").unwrap();
        std::fs::write(d.join(word_lists::ALWAYS), "世界\n走了\n").unwrap();
        std::fs::write(d.join(ENGLISH_BLOCKED), "  the \nUS\r\nnot a word\nthe\n\n").unwrap();
        let dir = StdFiles::new(&d);
        let errors = Cell::new(0);
        let on_error = |_| errors.set(errors.get() + 1);
        let (added, blocked, always) = BackupLists.word_lists(&dir, &on_error);
        let words = |l: &[ListedWord]| l.iter().map(|w| format!("{} {}", s(&w.text), s(&w.code))).collect::<Vec<_>>();
        // libime's lines: a reading apostrophed a syllable a character, so `nihao` is no word's
        assert_eq!(words(&added), ["世界 shi'jie", "你好 ni'hao"]);
        assert_eq!(words(&blocked), ["坏词 huai'ci"]);
        assert_eq!(always.iter().map(|t| s(t)).collect::<Vec<_>>(), ["世界"]);
        // the voice list is written back pruned
        assert_eq!(std::fs::read_to_string(d.join(word_lists::ALWAYS)).unwrap(), "世界\n");
        let english = BackupLists.english_blocked(&dir, &on_error);
        assert_eq!(english.iter().map(|t| s(t)).collect::<Vec<_>>(), ["the", "US"]);
        assert_eq!(errors.get(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn decodes_and_recognises_as_word_list_files_do() {
        let gb: &[u8] = &[0xC4, 0xE3, 0xBA, 0xC3, b' ', b'n', b'i', b'h', b'a', b'o', b'\r', b'\n'];
        let lines = BackupLists.decode_lines(gb);
        assert_eq!(lines.iter().map(|t| s(t)).collect::<Vec<_>>(), ["你好 nihao", ""]);
        let mut le = vec![0xFF, 0xFE];
        le.extend("a\rb".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(BackupLists.decode_lines(&le).iter().map(|t| s(t)).collect::<Vec<_>>(), ["a", "b"]);
        assert!(BackupLists.is_user_export(b"# youmo-words 1\n"));
        assert!(BackupLists.is_user_export("\u{FEFF}  !坏 huai\n".as_bytes()));
        assert!(!BackupLists.is_user_export(b"hello world\n"));
    }
}

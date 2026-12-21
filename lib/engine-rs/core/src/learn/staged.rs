// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The stretches each table's runs staged ([Staged]), kept beside the record so a restart does not lose them: a line a
//! sighting, folded when long. Not in the record, so in no backup, and a build that does not know it never reads it.

use crate::platform::LogFile;
use crate::session::table_run_words::{STAGED, Staged};
use crate::store::{delete_replaced, replace_file};
use crate::text::Text;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::sync::Arc;

/// Beside the record's file.
pub const SUFFIX: &str = ".staged";
const HEADER: &str = "youmo-staged 1";
/// Lines at most before the file is written anew from what is staged; twice what is staged where that is more.
pub const MOST_LINES: usize = 4 * STAGED;

pub struct StagedStore {
    file: Option<Arc<dyn LogFile>>,
    by_im: BTreeMap<Text, Staged>,
    // the file begins with our header line: without, the next read takes it for another build's
    ours: bool,
    // those of the file, or the sightings since a disk refused its first, and at how many it is written anew
    lines: usize,
    fold_at: usize,
    // the last writing anew failed
    refused: bool,
    // an append failed since the last writing anew: part of a line may be there
    torn: bool,
    read: bool,
}

fn line(im: &[u16], text: &[u16], before: &[u16], after: &[u16]) -> String {
    let s = |t: &[u16]| String::from_utf16_lossy(t);
    format!("{}\t{}\t{}\t{}\n", s(im), s(text), s(before), s(after))
}

impl StagedStore {
    pub fn new(file: Option<Arc<dyn LogFile>>) -> Self {
        let by_im = BTreeMap::new();
        StagedStore { file, by_im, ours: false, lines: 0, fold_at: 0, refused: false, torn: false, read: false }
    }

    /// [Staged::seen] for [im]'s table, kept.
    pub fn seen(&mut self, im: &[u16], text: &[u16], before: &[u16], after: &[u16]) -> bool {
        self.read();
        let learned = self.by_im.entry(im.to_vec()).or_default().seen(text, before, after);
        let fields = [im, text, before, after];
        if fields.iter().any(|f| f.iter().any(|&c| c == u16::from(b'\t') || c == u16::from(b'\n'))) {
            return learned;
        }
        if self.lines >= self.fold_at && self.fold() {
            return learned;
        }
        if !self.ours {
            self.lines += 1;
            return learned;
        }
        if let Some(f) = &self.file {
            match f.append().and_then(|mut o| o.write_all(line(im, text, before, after).as_bytes())) {
                Ok(()) => {
                    self.lines += 1;
                    if std::mem::take(&mut self.torn) {
                        // the disk takes writes again: written anew at the next sighting
                        self.fold_at = self.lines;
                    }
                }
                Err(_) => {
                    self.torn = true;
                    if self.refused {
                        // a disk refusing both: counted as a line, so written anew after as many as [fold] waits for
                        self.lines += 1;
                    } else {
                        self.fold_at = self.lines;
                    }
                }
            }
        }
        learned
    }

    /// Stretches staged for [im].
    pub fn len(&self, im: &[u16]) -> usize {
        self.by_im.get(im).map_or(0, Staged::len)
    }

    /// Nothing staged, on disk either; an error, and all as it was, if the file stays.
    pub fn clear(&mut self) -> io::Result<()> {
        if let Some(f) = &self.file {
            delete_replaced(&**f)?;
        }
        self.by_im.clear();
        (self.ours, self.lines, self.fold_at, self.refused, self.torn) = (false, 0, 0, false, false);
        self.read = true;
        Ok(())
    }

    fn read(&mut self) {
        if std::mem::replace(&mut self.read, true) {
            return;
        }
        let Some(f) = &self.file else { return };
        let Ok(bytes) = f.read() else { return };
        let text = String::from_utf8_lossy(&bytes);
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            // another build's: written anew at the next sighting
            return;
        }
        (self.ours, self.fold_at) = (true, MOST_LINES);
        for l in lines {
            self.lines += 1;
            let u = |s: &str| -> Text { s.encode_utf16().collect() };
            if let [im, text, before, after] = l.split('\t').collect::<Vec<_>>()[..] {
                self.by_im.entry(u(im)).or_default().seen(&u(text), &u(before), &u(after));
            }
        }
    }

    // whether the file is written anew
    fn fold(&mut self) -> bool {
        let Some(f) = &self.file else { return false };
        let mut out = format!("{HEADER}\n");
        let mut lines = 0;
        for (im, staged) in &self.by_im {
            for (text, before, after) in staged.sightings() {
                out.push_str(&line(im, &text, &before, &after));
                lines += 1;
            }
        }
        let written = replace_file(&**f, &*f.beside(".new"), |t| crate::platform::write(t, out.as_bytes()));
        self.refused = written.is_err();
        if written.is_ok() {
            (self.ours, self.lines, self.fold_at, self.torn) = (true, lines, MOST_LINES.max(2 * lines), false);
        } else {
            // not tried again at each sighting: the disk may refuse for long
            self.fold_at = self.lines + STAGED;
        }
        written.is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::StdFile;

    struct Dir(std::path::PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let d = std::env::temp_dir().join(format!("youmo-staged-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            Dir(d)
        }

        fn file(&self) -> Arc<dyn LogFile> {
            Arc::new(StdFile::new(self.0.join("learn.log.staged")))
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn u(s: &str) -> Text {
        s.encode_utf16().collect()
    }

    fn seen(s: &mut StagedStore, im: &str, text: &str, before: &str, after: &str) -> bool {
        s.seen(&u(im), &u(text), &u(before), &u(after))
    }

    #[test]
    fn a_stretch_seen_before_a_restart_is_learned_when_seen_after_it() {
        let d = Dir::new("restart");
        let mut s = StagedStore::new(Some(d.file()));
        assert!(!seen(&mut s, "wubi", "甜王", "叫", "来"));
        let mut s = StagedStore::new(Some(d.file()));
        assert!(!seen(&mut s, "zrm", "甜王", "去", ""), "another table's stage is its own");
        assert!(seen(&mut s, "wubi", "甜王", "去", ""));
    }

    #[test]
    fn the_file_is_folded_and_reads_back_the_same_stage() {
        let d = Dir::new("fold");
        let mut s = StagedStore::new(Some(d.file()));
        // the same two neighbours again and again: never learned, seen far more than the file holds lines
        for i in 0..MOST_LINES + 10 {
            let text = format!("{}王", char::from_u32(0x4e00 + (i % 300) as u32).unwrap());
            assert!(!seen(&mut s, "wubi", &text, "叫", "来"));
        }
        assert_eq!(s.len(&u("wubi")), STAGED);
        let on_disk = String::from_utf8(d.file().read().unwrap()).unwrap();
        assert!(on_disk.lines().count() <= MOST_LINES + 1, "{}", on_disk.lines().count());
        let mut again = StagedStore::new(Some(d.file()));
        again.read();
        assert_eq!(again.by_im[&u("wubi")].sightings(), s.by_im[&u("wubi")].sightings());
        // the newest stays: one other neighbour each side and it is learned
        let newest = format!("{}王", char::from_u32(0x4e00 + ((MOST_LINES + 9) % 300) as u32).unwrap());
        assert!(seen(&mut again, "wubi", &newest, "去", ""));
    }

    // the lines of the file after each of [n] more sightings by the last of [tables]
    fn lines_after(s: &mut StagedStore, d: &Dir, tables: &[&str], n: usize) -> Vec<usize> {
        let sight = |s: &mut StagedStore, im: &str, i: usize| {
            let text = format!("{}王", char::from_u32(0x4e00 + i as u32).unwrap());
            // two neighbours before it, one after: never learned
            assert!(!seen(s, im, &text, "叫", "来") && !seen(s, im, &text, "去", "来"));
        };
        tables.iter().for_each(|im| (0..STAGED).for_each(|i| sight(s, im, i)));
        let lines = || String::from_utf8(d.file().read().unwrap()).unwrap().lines().count();
        (0..n)
            .map(|i| {
                sight(s, tables[tables.len() - 1], STAGED + i);
                lines()
            })
            .collect()
    }

    #[test]
    fn tables_full_have_their_file_appended_to_not_written_anew_at_each_sighting() {
        let d = Dir::new("tables");
        let mut s = StagedStore::new(Some(d.file()));
        let lines = lines_after(&mut s, &d, &["wubi", "cj", "erbi"], 50);
        assert!(lines[0] > MOST_LINES, "{lines:?}");
        assert!(lines.windows(2).filter(|w| w[1] != w[0] + 2).count() <= 1, "{lines:?}");
    }

    #[test]
    fn a_file_the_disk_does_not_write_anew_is_appended_to() {
        let d = Dir::new("refused");
        let mut s = StagedStore::new(Some(d.file()));
        assert!(!seen(&mut s, "wubi", "甜王", "叫", "来"));
        std::fs::create_dir_all(d.0.join("learn.log.staged.new/in the way")).unwrap();
        let lines = lines_after(&mut s, &d, &["wubi", "cj", "erbi"], 50);
        assert!(lines[0] > MOST_LINES && lines.windows(2).all(|w| w[1] == w[0] + 2), "{lines:?}");
        let mut again = StagedStore::new(Some(d.file()));
        again.read();
        assert_eq!(again.by_im[&u("erbi")].sightings(), s.by_im[&u("erbi")].sightings());
    }

    #[test]
    fn a_file_of_another_build_is_left_unread_and_written_anew() {
        let d = Dir::new("other");
        crate::platform::write(&*d.file(), "youmo-staged 9\nwubi\t甜王\t叫\t来\n".as_bytes()).unwrap();
        let mut s = StagedStore::new(Some(d.file()));
        assert!(!seen(&mut s, "wubi", "甜王", "去", ""));
        let on_disk = String::from_utf8(d.file().read().unwrap()).unwrap();
        assert_eq!(on_disk, "youmo-staged 1\nwubi\t甜王\t去\t\n");
    }

    #[test]
    fn cleared_it_is_gone_from_disk_too() {
        let d = Dir::new("clear");
        let mut s = StagedStore::new(Some(d.file()));
        assert!(!seen(&mut s, "wubi", "甜王", "叫", "来"));
        // and what a fold killed halfway left
        let half = d.file().beside(".new");
        crate::platform::write(&*half, "youmo-staged 1\nwubi\t甜王\t叫\t来\n".as_bytes()).unwrap();
        s.clear().unwrap();
        assert!(!d.file().exists() && !half.exists());
        let mut s = StagedStore::new(Some(d.file()));
        assert!(!seen(&mut s, "wubi", "甜王", "去", ""));
    }
}

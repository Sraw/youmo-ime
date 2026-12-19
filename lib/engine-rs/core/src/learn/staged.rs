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
/// Lines at most before the file is written anew from what is staged.
pub const MOST_LINES: usize = 4 * STAGED;

pub struct StagedStore {
    file: Option<Arc<dyn LogFile>>,
    by_im: BTreeMap<Text, Staged>,
    lines: usize,
    read: bool,
}

fn line(im: &[u16], text: &[u16], before: &[u16], after: &[u16]) -> String {
    let s = |t: &[u16]| String::from_utf16_lossy(t);
    format!("{}\t{}\t{}\t{}\n", s(im), s(text), s(before), s(after))
}

impl StagedStore {
    pub fn new(file: Option<Arc<dyn LogFile>>) -> Self {
        StagedStore { file, by_im: BTreeMap::new(), lines: 0, read: false }
    }

    /// [Staged::seen] for [im]'s table, kept.
    pub fn seen(&mut self, im: &[u16], text: &[u16], before: &[u16], after: &[u16]) -> bool {
        self.read();
        let learned = self.by_im.entry(im.to_vec()).or_default().seen(text, before, after);
        let fields = [im, text, before, after];
        if fields.iter().any(|f| f.iter().any(|&c| c == u16::from(b'\t') || c == u16::from(b'\n'))) {
            return learned;
        }
        // a file without its header line is another build's to the next read
        if self.lines == 0 || self.lines >= MOST_LINES {
            self.fold();
        } else if let Some(f) = &self.file {
            let written = f.append().and_then(|mut o| o.write_all(line(im, text, before, after).as_bytes()));
            self.lines = if written.is_ok() { self.lines + 1 } else { MOST_LINES };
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
        self.lines = 0;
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
            self.lines = MOST_LINES;
            return;
        }
        for l in lines {
            self.lines += 1;
            let u = |s: &str| -> Text { s.encode_utf16().collect() };
            if let [im, text, before, after] = l.split('\t').collect::<Vec<_>>()[..] {
                self.by_im.entry(u(im)).or_default().seen(&u(text), &u(before), &u(after));
            }
        }
    }

    fn fold(&mut self) {
        let Some(f) = &self.file else { return };
        let mut out = format!("{HEADER}\n");
        let mut lines = 0;
        for (im, staged) in &self.by_im {
            for (text, before, after) in staged.sightings() {
                out.push_str(&line(im, &text, &before, &after));
                lines += 1;
            }
        }
        let written = replace_file(&**f, &*f.beside(".new"), |t| crate::platform::write(t, out.as_bytes()));
        // what did not go on disk is tried again at the next sighting
        self.lines = if written.is_ok() { lines } else { MOST_LINES };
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

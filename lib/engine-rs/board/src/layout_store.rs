// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's layouts as files, `layouts/<id>.xml` under a data directory, for the platforms whose bindings read them
//! here: HarmonyOS and iPhone. The files are from anyone.

use std::fs::{self, File, Metadata};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::{Mutex, PoisonError};
use std::time::UNIX_EPOCH;

use youmo_scene::layout::pack_layouts::MAX_BYTES;

use crate::custom_layouts::valid_id;
use crate::file_gestures;
use crate::layout_page::Entry;

pub struct LayoutStore {
    dir: PathBuf,
    app_version: &'static str,
}

/// A file as it is now: another after any write.
pub fn stamp(m: &Metadata) -> String {
    let at = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
    format!("{at}-{}", m.len())
}

impl LayoutStore {
    /// [home]: the data directory.
    pub fn new(home: &Path, app_version: &'static str) -> LayoutStore {
        LayoutStore { dir: home.join("layouts"), app_version }
    }

    pub fn file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.xml"))
    }

    pub fn ids(&self) -> io::Result<Vec<String>> {
        let files = match fs::read_dir(&self.dir) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            files => files?,
        };
        let mut out = Vec::new();
        for f in files {
            let name = f?.file_name().to_string_lossy().into_owned();
            out.extend(name.strip_suffix(".xml").filter(|id| valid_id(id)).map(String::from));
        }
        Ok(out)
    }

    /// None: not there. One too big or not text reads as a file with nothing in it.
    pub fn entry(&self, id: &str) -> Option<Entry> {
        let read = || -> io::Result<(String, String)> {
            let f = File::open(self.file(id))?;
            let stamp = stamp(&f.metadata()?);
            let mut bytes = Vec::new();
            f.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
            if bytes.len() > MAX_BYTES {
                bytes.clear();
            }
            Ok((String::from_utf8(bytes).unwrap_or_default(), stamp))
        };
        match read() {
            Ok((text, stamp)) => Some(Entry::of(id, Some(text), &stamp, self.app_version)),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(_) => Some(Entry::of(id, None, "", self.app_version)),
        }
    }

    /// Every one there. Fails where they cannot be listed: nothing is then to be changed.
    pub fn entries(&self) -> io::Result<Vec<Entry>> {
        Ok(self.ids()?.iter().filter_map(|id| self.entry(id)).collect())
    }

    /// Whole or not at all: the keyboard reads it.
    pub fn write(&self, id: &str, text: &str) -> io::Result<()> {
        if !valid_id(id) {
            return Err(ErrorKind::InvalidInput.into());
        }
        // one at a time: a save and a theme's import on two threads would share the file
        static SAVING: Mutex<()> = Mutex::new(());
        let _one = SAVING.lock().unwrap_or_else(PoisonError::into_inner);
        fs::create_dir_all(&self.dir)?;
        // the app and the keyboard may both save: each its own file, or one's text could be renamed under the other's
        // id; HarmonyOS's page sweeps `.xml.tmp` (sweepLayouts)
        let new = self.dir.join(format!(".saving-{}.xml.tmp", process::id()));
        let saved = File::create(&new)
            .and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_all()))
            .and_then(|()| fs::rename(&new, self.file(id)));
        if saved.is_err() {
            _ = fs::remove_file(&new);
        }
        saved
    }

    /// One not there is deleted.
    pub fn delete(&self, id: &str) -> io::Result<()> {
        match fs::remove_file(self.file(id)) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// `key_lists` and `key_swipes` with what 0.8.0 took from these layouts moved in, those of [used] first; None where
    /// there is nothing to do, or a file does not read for now.
    pub fn gestures(&self, used: &[String], lists: &str, swipes: &str) -> Option<(String, String)> {
        if file_gestures::done(lists, swipes) {
            return None;
        }
        let mut ids = self.ids().ok()?;
        ids.sort_by_key(|id| (!used.contains(id), id.clone()));
        let texts = ids
            .iter()
            .filter_map(|id| self.entry(id))
            .map(|e| (!e.waits).then_some(e.text))
            .collect::<Option<Vec<_>>>()?;
        file_gestures::moved(lists, swipes, &texts)
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What an older build's 清空学到的 takes out of the record, not knowing its rows, kept again beside it: the words the
//! user deleted and that the tables' firsts were moved.

use super::state::LearnState;
use crate::platform::LogFile;
use crate::store::replace_file;
use crate::text::{Text, u16s};
use std::collections::HashSet;
use std::sync::Arc;

/// Beside the record's file.
pub const SUFFIX: &str = ".kept";
const HEADER: &str = "youmo-kept 1";
const FIRSTS_MOVED: &str = "firsts_moved";
const BURIED: &str = "buried\t";

pub struct KeptStore {
    file: Option<Arc<dyn LogFile>>,
    // what the file holds, None where that is not known
    held: Option<(bool, HashSet<Text>)>,
}

impl KeptStore {
    pub fn new(file: Option<Arc<dyn LogFile>>) -> Self {
        KeptStore { file, held: None }
    }

    /// What [s], just read, has lost given back to it; a word the user's again is not.
    pub fn give_back(&mut self, s: &mut LearnState) {
        let Some(bytes) = self.file.as_ref().and_then(|f| f.read().ok()) else { return };
        let text = String::from_utf8_lossy(&bytes);
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return;
        }
        let (mut moved, mut buried) = (false, HashSet::new());
        for l in lines {
            moved |= l == FIRSTS_MOVED;
            buried.extend(l.strip_prefix(BURIED).map(u16s));
        }
        s.firsts_moved |= moved;
        s.buried.extend(buried.iter().filter(|t| !s.mine.contains_key(*t)).cloned());
        self.held = Some((moved, buried));
    }

    /// The file as [s] has it, none where [s] has nothing to keep. One not written is tried again the next time.
    pub fn keep(&mut self, s: &LearnState) {
        let Some(f) = &self.file else { return };
        if self.held.as_ref().is_some_and(|(moved, buried)| *moved == s.firsts_moved && *buried == s.buried) {
            return;
        }
        let nothing = !s.firsts_moved && s.buried.is_empty();
        if nothing {
            f.delete();
        } else {
            let mut out = format!("{HEADER}\n");
            if s.firsts_moved {
                out.push_str(&format!("{FIRSTS_MOVED}\n"));
            }
            for t in &s.buried {
                out.push_str(&format!("{BURIED}{}\n", String::from_utf16_lossy(t)));
            }
            if replace_file(&**f, &*f.beside(".new"), |t| crate::platform::write(t, out.as_bytes())).is_err() {
                self.held = None;
                return;
            }
        }
        self.held = Some((s.firsts_moved, s.buried.clone()));
    }
}

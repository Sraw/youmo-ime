//! 辅助码's imported table. It may be of megabytes, so it is read and counted off the engine's thread, which answers keys.

use super::{Answered, Done, Fail, Here, Manager, What, fail, open_file, text};
use crate::home::{place, seen, write_new};
use serde_json::{Value as Json, json};
use std::io::Read;
use std::path::PathBuf;
use std::sync::PoisonError;
use std::{fs, io};
use youmo_engine::stroke::aux_code::{self, IMPORTED, MOST_BYTES};

impl Manager {
    pub(super) fn aux(&self, at: &Here) -> Answered {
        let dir = at.home.learning();
        let now = seen(&dir.join(IMPORTED));
        let count = self.aux_count.clone();
        // the tables the text pack here has not
        let lacking = at.desk.as_ref().map(|d| d.typist().aux_codes_lacking()).unwrap_or_default();
        let (then, chars) = *count.lock().unwrap_or_else(PoisonError::into_inner);
        if now == then {
            return Answered::Now(json!({"chars": chars, "lacking": lacking}));
        }
        Answered::Later(Box::new(move || {
            let chars = aux_code::imported(&dir).0;
            *count.lock().unwrap_or_else(PoisonError::into_inner) = (now, chars);
            json!({"chars": chars, "lacking": lacking})
        }))
    }

    pub(super) fn aux_file(&mut self, at: &Here, ask: &Json) -> Answered {
        let (path, to) = match text(ask, "path").and_then(|p| Ok((PathBuf::from(p), self.passing(at, IMPORTED)?))) {
            Ok(both) => both,
            Err(f) => return Answered::Now(f.json()),
        };
        self.stage(move || {
            let mut bytes = Vec::new();
            open_file(&path)?.take(MOST_BYTES as u64 + 1).read_to_end(&mut bytes)?;
            if bytes.len() > MOST_BYTES {
                return Err(fail("too_large"));
            }
            let read = aux_code::import(&bytes, |table| write_new(&to, table))
                .map_err(|e| Fail::with("aux.refused", json!({"what": e.key()})))?;
            Ok((What::Codes(to, read), json!({})))
        })
    }

    /// The table read in the place of the last one, which stays where this one does not go well.
    pub(super) fn aux_import(&mut self, at: &Here, ask: &Json) -> Done {
        let (file, read) = match self.take(ask)? {
            What::Codes(file, read) => (file, read),
            other => {
                other.give_up();
                return Err(fail("gone"));
            }
        };
        let put = || {
            // the backups' and the learning's folder: another engine has it
            if !at.desk.as_ref().ok_or_else(|| fail("no_engine"))?.typist().keeps() {
                return Err(fail("words.elsewhere"));
            }
            let dir = at.home.learning();
            fs::create_dir_all(&dir).and_then(|()| place(&file, &dir.join(IMPORTED))).map_err(|e: io::Error| {
                Fail::with("aux.refused", json!({"what": aux_code::ImportError::Write(e.to_string()).key()}))
            })
        };
        put().inspect_err(|_| _ = fs::remove_file(&file))?;
        let count = (seen(&at.home.learning().join(IMPORTED)), read.chars);
        *self.aux_count.lock().unwrap_or_else(PoisonError::into_inner) = count;
        Ok(json!({"chars": read.chars, "codes": read.codes, "skipped": read.skipped}))
    }
}

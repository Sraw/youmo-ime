//! 辅助码's imported table.

use super::{Answered, Done, Fail, Here, Manager, Picked, fail};
use serde_json::{Value as Json, json};
use youmo_engine::stroke::aux_code::{self, MOST_BYTES};

impl Manager {
    pub(super) fn aux(&self, at: &Here) -> Done {
        Ok(json!({"chars": aux_code::imported(&at.home.learning()).0}))
    }

    pub(super) fn aux_file(&mut self, ask: &Json) -> Answered {
        self.picked(ask, Picked::Aux, MOST_BYTES)
    }

    /// The file read in the place of the last table, which stays where this one does not go well.
    pub(super) fn aux_import(&mut self, at: &Here, ask: &Json) -> Done {
        let bytes = self.take_picked(ask, Picked::Aux)?;
        // the backups' and the learning's folder: another engine has it
        if !at.desk.as_ref().ok_or_else(|| fail("no_engine"))?.typist().keeps() {
            return Err(fail("words.elsewhere"));
        }
        let done = aux_code::import_into(&at.home.learning(), &bytes)
            .map_err(|e| Fail::with("aux.refused", json!({"what": e.key()})))?;
        Ok(json!({"chars": done.chars, "codes": done.codes, "skipped": done.skipped}))
    }
}

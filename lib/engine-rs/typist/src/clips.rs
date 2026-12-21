//! What the clipboard's panel asks the engine: the readings its search matches by, the words its 切词 cuts at.

use crate::typist::{Typist, describe};
use std::collections::HashMap;
use std::sync::Arc;
use youmo_board::clipboard_search::ClipboardSearch;
use youmo_engine_ffi::Utf16;

impl Typist {
    /// What the clipboard is searched by. The readings are the data's and never change, so a search begun anew while
    /// the one before is open takes its matcher; none is held once no search is. Latin letters alone, if they do not read.
    pub fn clip_matcher(&self) -> Arc<ClipboardSearch> {
        let mut held = self.clip_matcher.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(matcher) = held.upgrade() {
            return matcher;
        }
        let Ok(all) = self.engine.char_syllables() else { return Arc::default() };
        let readings = all.into_iter().map(|c| (c.char, c.syllables)).collect();
        let matcher = Arc::new(ClipboardSearch::of(&readings));
        *held = Arc::downgrade(&matcher);
        matcher
    }

    /// Where the model ends each word of [runs], Han characters alone.
    pub fn word_boundaries(&self, runs: Vec<Vec<u16>>) -> Result<HashMap<Vec<u16>, Vec<usize>>, String> {
        let found = self.engine.word_boundaries(runs.into_iter().map(Utf16).collect()).map_err(|e| describe(&e))?;
        Ok(found.into_iter().map(|b| (b.text.0, b.ends.into_iter().map(|e| e as usize).collect())).collect())
    }
}

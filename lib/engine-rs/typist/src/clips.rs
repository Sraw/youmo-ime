//! What the clipboard's panel asks the engine: the readings its search matches by, the words its 切词 cuts at.

use crate::typist::{Typist, describe};
use std::collections::HashMap;
use youmo_engine_ffi::Utf16;

impl Typist {
    /// Each character's syllables, by their ids.
    pub fn char_syllables(&self) -> Result<HashMap<u32, Vec<i32>>, String> {
        let all = self.engine.char_syllables().map_err(|e| describe(&e))?;
        Ok(all.into_iter().map(|c| (c.char, c.syllables)).collect())
    }

    /// Where the model ends each word of [runs], Han characters alone.
    pub fn word_boundaries(&self, runs: Vec<Vec<u16>>) -> Result<HashMap<Vec<u16>, Vec<usize>>, String> {
        let found = self.engine.word_boundaries(runs.into_iter().map(Utf16).collect()).map_err(|e| describe(&e))?;
        Ok(found.into_iter().map(|b| (b.text.0, b.ends.into_iter().map(|e| e as usize).collect())).collect())
    }
}

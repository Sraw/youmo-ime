//! A held candidate's card as the engine has it, for the keyboards over this crate in Rust.

use crate::{EngineError, RustEngine, TextShown};
use std::sync::Arc;
use youmo_engine::reading::{CandidateCard, CardReading, CharCard};
use youmo_engine::runtime::Engines;

impl RustEngine {
    pub fn candidate_card(
        &self,
        im: &str,
        index: i32,
        text: &str,
        paged: bool,
        shown: Option<Arc<dyn TextShown>>,
    ) -> Result<Option<CandidateCard>, EngineError> {
        self.call(None, |e, door| {
            let shown = |engines: &mut Engines<'_>, t: &str| match &shown {
                Some(s) => door.lend(engines, || s.shown(t.into()).lossy()),
                None => t.to_string(),
            };
            e.card(im, index, text, paged, &shown)
        })
    }

    pub fn character_card(&self, char: &str, reading: Option<CardReading>) -> Result<Option<CharCard>, EngineError> {
        self.call(None, |e, _| e.char_card_of(char, reading))
    }
}

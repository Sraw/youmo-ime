//! What the process that listens asks of the engine: the user's words and what is likely said.

use serde_json::Value;
use youmo_desk_voice::ask::{Ask, of_words};
use youmo_engine::text::Text;
use youmo_typist::voice::{Language, Set};

fn text(t: &Text) -> Value {
    String::from_utf16_lossy(t).into()
}

/// Those of the talk's words that sound like others, for its picks.
#[derive(Default)]
pub(crate) struct Alike(Option<Set>);

impl Alike {
    /// On the engine's own thread: it answers no other.
    pub(crate) fn answer(&mut self, language: &Language, ask: &Ask) -> Value {
        match ask {
            Ask::Words { chars, habits } => {
                let words = language.words(chars, *habits);
                self.0 = language.set(&words.homophones);
                of_words(&words)
            }
            Ask::Boundaries(texts) => {
                let ends = language.boundaries(texts);
                texts.iter().map(|t| Value::from(ends.get(t).cloned())).collect()
            }
            Ask::LogProbs(texts) => language.log_probs(texts).into(),
            Ask::Pick { text: said, before, blocked } => {
                let set = self.0.clone();
                set.and_then(|set| language.pick(set, said, before, blocked)).as_ref().map(text).into()
            }
            Ask::Alike(said) => language.alike(said).iter().map(text).collect(),
        }
    }
}

//! What the process that listens asks of the engine: the user's words and what is likely said.

use serde_json::Value;
use std::sync::{Mutex, PoisonError};
use youmo_desk_voice::ask::{Ask, of_words};
use youmo_engine::text::Text;
use youmo_typist::voice::Language;

use super::Answers;

fn text(t: &Text) -> Value {
    String::from_utf16_lossy(t).into()
}

pub fn answers(language: Language) -> Box<Answers> {
    // those of the talk's words that sound like others, for its picks
    let set = Mutex::new(None);
    Box::new(move |ask| match ask {
        Ask::Words { chars, habits, readings } => {
            let words = language.words(chars, *habits);
            *set.lock().unwrap_or_else(PoisonError::into_inner) = language.set(&words.homophones);
            of_words(&words, *readings)
        }
        Ask::Boundaries(texts) => {
            let ends = language.boundaries(texts);
            texts.iter().map(|t| Value::from(ends.get(t).cloned())).collect()
        }
        Ask::LogProbs(texts) => language.log_probs(texts).into(),
        Ask::Pick { text: said, before, blocked } => {
            let set = set.lock().unwrap_or_else(PoisonError::into_inner).clone();
            set.and_then(|set| language.pick(set, said, before, blocked)).as_ref().map(text).into()
        }
        Ask::Alike(said) => language.alike(said).iter().map(text).collect(),
    })
}

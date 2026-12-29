//! The emoji and characters the device's fonts lack, which are then no candidates. Android's engine asks its font as it
//! lists them; here the platform tests them all at once, away from the keys, and keeps the answer.

use std::collections::{BTreeSet, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::sync::{Arc, PoisonError};

use youmo_engine::phrase::{Chaizi, EmojiData, Symbols};
use youmo_engine::runtime::assets::files::{CHAIZI_DATA, EMOJI_DATA};
use youmo_engine_ffi::RustEngine;

use crate::typist::{PackListener, Typist, describe};

/// What candidates may hold besides plain text: whole [emoji](Self::emoji), and characters one at a time (符号候选's and
/// 拆字's).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontTexts {
    pub emoji: Vec<String>,
    pub text: Vec<String>,
}

#[derive(Default)]
pub(crate) struct Lacking {
    emoji: HashSet<String>,
    text: HashSet<String>,
}

impl Lacking {
    pub(crate) fn draws(&self, text: &str, emoji: bool) -> bool {
        !(if emoji { &self.emoji } else { &self.text }).contains(text)
    }
}

/// Apart from the [Typist], so that a list is read on another thread while keys are typed.
#[derive(Clone)]
pub struct Fonts {
    listener: Arc<PackListener>,
    engine: Arc<RustEngine>,
}

impl Typist {
    pub fn fonts(&self) -> Fonts {
        Fonts { listener: self.listener.clone(), engine: self.engine.clone() }
    }
}

impl Fonts {
    /// All there is to test; a data file that does not read has none.
    pub fn asks(&self) -> FontTexts {
        let mut text: BTreeSet<String> = Symbols::every_char().map(String::from).collect();
        text.extend(self.read(CHAIZI_DATA).map(|t| Chaizi::read(&t).every()).unwrap_or_default());
        let emoji = self.read(EMOJI_DATA).map(|t| EmojiData::read(&t).every()).unwrap_or_default();
        FontTexts { emoji: emoji.into_iter().collect(), text: text.into_iter().collect() }
    }

    fn read(&self, name: &str) -> Option<String> {
        let (mut file, at) = self.listener.source.open_region(name).ok()?;
        file.seek(SeekFrom::Start(at.offset)).ok()?;
        let mut text = String::new();
        file.take(at.length).read_to_string(&mut text).ok()?;
        Some(text)
    }

    /// [lacking]: those of [asks](Self::asks) no font draws; each list asked for from now on leaves them out.
    pub fn lack(&self, lacking: FontTexts) -> Result<(), String> {
        let now = Lacking { emoji: lacking.emoji.into_iter().collect(), text: lacking.text.into_iter().collect() };
        *self.listener.lacking.write().unwrap_or_else(PoisonError::into_inner) = now;
        self.engine.fonts_told().map_err(|e| describe(&e))
    }
}

#[cfg(test)]
mod tests;

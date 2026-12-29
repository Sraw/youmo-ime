//! The bar's engine toggles for Swift (简繁, 全角, 中英文标点): the typist's `bar_toggles`, with the settings files a flip
//! changes kept where Android keeps them, `conf/<name>.conf` under the host's config directory, which a backup takes and
//! puts back.

use crate::panics::calm;
use crate::{KeyReply, Keyboard, TypingError, failed};
use std::collections::HashMap;
use youmo_board::bar_icons;
use youmo_board::toolbar::Button;
use youmo_kept::confs;
use youmo_kept::panel::GivenPhrases;
use youmo_typist::{bar_toggles, host};

/// A toggle the input method offers now: its bar key (`trad_simp`, `full_width`, `punctuation`), whether it is on, and
/// its icon drawn so.
#[derive(uniffi::Record, Debug, PartialEq, Eq)]
pub struct BarToggle {
    pub key: String,
    pub on: bool,
    pub icon: String,
}

/// What each punctuation key types under a Chinese input method: as the keyboard's 中英文标点 was left under [config], as
/// built in where none.
#[uniffi::export]
pub fn punctuation_marks(config: Option<String>) -> HashMap<String, String> {
    calm(HashMap::new, || {
        let marks = config.map_or_else(|| host::punctuation_marks(None), |c| confs::marks_in(&c));
        marks.into_iter().collect()
    })
}

#[uniffi::export]
impl Keyboard {
    /// As the engine opens: the settings files under [config], given with 快速输入's under [host] each time, the host
    /// taking what it is not given for its defaults.
    pub fn give_confs(&self, host: String, config: String) -> Result<(), TypingError> {
        let mut phrases = self.phrases();
        let given = phrases.insert(GivenPhrases::new(&host).with_confs(&config));
        given.start(&self.typist()).map_err(failed)
    }

    /// Those the input method offers now; none for English. An error where the engine did not answer: the bar keeps
    /// the last ones rather than dropping them.
    pub fn bar_toggles(&self) -> Result<Vec<BarToggle>, TypingError> {
        let toggles = self.typist().bar_toggles().map_err(failed)?;
        Ok(toggles
            .into_iter()
            .map(|(b, on)| BarToggle { key: b.key().into(), on, icon: bar_icons::toggled(b, on).name.into() })
            .collect())
    }

    /// The toggle of bar key [key] turned over, what it changed of the files written; nil where it is not offered.
    pub fn flip(&self, key: String) -> Result<Option<KeyReply>, TypingError> {
        let Some(button) = bar_toggles::button(&key) else { return Ok(None) };
        let Some(reply) = self.typist().flip(button).map_err(failed)? else { return Ok(None) };
        if let Some(given) = self.phrases().as_ref() {
            let typist = self.typist();
            // the engine has turned it over: the reply still goes to the bar, the next opening reads the old file
            if let Err(e) = given.keep(&typist) {
                typist.log(youmo_typist::typist::Level::Error, "a toggle's conf", &e.to_string());
            }
        }
        Ok(Some(reply.into()))
    }
}

/// The bar button [key]'s icon drawn [on] (`bar_icons::toggled`); the others as they are.
#[uniffi::export]
pub fn bar_icon(key: String, on: bool) -> String {
    calm(String::new, || {
        let button = Button::ALL.into_iter().find(|b| b.key() == key);
        button.map_or(String::new(), |b| bar_icons::toggled(b, on).name.into())
    })
}

/// 按键音's or 振动's stored mode a bar tap sets (`toolbar::feedback_flipped`); [system] the system's switch, none where
/// it cannot be read.
#[uniffi::export]
pub fn feedback_flipped(mode: String, system: Option<bool>) -> String {
    calm(|| mode.clone(), || youmo_board::toolbar::feedback_flipped(&mode, system).into())
}

/// 按键音 or 振动 as the keys have it now, lit on the bar (`toolbar::feedback_on`).
#[uniffi::export]
pub fn feedback_on(mode: String, system: Option<bool>) -> bool {
    calm(|| false, || youmo_board::toolbar::feedback_on(&mode, system))
}

/// The 候选词注音 command's `CandidateReading` (`toolbar::reading_flipped`).
#[uniffi::export]
pub fn reading_flipped(now: String, last: String) -> String {
    calm(|| now.clone(), || youmo_board::toolbar::reading_flipped(&now, &last).into())
}

/// The letter the 拆字 command picks on the keyboard `kind` (`letter_board::chaizi_pick`); none where nothing opens it.
#[uniffi::export]
pub fn chaizi_pick(im: String, kind: String, on: bool) -> Option<String> {
    calm(|| None, || youmo_board::letter_board::chaizi_pick(&im, &kind, on).map(Into::into))
}

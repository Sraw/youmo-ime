//! The bar's engine toggles for Swift (简繁, 全角, 中英文标点): the typist's `bar_toggles`, with the settings files a flip
//! changes kept where Android keeps them, `conf/<name>.conf` under the host's config directory, which a backup takes and
//! puts back.

use crate::{KeyReply, Keyboard, TypingError, failed};
use youmo_board::bar_icons;
use youmo_board::toolbar::Button;
use youmo_kept::panel::GivenPhrases;
use youmo_typist::bar_toggles;

/// A toggle the input method offers now: its bar key (`trad_simp`, `full_width`, `punctuation`), whether it is on, and
/// its icon drawn so.
#[derive(uniffi::Record, Debug, PartialEq, Eq)]
pub struct BarToggle {
    pub key: String,
    pub on: bool,
    pub icon: String,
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

    /// Those the input method offers now; none for English.
    pub fn bar_toggles(&self) -> Vec<BarToggle> {
        let toggles = self.typist().bar_toggles().unwrap_or_default();
        toggles
            .into_iter()
            .map(|(b, on)| BarToggle { key: b.key().into(), on, icon: bar_icons::toggled(b, on).name.into() })
            .collect()
    }

    /// The toggle of bar key [key] turned over, what it changed of the files written; nil where it is not offered.
    pub fn flip(&self, key: String) -> Result<Option<KeyReply>, TypingError> {
        let Some(button) = bar_toggles::button(&key) else { return Ok(None) };
        let Some(reply) = self.typist().flip(button).map_err(failed)? else { return Ok(None) };
        if let Some(given) = self.phrases().as_ref() {
            given.keep(&self.typist()).map_err(|e| failed(e.to_string()))?;
        }
        Ok(Some(reply.into()))
    }
}

/// The bar button [key]'s icon drawn [on] (`bar_icons::toggled`); the others as they are.
#[uniffi::export]
pub fn bar_icon(key: String, on: bool) -> String {
    let button = Button::ALL.into_iter().find(|b| b.key() == key);
    button.map_or(String::new(), |b| bar_icons::toggled(b, on).name.into())
}

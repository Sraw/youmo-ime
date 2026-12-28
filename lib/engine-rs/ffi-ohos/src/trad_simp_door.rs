//! 简繁, 全角 and 中英文标点 for ArkTS: the engine's toggles (Android's status area's), kept where Android keeps them,
//! `conf/chttrans.conf` and `conf/punctuation.conf` under the data group's config directory, which a backup takes and
//! puts back (全角 is not kept, as on Android).
use crate::kept_door::QuickPhrases;
use crate::ohos::{Engine, KeyReply, failed};
use napi_derive_ohos::napi;
use napi_ohos::Result;
use std::collections::HashMap;
use youmo_board::bar_icons;
use youmo_board::toolbar::Button;
use youmo_kept::panel::GivenPhrases;
use youmo_typist::bar_toggles;

/// A toggle the input method offers now, by its bar key (`trad_simp`, `full_width`, `punctuation`).
#[napi(object)]
pub struct BarToggle {
    pub key: String,
    pub on: bool,
}

#[napi]
impl QuickPhrases {
    /// The keyboard's: with the host's settings files under [config].
    #[napi(factory, catch_unwind)]
    pub fn with_confs(host: String, config: String) -> Self {
        Self(GivenPhrases::new(&host).with_confs(&config))
    }
}

#[napi]
impl Engine {
    /// As it opens: the settings files [phrases] has given to its host.
    #[napi(catch_unwind)]
    pub fn give_confs(&mut self, phrases: &mut QuickPhrases) -> Result<()> {
        phrases.0.start(&self.typist).map_err(failed)
    }

    /// The toggles the input method offers now, in the bar's order; none in English.
    #[napi(catch_unwind)]
    pub fn bar_toggles(&self) -> Vec<BarToggle> {
        let toggles = self.typist.bar_toggles().unwrap_or_default();
        toggles.into_iter().map(|(b, on)| BarToggle { key: b.key().into(), on }).collect()
    }

    /// The toggle of bar key [key] turned over, none where it is not offered; `keepPhrases` writes what it keeps.
    #[napi(catch_unwind)]
    pub fn flip_toggle(&mut self, key: String) -> Result<Option<KeyReply>> {
        let Some(button) = bar_toggles::button(&key) else { return Ok(None) };
        self.typist.flip(button).map(|r| r.map(Into::into)).map_err(failed)
    }
}

/// What each punctuation key types under a Chinese input method as the keyboard's 中英文标点 was left under [config],
/// as built in where none.
#[napi(catch_unwind)]
pub fn punctuation_marks(config: Option<String>) -> HashMap<String, String> {
    let marks = config.map_or_else(|| youmo_typist::host::punctuation_marks(None), |c| youmo_kept::confs::marks_in(&c));
    marks.into_iter().collect()
}

/// The bar's button of [key] drawn [on] (`bar_icons::toggled`); the others as they are.
#[napi(catch_unwind)]
pub fn bar_icon(key: String, on: bool) -> String {
    let button = Button::ALL.into_iter().find(|b| b.key() == key);
    button.map_or(String::new(), |b| bar_icons::toggled(b, on).name.into())
}

/// 按键音's or 振动's stored mode a bar tap sets (`toolbar::feedback_flipped`); [system_on] the system's switch.
#[napi(catch_unwind)]
pub fn feedback_flipped(mode: String, system_on: bool) -> String {
    youmo_board::toolbar::feedback_flipped(&mode, Some(system_on)).into()
}

/// The 候选词注音 command's `CandidateReading` (`toolbar::reading_flipped`).
#[napi(catch_unwind)]
pub fn reading_flipped(now: String, last: String) -> String {
    youmo_board::toolbar::reading_flipped(&now, &last).into()
}

/// The letter the 拆字 command picks on the keyboard `kind` (`letter_board::chaizi_pick`); null where nothing opens it.
#[napi(catch_unwind)]
pub fn chaizi_pick(im: String, kind: String, on: bool) -> Option<String> {
    youmo_board::letter_board::chaizi_pick(&im, &kind, on).map(Into::into)
}

/// 按键音 or 振动 as the keys have it now, lit on the bar (`toolbar::feedback_on`).
#[napi(catch_unwind)]
pub fn feedback_on(mode: String, system_on: bool) -> bool {
    youmo_board::toolbar::feedback_on(&mode, Some(system_on))
}

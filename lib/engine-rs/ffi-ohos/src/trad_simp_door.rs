//! 简繁 for ArkTS: the engine's toggle (Android's status area's `chttrans`), kept where Android keeps it,
//! `conf/chttrans.conf` under the data group's config directory, which a backup takes and puts back.
use crate::kept_door::QuickPhrases;
use crate::ohos::{Engine, KeyReply, failed};
use napi_derive_ohos::napi;
use napi_ohos::Result;
use youmo_board::bar_icons;
use youmo_board::toolbar::Button;
use youmo_kept::panel::GivenPhrases;

// fcitx's name of it (PanelActions.TRAD_SIMP)
const CHTTRANS: &str = "chttrans";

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

    /// Whether the input method converts to 繁體 now; none where it has no 简繁 (English).
    #[napi(catch_unwind)]
    pub fn trad_simp(&self) -> Option<bool> {
        self.typist.toggles().ok()?.into_iter().find(|t| t.name == CHTTRANS).map(|t| t.on)
    }

    /// 简繁 turned over, none where there is none; `keepPhrases` writes it.
    #[napi(catch_unwind)]
    pub fn flip_trad_simp(&mut self) -> Result<Option<KeyReply>> {
        let toggles = self.typist.toggles().map_err(failed)?;
        let Some(t) = toggles.into_iter().find(|t| t.name == CHTTRANS) else { return Ok(None) };
        self.typist.toggle(t.id).map(|r| Some(r.into())).map_err(failed)
    }
}

/// The bar's button of [key] drawn [on] (`bar_icons::toggled`); the others as they are.
#[napi(catch_unwind)]
pub fn bar_icon(key: String, on: bool) -> String {
    let button = Button::ALL.into_iter().find(|b| b.key() == key);
    button.map_or(String::new(), |b| bar_icons::toggled(b, on).name.into())
}

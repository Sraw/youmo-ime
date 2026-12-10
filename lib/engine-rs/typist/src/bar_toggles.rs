//! The bar's engine toggles for every binding: 简繁, 全角 and 中英文标点, each the engine's status action Android's
//! `PanelActions.action` names. A button is on offer where the input method has its action (`KawaiiBarComponent`'s
//! `statusEntry(..) != null`), so English offers none. What a flip keeps (`conf/chttrans.conf`,
//! `conf/punctuation.conf`; 全角 is not kept, as on Android) comes out of [Typist::take_files].

use crate::typist::{Reply, Typist};
use youmo_board::toolbar::{Button, Situation};

/// The bar's buttons that are engine toggles.
pub const BUTTONS: [Button; 3] = [Button::TradSimp, Button::FullWidth, Button::Punctuation];

/// fcitx's name of the status action [button] flips; none for a button that is not an engine toggle.
pub fn action(button: Button) -> Option<&'static str> {
    match button {
        Button::TradSimp => Some("chttrans"),
        Button::FullWidth => Some("fullwidth"),
        Button::Punctuation => Some("punctuation"),
        _ => None,
    }
}

/// The toggle button of a bar key (`Button::key`, as the settings and the bindings spell it).
pub fn button(key: &str) -> Option<Button> {
    BUTTONS.into_iter().find(|b| b.key() == key)
}

/// [situation]'s `trad_simp`, `full_width` and `punctuation` as [toggles] (from [Typist::bar_toggles]) offer them.
pub fn offer(situation: &mut Situation, toggles: &[(Button, bool)]) {
    let has = |b: Button| toggles.iter().any(|(t, _)| *t == b);
    situation.trad_simp = has(Button::TradSimp);
    situation.full_width = has(Button::FullWidth);
    situation.punctuation = has(Button::Punctuation);
}

impl Typist {
    /// The toggle buttons the input method offers now, in [BUTTONS]' order, each with whether it is on.
    pub fn bar_toggles(&self) -> Result<Vec<(Button, bool)>, String> {
        let toggles = self.toggles()?;
        let on = |b: Button| toggles.iter().find(|t| Some(t.name.as_str()) == action(b)).map(|t| (b, t.on));
        Ok(BUTTONS.into_iter().filter_map(on).collect())
    }

    /// [button] turned over; none where the input method does not offer it (or it is no engine toggle).
    pub fn flip(&mut self, button: Button) -> Result<Option<Reply>, String> {
        let Some(name) = action(button) else { return Ok(None) };
        let Some(t) = self.toggles()?.into_iter().find(|t| t.name == name) else { return Ok(None) };
        self.toggle(t.id).map(Some)
    }
}

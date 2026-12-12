//! A hardware keyboard for ArkTS (Android's `HardwareKeyboard` and `forwardKeyEvent`): the shortcuts, the keys held
//! and taken ([crate::hard_keys]), and each key through the engine as itself.

use crate::hard_keys::{self, Keyboard};
use crate::ohos::{Engine, KeyReply, MenuDone, failed};
use napi_derive_ohos::napi;
use napi_ohos::Result;
use youmo_board::hardware_keys::Switching;
use youmo_board::hardware_shortcuts::Action;

#[napi]
pub struct HardwareKeys {
    keys: Keyboard,
    switching: Switching,
}

/// What a key decided: [action] 0 none, 1 中/英, 2 the next input method, done after the key.
#[napi(object)]
pub struct HardwarePress {
    pub action: i32,
    /// It goes neither to the engine nor to the app.
    pub consumed: bool,
}

#[napi(object)]
pub struct HardwareReply {
    pub reply: KeyReply,
    /// The engine took it; else the app has it.
    pub taken: bool,
}

#[napi]
impl HardwareKeys {
    #[napi(constructor, catch_unwind)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let keys = Keyboard::default();
        let switching = keys.shortcuts.switching();
        Self { keys, switching }
    }

    /// [code] the system's key code, [mods] `hard_keys`' bits; [applies]: the shortcuts are on.
    #[napi(catch_unwind)]
    pub fn press(&mut self, code: i32, mods: u32, time: i64, applies: bool) -> HardwarePress {
        let p = self.keys.press(code, mods, time, applies);
        let action = match p.action {
            None => 0,
            Some(Action::Toggle) => 1,
            Some(Action::Next) => 2,
        };
        HardwarePress { action, consumed: p.consumed }
    }

    /// The engine's answer for the key ([Keyboard::engine_took]): whether the app does not get it.
    #[napi(catch_unwind)]
    pub fn engine_took(&mut self, code: i32, up: bool, took: bool) -> bool {
        self.keys.engine_took(code, up, took)
    }

    #[napi(catch_unwind)]
    pub fn forget(&mut self) {
        self.keys.forget();
    }

    /// The input method switched to [im] (by anything), as [current] of [enabled].
    #[napi(catch_unwind)]
    pub fn changed(&mut self, im: String, current: String, enabled: Vec<String>) {
        self.switching.input_method_changed(&im, &current, &enabled);
    }

    /// Where [action] (press's: 1 toggle, 2 next) goes from [current] of [enabled]; null for nowhere, and for 0.
    #[napi(catch_unwind)]
    pub fn switch_to(&mut self, action: i32, current: String, enabled: Vec<String>) -> Option<String> {
        let action = match action {
            1 => Action::Toggle,
            2 => Action::Next,
            _ => return None,
        };
        self.switching.switch(action, &current, &enabled).map(str::to_owned)
    }
}

#[napi]
impl Engine {
    /// A hardware key ([code], [mods] as [HardwareKeys::press]); null for one fcitx has no sym for, the app's.
    #[napi(catch_unwind)]
    pub fn hardware_key(&mut self, code: i32, mods: u32, learning: bool) -> Result<Option<HardwareReply>> {
        let Some(sym) = hard_keys::sym(code, mods) else { return Ok(None) };
        let up = mods & hard_keys::UP != 0;
        let (reply, taken) =
            self.typist.hardware_key(sym, hard_keys::states(code, mods), up, learning).map_err(failed)?;
        Ok(Some(HardwareReply { reply: reply.into(), taken }))
    }

    /// Candidates a page at a time while a hardware keyboard types, else the whole list.
    #[napi(catch_unwind)]
    pub fn hardware_paging(&mut self, paged: bool) -> Result<KeyReply> {
        self.typist.hardware_paging(paged).map(Into::into).map_err(failed)
    }

    /// Shift+Delete: the highlighted candidate deleted or what it learned forgotten; null where it has none.
    #[napi(catch_unwind)]
    pub fn forget_highlighted(&mut self, learning: bool) -> Result<Option<MenuDone>> {
        self.typist.forget_highlighted(learning).map(|d| d.map(Into::into)).map_err(failed)
    }
}

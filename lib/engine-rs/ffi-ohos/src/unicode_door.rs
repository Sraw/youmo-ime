//! Unicode input for ArkTS, and what a function key's long press runs (123's opens Unicode input, 符's 快速输入), as
//! every keyboard's on Android (`KeyDefaults.FUNCTION_ACTIONS`): the layouts do not write them.
#[cfg(target_env = "ohos")]
use crate::ohos::{Engine, KeyReply, failed};
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
#[cfg(target_env = "ohos")]
use napi_ohos::Result;
use youmo_scene::keys::KeyId;
#[cfg(target_env = "ohos")]
use youmo_scene::keys::key_defaults;
use youmo_scene::keys::key_defaults::FUNCTION_ACTIONS;

#[cfg(target_env = "ohos")]
#[napi]
impl Engine {
    /// Unicode input opened: characters by code or name.
    #[napi(catch_unwind)]
    pub fn unicode(&mut self, learning: bool) -> Result<KeyReply> {
        self.typist.unicode(learning).map(Into::into).map_err(failed)
    }
}

/// The action a function key's long press runs (`unicode`, `quickphrase`, `ime-picker`…); empty for a key of none.
#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn function_long_press(id: String) -> String {
    function_action(&id).unwrap_or_default().to_string()
}

/// What a tap of [action] runs of a layout's words this keyboard has no key of its own for; null for another.
#[cfg(target_env = "ohos")]
#[napi(object)]
pub struct LayoutTap {
    /// By KeyboardActs.command's names; empty for a character.
    pub command: String,
    /// To the engine, whatever Shift is.
    pub key: String,
    /// What goes in where no engine takes the key.
    pub plain: String,
}

#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn layout_tap(action: String) -> Option<LayoutTap> {
    use youmo_board::layout_tap::LayoutTap as Tap;
    Some(match youmo_board::layout_tap::of(&action)? {
        Tap::Command(name) => LayoutTap { command: name.into(), key: String::new(), plain: String::new() },
        Tap::Code { key, plain } => LayoutTap { command: String::new(), key: key.into(), plain },
    })
}

/// A key's `<menu>` as its popup lists it.
#[cfg(target_env = "ohos")]
#[napi(object)]
pub struct KeyMenu {
    pub items: Vec<String>,
    pub commits: Vec<String>,
}

#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn key_menu(actions: Vec<String>) -> KeyMenu {
    let menu = youmo_board::layout_tap::menu(&actions);
    let (items, commits) = menu.into_iter().map(|(i, c)| (i.to_string(), c.to_string())).unzip();
    KeyMenu { items, commits }
}

/// Whether a key shows a bubble; [preview]: its layout's word on it.
#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn key_bubbles(role: Option<String>, kind: String, label: Option<String>, preview: Option<String>) -> bool {
    key_defaults::typing(role.as_deref(), Some(&kind), label.as_deref(), preview.as_deref())
}

fn function_action(id: &str) -> Option<&'static str> {
    let id = KeyId::of(id);
    id.is_function().then(|| FUNCTION_ACTIONS.iter().find(|a| a.0 == id.key()).map(|a| a.1)).flatten()
}

#[cfg(test)]
mod tests {
    use super::function_action;

    #[test]
    fn long_presses_are_androids_function_keys() {
        assert_eq!(function_action("fn/numbers"), Some("unicode"));
        assert_eq!(function_action("symbols"), Some("quickphrase"));
        assert_eq!(function_action("full/q"), None);
        assert_eq!(function_action("fn/comma"), None);
    }
}

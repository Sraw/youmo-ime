//! Unicode input for ArkTS, and what a function key's long press runs (123's opens Unicode input, 符's 快速输入), as
//! every keyboard's on Android (`KeyDefaults.FUNCTION_ACTIONS`): the layouts do not write them.
#[cfg(target_env = "ohos")]
use crate::ohos::{Engine, KeyReply, failed};
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
#[cfg(target_env = "ohos")]
use napi_ohos::Result;
use youmo_scene::keys::KeyId;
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

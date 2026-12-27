//! Unicode input for Swift, and what a function key's long press runs (123's opens Unicode input, 符's 快速输入), as
//! every keyboard's on Android (`KeyDefaults.FUNCTION_ACTIONS`): the layouts do not write them.

use crate::panics::calm;
use crate::{KeyReply, Keyboard, TypingError, failed};
use youmo_scene::keys::KeyId;
use youmo_scene::keys::key_defaults::{self, FUNCTION_ACTIONS};

#[uniffi::export]
impl Keyboard {
    /// Unicode input opened: characters by code or name; nothing happens without its data (`unicode/charselectdata`).
    pub fn unicode(&self, learning: bool) -> Result<KeyReply, TypingError> {
        self.typist().unicode(learning).map(Into::into).map_err(failed)
    }
}

/// The action the long press of the key [id] runs (`unicode`, `quickphrase`, `ime-picker`…); empty for a key of none.
#[uniffi::export]
pub fn function_long_press(id: String) -> String {
    calm(String::new, || function_action(&id).unwrap_or_default().to_string())
}

/// What a tap runs of a layout's words this keyboard has no key of its own for.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum LayoutTap {
    /// By `KeyGesture.command`'s names.
    Command { name: String },
    /// To the engine, whatever Shift is; `plain`: what goes in where no engine takes it.
    Code { key: String, plain: String },
}

/// What a tap of [action] runs; nil for an action of the keyboard's own.
#[uniffi::export]
pub fn layout_tap(action: String) -> Option<LayoutTap> {
    use youmo_board::layout_tap::LayoutTap as Tap;
    calm(
        || None,
        || {
            Some(match youmo_board::layout_tap::of(&action)? {
                Tap::Command(name) => LayoutTap::Command { name: name.into() },
                Tap::Code { key, plain } => LayoutTap::Code { key: key.into(), plain },
            })
        },
    )
}

/// A key's `<menu>` as its popup lists it.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct KeyMenu {
    pub items: Vec<String>,
    pub commits: Vec<String>,
}

#[uniffi::export]
pub fn key_menu(actions: Vec<String>) -> KeyMenu {
    let menu = calm(Vec::new, || youmo_board::layout_tap::menu(&actions));
    let (items, commits) = menu.into_iter().map(|(i, c)| (i.to_string(), c.to_string())).unzip();
    KeyMenu { items, commits }
}

/// Whether a key shows a bubble; [preview]: its layout's word on it.
#[uniffi::export]
pub fn key_bubbles(role: Option<String>, kind: String, label: Option<String>, preview: Option<String>) -> bool {
    calm(|| false, || key_defaults::typing(role.as_deref(), Some(&kind), label.as_deref(), preview.as_deref()))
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

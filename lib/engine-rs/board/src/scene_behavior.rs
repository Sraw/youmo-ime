// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! All a drawn key does, from its layout node (ime-core's `SceneBehavior`).

use youmo_scene::keys::{KeyId, key_defaults};
use youmo_scene::kt::oget;
use youmo_scene::scene::KeyNode;
use youmo_scene::theme::sound_key::SoundKey;

use crate::key_output::SceneAction;

/// Equal for nodes that do the same, so a remade scene keeps its keys. A typing key shows a bubble, a function key none,
/// unless its `preview=` says otherwise; a board's `preview="off"` wins over its keys. A one-character key with no long
/// press offers its character's preset.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneBehavior {
    pub id: String,
    pub role: Option<String>,
    pub press: Option<SceneAction>,
    pub long_press: Option<SceneAction>,
    pub repeat: bool,
    pub swipe: Option<SceneAction>,
    pub double_tap: Option<SceneAction>,
    pub bubble: Option<Bubble>,
    pub popup: Option<LongPopup>,
    pub menu: Vec<MenuChoice>,
    /// Its `sound=` and, where that is `standard`, its kind.
    pub sound: SoundKey,
    /// Its `sound=` alone, so a key of no theme sound clicks as it always has.
    pub system_sound: SoundKey,
    /// Each swipe locked to its axis (the space's cursor, backspace's selection).
    pub both_ways: bool,
    pub shortcut: Option<String>,
}

/// `corner`: what a swipe types; a named key's is empty (its resolver's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bubble {
    pub content: String,
    pub corner: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LongPopup {
    /// The user's 按键字符 for `label`, mapped as punctuation where `transform_punctuation`.
    Preset {
        label: String,
        transform_punctuation: bool,
    },
    Listed {
        items: Vec<String>,
        as_is: bool,
    },
    /// Made as it opens: `letters=` with no popup written, or `from="group"`.
    Letters(String),
    Composed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuChoice {
    pub label: String,
    pub icon: Option<String>,
    pub action: Option<SceneAction>,
}

impl SceneBehavior {
    pub fn of(node: &KeyNode) -> Self {
        let written = |name: &str| oget(&node.actions, name).map(String::as_str);
        let act = |name: &str| written(name).and_then(SceneAction::of);
        // a send= written is the tap, letters or not: one that reads as nothing is nothing, not the group's code
        let press = match written("send") {
            Some(send) => SceneAction::of(send),
            None => node.letters.as_ref().map(|l| SceneAction::Group(l.group())),
        };
        // a function key acts by its name alone on every keyboard: a layout's long-press= or swipe-up= is ignored
        let function = node.shortcut.as_deref().map(KeyId::of).filter(KeyId::is_function);
        let swipe = if function.is_some() { None } else { act("swipe-up") };
        let long_press = match &function {
            Some(id) => {
                let set = key_defaults::FUNCTION_ACTIONS.iter().find(|a| a.0 == id.key());
                set.and_then(|a| SceneAction::of(a.1))
            }
            None => act("long-press"),
        };
        let (role, label) = (node.role.as_deref(), node.label.as_deref());
        let typing = key_defaults::typing(role, Some(&node.kind), label, written("preview"));
        let menu = node.menu.iter().map(|m| MenuChoice {
            label: m.label.clone(),
            icon: m.icon.clone(),
            action: SceneAction::of(&m.action),
        });
        Self {
            id: node.id.clone(),
            role: node.role.clone(),
            long_press,
            repeat: written("repeat") == Some("true"),
            double_tap: act("double-tap"),
            bubble: typing
                .then(|| Bubble { content: content(node, press.as_ref()), corner: corner(node, swipe.as_ref()) }),
            popup: popup(node, press.as_ref(), typing),
            menu: menu.collect(),
            sound: SoundKey::of_key(&node.sound, &node.kind),
            system_sound: SoundKey::of_key(&node.sound, "letter"),
            both_ways: written("swipe-axis") == Some("both"),
            shortcut: node.shortcut.clone(),
            press,
            swipe,
        }
    }

    pub fn types(&self) -> bool {
        self.bubble.is_some()
    }
}

/// None for an action that types nothing of its own.
pub fn typed(action: &SceneAction) -> Option<String> {
    match action {
        SceneAction::Key(text) | SceneAction::Commit(text) => Some(text.clone()),
        SceneAction::Keypad(digit) => Some(digit.to_string()),
        SceneAction::Code(code) => char::from_u32(*code).map(String::from),
        _ => None,
    }
}

// a named key's corner is empty whatever its swipe-up= says (its resolver's); an unnamed key's, what swipe-up= types
fn corner(node: &KeyNode, swipe: Option<&SceneAction>) -> Option<String> {
    if node.shortcut.is_some() { Some(String::new()) } else { swipe.and_then(typed) }
}

// the comma's face is as punctuation maps it: the app maps the bubble's as it shows it
fn content(node: &KeyNode, press: Option<&SceneAction>) -> String {
    let press = if node.kind == "letter" { None } else { press.and_then(typed) };
    press.or_else(|| node.label.clone()).unwrap_or_default()
}

fn popup(node: &KeyNode, press: Option<&SceneAction>, typing: bool) -> Option<LongPopup> {
    let p = node.popup.as_ref();
    if let Some(letters) = node.letters.as_ref().filter(|_| p.is_none_or(|p| p.from == "group")) {
        return Some(LongPopup::Letters(letters.group()));
    }
    let key = match press {
        Some(SceneAction::Key(text)) => Some(text.clone()),
        _ => None,
    };
    let Some(p) = p else {
        return key.filter(|_| typing).map(|label| LongPopup::Preset { label, transform_punctuation: true });
    };
    let option = |name: &str| oget(&p.options, name).map(String::as_str);
    match p.from.as_str() {
        "none" => None,
        "list" => {
            let items = p.items.iter().map(|i| i.0.clone()).collect();
            Some(LongPopup::Listed { items, as_is: option("as-is") == Some("true") })
        }
        "preset" => p.preset.clone().or(key).map(|label| LongPopup::Preset {
            label,
            transform_punctuation: option("transform-punctuation") != Some("false"),
        }),
        from => Some(LongPopup::Composed(from.into())),
    }
}

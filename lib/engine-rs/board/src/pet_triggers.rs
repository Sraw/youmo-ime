// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Which of the pet's states a key plays (the app's `PetTriggers`): a letter, ⌫, ⏎ or space; never voice, switching,
//! selecting or the cursor moved.

use youmo_scene::pet::Trigger;

use crate::key_output::SceneAction;

/// fcitx keysyms (`fcitx-utils/keysymgen.h`).
pub mod sym {
    pub const SPACE: i32 = 0x0020;
    pub const BACKSPACE: i32 = 0xff08;
    pub const RETURN: i32 = 0xff0d;
    pub const HOME: i32 = 0xff50;
    pub const LEFT: i32 = 0xff51;
    pub const UP: i32 = 0xff52;
    pub const RIGHT: i32 = 0xff53;
    pub const DOWN: i32 = 0xff54;
    pub const PAGE_UP: i32 = 0xff55;
    pub const PAGE_DOWN: i32 = 0xff56;
    pub const END: i32 = 0xff57;
    pub const KP_ENTER: i32 = 0xff8d;
}

/// A key's action as the app's `KeyAction` kinds the pet tells apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PetKey {
    /// A key typed through the input method (`HostKeyAction`): a letter, a digit, a stroke.
    Host,
    /// A keysym sent (`SymAction`).
    Sym(i32),
    /// Text put in as is (`CommitAction`); `voice`: voice input's.
    Commit { voice: bool },
    /// Anything else: switching, the caps, selecting, a shortcut, a hold of ⌫ beginning.
    Other,
}

/// The state `key` plays, or None where the pet does not follow it.
pub fn of(key: PetKey) -> Option<Trigger> {
    match key {
        PetKey::Host => Some(Trigger::Typing),
        PetKey::Sym(s) => match s {
            sym::BACKSPACE => Some(Trigger::Delete),
            sym::RETURN | sym::KP_ENTER => Some(Trigger::Enter),
            sym::SPACE => Some(Trigger::Space),
            // a swipe on space sends them each step: moving the cursor is no typing
            sym::LEFT | sym::RIGHT | sym::UP | sym::DOWN | sym::HOME | sym::END | sym::PAGE_UP | sym::PAGE_DOWN => None,
            _ => Some(Trigger::Typing),
        },
        PetKey::Commit { voice } => (!voice).then_some(Trigger::Typing),
        PetKey::Other => None,
    }
}

// the `sym:` names the app sends (SceneKeyDef's SYMS) other than ⌫, space and ⏎
const TYPED_SYMS: [&str; 19] = [
    "Escape",
    "Clear",
    "KP_Add",
    "KP_Subtract",
    "KP_Multiply",
    "KP_Divide",
    "KP_Decimal",
    "KP_Separator",
    "KP_Equal",
    "KP_0",
    "KP_1",
    "KP_2",
    "KP_3",
    "KP_4",
    "KP_5",
    "KP_6",
    "KP_7",
    "KP_8",
    "KP_9",
];

/// What a layout action plays, its key made as the app makes it (`SceneKeyDef.action`): the inner Option is [of]'s. None
/// for a `Group` or a `Placeholder`: the keyboard's own table makes those keys, whose [PetKey] then goes to [of].
pub fn of_action(action: &SceneAction) -> Option<Option<Trigger>> {
    Some(match action {
        SceneAction::Key(_) | SceneAction::Commit(_) => Some(Trigger::Typing),
        SceneAction::Sym(name) => match name.as_str() {
            "BackSpace" => Some(Trigger::Delete),
            "space" => Some(Trigger::Space),
            "Return" => Some(Trigger::Enter),
            n if TYPED_SYMS.contains(&n) || n.len() == 1 && n.as_bytes()[0].is_ascii_digit() => Some(Trigger::Typing),
            // the app has no key for it: nothing typed
            _ => None,
        },
        // a code point, a keypad digit and `lookup` are keysyms other than those above
        SceneAction::Code(_) | SceneAction::Keypad(_) => Some(Trigger::Typing),
        SceneAction::Command(c) if c == "lookup" => Some(Trigger::Typing),
        SceneAction::Group(_) | SceneAction::Placeholder(_) => return None,
        _ => None,
    })
}

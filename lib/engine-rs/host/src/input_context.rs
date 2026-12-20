// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `InputContext`, `Capability`, `IcProperty` and `InputState` (ime-core `host/InputContext.kt`).

use std::any::{Any, TypeId};
use std::collections::HashMap;

use crate::panel::Panel;

/// `Capability`: fcitx's `CapabilityFlag` bits the host reads.
pub struct Capability;

impl Capability {
    /// Client preedit.
    pub const PREEDIT: i64 = 1 << 1;
    pub const FORMATTED_PREEDIT: i64 = 1 << 4;
    pub const CLIENT_UNFOCUS_COMMIT: i64 = 1 << 5;
    pub const PASSWORD: i64 = 1 << 3;
    pub const NUMBER: i64 = 1 << 14;
    pub const EMAIL: i64 = 1 << 7;
    pub const URL: i64 = 1 << 12;
    /// Android's shown password (Password would open it in English), the typist's code field.
    pub const NO_SPELL_CHECK: i64 = 1 << 17;
    pub const SENSITIVE: i64 = 1 << 36;
    pub const DISABLE: i64 = 1 << 40;
    pub const COMMIT_STRING_WITH_CURSOR: i64 = 1 << 41;
    /// A terminal (Android's field of no input class): its punctuation half width till toggled there.
    pub const TERMINAL: i64 = 1 << 42;
    /// Told with the flags: the password field goes on (restarted, the screen turned), so the input method chosen in it
    /// stays. Without it every field told is another one.
    pub const SAME_FIELD: i64 = 1 << 43;
    pub const PASSWORD_OR_SENSITIVE: i64 = Self::PASSWORD | Self::SENSITIVE;
    /// Where English never suggests words, its 单词提示 on or off: a code field (the board's `english_field`).
    pub const NO_WORD_HINTS: i64 = Self::PASSWORD | Self::NO_SPELL_CHECK | Self::URL | Self::EMAIL | Self::TERMINAL;
}

/// `InputState`: the part of fcitx's that picks the input method; `local_im` chosen for this context only.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputState {
    pub active: bool,
    pub local_im: String,
}

/// `InputContext`: one per app uid, as the frontend makes them. `IcProperty` is a type here: each property's state
/// is its own type, made on first ask by [`property`](Self::property).
pub struct InputContext {
    pub uid: i32,
    /// Tells a context pushed out of the cache from the one made again for its uid.
    pub serial: u64,
    pub state: InputState,
    /// Chosen in the password field the context is on, for it alone; None: its English.
    pub password_im: Option<String>,
    pub has_focus: bool,
    pub capabilities: i64,
    /// `InputContext::inputPanel`.
    pub panel: Panel,
    /// `InputContext::setEnablePreedit`: off masks the Preedit capability, typing shown above the candidates.
    pub preedit_enabled: bool,
    // `InputContextPrivate::lastPreeditUpdateIsEmpty_`: two empty client preedits are sent once
    pub last_preedit_update_is_empty: bool,
    properties: HashMap<TypeId, Box<dyn Any + Send>>,
}

impl InputContext {
    pub fn new(uid: i32, state: InputState) -> Self {
        Self {
            uid,
            serial: 0,
            state,
            password_im: None,
            has_focus: false,
            capabilities: 0,
            panel: Panel::default(),
            preedit_enabled: true,
            last_preedit_update_is_empty: true,
            properties: HashMap::new(),
        }
    }

    /// `effectiveCapabilities` (`calculateFlags`). What is typed for a password never goes into its field as composing
    /// text, which the app could show or keep.
    pub fn effective_capabilities(&self) -> i64 {
        if self.preedit_enabled && self.capabilities & Capability::PASSWORD == 0 {
            self.capabilities
        } else {
            self.capabilities & !(Capability::PREEDIT | Capability::FORMATTED_PREEDIT)
        }
    }

    pub fn has(&self, flag: i64) -> bool {
        self.effective_capabilities() & flag != 0
    }

    /// `propertyFor`.
    pub fn property<T: Default + Send + 'static>(&mut self) -> &mut T {
        self.properties
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(T::default()))
            .downcast_mut()
            .expect("a property's own type")
    }

    /// A property as it is, without making it.
    pub fn property_if_made<T: Send + 'static>(&self) -> Option<&T> {
        self.properties.get(&TypeId::of::<T>()).and_then(|p| p.downcast_ref())
    }

    pub fn disables_input_method(&self) -> bool {
        Self::is_input_method_disabled(self.capabilities)
    }

    /// `isInputMethodDisabled`, with `AllowInputMethodForPassword` false: not on the user's input method.
    pub fn is_input_method_disabled(flags: i64) -> bool {
        flags & Capability::DISABLE != 0 || flags & Capability::PASSWORD != 0
    }

    /// A password field another input method may be chosen in; a PIN's is not.
    pub fn chooses_in_password(&self) -> bool {
        let of = Capability::PASSWORD | Capability::NUMBER | Capability::DISABLE;
        self.capabilities & of == Capability::PASSWORD
    }
}

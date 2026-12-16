// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Hardware keyboard shortcuts (ime-core's `HardwareShortcuts`): Shift tapped alone switches 中/英 (as Ctrl+Space,
//! fcitx's); Ctrl and Shift tapped together go to the next input method (Windows'), again for each tap of one while the
//! other is held. A tap counts only within [TAP_MS] with no other key between; a held key's repeats neither start nor
//! spoil one.

/// fcitx's ModifierOnlyKeyTimeout.
pub const TAP_MS: i64 = 250;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Shift,
    Ctrl,
    Space,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Toggle,
    Next,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Decision {
    pub action: Option<Action>,
    /// The key goes no further.
    pub consumed: bool,
}

const NONE: Decision = Decision { action: None, consumed: false };
const TAKEN: Decision = Decision { action: None, consumed: true };

/// A key going down; `ctrl` and `shift` held before it, `others`: Alt, Meta.
#[derive(Clone, Copy, Debug)]
pub struct Press {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub others: bool,
    pub repeat: bool,
    pub time_ms: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Pending {
    #[default]
    None,
    Shift,
    Ctrl,
    CtrlShift,
    /// One of Ctrl and Shift still down after going on, the other pressed again goes on again.
    Held,
}

#[derive(Clone, Default)]
pub struct HardwareShortcuts {
    pending: Pending,
    since: i64,
    // Ctrl+Space was the shortcut: its Space's release goes no further either
    space_taken: bool,
}

impl HardwareShortcuts {
    /// `can_toggle`, asked of Ctrl+Space only: a toggle has somewhere to go.
    pub fn down(&mut self, press: Press, can_toggle: impl FnOnce() -> bool) -> Decision {
        let Press { key, ctrl, shift, others, repeat, time_ms } = press;
        if repeat {
            return if key == Key::Space && self.space_taken { TAKEN } else { NONE };
        }
        self.pending = match key {
            Key::Shift => self.modifier(Pending::Shift, Pending::Ctrl, ctrl, others),
            Key::Ctrl => self.modifier(Pending::Ctrl, Pending::Shift, shift, others),
            Key::Space => {
                // a fresh press: a taken Space whose release never came (focus moved) is let go
                self.space_taken = false;
                if ctrl && !shift && !others {
                    self.pending = Pending::None;
                    // nowhere to go: no shortcut, the key goes on to the app
                    if !can_toggle() {
                        return NONE;
                    }
                    self.space_taken = true;
                    return Decision { action: Some(Action::Toggle), consumed: true };
                }
                Pending::None
            }
            Key::Other => Pending::None,
        };
        self.since = time_ms;
        NONE
    }

    // `alone` pressed: a tap of its own, or with `other` held and pressed first (or gone on from) the two together
    fn modifier(&self, alone: Pending, other: Pending, other_held: bool, others: bool) -> Pending {
        if others {
            Pending::None
        } else if !other_held {
            alone
        } else if self.pending == other || self.pending == Pending::Held {
            Pending::CtrlShift
        } else {
            Pending::None
        }
    }

    /// Where the shortcuts do not apply: no tap goes on across it, and a stuck taken Space is let go.
    pub fn passed(&mut self, key: Key) {
        self.pending = Pending::None;
        if key == Key::Space {
            self.space_taken = false;
        }
    }

    pub fn up(&mut self, key: Key, time_ms: i64) -> Decision {
        if key == Key::Space && self.space_taken {
            self.space_taken = false;
            return TAKEN;
        }
        let was = std::mem::take(&mut self.pending);
        let modifier = matches!(key, Key::Shift | Key::Ctrl);
        if time_ms - self.since > TAP_MS {
            // one slow press of Ctrl or Shift goes nowhere, but the other still held, the next tap goes on
            if modifier && matches!(was, Pending::CtrlShift | Pending::Held) {
                self.pending = Pending::Held;
            }
            return NONE;
        }
        if key == Key::Shift && was == Pending::Shift {
            Decision { action: Some(Action::Toggle), consumed: false }
        } else if modifier && was == Pending::CtrlShift {
            // the other still held: tapped again, this one goes on again, as on Windows
            self.pending = Pending::Held;
            Decision { action: Some(Action::Next), consumed: false }
        } else {
            NONE
        }
    }
}

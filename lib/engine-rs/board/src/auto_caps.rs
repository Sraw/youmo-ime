// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Shift at a sentence start (ime-core's `AutoCaps`) and the nine keys' English Shift (`NineKeyShift`).

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Caps {
    #[default]
    None,
    Once,
    Lock,
}

/// Shift-once on at a sentence start, off where the cursor no longer is at one; the user's Shift or caps lock left alone.
#[derive(Default)]
pub struct AutoCaps {
    // Shift-once is on because of a sentence start, not the user
    turned_on: bool,
}

impl AutoCaps {
    /// `wants`: the field says so and the user has auto caps on.
    pub fn next(&mut self, current: Caps, wants: bool) -> Caps {
        if current == Caps::None && wants {
            self.turned_on = true;
            Caps::Once
        } else if current == Caps::Once && self.turned_on && !wants {
            self.turned_on = false;
            Caps::None
        } else {
            current
        }
    }

    /// A letter used it up, or the user pressed it.
    pub fn changed(&mut self) {
        self.turned_on = false;
    }
}

/// As the full keyboard's: once a capital, twice quickly or held caps lock; on at a sentence start.
#[derive(Default)]
pub struct NineKeyShift {
    caps: Caps,
    auto_caps: AutoCaps,
}

impl NineKeyShift {
    pub fn caps(&self) -> Caps {
        self.caps
    }

    pub fn upper(&self) -> bool {
        self.caps != Caps::None
    }

    /// `lock`: twice quickly or held.
    pub fn pressed(&mut self, lock: bool) {
        self.auto_caps.changed();
        self.caps = match (lock, self.caps) {
            (true, Caps::Lock) => Caps::None,
            (true, _) => Caps::Lock,
            (false, Caps::None) => Caps::Once,
            (false, _) => Caps::None,
        };
    }

    /// Whether Shift changed.
    pub fn auto(&mut self, wants: bool) -> bool {
        let was = self.caps;
        self.caps = self.auto_caps.next(was, wants);
        self.caps != was
    }

    /// Whether it is a capital; Shift-once used up.
    pub fn typed(&mut self) -> bool {
        let upper = self.upper();
        if self.caps == Caps::Once {
            self.reset();
        }
        upper
    }

    /// As the keys attach afresh.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

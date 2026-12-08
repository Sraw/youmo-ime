// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Whether the number keyboard stays for the next field of the same app (ime-core's `StickyNumbers`).

use crate::field_track::{Field, same_field};

/// Back, another keyboard shown by the user or a field of another app let go of either: the home screen, recents or a
/// system dialog in between bind the input method elsewhere, but are no app switch to the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    /// The user opened it in a field without a pad of its own: kept across plain fields while the keyboard stays up.
    Armed,
    /// Its lock: kept through hiding and letter fields too.
    Locked,
}

struct Current {
    package: Option<String>,
    own_pad: bool,
}

#[derive(Default)]
pub struct StickyNumbers {
    mode: Mode,
    app: Option<String>,
    // None while hidden: a switch posted before hiding and shown after arms nothing
    current: Option<Current>,
    last: Option<Field>,
    // what the field shows, which the same field started again keeps: a locked keyboard's letters in an email field too
    numbers_here: bool,
}

impl StickyNumbers {
    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn locked(&self) -> bool {
        self.mode == Mode::Locked
    }

    /// At each field's start. True: the number keyboard, though the field has no pad of its own (`own_pad`).
    /// `identical`: the same editor object as the last start; `restarting` with the same traits is the same field.
    pub fn field_started(
        &mut self,
        plain: bool,
        own_pad: bool,
        field: Field,
        identical: bool,
        restarting: bool,
    ) -> bool {
        self.current = Some(Current { package: field.package.clone(), own_pad });
        // a native view's next field is another view, so restarting; a WebView's or a list's share one id
        let same = identical || (restarting && same_field(self.last.as_ref(), Some(&field), false));
        let kept = if self.mode == Mode::Off {
            false
        } else if field.package.is_none() || field.package != self.app {
            self.let_go();
            false
        } else if own_pad {
            // its own pad shows; the next plain field has the number keyboard again
            false
        } else if same {
            self.numbers_here
        } else {
            if !plain && self.mode == Mode::Armed {
                self.let_go();
            }
            plain
        };
        self.last = Some(field);
        self.numbers_here = kept;
        kept
    }

    /// A switch shown; `by_user`: the user's (a key, a panel), not a field's.
    pub fn shown(&mut self, is_number_pad: bool, by_user: bool) {
        let Some(now) = &self.current else { return };
        self.numbers_here = is_number_pad;
        if is_number_pad {
            // in a field with a pad 返回 then 123 only gives that pad back
            if by_user && !now.own_pad && self.mode == Mode::Off {
                self.app = now.package.clone();
                self.mode = Mode::Armed;
            }
        } else if by_user || self.mode == Mode::Armed {
            self.let_go();
        }
    }

    /// The keyboard hidden, or a hardware keyboard took over.
    pub fn hidden(&mut self) {
        self.current = None;
        if self.mode == Mode::Armed {
            self.let_go();
        }
    }

    /// The number keyboard's lock tapped. Let go, it keeps the number keyboard as a 123 tap would, where that arms.
    pub fn toggle_lock(&mut self) {
        let Some(now) = &self.current else { return };
        if self.mode == Mode::Locked && now.own_pad {
            // not back to Armed: a hide while locked would have let that go, and the lock does not track one
            return self.let_go();
        }
        self.app = now.package.clone();
        self.mode = if self.mode == Mode::Locked { Mode::Armed } else { Mode::Locked };
    }

    fn let_go(&mut self) {
        self.mode = Mode::Off;
        self.app = None;
    }
}

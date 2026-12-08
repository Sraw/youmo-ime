// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The keyboard's one notice (ime-core's `NoticeState` and `ChipTyping`): when typing puts it away and how long it stays.

/// One with a button (撤销, 记住): long enough to reach for it.
pub const UNDO_MS: i64 = 3000;

/// A failure the engine reports: read before it goes, though typing goes on.
pub const STEADY_MS: i64 = 2000;

/// A line said, with nothing to reach for.
pub const SAID_MS: i64 = 1000;

/// Words offered to remember: no time of their own; a key, another field or the keyboard going puts them away.
pub const STAYS: i64 = i64::MAX;

/// `lapsed`: the replaced one's act.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown<U> {
    pub lapsed: Option<U>,
    pub ms: i64,
}

/// What a menu opened where the notice is does to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    /// As a key typed would.
    Away,
    /// A steady one, a failure not yet read: hidden, its time stopped, until [NoticeState::uncover].
    Hide,
    /// Going or hidden already: left alone.
    None,
}

/// Each `U`, no two equal, gets its undo or lapse once.
#[derive(Clone, Debug)]
pub struct NoticeState<U> {
    pending: Option<U>,
    steady: bool,
    // on its way out: a key typed meanwhile lets it go on rather than start it again
    leaving: bool,
    // hidden under the edit menu ([Self::cover], or [Self::show] while it is up), to come back as it goes
    hidden: bool,
}

impl<U> Default for NoticeState<U> {
    fn default() -> Self {
        Self { pending: None, steady: false, leaving: false, hidden: false }
    }
}

impl<U: PartialEq> NoticeState<U> {
    /// Its 撤销 still works.
    pub fn holds_undo(&self) -> bool {
        self.pending.is_some()
    }

    /// One at a time. `steady`: a failure, said as a key fails; the key after it must not put it away unseen. `hidden`:
    /// said while the edit menu is up: shown when it goes, its time not started. `ms` None: its kind's time.
    pub fn show(&mut self, undo: Option<U>, steady: bool, hidden: bool, ms: Option<i64>) -> Shown<U> {
        let time = match (&undo, steady) {
            (Some(_), _) => UNDO_MS,
            (None, true) => STEADY_MS,
            (None, false) => SAID_MS,
        };
        let shown = Self { pending: undo, steady, leaving: false, hidden };
        Shown { lapsed: std::mem::replace(self, shown).pending, ms: ms.unwrap_or(time) }
    }

    /// Whether it puts the notice away, as a tap would.
    pub fn typed(&self) -> bool {
        !self.steady && !self.leaving
    }

    /// The act to lapse, if one is still pending.
    pub fn dismiss(&mut self) -> Option<U> {
        self.leaving = true;
        self.hidden = false;
        self.pending.take()
    }

    /// One typing puts away goes; a steady failure is hidden till the menu goes, not lost while a finger picks.
    pub fn cover(&mut self) -> Cover {
        if self.leaving || self.hidden {
            Cover::None
        } else if self.typed() {
            Cover::Away
        } else {
            self.hidden = true;
            Cover::Hide
        }
    }

    /// Timed from then, for as long as at first.
    pub fn uncover(&mut self) -> bool {
        std::mem::take(&mut self.hidden) && !self.leaving
    }

    /// The next [Self::typed] has nothing on its way out to leave alone.
    pub fn gone(&mut self) {
        self.leaving = false;
    }

    /// Whether a button of the notice shown takes a tap: not once it is going.
    pub fn choose(&self) -> bool {
        !self.leaving
    }

    /// One replaced, fading, has lapsed: its act stands.
    pub fn undo(&mut self, undo: &U) -> bool {
        let takes = self.pending.as_ref() == Some(undo);
        if takes {
            self.pending = None;
        }
        takes
    }
}

/// Whether typing went on since the undo chip came: typing hides it, an act's own list shown anew (same preedit) keeps it.
#[derive(Clone, Debug)]
pub struct ChipTyping {
    /// The editor's, the bar's.
    now: (String, String),
    /// None once a key or a word went in since.
    at_chip: Option<(String, String)>,
}

impl Default for ChipTyping {
    fn default() -> Self {
        Self { now: Default::default(), at_chip: Some(Default::default()) }
    }
}

impl ChipTyping {
    pub fn chip_shown(&mut self) {
        self.at_chip = Some(self.now.clone());
    }

    /// Whether the chip goes.
    pub fn editor_preedit(&mut self, text: &str) -> bool {
        self.now.0 = text.into();
        self.changed()
    }

    /// Whether the chip goes.
    pub fn bar_preedit(&mut self, text: &str) -> bool {
        self.now.1 = text.into();
        self.changed()
    }

    pub fn typed(&mut self) -> bool {
        self.at_chip = None;
        true
    }

    /// Not on a release: a shortcut that raised a tip (Ctrl+.) comes back up unaccepted and would hide it at once.
    pub fn key(&mut self, up: bool) -> bool {
        !up && self.typed()
    }

    fn changed(&self) -> bool {
        self.at_chip.as_ref() != Some(&self.now)
    }
}

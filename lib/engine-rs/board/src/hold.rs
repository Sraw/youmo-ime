// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A held key (ime-core's `KeyHoldClock`, `BackspaceHold`): when its long press and repeats come due, and when a held
//! backspace stops.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use crate::posted::NEVER;

const REPEAT_MS: i64 = 50;

/// What came due at a [KeyHoldClock::tick]; both: the long press first, as it was armed first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Due {
    pub long_press: bool,
    pub repeat: bool,
}

/// A held key's long press and repeat, as times rather than timers: the platform calls `tick` once `wake_at` comes
/// (no wake while it is [NEVER]).
#[derive(Clone, Debug)]
pub struct KeyHoldClock {
    long_press_at: i64,
    repeat_at: i64,
    repeat_started: bool,
}

impl Default for KeyHoldClock {
    fn default() -> Self {
        Self { long_press_at: NEVER, repeat_at: NEVER, repeat_started: false }
    }
}

impl KeyHoldClock {
    /// Uptime ms the platform is to `tick` at; [NEVER] for none.
    pub fn wake_at(&self) -> i64 {
        self.long_press_at.min(self.repeat_at)
    }

    /// The first repeat came due; stays so until `stop`, a `down` leaves it (a second finger on the key).
    pub fn repeat_started(&self) -> bool {
        self.repeat_started
    }

    /// A repeat is to come.
    pub fn repeat_armed(&self) -> bool {
        self.repeat_at != NEVER
    }

    /// Arms the ones asked for anew; the other stays as it was.
    pub fn down(&mut self, now_ms: i64, delay_ms: i64, long_press: bool, repeat: bool) {
        if long_press {
            self.long_press_at = now_ms + delay_ms;
        }
        if repeat {
            self.repeat_at = now_ms + delay_ms;
        }
    }

    pub fn cancel_long_press(&mut self) {
        self.long_press_at = NEVER;
    }

    pub fn cancel_repeat(&mut self) {
        self.repeat_at = NEVER;
    }

    pub fn stop(&mut self) {
        *self = Self::default();
    }

    /// What came due by `now_ms`. A repeat is due again [REPEAT_MS] after this tick unless `cancel_repeat` is called,
    /// as when the key can repeat no more.
    pub fn tick(&mut self, now_ms: i64) -> Due {
        let mut due = Due::default();
        if self.long_press_at <= now_ms {
            self.long_press_at = NEVER;
            due.long_press = true;
        }
        if self.repeat_at <= now_ms {
            self.repeat_started = true;
            self.repeat_at = now_ms + REPEAT_MS;
            due.repeat = true;
        }
        due
    }
}

const UNTOLD: u8 = 0;
const EMPTY: u8 = 1;
const COMPOSING: u8 = 2;

/// One hold of ⌫: a hold begun with something typed stops once that is all deleted, never going on into the field's
/// text. Asked in turn on the host's thread after every key sent before: the keyboard's view lags the engine, and a
/// repeat right after emptying the preedit would else delete a field character. The press decides, not the first
/// repeat: another finger may commit during the long-press wait.
#[derive(Debug, Default)]
pub struct BackspaceHold {
    // whatever tells first: the press's turn on the host thread, or the keyboard where strokes on the keys are to take
    // back
    began: AtomicU8,
    stopped: AtomicBool,
}

impl BackspaceHold {
    /// Its later repeats need not be sent.
    pub fn stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    /// `composing` as every key before it left things.
    pub fn press(&self, composing: bool) {
        let began = if composing { COMPOSING } else { EMPTY };
        // told already: the first stands
        let _ = self.began.compare_exchange(UNTOLD, began, Ordering::SeqCst, Ordering::SeqCst);
    }

    /// Whether it goes on as a backspace.
    pub fn repeat(&self, composing: bool) -> bool {
        // a press never told (a repeat first in its turn): as things are now
        self.press(composing);
        if self.stopped() || self.began.load(Ordering::SeqCst) == COMPOSING && !composing {
            self.stopped.store(true, Ordering::SeqCst);
            return false;
        }
        true
    }

    /// The host does not see strokes on the keys: something was typed as it began.
    pub fn taken(&self) {
        self.press(true);
    }
}

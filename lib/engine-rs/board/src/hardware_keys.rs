// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A hardware keyboard's input method shortcuts and the keys the keyboard took (ime-core's `HardwareKeys`,
//! `InputMethodSwitch` and `TakenKey`). The keys are the main thread's, the switching the host's: the platform posts
//! there what a key decides, in order with the keys' own jobs.

use std::sync::{Arc, Mutex, PoisonError};

use youmo_engine::runtime::im::ENGLISH;

use crate::hardware_shortcuts::{Action, Decision, HardwareShortcuts, Key, Press};

/// The input method in use and the enabled ones as the host last told them, for Ctrl+Space to tell on the main thread
/// whether a toggle has somewhere to go; nothing seen yet, it has.
type Seen = Arc<Mutex<Option<(String, Vec<String>)>>>;

/// The main thread's. `applies`, read each key: the shortcuts are on, and the field is not one of raw keys (a game's or
/// a terminal), where every key is the app's, Ctrl+Space too.
#[derive(Clone, Default)]
pub struct HardwareKeys {
    shortcuts: HardwareShortcuts,
    seen: Seen,
}

impl HardwareKeys {
    /// The host thread's half; one for each keyboard.
    pub fn switching(&self) -> Switching {
        Switching { seen: self.seen.clone(), left_for_english: None }
    }

    /// The action is for [Switching::switch].
    pub fn down(&mut self, press: Press, applies: bool) -> Decision {
        if !applies {
            if !press.repeat {
                self.shortcuts.passed(press.key);
            }
            return Decision::default();
        }
        // with nowhere to go, Ctrl+Space is no shortcut: it goes on, through fcitx, to the app (an editor's completion)
        self.shortcuts.down(press, || match &*self.seen.lock().unwrap_or_else(PoisonError::into_inner) {
            Some((current, enabled)) => toggle(current, enabled, None).is_some(),
            None => true,
        })
    }

    pub fn up(&mut self, key: Key, time_ms: i64, applies: bool) -> Decision {
        let decision = self.shortcuts.up(key, time_ms);
        // no longer applying since it went down, nothing is switched; a Space taken then still goes no further
        Decision { action: decision.action.filter(|_| applies), ..decision }
    }
}

/// The host thread's: `current` and `enabled` as the host has them when the posted call runs.
pub struct Switching {
    seen: Seen,
    // the Chinese input method last in use, for Shift or Ctrl+Space to come back to from English
    left_for_english: Option<String>,
}

impl Switching {
    /// At a field's start: the list maybe changed in the settings.
    pub fn see(&self, current: &str, enabled: &[String]) {
        let seen = Some((current.to_owned(), enabled.to_vec()));
        *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = seen;
    }

    /// The host tells the enabled list set anew as a change too.
    pub fn input_method_changed(&mut self, im: &str, current: &str, enabled: &[String]) {
        if im != ENGLISH {
            self.left_for_english = Some(im.into());
        }
        self.see(current, enabled);
    }

    /// The input method to switch to; None: nowhere to go.
    pub fn switch<'a>(&'a self, action: Action, current: &str, enabled: &'a [String]) -> Option<&'a str> {
        // a Ctrl held across several Spaces sees it here
        self.see(current, enabled);
        match action {
            Action::Toggle => toggle(current, enabled, self.left_for_english.as_deref()),
            Action::Next => next(current, enabled),
        }
    }
}

/// Chinese to English, English back to `last` or the first, of the user's `enabled` ones in their order. None: nowhere
/// to go.
pub fn toggle<'a>(current: &str, enabled: &'a [String], last: Option<&str>) -> Option<&'a str> {
    let find = |im: &str| enabled.iter().find(|e| *e == im);
    let to = if current != ENGLISH {
        find(ENGLISH)
    } else {
        last.and_then(find).or_else(|| enabled.iter().find(|e| *e != ENGLISH))
    };
    to.map(String::as_str)
}

/// Round to the start; from one not in it, the first.
pub fn next<'a>(current: &str, enabled: &'a [String]) -> Option<&'a str> {
    let after = enabled.iter().position(|e| e == current).map_or(0, |at| at + 1);
    enabled[after..].iter().chain(&enabled[..after]).map(String::as_str).find(|e| *e != current)
}

/// A hardware key the keyboard took (Shift+Delete forgetting a candidate): its repeats and release go no further; a
/// repeat never takes; one key at a time.
#[derive(Clone, Default)]
pub struct TakenKey {
    taken: Option<i32>,
}

impl TakenKey {
    /// Whether it goes no further.
    pub fn down(&mut self, key: i32, repeat: bool, take: impl FnOnce() -> bool) -> bool {
        if repeat {
            return self.taken == Some(key);
        }
        // another key meanwhile leaves this one taken till its release: let go, its repeats would reach the host and
        // delete
        let took = take();
        if took {
            self.taken = Some(key);
        } else {
            self.up(key);
        }
        took
    }

    /// Whether its release goes no further.
    pub fn up(&mut self, key: i32) -> bool {
        self.taken.take_if(|t| *t == key).is_some()
    }
}

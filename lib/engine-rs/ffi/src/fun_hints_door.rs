// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The enhanced voice's performance hints for Android (the app's `FunHints`): when to tell what is `fun/hints.rs`'s,
//! the sessions are ADPF's ([HintSystemDoor]), which the app opens and calls.

use crate::voice_door::RsFunPace;
use std::sync::{Arc, Mutex};
use youmo_voice::fun::hints::{FunHints, HintFailed, HintSession, HintSystem};
use youmo_voice::fun::talk::FunPace;

/// One ADPF session; a call the system threw on answers false or none (a thread gone, a session it dropped).
#[uniffi::export(with_foreign)]
pub trait HintSessionDoor: Send + Sync {
    fn target(&self, ns: i64) -> bool;
    fn report(&self, ns: i64) -> bool;
    /// False where the system cannot move a session's threads.
    fn threads(&self, tids: Vec<i32>) -> Option<bool>;
    /// False where the system has no power preference.
    fn efficient(&self, on: bool) -> Option<bool>;
    /// `close` is the binding's own.
    fn end(&self);
}

/// The threads a call runs on (the caller's first), the caller's, a new session: none where the phone gives none.
#[uniffi::export(with_foreign)]
pub trait HintSystemDoor: Send + Sync {
    fn tids(&self) -> Vec<i32>;
    fn my_tid(&self) -> i32;
    fn open(&self, tids: Vec<i32>, ns: i64) -> Option<Arc<dyn HintSessionDoor>>;
}

struct Session(Arc<dyn HintSessionDoor>);

impl HintSession for Session {
    fn target(&mut self, ns: i64) -> Result<(), HintFailed> {
        self.0.target(ns).then_some(()).ok_or(HintFailed)
    }

    fn report(&mut self, ns: i64) -> Result<(), HintFailed> {
        self.0.report(ns).then_some(()).ok_or(HintFailed)
    }

    fn threads(&mut self, tids: &[i32]) -> Result<bool, HintFailed> {
        self.0.threads(tids.to_vec()).ok_or(HintFailed)
    }

    fn efficient(&mut self, on: bool) -> Result<bool, HintFailed> {
        self.0.efficient(on).ok_or(HintFailed)
    }

    fn close(&mut self) {
        self.0.end();
    }
}

struct System(Arc<dyn HintSystemDoor>);

impl HintSystem for System {
    type Session = Session;

    fn tids(&mut self) -> Vec<i32> {
        self.0.tids()
    }

    fn my_tid(&mut self) -> i32 {
        self.0.my_tid()
    }

    fn open(&mut self, tids: &[i32], ns: i64) -> Option<Session> {
        self.0.open(tids.to_vec(), ns).map(Session)
    }
}

/// One per loaded model, on its recognizer thread but [let_go](Self::let_go), which any thread may call.
#[derive(uniffi::Object)]
pub struct RsFunHints(Mutex<FunHints<System>>);

#[uniffi::export]
impl RsFunHints {
    #[uniffi::constructor]
    pub fn new(system: Arc<dyn HintSystemDoor>) -> Arc<Self> {
        Arc::new(RsFunHints(Mutex::new(FunHints::new(System(system)))))
    }

    /// Before a call on the recognizer thread: true if the phone was told.
    pub fn before(&self, pace: RsFunPace, draft_ms: i64) -> bool {
        let pace = match pace {
            RsFunPace::None => FunPace::None,
            RsFunPace::Draft => FunPace::Draft,
            RsFunPace::Fast => FunPace::Fast,
        };
        // poisoned by a panic in a call to the system: told nothing more, as any failure of a session stops them
        self.0.lock().is_ok_and(|mut h| h.before(pace, draft_ms))
    }

    /// After it: [ms] it took, negative if it was cut short or failed, which is not reported.
    pub fn after(&self, ms: i64) {
        if let Ok(mut h) = self.0.lock() {
            h.after(ms);
        }
    }

    /// As the model is let go (`close` frees this object).
    pub fn let_go(&self) {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).close();
    }
}

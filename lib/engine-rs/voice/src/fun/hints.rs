// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The enhanced voice's calls told to the system's performance hints where the phone has them (`FunHints`): live ticks
//! in one session, their target the time the talk gives them; everything else in another, its target below any call,
//! so the clocks stay up. A session failing or none given: nothing told till closed, as on a phone without them.

use super::talk::FunPace;

const NS_PER_MS: i64 = 1_000_000;
/// Shorter than any call: each one late, so the system keeps raising the clocks it can.
pub const FAST_TARGET_NS: i64 = 100 * NS_PER_MS;

/// A thread gone, a session the system dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HintFailed;

/// One hint session.
pub trait HintSession {
    fn target(&mut self, ns: i64) -> Result<(), HintFailed>;
    fn report(&mut self, ns: i64) -> Result<(), HintFailed>;
    /// False where the system cannot move a session's threads.
    fn threads(&mut self, tids: &[i32]) -> Result<bool, HintFailed>;
    /// False where the system has no power preference.
    fn efficient(&mut self, on: bool) -> Result<bool, HintFailed>;
    fn close(&mut self);
}

/// The system the sessions come from: the threads a call runs on (the caller's first), the caller's, a new session.
pub trait HintSystem {
    type Session: HintSession;
    fn tids(&mut self) -> Vec<i32>;
    fn my_tid(&mut self) -> i32;
    fn open(&mut self, tids: &[i32], ns: i64) -> Option<Self::Session>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Current {
    None,
    Draft,
    Fast,
}

pub struct FunHints<S: HintSystem> {
    system: S,
    draft: Option<S::Session>,
    fast: Option<S::Session>,
    threads: Vec<i32>,
    draft_ns: i64,
    efficient: bool,
    // a tick past its target with it on: it did not help (the threads put on slower cores), not tried again
    efficiency_off: bool,
    off: bool,
    // the session the call under way reports to
    current: Current,
}

impl<S: HintSystem> FunHints<S> {
    pub fn new(system: S) -> Self {
        FunHints {
            system,
            draft: None,
            fast: None,
            threads: Vec::new(),
            draft_ns: 0,
            efficient: false,
            efficiency_off: false,
            off: false,
            current: Current::None,
        }
    }

    /// Before a call on the recognizer's thread: true if the phone was told.
    pub fn before(&mut self, pace: FunPace, draft_ms: i64) -> bool {
        self.current = Current::None;
        if self.off {
            return false;
        }
        if pace == FunPace::None {
            // a hot phone's: what the fast session raised must not stay on its threads till the model is let go
            self.close_sessions();
            return false;
        }
        let ns = if pace == FunPace::Draft { draft_ms.max(1) * NS_PER_MS } else { FAST_TARGET_NS };
        let told = self.told(pace, ns);
        told.unwrap_or_else(|HintFailed| self.stop())
    }

    fn told(&mut self, pace: FunPace, ns: i64) -> Result<bool, HintFailed> {
        if !self.ready(ns)? {
            return Ok(false);
        }
        let d = self.draft.as_mut().expect("ready made it");
        if pace == FunPace::Draft {
            if ns != self.draft_ns {
                d.target(ns)?;
            }
            self.draft_ns = ns;
            if !self.efficient && !self.efficiency_off {
                self.efficient = d.efficient(true)?;
            }
            self.current = Current::Draft;
        } else {
            // the two share threads: the ticks' leaning to power must not hold the text the user waits for
            if self.efficient {
                self.efficient = !d.efficient(false)?;
            }
            self.current = Current::Fast;
        }
        Ok(true)
    }

    /// After it: [ms] it took, negative if it was cut short or failed, which is not reported.
    pub fn after(&mut self, ms: i64) {
        let current = std::mem::replace(&mut self.current, Current::None);
        if current == Current::None || ms < 0 || self.off {
            return;
        }
        if self.reported(current, ms).is_err() {
            self.stop();
        }
    }

    fn reported(&mut self, current: Current, ms: i64) -> Result<(), HintFailed> {
        let s = if current == Current::Draft { self.draft.as_mut() } else { self.fast.as_mut() };
        let Some(s) = s else { return Ok(()) };
        s.report(ms.max(1) * NS_PER_MS)?;
        if current == Current::Draft && self.efficient && ms * NS_PER_MS > self.draft_ns {
            self.efficient = !s.efficient(false)?;
            self.efficiency_off = true;
        }
        Ok(())
    }

    /// As the model is let go: no call under way.
    pub fn close(&mut self) {
        self.off = true;
        self.close_sessions();
    }

    // the sessions over the calling thread and its pool, made or moved to it: the recognizer's thread may be replaced
    fn ready(&mut self, draft_ns: i64) -> Result<bool, HintFailed> {
        let me = self.system.my_tid();
        if self.draft.is_some() && self.threads.first() == Some(&me) {
            return Ok(true);
        }
        let ids = if self.threads.first() == Some(&me) { self.threads.clone() } else { self.system.tids() };
        if ids.first() != Some(&me) {
            self.stop();
            return Ok(false);
        }
        if let Some(d) = self.draft.as_mut()
            && d.threads(&ids)?
            && self.fast.as_mut().map(|f| f.threads(&ids)).transpose()? == Some(true)
        {
            self.threads = ids;
            return Ok(true);
        }
        self.close_sessions();
        let made = self.system.open(&ids, draft_ns);
        let made_fast = if made.is_some() { self.system.open(&ids, FAST_TARGET_NS) } else { None };
        match (made, made_fast) {
            (Some(d), Some(f)) => {
                self.draft = Some(d);
                self.fast = Some(f);
                self.threads = ids;
                self.draft_ns = draft_ns;
                Ok(true)
            }
            (made, _) => {
                if let Some(mut m) = made {
                    m.close();
                }
                self.stop();
                Ok(false)
            }
        }
    }

    fn stop(&mut self) -> bool {
        self.off = true;
        self.close_sessions();
        false
    }

    fn close_sessions(&mut self) {
        let d = self.draft.take();
        let f = self.fast.take();
        self.current = Current::None;
        self.efficient = false;
        self.draft_ns = 0;
        if let Some(mut d) = d {
            d.close();
        }
        if let Some(mut f) = f {
            f.close();
        }
    }
}

// one dropped without [FunHints::close] would leave its sessions holding the clocks up as long as the system keeps them
impl<S: HintSystem> Drop for FunHints<S> {
    fn drop(&mut self) {
        self.close_sessions();
    }
}

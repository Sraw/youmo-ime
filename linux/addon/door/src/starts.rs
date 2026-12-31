//! Starting the engine, and when to stop trying: one that ends early would else be started again for ever.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

// in a row, of engines that did not serve for long
const TRIES: u32 = 3;

const NO_FOLDER: &str = "打不了中文：没有 XDG_RUNTIME_DIR，请从正常的桌面登录";
const NO_ENGINE: &str = "打不了中文：幽默输入法的引擎起不来，请注销再登录";
const ENDS: &str = "打不了中文：幽默输入法的引擎一再退出，请注销再登录";

#[derive(Default)]
struct State {
    // since one served for long
    tried: u32,
    // since the last try the user did something, and with their own hand
    wanted: bool,
    by_hand: bool,
    trouble: Option<&'static str>,
}

/// What came of the tries, told by the one thread that dials and by the one that types.
#[derive(Clone, Default)]
pub struct Starts(Arc<(Mutex<State>, Condvar)>);

impl Starts {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Only for this is an engine tried again. `by_hand`: a key or a click, and no field come to or left, as programs do by
    /// themselves too: just after the login none may start yet, and the last try is kept for the hand.
    pub fn want(&self, by_hand: bool) {
        let mut state = self.state();
        state.wanted = true;
        state.by_hand |= by_hand;
        drop(state);
        self.0.1.notify_all();
    }

    /// There is none: starts one by `start`, which says whether it is there; no more after some that ended early, until
    /// [Starts::served]. `why`: what the last one said as it ended. Waits till one is wanted, on the dial's own thread: a
    /// dial that failed for that would put off the next.
    pub fn try_one(&self, start: impl FnOnce() -> bool, why: impl FnOnce() -> Option<&'static str>) {
        let left = {
            let mut state = self.state();
            while !(state.by_hand || state.wanted && state.tried + 1 != TRIES) {
                state = self.0.1.wait(state).unwrap_or_else(PoisonError::into_inner);
            }
            (state.wanted, state.by_hand) = (false, false);
            let left = state.tried < TRIES;
            state.tried += u32::from(left);
            left
        };
        let there = left && start();
        let mut state = self.state();
        if !there && state.tried == TRIES && state.trouble.is_none() {
            state.trouble = Some(why().unwrap_or(if left { NO_ENGINE } else { ENDS }));
        }
    }

    /// An engine answered, whoever started it.
    pub fn met(&self) {
        self.state().trouble = None;
    }

    /// The one that answered went on for long.
    pub fn served(&self) {
        self.state().tried = 0;
    }

    /// There is no folder to have sockets in, and so no use in trying.
    pub fn nowhere(&self) {
        self.state().trouble = Some(NO_FOLDER);
    }

    /// What the user is to know of it.
    pub fn trouble(&self) -> Option<&'static str> {
        self.state().trouble
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    #[test]
    fn an_engine_that_never_stays_is_started_three_times_and_no_more_until_one_serves() {
        let (starts, mut tried) = (Starts::default(), 0);
        let mut go = |there: bool, why| {
            starts.want(true);
            starts.try_one(
                || {
                    tried += 1;
                    there
                },
                || why,
            );
            (tried, starts.trouble())
        };
        assert_eq!([(); 3].map(|()| go(false, None)), [(1, None), (2, None), (3, Some(NO_ENGINE))]);
        assert_eq!(go(true, None), (3, Some(NO_ENGINE)));
        // one that answers and ends is no better
        starts.met();
        assert_eq!(starts.trouble(), None);
        assert_eq!(go(true, None), (3, Some(ENDS)));
        starts.met();
        starts.served();
        assert_eq!([(); 4].map(|()| go(true, None)), [(4, None), (5, None), (6, None), (6, Some(ENDS))]);
        starts.met();
        assert_eq!(go(true, Some("why")), (6, Some("why")), "what it said itself");
        starts.nowhere();
        assert_eq!(starts.trouble(), Some(NO_FOLDER));
    }

    #[test]
    fn a_try_waits_till_it_is_wanted_and_the_last_one_for_the_users_hand() {
        let (starts, (to, tried)) = (Starts::default(), channel());
        let dials = starts.clone();
        let all = std::thread::spawn(move || {
            (0..TRIES).for_each(|_| {
                dials.try_one(|| to.send(()).is_err(), || None);
            });
        });
        let waits = || assert!(tried.recv_timeout(Duration::from_millis(50)).is_err());
        let goes = || tried.recv_timeout(Duration::from_secs(5)).unwrap();
        waits();
        for _ in 1..TRIES {
            starts.want(false);
            goes();
            waits();
        }
        starts.want(false);
        waits();
        assert_eq!(starts.trouble(), None);
        starts.want(true);
        goes();
        all.join().unwrap();
        assert_eq!(starts.trouble(), Some(NO_ENGINE));
    }
}

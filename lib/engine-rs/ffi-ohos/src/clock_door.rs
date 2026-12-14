//! The keyboard's clock for Rust's own time windows (the field's [crate::editing] windows, its swipe selections, owed
//! words, pairs and field code): the process's own, or the time ArkTS's `KeyClock` gives while a test's virtual clock
//! runs, so the harness moves them as it moves ArkTS's timers. Per thread: the field lives on ArkTS's one thread, and a
//! cargo test's clock stays its own.

#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::Instant;
use youmo_board::forward_clock::ForwardClock;

struct Clock {
    given: Option<i64>,
    forward: ForwardClock,
}

thread_local! {
    static CLOCK: RefCell<Clock> = const { RefCell::new(Clock { given: None, forward: ForwardClock::new() }) };
}

/// The time, in ms, Rust's windows read from now on on this thread, till another is given; none: the process's own again.
/// The harness's VirtualClock gives each time it moves; the app gives none. Answers the windows' reading now.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn key_clock_at(ms: Option<i64>) -> i64 {
    CLOCK.with(|c| c.borrow_mut().given = ms);
    now_ms()
}

/// The given time in ms, never going back (a test's clock starts again at each case); none given, the process's own.
pub(crate) fn now_ms() -> i64 {
    CLOCK.with(|c| {
        let mut c = c.borrow_mut();
        let raw = c.given.unwrap_or_else(|| {
            static ORIGIN: OnceLock<Instant> = OnceLock::new();
            ORIGIN.get_or_init(Instant::now).elapsed().as_millis() as i64
        });
        c.forward.read(raw)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing::Editing;

    // this thread's own clock again after a test, also where an assertion fails
    struct Back;

    impl Drop for Back {
        fn drop(&mut self) {
            let _ = key_clock_at(None);
        }
    }

    #[test]
    fn the_given_time_is_read_and_never_goes_back() {
        let _back = Back;
        let at = key_clock_at(Some(10_000_000));
        assert_eq!(key_clock_at(Some(10_000_060)), at + 60);
        // the next case's clock, from its start again: no time, then on as given
        key_clock_at(Some(1_000_000));
        assert_eq!(now_ms(), at + 60);
        key_clock_at(Some(1_000_500));
        assert_eq!(now_ms(), at + 560);
    }

    #[test]
    fn the_field_times_by_the_given_clock() {
        let _back = Back;
        key_clock_at(Some(5_000_000));
        let mut e = Editing::default();
        let at = (e.session.clock)();
        key_clock_at(Some(5_001_200));
        assert_eq!((e.session.clock)(), at + 1200);
    }

    #[test]
    fn each_thread_keeps_its_own() {
        let _back = Back;
        key_clock_at(Some(i64::MAX / 4));
        let other = std::thread::spawn(now_ms).join().unwrap();
        assert!(other < i64::MAX / 8, "another thread read {other}");
    }
}

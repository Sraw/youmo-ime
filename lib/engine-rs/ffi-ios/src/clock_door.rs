//! The keyboard's clock for Rust's own time windows (the field's [crate::editing] windows, [crate::methods_door]'s word
//! offers): Swift's `KeyClock.now`, so a test's virtual clock moves them as it moves Swift's timers. Kept apart from
//! the field, which `field_end` makes anew.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Instant;
use youmo_board::forward_clock::ForwardClock;

/// Swift's clock, read on the thread that calls into Rust (the main thread), within a door's call: it must not call
/// back into Rust.
#[uniffi::export(with_foreign)]
pub trait KeyClockPort: Send + Sync {
    /// The uptime in ms, as touches' timestamps count it.
    fn now_ms(&self) -> i64;
}

// the port and its readings together: a reading is of the port set before it or after, never half of each
static CLOCK: Mutex<(Option<Arc<dyn KeyClockPort>>, ForwardClock)> = Mutex::new((None, ForwardClock::new()));

/// The clock Rust's windows read from now on, for the process.
#[uniffi::export]
pub fn key_clock(port: Arc<dyn KeyClockPort>) {
    CLOCK.lock().unwrap_or_else(PoisonError::into_inner).0 = Some(port);
}

/// The port's time in ms, never going back; before one is given, the process's own.
pub(crate) fn now_ms() -> i64 {
    let mut clock = CLOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let raw = match &clock.0 {
        Some(p) => p.now_ms(),
        None => {
            static ORIGIN: OnceLock<Instant> = OnceLock::new();
            ORIGIN.get_or_init(Instant::now).elapsed().as_millis() as i64
        }
    };
    clock.1.read(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing::{Editing, SILENT_MS, TOLD_WITHIN_MS, UNDO_SILENT_MS, UNHEARD_MS};
    use crate::field_door::{Around, FIELD, field_end, field_start};
    use crate::methods_door::{OfferedWord, WordOffer, WordOffers};
    use std::sync::atomic::{AtomicI64, Ordering};
    use youmo_board::context::Context;

    // the one port of the process: the tests that read it are this one
    static AT: AtomicI64 = AtomicI64::new(10_000_000);

    struct Virtual;

    impl KeyClockPort for Virtual {
        fn now_ms(&self) -> i64 {
            AT.load(Ordering::SeqCst)
        }
    }

    fn advance(ms: i64) {
        AT.fetch_add(ms, Ordering::SeqCst);
    }

    fn at(before: &str, after: &str) -> Context {
        let units = |t: &str| t.encode_utf16().collect();
        Context { before: units(before), selected: Vec::new(), after: units(after) }
    }

    fn field_clock() -> i64 {
        FIELD.with_borrow_mut(Editing::now)
    }

    // the silence after a write taken for the app's, [ms] after it on the port's clock
    fn silence_taken_after(ms: i64) -> bool {
        let (from, to) = (at("x ", "z"), at("x the ", "z"));
        let mut e = Editing::default();
        e.start(&from);
        // past the start's own window
        advance(1000);
        e.write("the ", 0, &from);
        advance(ms);
        e.write("", 4, &to).is_some()
    }

    #[test]
    fn the_windows_go_by_the_port() {
        key_clock(Arc::new(Virtual));
        // each window's time read off the port, as the harness moves it
        let mut e = Editing::default();
        for ms in [SILENT_MS, TOLD_WITHIN_MS, UNHEARD_MS, UNDO_SILENT_MS] {
            let was = e.now();
            advance(ms);
            assert_eq!(e.now() - was, ms);
        }
        assert!(!silence_taken_after(SILENT_MS - 1) && silence_taken_after(SILENT_MS));

        // field_end makes the field anew: still on the port
        field_start(Around { before: "x".into(), selected: String::new(), after: String::new() });
        field_end();
        field_start(Around { before: String::new(), selected: String::new(), after: String::new() });
        let was = field_clock();
        advance(60);
        assert_eq!(field_clock() - was, 60);

        // the next test's clock from 10,000,000 again: no time, then on as it goes
        AT.store(10_000_000, Ordering::SeqCst);
        let back = field_clock();
        assert_eq!(back, was + 60);
        advance(25);
        assert_eq!(field_clock(), back + 25);
        assert!(!silence_taken_after(SILENT_MS - 1) && silence_taken_after(SILENT_MS));

        // a word offer seen once up a second on the port's clock
        let offers = WordOffers::new();
        let word = OfferedWord { text: "你好".into(), code: "nihao".into() };
        assert!(offers.told(Some(WordOffer { id: 7, words: vec![word] })));
        assert_eq!(offers.due("你好".into(), false, false).len(), 1);
        advance(youmo_board::word_offer::SEEN_MS - 1);
        assert_eq!(offers.seen(), None);
        advance(1);
        assert_eq!(offers.seen(), Some(7));
    }
}

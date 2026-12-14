//! The keyboard's clock for Rust's own time windows (the field's [crate::editing] windows, [crate::methods_door]'s word
//! offers): Swift's `KeyClock.now`, so a test's virtual clock moves them as it moves Swift's timers. Kept apart from
//! the field, which `field_end` makes anew.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;
use youmo_board::forward_clock::ForwardClock;

/// Swift's clock, read on the thread that calls into Rust (the main thread), within a door's call and outside the clock's
/// lock: it may call back into Rust, but not into the field's doors, whose field is borrowed while it reads.
#[uniffi::export(with_foreign)]
pub trait KeyClockPort: Send + Sync {
    /// The uptime in ms, as touches' timestamps count it.
    fn now_ms(&self) -> i64;
}

struct Clock {
    port: Option<Arc<dyn KeyClockPort>>,
    // which port: a reading of one set since is not the clock's
    given: u64,
    forward: ForwardClock,
    // the readings' order, as taken before reading: one overtaken by a later is not a step back. The other way round (a
    // later ticket reading earlier, applied second) still counts as one; only the main thread reads
    taken: u64,
    applied: u64,
    last: i64,
}

static CLOCK: Mutex<Clock> =
    Mutex::new(Clock { port: None, given: 0, forward: ForwardClock::new(), taken: 0, applied: 0, last: 0 });

/// The clock Rust's windows read from now on, for the process.
#[uniffi::export]
pub fn key_clock(port: Arc<dyn KeyClockPort>) {
    give(Some(port));
}

fn give(port: Option<Arc<dyn KeyClockPort>>) {
    let old = {
        let mut c = lock();
        c.given += 1;
        std::mem::replace(&mut c.port, port)
    };
    // let go after the lock: a port whose end calls back into Rust would otherwise deadlock
    drop(old);
}

fn lock() -> MutexGuard<'static, Clock> {
    CLOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The port's time in ms, never going back; before one is given, the process's own.
pub(crate) fn now_ms() -> i64 {
    loop {
        let (port, given, ticket) = {
            let mut c = lock();
            c.taken += 1;
            (c.port.clone(), c.given, c.taken)
        };
        // read outside the lock: a port that calls back into Rust would otherwise deadlock
        let raw = match port {
            Some(p) => p.now_ms(),
            None => {
                static ORIGIN: OnceLock<Instant> = OnceLock::new();
                ORIGIN.get_or_init(Instant::now).elapsed().as_millis() as i64
            }
        };
        let mut c = lock();
        if c.given == given {
            // read before a reading already applied: no later than it, and no step back
            if c.applied > ticket {
                return c.last;
            }
            c.applied = ticket;
            c.last = c.forward.read(raw);
            return c.last;
        }
    }
}

/// Held by each test that sets the clock or times anything by it: the clock is the process's, the tests run side by side.
#[cfg(test)]
pub(crate) fn tests_on_the_clock() -> MutexGuard<'static, ()> {
    static TESTS: Mutex<()> = Mutex::new(());
    TESTS.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing::{Editing, SILENT_MS, TOLD_WITHIN_MS, UNDO_SILENT_MS, UNHEARD_MS};
    use crate::field_door::{Around, field_end, field_now, field_start};
    use crate::methods_door::{OfferedWord, WordOffer, WordOffers};
    use std::sync::atomic::{AtomicI64, Ordering};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::thread;
    use youmo_board::context::Context;

    // the virtual port's time, while this test holds the clock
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

    // the process's own clock again after a test, also where an assertion fails
    struct Back;

    impl Drop for Back {
        fn drop(&mut self) {
            give(None);
        }
    }

    fn at(before: &str, after: &str) -> Context {
        let units = |t: &str| t.encode_utf16().collect();
        Context { before: units(before), selected: Vec::new(), after: units(after) }
    }

    fn field_clock() -> i64 {
        field_now()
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
        let _clock = tests_on_the_clock();
        key_clock(Arc::new(Virtual));
        let _back = Back;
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
    // a port whose reading on the thread named `late` waits, once read, until the test lets it go on
    struct Held {
        at: AtomicI64,
        read: Mutex<Sender<()>>,
        go: Mutex<Receiver<()>>,
    }

    impl KeyClockPort for Held {
        fn now_ms(&self) -> i64 {
            let raw = self.at.load(Ordering::SeqCst);
            if thread::current().name() == Some("late") {
                self.read.lock().unwrap().send(()).unwrap();
                self.go.lock().unwrap().recv().unwrap();
            }
            raw
        }
    }

    #[test]
    fn a_reading_overtaken_is_no_step_back() {
        let _clock = tests_on_the_clock();
        let ((read, was_read), (go, gone)) = (channel(), channel());
        let port = Arc::new(Held { at: AtomicI64::new(10_000_000), read: Mutex::new(read), go: Mutex::new(gone) });
        key_clock(port.clone());
        let _back = Back;
        let late = thread::Builder::new().name("late".into()).spawn(now_ms).unwrap();
        // the late reading has read 10,000,000 and waits; another reads after the clock moved on, and is applied first
        was_read.recv().unwrap();
        port.at.fetch_add(50, Ordering::SeqCst);
        let first = now_ms();
        go.send(()).unwrap();
        assert_eq!(late.join().unwrap(), first);
        // the clock on as it goes, not 50 ahead for good
        port.at.fetch_add(25, Ordering::SeqCst);
        assert_eq!(now_ms() - first, 25);
    }
}

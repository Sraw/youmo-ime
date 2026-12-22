//! Panics in the doors Swift calls without `throws`: UniFFI turns one into a trap there, which ends the keyboard and
//! leaves the user on the system's. Caught where a key or a touch goes through, counted, kept for Swift's log, and
//! answered "nothing happened", so the key is dropped as on Android.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, Once};

static PANICS: AtomicU64 = AtomicU64::new(0);
// a few, the first kept: a panic on every key would otherwise grow it for good
static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
const MOST_LINES: usize = 8;

/// Each panic of this process counted and its place kept for [take_panics], whether a door or the engine caught it;
/// the hook before still told. Once.
#[uniffi::export]
pub fn hook_panics() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            PANICS.fetch_add(1, Ordering::Relaxed);
            let place = info.location().map_or_else(|| "?".to_string(), |l| format!("{}:{}", l.file(), l.line()));
            let mut lines = LINES.lock().unwrap_or_else(|p| p.into_inner());
            if lines.len() < MOST_LINES {
                lines.push(format!("{info} at {place}"));
            }
            drop(lines);
            before(info);
        }));
    });
}

/// The panics of this process so far.
#[uniffi::export]
pub fn panic_count() -> u64 {
    PANICS.load(Ordering::Relaxed)
}

/// The panics' messages since the last take, for the log (they may hold typed text: private there).
#[uniffi::export]
pub fn take_panics() -> Vec<String> {
    std::mem::take(&mut *LINES.lock().unwrap_or_else(|p| p.into_inner()))
}

/// [f], or [none] where it panicked.
pub(crate) fn calm<T>(none: impl FnOnce() -> T, f: impl FnOnce() -> T) -> T {
    hook_panics();
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| none())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_is_answered_nothing_counted_and_kept() {
        let before = panic_count();
        let got = calm(|| -1, || -> i64 { panic!("a test's") });
        assert_eq!(got, -1);
        assert!(panic_count() > before);
        assert!(take_panics().iter().any(|l| l.contains("a test's")));
        assert_eq!(calm(|| -1, || 5), 5);
    }
}

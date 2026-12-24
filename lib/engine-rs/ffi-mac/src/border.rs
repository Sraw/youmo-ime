//! Nothing panics into Swift: UniFFI gives it the message, with which Swift ends the process and which the crash report
//! keeps, and one about a text quotes what was typed.

use std::panic::{AssertUnwindSafe, catch_unwind, set_hook};
use std::sync::Once;

/// None: it panicked.
pub(crate) fn caught<T>(does: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(does)).ok()
}

/// From here on a panic of any thread is told of by its place alone.
pub(crate) fn hush() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        set_hook(Box::new(|info| {
            let place = info.location().map_or_else(String::new, |l| format!(" at {}:{}", l.file(), l.line()));
            eprintln!("the input method panicked{place}");
        }));
    });
}

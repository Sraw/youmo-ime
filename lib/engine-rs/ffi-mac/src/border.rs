//! Nothing panics into Swift: UniFFI gives it the message, with which Swift ends the process and which the crash report
//! keeps, and one about a text quotes what was typed.

use crate::engine::MacApp;
use std::panic::{AssertUnwindSafe, catch_unwind, set_hook};
use std::sync::{Arc, Once};

/// None: it panicked.
pub(crate) fn caught<T>(does: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(does)).ok()
}

/// From here on a panic of any thread is told of by its place alone, in the system's log too.
pub(crate) fn hush(host: &Arc<dyn MacApp>) {
    static ONCE: Once = Once::new();
    let host = host.clone();
    ONCE.call_once(|| {
        set_hook(Box::new(move |info| {
            let place = info.location().map_or_else(String::new, |l| format!(" at {}:{}", l.file(), l.line()));
            let line = format!("the input method panicked{place}");
            eprintln!("{line}");
            host.note(line);
        }));
    });
}

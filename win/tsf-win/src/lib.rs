//! The text service Windows' text framework (TSF) loads into every program that takes text. It is kept thin: each key
//! goes to the engine's process and back, what comes back goes into the field and the candidate window, and where no
//! engine answers the keys are the program's. A panic stops at the COM method it came in by ([guard]).

#[cfg(windows)]
mod attribute;
#[cfg(windows)]
mod class;
#[cfg(windows)]
mod edit;
#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod list;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod mode;
#[cfg(windows)]
mod module;
#[cfg(windows)]
mod mouse;
#[cfg(windows)]
mod narrator;
#[cfg(windows)]
mod open;
#[cfg(windows)]
mod paint;
#[cfg(windows)]
mod register;
#[cfg(windows)]
mod scope;
mod secure;
#[cfg(windows)]
mod service;
mod switch;
#[cfg(windows)]
mod text;
#[cfg(windows)]
mod touch;
#[cfg(windows)]
mod window;

#[cfg(windows)]
use std::panic::{AssertUnwindSafe, catch_unwind};

/// `f`, a panic in it a failure: one that left a COM method would end the program it is in.
#[cfg(windows)]
fn guard<T>(f: impl FnOnce() -> windows::core::Result<T>) -> windows::core::Result<T> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| Err(windows::Win32::Foundation::E_FAIL.into()))
}

/// Where a panic was, to a debugger. Not its message, which can have what was typed in it, and not to the program's own
/// error output, where it would go by itself.
#[cfg(windows)]
fn tell_of_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::panic::set_hook(Box::new(|panic| {
            let at = panic.location().map(ToString::to_string).unwrap_or_default();
            let text = youmo_win_common::wide(&format!("youmo_tip: panic at {at}\n"));
            // SAFETY: a NUL-terminated string.
            unsafe {
                windows::Win32::System::Diagnostics::Debug::OutputDebugStringW(windows::core::PCWSTR(text.as_ptr()))
            };
        }));
    });
}

/// A test build's log of this program's part of the input method, where the program may write one. Not before it is known
/// that this is no sign-in screen ([secure]).
#[cfg(windows)]
fn log() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let exe = std::env::current_exe().ok();
        let name = exe.and_then(|e| Some(e.file_stem()?.to_string_lossy().into_owned())).unwrap_or_default();
        // not in a program run as administrator: the user's ordinary programs could point where it writes and renames
        if !youmo_win_common::who::raised() {
            youmo_win_common::diag::begin(&format!("tip-{name}"), false);
        }
        youmo_win_common::diag::note(|| format!("loaded, text service {}", env!("CARGO_PKG_VERSION")));
    });
}

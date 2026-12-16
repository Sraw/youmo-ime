//! The text service Windows' text framework (TSF) loads into every program that takes text. It is kept thin: each key
//! goes to the engine's process and back, what comes back goes into the field and the candidate window, and where no
//! engine answers the keys are the program's. A panic stops at the COM method it came in by ([guard]).
// on the Mac only the key table is tested
#![cfg_attr(not(windows), allow(dead_code))]

mod keys;

#[cfg(windows)]
mod class;
#[cfg(windows)]
mod edit;
#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod mode;
#[cfg(windows)]
mod module;
#[cfg(windows)]
mod register;
#[cfg(windows)]
mod service;
#[cfg(windows)]
mod window;

#[cfg(windows)]
use std::panic::{AssertUnwindSafe, catch_unwind};

/// `f`, a panic in it a failure: one that left a COM method would end the program it is in.
#[cfg(windows)]
fn guard<T>(f: impl FnOnce() -> windows::core::Result<T>) -> windows::core::Result<T> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| Err(windows::Win32::Foundation::E_FAIL.into()))
}

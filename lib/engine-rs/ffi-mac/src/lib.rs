//! What the macOS input method (`mac/`) asks of Rust: the engine, and as values what a key is, what kind of field it goes
//! into, which field that is, and where the caret is on which screen. The shell keeps no rule of its own; it reads events
//! and clients, calls these, and does what they say.

mod border;
pub mod engine;
mod faults;
pub mod field;
pub mod fields;
pub mod keys;
pub mod place;

uniffi::setup_scaffolding!();

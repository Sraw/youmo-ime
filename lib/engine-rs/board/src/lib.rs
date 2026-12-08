//! The keyboard half every platform shares: what the keyboard writes into the field and how it follows the field's
//! cursor, ported from ime-core's `input/` part by part. Text is UTF-16 code units throughout: Android and HarmonyOS
//! tell positions in them, and a field may hold an unpaired surrogate.

pub mod arrows;
pub mod auto_pairs;
pub mod code_route;
pub mod commit_check;
pub mod context;
pub mod cursor;
pub mod editor;
pub mod fake;
pub mod field;
pub mod field_code;
pub mod formatted;
pub mod forwarded;
pub mod memory;
pub mod pieces;
pub mod policy;
pub mod posted;
pub mod session;
pub mod text;
pub mod watched;

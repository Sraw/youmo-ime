//! The Scene bound for the theme maker's page (web/theme-maker/src/engine): `web` answers what the page asks and is
//! tested on the host; `wasm` only moves the bytes and is built for wasm32 alone.
mod json;
pub mod skins;
#[cfg(target_arch = "wasm32")]
mod wasm;
pub mod web;

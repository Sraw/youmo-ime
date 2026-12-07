//! The resource packs (specs/data-and-build.md): [source] finds the engine's files in a pack read in place;
//! the rest is ime-core's `pack/` (`PackManifest`, `Ed25519`, `PackShelf`) ported, so every platform checks and
//! installs a pack the same way.

pub mod built;
pub mod ed25519;
pub mod guide_page;
pub mod manifest;
pub mod shelf;
pub mod source;
#[doc(hidden)]
pub mod testing;
pub mod zipstream;

pub use source::{DataSource, Region};

#[cfg(test)]
mod tests;

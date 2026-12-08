//! Zips without a seekable file: [ZipStream] reads one front to back as `java.util.zip.ZipInputStream` does (a
//! pack's import); [Strict] reads a backup the same way with the checks a file from anywhere needs (local headers and the central
//! directory one to one, limits on the bytes actually inflated, no file modes); [ZipWriter] writes a backup.

mod stream;
mod strict;
mod writer;

pub use stream::{Header, ZipError, ZipStream, crc32_update};
pub use strict::{Limits, Strict};
pub use writer::{ZipWriter, deflates_within};

#[cfg(test)]
mod tests;

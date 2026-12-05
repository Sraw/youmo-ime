// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A file an input method needs that cannot be read, as the Kotlin engine throws it out of its first answer: the
//! host latches the input method and checks the pack (`EngineBridge.Unloadable`), so what failed must reach the door.

use crate::data::DataError;
use std::fmt;
use std::io;

/// `IOException` or `DataFormatException` out of making a session: the file (as [super::assets::Blobs] names it)
/// and why.
#[derive(Debug)]
pub enum LoadError {
    /// Missing or unreadable; the binding may carry its own error inside (a pack that is not there).
    Io { file: String, error: io::Error },
    /// Read, but not a file of its kind and version.
    Format { file: String, error: DataError },
}

impl LoadError {
    pub fn file(&self) -> &str {
        match self {
            LoadError::Io { file, .. } | LoadError::Format { file, .. } => file,
        }
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Io { file, error } => write!(f, "cannot read {file}: {error}"),
            LoadError::Format { file, error } => write!(f, "{file}: {error}"),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LoadError::Io { error, .. } => Some(error),
            LoadError::Format { error, .. } => Some(error),
        }
    }
}

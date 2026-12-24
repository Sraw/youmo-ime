// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a file another app opens with this one is (`backup`'s `opened_file`) for Android.

use youmo_backup::opened_file::{self, OpenedFile};

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum RsOpenedFile {
    Pack,
    Backup,
    Theme,
    Layout,
    Scheme,
    Dictionary,
    Other,
}

/// [head]: the file's first bytes, as many as a layout may hold; [name] its name, where there is one.
#[uniffi::export]
pub fn opened_file(head: Vec<u8>, name: Option<String>) -> RsOpenedFile {
    match opened_file::of(&head, name.as_deref()) {
        OpenedFile::Pack => RsOpenedFile::Pack,
        OpenedFile::Backup => RsOpenedFile::Backup,
        OpenedFile::Theme => RsOpenedFile::Theme,
        OpenedFile::Layout => RsOpenedFile::Layout,
        OpenedFile::Scheme => RsOpenedFile::Scheme,
        OpenedFile::Dictionary => RsOpenedFile::Dictionary,
        OpenedFile::Other => RsOpenedFile::Other,
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A field the keyboard sees only as the text around its cursor (iOS's `UITextDocumentProxy`).

/// What the field shows around its cursor (`documentContextBeforeInput`, `selectedText`, `documentContextAfterInput`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Context {
    pub before: Vec<u16>,
    pub selected: Vec<u16>,
    pub after: Vec<u16>,
}

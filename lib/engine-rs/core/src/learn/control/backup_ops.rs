// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the settings ask of the learning backups, through `learning(op)` (`BackupOps`).

use crate::learn::backup::{BackupHead, BackupInfo};

/// A backup op (`BackupOp`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackupOp {
    /// The backups kept, and whether 退回恢复前 is possible.
    Kept,
    Delete(String),
    /// The head of a user-picked file, for confirmation; none for a bare log or a word-list export.
    Peek(Vec<u8>),
    /// A backup, a bare log, or the user dictionary's export.
    Restore(Vec<u8>),
    RestoreKept(String),
    /// 退回恢复前: the learning as before the latest restore.
    Revert,
    /// The phone's learning as backup bytes, for the user to save or the settings zip.
    Copy,
    SetAuto(bool),
}

/// A backup op's answer (`BackupResult`): [ok] false for an unreadable file or a failed disk ([error]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupResult {
    pub ok: bool,
    pub backups: Vec<BackupInfo>,
    pub can_revert: bool,
    pub head: Option<BackupHead>,
    pub own: bool,
    pub bytes: Option<Vec<u8>>,
    pub error: Option<String>,
    /// A restore or 退回恢复前 left some of it in memory alone: trying it again finishes it, going back as far as the
    /// first try. The one answer every page says 没全存下 by.
    pub pending: bool,
    /// When the copy 退回恢复前 goes back to was made (ms; 0 where its head does not read); none without one.
    pub revert_time: Option<i64>,
}

impl Default for BackupResult {
    fn default() -> Self {
        BackupResult {
            ok: true,
            backups: Vec::new(),
            can_revert: false,
            head: None,
            own: false,
            bytes: None,
            error: None,
            pending: false,
            revert_time: None,
        }
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, Weak};

/// Which store of this process may change a log by its name: the one that opened it last. An engine whose writes
/// outlast every wait is given up on and the next one made; its late work must not go over what that one has open.
/// Two processes keep apart by the user directory's lock instead.
#[derive(Default)]
pub(super) struct Claim(Mutex<bool>);

static CLAIMS: Mutex<BTreeMap<String, Weak<Claim>>> = Mutex::new(BTreeMap::new());

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Claim {
    /// The log at [path], from whoever has it. Waits for a change by name it has [held](Self::held) on for: a rename
    /// has the directory locked, so opening the log would wait for it as well.
    pub fn take(path: String) -> Arc<Claim> {
        let claim = Arc::new(Claim::default());
        let before = {
            let mut claims = locked(&CLAIMS);
            claims.retain(|_, c| c.strong_count() > 0);
            claims.insert(path, Arc::downgrade(&claim))
        };
        if let Some(before) = before.and_then(|c| c.upgrade()) {
            before.lose();
        }
        claim
    }

    pub fn lose(&self) {
        *locked(&self.0) = true;
    }

    pub fn lost(&self) -> bool {
        *locked(&self.0)
    }

    /// For a change to the log by its name: None once lost, else not lost while it is held.
    pub fn held(&self) -> Option<MutexGuard<'_, bool>> {
        Some(locked(&self.0)).filter(|lost| !**lost)
    }
}

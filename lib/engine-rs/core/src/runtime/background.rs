// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Work kept off the keys (`BackgroundWork.kt`, `InBackground.kt`): log compactions and due backups queued here, run
//! when the owner calls [Queued::run], on whatever thread it picks; its count is the idle signal UAT waits for. Kotlin
//! runs them on threads of its own; here the owner drives them, so what a call answers never hangs on a thread's
//! timing.

use crate::store::{Background, Executor};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// `BackgroundCount`: work queued or running, and the queue itself.
#[derive(Default)]
pub struct Queued {
    work: Mutex<VecDeque<Background>>,
    busy: AtomicUsize,
}

impl Queued {
    pub fn new() -> Arc<Self> {
        Arc::new(Queued::default())
    }

    /// `busy`: queued or running; zero is idle.
    pub fn busy(&self) -> usize {
        self.busy.load(Ordering::SeqCst)
    }

    /// Runs what is queued, oldest first, and what that queues in turn: how many ran.
    pub fn run(&self) -> usize {
        let mut ran = 0;
        loop {
            let next = self.work.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
            let Some(work) = next else { return ran };
            work();
            self.busy.fetch_sub(1, Ordering::SeqCst);
            ran += 1;
        }
    }
}

impl Executor for Queued {
    fn execute(&self, work: Background) -> Result<(), Background> {
        self.busy.fetch_add(1, Ordering::SeqCst);
        self.work.lock().unwrap_or_else(|e| e.into_inner()).push_back(work);
        Ok(())
    }
}

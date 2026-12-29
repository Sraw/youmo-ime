// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Work kept off the keys (`BackgroundWork.kt`, `InBackground.kt`): log compactions and due backups queued here, run
//! when the owner calls [Queued::run], on whatever thread it picks; its count is the idle signal UAT waits for. Kotlin
//! runs them on threads of its own; here the owner drives them, so what a call answers never hangs on a thread's
//! timing.

use crate::store::{Background, Executor, Writer};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// `BackgroundCount`: work queued or running, and the queue itself. Each engine has its own, so closing one waits
/// for its own writes only.
#[derive(Default)]
pub struct Queued {
    work: Mutex<Work>,
    // told when work comes, when a piece ends and when closed
    changed: Condvar,
    busy: AtomicUsize,
    panics: AtomicUsize,
}

#[derive(Default)]
struct Work {
    queue: VecDeque<Background>,
    closed: bool,
}

impl Queued {
    pub fn new() -> Arc<Self> {
        Arc::new(Queued::default())
    }

    fn work(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `busy`: queued or running; zero is idle.
    pub fn busy(&self) -> usize {
        self.busy.load(Ordering::SeqCst)
    }

    /// Pieces that panicked, each caught so the thread running them goes on.
    pub fn panics(&self) -> usize {
        self.panics.load(Ordering::SeqCst)
    }

    /// Runs what is queued, oldest first, and what that queues in turn: how many ran.
    pub fn run(&self) -> usize {
        let mut ran = 0;
        loop {
            let next = self.work().queue.pop_front();
            let Some(work) = next else { return ran };
            // counted down however the piece ends
            let _done = Done(self);
            if catch_unwind(AssertUnwindSafe(work)).is_err() {
                self.panics.fetch_add(1, Ordering::SeqCst);
            }
            ran += 1;
        }
    }

    /// For a thread that runs the work: waits up to [timeout] for some, true if there is some or the queue closed.
    pub fn wait(&self, timeout: Duration) -> bool {
        let work = self.work();
        let (work, _) = self
            .changed
            .wait_timeout_while(work, timeout, |w| w.queue.is_empty() && !w.closed)
            .unwrap_or_else(|e| e.into_inner());
        !work.queue.is_empty() || work.closed
    }

    pub fn is_closed(&self) -> bool {
        self.work().closed
    }

    /// Takes no more work (what is offered then runs in place, as with no executor) and waits up to [timeout] for
    /// what is queued or running to end: whether it did.
    pub fn close(&self, timeout: Duration) -> bool {
        self.work().closed = true;
        self.changed.notify_all();
        self.settle(timeout)
    }

    /// Drops what has not begun; whether nothing runs either, so a closed one does nothing more.
    pub fn abandon(&self) -> bool {
        let dropped = {
            let mut work = self.work();
            self.busy.fetch_sub(work.queue.len(), Ordering::SeqCst);
            self.changed.notify_all();
            std::mem::take(&mut work.queue)
        };
        // what a piece says as it is dropped may come back here
        drop(dropped);
        self.busy() == 0
    }
}

impl Writer for Queued {
    fn settle(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut work = self.work();
        while self.busy() > 0 {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            work = self.changed.wait_timeout(work, left).unwrap_or_else(|e| e.into_inner()).0;
        }
        true
    }
}

// a piece of work ended, panicked or not
struct Done<'a>(&'a Queued);

impl Drop for Done<'_> {
    fn drop(&mut self) {
        let _work = self.0.work();
        self.0.busy.fetch_sub(1, Ordering::SeqCst);
        self.0.changed.notify_all();
    }
}

impl Executor for Queued {
    fn execute(&self, work: Background) -> Result<(), Background> {
        let mut w = self.work();
        if w.closed {
            return Err(work);
        }
        self.busy.fetch_add(1, Ordering::SeqCst);
        w.queue.push_back(work);
        self.changed.notify_all();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn a_panicking_piece_is_counted_down_and_the_next_runs() {
        let q = Queued::new();
        let ran = Arc::new(AtomicBool::new(false));
        let r = ran.clone();
        assert!(q.execute(Box::new(|| panic!("a compaction"))).is_ok());
        assert!(q.execute(Box::new(move || r.store(true, Ordering::SeqCst))).is_ok());
        assert_eq!(q.busy(), 2);
        assert_eq!(q.run(), 2);
        assert_eq!((q.busy(), q.panics()), (0, 1));
        assert!(ran.load(Ordering::SeqCst));
    }

    #[test]
    fn closed_it_takes_no_more_and_waits_for_what_runs() {
        let q = Queued::new();
        let (started, finish) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let (s, f) = (started.clone(), finish.clone());
        q.execute(Box::new(move || {
            s.store(true, Ordering::SeqCst);
            while !f.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
        }))
        .ok();
        let runner = {
            let q = q.clone();
            std::thread::spawn(move || {
                while q.wait(Duration::from_secs(5)) && !(q.is_closed() && q.busy() == 0) {
                    q.run();
                }
            })
        };
        while !started.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(!q.close(Duration::from_millis(20)), "still running");
        assert!(q.execute(Box::new(|| {})).is_err(), "closed: run in place by the caller");
        finish.store(true, Ordering::SeqCst);
        assert!(q.close(Duration::from_secs(5)));
        assert_eq!(q.busy(), 0);
        runner.join().expect("the runner ends once closed and idle");
    }

    #[test]
    fn waiting_ends_with_work_or_the_time() {
        let q = Queued::new();
        assert!(!q.wait(Duration::from_millis(5)));
        q.execute(Box::new(|| {})).ok();
        assert!(q.wait(Duration::from_secs(5)));
        q.run();
        q.close(Duration::ZERO);
        assert!(q.wait(Duration::from_secs(5)), "closed wakes a waiter");
    }
}

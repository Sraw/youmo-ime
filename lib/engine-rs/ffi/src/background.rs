//! `engine-bg`: a thread of the engine's own running its queued work (compactions, backups; or a table's index), each
//! piece caught if it panics. Closing stops new work and waits only for this engine's.

use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use youmo_engine::runtime::background::Queued;
use youmo_engine::store::{Background as Work, Executor};

pub struct Background {
    pub queued: Arc<Queued>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Background {
    /// A thread named [name] for the work; none if the thread could not start, the work then running in place.
    pub fn start(name: &str) -> Arc<Background> {
        let queued = Queued::new();
        let q = queued.clone();
        let thread = std::thread::Builder::new()
            .name(name.to_string())
            .spawn(move || {
                loop {
                    if q.wait(Duration::from_secs(60)) {
                        q.run();
                        if q.is_closed() && q.busy() == 0 {
                            return;
                        }
                    }
                }
            })
            .ok();
        if thread.is_none() {
            let _ = queued.close(Duration::ZERO);
        }
        Arc::new(Background { queued, thread: Mutex::new(thread) })
    }

    /// Takes no more and waits up to [timeout] for what is queued or running, then for the thread: whether it all
    /// ended in time. Work offered after runs in place.
    pub fn close(&self, timeout: Duration) -> bool {
        if !self.queued.close(timeout) {
            return false;
        }
        if let Some(t) = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = t.join();
        }
        true
    }

    pub fn busy(&self) -> usize {
        self.queued.busy()
    }

    #[cfg(test)]
    pub fn ended(&self) -> bool {
        self.thread.lock().unwrap().as_ref().is_none_or(|t| t.is_finished())
    }

    pub fn panics(&self) -> usize {
        self.queued.panics()
    }
}

impl Executor for Background {
    fn execute(&self, work: Work) -> Result<(), Work> {
        self.queued.execute(work)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn a_task_panicking_leaves_the_thread_running_the_next() {
        let bg = Background::start("engine-bg-test");
        let ran = Arc::new(AtomicBool::new(false));
        let r = ran.clone();
        assert!(bg.execute(Box::new(|| panic!("a compaction"))).is_ok());
        assert!(bg.execute(Box::new(move || r.store(true, Ordering::SeqCst))).is_ok());
        assert!(bg.close(Duration::from_secs(5)));
        assert!(ran.load(Ordering::SeqCst));
        assert_eq!((bg.busy(), bg.panics()), (0, 1));
        assert!(bg.execute(Box::new(|| {})).is_err(), "closed, the work is given back to run in place");
    }

    #[test]
    fn close_gives_up_on_work_outlasting_it() {
        let bg = Background::start("engine-bg-test");
        let go = Arc::new(AtomicBool::new(false));
        let g = go.clone();
        assert!(
            bg.execute(Box::new(move || {
                while !g.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }))
            .is_ok()
        );
        assert!(!bg.close(Duration::from_millis(20)));
        go.store(true, Ordering::SeqCst);
        assert!(bg.close(Duration::from_secs(5)));
    }
}

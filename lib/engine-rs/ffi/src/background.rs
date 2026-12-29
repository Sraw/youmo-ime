//! `engine-bg`: a thread of the engine's own running its queued work (compactions, backups; or a table's index; or,
//! `engine-learn`, what typing learned to be written), each
//! piece caught if it panics. Closing stops new work and waits only for this engine's.

use crate::error::caught;
use crate::listener::EngineListener;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

#[cfg(feature = "debug-seams")]
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use youmo_engine::runtime::background::Queued;
use youmo_engine::store::{Background as Work, Executor, Writer};

// the debug seam G8's switch test sets: each round of the writes' thread waits this long first
#[cfg(feature = "debug-seams")]
static SLOWED_MS: AtomicU64 = AtomicU64::new(0);

/// Answers at once: loading the library and checking its binding ahead of the first engine, off the thread that
/// makes it.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn library_ready() -> bool {
    true
}

/// A debug build's test seam, process-wide: every engine's writes (compactions, backups, tables' indexes) wait [ms]
/// before they start, so a switch lands while they are still to do; 0 for none. Exported in every build, as the
/// bindings name it, but does nothing without the `debug-seams` feature (a release's binding).
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn slow_engine_writes(ms: u64) {
    #[cfg(feature = "debug-seams")]
    SLOWED_MS.store(ms, Ordering::SeqCst);
    #[cfg(not(feature = "debug-seams"))]
    let _ = ms;
}

#[cfg(feature = "debug-seams")]
fn slowed() -> u64 {
    SLOWED_MS.load(Ordering::SeqCst)
}

#[cfg(not(feature = "debug-seams"))]
fn slowed() -> u64 {
    0
}

pub struct Background {
    pub queued: Arc<Queued>,
    thread: Mutex<Option<JoinHandle<()>>>,
    name: String,
    listener: Arc<dyn EngineListener>,
}

impl Background {
    /// A thread named [name] for the work; none if the thread could not start, the work then running in place.
    pub fn start(name: &str, listener: Arc<dyn EngineListener>) -> Arc<Background> {
        Self::started(name, false, listener)
    }

    /// As [start], for the user's data writes: slowed by [slow_engine_writes].
    pub fn writes(name: &str, listener: Arc<dyn EngineListener>) -> Arc<Background> {
        Self::started(name, true, listener)
    }

    fn started(name: &str, writes: bool, listener: Arc<dyn EngineListener>) -> Arc<Background> {
        let queued = Queued::new();
        let q = queued.clone();
        let thread = std::thread::Builder::new()
            .name(name.to_string())
            .spawn(move || {
                loop {
                    if q.wait(Duration::from_secs(60)) {
                        let slowed = if writes { slowed() } else { 0 };
                        // only before work: a close finding none waits for this thread to end
                        if slowed > 0 && q.busy() > 0 {
                            std::thread::sleep(Duration::from_millis(slowed));
                        }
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
        Arc::new(Background { queued, thread: Mutex::new(thread), name: name.to_string(), listener })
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
    // the core's queue counts a panic but has no trace: logged here, on the thread whose hook kept it
    fn execute(&self, work: Work) -> Result<(), Work> {
        let (name, listener) = (self.name.clone(), self.listener.clone());
        self.queued.execute(Box::new(move || {
            if let Err(payload) = catch_unwind(AssertUnwindSafe(work)) {
                let (_, trace) = caught(&*payload);
                listener.log(3, format!("the engine panicked on {name}: {trace}"));
                resume_unwind(payload);
            }
        }))
    }
}

impl Writer for Background {
    fn settle(&self, timeout: Duration) -> bool {
        self.queued.settle(timeout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Files;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn quiet() -> Arc<dyn EngineListener> {
        Arc::new(Files::default())
    }

    #[test]
    fn a_background_panic_is_logged() {
        crate::error::hook_panics();
        let files = Arc::new(Files::default());
        let bg = Background::writes("engine-bg", files.clone());
        assert!(bg.execute(Box::new(|| panic!("a compaction"))).is_ok());
        assert!(bg.close(Duration::from_secs(5)));
        assert_eq!(bg.panics(), 1, "still counted by the core's queue");
        let logged = files.logged();
        assert_eq!(logged.len(), 1, "{logged:?}");
        assert!(logged[0].starts_with("the engine panicked on engine-bg: "), "{logged:?}");
        assert!(logged[0].contains("a compaction"), "the trace kept on its thread: {logged:?}");
    }

    #[test]
    fn a_task_panicking_leaves_the_thread_running_the_next() {
        let bg = Background::start("engine-bg-test", quiet());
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
        let bg = Background::start("engine-bg-test", quiet());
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

    #[cfg(feature = "debug-seams")]
    #[test]
    fn the_seam_holds_the_writes_back_and_not_the_warm_ups() {
        // process-wide: back to none however the test ends, or the other tests' writes would wait too
        struct Unslowed;
        impl Drop for Unslowed {
            fn drop(&mut self) {
                slow_engine_writes(0);
            }
        }
        let _unslowed = Unslowed;
        slow_engine_writes(400);
        let idle = Background::writes("engine-bg-test", quiet());
        let t0 = std::time::Instant::now();
        assert!(idle.close(Duration::from_secs(5)));
        assert!(t0.elapsed() < Duration::from_millis(400), "nothing to write: the close not held by the seam");
        let writes = Background::writes("engine-bg-test", quiet());
        let warm = Background::start("engine-warm-test", quiet());
        let ran = Arc::new(AtomicBool::new(false));
        let r = ran.clone();
        assert!(writes.execute(Box::new(move || r.store(true, Ordering::SeqCst))).is_ok());
        assert!(warm.execute(Box::new(|| {})).is_ok());
        assert!(warm.close(Duration::from_millis(200)), "warm-ups not slowed");
        assert!(!writes.close(Duration::from_millis(50)), "a switch now finds the write still to do");
        slow_engine_writes(0);
        assert!(writes.close(Duration::from_secs(5)));
        assert!(ran.load(Ordering::SeqCst));
    }
}

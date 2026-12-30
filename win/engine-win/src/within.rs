//! Something that may take long, given up on: it is then not done late either.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::time::Duration;

/// Whose turn it still is, of the one that waits and the one that does it.
pub struct Turn(Arc<AtomicBool>);

impl Turn {
    /// False: it was given up on. To be asked just before what cannot be taken back.
    pub fn take(&self) -> bool {
        !self.0.swap(true, Ordering::AcqRel)
    }
}

/// `does` on a thread of its own, waited for so long: whether it did it.
pub fn within(most: Duration, does: impl FnOnce(&Turn) -> bool + Send + 'static) -> bool {
    let turn = Turn(Arc::default());
    let theirs = Turn(turn.0.clone());
    let (done, is_done) = sync_channel(1);
    if std::thread::Builder::new().spawn(move || done.send(does(&theirs))).is_err() {
        return false;
    }
    match is_done.recv_timeout(most) {
        // it has begun what cannot be taken back, which is short
        Err(RecvTimeoutError::Timeout) if !turn.take() => is_done.recv_timeout(most).unwrap_or(false),
        done => done.unwrap_or(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    const MOST: Duration = Duration::from_millis(50);
    const LONG: Duration = Duration::from_secs(10);

    #[test]
    fn what_is_done_in_time_is_told_as_it_went() {
        assert!(within(LONG, Turn::take));
        assert!(!within(LONG, |turn| turn.take() && false));
        assert!(!within(LONG, |_| panic!("on purpose")));
    }

    #[test]
    fn what_was_given_up_on_is_not_done_late() {
        let ((go, waits), (tell, told)) = (channel::<()>(), channel());
        assert!(!within(MOST, move |turn| {
            waits.recv().unwrap();
            let done = turn.take();
            tell.send(done).unwrap();
            done
        }));
        go.send(()).unwrap();
        assert!(!told.recv().unwrap(), "the user has been told that it was not done");
    }

    #[test]
    fn what_has_begun_as_the_time_ends_is_waited_for() {
        assert!(within(MOST, |turn| {
            let done = turn.take();
            std::thread::sleep(MOST + MOST / 2);
            done
        }));
    }
}

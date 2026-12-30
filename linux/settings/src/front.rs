//! Whether the user is in this program's window, said for as long as it is so: what is typed there is not to be learned,
//! and a desktop may tell the engine another name for the program.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

// an engine just started has not heard of it yet
const AGAIN: Duration = Duration::from_millis(250);

#[derive(Default)]
struct There {
    focused: bool,
    // file dialogs open: windows that are not this program's own where the desktop has them
    picks: usize,
}

impl There {
    fn is(&self) -> bool {
        self.focused || self.picks > 0
    }
}

type Shared = Arc<(Mutex<There>, Condvar)>;

pub struct Front(Shared);

pub struct Picks(Shared);

fn lock(shared: &Shared) -> MutexGuard<'_, There> {
    shared.0.lock().unwrap_or_else(PoisonError::into_inner)
}

fn change(shared: &Shared, how: impl FnOnce(&mut There)) {
    how(&mut lock(shared));
    shared.1.notify_all();
}

impl Front {
    /// `says` may take its time; it is called on a thread of its own.
    pub fn new(says: impl Fn(bool) + Send + 'static) -> Front {
        let shared = Shared::default();
        let theirs = shared.clone();
        std::thread::spawn(move || {
            loop {
                let there = theirs.1.wait_while(lock(&theirs), |t| !t.is());
                drop(there.unwrap_or_else(PoisonError::into_inner));
                while lock(&theirs).is() {
                    says(true);
                    let rest = theirs.1.wait_timeout_while(lock(&theirs), AGAIN, |t| t.is());
                    drop(rest.unwrap_or_else(PoisonError::into_inner));
                }
                says(false);
            }
        });
        Front(shared)
    }

    pub fn focused(&self, is: bool) {
        change(&self.0, |t| t.focused = is);
    }

    /// Until it is dropped the user picks a file.
    pub fn picks(&self) -> Picks {
        change(&self.0, |t| t.picks += 1);
        Picks(self.0.clone())
    }
}

impl Drop for Picks {
    fn drop(&mut self) {
        change(&self.0, |t| t.picks -= 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn it_is_said_again_and_again_in_the_window_and_over_a_files_dialog_and_once_outside() {
        let (to, said) = channel();
        let front = Front::new(move |is| {
            let _ = to.send(is);
        });
        let next = || said.recv_timeout(Duration::from_secs(10)).unwrap();
        front.focused(true);
        assert!(next() && next() && next());
        let picks = front.picks();
        front.focused(false);
        // more than were on their way
        assert!((0..4).all(|_| next()), "the dialog has the focus");
        drop(picks);
        while next() {}
        assert!(said.recv_timeout(AGAIN * 2).is_err(), "nothing goes on outside");
        front.focused(true);
        assert!(next());
    }
}

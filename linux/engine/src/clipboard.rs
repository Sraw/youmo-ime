//! A text put on the clipboard, over Wayland's data control or X11: a program that has no window has no other way.

use arboard::Clipboard;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

// waited for twice at most, and the shell waits for the answer no longer than for a key's
const MOST: Duration = Duration::from_millis(150);
const _: () = assert!(2 * MOST.as_millis() + 50 <= youmo_wire::link::FIRST_MS as u128);

// what is on the clipboard goes with the one that put it there
static KEPT: Mutex<Option<Clipboard>> = Mutex::new(None);

/// Whether there is a display, whose clipboard it is.
pub fn is_there() -> bool {
    ["WAYLAND_DISPLAY", "DISPLAY"].iter().any(|name| std::env::var_os(name).is_some_and(|v| !v.is_empty()))
}

pub fn put(text: &str) -> bool {
    let text = text.to_owned();
    within(MOST, move |given_up| {
        let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        let clipboard = match kept.take() {
            Some(clipboard) => Ok(clipboard),
            None => Clipboard::new(),
        };
        let Ok(mut clipboard) = clipboard else { return false };
        // the user was told by then that it was not copied
        if given_up() || clipboard.set_text(text).is_err() {
            return false;
        }
        *kept = Some(clipboard);
        true
    })
}

// A display that does not answer holds up no typing.
fn within(most: Duration, does: impl FnOnce(&dyn Fn() -> bool) -> bool + Send + 'static) -> bool {
    let over = Arc::new(AtomicBool::new(false));
    let theirs = over.clone();
    let (to, done) = sync_channel(1);
    let turn = move || theirs.swap(true, Ordering::AcqRel);
    if std::thread::Builder::new().spawn(move || to.send(does(&turn))).is_err() {
        return false;
    }
    match done.recv_timeout(most) {
        Ok(is) => is,
        // begun already: it is short, and is waited for once more
        Err(_) if over.swap(true, Ordering::AcqRel) => done.recv_timeout(most).unwrap_or(false),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn what_was_given_up_on_is_not_done_late() {
        assert!(within(Duration::from_secs(10), |given_up| !given_up()));
        assert!(!within(Duration::from_secs(10), |_| panic!("on purpose")));
        let ((go, waits), (tell, told)) = (channel::<()>(), channel());
        assert!(!within(Duration::from_millis(20), move |given_up| {
            waits.recv().unwrap();
            tell.send(given_up()).unwrap();
            true
        }));
        go.send(()).unwrap();
        assert!(told.recv().unwrap());
    }

    #[test]
    fn what_has_begun_as_the_time_ends_is_waited_for() {
        let most = Duration::from_millis(100);
        assert!(within(most, move |given_up| {
            let is = !given_up();
            std::thread::sleep(most + most / 2);
            is
        }));
    }
}

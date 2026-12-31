//! A shell in the engine's own process: the messages of a socket, over a queue.

use crate::doors::Numbers;
use crate::system::{now_ms, waited_for};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TrySendError, sync_channel};
use std::time::Duration;
use youmo_desk::run::Heard;
use youmo_desk::talk::{self, Caller};
use youmo_wire::link::{FOREVER, Pipe};
use youmo_wire::message::frame_length;

// more than are ever waiting: a key is asked and answered before the next, and few messages have no answer
const WAITING: usize = 64;

pub struct End {
    to: SyncSender<Vec<u8>>,
    from: Receiver<Vec<u8>>,
}

pub fn pair() -> (End, End) {
    let ((to_a, a), (to_b, b)) = (sync_channel(WAITING), sync_channel(WAITING));
    (End { to: to_b, from: a }, End { to: to_a, from: b })
}

impl Pipe for End {
    fn send(&mut self, frame: &[u8], wait_ms: u64) -> Option<()> {
        let (head, bytes) = frame.split_first_chunk()?;
        let mut bytes = (frame_length(*head)? == bytes.len()).then(|| bytes.to_vec())?;
        let until = now_ms().saturating_add(wait_ms);
        loop {
            match self.to.try_send(bytes) {
                Ok(()) => return Some(()),
                Err(TrySendError::Full(back)) if now_ms() < until => bytes = back,
                Err(_) => return None,
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn receive(&mut self, wait_ms: u64) -> Option<Vec<u8>> {
        if wait_ms == FOREVER {
            return self.from.recv().ok();
        }
        self.from.recv_timeout(Duration::from_millis(wait_ms)).ok()
    }
}

/// A connection to the engine that hears `to_engine`, for a [Dialler](crate::dial::Dialler).
pub fn to_engine(to_engine: Sender<Heard>, numbers: Numbers) -> impl Fn() -> Option<End> + Send + Sync {
    relayed(to_engine, numbers, now_ms)
}

fn relayed(to_engine: Sender<Heard>, numbers: Numbers, now_ms: fn() -> u64) -> impl Fn() -> Option<End> + Send + Sync {
    let to_engine = std::sync::Mutex::new(to_engine);
    move || {
        let (shell, mut engine) = pair();
        let to_engine = to_engine.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let caller = Caller { connection: numbers.next(), process: 0, sandboxed: false, vouched: false };
        let talked = move || {
            waited_for();
            talk::typing(&mut engine, caller, &to_engine, now_ms, || {});
            let _ = to_engine.send(Heard::Gone(caller.connection));
        };
        std::thread::Builder::new().spawn(talked).ok()?;
        Some(shell)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // every key crosses it twice
    #[cfg(target_os = "macos")]
    #[test]
    fn the_thread_between_a_shell_and_the_engine_is_one_the_user_waits_for() {
        use std::sync::atomic::{AtomicU32, Ordering};
        unsafe extern "C" {
            fn qos_class_self() -> u32;
        }
        static CLASS: AtomicU32 = AtomicU32::new(0);
        fn clock() -> u64 {
            // SAFETY: no arguments, and it never fails.
            CLASS.store(unsafe { qos_class_self() }, Ordering::Release);
            now_ms()
        }
        let (to, heard) = std::sync::mpsc::channel();
        drop(relayed(to, Numbers::default(), clock)().unwrap());
        assert!(matches!(heard.recv(), Ok(Heard::Gone(_))));
        assert_eq!(CLASS.load(Ordering::Acquire), libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE as u32);
    }

    #[test]
    fn a_frame_goes_over_whole_and_a_wait_ends() {
        let (mut a, mut b) = pair();
        let frame = [&3_u32.to_le_bytes()[..], b"abc"].concat();
        a.send(&frame, 0).unwrap();
        assert_eq!(b.receive(1_000).as_deref(), Some(&b"abc"[..]));
        assert_eq!(b.receive(20), None);
        assert_eq!(a.send(&frame[..6], 0), None);
        for _ in 0..WAITING {
            a.send(&frame, 0).unwrap();
        }
        assert_eq!(a.send(&frame, 20), None, "nobody reads");
        drop(a);
        assert!((0..WAITING).all(|_| b.receive(FOREVER).is_some()) && b.receive(FOREVER).is_none());
    }
}

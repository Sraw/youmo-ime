//! The microphone. A thread of its own opens and closes it: either may hang in a driver, and the orders are to be read, the
//! clock looked at, all the same.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use youmo_desk_voice::guard::{Close, Guard, Limits};
use youmo_desk_voice::line::Said;

use crate::{Heard, now_ms, tell};

const LOOK: Duration = Duration::from_millis(20);

/// Takes 16-bit samples at 16 kHz, from whichever thread.
pub type Sink = Box<dyn Fn(&[i16]) + Send>;

/// Told, from whichever thread, that an open device gives no more, and what the user is told of it.
pub type Lost = Box<dyn Fn(&'static str) + Send>;

/// Where the sound is from.
pub trait Device: Send {
    /// Open till what is returned is dropped; `on`: still wanted. What the user is told where it cannot be.
    fn open(&self, to: Sink, lost: Lost, on: &dyn Fn() -> bool) -> Result<Box<dyn Send>, String>;

    /// Silence is sound too, so that one with none for a while is gone.
    fn sounds(&self) -> bool {
        true
    }
}

/// None: words are made up. `stuck`: as one whose driver never returns. `gone`: as one unplugged after its first sound; `lost`:
/// whose driver says so.
pub struct Silence {
    pub stuck: bool,
    pub gone: bool,
    pub lost: bool,
}

impl Device for Silence {
    fn open(&self, to: Sink, lost: Lost, _: &dyn Fn() -> bool) -> Result<Box<dyn Send>, String> {
        if self.stuck {
            loop {
                std::thread::park();
            }
        }
        if self.gone {
            to(&[0; 160]);
        }
        if self.lost {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(500));
                lost("麦克风没有了");
            });
        }
        Ok(Box::new(()))
    }

    fn sounds(&self) -> bool {
        self.gone
    }
}

#[derive(Default)]
struct State {
    // the talk it may be open for, and when that was last asked after
    open: Option<Open>,
    // the last talk begun, till its microphone is told to be closed
    owed: Option<u32>,
}

struct Open {
    talk: u32,
    guard: Guard,
}

#[derive(Clone)]
pub struct Mic {
    shared: Arc<(Mutex<State>, Condvar)>,
    limits: Limits,
    to: Sender<Heard>,
}

impl Mic {
    pub fn new(limits: Limits, to: Sender<Heard>) -> Mic {
        Mic { shared: Arc::default(), limits, to }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.shared.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn open(&self, talk: u32) {
        *self.state() = State { open: Some(Open { talk, guard: Guard::new(now_ms(), self.limits) }), owed: Some(talk) };
        self.shared.1.notify_all();
    }

    /// `why`: by itself, for that.
    pub fn close(&self, why: Option<Close>) {
        self.close_if(|_| Some(why));
    }

    // Where `why` says so of the talk it is open for, and for what: under one lock, or another talk's could be closed.
    fn close_if(&self, why: impl FnOnce(&mut Open) -> Option<Option<Close>>) {
        let (talk, why) = {
            let mut state = self.state();
            let Some(open) = state.open.as_mut() else { return };
            let Some(why) = why(open) else { return };
            let talk = open.talk;
            state.open = None;
            (talk, why)
        };
        self.shared.1.notify_all();
        let _ = self.to.send(Heard::Closed(talk, why));
    }

    /// The key is up: it goes on a little, for the last word.
    pub fn lifted(&self) {
        self.state().open.iter_mut().for_each(|o| o.guard.lifted(now_ms()));
    }

    pub fn asked(&self) {
        self.state().open.iter_mut().for_each(|o| o.guard.asked(now_ms()));
    }

    pub fn heard(&self, tail: &str) {
        self.state().open.iter_mut().for_each(|o| o.guard.heard(now_ms(), tail));
    }

    fn sound(&self, talk: u32) {
        self.state().open.iter_mut().filter(|o| o.talk == talk).for_each(|o| o.guard.sound(now_ms()));
    }

    /// `talk`'s is told to be closed.
    pub fn shut(&self, talk: u32) -> bool {
        self.state().owed != Some(talk)
    }

    /// It is to be closed and is not yet.
    pub fn closing(&self) -> bool {
        let state = self.state();
        state.open.is_none() && state.owed.is_some()
    }

    fn wanted(&self, talk: u32) -> bool {
        self.state().open.as_ref().is_some_and(|o| o.talk == talk)
    }

    pub fn watch(&self) {
        loop {
            std::thread::sleep(LOOK);
            self.close_if(|o| o.guard.look(now_ms()).map(Some));
        }
    }

    pub fn run(&self, device: &dyn Device) {
        loop {
            let state = self.state();
            let state = self.shared.1.wait_while(state, |s| s.open.is_none() && s.owed.is_none());
            let wants = state.unwrap_or_else(PoisonError::into_inner).open.as_ref().map(|o| o.talk);
            if let Some(talk) = wants {
                self.listen(device, talk);
            }
            let mut state = self.state();
            if state.open.is_some() {
                continue;
            }
            let Some(talk) = state.owed else { continue };
            // before it is known to be, so that what is told of the talk's end comes after
            drop(state);
            tell(talk, &Said::Mic(false));
            state = self.state();
            state.owed.take_if(|t| *t == talk);
            drop(state);
            let _ = self.to.send(Heard::Shut);
        }
    }

    // till it is not wanted
    fn listen(&self, device: &dyn Device, talk: u32) {
        let (to, mic) = (self.to.clone(), self.clone());
        let sink = Box::new(move |samples: &[i16]| {
            mic.sound(talk);
            let _ = to.send(Heard::Sound(talk, samples.to_vec()));
        });
        let (to, mic) = (self.to.clone(), self.clone());
        let lost = Box::new(move |why| {
            mic.close_if(|o| {
                (o.talk == talk).then(|| {
                    let _ = to.send(Heard::Lost(talk, why));
                    Some(Close::Gone)
                })
            });
        });
        match device.open(sink, lost, &|| self.wanted(talk)) {
            Ok(open) => {
                if device.sounds() {
                    self.state().open.iter_mut().filter(|o| o.talk == talk).for_each(|o| o.guard.open(now_ms()));
                }
                if self.wanted(talk) {
                    tell(talk, &Said::Mic(true));
                    let state =
                        self.shared.1.wait_while(self.state(), |s| s.open.as_ref().is_some_and(|o| o.talk == talk));
                    drop(state);
                }
                drop(open);
            }
            Err(why) => {
                self.state().open.take_if(|o| o.talk == talk);
                let _ = self.to.send(Heard::Failed(talk, why));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // lost as soon as it is open
    struct Lossy(Mutex<Option<Sender<Lost>>>);

    impl Device for Lossy {
        fn open(&self, _: Sink, lost: Lost, _: &dyn Fn() -> bool) -> Result<Box<dyn Send>, String> {
            let _ = self.0.lock().unwrap().take().unwrap().send(lost);
            Ok(Box::new(()))
        }
    }

    #[test]
    fn a_microphone_lost_once_its_talk_has_closed_it_is_not_told_of_and_does_not_close_the_next_ones() {
        let (to, heard) = std::sync::mpsc::channel();
        let (give, given) = std::sync::mpsc::channel();
        let mic = Mic::new(Limits::default(), to);
        mic.open(1);
        let listens = mic.clone();
        let thread = std::thread::spawn(move || listens.listen(&Lossy(Mutex::new(Some(give))), 1));
        let lost = given.recv().unwrap();
        mic.close(None);
        thread.join().unwrap();
        mic.open(2);
        lost("gone");
        assert!(mic.wanted(2));
        let told: Vec<Heard> = heard.try_iter().collect();
        assert!(matches!(told[..], [Heard::Closed(1, None)]));
    }

    #[test]
    fn a_microphone_lost_in_its_talk_is_told_of_before_it_is_closed() {
        let (to, heard) = std::sync::mpsc::channel();
        let (give, given) = std::sync::mpsc::channel();
        let mic = Mic::new(Limits::default(), to);
        mic.open(1);
        let listens = mic.clone();
        let thread = std::thread::spawn(move || listens.listen(&Lossy(Mutex::new(Some(give))), 1));
        given.recv().unwrap()("gone");
        thread.join().unwrap();
        let told: Vec<Heard> = heard.try_iter().collect();
        assert!(matches!(told[..], [Heard::Lost(1, "gone"), Heard::Closed(1, Some(Close::Gone))]));
    }
}

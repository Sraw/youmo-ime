//! Whose models are in the process, a talk's or 测速's: never both, as a set is up to 700 MB and two at once slow each
//! other. A talk comes first: its begin ends what is measured, and the models kept after one go when 测速 asks.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub struct Room {
    state: Mutex<State>,
    news: Condvar,
}

struct State {
    // sets of models of talks: being loaded, in use, kept or being torn down
    talks: usize,
    measuring: bool,
    // and its models are in, which a talk's wait for
    measured: bool,
    // askings not over, and how many there ever were: those numbered up to `stopped` are to end
    waiting: usize,
    asked: u64,
    stopped: u64,
}

/// The process's.
pub static ROOM: Room = Room::new();

impl Room {
    pub const fn new() -> Room {
        Room {
            state: Mutex::new(State { talks: 0, measuring: false, measured: false, waiting: 0, asked: 0, stopped: 0 }),
            news: Condvar::new(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn change(&self, with: impl FnOnce(&mut State)) {
        with(&mut self.state());
        self.news.notify_all();
    }

    /// Room for a talk's models, once what is measured is out of the way; theirs till the answer is dropped.
    pub fn talk(&'static self) -> Place {
        let state = self.state();
        let mut state = self.news.wait_while(state, |s| s.measured).unwrap_or_else(|p| p.into_inner());
        state.talks += 1;
        Place(self)
    }

    /// Returns after [most], or as soon as 测速 wants the kept models' room.
    pub fn kept(&self, most: Duration) {
        drop(self.news.wait_timeout_while(self.state(), most, |s| s.waiting == 0));
    }

    /// One measurement asked for: its turn comes at [Measuring::enter].
    pub fn measure(&'static self) -> Measuring {
        let mut number = 0;
        self.change(|s| {
            s.asked += 1;
            s.waiting += 1;
            number = s.asked;
        });
        Measuring { room: self, number, within: false }
    }

    /// Every measurement asked for so far is to end soon.
    pub fn stop_measuring(&self) {
        self.change(|s| s.stopped = s.asked);
    }
}

impl Default for Room {
    fn default() -> Self {
        Room::new()
    }
}

/// A talk's models' place, to be dropped after them.
pub struct Place(&'static Room);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.change(|s| s.talks -= 1);
    }
}

pub struct Measuring {
    room: &'static Room,
    number: u64,
    within: bool,
}

impl Measuring {
    /// Waits for the models of others to be gone; false: stopped meanwhile.
    pub fn enter(&mut self) -> bool {
        let number = self.number;
        let state = self.room.state();
        let busy = |s: &mut State| s.stopped < number && (s.talks > 0 || s.measuring);
        let mut state = self.room.news.wait_while(state, busy).unwrap_or_else(|p| p.into_inner());
        self.within = state.stopped < number;
        state.measuring |= self.within;
        state.measured |= self.within;
        self.within
    }

    pub fn stopped(&self) -> bool {
        self.room.state().stopped >= self.number
    }

    /// Its models are dropped: a talk's may come in beside what is measured without them.
    pub fn models_gone(&self) {
        self.room.change(|s| s.measured &= !self.within);
    }

    /// [work], cut short by [abort] once [most] has passed or the measurement is stopped; none, and no work done, where
    /// nothing could cut it.
    pub fn bounded<R>(
        &self,
        most: Duration,
        abort: Arc<dyn Fn() + Send + Sync>,
        work: impl FnOnce() -> R,
    ) -> Option<R> {
        let done = AtomicBool::new(false);
        // however [work] ends: the scope would wait the rest of [most] for a watch no one calls off
        struct Over<'a>(&'a Room, &'a AtomicBool);
        impl Drop for Over<'_> {
            fn drop(&mut self) {
                self.0.change(|_| self.1.store(true, Ordering::Relaxed));
            }
        }
        let end = Instant::now() + most;
        std::thread::scope(|s| {
            let watched = std::thread::Builder::new().name("voice-speed-end".into()).spawn_scoped(s, || {
                let on = |s: &mut State| s.stopped < self.number && !done.load(Ordering::Relaxed);
                let left = end.saturating_duration_since(Instant::now());
                drop(self.room.news.wait_timeout_while(self.room.state(), left, on));
                if !done.load(Ordering::Relaxed) {
                    abort();
                }
            });
            if let Err(e) = watched {
                crate::voice_log(&format!("speed: no watch over it: {e}"));
                return None;
            }
            let _over = Over(self.room, &done);
            Some(work())
        })
    }
}

impl Drop for Measuring {
    fn drop(&mut self) {
        self.room.change(|s| {
            s.waiting -= 1;
            s.measuring &= !self.within;
            s.measured &= !self.within;
        });
    }
}

/// Why a measurement gave no numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unmeasured {
    /// By [Room::stop_measuring].
    Stopped,
    NoPack,
    Load,
    Recognition,
}

impl Unmeasured {
    /// For the voice settings page; what the libraries said goes to the log.
    pub fn said(self) -> &'static str {
        match self {
            Unmeasured::Stopped => "测速停了",
            Unmeasured::NoPack => "语音包现在用不了",
            Unmeasured::Load => "语音模型载入失败",
            Unmeasured::Recognition => "语音识别出错",
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    pub(crate) fn room() -> &'static Room {
        Box::leak(Box::default())
    }

    const SOON: Duration = Duration::from_millis(50);
    const LONG: Duration = Duration::from_secs(20);

    #[test]
    fn a_measurement_waits_for_the_talks_models_to_be_gone() {
        let room = room();
        let place = room.talk();
        let mut m = room.measure();
        let entered = std::thread::spawn(move || m.enter());
        std::thread::sleep(SOON);
        assert!(!entered.is_finished());
        drop(place);
        assert!(entered.join().unwrap());
    }

    // @Uat("VO-93")
    #[test]
    fn a_talk_comes_in_once_the_measured_models_are_gone_and_another_measurement_only_after_it() {
        let room = room();
        let (mut m, mut next) = (room.measure(), room.measure());
        assert!(m.enter());
        let talk = std::thread::spawn(move || room.talk());
        std::thread::sleep(SOON);
        assert!(!talk.is_finished());
        m.models_gone();
        drop(talk.join().unwrap());
        let entered = std::thread::spawn(move || next.enter());
        std::thread::sleep(SOON);
        assert!(!entered.is_finished());
        drop(m);
        assert!(entered.join().unwrap());
    }

    // @Uat("VO-94")
    #[test]
    fn one_measurement_at_a_time() {
        let room = room();
        let (mut first, mut second) = (room.measure(), room.measure());
        assert!(first.enter());
        let entered = std::thread::spawn(move || second.enter());
        std::thread::sleep(SOON);
        assert!(!entered.is_finished());
        drop(first);
        assert!(entered.join().unwrap());
    }

    // @Uat("VO-93")
    #[test]
    fn a_talk_stops_those_asked_and_comes_in_once_the_running_one_is_out() {
        let room = room();
        let (mut first, mut second) = (room.measure(), room.measure());
        assert!(first.enter());
        room.stop_measuring();
        assert!(first.stopped());
        let place = std::thread::spawn(|| room.talk());
        std::thread::sleep(SOON);
        assert!(!place.is_finished());
        // nor does the one waiting come in before the talk
        drop(first);
        assert!(!second.enter());
        drop(place.join().unwrap());
        assert!(room.measure().enter(), "one asked for after the stop is not stopped");
    }

    #[test]
    fn kept_models_go_when_a_measurement_asks() {
        let room = room();
        let from = Instant::now();
        room.kept(SOON);
        assert!(from.elapsed() >= SOON);
        let kept = std::thread::spawn(|| room.kept(LONG));
        let _m = room.measure();
        kept.join().unwrap();
        assert!(from.elapsed() < LONG / 2);
    }

    // a recognition that only an abort ends, as one on a phone that has no core for its helpers
    fn stuck(m: &Measuring, most: Duration) -> usize {
        let aborts = Arc::new(AtomicUsize::new(0));
        let a = aborts.clone();
        m.bounded(most, Arc::new(move || _ = a.fetch_add(1, Ordering::SeqCst)), || {
            while aborts.load(Ordering::SeqCst) == 0 {
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        aborts.load(Ordering::SeqCst)
    }

    // @Uat("VO-92")
    #[test]
    fn a_recognition_is_cut_short_at_its_time_or_by_a_stop() {
        let room = room();
        let mut m = room.measure();
        assert!(m.enter());
        assert_eq!(1, stuck(&m, SOON));
        assert!(!m.stopped());
        let stop = std::thread::spawn(|| {
            std::thread::sleep(SOON);
            room.stop_measuring();
        });
        let from = Instant::now();
        assert_eq!(1, stuck(&m, LONG));
        assert!(from.elapsed() < LONG / 2 && m.stopped());
        stop.join().unwrap();
    }

    #[test]
    fn one_done_in_time_is_not_aborted_and_not_waited_for() {
        let room = room();
        let mut m = room.measure();
        assert!(m.enter());
        let from = Instant::now();
        assert_eq!(Some(7), m.bounded(LONG, Arc::new(|| panic!("aborted")), || 7));
        assert!(from.elapsed() < LONG / 2);
    }

    #[test]
    fn one_that_panics_is_not_waited_for() {
        let room = room();
        let mut m = room.measure();
        assert!(m.enter());
        let from = Instant::now();
        let work = std::panic::AssertUnwindSafe(|| m.bounded(LONG, Arc::new(|| {}), || panic!("the recognizer's")));
        assert!(std::panic::catch_unwind(work).is_err());
        assert!(from.elapsed() < LONG / 2);
    }
}

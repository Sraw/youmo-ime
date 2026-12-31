//! The caller's side: one call at a time, each with a deadline. The first that fails opens the breaker: that key and
//! every one after it is the program's, without waiting again, until a connection made in the background is up. Keys
//! typed meanwhile are never kept, so none is typed twice.

use crate::PROTO;
use crate::message::{Answer, Envelope, Reply, Request};

/// Waits as long as it takes.
pub const FOREVER: u64 = u64::MAX;
/// How long a key may wait for its answer from an engine that keeps up: a miss leaves the rest of the word as letters, so
/// one held up for a moment is waited for.
pub const FIRST_MS: u64 = 400;
/// How long just after a miss, until an answer comes in time: one that hangs holds up few keys, and those briefly.
pub const CALL_MS: u64 = 150;
// no longer than this after the miss, or an engine that always takes more than CALL_MS would never be heard again
const SHORT_FOR_MS: u64 = 1_000;
// a wait that ran out may end a tick of the clock early
const TICK_MS: u64 = 20;
/// How long the greeting may take: in the background, over an engine maybe still opening.
pub const HELLO_MS: u64 = 5_000;
// between dials that failed; only a key or a focus change starts one
const REDIAL_MS: u64 = 500;
const REDIAL_MOST_MS: u64 = 30_000;
// for one that greets and does not answer in time: held up and not gone, it may be back any moment, and what is typed
// until then stays letters
const HELD_MOST_MS: u64 = 4_000;
// an engine of an older protocol ends within seconds of its file being replaced, and the next one is this shell's
const REFUSED_MS: u64 = 1_000;
// answers in time that show an engine keeps up again
const STEADY: u32 = 8;

/// An open connection. A failure or a timeout is None, and the connection is then dropped.
pub trait Pipe {
    fn send(&mut self, frame: &[u8], wait_ms: u64) -> Option<()>;
    /// One frame's bytes after its length.
    fn receive(&mut self, wait_ms: u64) -> Option<Vec<u8>>;
}

/// What the platform gives a [Link].
pub trait Ports {
    type Pipe: Pipe;
    /// Milliseconds on a clock every process of the machine reads the same.
    fn now_ms(&self) -> u64;
    /// Starts connecting in the background: the pipe, the engine started if it is not there, [hello] with `seq`.
    fn dial(&mut self, seq: u64);
    /// The dial's outcome once, when there is one; `Some(None)`: it failed.
    fn dialled(&mut self) -> Option<Option<(Self::Pipe, Welcome)>>;
    /// Whether the last dial that failed was refused for its protocol ([greet]), where the platform's engine leaves on its
    /// own once it was replaced.
    fn refused(&self) -> bool {
        false
    }
    /// Between two askings of one key ([crate::message::VoiceAsk::end]).
    fn pause(&self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
    /// How long a key of an engine that keeps up may wait: more than [FIRST_MS] only where a test's own engine may be
    /// held up by the machine for longer.
    fn first_ms(&self) -> u64 {
        FIRST_MS
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Welcome {
    pub version: String,
    pub chinese: bool,
    pub notes: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused;

/// Greets the engine over a new connection; None where it does not answer or does not speak this version.
pub fn hello(pipe: &mut impl Pipe, client: u64, seq: u64, version: &str) -> Option<Welcome> {
    greet(pipe, client, seq, version)?.ok()
}

/// As [hello], telling an engine of another protocol from one that does not answer.
pub fn greet(pipe: &mut impl Pipe, client: u64, seq: u64, version: &str) -> Option<Result<Welcome, Refused>> {
    let request = Request::Hello { proto: PROTO, client, version: version.to_owned() };
    pipe.send(&Envelope { seq, expires_ms: u64::MAX, request }.frame(), HELLO_MS)?;
    match Reply::read(&pipe.receive(HELLO_MS)?)? {
        Reply { seq: s, answer: Answer::Welcome { version, chinese, notes, .. }, .. } if s == seq => {
            Some(Ok(Welcome { version, chinese, notes }))
        }
        Reply { seq: s, answer: Answer::Refused { .. }, .. } if s == seq => Some(Err(Refused)),
        _ => None,
    }
}

enum State<P> {
    Down,
    Dialling,
    Up(P),
}

pub struct Link<P: Ports> {
    pub ports: P,
    state: State<P::Pipe>,
    seq: u64,
    failed: u32,
    // calls given up since it last kept up, and the answers in time after the last of them
    given_up: u32,
    answered: u32,
    // when a call waited its first_ms for nothing, until an answer comes in time; a pipe that broke says nothing of the next
    // engine's pace
    missed_at: Option<u64>,
    redial_at: u64,
    welcome: Option<Welcome>,
}

/// From when a call is waited for, and how long: calls made in one [Wait] take no longer together.
#[derive(Clone, Copy)]
pub struct Wait {
    since: u64,
    most: u64,
}

impl<P: Ports> Link<P> {
    /// Dials at once.
    pub fn new(ports: P) -> Link<P> {
        let mut link = Link {
            ports,
            state: State::Down,
            seq: 0,
            failed: 0,
            given_up: 0,
            answered: 0,
            missed_at: None,
            redial_at: 0,
            welcome: None,
        };
        link.settle();
        link
    }

    /// Takes a dial that ended, or starts one that is due. The greeting of a connection just made, once: the engine
    /// knows nothing of this client's fields then.
    pub fn settle(&mut self) -> Option<Welcome> {
        if matches!(self.state, State::Dialling)
            && let Some(outcome) = self.ports.dialled()
        {
            match outcome {
                Some((pipe, welcome)) => {
                    self.state = State::Up(pipe);
                    self.failed = 0;
                    self.welcome = Some(welcome);
                }
                None if self.ports.refused() => {
                    self.state = State::Down;
                    self.redial_at = self.ports.now_ms() + REFUSED_MS;
                }
                None => {
                    self.wait(self.failed, REDIAL_MOST_MS);
                    self.failed += 1;
                }
            }
        }
        if matches!(self.state, State::Down) && self.ports.now_ms() >= self.redial_at {
            self.dial();
        }
        self.welcome.take()
    }

    pub fn is_up(&self) -> bool {
        matches!(self.state, State::Up(_))
    }

    /// The engine's answer, within [Ports::first_ms], or [CALL_MS] just after a miss; None: the key is the program's, and so are
    /// the ones after it until [Link::settle] has a connection again. Not for what is not answered ([Link::tell]).
    pub fn call(&mut self, request: Request) -> Option<Reply> {
        let wait = self.wait_from_now();
        self.call_in(request, wait)
    }

    pub fn wait_from_now(&self) -> Wait {
        Wait { since: self.ports.now_ms(), most: self.waits() }
    }

    /// Whether one more call in `wait` can be expected to be answered: a miss would cost the connection.
    pub fn has_time(&self, wait: Wait) -> bool {
        let took = self.ports.now_ms().saturating_sub(wait.since);
        wait.most.saturating_sub(took) >= took.max(CALL_MS)
    }

    /// As [Link::call], for one of several asked at once.
    pub fn call_in(&mut self, request: Request, Wait { since, most }: Wait) -> Option<Reply> {
        debug_assert!(request.answered());
        let State::Up(pipe) = &mut self.state else { return None };
        self.seq += 1;
        let e = Envelope { seq: self.seq, expires_ms: since + most, request };
        let answer = exchange(pipe, &self.ports, e);
        self.waited(since, most, answer.is_some());
        if answer.is_none() {
            self.trip();
        } else if self.given_up > 0 {
            self.answered += 1;
            if self.answered >= STEADY {
                self.given_up = 0;
            }
        }
        answer
    }

    /// Says what is not answered.
    pub fn tell(&mut self, request: Request) {
        debug_assert!(!request.answered());
        let (since, most) = (self.ports.now_ms(), self.waits());
        let State::Up(pipe) = &mut self.state else { return };
        self.seq += 1;
        if pipe.send(&Envelope { seq: self.seq, expires_ms: u64::MAX, request }.frame(), most).is_none() {
            self.waited(since, most, false);
            self.trip();
        }
    }

    fn waits(&self) -> u64 {
        match self.missed_at {
            Some(at) if self.ports.now_ms().saturating_sub(at) < SHORT_FOR_MS => CALL_MS,
            _ => self.ports.first_ms(),
        }
    }

    fn waited(&mut self, since: u64, most: u64, answered: bool) {
        let now = self.ports.now_ms();
        if answered {
            self.missed_at = None;
        } else if most == self.ports.first_ms() && now.saturating_sub(since) + TICK_MS >= most {
            self.missed_at = Some(now);
        }
    }

    // The pipe goes with it, so an answer still on its way has nowhere to arrive. An engine that greets at once and then
    // keeps no deadline would hold up a key with every dial, so only the first of a run is dialled again at once.
    fn trip(&mut self) {
        self.answered = 0;
        match self.given_up {
            0 => self.dial(),
            n => self.wait(n - 1, HELD_MOST_MS),
        }
        self.given_up = self.given_up.saturating_add(1);
    }

    fn wait(&mut self, times: u32, most: u64) {
        self.state = State::Down;
        let wait = REDIAL_MS.saturating_mul(1 << times.min(16)).min(most);
        self.redial_at = self.ports.now_ms() + wait;
    }

    fn dial(&mut self) {
        self.state = State::Dialling;
        self.ports.dial(self.seq);
    }
}

fn exchange<P: Ports>(pipe: &mut P::Pipe, ports: &P, e: Envelope) -> Option<Reply> {
    let left = || e.expires_ms.checked_sub(ports.now_ms()).filter(|&ms| ms > 0);
    pipe.send(&e.frame(), left()?)?;
    loop {
        let reply = Reply::read(&pipe.receive(left()?)?)?;
        match reply.seq.cmp(&e.seq) {
            std::cmp::Ordering::Equal => return Some(reply),
            // an answer nobody waits for any more
            std::cmp::Ordering::Less => {}
            std::cmp::Ordering::Greater => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::Key;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    // an engine as the pipe has it: what it was sent, and what it does with the next calls
    #[derive(Default)]
    struct World {
        now: u64,
        sent: Vec<Envelope>,
        // per answered request: the answers' seqs relative to it, and how long they take; gone: never
        script: VecDeque<Act>,
        dials: Vec<u64>,
        dialled: VecDeque<bool>,
        refuses: bool,
        first: Option<u64>,
    }

    #[derive(Clone)]
    enum Act {
        Late(u64),
        Never,
        Broken,
        After(i64),
    }

    type Shared = Rc<RefCell<World>>;

    struct FakePipe(Shared, VecDeque<(u64, Vec<u8>)>);

    impl Pipe for FakePipe {
        fn send(&mut self, frame: &[u8], _: u64) -> Option<()> {
            let e = Envelope::read(&frame[4..]).unwrap();
            let mut w = self.0.borrow_mut();
            w.sent.push(e.clone());
            if !e.request.answered() {
                return Some(());
            }
            let reply = |seq: u64| Reply { seq, engine_us: 1, answer: Answer::Would(true) }.frame()[4..].to_vec();
            match w.script.pop_front().unwrap_or(Act::Late(0)) {
                Act::Late(ms) => self.1.push_back((w.now + ms, reply(e.seq))),
                Act::Never => {}
                Act::Broken => return None,
                Act::After(by) => {
                    self.1.push_back((w.now, reply(e.seq.saturating_add_signed(by))));
                    self.1.push_back((w.now, reply(e.seq)));
                }
            }
            Some(())
        }

        fn receive(&mut self, wait: u64) -> Option<Vec<u8>> {
            let mut w = self.0.borrow_mut();
            match self.1.front() {
                Some((at, _)) if *at <= w.now + wait => {
                    w.now = w.now.max(*at);
                    self.1.pop_front().map(|r| r.1)
                }
                _ => {
                    w.now += wait;
                    None
                }
            }
        }
    }

    struct FakePorts(Shared);

    impl Ports for FakePorts {
        type Pipe = FakePipe;
        fn now_ms(&self) -> u64 {
            self.0.borrow().now
        }
        fn dial(&mut self, seq: u64) {
            self.0.borrow_mut().dials.push(seq);
        }
        fn dialled(&mut self) -> Option<Option<(FakePipe, Welcome)>> {
            let up = self.0.borrow_mut().dialled.pop_front()?;
            let welcome = Welcome { version: "0".into(), chinese: true, notes: false };
            Some(up.then(|| (FakePipe(self.0.clone(), VecDeque::new()), welcome)))
        }
        fn refused(&self) -> bool {
            self.0.borrow().refuses
        }
        fn first_ms(&self) -> u64 {
            self.0.borrow().first.unwrap_or(FIRST_MS)
        }
    }

    fn would(sym: i32) -> Request {
        Request::WouldTake { context: 1, key: Key { sym, ..Key::default() } }
    }

    fn up() -> (Shared, Link<FakePorts>) {
        let world = Shared::default();
        let mut link = Link::new(FakePorts(world.clone()));
        world.borrow_mut().dialled.push_back(true);
        assert!(link.settle().is_some());
        assert!(link.settle().is_none(), "told once");
        (world, link)
    }

    fn syms(w: &Shared) -> Vec<i32> {
        let sent = &w.borrow().sent;
        sent.iter()
            .filter_map(|e| if let Request::WouldTake { key, .. } = e.request { Some(key.sym) } else { None })
            .collect()
    }

    #[test]
    fn a_call_is_answered_and_numbers_only_go_up() {
        let (w, mut link) = up();
        for sym in 1..4 {
            assert_eq!(link.call(would(sym)).unwrap().answer, Answer::Would(true));
        }
        link.tell(Request::Note("x".into()));
        assert_eq!(w.borrow().sent.iter().map(|e| e.seq).collect::<Vec<_>>(), [1, 2, 3, 4]);
    }

    #[test]
    fn a_call_waits_no_longer_than_its_deadline_and_the_keys_after_it_do_not_wait() {
        let (w, mut link) = up();
        w.borrow_mut().script.push_back(Act::Never);
        assert!(link.call(would(1)).is_none());
        assert_eq!(w.borrow().now, FIRST_MS);
        for sym in 2..50 {
            link.settle();
            assert!(link.call(would(sym)).is_none());
        }
        assert_eq!(w.borrow().now, FIRST_MS, "nothing waited");
        assert_eq!(w.borrow().dials.len(), 2, "the first, and one since");
    }

    #[test]
    fn keys_typed_while_the_breaker_is_open_are_never_sent() {
        let (w, mut link) = up();
        link.call(would(1));
        w.borrow_mut().script.push_back(Act::Broken);
        assert!(link.call(would(2)).is_none());
        for sym in 3..9 {
            link.settle();
            assert!(link.call(would(sym)).is_none());
        }
        w.borrow_mut().dialled.push_back(true);
        assert!(link.settle().is_some(), "greeted anew: the caller tells its field again");
        assert!(link.call(would(9)).is_some());
        assert_eq!(syms(&w), [1, 2, 9]);
    }

    #[test]
    fn the_greeting_after_a_break_is_past_every_key_given_up() {
        let (w, mut link) = up();
        w.borrow_mut().script.push_back(Act::Never);
        link.call(would(1));
        let given_up = w.borrow().sent.last().unwrap().seq;
        assert_eq!(*w.borrow().dials.last().unwrap(), given_up);
        w.borrow_mut().dialled.push_back(true);
        link.settle();
        link.call(would(2));
        assert!(w.borrow().sent.last().unwrap().seq > given_up);
    }

    #[test]
    fn a_late_answer_is_dropped_and_one_from_the_future_breaks() {
        let (w, mut link) = up();
        w.borrow_mut().script.push_back(Act::After(-1));
        assert_eq!(link.call(would(1)).unwrap().seq, 1);
        w.borrow_mut().script.push_back(Act::After(1));
        assert!(link.call(would(2)).is_none());
        assert!(!link.is_up());
    }

    #[test]
    fn an_answer_in_time_is_taken_and_one_past_it_is_not() {
        let (w, mut link) = up();
        w.borrow_mut().script.extend([Act::Late(FIRST_MS), Act::Late(FIRST_MS + 1)]);
        assert!(link.call(would(1)).is_some());
        assert!(link.call(would(2)).is_none() && !link.is_up());
        let e = w.borrow().sent[0].clone();
        assert_eq!(e.expires_ms, FIRST_MS, "the engine is told when the key is given up");
    }

    #[test]
    fn another_call_in_the_same_wait_has_time_only_while_an_answer_can_be_expected() {
        for (took, has) in [(0, true), (200, true), (201, false), (400, false)] {
            let (w, mut link) = up();
            w.borrow_mut().script.push_back(Act::Late(took));
            let wait = link.wait_from_now();
            assert!(link.call_in(would(1), wait).is_some());
            assert_eq!(link.has_time(wait), has, "{took}");
        }
        // just after a miss there is a short wait, and none of it for more
        let (w, mut link) = up();
        w.borrow_mut().script.extend([Act::Never, Act::Late(1)]);
        w.borrow_mut().dialled.push_back(true);
        assert!(link.call(would(1)).is_none() && link.settle().is_some());
        let wait = link.wait_from_now();
        assert!(link.call_in(would(2), wait).is_some() && !link.has_time(wait));
    }

    #[test]
    fn a_platform_that_waits_longer_is_answered_later_and_after_a_miss_waits_as_briefly_as_any() {
        let (w, mut link) = up();
        w.borrow_mut().first = Some(5_000);
        w.borrow_mut().script.extend([Act::Late(5_000), Act::Never, Act::Late(CALL_MS + 1)]);
        assert!(link.call(would(1)).is_some());
        assert!(link.call(would(2)).is_none());
        assert_eq!(w.borrow().now, 10_000);
        w.borrow_mut().dialled.push_back(true);
        assert!(link.settle().is_some());
        assert!(link.call(would(3)).is_none());
        assert_eq!(w.borrow().now, 10_000 + CALL_MS, "just after a miss");
    }

    #[test]
    fn an_engine_that_greets_but_never_answers_in_time_holds_up_a_key_every_four_seconds_at_most() {
        let (w, mut link) = up();
        let (mut held_up, mut waited) = (Vec::new(), 0);
        // a key every 100 ms for two minutes, each dial greeted at once
        for sym in 0..1_200 {
            w.borrow_mut().dialled = VecDeque::from([true]);
            w.borrow_mut().script = VecDeque::from([Act::Never]);
            link.settle();
            let before = w.borrow().now;
            assert!(link.call(would(sym)).is_none());
            if w.borrow().now > before {
                held_up.push(before);
                waited += w.borrow().now - before;
            }
            w.borrow_mut().now += 100;
        }
        assert!(held_up.len() <= 33, "{held_up:?}");
        assert!(waited <= 33 * FIRST_MS, "{waited}");
        assert!(held_up.windows(2).skip(6).all(|w| w[1] - w[0] >= HELD_MOST_MS), "{held_up:?}");

        w.borrow_mut().now += REDIAL_MOST_MS;
        w.borrow_mut().script.clear();
        link.settle();
        w.borrow_mut().dialled = VecDeque::from([true]);
        assert!(link.settle().is_some());
        assert!((0..STEADY as i32).all(|sym| link.call(would(sym)).is_some()));
        let dials = w.borrow().dials.len();
        w.borrow_mut().script.push_back(Act::Never);
        link.call(would(1));
        assert_eq!(w.borrow().dials.len(), dials + 1, "kept up for a while, so dialled again at once");
    }

    #[test]
    fn an_engine_held_up_for_long_is_heard_within_about_four_seconds_of_answering_again() {
        for held in [2_000, 10_000, 30_000, 90_000] {
            let (w, mut link) = up();
            let start = w.borrow().now;
            let mut back = None;
            while back.is_none() {
                let answers = w.borrow().now - start >= held;
                w.borrow_mut().dialled = VecDeque::from([true]);
                w.borrow_mut().script = if answers { VecDeque::new() } else { VecDeque::from([Act::Never]) };
                link.settle();
                back = link.call(would(1)).map(|_| w.borrow().now - start);
                w.borrow_mut().now += 100;
                assert!(w.borrow().now - start < held + 60_000);
            }
            assert!(back.unwrap() <= held + HELD_MOST_MS + 600, "{held}: {back:?}");
        }
    }

    #[test]
    fn an_engine_now_and_then_late_on_a_busy_machine_answers_every_key() {
        for one_in in [3, 5, 7, 9, 20] {
            let (w, mut link) = up();
            busy(&w, &mut link, one_in);
            // and after it was held up longer than any key waits
            w.borrow_mut().script = VecDeque::from([Act::Never]);
            assert!(link.call(would(0)).is_none());
            w.borrow_mut().dialled = VecDeque::from([true]);
            assert!(link.settle().is_some());
            busy(&w, &mut link, one_in);
        }
    }

    // a minute's calls, one in so many answered after 200 ms: none is given up
    fn busy(w: &Shared, link: &mut Link<FakePorts>, one_in: i32) {
        for n in 1..=1_200 {
            w.borrow_mut().script = VecDeque::from([Act::Late(if n % one_in == 0 { 200 } else { 1 })]);
            link.settle();
            assert!(link.call(would(n)).is_some(), "{n}, one in {one_in}");
            w.borrow_mut().now += 50;
        }
    }

    #[test]
    fn a_pipe_that_broke_shortens_no_wait_for_the_engine_after_it() {
        let (w, mut link) = up();
        w.borrow_mut().script = VecDeque::from([Act::Broken, Act::Late(FIRST_MS - 10)]);
        assert!(link.call(would(1)).is_none());
        w.borrow_mut().dialled.push_back(true);
        assert!(link.settle().is_some(), "dialled at once");
        assert!(link.call(would(2)).is_some());
        w.borrow_mut().script = VecDeque::from([Act::Broken]);
        assert!(link.call(would(3)).is_none());
        assert_eq!(w.borrow().dials.len(), 2, "but dialled later once it breaks again");
    }

    // A minute's typing, three calls a key: the next key 120 ms after the last, or once that one's calls returned. The
    // calls, those not answered, and the longest from the first call of a run not answered to the next that is.
    fn typed(link: &mut Link<FakePorts>, w: &Shared, takes: &[u64]) -> (usize, usize, u64) {
        let (mut calls, mut lost, mut longest, mut lost_since) = (0, 0, 0, None);
        let end = w.borrow().now + 60_000;
        while w.borrow().now < end {
            let pressed = w.borrow().now;
            for _ in 0..3 {
                w.borrow_mut().dialled = VecDeque::from([true]);
                w.borrow_mut().script = VecDeque::from([Act::Late(takes[calls % takes.len()])]);
                link.settle();
                let before = w.borrow().now;
                calls += 1;
                if link.call(would(1)).is_some() {
                    longest = longest.max(lost_since.take().map_or(0, |since| before - since));
                } else {
                    lost += 1;
                    lost_since.get_or_insert(before);
                }
            }
            let now = w.borrow().now;
            w.borrow_mut().now = now.max(pressed + 120);
        }
        (calls, lost, longest.max(lost_since.map_or(0, |since| end - since)))
    }

    #[test]
    fn an_engine_slow_but_in_time_loses_no_call_and_after_a_miss_is_heard_again_within_two_seconds() {
        let mixed = [120, 280, 160, 240, 200, 130, 270];
        let mixed_slow_first = [280, 160, 240, 200, 270, 130, 120];
        for takes in [&[200][..], &[250], &[300], &[390], &mixed, &mixed_slow_first] {
            let (w, mut link) = up();
            let clean = typed(&mut link, &w, takes);
            assert_eq!(clean.1, 0, "{takes:?}");

            w.borrow_mut().script = VecDeque::from([Act::Never]);
            assert!(link.call(would(0)).is_none());
            let missed = typed(&mut link, &w, takes);
            assert!(missed.2 <= 2_200, "{takes:?}: {missed:?}");
            assert_eq!(typed(&mut link, &w, takes).1, 0, "{takes:?}: once heard, every call after it");

            let dials = w.borrow().dials.len();
            w.borrow_mut().script = VecDeque::from([Act::Never]);
            assert!(link.call(would(0)).is_none());
            assert_eq!(w.borrow().dials.len(), dials + 1, "{takes:?}: it kept up, so dialled again at once");
        }
    }

    #[test]
    fn an_engine_that_refuses_is_dialled_every_second_however_often_it_did() {
        let w = Shared::default();
        w.borrow_mut().refuses = true;
        let mut link = Link::new(FakePorts(w.clone()));
        for _ in 0..60_000 {
            w.borrow_mut().dialled.push_back(false);
            link.settle();
            w.borrow_mut().dialled.clear();
            w.borrow_mut().now += 1;
        }
        assert!((58..=60).contains(&w.borrow().dials.len()), "{}", w.borrow().dials.len());
    }

    #[test]
    fn failed_dials_are_tried_again_further_and_further_apart() {
        let w = Shared::default();
        let mut link = Link::new(FakePorts(w.clone()));
        let mut at = Vec::new();
        for _ in 0..200_000 {
            let before = w.borrow().dials.len();
            w.borrow_mut().dialled.push_back(false);
            link.settle();
            if w.borrow().dials.len() > before {
                at.push(w.borrow().now);
            }
            w.borrow_mut().dialled.clear();
            w.borrow_mut().now += 1;
        }
        let apart: Vec<u64> = at.windows(2).map(|p| p[1] - p[0]).collect();
        assert!(apart.windows(2).all(|p| p[0] <= p[1] + 1), "{apart:?}");
        assert!(apart[0] >= REDIAL_MS && *apart.last().unwrap() <= REDIAL_MOST_MS + 2, "{apart:?}");
    }

    #[test]
    fn a_greeting_needs_a_welcome_to_itself() {
        struct Says(Reply);
        impl Pipe for Says {
            fn send(&mut self, _: &[u8], _: u64) -> Option<()> {
                Some(())
            }
            fn receive(&mut self, _: u64) -> Option<Vec<u8>> {
                Some(self.0.frame()[4..].to_vec())
            }
        }
        let says = |seq, answer| hello(&mut Says(Reply { seq, engine_us: 0, answer }), 5, 3, "0.8.0");
        let welcome = Answer::Welcome { proto: PROTO, version: "1".into(), chinese: false, notes: true };
        assert_eq!(says(3, welcome.clone()), Some(Welcome { version: "1".into(), chinese: false, notes: true }));
        assert_eq!(says(2, welcome), None);
        assert_eq!(says(3, Answer::Refused { proto: 9 }), None);
    }
}

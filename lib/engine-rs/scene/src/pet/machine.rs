//! Kotlin `PetMachine`: which frame of which state a pet shows, from the kinds of key pressed and the time, which the
//! caller passes: no clock of its own. A state the pet lacks is never entered; one played through goes back to idle;
//! asleep after [SLEEP_MS] without a key. Lifted (dragged), it plays drag or holds its frame, keys and sleep ignored.
use super::{Name, Pet, Trigger, fps};

pub const NONE: i64 = -1;
pub const SLEEP_MS: i64 = 30_000;
pub const SLEEP_ROUNDS: i64 = 3;
const STATE_SHIFT: u32 = 8;
const FRAME_MASK: i32 = 0xFF;
const SECOND: i64 = 1000;
const IDLE: usize = 0;
const SLEEP: usize = 5;
const WAKE: usize = 6;
const DRAG: usize = 8;

/// What a state's sheet plays: its frames and whether it loops; nothing made per key or frame.
#[derive(Clone, Copy)]
struct Sheet {
    frames: i64,
    looped: bool,
}

pub struct PetMachine {
    sheets: Vec<Option<Sheet>>,
    fps: Vec<i64>,
    state: usize,
    start: i64,
    last: i64,
    shown: bool,
    // the same key again while it plays: one more round once this one ends, not a start over
    again: bool,
    // asleep, stopped on its last frame
    held: bool,
    // what a wake goes on to
    then: usize,
    frozen: i32,
    lifted: bool,
}

/// The state a [PetMachine::frame] shows; None for what no frame is ([NONE] passed in by slip), where Kotlin throws.
pub fn state_of(frame: i32) -> Option<Name> {
    Name::ALL.get((frame as u32 >> STATE_SHIFT) as usize).copied()
}

pub fn frame_of(frame: i32) -> i32 {
    frame & FRAME_MASK
}

fn index(name: Name) -> usize {
    Name::ALL.iter().position(|n| *n == name).unwrap_or(IDLE)
}

impl PetMachine {
    /// None for a pet without idle (Kotlin's `require` throws).
    pub fn new(pet: &Pet) -> Option<PetMachine> {
        let states: Vec<Option<&super::PetState>> =
            Name::ALL.iter().map(|n| pet.states.iter().find(|(m, _)| m == n).map(|(_, s)| s)).collect();
        states[IDLE]?;
        let sheets =
            states.iter().map(|s| s.map(|s| Sheet { frames: i64::from(s.frames), looped: s.looped })).collect();
        let fps = Name::ALL.iter().zip(&states).map(|(n, s)| s.map_or(1, |s| i64::from(s.fps.min(fps(*n))))).collect();
        Some(PetMachine {
            sheets,
            fps,
            state: IDLE,
            start: 0,
            last: 0,
            shown: false,
            again: false,
            held: false,
            then: IDLE,
            frozen: 0,
            lifted: false,
        })
    }

    pub fn current(&self) -> Name {
        Name::ALL[self.state]
    }

    /// Shown anew: idle from its first frame, asleep [SLEEP_MS] on.
    pub fn shown(&mut self, now_ms: i64) {
        self.shown = true;
        self.last = now_ms;
        self.enter(IDLE, now_ms);
    }

    /// The theme maker's: [name] from its first frame, any state the pet has, as one key of its own would play it.
    pub fn play(&mut self, name: Name, now_ms: i64) {
        self.shown(now_ms);
        if self.has(index(name)) {
            self.enter(index(name), now_ms);
            self.then = IDLE;
        }
    }

    /// Hidden: stopped where it is, no time kept.
    pub fn hidden(&mut self) {
        self.shown = false;
    }

    /// Picked up to be dragged: drag where the pet has it, else the frame it shows held.
    pub fn lift(&mut self, now_ms: i64) {
        if !self.shown || self.lifted {
            return;
        }
        self.frame(now_ms);
        self.lifted = true;
        if self.has(DRAG) {
            self.enter(DRAG, now_ms);
        }
    }

    /// Put down: idle from its first frame, asleep [SLEEP_MS] on.
    pub fn drop(&mut self, now_ms: i64) {
        if !self.lifted {
            return;
        }
        self.lifted = false;
        if self.shown {
            self.shown(now_ms);
        }
    }

    pub fn on(&mut self, trigger: Trigger, now_ms: i64) {
        if !self.shown || self.lifted {
            return;
        }
        self.advance(now_ms);
        self.last = now_ms;
        let target = Some(index(trigger.state())).filter(|&t| self.has(t));
        if self.state == SLEEP && self.has(WAKE) {
            self.enter(WAKE, now_ms);
            self.then = target.unwrap_or(IDLE);
        } else if self.state == WAKE {
            if let Some(t) = target {
                self.then = t;
            }
        } else if self.state == SLEEP {
            self.enter(target.unwrap_or(IDLE), now_ms);
        } else if let Some(t) = target {
            if t == self.state {
                self.again = true;
            } else {
                self.enter(t, now_ms);
            }
        }
    }

    /// The state's index times 256 plus the frame's, as [state_of] and [frame_of] read it.
    pub fn frame(&mut self, now_ms: i64) -> i32 {
        if !self.shown || self.lifted && self.state != DRAG {
            return self.frozen;
        }
        self.advance(now_ms);
        let s = self.sheet();
        let frames = s.frames;
        let k = self.elapsed(now_ms) * self.fps[self.state] / SECOND;
        // a drag not looping stays on its last frame till the pet is put down
        let drag_over = self.lifted && !s.looped && k >= frames;
        let f = if self.held || drag_over { frames - 1 } else { k % frames };
        self.frozen = ((self.state as i32) << STATE_SHIFT) | f as i32;
        self.frozen
    }

    /// When the frame next changes or the pet falls asleep, whichever is sooner; [NONE] where neither will.
    pub fn next_frame_at_ms(&mut self, now_ms: i64) -> i64 {
        if !self.shown || self.lifted && self.state != DRAG {
            return NONE;
        }
        self.advance(now_ms);
        let s = self.sheet();
        let k = self.elapsed(now_ms) * self.fps[self.state] / SECOND;
        let over = self.lifted && !s.looped && k >= s.frames - 1;
        let turns = !self.held && !over && (s.frames > 1 || self.end() != i64::MAX);
        let frame = if turns { self.boundary(k + 1) } else { i64::MAX };
        let sleep = self.sleep_at();
        let next = frame.min(sleep);
        if next == i64::MAX { NONE } else { next }
    }

    fn sheet(&self) -> Sheet {
        self.sheets[self.state].expect("a state entered is one the pet has")
    }

    fn has(&self, i: usize) -> bool {
        self.sheets[i].is_some()
    }

    fn sleep_at(&self) -> i64 {
        if self.has(SLEEP) && self.state != SLEEP && !self.lifted { self.last + SLEEP_MS } else { i64::MAX }
    }

    fn elapsed(&self, now_ms: i64) -> i64 {
        (now_ms - self.start).max(0)
    }

    // where frame [k] begins: frame(now) reads floor(elapsed × fps / 1000), so this is its least time
    fn boundary(&self, k: i64) -> i64 {
        let fps = self.fps[self.state];
        self.start + (k * SECOND + fps - 1) / fps
    }

    fn enter(&mut self, s: usize, at: i64) {
        self.state = s;
        self.start = at;
        self.again = false;
        self.held = false;
    }

    // when the state's playing ends; idle and a looping one's never
    fn end(&self) -> i64 {
        let s = self.sheet();
        let rounds = if self.held || self.state == IDLE || self.lifted {
            return i64::MAX;
        } else if self.state == SLEEP {
            if s.looped { SLEEP_ROUNDS } else { 1 }
        } else if self.state == WAKE || !s.looped {
            1
        } else {
            return i64::MAX;
        };
        self.boundary(s.frames * rounds)
    }

    fn advance(&mut self, now_ms: i64) {
        loop {
            let end = self.end();
            let sleep_at = self.sleep_at();
            if sleep_at <= now_ms && sleep_at <= end {
                self.enter(SLEEP, sleep_at);
                continue;
            }
            if end > now_ms {
                return;
            }
            if self.state == SLEEP {
                self.held = true;
            } else if self.again {
                self.start = end;
                self.again = false;
            } else if self.state == WAKE {
                self.enter(self.then, end);
            } else {
                self.enter(IDLE, end);
            }
        }
    }
}

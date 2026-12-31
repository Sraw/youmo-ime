//! When the microphone closes whatever else happens: no microphone stays on with nobody there. The process that has it
//! open counts for itself, so that a program, a text service or an engine that hangs closes it too.

/// Nobody asked for the words this long: the program hangs, its field is gone, the screen is locked, the line is cut.
pub const ASKED_MS: u64 = 1_000;
/// Nothing new was heard this long, as on the phones.
pub const QUIET_MS: u64 = 60_000;
/// The longest talk: with a television on it is never quiet.
pub const LONGEST_MS: u64 = 600_000;
/// The key is up this long: the last word was recorded, had what recognizes said so or not.
pub const LIFTED_MS: u64 = 1_000;
/// An open microphone gave no sound at all this long: it was unplugged, or the system stopped it.
pub const GONE_MS: u64 = 2_000;
/// The same before its first sound: a Bluetooth headset takes a while to change over to its microphone.
pub const FIRST_MS: u64 = 5_000;
/// Between two looks: longer apart, the computer slept, or its clock was set.
pub const SLEPT_MS: u64 = 3_000;

/// How long a talk may be, in ms: [QUIET_MS] and [LONGEST_MS] but in tests.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub quiet: u64,
    pub longest: u64,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { quiet: QUIET_MS, longest: LONGEST_MS }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Close {
    Unasked,
    Lifted,
    Quiet,
    Long,
    Slept,
    Gone,
}

/// Of one talk, from the microphone's opening. The clock goes on while the computer sleeps.
#[derive(Clone, Debug)]
pub struct Guard {
    began: u64,
    asked: u64,
    heard: u64,
    looked: u64,
    lifted: Option<u64>,
    // the microphone is gone then, once it is open
    gone: Option<u64>,
    // the words last heard
    tail: String,
    limits: Limits,
}

impl Guard {
    pub fn new(now_ms: u64, limits: Limits) -> Guard {
        Guard {
            began: now_ms,
            asked: now_ms,
            heard: now_ms,
            looked: now_ms,
            lifted: None,
            gone: None,
            tail: String::new(),
            limits,
        }
    }

    pub fn asked(&mut self, now_ms: u64) {
        self.asked = now_ms;
    }

    pub fn lifted(&mut self, now_ms: u64) {
        self.lifted.get_or_insert(now_ms);
    }

    /// The microphone is open, and may have given sound already.
    pub fn open(&mut self, now_ms: u64) {
        self.gone.get_or_insert(now_ms + FIRST_MS);
    }

    /// It gave sound, silence too.
    pub fn sound(&mut self, now_ms: u64) {
        self.gone = Some(now_ms + GONE_MS);
    }

    /// The words not typed yet; told again at every step of what recognizes, the same ones are nothing new.
    pub fn heard(&mut self, now_ms: u64, tail: &str) {
        if self.tail != tail {
            self.heard = now_ms;
            tail.clone_into(&mut self.tail);
        }
    }

    /// Whether it closes now; looked at several times a second.
    pub fn look(&mut self, now_ms: u64) -> Option<Close> {
        let since = |then: u64| now_ms.saturating_sub(then);
        // set back, it would count none of the times below
        let slept = since(self.looked) >= SLEPT_MS || now_ms < self.looked;
        self.looked = now_ms;
        // first: all the others have run out too, with a night between
        if slept {
            Some(Close::Slept)
        } else if since(self.asked) >= ASKED_MS {
            Some(Close::Unasked)
        } else if self.lifted.is_some_and(|l| since(l) >= LIFTED_MS) {
            Some(Close::Lifted)
        } else if self.gone.is_some_and(|g| now_ms >= g) {
            Some(Close::Gone)
        } else if since(self.heard) >= self.limits.quiet {
            Some(Close::Quiet)
        } else if since(self.began) >= self.limits.longest {
            Some(Close::Long)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // looked at every 100 ms; `asks` and `hears` say whether it was asked, or something heard, then
    fn closes(asks: impl Fn(u64) -> bool, hears: impl Fn(u64) -> bool) -> (u64, Close) {
        let mut guard = Guard::new(0, Limits::default());
        for now in (100..=2 * LONGEST_MS).step_by(100) {
            if asks(now) {
                guard.asked(now);
            }
            if hears(now) {
                guard.heard(now, &now.to_string());
            }
            if let Some(why) = guard.look(now) {
                return (now, why);
            }
        }
        panic!("the microphone never closed")
    }

    #[test]
    fn a_second_with_nobody_asking_closes_it_however_much_is_heard() {
        assert_eq!(closes(|t| t <= 5_000, |_| true), (6_000, Close::Unasked));
    }

    #[test]
    fn it_closes_a_little_after_the_lift_whatever_recognizes_does() {
        let mut guard = Guard::new(0, Limits::default());
        guard.lifted(500);
        guard.lifted(1_400);
        guard.asked(1_400);
        assert_eq!(guard.look(1_499), None);
        assert_eq!(guard.look(1_500), Some(Close::Lifted));
    }

    #[test]
    fn one_that_gives_no_sound_any_more_is_gone_and_one_not_open_yet_is_waited_for() {
        let mut guard = Guard::new(0, Limits::default());
        let mut look = |now, told: Option<fn(&mut Guard, u64)>| {
            guard.asked(now);
            told.into_iter().for_each(|told| told(&mut guard, now));
            guard.look(now)
        };
        assert_eq!(look(2_500, None), None);
        assert_eq!(look(5_000, Some(Guard::open)), None);
        assert_eq!(look(7_400, None), None);
        assert_eq!(look(9_900, Some(Guard::sound)), None);
        // told of late
        assert_eq!(look(9_950, Some(Guard::open)), None);
        assert_eq!(look(11_899, None), None);
        assert_eq!(look(11_900, None), Some(Close::Gone));

        let mut guard = Guard::new(0, Limits::default());
        guard.open(100);
        for now in (0..5_100).step_by(500) {
            guard.asked(now);
            assert_eq!(guard.look(now), None, "{now}");
        }
        guard.asked(5_100);
        assert_eq!(guard.look(5_100), Some(Close::Gone));
    }

    #[test]
    fn a_quiet_minute_closes_it() {
        assert_eq!(closes(|_| true, |t| t <= 7_000), (67_000, Close::Quiet));
    }

    #[test]
    fn the_same_words_again_are_quiet() {
        let mut guard = Guard::new(0, Limits::default());
        let mut look = |now, tail| {
            guard.asked(now);
            guard.heard(now, tail);
            guard.look(now)
        };
        assert!((1..=50).all(|s| look(s * 1_000, "好").is_none()));
        assert!((51..=110).all(|s| look(s * 1_000, "好的").is_none()));
        assert_eq!(look(111_000, "好的"), Some(Close::Quiet));
    }

    #[test]
    fn a_talk_that_is_never_quiet_ends_after_ten_minutes() {
        assert_eq!(closes(|_| true, |_| true), (LONGEST_MS, Close::Long));
    }

    #[test]
    fn a_clock_set_back_closes_it() {
        let mut guard = Guard::new(5_000_000, Limits::default());
        assert_eq!(guard.look(5_000_100), None);
        guard.asked(4_000_000);
        assert_eq!(guard.look(4_000_000), Some(Close::Slept));
    }

    #[test]
    fn it_does_not_go_on_after_the_computer_slept() {
        let mut guard = Guard::new(0, Limits::default());
        assert_eq!(guard.look(100), None);
        // the text service asks at once on waking
        guard.asked(8 * 3_600_000);
        guard.heard(8 * 3_600_000, "好");
        assert_eq!(guard.look(8 * 3_600_000), Some(Close::Slept));
    }
}

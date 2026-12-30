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
}

/// Of one talk, from the microphone's opening. The clock goes on while the computer sleeps.
#[derive(Clone, Copy, Debug)]
pub struct Guard {
    began: u64,
    asked: u64,
    heard: u64,
    looked: u64,
    lifted: Option<u64>,
    limits: Limits,
}

impl Guard {
    pub fn new(now_ms: u64, limits: Limits) -> Guard {
        Guard { began: now_ms, asked: now_ms, heard: now_ms, looked: now_ms, lifted: None, limits }
    }

    pub fn asked(&mut self, now_ms: u64) {
        self.asked = now_ms;
    }

    pub fn lifted(&mut self, now_ms: u64) {
        self.lifted.get_or_insert(now_ms);
    }

    /// Words that were not there before.
    pub fn heard(&mut self, now_ms: u64) {
        self.heard = now_ms;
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
                guard.heard(now);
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
    fn a_quiet_minute_closes_it() {
        assert_eq!(closes(|_| true, |t| t <= 7_000), (67_000, Close::Quiet));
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
        guard.heard(8 * 3_600_000);
        assert_eq!(guard.look(8 * 3_600_000), Some(Close::Slept));
    }
}

//! Whether this machine types at the high level: both sentence models timed as the engine starts
//! (`Typist::time_models`), keys answered between one pass and the next.

use std::time::Duration;

// what a pass may take, a space with the words that may follow costing up to six within the wait of a program, and what no
// pass of a machine only busy for a moment takes
const LIMIT: Duration = Duration::from_millis(25);
const TOO_LONG: Duration = Duration::from_millis(150);
const MOST: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// Another pass is needed.
    Again,
    High,
    Medium,
}

#[derive(Default)]
pub struct Timing {
    // the first brings the models in from the file, and is not counted
    read: bool,
    passes: u32,
}

impl Timing {
    pub fn passed(&mut self, took: Duration) -> Pace {
        if !self.read {
            self.read = true;
            return Pace::Again;
        }
        self.passes += 1;
        if took <= LIMIT {
            Pace::High
        } else if took > TOO_LONG || self.passes == MOST {
            Pace::Medium
        } else {
            Pace::Again
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(ms: &[u64]) -> Vec<Pace> {
        let mut timing = Timing::default();
        ms.iter().map(|&m| timing.passed(Duration::from_millis(m))).collect()
    }

    #[test]
    fn one_pass_within_the_limit_is_enough_and_the_first_never_counts() {
        assert_eq!(all(&[900, 25]), [Pace::Again, Pace::High]);
        assert_eq!(all(&[10, 26, 149, 24]), [Pace::Again, Pace::Again, Pace::Again, Pace::High]);
    }

    #[test]
    fn a_pass_far_too_long_or_none_within_the_limit_is_medium() {
        assert_eq!(all(&[20, 151]), [Pace::Again, Pace::Medium]);
        assert_eq!(all(&[20, 60, 60, 60, 60, 60]).last(), Some(&Pace::Medium));
        assert_eq!(all(&[20, 60, 60, 60, 60]).last(), Some(&Pace::Again));
    }
}

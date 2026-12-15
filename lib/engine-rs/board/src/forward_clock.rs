// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
//! A platform's clock as the editing session's time windows read it: never going back. A test's virtual clock starts
//! again at each test, and the system's uptime read between two tests is far from it; a window timed from a reading
//! later than the clock's next would never pass.

/// Readings of one clock, each made no earlier than the last: a step back counts as no time.
#[derive(Debug, Default)]
pub struct ForwardClock {
    last: Option<i64>,
    // how far the clock has stepped back in all, added to each reading
    behind: i64,
}

impl ForwardClock {
    pub const fn new() -> Self {
        Self { last: None, behind: 0 }
    }

    /// [raw]'s reading, in ms, on from the last.
    pub fn read(&mut self, raw: i64) -> i64 {
        if let Some(last) = self.last {
            let at = raw.saturating_add(self.behind);
            if at < last {
                self.behind = self.behind.saturating_add(last - at);
            }
        }
        let at = raw.saturating_add(self.behind);
        self.last = Some(at);
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_back_counts_as_no_time() {
        let mut c = ForwardClock::default();
        assert_eq!(c.read(500_000_000), 500_000_000);
        // a test's virtual clock again
        assert_eq!(c.read(10_000_000), 500_000_000);
        assert_eq!(c.read(10_000_060), 500_000_060);
        assert_eq!(c.read(10_000_060), 500_000_060);
    }

    #[test]
    fn forward_is_as_read() {
        let mut c = ForwardClock::default();
        assert_eq!(c.read(10), 10);
        assert_eq!(c.read(70), 70);
    }
}

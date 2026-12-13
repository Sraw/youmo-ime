// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Whether something is being typed, as the touches need it: the engine's reports come late, so a letter just tapped
//! counts before its report, and a pick or a ⌫ that emptied the code still counts for a moment.

/// How long after the code went empty (a pick, ⌫ to nothing) a swipe still counts as typing: a stroke drawn right after
/// a pick went to the key's 全选 or 粘贴.
pub const TYPING_GRACE: i64 = 700;

/// How long a letter tapped counts as typing with no report: longer than the engine's slowest, and a path that reports
/// nothing (English as is, a letter committed straight) is guarded no longer than this.
pub const LETTER_WAIT: i64 = 500;

/// Each platform's reports in its touches' clock (Android's uptimeMillis, iOS's systemUptime, ArkUI's touch time).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TypingClock {
    composing: bool,
    // when the code last went empty; None before it ever did
    emptied_at: Option<i64>,
    // when a letter was tapped whose report has not come
    letter_at: Option<i64>,
}

impl TypingClock {
    /// The engine's report: something in the code area or not, at `at`.
    pub fn typed(&mut self, composing: bool, at: i64) {
        if self.composing && !composing {
            self.emptied_at = Some(at);
        }
        self.composing = composing;
        self.letter_at = None;
    }

    /// A letter tapped (a key a stroke starts on) at `at`, its report to come.
    pub fn letter(&mut self, at: i64) {
        self.letter_at = Some(at);
    }

    /// No field, or another: nothing typed, no grace.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// A stroke may be drawn: something is typed, or its first letter's report is still coming.
    pub fn strokes_ok(&self, now: i64) -> bool {
        self.composing || self.letter_at.is_some_and(|at| now >= at && now - at < LETTER_WAIT)
    }

    /// The swipes that edit do nothing ([crate::key_swipe::guard]): typing, or the code emptied less than
    /// [TYPING_GRACE] ago.
    pub fn guarded(&self, now: i64) -> bool {
        self.strokes_ok(now) || self.emptied_at.is_some_and(|at| now >= at && now - at < TYPING_GRACE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_guards_for_a_moment() {
        let mut clock = TypingClock::default();
        assert!(!clock.guarded(0));
        clock.typed(true, 100);
        assert!(clock.guarded(150) && clock.strokes_ok(150));
        clock.typed(false, 1000);
        assert!(!clock.strokes_ok(1000));
        assert!(clock.guarded(1300));
        assert!(clock.guarded(1699));
        assert!(!clock.guarded(1700));
    }

    #[test]
    fn a_letter_counts_before_its_report() {
        let mut clock = TypingClock::default();
        clock.letter(0);
        assert!(clock.strokes_ok(0) && clock.guarded(0));
        // English: a letter opens no code area
        clock.typed(false, 30);
        assert!(!clock.strokes_ok(31) && !clock.guarded(31));
    }

    #[test]
    fn a_letter_never_reported_counts_only_a_while() {
        let mut clock = TypingClock::default();
        clock.letter(1000);
        assert!(clock.strokes_ok(1499) && clock.guarded(1499));
        assert!(!clock.strokes_ok(1500) && !clock.guarded(1500));
    }

    #[test]
    fn a_report_late_after_the_touch_is_no_grace_before_it() {
        let mut clock = TypingClock::default();
        clock.typed(true, 0);
        clock.typed(false, 500);
        assert!(!clock.guarded(400));
        assert!(clock.guarded(500));
        clock.reset();
        assert!(!clock.guarded(600));
    }
}

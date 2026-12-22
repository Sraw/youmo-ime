// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Whether something is being typed, as the touches need it: the engine's reports come late, so a letter just tapped
//! counts before its report.

/// How long a letter tapped counts as typing with no report: longer than the engine's slowest, and a path that reports
/// nothing (English as is, a letter committed straight) is guarded no longer than this.
pub const LETTER_WAIT: i64 = 500;

/// Each platform's letters in its touches' clock (Android's uptimeMillis, iOS's systemUptime, ArkUI's touch time).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TypingClock {
    composing: bool,
    // when a letter was tapped whose report has not come
    letter_at: Option<i64>,
}

impl TypingClock {
    /// The engine's report: something in the code area or not.
    pub fn typed(&mut self, composing: bool) {
        self.composing = composing;
        self.letter_at = None;
    }

    /// A letter tapped (a key a stroke starts on) at `at`, its report to come.
    pub fn letter(&mut self, at: i64) {
        self.letter_at = Some(at);
    }

    /// No field, or another: nothing typed.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Something is typed, or its first letter's report is still coming: a stroke may be drawn, and the swipes that
    /// edit do nothing ([crate::key_swipe::guard]).
    pub fn typing(&self, now: i64) -> bool {
        self.composing || self.letter_at.is_some_and(|at| now >= at && now - at < LETTER_WAIT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("KB-350")
    #[test]
    fn a_pick_ends_it_at_once() {
        let mut clock = TypingClock::default();
        assert!(!clock.typing(0));
        clock.typed(true);
        assert!(clock.typing(150));
        clock.typed(false);
        assert!(!clock.typing(150));
    }

    #[test]
    fn a_letter_counts_before_its_report() {
        let mut clock = TypingClock::default();
        clock.letter(0);
        assert!(clock.typing(0));
        // English: a letter opens no code area
        clock.typed(false);
        assert!(!clock.typing(31));
    }

    #[test]
    fn a_letter_never_reported_counts_only_a_while() {
        let mut clock = TypingClock::default();
        clock.letter(1000);
        assert!(clock.typing(1499));
        assert!(!clock.typing(1500));
        clock.letter(2000);
        clock.reset();
        assert!(!clock.typing(2001));
    }
}

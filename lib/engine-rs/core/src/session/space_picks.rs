// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Action, Snapshot};

// predictions shown less than this: a space is a space (two quick spaces after a pick add no unseen word)
const AFTER_MS: i64 = 300;

/// 空格上屏联想词, the same in every input method: a space takes a prediction once they have been up a moment, and
/// the space after it is a space again. Which one it would take is the session's to say.
pub struct SpacePicks {
    on: bool,
    shown_at: i64,
    taken: bool,
}

impl SpacePicks {
    pub fn new(on: bool) -> Self {
        SpacePicks { on, shown_at: 0, taken: false }
    }

    pub fn on(&self) -> bool {
        self.on
    }

    /// Whether a space may take one, now or in a moment: on, and the action before was no space that did.
    pub fn open(&self) -> bool {
        self.on && !self.taken
    }

    /// Whether [action], at [at], is a space that takes the prediction the session would give it.
    pub fn takes(&self, action: &Action, at: i64) -> bool {
        matches!(action, Action::Key { char: 0x20, .. }) && self.open() && at - self.shown_at >= AFTER_MS
    }

    /// The action applied was a space that took one, or not.
    pub fn applied(&mut self, took: bool) {
        self.taken = took;
    }

    /// Predictions [now] after an action at [at], [was] before it: a new round starts the moment anew.
    pub fn round<T: PartialEq>(&mut self, was: &Option<T>, now: Option<T>, at: i64) {
        if now.is_some() && now != *was {
            self.shown_at = at;
        }
    }

    /// [s] with predictions shown, saying which a space takes and when: [first], None where it takes none now. The
    /// bar draws that one as first; in the first moment a space is still a space, so the mark waits.
    pub fn marked(&self, s: Snapshot, first: Option<i32>, at: i64) -> Snapshot {
        Snapshot {
            space_picks: first.unwrap_or(-1),
            space_marks: true,
            space_picks_in: if first.is_some() { (self.shown_at + AFTER_MS - at).max(0) } else { 0 },
            ..s
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Text;

    fn space() -> Action {
        Action::key(b' ' as u16)
    }

    fn shown(on: bool) -> SpacePicks {
        let mut p = SpacePicks::new(on);
        p.round(&None, Some("words"), 1000);
        p
    }

    #[test]
    fn a_space_takes_one_a_moment_after_they_came() {
        // (on, the action, when, whether it takes one)
        let rows = [
            (true, space(), 1299, false),
            (true, space(), 1300, true),
            (true, Action::key(b'a' as u16), 1300, false),
            (true, Action::Backspace, 1300, false),
            (false, space(), 1300, false),
        ];
        for (on, action, at, takes) in rows {
            assert_eq!(shown(on).takes(&action, at), takes, "{on} {action:?} {at}");
        }
    }

    #[test]
    fn only_a_new_round_starts_the_moment_anew() {
        // (before, after, whether the wait is from then)
        for (was, now, anew) in [(Some("a"), Some("a"), false), (Some("a"), Some("b"), true), (Some("a"), None, false)]
        {
            let mut p = shown(true);
            p.round(&was, now, 2000);
            assert_eq!(p.takes(&space(), 2100), !anew, "{was:?} {now:?}");
        }
    }

    #[test]
    fn the_space_after_one_taken_is_a_space() {
        let mut p = shown(true);
        p.applied(true);
        assert!(!p.takes(&space(), 5000) && !p.open());
        p.applied(false);
        assert!(p.takes(&space(), 5000));
    }

    #[test]
    fn the_bar_is_told_which_and_in_how_long() {
        let of = |first, at| {
            let s = shown(true).marked(
                Snapshot::new(Text::new(), Text::new(), vec![], 0, false, false, true, true),
                first,
                at,
            );
            (s.space_picks, s.space_marks, s.space_picks_in)
        };
        assert_eq!(of(Some(2), 1100), (2, true, 200));
        assert_eq!(of(Some(2), 9000), (2, true, 0));
        assert_eq!(of(None, 1100), (-1, true, 0));
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 🌐 and the other ways to the next input method (a swipe's 切输入法, 长按空格 轮换, Ctrl+Shift): pressed after a pause it
//! goes back to the one used before, as Alt-Tab does; pressed again soon, on down the list as ever, so every one is still
//! reached. The platform keeps the state, `previous` across restarts.

use crate::hardware_keys::next;

/// A press this soon after the last one goes on down the list.
pub const BURST_MS: i64 = 1500;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuickSwitch {
    /// In use before the current one: where a press after a pause goes.
    pub previous: Option<String>,
    /// In use as last seen.
    pub current: Option<String>,
    pub burst: Option<Burst>,
}

/// Presses close together: the last one's time, the one in use when the first came and the previous then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Burst {
    pub at_ms: i64,
    pub origin: String,
    pub before: Option<String>,
}

impl QuickSwitch {
    /// Kept from the last run: only the previous one, the rest starts anew.
    pub fn restored(previous: Option<String>) -> Self {
        Self { previous, ..Self::default() }
    }

    /// The input method changed, by whatever (the picker, the settings, Shift to English, a press): the one left becomes
    /// the previous. A press already counted its own.
    pub fn changed(&mut self, im: &str) {
        if self.current.as_deref() == Some(im) {
            return;
        }
        if let Some(left) = self.current.replace(im.into()) {
            self.previous = Some(left);
        }
        // a switch of another kind between two presses: the next press starts afresh
        self.burst = None;
    }

    /// Where a press at `now_ms` would go, nothing changed: 选输入法 puts the finger there.
    pub fn target<'a>(&self, current: &str, enabled: &'a [String], now_ms: i64, quick: bool) -> Option<&'a str> {
        let mut q = self.clone();
        q.press(current, enabled, now_ms, quick)
    }

    /// Where a press at `now_ms` goes, `quick` the setting; None: nowhere (one input method). The ones a burst passes
    /// through are not counted as used: after it, the previous is where it began.
    pub fn press<'a>(&mut self, current: &str, enabled: &'a [String], now_ms: i64, quick: bool) -> Option<&'a str> {
        self.changed(current);
        let going_on = self.burst.as_ref().filter(|b| (0..BURST_MS).contains(&(now_ms - b.at_ms))).cloned();
        let back = if quick && going_on.is_none() {
            self.previous.as_deref().filter(|p| *p != current).and_then(|p| enabled.iter().find(|e| *e == p))
        } else {
            None
        };
        let to = back.map(String::as_str).or_else(|| next(current, enabled))?;
        let burst = match going_on {
            Some(b) => Burst { at_ms: now_ms, ..b },
            None => Burst { at_ms: now_ms, origin: current.into(), before: self.previous.clone() },
        };
        // all the way round to where it began: as before it
        self.previous = if to == burst.origin { burst.before.clone() } else { Some(burst.origin.clone()) };
        self.current = Some(to.into());
        self.burst = Some(burst);
        Some(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    fn seen(current: &str, previous: Option<&str>) -> QuickSwitch {
        let mut q = QuickSwitch::restored(previous.map(Into::into));
        q.changed(current);
        q
    }

    #[test]
    fn after_a_pause_back_to_the_previous() {
        let all = list(&["pinyin", "english", "wubi"]);
        let mut q = seen("pinyin", Some("wubi"));
        assert_eq!(q.press("pinyin", &all, 0, true), Some("wubi"));
        assert_eq!(q.press("wubi", &all, 5_000, true), Some("pinyin"));
        assert_eq!(q.press("pinyin", &all, 10_000, true), Some("wubi"));
    }

    #[test]
    fn presses_close_together_go_on_down_the_list_from_where_they_got() {
        let all = list(&["pinyin", "english", "wubi", "stroke"]);
        let mut q = seen("pinyin", Some("wubi"));
        assert_eq!(q.press("pinyin", &all, 0, true), Some("wubi"));
        assert_eq!(q.press("wubi", &all, 600, true), Some("stroke"));
        assert_eq!(q.press("stroke", &all, 1_200, true), Some("pinyin"));
        assert_eq!(
            q.press("pinyin", &all, 2_600, true),
            Some("english"),
            "1.4 s after the last press is still the burst"
        );
    }

    #[test]
    fn the_ones_a_burst_passes_are_not_the_previous() {
        let all = list(&["pinyin", "english", "wubi"]);
        let mut q = seen("pinyin", Some("english"));
        assert_eq!(q.press("pinyin", &all, 0, true), Some("english"));
        assert_eq!(q.press("english", &all, 400, true), Some("wubi"));
        assert_eq!(q.previous.as_deref(), Some("pinyin"));
        assert_eq!(q.press("wubi", &all, 9_000, true), Some("pinyin"));
    }

    #[test]
    fn round_to_where_a_burst_began_keeps_the_previous_of_before() {
        let all = list(&["pinyin", "english", "wubi"]);
        let mut q = seen("pinyin", Some("english"));
        q.press("pinyin", &all, 0, true);
        q.press("english", &all, 300, true);
        assert_eq!(q.press("wubi", &all, 600, true), Some("pinyin"));
        assert_eq!(q.previous.as_deref(), Some("english"));
    }

    #[test]
    fn nothing_known_or_off_is_the_list_as_ever() {
        let all = list(&["pinyin", "english", "wubi"]);
        let mut fresh = seen("pinyin", None);
        assert_eq!(fresh.press("pinyin", &all, 0, true), Some("english"));
        let mut off = seen("pinyin", Some("wubi"));
        assert_eq!(off.press("pinyin", &all, 0, false), Some("english"));
        assert_eq!(off.press("english", &all, 9_000, false), Some("wubi"));
    }

    #[test]
    fn a_previous_no_longer_enabled_or_the_current_one_is_skipped() {
        let all = list(&["pinyin", "english"]);
        let mut gone = seen("pinyin", Some("wubi"));
        assert_eq!(gone.press("pinyin", &all, 0, true), Some("english"));
        let mut same = QuickSwitch::restored(Some("pinyin".into()));
        assert_eq!(same.press("pinyin", &all, 0, true), Some("english"));
    }

    #[test]
    fn one_input_method_goes_nowhere() {
        let all = list(&["pinyin"]);
        assert_eq!(seen("pinyin", Some("wubi")).press("pinyin", &all, 0, true), None);
    }

    #[test]
    fn a_switch_of_another_kind_counts_and_ends_the_burst() {
        let all = list(&["pinyin", "english", "wubi"]);
        let mut q = seen("pinyin", Some("english"));
        q.press("pinyin", &all, 0, true);
        // the picker, 300 ms on
        q.changed("wubi");
        assert_eq!(q.previous.as_deref(), Some("english"));
        assert_eq!(q.press("wubi", &all, 600, true), Some("english"), "a fresh burst: back, not on");
    }

    #[test]
    fn the_platforms_current_wins_over_the_one_seen() {
        let all = list(&["pinyin", "english", "wubi"]);
        let mut q = seen("pinyin", Some("wubi"));
        // the change itself not told yet
        assert_eq!(q.press("english", &all, 0, true), Some("pinyin"));
    }

    #[test]
    fn target_changes_nothing() {
        let all = list(&["pinyin", "english", "wubi"]);
        let q = seen("pinyin", Some("wubi"));
        assert_eq!(q.target("pinyin", &all, 0, true), Some("wubi"));
        assert_eq!(q, seen("pinyin", Some("wubi")));
    }

    #[test]
    fn time_going_back_is_no_burst() {
        let all = list(&["pinyin", "english", "wubi"]);
        let mut q = seen("pinyin", Some("wubi"));
        q.press("pinyin", &all, 10_000, true);
        assert_eq!(q.press("wubi", &all, 5_000, true), Some("pinyin"));
    }
}

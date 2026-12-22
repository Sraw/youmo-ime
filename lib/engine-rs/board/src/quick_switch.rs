// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 🌐 and the other ways to the next input method (a swipe's 切输入法, 长按空格 轮换, Ctrl+Shift): pressed after a pause it
//! goes back to the one used before, as Alt-Tab does; pressed again soon, on down the list from where it began, the
//! one gone back to skipped till the list comes round, so every one is still reached. The platform keeps the state,
//! `previous` across restarts.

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
    /// Put up by a field, not chosen ([QuickSwitch::field_put]): told again it is still not counted.
    pub held: Option<String>,
}

/// Presses close together: the last one's time, the one in use when the first came and the previous then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Burst {
    pub at_ms: i64,
    pub origin: String,
    pub before: Option<String>,
    /// Where the walk down the list has got: the origin while the first press went back.
    pub walked: String,
    /// Gone back to by the first press: not walked to again till the walk is round at the origin.
    pub skip: Option<String>,
    /// Gone to by the burst, its change not told yet: told late, it is the burst's own, not a switch of another kind.
    pub pending: Vec<String>,
}

const SEP: char = '\u{1f}';

impl QuickSwitch {
    /// Kept from the last run: only the previous one, the rest starts anew.
    pub fn restored(previous: Option<String>) -> Self {
        Self { previous, ..Self::default() }
    }

    /// The input method changed, by whatever (the picker, the settings, Shift to English, a press): the one left becomes
    /// the previous. A press already counted its own, its change told late too.
    pub fn changed(&mut self, im: &str) {
        if let Some(b) = self.burst.as_mut() {
            if let Some(at) = b.pending.iter().position(|p| p == im) {
                b.pending.drain(..=at);
                return;
            }
        }
        if self.held.as_deref() == Some(im) {
            return;
        }
        self.held = None;
        if self.current.as_deref() == Some(im) {
            return;
        }
        if let Some(left) = self.current.replace(im.into()) {
            self.previous = Some(left);
        }
        // a switch of another kind between two presses: the next press starts afresh
        self.burst = None;
    }

    /// A field put `im` up itself (a password's English): no one's choice, so not counted, nor when told again as the
    /// field is left (Android's host re-tells it under the next field's flags before switching back).
    pub fn field_put(&mut self, im: &str) {
        self.held = Some(im.into());
    }

    /// A password field's own, where what is switched to is that field's alone: from its English back to the one other
    /// fields are on.
    pub fn for_password(&self) -> Self {
        Self::restored(self.current.clone())
    }

    /// Where a press at `now_ms` would go, nothing changed: 选输入法 puts the finger there.
    pub fn target<'a>(&self, current: &str, enabled: &'a [String], now_ms: i64, quick: bool) -> Option<&'a str> {
        let mut q = self.clone();
        q.press(current, enabled, now_ms, quick)
    }

    /// Where a press at `now_ms` goes, `quick` the setting; None: nowhere (one input method). The ones a burst passes
    /// through are not counted as used: after it, the previous is where it began.
    pub fn press<'a>(&mut self, current: &str, enabled: &'a [String], now_ms: i64, quick: bool) -> Option<&'a str> {
        self.held = None;
        let going_on = self.burst.as_ref().filter(|b| (0..BURST_MS).contains(&(now_ms - b.at_ms))).cloned();
        // within a burst the platform's current may still be one the burst left, its change not through yet
        if going_on.is_none() {
            self.changed(current);
        }
        let here = self.current.clone().unwrap_or_else(|| current.into());
        let (to, burst) = match going_on {
            None => {
                let back = if quick {
                    self.previous.as_deref().filter(|p| *p != here).and_then(|p| enabled.iter().find(|e| *e == p))
                } else {
                    None
                };
                let to = back.map(String::as_str).or_else(|| next(&here, enabled))?;
                let walked = if back.is_some() { here.clone() } else { to.into() };
                let burst = Burst {
                    at_ms: now_ms,
                    origin: here.clone(),
                    before: self.previous.clone(),
                    walked,
                    skip: back.cloned(),
                    pending: Vec::new(),
                };
                (to, burst)
            }
            Some(b) => {
                let after = enabled.iter().position(|e| *e == b.walked).map_or(0, |at| at + 1);
                let walk = enabled[after..].iter().chain(&enabled[..after]).map(String::as_str);
                let to = walk
                    .filter(|e| *e != b.walked && Some(*e) != b.skip.as_deref())
                    .find(|e| *e != here)
                    .or_else(|| next(&here, enabled))?;
                let skip = if to == b.origin { None } else { b.skip.clone() };
                (to, Burst { at_ms: now_ms, walked: to.into(), skip, ..b })
            }
        };
        let mut burst = burst;
        burst.pending.push(to.into());
        // all the way round to where it began: as before it
        self.previous = if to == burst.origin { burst.before.clone() } else { Some(burst.origin.clone()) };
        self.current = Some(to.into());
        self.burst = Some(burst);
        Some(to)
    }

    /// The whole state as one text, for a platform that keeps it between calls ([QuickSwitch::decode]).
    pub fn encode(&self) -> String {
        let o = |v: &Option<String>| v.clone().unwrap_or_default();
        let mut f = vec![o(&self.previous), o(&self.current), o(&self.held)];
        if let Some(b) = &self.burst {
            f.extend([b.at_ms.to_string(), b.origin.clone(), o(&b.before), b.walked.clone(), o(&b.skip)]);
            f.extend(b.pending.iter().cloned());
        }
        f.join(&SEP.to_string())
    }

    /// [QuickSwitch::encode]'s text back; anything else a state with nothing known.
    pub fn decode(text: &str) -> Self {
        let f: Vec<&str> = text.split(SEP).collect();
        let o = |i: usize| f.get(i).filter(|v| !v.is_empty()).map(|v| v.to_string());
        let burst = f.get(3).and_then(|at| at.parse().ok()).filter(|_| f.len() >= 8).map(|at_ms| Burst {
            at_ms,
            origin: f[4].into(),
            before: o(5),
            walked: f[6].into(),
            skip: o(7),
            pending: f[8..].iter().map(|p| p.to_string()).collect(),
        });
        Self { previous: o(0), current: o(1), burst, held: o(2) }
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

    // @Uat("SET-26")
    #[test]
    fn after_a_pause_back_to_the_previous() {
        let all = list(&["pinyin", "english", "wubi"]);
        let mut q = seen("pinyin", Some("wubi"));
        assert_eq!(q.press("pinyin", &all, 0, true), Some("wubi"));
        assert_eq!(q.press("wubi", &all, 5_000, true), Some("pinyin"));
        assert_eq!(q.press("pinyin", &all, 10_000, true), Some("wubi"));
    }

    // @Uat("SET-26")
    #[test]
    fn presses_close_together_go_on_down_the_list_from_where_they_began_past_the_one_gone_back_to() {
        let all = list(&["pinyin", "english", "wubi", "stroke"]);
        let mut q = seen("pinyin", Some("wubi"));
        assert_eq!(q.press("pinyin", &all, 0, true), Some("wubi"));
        assert_eq!(q.press("wubi", &all, 600, true), Some("english"), "each press a new one: not back to pinyin");
        assert_eq!(q.press("english", &all, 1_200, true), Some("stroke"));
        assert_eq!(
            q.press("stroke", &all, 2_600, true),
            Some("pinyin"),
            "1.4 s after the last press is still the burst"
        );
        assert_eq!(q.press("pinyin", &all, 3_000, true), Some("english"), "round at the start: none skipped now");
        assert_eq!(q.press("english", &all, 3_400, true), Some("wubi"));
    }

    #[test]
    fn two_input_methods_go_to_and_fro() {
        let all = list(&["pinyin", "wubi"]);
        let mut q = seen("pinyin", Some("wubi"));
        assert_eq!(q.press("pinyin", &all, 0, true), Some("wubi"));
        assert_eq!(q.press("wubi", &all, 300, true), Some("pinyin"));
        assert_eq!(q.press("pinyin", &all, 600, true), Some("wubi"));
    }

    #[test]
    fn a_burst_told_its_own_changes_late_goes_on() {
        let all = list(&["pinyin", "english", "wubi"]);
        let mut q = seen("pinyin", None);
        assert_eq!(q.press("pinyin", &all, 0, true), Some("english"));
        assert_eq!(q.press("english", &all, 300, true), Some("wubi"));
        q.changed("english");
        q.changed("wubi");
        assert_eq!(q.press("english", &all, 600, true), Some("pinyin"), "on, the platform's stale current aside");
        assert_eq!(q.previous, None, "round where it began: the previous of before");
        q.changed("pinyin");
        // told in time, as iOS and HarmonyOS tell it, alike
        let mut t = seen("pinyin", None);
        t.press("pinyin", &all, 0, true);
        t.changed("english");
        assert_eq!(t.press("english", &all, 300, true), Some("wubi"));
        t.changed("wubi");
        assert_eq!(t.previous.as_deref(), Some("pinyin"));
        // a switch of another kind is still one
        t.changed("english");
        assert_eq!(t.previous.as_deref(), Some("wubi"));
        assert_eq!(t.burst, None);
    }

    #[test]
    fn the_state_as_text_comes_back_whole() {
        let all = list(&["pinyin", "english", "wubi"]);
        let mut q = seen("pinyin", Some("wubi"));
        assert_eq!(QuickSwitch::decode(&q.encode()), q);
        q.press("pinyin", &all, 7, true);
        q.press("wubi", &all, 300, true);
        assert_eq!(QuickSwitch::decode(&q.encode()), q);
        assert_eq!(QuickSwitch::decode(""), QuickSwitch::default());
        assert_eq!(QuickSwitch::decode("x\u{1f}y\u{1f}\u{1f}nope"), seen("y", Some("x")));
        q.field_put("english");
        assert_eq!(QuickSwitch::decode(&q.encode()), q);
    }

    #[test]
    fn a_fields_own_is_not_counted_though_told_again_as_it_is_left() {
        let all = list(&["pinyin", "english", "wubi"]);
        let mut q = seen("pinyin", None);
        q.press("pinyin", &all, 0, true);
        q.press("english", &all, 300, true);
        q.changed("english");
        q.changed("wubi");
        // a password field's English, told again under the next field's flags, then the switch back
        q.field_put("english");
        q.changed("english");
        q.changed("wubi");
        assert_eq!(q.previous.as_deref(), Some("pinyin"));
        assert_eq!(q.press("wubi", &all, 5_000, true), Some("pinyin"));
        // once another came it is a choice again
        let mut t = seen("wubi", Some("pinyin"));
        t.field_put("english");
        t.changed("wubi");
        t.changed("english");
        assert_eq!(t.previous.as_deref(), Some("wubi"));
        // nor after a press, a choice
        let mut p = seen("wubi", Some("pinyin"));
        p.field_put("english");
        assert_eq!(p.press("wubi", &all, 0, true), Some("pinyin"));
        p.changed("pinyin");
        p.changed("english");
        assert_eq!(p.previous.as_deref(), Some("pinyin"));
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
    fn a_passwords_goes_between_its_english_and_the_one_other_fields_are_on() {
        let all = list(&["english", "wubi", "pinyin"]);
        let mut q = seen("pinyin", Some("wubi"));
        q.field_put("english");
        let mut own = q.for_password();
        assert_eq!(own.press("english", &all, 0, true), Some("pinyin"));
        assert_eq!(own.press("pinyin", &all, 5_000, true), Some("english"));
        assert_eq!(own.press("english", &all, 5_500, true), Some("wubi"));
        assert_eq!(q.previous.as_deref(), Some("wubi"));
        // other fields on English too: the list
        assert_eq!(seen("english", None).for_password().press("english", &all, 0, true), Some("wubi"));
    }

    #[test]
    fn time_going_back_is_no_burst() {
        let all = list(&["pinyin", "english", "wubi"]);
        let mut q = seen("pinyin", Some("wubi"));
        q.press("pinyin", &all, 10_000, true);
        assert_eq!(q.press("wubi", &all, 5_000, true), Some("pinyin"));
    }
}

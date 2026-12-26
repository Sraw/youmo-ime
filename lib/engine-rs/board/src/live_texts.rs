// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What is on screen filled in from variables (`$time`): when its texts may next be others, and whose are. The platform
//! has one timer, set for [LiveTexts::wait] and for nothing else.

use youmo_engine::phrase::{Rate, TextVariables};
use youmo_scene::kt::{OMap, oput};

use crate::key_slots::now_of;

/// By what shows them (the keys, the candidates…): the variables texts in sight, and each's text as last drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveTexts {
    shown: OMap<String, Vec<(String, String)>>,
    away: bool,
}

impl LiveTexts {
    /// `by` shows `templates` from now on, none for nothing of variables. `clock` (yyyyMMddHHmmss, local) as read before
    /// they were filled in, or a turn in between is missed.
    pub fn show(&mut self, by: &str, templates: Vec<String>, clock: i64) {
        let live = templates.into_iter().filter(|t| TextVariables::rate(t) != Rate::Still);
        let live: Vec<_> = live.map(|t| (TextVariables::expand(&t, &now_of(clock)), t)).map(|(n, t)| (t, n)).collect();
        if live.is_empty() {
            self.shown.retain(|(b, _)| b != by);
        } else {
            oput(&mut self.shown, by.to_string(), live);
        }
    }

    /// Whether the keyboard is seen at all. Seen again, [LiveTexts::turn] is asked before anything is drawn.
    pub fn seen(&mut self, seen: bool) {
        self.away = !seen;
    }

    /// Those whose texts at `clock` are not the ones drawn: each is to draw again, and is taken to have.
    pub fn turn(&mut self, clock: i64) -> Vec<String> {
        if self.away {
            return Vec::new();
        }
        let now = now_of(clock);
        let mut moved = Vec::new();
        for (by, live) in &mut self.shown {
            let mut other = false;
            for (template, drawn) in live {
                let text = TextVariables::expand(template, &now);
                other |= text != *drawn;
                *drawn = text;
            }
            if other {
                moved.push(by.clone());
            }
        }
        moved
    }

    /// From `ms`, the wall clock since the epoch, to when a text in sight may change; None: no timer.
    pub fn wait(&self, ms: i64) -> Option<i64> {
        let live = self.shown.iter().filter(|_| !self.away).flat_map(|(_, live)| live);
        live.map(|(template, _)| TextVariables::rate(template)).max()?.wait(ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: i64 = 20_261_225_140_559;

    fn texts(all: &[&str]) -> Vec<String> {
        all.iter().map(|t| (*t).to_string()).collect()
    }

    // @Uat("KB-540")
    #[test]
    fn no_timer_without_a_variable_in_sight() {
        let mut live = LiveTexts::default();
        assert_eq!(None, live.wait(1_500));
        live.show("keys", texts(&["$5", "plain", "$$day"]), AT);
        assert_eq!(None, live.wait(1_500));
        live.show("keys", texts(&["$day"]), AT);
        assert_eq!(Some(58_500), live.wait(1_500));
        live.show("candidates", texts(&["$time:$second"]), AT);
        assert_eq!(Some(500), live.wait(1_500));
        live.seen(false);
        assert_eq!(None, live.wait(1_500));
        live.seen(true);
        live.show("candidates", Vec::new(), AT);
        assert_eq!(Some(58_500), live.wait(1_500));
        live.show("keys", Vec::new(), AT);
        assert_eq!(None, live.wait(1_500));
    }

    // @Uat("KB-541")
    #[test]
    fn only_those_of_another_text_draw_again() {
        let mut live = LiveTexts::default();
        live.show("keys", texts(&["$year", "$fullhour"]), AT);
        live.show("candidates", texts(&["$minute"]), AT);
        assert!(live.turn(AT).is_empty());
        assert_eq!(vec!["candidates"], live.turn(20_261_225_140_600));
        assert!(live.turn(20_261_225_140_600).is_empty());
        assert_eq!(vec!["keys", "candidates"], live.turn(20_261_225_150_100));
        // hidden over midnight: what it shows again is that moment's
        live.seen(false);
        assert!(live.turn(20_270_101_000_000).is_empty());
        live.seen(true);
        assert_eq!(vec!["keys", "candidates"], live.turn(20_270_101_000_000));
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 改错后问要不要记住, the keyboard's side: a talk's text handed over whole once the talk is over and the last of it in,
//! for the engine to follow (`youmo_engine::voice::edits` decides what to ask); then what else goes in reported while the
//! engine follows it, and what is said of its answer. On the keyboard's thread.

/// The switch and the field, as they are when asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Now {
    /// 改错后问要不要记住 is on.
    pub on: bool,
    /// A password's field, or one that asks for no learning.
    pub sensitive: bool,
    /// Input goes on in a field.
    pub started: bool,
}

impl Now {
    /// Whether the engine is given voice's text here, its talks' stretches too; elsewhere it never sees it.
    pub fn asks(self) -> bool {
        self.on && !self.sensitive
    }
}

/// What is to be done with a text put in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Put {
    Nothing,
    /// The engine is told of it, its answer to [VoiceAsk::replied].
    Report,
    /// Typed while a talk lasts: the engine's following ends.
    End,
}

/// What the notice says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// How to have a word remembered, once ever: the caller keeps that it was said. The rest is counted as asked.
    Hint,
    /// Whether voice is to remember the word, 记住 its button.
    Remember,
    /// Whether always to write it for what was heard, 总是换 its button.
    Always,
    /// It was added, with 撤销.
    Remembered,
    /// The same of [Said::Always].
    AlwaysDone,
    /// It could not be added.
    Failed,
}

impl Said {
    /// After the button's tap: [added] as the engine answered, [always] as was asked.
    pub fn after(added: bool, always: bool) -> Said {
        match (added, always) {
            (false, _) => Said::Failed,
            (true, false) => Said::Remembered,
            (true, true) => Said::AlwaysDone,
        }
    }
}

/// One keyboard's talks and the engine's window on the last of them.
#[derive(Clone, Debug, Default)]
pub struct VoiceAsk {
    said: Vec<u16>,
    talking: bool,
    posted: u32,
    // a commit another talk posted (the engine busy as the next began, a field left) lands uncounted: it took one off
    // the next's count, its text handed over before the last of it was in
    talk: i32,
    // the field changed: the talk's text not all there
    dropped: bool,
    // voice's own text goes in now, and of this talk
    putting: bool,
    gathering: bool,
    window: i32,
    open: bool,
}

impl VoiceAsk {
    /// The last talk's window is left open: a talk that puts nothing in leaves it as it was.
    pub fn began(&mut self) {
        self.said.clear();
        self.talking = true;
        self.talk = self.talk.wrapping_add(1);
        self.posted = 0;
        self.dropped = false;
    }

    /// The talk's text where all of it is in, to be given to [VoiceAsk::told].
    pub fn ended(&mut self) -> Option<Vec<u16>> {
        self.talking = false;
        self.whole()
    }

    /// Text of the talk's is on its way to the field: the talk to name as it lands.
    pub fn posting(&mut self) -> i32 {
        self.posted += 1;
        self.talk
    }

    /// What was posted is in, or was dropped ([in_field] false: the field changed); the text as [VoiceAsk::ended].
    pub fn landed(&mut self, talk: i32, in_field: bool) -> Option<Vec<u16>> {
        if talk != self.talk {
            return None;
        }
        self.posted = self.posted.saturating_sub(1);
        self.dropped |= !in_field;
        self.whole()
    }

    pub fn talk(&self) -> i32 {
        self.talk
    }

    /// What goes in while [on] is voice's own: gathered if [talk] is the one now, never reported.
    pub fn voicing(&mut self, on: bool, talk: i32) {
        self.putting = on;
        self.gathering = on && talk == self.talk;
    }

    /// Every text that goes in, by whatever put it there.
    pub fn put_in(&mut self, text: &[u16]) -> Put {
        if self.putting {
            if self.gathering {
                self.said.extend_from_slice(text);
            }
            return Put::Nothing;
        }
        if !self.open {
            return Put::Nothing;
        }
        if !self.talking {
            return Put::Report;
        }
        self.open = false;
        self.turn();
        Put::End
    }

    /// A talk's text is all in: whether the engine is given it, else its following ends.
    pub fn told(&mut self, now: Now) -> bool {
        self.open = now.asks();
        self.turn();
        self.open
    }

    /// The window a report is made in, for its answer.
    pub fn window(&self) -> i32 {
        self.window
    }

    /// The engine's answer to a report of [window]'s: still following ([open]) or not, and [asked] something. Whether to
    /// read the field for the engine to confirm it, only while it is still the one the text went in and no password's.
    pub fn replied(&mut self, window: i32, open: bool, asked: bool, now: Now) -> bool {
        if !open && window == self.window {
            self.open = false;
        }
        asked && self.still(window, now)
    }

    /// What is said of an ask the engine confirmed, a [hint] or a word [always] to write; none where the field or the
    /// switch changed meanwhile, or the hint was said before.
    pub fn says(&self, window: i32, hint: bool, always: bool, hinted: bool, now: Now) -> Option<Said> {
        if !now.on || !self.still(window, now) || hint && hinted {
            return None;
        }
        Some(match (hint, always) {
            (true, _) => Said::Hint,
            (false, true) => Said::Always,
            (false, false) => Said::Remember,
        })
    }

    /// Input finished: nothing is asked of what went in; the engine's following ends too.
    pub fn reset(&mut self) {
        self.said.clear();
        self.talking = false;
        self.talk = self.talk.wrapping_add(1);
        self.posted = 0;
        self.dropped = false;
        self.open = false;
        self.turn();
    }

    fn turn(&mut self) {
        self.window = self.window.wrapping_add(1);
    }

    fn still(&self, window: i32, now: Now) -> bool {
        window == self.window && now.started && !now.sensitive
    }

    fn whole(&mut self) -> Option<Vec<u16>> {
        if self.talking || self.posted > 0 {
            return None;
        }
        let text = std::mem::take(&mut self.said);
        let dropped = std::mem::take(&mut self.dropped);
        (!dropped && !text.is_empty()).then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Now = Now { on: true, sensitive: false, started: true };

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn land(ask: &mut VoiceAsk, talk: i32, text: &str) -> Option<Vec<u16>> {
        ask.voicing(true, talk);
        assert_eq!(ask.put_in(&u(text)), Put::Nothing);
        ask.voicing(false, talk);
        ask.landed(talk, true)
    }

    // a talk of [text], over and told
    fn talked(ask: &mut VoiceAsk, text: &str) -> i32 {
        ask.began();
        let talk = ask.posting();
        assert_eq!(land(ask, talk, text), None);
        assert_eq!(ask.ended(), Some(u(text)));
        assert!(ask.told(NOW));
        ask.window()
    }

    #[test]
    fn a_talks_commits_all_in_hand_it_over_once() {
        let mut ask = VoiceAsk::default();
        ask.began();
        let talk = ask.posting();
        ask.posting();
        assert_eq!(land(&mut ask, talk, "我找"), None);
        assert_eq!(ask.ended(), None);
        assert_eq!(land(&mut ask, talk, "徐静"), Some(u("我找徐静")));
        assert_eq!(ask.ended(), None, "handed over already");
    }

    // the next talk began while the engine was busy with the last's commit: none of it the next one's
    #[test]
    fn a_commit_of_the_talk_before_lands_uncounted_and_ungathered() {
        for left in [false, true] {
            let mut ask = VoiceAsk::default();
            ask.began();
            let first = ask.posting();
            if left {
                ask.reset();
            } else {
                assert_eq!(ask.ended(), None);
            }
            ask.began();
            let second = ask.posting();
            assert_eq!(land(&mut ask, first, "旧"), None);
            assert_eq!(ask.ended(), None, "the second's commit not in yet");
            assert_eq!(land(&mut ask, second, "新"), Some(u("新")));
        }
    }

    // the last of the talk's text on its way as the one before's comes in: handed over whole, not without its end
    #[test]
    fn a_commit_of_the_talk_before_does_not_hand_this_one_over_early() {
        let mut ask = VoiceAsk::default();
        ask.began();
        let first = ask.posting();
        assert_eq!(ask.ended(), None);
        ask.began();
        let second = ask.posting();
        assert_eq!(land(&mut ask, second, "我找"), None);
        ask.posting();
        assert_eq!(ask.ended(), None);
        assert_eq!(land(&mut ask, first, "旧"), None);
        assert_eq!(land(&mut ask, second, "徐静"), Some(u("我找徐静")));
    }

    #[test]
    fn a_talk_part_of_whose_text_was_dropped_is_not_handed_over_the_next_is() {
        let mut ask = VoiceAsk::default();
        ask.began();
        let talk = ask.posting();
        ask.posting();
        assert_eq!(land(&mut ask, talk, "我找"), None);
        assert_eq!(ask.landed(talk, false), None);
        assert_eq!(ask.ended(), None);
        talked(&mut ask, "徐静");
    }

    // @Uat("VO-47")
    #[test]
    fn what_goes_in_after_a_talk_is_reported_while_one_lasts_it_ends_the_following() {
        let mut ask = VoiceAsk::default();
        assert_eq!(ask.put_in(&u("字")), Put::Nothing, "no talk told");
        let window = talked(&mut ask, "我找徐静");
        assert_eq!(ask.put_in(&u("徐婧")), Put::Report);
        ask.began();
        assert_eq!(ask.ended(), None);
        assert_eq!((ask.put_in(&u("徐婧")), ask.window()), (Put::Report, window), "one that put nothing in");
        ask.began();
        assert_eq!(ask.put_in(&u("徐婧")), Put::End);
        assert_ne!(ask.window(), window);
        assert_eq!(ask.put_in(&u("徐婧")), Put::Nothing);
    }

    // @Uat("VO-46", "WD-58")
    #[test]
    fn voices_text_is_told_only_where_it_asks() {
        for (on, sensitive) in [(false, false), (true, true), (false, true)] {
            let mut ask = VoiceAsk::default();
            talked(&mut ask, "我找徐静");
            assert!(!ask.told(Now { on, sensitive, started: true }));
            assert_eq!(ask.put_in(&u("徐婧")), Put::Nothing);
        }
    }

    // @Uat("VO-41")
    #[test]
    fn an_answer_counts_only_in_the_field_the_text_went_in() {
        type Change = fn(&mut VoiceAsk) -> Now;
        let elsewhere: [(&str, Change); 4] = [
            ("another field", |a| {
                a.reset();
                NOW
            }),
            ("another talk told", |a| {
                a.told(NOW);
                NOW
            }),
            ("a password's now", |_| Now { sensitive: true, ..NOW }),
            ("no input", |_| Now { started: false, ..NOW }),
        ];
        for (why, change) in elsewhere {
            let mut ask = VoiceAsk::default();
            let window = talked(&mut ask, "我找徐静");
            assert!(ask.clone().replied(window, true, true, NOW));
            assert_eq!(ask.says(window, false, false, false, NOW), Some(Said::Remember));
            let now = change(&mut ask);
            assert!(!ask.replied(window, true, true, now), "{why}");
            assert_eq!(ask.says(window, false, false, false, now), None, "{why}");
        }
    }

    #[test]
    fn the_engine_following_no_more_ends_the_reports_of_its_own_window_alone() {
        let mut ask = VoiceAsk::default();
        let first = talked(&mut ask, "我找徐静");
        let second = talked(&mut ask, "再来");
        assert!(!ask.replied(first, false, false, NOW));
        assert_eq!(ask.put_in(&u("字")), Put::Report);
        assert!(!ask.replied(second, false, false, NOW));
        assert_eq!(ask.put_in(&u("字")), Put::Nothing);
    }

    // @Uat("VO-51")
    #[test]
    fn the_hint_is_said_once_and_nothing_with_the_switch_off() {
        let mut ask = VoiceAsk::default();
        let window = talked(&mut ask, "我找徐静");
        assert_eq!(ask.says(window, true, false, false, NOW), Some(Said::Hint));
        assert_eq!(ask.says(window, true, false, true, NOW), None);
        assert_eq!(ask.says(window, false, true, true, NOW), Some(Said::Always));
        assert_eq!(ask.says(window, false, true, true, Now { on: false, ..NOW }), None);
    }

    #[test]
    fn what_is_said_of_a_word_added_or_not() {
        assert_eq!(Said::after(true, false), Said::Remembered);
        assert_eq!(Said::after(true, true), Said::AlwaysDone);
        assert_eq!(Said::after(false, true), Said::Failed);
    }
}

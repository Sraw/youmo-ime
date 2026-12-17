// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's words put in as the word model picks: a stretch as it closes, and what shows while it is said.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use youmo_engine::voice::homophones::{CharTable, VoiceHomophones, Word, reading};
use youmo_voice::choice::{Ask, Language, Live, Talk, pick};
use youmo_voice::jtext::{Text, u16s as t};
use youmo_voice::marks::SEAM;

/// 徐婧 added, read as 徐静 is.
fn xu_jing() -> Arc<VoiceHomophones> {
    let (xu, jing) = (vec![reading(1, 2)], vec![reading(2, 4)]);
    let chars: CharTable =
        [("徐", &xu), ("静", &jing), ("婧", &jing)].into_iter().map(|(c, r)| (t(c)[0], r.clone())).collect();
    let word = Word { text: t("徐婧"), readings: vec![xu, jing], bonus: 1.0 };
    Arc::new(VoiceHomophones::new(vec![word], HashSet::from([t("徐婧")]), Some(Arc::new(chars)), 1))
}

/// Puts 徐婧 in for 徐静, the first [answers] times.
struct Picks {
    answers: usize,
    asked: Vec<String>,
}

impl Picks {
    fn always() -> Self {
        Picks { answers: usize::MAX, asked: Vec::new() }
    }

    fn times(answers: usize) -> Self {
        Picks { answers, asked: Vec::new() }
    }
}

fn s(text: &[u16]) -> String {
    String::from_utf16(text).expect("text")
}

impl Language for Picks {
    fn boundaries(&mut self, _: &[Text]) -> HashMap<Text, Vec<i32>> {
        HashMap::new()
    }

    fn log_probs(&mut self, _: &[Text]) -> Option<Vec<f32>> {
        None
    }

    fn pick(&mut self, _: &VoiceHomophones, text: &[u16], before: &[u16], blocked: &[Text]) -> Option<Text> {
        let blocked: Vec<String> = blocked.iter().map(|b| s(b)).collect();
        self.asked.push(format!("{}|{}|{}", s(before), s(text), blocked.join(",")));
        (self.asked.len() <= self.answers).then(|| t(&s(text).replace("徐静", "徐婧")))
    }
}

// @Uat("VO-38")
#[test]
fn a_stretch_is_as_the_engine_picks_and_as_heard_where_it_cannot_say() {
    let mut picks = Picks::always();
    assert_eq!("找徐婧", s(&pick(&t("找徐静"), &t("你好"), &xu_jing(), &[t("坏")], &mut picks)));
    assert_eq!(["你好|找徐静|坏"], picks.asked[..]);
    assert_eq!("找徐静", s(&pick(&t("找徐静"), &[], &xu_jing(), &[], &mut Picks::times(0))));
    // nothing reads alike: not asked
    let mut picks = Picks::always();
    assert_eq!("你好", s(&pick(&t("你好"), &[], &xu_jing(), &[], &mut picks)));
    assert!(picks.asked.is_empty());
}

/// What shows, its asks run on the side when [Side::run] says.
struct Side {
    live: Live,
    picks: Picks,
    shown: Vec<String>,
    launched: bool,
}

impl Side {
    fn new(picks: Picks) -> Self {
        Side { live: Live::new(xu_jing(), Vec::new()), picks, shown: Vec::new(), launched: false }
    }

    fn pick(&mut self, text: &str, before: &str) -> String {
        let out = self.live.pick(&t(text), &t(before), &mut Vec::new());
        // one ask at a time: none is launched while one waits
        let launched = std::mem::take(&mut self.live.launched);
        assert!(!(launched && self.launched));
        self.launched |= launched;
        s(&out)
    }

    fn run(&mut self) {
        while std::mem::take(&mut self.launched) {
            loop {
                match self.live.ask_step(&mut self.picks, &mut Vec::new()) {
                    Ask::Done => break,
                    Ask::Asked => {}
                    Ask::Show(text) => self.shown.push(s(&text)),
                }
            }
        }
    }
}

// @Uat("VO-38")
#[test]
fn what_shows_while_said_is_not_waited_for_and_its_answer_shown_if_it_still_shows() {
    let mut side = Side::new(Picks::always());
    assert_eq!("徐静", side.pick("徐静", ""));
    assert!(side.picks.asked.is_empty());
    side.run();
    assert_eq!((vec!["|徐静|".to_string()], vec!["徐婧".to_string()]), (side.picks.asked, side.shown));

    // the text moved on before the answer
    let mut side = Side::new(Picks::always());
    side.pick("徐静", "");
    side.pick("你好", "");
    side.run();
    assert!(side.shown.is_empty());

    // the stretch closed before the ask ran
    let mut side = Side::new(Picks::always());
    side.pick("徐静", "");
    side.live.closed();
    side.run();
    assert!(side.picks.asked.is_empty() && side.shown.is_empty());
}

// @Uat("VO-38")
#[test]
fn a_place_is_asked_once_for_the_same_characters_around_it() {
    let mut side = Side::new(Picks::always());
    side.pick("徐静来了没有", "我找");
    side.run();
    assert_eq!("徐婧来了没有", side.pick("徐静来了没有", "我找"));
    assert_eq!("徐婧来了没有啊", side.pick("徐静来了没有啊", "我找"));
    side.run();
    assert_eq!(1, side.picks.asked.len());

    // more said about the place: asked again, its last answer shown meanwhile
    let mut side = Side::new(Picks::always());
    side.pick("徐静", "");
    side.run();
    assert_eq!("徐婧来", side.pick("徐静来", ""));
    side.run();
    assert_eq!(2, side.picks.asked.len());
}

// @Uat("VO-38")
#[test]
fn of_the_texts_said_while_one_is_asked_only_the_latest_is_asked_after_it() {
    let mut side = Side::new(Picks::always());
    for text in ["徐静", "徐静来", "徐静来了"] {
        side.pick(text, "");
    }
    side.run();
    assert_eq!((vec!["|徐静来了|".to_string()], vec!["徐婧来了".to_string()]), (side.picks.asked, side.shown));
}

// @Uat("VO-38")
#[test]
fn a_word_put_in_while_said_stays_once_nothing_is_asked() {
    // the finger lifted
    let mut side = Side::new(Picks::always());
    side.pick("徐静来了没有", "我找");
    side.run();
    side.pick("徐静来了没有啊", "我找");
    side.pick("徐静", "");
    side.live.stop();
    side.run();
    assert_eq!(["徐婧来了没有"], side.shown[..]);
    assert_eq!("徐婧来了没有啊，徐静", side.pick("徐静来了没有啊，徐静", "我找"));
    assert!(!side.launched);
    assert_eq!(1, side.picks.asked.len());

    // the engine once could not say: this talk's later texts unasked
    let mut side = Side::new(Picks::times(1));
    side.pick("徐静来了没有", "我找");
    side.run();
    side.pick("徐静来了没有啊，徐静", "我找");
    side.run();
    assert_eq!("徐婧来了没有啊，徐静呢", side.pick("徐静来了没有啊，徐静呢", "我找"));
    assert!(!side.launched);
    assert_eq!(2, side.picks.asked.len());
}

// @Uat("VO-38")
#[test]
fn a_talk_reads_each_stretch_after_the_one_kept_before_it() {
    let mut picks = Picks::always();
    let mut talk = Talk::new(xu_jing(), Vec::new(), None);
    assert_eq!("说了你好", s(&talk.chosen(&t("说了你好"), &mut picks)));
    assert!(talk.put_in.is_empty());
    assert_eq!("找徐婧", s(&talk.chosen(&t("找徐静"), &mut picks)));
    assert_eq!([t("徐婧")], talk.put_in[..]);
    talk.kept(&t("找徐婧"));
    talk.kept(&[]);
    assert_eq!("徐婧来了", s(&talk.chosen(&t("徐静来了"), &mut picks)));
    assert_eq!(["|找徐静|", "找徐婧|徐静来了|"], picks.asked[..]);
    // kept as typed, without the seam's mark
    talk.kept(&[t("我们去"), vec![SEAM], t("公园")].concat());
    assert_eq!([t("找徐婧"), t("我们去公园")], talk.stretches[..]);
}

// @Uat("VO-38")
#[test]
fn a_word_the_recognizer_was_told_of_and_wrote_itself_is_kept_too() {
    let mut picks = Picks::always();
    let mut talk = Talk::new(Arc::new(VoiceHomophones::none()), Vec::new(), Some(xu_jing()));
    talk.chosen(&t("说了你好"), &mut picks);
    assert!(talk.put_in.is_empty());
    talk.chosen(&t("找徐婧来"), &mut picks);
    assert_eq!([t("徐婧")], talk.put_in[..]);
}

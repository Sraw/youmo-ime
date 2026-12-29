// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The talk's smaller rules, as the Kotlin tests hold them: VoiceHoldTest, VoiceCommitTest, VoiceStartTest,
//! VoiceTalkLineTest (ime-core), FunHintsTest (app); the enhanced voice's blocking (FunBlocking) is held here alone.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use youmo_voice::blocking::Fix;
use youmo_voice::choice::{self, Heard, Language};
use youmo_voice::fun::blocking::FunBlocking;
use youmo_voice::fun::hints::{FAST_TARGET_NS, FunHints, HintFailed, HintSession, HintSystem};
use youmo_voice::fun::talk::{FunPace, FunWords};
use youmo_voice::fun::typed;
use youmo_voice::jtext::{Text, contains};
use youmo_voice::session::*;

fn t(s: &str) -> Text {
    s.encode_utf16().collect()
}

#[test]
fn a_hold_lifted_where_it_went_down_types_slid_up_far_enough_drops() {
    let mut hold = VoiceHold::new(100.0);
    assert!(!hold.moved(-50.0));
    assert_eq!(Zone::Talk, hold.zone);
    assert!(hold.moved(-100.0));
    assert_eq!(Zone::Cancel, hold.zone);
    assert!(!hold.release());

    let mut back = VoiceHold::new(100.0);
    back.moved(-150.0);
    assert!(back.moved(-20.0));
    assert!(back.release());

    let mut lifted = VoiceHold::new(100.0);
    assert!(lifted.release());
    assert!(!lifted.moved(-500.0));
    assert_eq!(Zone::Talk, lifted.zone);
}

fn field(package: &str, id: i32) -> Field {
    Field { package_name: Some(package.into()), field_id: id, input_type: 0, field_name: None, hint_text: None }
}

#[test]
fn what_was_said_is_typed_into_its_field_only_never_a_password() {
    assert_eq!(Some(t("你好")), typed(&t("你好"), true, false));
    assert_eq!(None, typed(&t("你好"), false, false));
    assert_eq!(None, typed(&t("你好"), true, true));
    assert_eq!(None, typed(&t(""), true, false));
    let chat = field("org.example.chat", 7);
    assert!(same_field(Some(&chat), Some(&field("org.example.chat", 7)), false));
    assert!(!same_field(Some(&chat), Some(&field("org.example.chat", 8)), false));
    assert!(!same_field(Some(&chat), Some(&field("org.example.mail", 7)), false));
    assert!(!same_field(Some(&chat), None, false));
    assert!(!same_field(Some(&field("a", 0)), Some(&field("a", 0)), false));
    assert!(!same_field(Some(&field("a", -1)), Some(&field("a", -1)), false));
    assert!(same_field(Some(&field("a", 0)), Some(&field("a", 0)), true));
    let search =
        Field { input_type: 1, field_name: Some("q".into()), hint_text: Some("Search".into()), ..field("b", 9) };
    assert!(same_field(Some(&search), Some(&search.clone()), false));
    assert!(!same_field(Some(&search), Some(&Field { hint_text: Some("Message".into()), ..search.clone() }), false));
    assert!(!same_field(Some(&search), Some(&Field { input_type: 0x21, ..search.clone() }), false));
}

#[test]
fn how_a_talk_starts() {
    assert_eq!(VoiceStart::HoldOrMic, VoiceStart::of(true, true));
    assert_eq!(VoiceStart::Hold, VoiceStart::of(true, false));
    assert_eq!(VoiceStart::Mic, VoiceStart::of(false, true));
    assert_eq!(VoiceStart::Neither, VoiceStart::of(false, false));
}

#[test]
fn the_talk_lines_read_as_the_kotlin_ones() {
    let quiet = youmo_voice::quiet::VoiceQuiet::new().summary();
    let line =
        talk_line("closed", &talk_line_enhanced(7, 2, 1, 0), &talk_line_capture(Some(12.25), 3.0, 40), &quiet, true);
    assert_eq!(
        format!(
            "voice talk: end=closed engine=fun oddsSpeech=7 blocks=2 wholes=1 partEnds=0 envPeak=12.3 peakGainDb=3.0 vadWindows=40 {quiet} typed=1"
        ),
        line
    );
    assert_eq!(
        format!(
            "voice talk: end=done engine=base kept=3 dropped=1 envPeak=null peakGainDb=0.0 vadWindows=0 {quiet} typed=0"
        ),
        talk_line("done", &talk_line_base(3, 1), &talk_line_capture(None, 0.0, 0), &quiet, false)
    );
}

// the likeliest is the text with 再见; no boundaries: a blocked word anywhere in the text stands
struct Alike {
    alike: HashMap<Text, Vec<Text>>,
    asked: Rc<RefCell<Vec<Text>>>,
    scored: Rc<RefCell<usize>>,
}

impl Language for Alike {
    fn boundaries(&mut self, _texts: &[Text]) -> HashMap<Text, Vec<i32>> {
        HashMap::new()
    }

    fn log_probs(&mut self, texts: &[Text]) -> Option<Vec<f32>> {
        *self.scored.borrow_mut() += 1;
        Some(texts.iter().map(|x| if contains(x, &t("再见")) { 0.0 } else { -9.0 }).collect())
    }

    fn alike(&mut self, text: &[u16]) -> Vec<Text> {
        self.asked.borrow_mut().push(text.to_vec());
        self.alike.get(text).cloned().unwrap_or_default()
    }
}

fn alike(pairs: &[(&str, &[&str])]) -> Alike {
    Alike {
        alike: pairs.iter().map(|(k, v)| (t(k), v.iter().map(|s| t(s)).collect())).collect(),
        asked: Rc::default(),
        scored: Rc::default(),
    }
}

fn standard() -> Alike {
    alike(&[("坏词", &["怀瓷"]), ("龘", &["达", "大"]), ("兼", &["见"])])
}

fn blocking(blocked: &[&str], held: &[&str]) -> FunBlocking {
    FunBlocking::new(blocked.iter().map(|s| t(s)).collect(), held.iter().map(|s| t(s)).collect::<HashSet<_>>())
}

fn clean(fix: Fix) -> Text {
    match fix {
        Fix::Clean(text) => text,
        Fix::Redecode(..) => panic!("redecode"),
    }
}

fn phrases(fix: Fix) -> Vec<Text> {
    match fix {
        Fix::Redecode(p, _) => p,
        Fix::Clean(_) => panic!("clean"),
    }
}

// @Uat("VO-21", "VO-10", "VO-64")
#[test]
fn a_blocked_word_is_written_another_way_that_sounds_the_same_else_recognized_again() {
    let mut l = standard();
    assert_eq!(t("今天天气不错"), clean(blocking(&["坏词"], &[]).fix(&t("今天天气不错"), &mut l)));
    assert_eq!(t("这是怀瓷啊"), clean(blocking(&["坏词", ""], &[]).fix(&t("这是坏词啊"), &mut l)));
    assert_eq!(t("怀 瓷"), clean(blocking(&["坏词"], &[]).fix(&t("坏 词"), &mut l)));
    assert_eq!(vec![t("别的")], phrases(blocking(&["别的"], &[]).fix(&t("别的呢"), &mut l)));
}

// @Uat("VO-54", "VO-64")
#[test]
fn held_characters_are_written_first_then_the_blocked_words_in_what_they_made() {
    let mut l = standard();
    assert_eq!(t("你好龘"), clean(blocking(&[], &["赞"]).fix(&t("你好龘"), &mut l)));
    assert_eq!(t("你好达"), clean(blocking(&[], &["龘"]).fix(&t("你好龘"), &mut l)));
    assert_eq!(t("再见"), clean(blocking(&[], &["兼"]).fix(&t("再兼"), &mut l)));
    assert_eq!(vec![t("再见")], phrases(blocking(&["再见"], &["兼"]).fix(&t("再兼"), &mut l)));
}

// @Uat("VO-64")
#[test]
fn each_word_is_asked_once_a_talk_as_the_shown_text_grows() {
    let mut l = standard();
    let mut talk = blocking(&["坏词"], &["龘"]);
    talk.fix(&t("坏词"), &mut l);
    talk.fix(&t("坏词龘"), &mut l);
    talk.fix(&t("坏词龘坏词"), &mut l);
    assert_eq!(vec![t("坏词"), t("龘")], *l.asked.borrow());
}

// @Uat("VO-64")
#[test]
fn a_word_with_no_answer_is_asked_again_once_as_a_timed_out_answer_is_empty_too() {
    let mut l = alike(&[]);
    let mut talk = blocking(&["坏词"], &[]);
    for _ in 0..3 {
        assert!(matches!(talk.fix(&t("坏词"), &mut l), Fix::Redecode(..)));
    }
    assert_eq!(vec![t("坏词"), t("坏词")], *l.asked.borrow());
}

// the platform's answer one score short: the first way, as with no answer, not a panic
struct Short(Alike);

impl Language for Short {
    fn boundaries(&mut self, texts: &[Text]) -> HashMap<Text, Vec<i32>> {
        self.0.boundaries(texts)
    }

    fn log_probs(&mut self, texts: &[Text]) -> Option<Vec<f32>> {
        self.0.log_probs(texts).map(|mut s| {
            s.pop();
            s
        })
    }

    fn alike(&mut self, text: &[u16]) -> Vec<Text> {
        self.0.alike(text)
    }
}

#[test]
fn scores_not_one_a_way_are_taken_as_none() {
    let mut l = Short(alike(&[("龘", &["达", "大"]), ("坏词", &["坏瓷", "怀瓷"])]));
    assert_eq!(t("你好达"), clean(blocking(&[], &["龘"]).fix(&t("你好龘"), &mut l)));
    assert_eq!(t("坏瓷啊"), clean(blocking(&["坏词"], &[]).fix(&t("坏词啊"), &mut l)));
}

// @Uat("VO-64")
#[test]
fn the_same_texts_held_characters_are_not_scored_again() {
    let mut l = standard();
    let mut talk = blocking(&[], &["龘"]);
    for _ in 0..3 {
        assert_eq!(t("你好达"), clean(talk.fix(&t("你好龘"), &mut l)));
    }
    assert_eq!(1, *l.scored.borrow());
}

type Log = Rc<RefCell<Vec<String>>>;
type ThrowOn = Rc<RefCell<Option<&'static str>>>;

struct FakeSession {
    log: Log,
    level: i32,
    throw_on: ThrowOn,
}

impl FakeSession {
    fn did(&self, what: String) -> Result<(), HintFailed> {
        if self.throw_on.borrow().is_some_and(|p| what.starts_with(p)) {
            return Err(HintFailed);
        }
        self.log.borrow_mut().push(what);
        Ok(())
    }
}

impl HintSession for FakeSession {
    fn target(&mut self, ns: i64) -> Result<(), HintFailed> {
        self.did(format!("target {ns}"))
    }

    fn report(&mut self, ns: i64) -> Result<(), HintFailed> {
        self.did(format!("report {ns}"))
    }

    fn threads(&mut self, tids: &[i32]) -> Result<bool, HintFailed> {
        if self.level < 34 {
            return Ok(false);
        }
        self.did(format!("threads {}", join(tids))).map(|()| true)
    }

    fn efficient(&mut self, on: bool) -> Result<bool, HintFailed> {
        if self.level < 35 {
            return Ok(false);
        }
        self.did(format!("efficient {on}")).map(|()| true)
    }

    fn close(&mut self) {
        let _ = self.did("close".into());
    }
}

fn join(tids: &[i32]) -> String {
    tids.iter().map(i32::to_string).collect::<Vec<_>>().join(",")
}

#[derive(Clone)]
struct Phone {
    level: i32,
    given: bool,
    tid: Rc<RefCell<i32>>,
    tids_asked: Rc<RefCell<i32>>,
    sessions: Rc<RefCell<Vec<(Log, ThrowOn)>>>,
}

impl HintSystem for Phone {
    type Session = FakeSession;

    fn tids(&mut self) -> Vec<i32> {
        *self.tids_asked.borrow_mut() += 1;
        vec![*self.tid.borrow(), 8, 9]
    }

    fn my_tid(&mut self) -> i32 {
        *self.tid.borrow()
    }

    fn open(&mut self, tids: &[i32], ns: i64) -> Option<FakeSession> {
        if !self.given {
            return None;
        }
        let log: Log = Rc::new(RefCell::new(vec![format!("open {} {ns}", join(tids))]));
        let throw_on = Rc::new(RefCell::new(None));
        self.sessions.borrow_mut().push((log.clone(), throw_on.clone()));
        Some(FakeSession { log, level: self.level, throw_on })
    }
}

fn phone(level: i32, given: bool) -> (Phone, FunHints<Phone>) {
    let p = Phone { level, given, tid: Rc::new(RefCell::new(7)), tids_asked: Rc::default(), sessions: Rc::default() };
    (p.clone(), FunHints::new(p))
}

fn call(h: &mut FunHints<Phone>, pace: FunPace, draft_ms: i64, ms: i64) -> bool {
    let told = h.before(pace, draft_ms);
    h.after(ms);
    told
}

fn log(p: &Phone, i: usize) -> Vec<String> {
    p.sessions.borrow()[i].0.borrow().clone()
}

fn sessions(p: &Phone) -> usize {
    p.sessions.borrow().len()
}

#[test]
fn the_two_sessions_are_over_the_caller_and_its_pool_ticks_their_target_the_rest_tight() {
    let (p, mut h) = phone(31, true);
    assert!(call(&mut h, FunPace::Draft, 800, 300));
    assert!(call(&mut h, FunPace::Fast, 0, 450));
    assert!(call(&mut h, FunPace::Draft, 800, 900));
    assert!(call(&mut h, FunPace::Draft, 880, 400));
    assert_eq!(2, sessions(&p));
    assert_eq!(1, *p.tids_asked.borrow());
    assert_eq!(
        vec!["open 7,8,9 800000000", "report 300000000", "report 900000000", "target 880000000", "report 400000000"],
        log(&p, 0)
    );
    assert_eq!(vec![format!("open 7,8,9 {FAST_TARGET_NS}"), "report 450000000".into()], log(&p, 1));
}

#[test]
fn a_call_cut_short_is_not_reported() {
    let (p, mut h) = phone(31, true);
    assert!(call(&mut h, FunPace::Draft, 800, -1));
    assert_eq!(vec!["open 7,8,9 800000000"], log(&p, 0));
}

#[test]
fn a_hot_phones_call_closes_both_and_the_next_told_makes_them_again() {
    let (p, mut h) = phone(31, true);
    call(&mut h, FunPace::Fast, 0, 400);
    assert!(!call(&mut h, FunPace::None, 0, 500));
    assert_eq!("close", log(&p, 0).last().unwrap());
    assert_eq!(vec![format!("open 7,8,9 {FAST_TARGET_NS}"), "report 400000000".into(), "close".into()], log(&p, 1));
    assert!(!call(&mut h, FunPace::None, 0, 500));
    assert!(call(&mut h, FunPace::Draft, 800, 300));
    assert_eq!(4, sessions(&p));
    assert_eq!(1, *p.tids_asked.borrow());
    assert_eq!(vec!["open 7,8,9 800000000", "report 300000000"], log(&p, 2));
}

#[test]
fn from_api_35_ticks_lean_to_power_till_one_is_late() {
    let (p, mut h) = phone(35, true);
    call(&mut h, FunPace::Draft, 800, 300);
    call(&mut h, FunPace::Fast, 0, 450);
    call(&mut h, FunPace::Draft, 800, 900);
    call(&mut h, FunPace::Draft, 800, 300);
    call(&mut h, FunPace::Fast, 0, 450);
    assert_eq!(
        vec![
            "open 7,8,9 800000000",
            "efficient true",
            "report 300000000",
            "efficient false",
            "efficient true",
            "report 900000000",
            "efficient false",
            "report 300000000",
        ],
        log(&p, 0)
    );
}

#[test]
fn another_recognizer_thread_moves_the_sessions_from_api_34_else_makes_them_anew() {
    let (moved, mut h) = phone(34, true);
    call(&mut h, FunPace::Draft, 800, 300);
    *moved.tid.borrow_mut() = 11;
    call(&mut h, FunPace::Draft, 800, 300);
    assert_eq!(2, sessions(&moved));
    assert_eq!("threads 11,8,9", log(&moved, 0)[2]);
    let (made, mut h) = phone(31, true);
    call(&mut h, FunPace::Draft, 800, 300);
    *made.tid.borrow_mut() = 11;
    call(&mut h, FunPace::Draft, 800, 300);
    assert_eq!(4, sessions(&made));
    assert_eq!("close", log(&made, 0).last().unwrap());
    assert_eq!("open 11,8,9 800000000", log(&made, 2)[0]);
}

#[test]
fn no_session_given_or_a_failure_and_nothing_is_told_again() {
    let (none, mut h) = phone(31, false);
    assert!(!call(&mut h, FunPace::Draft, 800, 300));
    assert!(!call(&mut h, FunPace::Fast, 0, 300));
    assert_eq!(1, *none.tids_asked.borrow());
    let (failing, mut h) = phone(31, true);
    call(&mut h, FunPace::Draft, 800, 300);
    *failing.sessions.borrow()[0].1.borrow_mut() = Some("report");
    assert!(h.before(FunPace::Draft, 800));
    h.after(300);
    assert_eq!("close", log(&failing, 1).last().unwrap());
    assert!(!call(&mut h, FunPace::Fast, 0, 300));
    assert_eq!(2, sessions(&failing));
}

#[test]
fn closed_with_the_model_both_go_and_none_is_made_again() {
    let (p, mut h) = phone(31, true);
    call(&mut h, FunPace::Draft, 800, 300);
    h.close();
    assert_eq!("close", log(&p, 0).last().unwrap());
    assert_eq!("close", log(&p, 1).last().unwrap());
    assert!(!call(&mut h, FunPace::Draft, 800, 300));
    assert_eq!(2, sessions(&p));
}

#[test]
fn dropped_without_a_close_both_go_all_the_same() {
    let (p, mut h) = phone(31, true);
    call(&mut h, FunPace::Draft, 800, 300);
    drop(h);
    assert_eq!("close", log(&p, 0).last().unwrap());
    assert_eq!("close", log(&p, 1).last().unwrap());
}

// the search blocks a word spelled in its own tokens: one with letters, or a sentence, it cannot
// @Uat("VO-10")
#[test]
fn a_blocked_word_the_search_cannot_block_gives_way_to_another_reading() {
    let sentence = "这一句话说得很长一共不止十二个字";
    let choose = |blocked: &[&str], heard: &[&str]| {
        let nbest: Vec<Text> = heard.iter().map(|h| t(h)).collect();
        let heard = Heard { scores: vec![0.0; nbest.len()], text: nbest[0].clone(), nbest };
        let blocked: Vec<Text> = blocked.iter().map(|b| t(b)).collect();
        choice::choose(&heard, &blocked, &mut standard(), &|_| false, || heard.clone())
    };
    assert_eq!(t("我买了诶股"), choose(&["A股"], &["我买了 A 股", "我买了诶股"]));
    assert_eq!(t("别的"), choose(&[sentence], &[sentence, "别的"]));
    // no other reading: as heard, no gap
    for word in ["A股", sentence, "坏词"] {
        assert_eq!(t(word), choose(&[word], &[word]));
    }
}

/// [Alike] with the ends of words where the text has `|`.
struct Split(Alike, HashMap<Text, Vec<i32>>);

impl Split {
    fn new(alike: Alike, texts: &[&str]) -> Self {
        let ends = |s: &str| {
            let mut at = vec![0];
            for w in s.split('|') {
                at.push(at[at.len() - 1] + t(w).len() as i32);
            }
            at
        };
        Split(alike, texts.iter().map(|s| (t(&s.replace('|', "")), ends(s))).collect())
    }
}

impl Language for Split {
    fn boundaries(&mut self, texts: &[Text]) -> HashMap<Text, Vec<i32>> {
        texts.iter().filter_map(|x| Some((x.clone(), self.1.get(x)?.clone()))).collect()
    }

    fn log_probs(&mut self, texts: &[Text]) -> Option<Vec<f32>> {
        self.0.log_probs(texts)
    }

    fn alike(&mut self, text: &[u16]) -> Vec<Text> {
        self.0.alike(text)
    }
}

struct Heeded<'a>(FunBlocking, &'a mut dyn Language);

impl FunWords for Heeded<'_> {
    fn fix(&mut self, text: &[u16]) -> Fix {
        self.0.fix(text, self.1)
    }

    fn hotwords(&mut self, _heard: &[u16]) -> Vec<Text> {
        Vec::new()
    }
}

// @Uat("VO-10")
#[test]
fn a_blocked_word_with_letters_is_changed_only_where_it_stands_and_leaves_no_gap() {
    let typed = |blocked: &[&str], text: &str, language: &mut dyn Language| {
        typed::clean(&t(text), &mut Heeded(blocking(blocked, &[]), language))
    };
    // no boundaries: letters alone tell the word is not one
    for text in ["the class starts at nine", "he was showing it", "hello everyone", "我想买 sexy 的裙子", "买KA股"]
    {
        assert_eq!(t(text), typed(&["ass", "hell", "sex", "A股"], text, &mut standard()));
        let heard = Heard { nbest: vec![t(text), t("别的")], scores: vec![0.0, 0.0], text: t(text) };
        let blocked = ["ass", "hell", "sex", "A股"].map(t);
        assert_eq!(t(text), choice::choose(&heard, &blocked, &mut standard(), &|_| false, || unreachable!()));
    }
    let split = |pairs| Split::new(alike(pairs), &["A|股票|A股", "A|股票|诶谷", "A股|坏词", "A股|怀瓷"]);
    assert_eq!(t("A股票 诶谷"), typed(&["A股"], "A股票 A股", &mut split(&[("A股", &["诶谷"])])));
    assert_eq!(t("A股票 A股"), typed(&["A股"], "A股票 A股", &mut split(&[])));
    // one all in Chinese beside it: written another way as without it, else gone
    assert_eq!(t("A股 怀瓷"), typed(&["A股", "坏词"], "A股 坏词", &mut split(&[("坏词", &["怀瓷"])])));
    assert_eq!(t("A股 "), typed(&["A股", "坏词"], "A股 坏词", &mut split(&[])));
}

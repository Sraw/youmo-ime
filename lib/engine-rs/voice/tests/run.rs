// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A talk through [VoiceRun] with a fake executor: each op done as a platform would, the models' answers made up.

mod common;

use common::Fake;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use youmo_engine::voice::homophones::VoiceHomophones;
use youmo_voice::choice::{Heard, Language};
use youmo_voice::end::{Field, Mode};
use youmo_voice::fun::config::FunConfig;
use youmo_voice::fun::talk::{FunCallKind, FunNotice, FunResult};
use youmo_voice::fun::timing::{CalibrationState, Tier};
use youmo_voice::jtext::{Text, lossy};
use youmo_voice::live::VoiceLive;
use youmo_voice::marks::one_each;
use youmo_voice::polish::{Tagger, VoicePolishStream};
use youmo_voice::quiet::Sensitivity;
use youmo_voice::run::*;
use youmo_voice::segments::SegmentResult;
use youmo_voice::talk::VoiceTalk;
use youmo_voice::writing::VoiceWriting;

struct NoLanguage;

impl Language for NoLanguage {
    fn boundaries(&mut self, _texts: &[Text]) -> HashMap<Text, Vec<i32>> {
        HashMap::new()
    }

    fn log_probs(&mut self, _texts: &[Text]) -> Option<Vec<f32>> {
        None
    }
}

fn t(s: &str) -> Text {
    s.encode_utf16().collect()
}

fn run(field: Field) -> VoiceRun {
    run_for(field, false)
}

fn run_for(field: Field, enhanced: bool) -> VoiceRun {
    run_as(field, enhanced, true, false)
}

fn run_as(field: Field, enhanced: bool, composes: bool, as_it_goes: bool) -> VoiceRun {
    run_with(field, enhanced, composes, as_it_goes, Sensitivity::Normal, false)
}

fn run_with(
    field: Field,
    enhanced: bool,
    composes: bool,
    as_it_goes: bool,
    sensitivity: Sensitivity,
    marks_as_spaces: bool,
) -> VoiceRun {
    let config = RunConfig {
        as_it_goes,
        composes,
        end_mark: Mode::Auto,
        field,
        polish_hinted: Vec::new(),
        enhanced,
        sensitivity,
        marks_as_spaces,
    };
    VoiceRun::new(config, Box::new(NoLanguage))
}

fn loaded(engine: Engine) -> VoiceEvent {
    loaded_with(engine, false)
}

fn loaded_with(engine: Engine, polish: bool) -> VoiceEvent {
    loaded_fun(engine, polish, FunConfig::default())
}

fn loaded_fun(engine: Engine, polish: bool, fun: FunConfig) -> VoiceEvent {
    VoiceEvent::Loaded(Box::new(Loaded {
        engine,
        polish: polish.then(|| (common::tags(&common::golden()), true)),
        fun_marks_strip: false,
        writing: VoiceWriting::none(),
        homophones: Arc::new(VoiceHomophones::none()),
        blocked: Vec::new(),
        held: HashSet::new(),
        fun,
        calibration: CalibrationState::NONE,
    }))
}

// 100 ms of a tone, or of silence
fn block(loud: bool) -> Vec<f32> {
    (0..1600).map(|i| if loud { 0.1 * ((i as f32) * 0.3).sin() } else { 0.0 }).collect()
}

/// Runs ops as a platform would: silero says speech while [speaking], the stream's and Fun's texts as given.
struct Executor {
    run: VoiceRun,
    now: i64,
    speaking: bool,
    log: Vec<VoiceOp>,
    fed: usize,
    finish_with: Text,
    fun_calls: Vec<FunCallKind>,
    tagger: Option<Fake>,
    tagged: usize,
    at: Option<RecordTime>,
    // the platform's call under way never coming back
    fun_silent: bool,
    tagger_silent: bool,
    vad_silent: bool,
    // silero's odds while speaking
    odds: f32,
    // the base stream's endpoints: once this much was fed, the sentence closed
    endpoints: VecDeque<(usize, Text)>,
}

impl Executor {
    fn push(&mut self, event: VoiceEvent) {
        let mut queue = vec![event];
        while let Some(e) = queue.pop() {
            for op in self.run.push(e) {
                match &op {
                    VoiceOp::RunVad(_) if self.vad_silent => {}
                    VoiceOp::RunVad(asks) => queue.insert(
                        0,
                        VoiceEvent::Vad(
                            asks.iter()
                                .map(|a| VadAnswer {
                                    speech: Some(self.speaking),
                                    odds: a.odds.as_ref().map(|_| if self.speaking { self.odds } else { 0.05 }),
                                })
                                .collect(),
                        ),
                    ),
                    VoiceOp::FeedStream(s) => {
                        self.fed += s.len();
                        if self.endpoints.front().is_some_and(|(at, _)| *at <= self.fed) {
                            let (_, text) = self.endpoints.pop_front().expect("one");
                            let result = SegmentResult { text: text.clone(), first_time: Some(0.1) };
                            let heard = Heard { nbest: vec![text.clone()], scores: vec![0.0], text };
                            queue.insert(0, VoiceEvent::Endpoint { result, heard });
                        }
                    }
                    VoiceOp::RunTagger(_) if self.tagger_silent => {}
                    VoiceOp::DecodeFun(_) if self.fun_silent => {}
                    VoiceOp::RunTagger(text) => {
                        self.tagged += 1;
                        let labels = self.tagger.as_mut().and_then(|f| f.labels(text));
                        queue.insert(0, VoiceEvent::Tagged(labels));
                    }
                    VoiceOp::FinishStream { .. } => {
                        let result = SegmentResult { text: self.finish_with.clone(), first_time: Some(0.1) };
                        let heard = Heard {
                            nbest: vec![self.finish_with.clone()],
                            scores: vec![0.0],
                            text: self.finish_with.clone(),
                        };
                        queue.insert(0, VoiceEvent::Final { result, heard });
                    }
                    VoiceOp::DecodeFun(call) => {
                        self.fun_calls.push(call.kind.clone());
                        let text =
                            if self.finish_with.is_empty() { t("你好世界") } else { self.finish_with.clone() };
                        let result = FunResult { text, ms: 50, hit_cap: false };
                        self.now += 50;
                        queue.insert(0, VoiceEvent::FunText { result: Some(result), paced: false, now: self.now });
                    }
                    _ => {}
                }
                self.log.push(op);
            }
        }
    }

    fn talk(&mut self, blocks: usize) {
        for _ in 0..blocks {
            self.now += 100;
            let samples = block(self.speaking);
            self.push(VoiceEvent::Pcm { samples, now: self.now, at: self.at });
        }
    }

    fn till_over(&mut self) {
        let mut n = 0;
        while !self.run.over() {
            n += 1;
            assert!(n < 1000, "never over: {:?}", self.log.iter().rev().take(5).collect::<Vec<_>>());
            if self.log.contains(&VoiceOp::StopMic) {
                self.now += 50;
                let now = self.now;
                self.push(VoiceEvent::Tick { now });
            } else {
                self.talk(1);
            }
        }
    }

    fn tick(&mut self, now: i64) {
        self.now = now;
        self.push(VoiceEvent::Tick { now });
    }

    // the tail read till the microphone closes
    fn tail(&mut self) {
        self.speaking = false;
        while !self.log.contains(&VoiceOp::StopMic) {
            self.talk(1);
            assert!(self.now < 60_000, "the microphone never closed");
        }
    }

    fn talk_line(&self) -> &str {
        self.log
            .iter()
            .find_map(|o| match o {
                VoiceOp::Log(l) if l.starts_with("voice talk:") => Some(l.as_str()),
                _ => None,
            })
            .expect("a talk line")
    }

    fn committed(&self) -> Vec<Text> {
        self.log.iter().filter_map(|op| if let VoiceOp::Commit(t) = op { Some(t.clone()) } else { None }).collect()
    }
}

fn executor(field: Field) -> Executor {
    Executor {
        run: run(field),
        now: 0,
        speaking: true,
        log: Vec::new(),
        fed: 0,
        finish_with: Text::new(),
        fun_calls: Vec::new(),
        tagger: None,
        tagged: 0,
        at: None,
        fun_silent: false,
        tagger_silent: false,
        vad_silent: false,
        odds: 0.9,
        endpoints: VecDeque::new(),
    }
}

#[test]
fn the_base_voice_shows_what_it_hears_and_types_it_ended_once_the_tail_is_in() {
    let mut x = executor(Field::Other);
    x.push(VoiceEvent::Loading);
    x.talk(5);
    // heard before the models are in: kept, fed once they are
    assert_eq!(0, x.fed);
    x.push(loaded(Engine::Base));
    assert_eq!(5 * 1600 / 512 * 512, x.fed);
    x.talk(20);
    x.push(VoiceEvent::Partial(t("你好")));
    assert!(x.log.contains(&VoiceOp::Show(t("你好"))));
    x.speaking = false;
    x.finish_with = t("你好世界");
    let now = x.now;
    x.push(VoiceEvent::UserStop { now });
    x.till_over();
    let hints: Vec<_> = x.log.iter().filter(|o| matches!(o, VoiceOp::Hint(_))).cloned().collect();
    assert_eq!(
        vec![
            VoiceOp::Hint(Hint::Loading),
            VoiceOp::Hint(Hint::Ready),
            VoiceOp::Hint(Hint::Loaded),
            VoiceOp::Hint(Hint::Recognizing)
        ],
        hints
    );
    assert_eq!(vec![t("你好世界")], x.committed());
    // no polish model: said once
    assert_eq!(Some(&VoiceOp::Stop(Some(Message::PolishFailed(PolishFailure::Load)))), x.log.last());
    assert_eq!(1, x.log.iter().filter(|o| **o == VoiceOp::StopMic).count());
}

#[test]
fn nothing_heard_types_nothing_and_says_so() {
    let mut x = executor(Field::Other);
    x.push(loaded(Engine::Base));
    x.speaking = false;
    x.talk(10);
    let now = x.now;
    x.push(VoiceEvent::UserStop { now });
    x.till_over();
    assert!(x.committed().is_empty());
    assert_eq!(Some(&VoiceOp::Stop(Some(Message::Nothing))), x.log.last());
}

#[test]
fn no_read_after_the_lift_closes_the_microphone_a_second_after_it() {
    let mut x = executor(Field::Other);
    x.push(loaded(Engine::Base));
    x.talk(10);
    x.finish_with = t("你好");
    let lift = x.now;
    x.push(VoiceEvent::UserStop { now: lift });
    x.tick(lift + 999);
    assert!(!x.log.contains(&VoiceOp::StopMic));
    x.tick(lift + 1000);
    assert!(x.log.contains(&VoiceOp::StopMic));
    assert!(x.log.iter().any(|o| matches!(o, VoiceOp::FinishStream { .. })));
    assert!(x.run.over());
    assert_eq!(vec![t("你好")], x.committed());
    assert!(!x.log.contains(&VoiceOp::Stop(Some(Message::CutShort))));
}

// contract: uat/scripts/12-voice.py's capture-line parser reads these keys; the two levels' one decimal is for the
// logs people read (the script takes any float)
#[test]
fn the_capture_line_reads_as_the_script_takes_it() {
    let mut x = executor(Field::Other);
    x.push(loaded(Engine::Base));
    x.talk(10);
    let lift = x.now;
    x.push(VoiceEvent::UserStop { now: lift });
    x.tick(lift + 1000);
    let line = x
        .log
        .iter()
        .find_map(|o| match o {
            VoiceOp::Log(l) if l.starts_with("voice capture:") => Some(l.as_str()),
            _ => None,
        })
        .expect("a capture line");
    let fields: Vec<(&str, &str)> =
        line.trim_start_matches("voice capture: ").split(' ').map(|f| f.split_once('=').expect("key=value")).collect();
    let keys: Vec<&str> = fields.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        vec!["liftFrame", "stopAt", "read", "envPeak", "peakGainDb", "vadWindows"],
        keys,
        "the keys the script reads, in: {line}"
    );
    for (k, v) in &fields[3..5] {
        assert!(v.split_once('.').is_some_and(|(_, d)| d.len() == 1), "{k}={v}: one decimal, as the log is read");
    }
}

#[test]
fn a_cancel_drops_it_the_microphone_closed_and_nothing_typed() {
    let mut x = executor(Field::Other);
    x.push(loaded(Engine::Base));
    x.talk(10);
    x.push(VoiceEvent::Partial(t("你好")));
    x.push(VoiceEvent::UserCancel);
    assert!(x.run.over());
    assert!(x.committed().is_empty());
    assert_eq!(&x.log[x.log.len() - 2..], &[VoiceOp::StopMic, VoiceOp::Stop(None)]);
    // over: nothing more is done
    assert!(x.run.push(VoiceEvent::Partial(t("再见"))).is_empty());
}

#[test]
fn a_password_field_is_never_typed_into() {
    let mut x = executor(Field::Other);
    x.push(loaded(Engine::Base));
    x.push(VoiceEvent::FieldInfo { same_field: true, password: true, owns_composing: true });
    x.talk(20);
    x.finish_with = t("密码");
    x.speaking = false;
    let now = x.now;
    x.push(VoiceEvent::UserStop { now });
    x.till_over();
    assert!(x.committed().is_empty());
}

// @Uat("VO-89")
#[test]
fn the_models_never_coming_in_give_up_after_15_s() {
    let mut x = executor(Field::Other);
    x.talk(10);
    let now = x.now;
    x.push(VoiceEvent::UserStop { now });
    x.push(VoiceEvent::Tick { now: now + 14_999 });
    assert!(!x.run.over());
    x.push(VoiceEvent::Tick { now: now + 15_000 });
    assert_eq!(Some(&VoiceOp::Stop(Some(Message::NoModel))), x.log.last());
}

fn loading(engine: Engine) -> Executor {
    let mut x = executor(Field::Other);
    x.run = run_for(Field::Other, engine == Engine::Fun);
    x.finish_with = t("你好世界");
    x.push(VoiceEvent::Loading);
    x.talk(40);
    x
}

fn fun_text(now: i64) -> VoiceEvent {
    VoiceEvent::FunText {
        result: Some(FunResult { text: t("你好世界"), ms: 300, hit_cap: false }), paced: false, now
    }
}

// @Uat("VO-95")
#[test]
fn a_tap_while_the_models_load_recognizes_what_was_said() {
    for engine in [Engine::Base, Engine::Fun] {
        let mut x = loading(engine);
        x.push(VoiceEvent::UserTypeShown { now: x.now });
        assert!(x.log.contains(&VoiceOp::Hint(Hint::Recognizing)));
        x.tail();
        x.push(loaded(engine));
        x.till_over();
        assert_eq!(vec![t("你好世界")], x.committed(), "{engine:?}");
    }
}

// @Uat("VO-95")
#[test]
fn a_tap_just_after_the_models_came_recognizes_what_was_said_while_they_loaded() {
    for engine in [Engine::Base, Engine::Fun] {
        let mut x = loading(engine);
        x.fun_silent = true;
        x.push(loaded(engine));
        x.push(VoiceEvent::UserTypeShown { now: x.now });
        assert!(!x.run.over(), "{engine:?}: nothing of it recognized yet");
        assert_eq!(engine == Engine::Fun, x.log.iter().any(|o| matches!(o, VoiceOp::DecodeFun(_))));
        x.fun_silent = false;
        if engine == Engine::Fun {
            x.push(fun_text(x.now + 300));
        }
        x.tail();
        x.till_over();
        assert_eq!(vec![t("你好世界")], x.committed(), "{engine:?}");
    }
}

// the same talk once what was said meanwhile shows: what shows is typed at once
// @Uat("VO-78", "VO-95")
#[test]
fn a_tap_past_what_the_load_held_up_types_what_shows() {
    for engine in [Engine::Base, Engine::Fun] {
        let mut x = loading(engine);
        x.push(loaded(engine));
        if engine == Engine::Base {
            x.talk(30);
            x.push(VoiceEvent::Partial(t("你好")));
        }
        x.push(VoiceEvent::UserTypeShown { now: x.now });
        assert!(x.run.over(), "{engine:?}");
        let shown = if engine == Engine::Base { "你好" } else { "你好世界" };
        assert_eq!(vec![t(shown)], x.committed(), "{engine:?}");
    }
}

// a hot phone, its models at hand: nothing shows till a part ends, so a tap would type nothing of the last one
// @Uat("VO-62", "VO-78")
#[test]
fn a_tap_on_a_hot_phone_recognizes_the_part_that_shows_nowhere_yet() {
    let hot = || {
        let mut x = executor(Field::Other);
        x.run = run_for(Field::Other, true);
        x.push(loaded(Engine::Fun));
        x.push(VoiceEvent::Heat(Tier::PartByPart));
        x
    };
    let mut x = hot();
    x.finish_with = t("你好世界");
    x.talk(10);
    x.push(VoiceEvent::UserTypeShown { now: x.now });
    assert!(x.log.contains(&VoiceOp::Hint(Hint::Recognizing)));
    x.tail();
    x.till_over();
    assert_eq!(vec![t("你好世界")], x.committed());

    // a sentence that shows, and another after it
    let mut x = hot();
    x.finish_with = t("今天下雨。");
    x.talk(20);
    x.speaking = false;
    x.talk(15);
    assert!(x.log.contains(&VoiceOp::Show(t("今天下雨。"))));
    x.speaking = true;
    x.talk(10);
    // a pause short enough: recognized together with the one before
    x.finish_with = t("今天下雨。明天天晴。");
    x.push(VoiceEvent::UserTypeShown { now: x.now });
    x.tail();
    x.till_over();
    assert!(matches!(x.fun_calls.last(), Some(FunCallKind::Seam { .. })), "{:?}", x.fun_calls);
    assert_eq!(vec![t("今天下雨。明天天晴。")], x.committed());

    // all of it shows: typed at once
    let mut x = hot();
    x.finish_with = t("你好世界");
    x.talk(20);
    x.speaking = false;
    x.talk(15);
    x.push(VoiceEvent::UserTypeShown { now: x.now });
    assert!(x.run.over());
    assert_eq!(vec![t("你好世界")], x.committed());

    // nothing said: over at once
    let mut x = hot();
    x.speaking = false;
    x.talk(10);
    x.push(VoiceEvent::UserTypeShown { now: x.now });
    assert_eq!(Some(&VoiceOp::Stop(Some(Message::Nothing))), x.log.last());
}

// @Uat("VO-96")
#[test]
fn leaving_the_field_before_the_models_types_nothing_and_says_so() {
    for stopped in [false, true] {
        let mut x = loading(Engine::Base);
        if stopped {
            x.push(VoiceEvent::UserTypeShown { now: x.now });
        }
        x.push(VoiceEvent::Leaving);
        assert!(x.committed().is_empty());
        assert_eq!(Some(&VoiceOp::Stop(Some(Message::FieldLeft))), x.log.last());
    }
    // the field only known to be another: told once it is recognized
    let mut x = loading(Engine::Base);
    x.push(VoiceEvent::FieldInfo { same_field: false, password: false, owns_composing: false });
    x.push(VoiceEvent::UserStop { now: x.now });
    x.tail();
    x.push(loaded(Engine::Base));
    x.till_over();
    assert!(x.committed().is_empty());
    assert_eq!(Some(&VoiceOp::Stop(Some(Message::FieldLeft))), x.log.last());
}

// @Uat("VO-62", "VO-96")
#[test]
fn leaving_the_field_with_what_a_hot_phone_has_not_shown_says_so() {
    let hot = |speaking: bool| {
        let mut x = executor(Field::Other);
        x.run = run_for(Field::Other, true);
        x.fun_silent = true;
        x.speaking = speaking;
        x.push(loaded(Engine::Fun));
        x.push(VoiceEvent::Heat(Tier::PartByPart));
        x.talk(10);
        x
    };
    for (tapped, same_field) in [(false, true), (true, true), (false, false), (true, false)] {
        let mut x = hot(true);
        if tapped {
            x.push(VoiceEvent::UserTypeShown { now: x.now });
            assert!(!x.run.over());
        }
        x.push(VoiceEvent::FieldInfo { same_field, password: false, owns_composing: same_field });
        x.push(VoiceEvent::Leaving);
        assert!(x.committed().is_empty());
        assert_eq!(Some(&VoiceOp::Stop(Some(Message::FieldLeft))), x.log.last(), "{tapped} {same_field}");
    }
    let mut x = hot(false);
    x.push(VoiceEvent::Leaving);
    assert_eq!(Some(&VoiceOp::Stop(None)), x.log.last(), "nothing said");
}

// the mic tapped by mistake
// @Uat("VO-96")
#[test]
fn leaving_before_the_models_with_nothing_said_says_nothing_of_it() {
    for same_field in [true, false] {
        let mut x = executor(Field::Other);
        x.push(VoiceEvent::Loading);
        x.speaking = false;
        x.talk(40);
        x.push(VoiceEvent::FieldInfo { same_field, password: false, owns_composing: false });
        x.push(VoiceEvent::Leaving);
        assert_eq!(Some(&VoiceOp::Stop(None)), x.log.last());
    }
}

// a noisy room and a pause between them: the second one's own sound is judged, not the noise it all ends with
// @Uat("VO-160")
#[test]
fn two_sentences_said_while_the_models_load_are_both_typed() {
    let mut x = executor(Field::Other);
    x.push(VoiceEvent::Loading);
    x.speaking = true;
    x.talk(20);
    noise(&mut x, 15);
    x.speaking = true;
    x.talk(20);
    noise(&mut x, 7);
    // told 1.2 s into the pause
    x.endpoints.push_back((SAMPLE_RATE as usize * 32 / 10, t("你好世界")));
    x.finish_with = t("今天下雨");
    x.push(loaded(Engine::Base));
    x.push(VoiceEvent::UserStop { now: x.now });
    x.till_over();
    assert_eq!(vec![t("你好世界今天下雨")], x.committed());
    // the first sentence's start is its own, 0.1 s in
    assert!(x.log.contains(&VoiceOp::Log("voice segments: speechStart=1600 segments=2 dropped=0".into())));
}

// louder than a quiet room, nobody speaking
fn noise(x: &mut Executor, blocks: usize) {
    x.speaking = false;
    for _ in 0..blocks {
        x.now += 100;
        let samples = block(true).iter().map(|s| s * 0.1).collect();
        x.push(VoiceEvent::Pcm { samples, now: x.now, at: None });
    }
}

// the models kept but the engine busy: no Loading is told, and they come late all the same
#[test]
fn a_tap_just_after_models_at_hand_came_late_recognizes_what_was_said_till_then() {
    for engine in [Engine::Base, Engine::Fun] {
        let mut x = executor(Field::Other);
        x.run = run_for(Field::Other, engine == Engine::Fun);
        x.finish_with = t("你好世界");
        x.talk(20);
        x.fun_silent = true;
        x.push(loaded(engine));
        x.push(VoiceEvent::UserTypeShown { now: x.now });
        assert!(!x.run.over(), "{engine:?}");
        x.fun_silent = false;
        if engine == Engine::Fun && x.log.iter().any(|o| matches!(o, VoiceOp::DecodeFun(_))) {
            x.push(fun_text(x.now + 300));
        }
        x.tail();
        x.till_over();
        assert_eq!(vec![t("你好世界")], x.committed(), "{engine:?}");
    }
}

// @Uat("VO-93")
#[test]
fn a_room_that_never_comes_is_given_up_two_minutes_after_the_stop() {
    let mut x = executor(Field::Other);
    x.push(VoiceEvent::Waiting);
    x.talk(10);
    let now = x.now;
    x.push(VoiceEvent::UserTypeShown { now });
    x.tick(now + 119_999);
    assert!(!x.run.over());
    x.tick(now + 120_000);
    assert_eq!(Some(&VoiceOp::Stop(Some(Message::NoModel))), x.log.last());
}

// @Uat("VO-93")
#[test]
fn a_wait_for_the_models_room_is_not_the_recognizers_time() {
    for (engine, enhanced) in [(Engine::Base, false), (Engine::Fun, true)] {
        let mut x = executor(Field::Other);
        x.run = run_for(Field::Other, enhanced);
        x.finish_with = t("你好世界");
        x.push(VoiceEvent::Loading);
        x.push(VoiceEvent::Waiting);
        x.talk(10);
        let stop = x.now;
        x.push(VoiceEvent::UserStop { now: stop });
        x.tail();
        x.tick(stop + 60_000);
        assert!(!x.run.over(), "{engine:?}");
        x.push(VoiceEvent::Placed { now: stop + 60_000 });
        x.tick(stop + 74_999);
        assert!(!x.run.over(), "{engine:?}");
        x.push(loaded(engine));
        x.till_over();
        assert_eq!(vec![t("你好世界")], x.committed(), "{engine:?}");
    }
}

#[test]
fn the_models_not_in_15_s_after_their_room_came_are_given_up() {
    for stopped_first in [true, false] {
        let mut x = executor(Field::Other);
        x.push(VoiceEvent::Waiting);
        x.talk(10);
        let now = x.now;
        let (stop, placed) = (VoiceEvent::UserStop { now }, VoiceEvent::Placed { now });
        for e in if stopped_first { [stop, placed] } else { [placed, stop] } {
            x.push(e);
        }
        x.tick(now + 14_999);
        assert!(!x.run.over());
        x.tick(now + 15_000);
        assert!(x.run.over());
    }
}

#[test]
fn the_enhanced_voice_ticks_while_spoken_to_then_types_its_blocks() {
    let mut x = executor(Field::Chat);
    x.push(loaded(Engine::Fun));
    x.talk(40);
    assert!(x.fun_calls.contains(&FunCallKind::Tick { is_final: false }), "{:?}", x.fun_calls);
    assert!(x.log.iter().any(|o| matches!(o, VoiceOp::Show(s) if *s == t("你好世界"))));
    x.speaking = false;
    x.talk(10);
    let now = x.now;
    x.push(VoiceEvent::UserStop { now });
    x.till_over();
    assert_eq!(vec![t("你好世界")], x.committed());
    assert!(x.log.iter().any(|o| matches!(o, VoiceOp::Log(l) if l.starts_with("voice timing: engine=fun"))));
    // the talk line counts as the timing does
    assert!(x.talk_line().contains(" blocks=1 wholes=0 partEnds=1 "), "{}", x.talk_line());
    assert!(x.run.calibration_after().is_some_and(|c| c.samples == 1));
}

#[test]
fn the_polish_tagger_asked_of_the_platform_writes_as_it_would_in_process() {
    let said = t("今天天气很好我们去公园散步吧然后回家吃饭");
    let tags = common::tags(&common::golden());
    let fake = || Fake { ops: tags.ops.len(), afters: tags.afters.len() };
    let mut live = VoiceLive::new(Some(VoicePolishStream::new(tags.clone(), true, true)));
    let mut tagger = fake();
    live.heard(&said[..6], &mut tagger).unwrap();
    live.closed(&said, false, &mut tagger).unwrap();
    let expected = live.finish(&mut tagger).unwrap().unwrap();

    let mut x = executor(Field::Other);
    x.tagger = Some(fake());
    x.push(loaded_with(Engine::Base, true));
    x.talk(30);
    x.push(VoiceEvent::Partial(said[..6].to_vec()));
    x.speaking = false;
    x.finish_with = said;
    let now = x.now;
    x.push(VoiceEvent::UserStop { now });
    x.till_over();
    assert!(x.tagged > 0);
    // the fake's 。 beside another mark
    assert_eq!(vec![one_each(&expected)], x.committed());
    assert_eq!(Some(&VoiceOp::Stop(None)), x.log.last());
}

#[test]
fn the_polish_failing_shows_and_types_the_raw_text_and_says_so_once() {
    let mut x = executor(Field::Other);
    x.push(loaded_with(Engine::Base, true));
    x.talk(30);
    x.push(VoiceEvent::Partial(t("你好")));
    assert!(x.log.contains(&VoiceOp::Show(t("你好"))));
    x.speaking = false;
    x.finish_with = t("你好世界");
    let now = x.now;
    x.push(VoiceEvent::UserStop { now });
    x.till_over();
    assert_eq!(vec![t("你好世界")], x.committed());
    assert_eq!(Some(&VoiceOp::Stop(Some(Message::PolishFailed(PolishFailure::Run)))), x.log.last());
}

#[test]
fn leaving_the_field_types_what_was_heard_at_once_and_ends_saying_nothing() {
    let mut x = executor(Field::Other);
    x.push(loaded(Engine::Base));
    x.talk(20);
    x.push(VoiceEvent::Partial(t("你好")));
    x.push(VoiceEvent::Leaving);
    assert!(x.run.over());
    assert_eq!(vec![t("你好")], x.committed());
    assert_eq!(Some(&VoiceOp::Stop(None)), x.log.last());
}

#[test]
fn the_microphone_lost_in_the_tail_ends_the_capture_and_still_types() {
    let mut x = executor(Field::Other);
    x.push(loaded(Engine::Base));
    x.talk(20);
    x.finish_with = t("你好");
    let now = x.now;
    x.push(VoiceEvent::UserStop { now });
    x.push(VoiceEvent::Failed(Failure::MicrophoneLost));
    assert!(x.run.over());
    assert_eq!(vec![t("你好")], x.committed());
    assert_eq!(Some(&VoiceOp::Stop(Some(Message::PolishFailed(PolishFailure::Load)))), x.log.last());
}

#[test]
fn the_microphone_lost_while_spoken_into_ends_the_talk_saying_so() {
    let mut x = executor(Field::Other);
    x.push(loaded(Engine::Base));
    x.talk(5);
    x.push(VoiceEvent::Failed(Failure::MicrophoneLost));
    assert_eq!(Some(&VoiceOp::Stop(Some(Message::NoMicrophone))), x.log.last());
}

// the blocks read after the lift till the microphone closes
fn blocks_after_lift(at: impl Fn(i64, i64) -> Option<RecordTime>) -> usize {
    let mut x = executor(Field::Other);
    x.push(loaded(Engine::Base));
    x.talk(20);
    let now = x.now;
    x.push(VoiceEvent::UserStop { now: now - 200 });
    let mut n = 0;
    while !x.log.contains(&VoiceOp::StopMic) {
        n += 1;
        x.now += 100;
        let read = 1600 * (20 + n as i64 - 1);
        x.at = at(read, x.now);
        x.talk(0);
        let (samples, now) = (block(true), x.now);
        x.push(VoiceEvent::Pcm { samples, now, at: x.at });
        assert!(n < 50);
    }
    n
}

// @Uat("VO-23")
#[test]
fn the_record_time_counts_the_tail_from_the_finger_not_from_what_was_read() {
    let read_only = blocks_after_lift(|_, _| None);
    assert_eq!(4, read_only);
    // the record says its frame now: the lift fell 200 ms (3,200 frames) back
    let stamped = blocks_after_lift(|read, now| Some(RecordTime { frame_position: read, nano_time: now * 1_000_000 }));
    assert_eq!(1, stamped);
}

// the enhanced pack known from the press: what is said while its models load is scored for its cuts, not lost
#[test]
fn the_enhanced_packs_sound_is_scored_before_its_models_are_in() {
    for (enhanced, scored) in [(true, true), (false, false)] {
        let mut r = run_for(Field::Other, enhanced);
        let tone: Vec<f32> = (0..1600).map(|i| 0.1 * (i as f32 * 0.3).sin()).collect();
        let ops = r.push(VoiceEvent::Pcm { samples: tone, now: 100, at: None });
        let asks = ops
            .iter()
            .find_map(|o| match o {
                VoiceOp::RunVad(asks) => Some(asks),
                _ => None,
            })
            .expect("windows asked of silero");
        assert_eq!(scored, asks.iter().all(|a| a.odds.is_some()), "enhanced {enhanced}");
    }
}

// the enhanced voice's work still due when the field is left: the talk ends once, its Stop the last op
#[test]
fn leaving_mid_block_ends_the_enhanced_talk_once() {
    let mut x = executor(Field::Chat);
    x.push(loaded(Engine::Fun));
    x.talk(40);
    x.push(VoiceEvent::Leaving);
    assert!(x.run.over());
    let stops = x.log.iter().filter(|o| matches!(o, VoiceOp::Stop(_))).count();
    assert_eq!(1, stops, "{:?}", x.log);
    assert_eq!(Some(&VoiceOp::Stop(None)), x.log.last());
    let lines = x.log.iter().filter(|o| matches!(o, VoiceOp::Log(l) if l.starts_with("voice talk:"))).count();
    assert_eq!(1, lines);
}

// what the platform keeps to type itself when the run is too busy to be told of the leaving: what the leaving types
#[test]
fn the_leaving_text_is_what_leaving_then_types() {
    for (composes, as_it_goes) in [(true, true), (true, false), (false, false)] {
        let mut x = executor(Field::Other);
        x.run = run_as(Field::Other, false, composes, as_it_goes);
        x.push(loaded(Engine::Base));
        x.talk(20);
        x.push(VoiceEvent::Partial(t("你好")));
        x.push(VoiceEvent::Partial(t("你好世界")));
        let kept = x.run.leaving_text();
        assert!(kept.is_some(), "composes {composes} as it goes {as_it_goes}");
        x.push(VoiceEvent::Leaving);
        assert_eq!(kept.into_iter().collect::<Vec<_>>(), x.committed(), "composes {composes} as it goes {as_it_goes}");
        assert_eq!(None, x.run.leaving_text());
    }
}

// what the app took, or a field it may not go in, is not what leaving types: a leave that cannot wait reads it so
#[test]
fn the_leaving_text_follows_the_app_taking_it_and_the_field() {
    let heard = |x: &mut Executor| {
        x.push(loaded(Engine::Base));
        x.talk(20);
        x.push(VoiceEvent::Partial(t("你好世界")));
        assert!(x.run.leaving_text().is_some());
    };
    for how in [Taken::Gone, Taken::Left] {
        let mut x = executor(Field::Other);
        x.run = run_as(Field::Other, false, true, true);
        heard(&mut x);
        x.push(VoiceEvent::Taken(how));
        assert_eq!(None, x.run.leaving_text(), "{how:?}");
    }
    let mut x = executor(Field::Other);
    heard(&mut x);
    x.push(VoiceEvent::FieldInfo { same_field: true, password: true, owns_composing: true });
    assert_eq!(None, x.run.leaving_text(), "a password field");
}

fn enhanced_executor(polish: bool) -> Executor {
    let mut x = executor(Field::Other);
    x.run = run_for(Field::Other, true);
    x.push(loaded_with(Engine::Fun, polish));
    x
}

// tick's give-up for the enhanced voice: before its release the base's, after it the talk's own clock, asked again
// till it says overdue; overdue or its work done, given up and FINISH_MS more
// @Uat("VO-63")
#[test]
fn the_enhanced_voice_gives_up_by_its_release_and_its_clock() {
    struct Row {
        why: &'static str,
        tail: bool,
        done: bool,
        // after the stop: the tick, and whether the talk is over then
        ticks: &'static [(i64, bool)],
        end: Message,
    }
    let rows = [
        Row {
            why: "not released (the tail's read never through the VAD): the base's give-up, what was heard typed",
            tail: false,
            done: false,
            ticks: &[(14_999, false), (15_000, true)],
            end: Message::CutShort,
        },
        Row {
            why: "released, not overdue: asked again a second on, then given up",
            tail: true,
            done: false,
            ticks: &[(15_000, false), (15_999, false), (16_000, false), (30_999, false), (31_000, true)],
            end: Message::CutShort,
        },
        Row {
            why: "released, overdue: given up at once",
            tail: true,
            done: false,
            ticks: &[(20_000, false), (34_999, false), (35_000, true)],
            end: Message::CutShort,
        },
        Row {
            why: "its work done, the polish not: given up at once",
            tail: true,
            done: true,
            ticks: &[(15_000, false), (29_999, false), (30_000, true)],
            end: Message::Nothing,
        },
    ];
    for row in rows {
        let mut x = enhanced_executor(row.done);
        x.tagger_silent = row.done;
        x.talk(40);
        x.fun_silent = !row.done;
        let stop = x.now;
        x.push(VoiceEvent::UserStop { now: stop });
        if row.tail {
            x.tail();
            assert!(x.now - stop < 1_000, "{}: the tail ran to {}", row.why, x.now - stop);
        } else {
            x.vad_silent = true;
            x.talk(1);
        }
        for &(after, over) in row.ticks {
            x.tick(stop + after);
            assert_eq!(over, x.run.over(), "{}: at {after}", row.why);
        }
        assert_eq!(Some(&VoiceOp::Stop(Some(row.end))), x.log.last(), "{}", row.why);
        assert_eq!(row.end == Message::CutShort, !x.committed().is_empty(), "{}", row.why);
    }
}

// the enhanced pack known from the press: its models coming in go on with the odds scored so far
#[test]
fn the_enhanced_packs_odds_go_on_through_its_models_coming_in() {
    let mut x = executor(Field::Other);
    x.run = run_for(Field::Other, true);
    x.talk(5);
    x.push(loaded(Engine::Fun));
    x.talk(5);
    let scored: usize = x
        .log
        .iter()
        .map(|o| match o {
            VoiceOp::RunVad(asks) => asks.iter().filter(|a| a.odds.is_some()).count(),
            _ => 0,
        })
        .sum();
    x.push(VoiceEvent::Leaving);
    assert!(x.talk_line().contains(&format!(" oddsSpeech={scored} ")), "{scored}: {}", x.talk_line());
}

// the microphone stopped for the enhanced voice falling behind: 识别中… first, the notice in its place, then the end
#[test]
fn the_enhanced_voice_stopping_itself_says_so_after_recognizing() {
    let mut x = executor(Field::Other);
    x.run = run_for(Field::Other, true);
    x.fun_silent = true;
    x.push(loaded_fun(Engine::Fun, false, FunConfig { behind_ms: 1, stop_ms: 2, ..FunConfig::default() }));
    // a part ends at the pause, its recognition never back
    x.talk(20);
    x.speaking = false;
    x.talk(20);
    let at = |op: &VoiceOp| x.log.iter().position(|o| o == op);
    let notice = at(&VoiceOp::Hint(Hint::Notice(youmo_voice::fun::talk::FunNotice::Stopped))).expect("the notice");
    assert!(at(&VoiceOp::Hint(Hint::Recognizing)).expect("recognizing") < notice);
    assert!(!x.log[..notice].iter().any(|o| matches!(o, VoiceOp::Stop(_))));
}

// a talk ended before its text came: its line says how, and whether anything went in
#[test]
fn the_talk_line_of_a_talk_cut_short_says_whether_it_typed() {
    let cases = [
        (VoiceEvent::Leaving, true, "end=closed", 1),
        (VoiceEvent::UserCancel, true, "end=cancelled", 0),
        (VoiceEvent::Failed(Failure::Recognition), true, "end=failed", 1),
        (VoiceEvent::Failed(Failure::Recognition), false, "end=failed", 0),
    ];
    for (event, heard, end, typed) in cases {
        let mut x = executor(Field::Other);
        x.push(loaded(Engine::Base));
        x.talk(20);
        if heard {
            x.push(VoiceEvent::Partial(t("你好")));
        }
        x.push(event);
        let line = x.talk_line();
        assert!(line.contains(end) && line.ends_with(&format!("typed={typed}")), "{line}");
    }
}

// @Uat("VO-86")
#[test]
fn marks_as_spaces_types_spaces_and_no_end_mark_whatever_the_end_setting() {
    for field in [Field::Other, Field::Chat, Field::Line] {
        let mut x = executor(field);
        x.run = run_with(field, false, true, false, Sensitivity::Normal, true);
        x.push(loaded(Engine::Base));
        x.talk(20);
        x.speaking = false;
        x.finish_with = t("你好，世界。今天3.5度？");
        let now = x.now;
        x.push(VoiceEvent::UserStop { now });
        x.till_over();
        assert_eq!(vec![t("你好 世界 今天3.5度")], x.committed(), "{field:?}");
    }
}

// @Uat("VO-86")
#[test]
fn marks_as_spaces_on_the_enhanced_voice_too() {
    let mut x = executor(Field::Other);
    x.run = run_with(Field::Other, true, true, false, Sensitivity::Normal, true);
    x.push(loaded(Engine::Fun));
    x.finish_with = t("你好，世界。");
    x.talk(40);
    x.speaking = false;
    x.talk(10);
    let now = x.now;
    x.push(VoiceEvent::UserStop { now });
    x.till_over();
    let typed = lossy(&x.committed().concat());
    assert!(typed.starts_with("你好 世界"), "{typed:?}");
    assert!(!typed.contains(['，', '。']) && !typed.ends_with(' '), "{typed:?}");
}

// odds of 0.2 while speaking: under 标准's 0.35, over 很高's 0.15
// @Uat("VO-85")
#[test]
fn the_sensitivity_sets_the_enhanced_voices_cut() {
    for (sensitivity, typed) in [(Sensitivity::Normal, false), (Sensitivity::High, false), (Sensitivity::Higher, true)]
    {
        let mut x = executor(Field::Other);
        x.odds = 0.2;
        x.run = run_with(Field::Other, true, true, false, sensitivity, false);
        x.push(loaded(Engine::Fun));
        x.talk(40);
        x.speaking = false;
        x.talk(10);
        let now = x.now;
        x.push(VoiceEvent::UserStop { now });
        x.till_over();
        assert_eq!(typed, !x.committed().is_empty(), "{sensitivity:?}: {:?}", x.fun_calls);
    }
}

// sent in the pause, before the block closes: neither the clause it then types nor the end it holds comes back
// @Uat("VO-29")
#[test]
fn a_message_sent_before_the_enhanced_block_closes_is_not_typed_again() {
    for silent in [7, 9, 11] {
        let mut x = executor(Field::Chat);
        x.run = run_as(Field::Chat, true, true, true);
        x.finish_with = t("今天天气很好，我们去公园吧。");
        x.push(loaded(Engine::Fun));
        x.talk(20);
        x.speaking = false;
        x.talk(silent);
        assert!(x.log.iter().any(|o| matches!(o, VoiceOp::Show(s) if *s == x.finish_with)), "{silent}: {:?}", x.log);
        x.push(VoiceEvent::Taken(Taken::Gone));
        let sent = x.log.len();
        x.talk(20);
        let again = |o: &&VoiceOp| match o {
            VoiceOp::Compose { typed, composing } => !typed.is_empty() || !composing.is_empty(),
            _ => false,
        };
        assert_eq!(None, x.log[sent..].iter().find(again), "{silent}");
        // what is said next is typed whole
        x.finish_with = t("到了叫我。");
        x.speaking = true;
        x.talk(20);
        let now = x.now;
        x.push(VoiceEvent::UserStop { now });
        x.speaking = false;
        x.till_over();
        assert_eq!(vec![t("到了叫我")], x.committed(), "{silent}");
    }
}

struct NoTags;

impl Tagger for NoTags {
    fn labels(&mut self, _text: &[u32]) -> Option<youmo_voice::polish::Labels> {
        None
    }
}

#[test]
fn what_went_reaches_past_the_block_that_closes_only_while_more_is_unclosed() {
    let went = |live: &mut VoiceLive, shown: &str| {
        live.heard(&t(shown), &mut NoTags).unwrap();
        let mark = live.mark();
        live.restart(1, Some(&mark));
    };
    let text = |h: Option<youmo_voice::live::Heard>| String::from_utf16_lossy(&h.unwrap().text);
    let none = &mut NoTags;
    let mut two = VoiceLive::new(None);
    went(&mut two, "我到了。你在哪里");
    assert_eq!("", text(two.closed_in_part(&t("我到了。"), false, none)));
    assert_eq!("", text(two.heard(&t("你在哪里"), none)));
    assert_eq!("我在门口", text(two.heard(&t("你在哪里我在门口"), none)));
    // the last of it closed shorter than it showed: the next words are all new
    let mut one = VoiceLive::new(None);
    went(&mut one, "我到了吗");
    assert_eq!("", text(one.closed(&t("我到了"), false, none)));
    assert_eq!("吗", text(one.heard(&t("吗"), none)));
}

// the block's own recognition writes it another way than the live text did: it went all the same, and what went after it
#[test]
fn what_went_is_not_heard_again_however_the_closed_block_writes_it() {
    let text = |h: Option<youmo_voice::live::Heard>| String::from_utf16_lossy(&h.unwrap().text);
    let none = &mut NoTags;
    for (sent, blocks, rest) in [
        ("我到了。你在哪里", &["我到啦。"][..], "你在哪里"),
        ("我到了。你在哪里", &["我到了，"], "你在哪里"),
        ("我到了。你在哪里", &["我到"], "你在哪里"),
        ("我到了\u{2063}你在哪里", &["我到啦。"], "你在哪里"),
        ("今天天气很好，我们一起去公园玩吧然后吃饭", &["今天天气真好。"], "我们一起去公园玩吧然后吃饭"),
        ("今天天气很好，我们去公园玩吧。然后吃饭", &["今天天气真好。", "我们去公园完吧，"], "然后吃饭"),
    ] {
        // live, before the block closes, and once it has
        for closed in [false, true] {
            let mut live = VoiceLive::new(None);
            live.heard(&t(sent), none).unwrap();
            let mark = live.mark();
            live.restart(1, Some(&mark));
            if !closed {
                assert_eq!("", text(live.heard(&t(blocks[0]), none)), "{sent}: {blocks:?} live");
                continue;
            }
            for block in blocks {
                assert_eq!("", text(live.closed_in_part(&t(block), false, none)), "{sent}: {block}");
            }
            assert_eq!("", text(live.heard(&t(rest), none)), "{sent}: {blocks:?}");
            assert_eq!("快来", text(live.closed(&t(&format!("{rest}快来")), false, none)), "{sent}: {blocks:?}");
        }
        // closed before the restart came: the same
        let mut live = VoiceLive::new(None);
        live.heard(&t(sent), none).unwrap();
        let mark = live.mark();
        for block in blocks {
            live.closed_in_part(&t(block), false, none).unwrap();
        }
        live.heard(&t(rest), none).unwrap();
        live.restart(1, Some(&mark));
        assert_eq!("", text(live.heard(&t(rest), none)), "{sent}: {blocks:?} told late");
        assert_eq!("快来", text(live.heard(&t(&format!("{rest}快来")), none)), "{sent}: {blocks:?} told late");
    }
    // another's words, though as short
    let mut live = VoiceLive::new(None);
    live.heard(&t("我到了你在哪里"), none).unwrap();
    let mark = live.mark();
    live.restart(1, Some(&mark));
    assert_eq!("快来吧", text(live.closed_in_part(&t("快来吧"), false, none)));
}

// recognized as the app took the text, its Show still to be done: it neither went with that text nor counts as typed
// @Uat("VO-29")
#[test]
fn what_had_not_shown_as_the_app_took_the_text_is_typed_after_it() {
    let endpoint = |s: &str| VoiceEvent::Endpoint {
        result: SegmentResult { text: t(s), first_time: Some(0.1) },
        heard: Heard { nbest: vec![t(s)], scores: vec![0.0], text: t(s) },
    };
    for as_it_goes in [false, true] {
        for how in [Taken::Left, Taken::Gone] {
            // the unseen Shows: more of the segment, its close, or that and the next one's start
            for (unseen, rest) in [
                (vec![VoiceEvent::Partial(t("今天天气不错"))], "不错"),
                (vec![VoiceEvent::Partial(t("今天天气不")), VoiceEvent::Partial(t("今天天气不错"))], "不错"),
                (vec![endpoint("今天天气不错。")], "不错。"),
                (vec![endpoint("今天天气不错。"), VoiceEvent::Partial(t("走吧"))], "不错。走吧"),
            ] {
                let mut x = executor(Field::Other);
                x.run = run_as(Field::Other, false, true, as_it_goes);
                x.push(loaded(Engine::Base));
                x.talk(20);
                x.push(VoiceEvent::Partial(t("今天天气")));
                let count = unseen.len();
                for e in unseen {
                    x.push(e);
                }
                let taken = x.log.len();
                x.push(VoiceEvent::TakenUnseen { how, unseen: count });
                let shown: Vec<Text> = x.log[taken..]
                    .iter()
                    .filter_map(|o| match o {
                        VoiceOp::Compose { typed, composing } => Some([&typed[..], composing].concat()),
                        _ => None,
                    })
                    .collect();
                assert_eq!(vec![t(rest)], shown, "{how:?} {as_it_goes}");
                x.push(VoiceEvent::Leaving);
                let typed: Vec<Text> = x.log[taken..]
                    .iter()
                    .filter_map(|o| match o {
                        VoiceOp::Compose { typed, .. } | VoiceOp::Commit(typed) => Some(typed.clone()),
                        _ => None,
                    })
                    .collect();
                assert_eq!(
                    rest.trim_end_matches('。'),
                    lossy(&typed.concat()).trim_end_matches('。'),
                    "{how:?} {as_it_goes}"
                );
            }
        }
    }
}

// the polish not answered yet as the field goes: of what had not shown, or of what was heard after it before that
// @Uat("VO-29")
#[test]
fn what_had_not_shown_is_what_leaving_types_before_the_polish_answers() {
    for asked_before in [false, true] {
        for (how, unseen, rest) in [(Taken::Left, 1, "不错"), (Taken::Gone, 1, "不错"), (Taken::Gone, 0, "")] {
            let tags = common::tags(&common::golden());
            let mut x = executor(Field::Other);
            x.tagger = Some(Fake { ops: tags.ops.len(), afters: tags.afters.len() });
            x.push(loaded_with(Engine::Base, true));
            x.talk(20);
            x.push(VoiceEvent::Partial(t("今天天气")));
            x.push(VoiceEvent::Partial(t("今天天气不错")));
            x.tagger_silent = true;
            if asked_before {
                x.push(VoiceEvent::Partial(t("今天天气不错我们")));
            }
            let asked = matches!(x.log.last(), Some(VoiceOp::RunTagger(_)));
            assert_eq!(asked_before, asked, "{how:?}");
            x.push(VoiceEvent::TakenUnseen { how, unseen });
            let asks = matches!(x.log.last(), Some(VoiceOp::RunTagger(_)));
            assert_eq!(asked_before || unseen > 0, asks, "{how:?}");
            let left = lossy(&x.run.leaving_text().unwrap_or_default());
            assert_eq!(rest, left.trim_end_matches('。'), "{how:?} asked before: {asked_before}");
        }
    }
}

// input restarted with no cursor told leaves the text in the field: what the polish makes of it later is not typed over it
// @Uat("VO-29")
#[test]
fn text_left_in_the_field_is_not_typed_again_however_it_is_written_later() {
    for (left, then, typed) in [
        ("今天天气很好我们去", "今天天气很好，我们去公园", "公园"),
        ("下午三点二十去开会", "下午3:20去开会带上材料", "带上材料"),
        ("我我我觉得可以", "我觉得可以但是要快", "但是要快"),
        ("hello", "hello world", " world"),
        ("hel", "hello world", "lo world"),
        ("今天天气很好", "今天天气很好，我们去公园", "，我们去公园"),
        ("今天天气很好，", "今天天气很好，我们去公园", "我们去公园"),
        ("OK,", "OK, thanks", " thanks"),
    ] {
        for (as_it_goes, spaces) in [(false, false), (true, false), (false, true), (true, true)] {
            // in the field as it was left, whatever its marks are given out as
            let typed = if spaces && left == "今天天气很好，" { " 我们去公园" } else { typed };
            let typed = if spaces { typed.replace('，', " ") } else { typed.to_string() };
            let mut x = executor(Field::Chat);
            x.run = run_with(Field::Chat, false, true, as_it_goes, Sensitivity::Normal, spaces);
            x.push(loaded(Engine::Base));
            x.talk(20);
            x.push(VoiceEvent::Partial(t(left)));
            x.push(VoiceEvent::Taken(Taken::Left));
            assert_eq!(None, x.run.leaving_text(), "{left}");
            x.finish_with = t(then);
            x.push(VoiceEvent::Partial(t(then)));
            let shown = x.log.iter().rev().find_map(|o| if let VoiceOp::Show(s) = o { Some(s.clone()) } else { None });
            let kept = if spaces { left.trim_end_matches(['，', ',']) } else { left };
            assert!(shown.as_ref().is_some_and(|s| s.starts_with(&t(kept))), "the card keeps {left}: {shown:?}");
            let now = x.now;
            x.push(VoiceEvent::UserStop { now });
            x.till_over();
            assert_eq!(vec![t(&typed)], x.committed(), "{left} as it goes {as_it_goes} spaces {spaces}");
        }
    }
}

// the segment closes on what was left, its mark told only now, and the next one follows
// @Uat("VO-29")
#[test]
fn the_mark_that_ends_what_was_left_goes_in_with_what_follows() {
    for (left, closed, next, typed) in
        [("今天天气很好", "今天天气很好，", "我们去公园", "，我们去公园"), ("hello", "hello", "world", " world")]
    {
        let mut x = executor(Field::Chat);
        x.run = run_as(Field::Chat, false, true, false);
        x.push(loaded(Engine::Base));
        x.talk(20);
        x.push(VoiceEvent::Partial(t(left)));
        x.push(VoiceEvent::Taken(Taken::Left));
        let result = SegmentResult { text: t(closed), first_time: Some(0.1) };
        let heard = Heard { nbest: vec![t(closed)], scores: vec![0.0], text: t(closed) };
        x.push(VoiceEvent::Endpoint { result, heard });
        x.finish_with = t(next);
        x.push(VoiceEvent::Partial(t(next)));
        let now = x.now;
        x.push(VoiceEvent::UserStop { now });
        x.till_over();
        assert_eq!(vec![t(typed)], x.committed(), "{left}");
    }
}

// the phone's heat is read as the models come in: told before them it holds for the talk
#[test]
fn a_hot_phone_told_before_the_models_ticks_nothing_live() {
    for before in [true, false] {
        let mut x = executor(Field::Other);
        x.run = run_for(Field::Other, true);
        if before {
            x.push(VoiceEvent::Heat(Tier::PartByPart));
        }
        x.push(loaded(Engine::Fun));
        if !before {
            x.push(VoiceEvent::Heat(Tier::PartByPart));
        }
        x.talk(40);
        assert!(!x.fun_calls.contains(&FunCallKind::Tick { is_final: false }), "{before}: {:?}", x.fun_calls);
        let hot = x.log.iter().filter(|o| matches!(o, VoiceOp::Hint(Hint::Notice(FunNotice::Hot)))).count();
        assert_eq!(1, hot, "{before}");
    }
}

// the polish failed after a number was typed in digits: found again in what the recognizer said
// @Uat("VO-29")
#[test]
fn what_follows_a_number_typed_in_digits_is_typed_once() {
    for (typed, raw, rest) in [
        ("共12.3万人。", "共十二万三千人再见", "再见"),
        ("共1.2万人。", "共一万二人再见", "再见"),
        ("有1.2亿，", "有一亿二千万然后", "然后"),
        ("涨了1/3，", "涨了三分之一然后", "然后"),
        ("比分3:2，", "比分三比二然后", "然后"),
        ("共5万，", "共五万三个人", "三个人"),
        ("共5万，三个人", "共五万三个人来", "来"),
        ("到了8:05，", "到了八点五分走吧", "走吧"),
        ("占50%。", "占百分之五十再见", "再见"),
    ] {
        let mut talk = VoiceTalk::new(true, VoiceWriting::none());
        let heard = |s: &str, settled: usize, raw: bool| youmo_voice::live::Heard::new(t(s), settled, raw, 0, None);
        assert_eq!(t(typed).len(), talk.heard(&heard(typed, t(typed).len(), false), true).typed.len(), "{typed}");
        assert_eq!(Some(t(rest)), talk.rest(Some(&t(raw)), true), "{typed}");
    }
}

// 悬浮语音键盘: a press opens the microphone before it is known to be a tap; told before the models come in or after,
// the talk types what is settled as one begun so
// @Uat("VO-127")
#[test]
fn a_press_found_a_tap_goes_on_as_a_talk_that_types_as_it_goes() {
    #[derive(Clone, Copy)]
    enum Told {
        FromTheStart,
        BeforeLoaded,
        AfterLoaded,
        Never,
    }
    let typed_as_said = |told: Told| {
        let mut x = executor(Field::Other);
        x.run = run_as(Field::Other, false, true, matches!(told, Told::FromTheStart));
        if matches!(told, Told::BeforeLoaded) {
            x.push(VoiceEvent::GoesOn);
        }
        x.push(loaded(Engine::Base));
        if matches!(told, Told::AfterLoaded) {
            x.push(VoiceEvent::GoesOn);
        }
        x.talk(20);
        for s in ["今天天气很好。", "我们去公园"] {
            let result = SegmentResult { text: t(s), first_time: Some(0.1) };
            x.push(VoiceEvent::Endpoint { result, heard: Heard { nbest: vec![t(s)], scores: vec![0.0], text: t(s) } });
        }
        let typed = |o: &VoiceOp| if let VoiceOp::Compose { typed, .. } = o { Some(typed.clone()) } else { None };
        x.log.iter().filter_map(typed).collect::<Vec<_>>().concat()
    };
    let begun_so = typed_as_said(Told::FromTheStart);
    assert!(!begun_so.is_empty());
    assert_eq!(begun_so, typed_as_said(Told::BeforeLoaded));
    assert_eq!(begun_so, typed_as_said(Told::AfterLoaded));
    assert!(typed_as_said(Told::Never).is_empty(), "held, all of it goes in at the lift");
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A talk through [VoiceRun] with a fake executor: each op done as a platform would, the models' answers made up.

mod common;

use common::Fake;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use youmo_engine::voice::homophones::VoiceHomophones;
use youmo_voice::choice::{Heard, Language};
use youmo_voice::end::{Field, Mode};
use youmo_voice::fun::config::FunConfig;
use youmo_voice::fun::talk::{FunCallKind, FunResult};
use youmo_voice::fun::timing::CalibrationState;
use youmo_voice::jtext::Text;
use youmo_voice::live::VoiceLive;
use youmo_voice::polish::{Tagger, VoicePolishStream};
use youmo_voice::run::*;
use youmo_voice::segments::SegmentResult;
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
    let config = RunConfig {
        as_it_goes: false,
        composes: true,
        end_mark: Mode::Auto,
        field,
        polish_hinted: Vec::new(),
        enhanced,
    };
    VoiceRun::new(config, Box::new(NoLanguage))
}

fn loaded(engine: Engine) -> VoiceEvent {
    loaded_with(engine, false)
}

fn loaded_with(engine: Engine, polish: bool) -> VoiceEvent {
    VoiceEvent::Loaded(Box::new(Loaded {
        engine,
        polish: polish.then(|| (common::tags(&common::golden()), true)),
        fun_marks_strip: false,
        writing: VoiceWriting::none(),
        homophones: Arc::new(VoiceHomophones::none()),
        blocked: Vec::new(),
        held: HashSet::new(),
        fun: FunConfig::default(),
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
}

impl Executor {
    fn push(&mut self, event: VoiceEvent) {
        let mut queue = vec![event];
        while let Some(e) = queue.pop() {
            for op in self.run.push(e) {
                match &op {
                    VoiceOp::RunVad(asks) => queue.insert(
                        0,
                        VoiceEvent::Vad(
                            asks.iter()
                                .map(|a| VadAnswer {
                                    speech: Some(self.speaking),
                                    odds: a.odds.as_ref().map(|_| if self.speaking { 0.9 } else { 0.05 }),
                                })
                                .collect(),
                        ),
                    ),
                    VoiceOp::FeedStream(s) => self.fed += s.len(),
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
                        let result = FunResult { text: t("你好世界"), ms: 50, hit_cap: false };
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

#[test]
fn the_models_never_coming_in_give_up_after_15_s() {
    let mut x = executor(Field::Other);
    x.talk(10);
    let now = x.now;
    x.push(VoiceEvent::UserStop { now });
    x.push(VoiceEvent::Tick { now: now + 14_999 });
    assert!(!x.run.over());
    x.push(VoiceEvent::Tick { now: now + 15_000 });
    assert_eq!(Some(&VoiceOp::Stop(Some(Message::Nothing))), x.log.last());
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
    assert_eq!(vec![expected], x.committed());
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

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! One talk as events in and ops out (`VoiceListener`'s and `VoiceSession`'s decisions): the platform pushes what
//! happened ([VoiceEvent]) and does what it is told ([VoiceOp]), in order, each model's answer pushed back as the
//! next event. Nothing here touches the microphone or runs a model, and the platform keeps no voice state: the audio
//! a Fun block is recognized from again stays here, a call's samples copied into its op.

use crate::choice::{self, Language, Talk};
use crate::end::{self, Field, Mode};
use crate::fun::blocking::FunBlocking;
use crate::fun::config::FunConfig;
use crate::fun::talk::{FunCall, FunCtx, FunNotice, FunOut, FunResult, FunStep, FunTalk, FunWords};
use crate::fun::timing::{CalibrationState, Tier};
use crate::jtext::{Text, trim_end};
use crate::live::{Heard, Mark, VoiceLive};
use crate::polish::{Labels, Tagger, VoicePolishStream, VoicePolishTags, unmarked};
use crate::quiet::{Sensitivity, VoiceQuiet};
use crate::segments::{SegmentResult, VoiceSegments};
use crate::session;
use crate::sound::{Stamp, VoiceCaptureEnd, VoiceOdds, VoiceOnset, VoiceRead};
use crate::talk::VoiceTalk;
use crate::writing::VoiceWriting;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use youmo_engine::voice::homophones::{PROMPT_WORDS, VoiceHomophones};

pub const SAMPLE_RATE: i32 = 16_000;
/// silero's window at 16 kHz; reads are cut to it here, whatever block the platform pushes.
pub const WINDOW: usize = 512;
/// Zeros after the speech so the base recognizer's last chunk (1.92 s) is decoded, plus half a second; shorter lost the
/// last character more often. Changing it requires raising `voice.minVersion` (app/packs.properties): it holds only for
/// the pack's encoder chunk, and an older pack would still be Ready.
pub const TAIL_PADDING: usize = (SAMPLE_RATE * 242 / 100) as usize;
/// Windows the base recognizer is fed before its answers are waited for, a read's worth: an endpoint is told without
/// where it was, so the sound held back while the models loaded, fed at once, would put the next segment's start at its end.
const FED_AT_ONCE: usize = 4;
const FINISH_MS: i64 = 15_000;
// what measures ends within seconds of a talk's begin; a load of its own stuck would hold the room for good
const ROOM_MS: i64 = 120_000;
// Shows a keyboard's thread can be behind by; the texts of a long talk are not all kept
const UNSEEN_KEPT: usize = 64;
const OVERDUE_ASK_MS: i64 = 1_000;
/// Samples heard before the models come when they are at hand already: below it nothing waited for them.
const BACKLOG: i64 = SAMPLE_RATE as i64 / 4;
const LEVEL_EVERY: u32 = 3;
// speech at a phone's distance is some 0.05 to 0.2: scaled so that reads as most of the way
const LEVEL_SCALE: f32 = 5.0;
// two seconds of the microphone's buffer, as the capture asks for
const BUFFER_FRAMES: i32 = SAMPLE_RATE * 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    /// X-ASR's streaming recognizer, segments closed at its endpoints.
    Base,
    /// Fun-ASR-Nano, recognized again as blocks grow.
    Fun,
}

/// What the talk is told before anything: the field and the settings.
#[derive(Clone, Debug)]
pub struct RunConfig {
    /// Typing as it is said (the field's composing text is voice's); the rest composes.
    pub as_it_goes: bool,
    /// Not in a password, nor over a word the field composes already.
    pub composes: bool,
    pub end_mark: Mode,
    pub field: Field,
    /// The polish failures already told while the process lives: each said once.
    pub polish_hinted: Vec<PolishFailure>,
    /// The voice pack is the enhanced one, known before its models are in: the sound from the press scored for its cuts.
    pub enhanced: bool,
    /// 灵敏度: silero's threshold for both voices.
    pub sensitivity: Sensitivity,
    /// 标点换成空格: no end mark either.
    pub marks_as_spaces: bool,
}

/// The models read in, and what the talk is written with.
pub struct Loaded {
    pub engine: Engine,
    /// The polish model's tags and its guard; none: it did not load.
    pub polish: Option<(VoicePolishTags, bool)>,
    /// Fun-ASR's own marks taken out for the polish's.
    pub fun_marks_strip: bool,
    pub writing: VoiceWriting,
    pub homophones: Arc<VoiceHomophones>,
    pub blocked: Vec<Text>,
    /// 生僻字屏蔽's held characters.
    pub held: HashSet<Text>,
    pub fun: FunConfig,
    pub calibration: CalibrationState,
}

/// silero's answers for a [VoiceOp::RunVad]'s windows, in order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VadAnswer {
    /// The base detector's; none: no detector, or it failed.
    pub speech: Option<bool>,
    /// The cut odds' score for a window asked one; below 0 the model failed.
    pub odds: Option<f32>,
}

/// What the app did to what voice composed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    /// The cursor moved or input restarted: composed anew where the cursor is.
    Away,
    /// Left as text, counted as typed.
    Left,
    /// Sent or cleared: what is said next is a new utterance.
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    NoModel,
    /// The microphone did not open.
    NoMicrophone,
    /// A read failed while recording: once stopped, the tail ends there and what was said is still typed.
    MicrophoneLost,
    Recognition,
    FunUnavailable,
}

/// The record's position on the monotonic clock as the platform last read it, so the tail counts from the finger
/// and not from the capture path's latency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordTime {
    pub frame_position: i64,
    pub nano_time: i64,
}

pub enum VoiceEvent {
    /// The models have to be read in first.
    Loading,
    /// The models cannot be read in yet, another's being in their room (HarmonyOS's 测速): however long that takes is not
    /// the recognizer's time, so nothing is given up till [VoiceEvent::Placed].
    Waiting,
    /// The room is the talk's, the models read in from here.
    Placed {
        now: i64,
    },
    Loaded(Box<Loaded>),
    /// The microphone's samples, as read; [now] the platform's monotonic ms; [at] none where the record has no time.
    Pcm {
        samples: Vec<f32>,
        now: i64,
        at: Option<RecordTime>,
    },
    Vad(Vec<VadAnswer>),
    /// The base stream decoded, no endpoint.
    Partial(Text),
    /// The base stream at an endpoint, reset after it; [heard] its n-best.
    Endpoint {
        result: SegmentResult,
        heard: choice::Heard,
    },
    /// The base stream's last decode after [VoiceOp::FinishStream].
    Final {
        result: SegmentResult,
        heard: choice::Heard,
    },
    /// A [VoiceOp::DecodeFun] answered; none: aborted or failed. [paced]: the phone was told how fast to run it.
    FunText {
        result: Option<FunResult>,
        paced: bool,
        now: i64,
    },
    /// A [VoiceOp::RunTagger] answered; none: the polish failed on it.
    Tagged(Option<Labels>),
    Tick {
        now: i64,
    },
    /// Begun by a press not known yet to be a tap: it was one, and the talk goes on as [RunConfig::as_it_goes].
    GoesOn,
    /// Lifted, or tapped to end: the tail is heard out, what was said typed once recognized.
    UserStop {
        now: i64,
    },
    /// Tapped to end at once: what shows is typed now; what was said while the models loaded, or on a hot phone, and
    /// shows nowhere yet is recognized first.
    UserTypeShown {
        now: i64,
    },
    /// Another field, the keyboard gone, slid away to cancel.
    UserCancel,
    /// Another app took the sound (a call ringing): no tail, what was said still typed.
    Interrupted {
        now: i64,
    },
    /// The field is being left, its connection about to go: what was heard is typed now.
    Leaving,
    FieldInfo {
        same_field: bool,
        password: bool,
        owns_composing: bool,
    },
    Taken(Taken),
    /// [VoiceEvent::Taken] where the last [unseen] of the talk's [VoiceOp::Show]s, and what composed with them, were still
    /// to be done and never will be: only what showed before them went.
    TakenUnseen {
        how: Taken,
        unseen: usize,
    },
    Failed(Failure),
    /// The phone's heat, as the platform reads it.
    Heat(Tier),
}

/// The status line's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    Loading,
    Loaded,
    /// The first sample not zero: 正在听.
    Ready,
    /// 2 s of zeroes: 麦克风没有声音.
    Silent,
    Recognizing,
    Notice(FunNotice),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PolishFailure {
    /// Its model not read in.
    Load,
    /// Failing on this talk.
    Run,
}

/// Shown a moment as the talk ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    Nothing,
    CutShort,
    PolishFailed(PolishFailure),
    NoModel,
    NoMicrophone,
    RecognitionFailed,
    FunUnavailable,
    /// The field was left before what was said could be typed into it.
    FieldLeft,
}

/// A window for silero: [for_silero] for the base detector, [odds] for the cut odds when it scores one.
#[derive(Clone, Debug, PartialEq)]
pub struct VadAsk {
    pub for_silero: Vec<f32>,
    pub odds: Option<Vec<f32>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum VoiceOp {
    /// Answered whatever it asks; with nothing to ask, only to be told once the ops before it are answered.
    RunVad(Vec<VadAsk>),
    FeedStream(Vec<f32>),
    /// The padding fed as zeroes, the input finished and decoded: told as [VoiceEvent::Final].
    FinishStream {
        padding: usize,
    },
    DecodeFun(FunCall),
    /// The Fun call under way returns soon with none.
    AbortFun,
    /// The polish tagger's labels for these code points.
    RunTagger(Vec<u32>),
    /// The card's text.
    Show(Text),
    /// Typed as said into the field, then what composes after it.
    Compose {
        typed: Text,
        composing: Text,
    },
    Commit(Text),
    Level(f32),
    Hint(Hint),
    /// The microphone closes.
    StopMic,
    /// The talk is over; the models are let go.
    Stop(Option<Message>),
    /// A line of numbers alone (`voice talk:`, `voice timing:`, `voice capture:`, `voice segments:`): HarmonyOS logs it
    /// public, as Android's `voice talk:` is in every build, so nothing said, nor any word of the user's, goes in it.
    Log(String),
}

// a polish step waiting its turn: each in order, the user words' put in as they were when it came
enum Step {
    Heard(Text, Vec<Text>),
    /// Held for a seam, and whether more of what showed is unclosed yet.
    Closed(Text, bool, bool, Vec<Text>),
    Finish(Vec<Text>),
}

// what came out of the capture after the VAD, held till the models are in
enum Fed {
    Window(Vec<f32>, f32, i64),
    Drained(i64),
}

// the talk before a Show, for one never done
struct Before {
    talk: VoiceTalk,
    up_to: Option<Mark>,
}

// the tagger's answers this step needs; one missing is asked of the platform
#[derive(Default)]
struct Answers {
    known: HashMap<Vec<u32>, Labels>,
    failed: HashSet<Vec<u32>>,
    asked: Option<Vec<u32>>,
    failure: bool,
}

impl Tagger for Answers {
    fn labels(&mut self, text: &[u32]) -> Option<Labels> {
        if let Some(l) = self.known.get(text) {
            return Some(l.clone());
        }
        if self.failed.contains(text) {
            self.failure = true;
        } else if self.asked.is_none() {
            self.asked = Some(text.to_vec());
        }
        None
    }
}

struct Words<'a> {
    blocking: &'a mut FunBlocking,
    language: &'a mut dyn Language,
    prompt: &'a VoiceHomophones,
}

impl FunWords for Words<'_> {
    fn fix(&mut self, text: &[u16]) -> crate::blocking::Fix {
        self.blocking.fix(text, self.language)
    }

    fn hotwords(&mut self, heard: &[u16]) -> Vec<Text> {
        self.prompt.prompt_words(heard, PROMPT_WORDS)
    }
}

struct Models {
    engine: Engine,
    fun_marks_strip: bool,
    homophones: Arc<VoiceHomophones>,
    blocked: Vec<Text>,
    held: HashSet<Text>,
    live: VoiceLive,
    talk: Talk,
    segments: VoiceSegments,
    fun: Option<FunTalk>,
    blocking: FunBlocking,
}

pub struct VoiceRun {
    config: RunConfig,
    language: Box<dyn Language + Send>,
    ops: Vec<VoiceOp>,
    now: i64,
    // capture
    read: VoiceRead,
    onset: VoiceOnset,
    odds: VoiceOdds,
    capture_end: VoiceCaptureEnd,
    quiet: VoiceQuiet,
    carry: Vec<f32>,
    // each window asked of silero: as read, for the recognizer, scored, and its read's time
    asked_vad: VecDeque<(Vec<f32>, Vec<f32>, bool, i64)>,
    windows: u32,
    vad_windows: i32,
    lift: Option<i64>,
    capturing: bool,
    mic_open: bool,
    fed: VecDeque<Fed>,
    // the base recognizer's answers to what it was just fed still to come, then an empty Vad
    feeding: bool,
    // recognizing
    models: Option<Models>,
    // told before the models came in
    heat: Option<Tier>,
    steps: VecDeque<Step>,
    answers: Answers,
    tagger_asked: bool,
    fun_busy: bool,
    fun_done: bool,
    finish_queued: bool,
    drained: bool,
    restarting: Option<(i32, Option<Mark>)>,
    // the enhanced talk's blocks, wholes and part ends once its timing is out, for the talk line
    fun_counts: Option<(i32, i32, i32)>,
    live_utterance: i32,
    polish_failure: Option<PolishFailure>,
    said: Option<(Text, bool)>,
    listener_utterance: i32,
    // the session
    talk: VoiceTalk,
    // the whole heard so far, left in the field as text: what is recognized after it is joined to it as it stands there
    left: Text,
    heard_any: bool,
    utterance: i32,
    shown_up_to: Option<Mark>,
    // before each of the last [UNSEEN_KEPT] Shows since the app last took the text
    before: VecDeque<Before>,
    // heard before the app took the text and not seen: its Show is on its way
    again: bool,
    composing: bool,
    same_field: bool,
    password: bool,
    owns_composing: bool,
    over: bool,
    stopped: bool,
    gave_up: bool,
    give_up_at: Option<i64>,
    // the models' room still another's
    waiting: bool,
    // the models had to be read in, or came late; when they were, and how much of the sound was heard by then
    loading: bool,
    loaded_at: i64,
    waited: Option<i64>,
    // the `voice talk:` line written: a talk ended before its text came writes one as closed or failed
    talk_logged: bool,
    put_any: bool,
}

impl VoiceRun {
    /// [language]: the engine's, asked of the user's words and the blocked phrases.
    pub fn new(config: RunConfig, language: Box<dyn Language + Send>) -> Self {
        let as_it_goes = config.as_it_goes && config.composes;
        VoiceRun {
            language,
            ops: Vec::new(),
            now: 0,
            read: VoiceRead::new(SAMPLE_RATE),
            onset: VoiceOnset::new(SAMPLE_RATE),
            odds: VoiceOdds::new(WINDOW, SAMPLE_RATE, config.enhanced).at(config.sensitivity.threshold()),
            capture_end: VoiceCaptureEnd::new(SAMPLE_RATE, BUFFER_FRAMES),
            quiet: VoiceQuiet::new(),
            carry: Vec::new(),
            asked_vad: VecDeque::new(),
            windows: 0,
            vad_windows: 0,
            lift: None,
            capturing: true,
            mic_open: true,
            fed: VecDeque::new(),
            feeding: false,
            models: None,
            heat: None,
            steps: VecDeque::new(),
            answers: Answers::default(),
            tagger_asked: false,
            fun_busy: false,
            fun_done: false,
            finish_queued: false,
            drained: false,
            restarting: None,
            fun_counts: None,
            live_utterance: 0,
            polish_failure: None,
            said: None,
            listener_utterance: 0,
            talk: VoiceTalk::new(as_it_goes, VoiceWriting::none()).spaced(config.marks_as_spaces),
            left: Text::new(),
            heard_any: false,
            utterance: 0,
            shown_up_to: None,
            before: VecDeque::new(),
            again: false,
            composing: false,
            same_field: true,
            password: false,
            owns_composing: true,
            over: false,
            stopped: false,
            gave_up: false,
            give_up_at: None,
            waiting: false,
            loading: false,
            loaded_at: i64::MIN,
            waited: None,
            talk_logged: false,
            put_any: false,
            config,
        }
    }

    /// Whether the talk is over: nothing more to push.
    pub fn over(&self) -> bool {
        self.over
    }

    /// For the app to keep once the talk is over: the phone's speed as the enhanced voice learnt it.
    pub fn calibration_after(&self) -> Option<CalibrationState> {
        self.models.as_ref()?.fun.as_ref().map(FunTalk::calibration_after)
    }

    /// What leaving the field now would type, none once over; asks nothing of the language, so the platform can keep it
    /// to type itself when the run is too busy to be told.
    pub fn leaving_text(&self) -> Option<Text> {
        if self.over { None } else { self.typed(self.rest_now()) }
    }

    pub fn push(&mut self, event: VoiceEvent) -> Vec<VoiceOp> {
        if !self.over {
            self.event(event);
            // an event that ended the talk ends it: nothing after its Stop
            if !self.over {
                self.pump();
            }
        }
        std::mem::take(&mut self.ops)
    }

    fn op(&mut self, op: VoiceOp) {
        self.ops.push(op);
    }

    fn event(&mut self, event: VoiceEvent) {
        match event {
            VoiceEvent::Loading => {
                self.loading = true;
                if !self.stopped {
                    self.op(VoiceOp::Hint(Hint::Loading));
                }
            }
            VoiceEvent::Waiting => self.waiting = true,
            VoiceEvent::Placed { now } => {
                self.waiting = false;
                if self.stopped {
                    self.give_up_at = Some(now + FINISH_MS);
                }
            }
            VoiceEvent::Loaded(l) => self.loaded(*l),
            VoiceEvent::Pcm { samples, now, at } => {
                self.now = now;
                self.pcm(&samples, now, at);
            }
            VoiceEvent::Vad(answers) if answers.is_empty() => self.feeding = false,
            VoiceEvent::Vad(answers) => self.vad(&answers),
            VoiceEvent::Partial(text) => self.partial(&text),
            VoiceEvent::Endpoint { result, heard } => self.endpoint(&result, &heard, false),
            VoiceEvent::Final { result, heard } => self.endpoint(&result, &heard, true),
            VoiceEvent::FunText { result, paced, now } => {
                self.now = now;
                self.fun_busy = false;
                self.with_fun(|fun, ctx| fun.result(result, paced, ctx));
            }
            VoiceEvent::Tagged(labels) => {
                self.tagger_asked = false;
                if let Some(text) = self.answers.asked.take() {
                    match labels {
                        Some(l) => {
                            self.answers.known.insert(text, l);
                        }
                        None => {
                            self.answers.failed.insert(text);
                        }
                    }
                }
            }
            VoiceEvent::Tick { now } => {
                self.now = now;
                self.tick(now);
            }
            VoiceEvent::GoesOn => {
                // the talk is made anew by it as the models come in
                self.config.as_it_goes = true;
                if self.config.composes {
                    self.talk.goes_on();
                }
            }
            VoiceEvent::UserStop { now } => self.finish(now),
            VoiceEvent::UserTypeShown { now } => self.type_shown(now),
            VoiceEvent::UserCancel => self.end_as(None, "cancelled"),
            VoiceEvent::Interrupted { now } => self.stop_now(now),
            VoiceEvent::Leaving => self.type_now(),
            VoiceEvent::FieldInfo { same_field, password, owns_composing } => {
                self.same_field = same_field;
                self.password = password;
                self.owns_composing = owns_composing;
            }
            VoiceEvent::Taken(how) => self.taken(how),
            VoiceEvent::TakenUnseen { how, unseen } => {
                let unseen = self.unsee(unseen);
                self.taken(how);
                if unseen {
                    self.show_again();
                }
            }
            // lifted already, in the tail: what was said is typed
            VoiceEvent::Failed(Failure::MicrophoneLost) if self.stopped => {
                if !self.over && self.capturing {
                    self.capture_over();
                    self.drain_if_heard();
                }
            }
            VoiceEvent::Failed(why) => self.end_typing_what_was_heard(match why {
                Failure::NoModel => Message::NoModel,
                Failure::NoMicrophone | Failure::MicrophoneLost => Message::NoMicrophone,
                Failure::Recognition => Message::RecognitionFailed,
                Failure::FunUnavailable => Message::FunUnavailable,
            }),
            VoiceEvent::Heat(tier) if self.models.is_none() => self.heat = Some(tier),
            VoiceEvent::Heat(tier) => self.with_fun(|fun, _| fun.heat(tier)),
        }
    }

    fn loaded(&mut self, l: Loaded) {
        let fun = l.engine == Engine::Fun;
        let add_marks = !fun || l.fun_marks_strip;
        let polish = l.polish.map(|(tags, guard)| VoicePolishStream::new(tags, guard, add_marks));
        if polish.is_none() {
            self.polish_failure = Some(PolishFailure::Load);
        }
        // Fun-ASR is told the user's words and writes them itself; only those put in unasked are replaced after it
        let replacing = if fun { Arc::new(l.homophones.always_only()) } else { l.homophones.clone() };
        let told = fun.then(|| l.homophones.clone());
        let models = Models {
            engine: l.engine,
            fun_marks_strip: l.fun_marks_strip,
            talk: Talk::new(replacing, l.blocked.clone(), told),
            blocking: FunBlocking::new(l.blocked.clone(), l.held.clone()),
            homophones: l.homophones,
            blocked: l.blocked,
            held: l.held,
            live: VoiceLive::new(polish),
            segments: VoiceSegments::new(SAMPLE_RATE),
            fun: fun.then(|| {
                let s = self.config.sensitivity;
                FunTalk::new(FunConfig { threshold: s.threshold(), hold_threshold: s.hold(), ..l.fun }, l.calibration)
            }),
        };
        self.models = Some(models);
        if let Some(tier) = self.heat.take() {
            self.with_fun(|fun, _| fun.heat(tier));
        }
        let heard = |f: &Fed| if let Fed::Window(s, ..) = f { s.len() as i64 } else { 0 };
        let backlog = self.fed.iter().map(heard).sum();
        if self.loading || backlog >= BACKLOG {
            self.loaded_at = self.now;
            self.waited = Some(backlog);
        }
        // the cut odds are scored for the enhanced voice only; from here if the pack was not known for it
        if fun && !self.config.enhanced {
            self.odds = VoiceOdds::new(WINDOW, SAMPLE_RATE, true).at(self.config.sensitivity.threshold());
        }
        // lifted already: what is heard is still written so
        if !self.heard_any {
            self.talk = VoiceTalk::new(self.config.as_it_goes && self.config.composes, l.writing)
                .spaced(self.config.marks_as_spaces);
        }
        if !self.stopped {
            self.op(VoiceOp::Hint(Hint::Loaded));
        }
    }

    fn pcm(&mut self, samples: &[f32], now: i64, record: Option<RecordTime>) {
        if !self.capturing {
            return;
        }
        self.carry.extend_from_slice(samples);
        let mut asks = Vec::new();
        let mut at = 0;
        while self.carry.len() - at >= WINDOW && self.capturing {
            let mut raw = self.carry[at..at + WINDOW].to_vec();
            at += WINDOW;
            let over = self.capture_end.window(WINDOW as i32, now, self.lift, |lift| {
                let r = record?;
                VoiceCaptureEnd::frame_at(r.frame_position, r.nano_time, lift.wrapping_mul(1_000_000), SAMPLE_RATE)
                    .map(|frame| Stamp { lift_frame: frame, captured: r.frame_position })
            });
            if self.onset.window(&raw) && !self.over && !self.stopped {
                self.op(VoiceOp::Hint(Hint::Ready));
            }
            if self.onset.silent() && !self.over && !self.stopped {
                self.op(VoiceOp::Hint(Hint::Silent));
            }
            let read = self.read.next(&mut raw);
            let odds = self.odds.input(&read.for_silero);
            let scored = odds.is_some();
            asks.push(VadAsk { for_silero: read.for_silero, odds });
            self.asked_vad.push_back((raw, read.samples, scored, now));
            if over {
                self.capture_over();
            }
        }
        if self.capturing {
            self.carry.drain(..at);
        } else {
            self.carry.clear();
        }
        if !asks.is_empty() {
            self.op(VoiceOp::RunVad(asks));
        }
    }

    fn capture_over(&mut self) {
        self.capturing = false;
        self.close_mic();
        // uat/scripts/12-voice.py parses it; the executor adds the VAD's time
        let (end, gain) = (&self.capture_end, &self.read.gain);
        let opt = |v: Option<i64>| v.map_or("null".to_string(), |v| v.to_string());
        let line = format!(
            "voice capture: liftFrame={} stopAt={} read={} envPeak={} peakGainDb={} vadWindows={}",
            opt(end.lift_frame),
            opt(end.stop_at),
            end.read,
            gain.env_peak.map_or("null".to_string(), |p| crate::jtext::format_fixed(p, 1)),
            crate::jtext::format_fixed(20.0 * crate::fdlibm::log10(gain.peak_gain), 1),
            self.vad_windows,
        );
        self.op(VoiceOp::Log(line));
    }

    fn close_mic(&mut self) {
        if self.mic_open {
            self.mic_open = false;
            self.op(VoiceOp::StopMic);
        }
    }

    fn vad(&mut self, answers: &[VadAnswer]) {
        for a in answers {
            let Some((raw, samples, scored, at)) = self.asked_vad.pop_front() else { break };
            if a.speech.is_some() {
                self.vad_windows += 1;
            }
            self.quiet.window(&raw, a.speech);
            let odds = match a.odds.filter(|_| scored) {
                Some(o) => self.odds.scored(o),
                None => self.odds.unscored(),
            };
            self.windows += 1;
            if self.windows % LEVEL_EVERY == 0 {
                let level = level(&samples);
                self.op(VoiceOp::Level(level));
            }
            // timed as read: a tick between the read and silero's answer would make the enhanced voice's gaps late
            self.fed.push_back(Fed::Window(samples, odds, at));
        }
        self.drain_if_heard();
    }

    // the capture over and every window of it through the VAD: the recognizer has all of it
    fn drain_if_heard(&mut self) {
        if !self.capturing && self.asked_vad.is_empty() && !self.drained {
            self.drained = true;
            self.fed.push_back(Fed::Drained(self.now));
        }
    }

    // what the capture heard, to the recognizer once it is in
    fn feed(&mut self) {
        let Some(m) = &self.models else { return };
        if self.feeding {
            return;
        }
        let mut most = if m.engine == Engine::Base { FED_AT_ONCE } else { usize::MAX };
        while let Some(f) = self.fed.pop_front() {
            if most == 0 {
                self.fed.push_front(f);
                self.feeding = true;
                return self.op(VoiceOp::RunVad(Vec::new()));
            }
            most -= 1;
            match f {
                Fed::Window(samples, odds, now) => {
                    let m = self.models.as_mut().expect("loaded");
                    if m.engine == Engine::Base {
                        m.segments.accepted(samples.len());
                        self.op(VoiceOp::FeedStream(samples));
                    } else {
                        m.fun.as_mut().expect("fun").heard(&samples, odds, now);
                    }
                }
                Fed::Drained(now) => {
                    let m = self.models.as_mut().expect("loaded");
                    m.talk.stop();
                    if m.engine == Engine::Base {
                        self.op(VoiceOp::FinishStream { padding: TAIL_PADDING });
                    } else {
                        // its budget and give-up count from here, not while its models loaded
                        m.fun.as_mut().expect("fun").release(now.max(self.loaded_at));
                    }
                }
            }
        }
    }

    fn partial(&mut self, text: &[u16]) {
        let Some(m) = self.models.as_mut() else { return };
        if let Some(heard) = m.segments.decoded(text, &mut self.quiet) {
            let shown = m.talk.shows(&heard);
            self.live_pick();
            self.polish(|put_in| Step::Heard(shown, put_in));
        }
    }

    fn endpoint(&mut self, result: &SegmentResult, heard: &choice::Heard, last: bool) {
        let Some(m) = self.models.as_mut() else { return };
        let language = self.language.as_mut();
        let held = &m.held;
        let holds = |t: &[u16]| !held.is_empty() && held.iter().any(|h| crate::jtext::contains(t, h));
        let (talk, blocked) = (&mut m.talk, &m.blocked);
        let choose = || {
            let chosen = choice::choose(heard, blocked, language, &holds, || heard.clone());
            talk.chosen(&chosen, language)
        };
        let closed = if last {
            m.segments.finished(result, choose, &mut self.quiet)
        } else {
            m.segments.endpoint(result, choose, &mut self.quiet)
        };
        let segments_line = last.then(|| {
            format!(
                "voice segments: speechStart={} segments={} dropped={}",
                m.segments.speech_start.map_or("null".to_string(), |v| v.to_string()),
                m.segments.kept,
                m.segments.dropped,
            )
        });
        if let Some(text) = closed {
            m.talk.kept(&text);
            self.polish(|put_in| Step::Closed(text, false, false, put_in));
        }
        if let Some(line) = segments_line {
            self.op(VoiceOp::Log(line));
        }
        if last && !self.finish_queued {
            self.finish_queued = true;
            self.polish(Step::Finish);
        }
    }

    // the live pick's asks on the side, each answer shown
    fn live_pick(&mut self) {
        let Some(m) = self.models.as_mut() else { return };
        if !m.talk.launched() {
            return;
        }
        loop {
            match m.talk.ask_step(self.language.as_mut()) {
                choice::Ask::Done => break,
                choice::Ask::Asked => {}
                choice::Ask::Show(text) => {
                    let put_in = m.talk.put_in.clone();
                    self.steps.push_back(Step::Heard(text, put_in));
                }
            }
        }
    }

    fn polish(&mut self, step: impl FnOnce(Vec<Text>) -> Step) {
        let put_in = self.models.as_ref().map(|m| m.talk.put_in.clone()).unwrap_or_default();
        self.steps.push_back(step(put_in));
    }

    fn with_fun(&mut self, f: impl FnOnce(&mut FunTalk, &mut FunCtx)) {
        let Some(m) = self.models.as_mut() else { return };
        let Some(fun) = m.fun.as_mut() else { return };
        let mut words = Words { blocking: &mut m.blocking, language: self.language.as_mut(), prompt: &m.homophones };
        let mut ctx = FunCtx { now: self.now, quiet: &mut self.quiet, words: &mut words };
        f(fun, &mut ctx);
    }

    fn pump(&mut self) {
        self.feed();
        self.pump_fun();
        self.run_steps();
    }

    fn pump_fun(&mut self) {
        if self.models.as_ref().is_none_or(|m| m.fun.is_none()) {
            return;
        }
        if !self.fun_busy && !self.fun_done {
            let mut step = FunStep::Idle;
            self.with_fun(|fun, ctx| step = fun.step(ctx));
            match step {
                FunStep::Call(call) => {
                    self.fun_busy = true;
                    self.op(VoiceOp::DecodeFun(call));
                }
                FunStep::Idle => {}
                FunStep::Done => self.fun_done = true,
            }
        }
        let fun = self.models.as_mut().and_then(|m| m.fun.as_mut()).expect("fun");
        let outs = fun.take_out();
        if fun.take_abort() && self.fun_busy {
            self.op(VoiceOp::AbortFun);
        }
        for out in outs {
            self.fun_out(out);
        }
        // the closed blocks' texts first, then the talk's end
        if self.fun_done && !self.finish_queued {
            self.finish_queued = true;
            self.models.as_mut().expect("loaded").talk.stop();
            self.polish(Step::Finish);
        }
    }

    fn fun_out(&mut self, out: FunOut) {
        let strip = self.models.as_ref().is_some_and(|m| m.fun_marks_strip);
        match out {
            FunOut::Live(text) => {
                let said = if strip { unmarked(&text) } else { text };
                let m = self.models.as_mut().expect("loaded");
                let shown = m.talk.shows(&said);
                self.live_pick();
                self.polish(|put_in| Step::Heard(shown, put_in));
            }
            FunOut::Closed { text, held, more } => {
                let said = if strip { unmarked(&text) } else { text };
                let m = self.models.as_mut().expect("loaded");
                let kept = if said.is_empty() { Text::new() } else { m.talk.chosen(&said, self.language.as_mut()) };
                m.talk.kept(&kept);
                self.polish(|put_in| Step::Closed(kept, held, more, put_in));
            }
            FunOut::Notice(n) => {
                if self.over || self.stopped {
                    return;
                }
                // as another app taking the sound: the microphone stops, what was said is still recognized and typed;
                // its words after 识别中…, which they replace
                if n == FunNotice::Stopped {
                    let now = self.now;
                    self.stop_now(now);
                }
                self.op(VoiceOp::Hint(Hint::Notice(n)));
            }
            FunOut::Timing(t) => {
                self.fun_counts = Some((t.blocks, t.wholes, t.part_ends));
                let line = t.line();
                self.op(VoiceOp::Log(line));
            }
        }
    }

    fn restart_in(&mut self) {
        let Some(m) = self.models.as_mut() else { return };
        if let Some((to, up_to)) = &self.restarting {
            m.live.restart(*to, up_to.as_ref());
        }
        self.live_utterance = m.live.utterance;
    }

    // the polish steps in order; one waiting on the tagger holds the rest
    fn run_steps(&mut self) {
        while !self.tagger_asked && !self.steps.is_empty() && self.models.is_some() {
            self.restart_in();
            let m = self.models.as_mut().expect("loaded");
            let saved = m.live.clone();
            let step = self.steps.front().expect("a step");
            let words = match step {
                Step::Heard(_, w) | Step::Closed(_, _, _, w) | Step::Finish(w) => w.clone(),
            };
            if let Some(p) = m.live.polish.as_mut() {
                p.words = words;
            }
            self.answers.failure = false;
            enum Done {
                Heard(Option<Heard>),
                Said(Option<Text>),
            }
            let done = match step {
                Step::Heard(t, _) => Done::Heard(m.live.heard(t, &mut self.answers)),
                Step::Closed(t, held, true, _) => Done::Heard(m.live.closed_in_part(t, *held, &mut self.answers)),
                Step::Closed(t, held, false, _) => Done::Heard(m.live.closed(t, *held, &mut self.answers)),
                Step::Finish(_) => Done::Said(m.live.finished(&mut self.answers)),
            };
            let failed = self.answers.failure;
            let pending = matches!(done, Done::Heard(None) | Done::Said(None)) && !failed;
            if pending {
                m.live = saved;
                if let Some(text) = self.answers.asked.clone() {
                    self.tagger_asked = true;
                    self.op(VoiceOp::RunTagger(text));
                    return;
                }
            }
            let step = self.steps.pop_front().expect("a step");
            self.answers.known.clear();
            self.answers.failed.clear();
            match (done, step) {
                (Done::Heard(Some(h)), _) => self.show(h),
                (Done::Heard(None), _) => {
                    // the polish failed on it: what was heard shows raw
                    let m = self.models.as_mut().expect("loaded");
                    let h = Heard::new(m.live.raw(), 0, true, m.live.utterance, Some(m.live.mark()));
                    self.polish_failure = Some(PolishFailure::Run);
                    self.show(h);
                }
                (Done::Said(said), _) => self.said(said),
            }
        }
    }

    fn said(&mut self, polished: Option<Text>) {
        self.restart_in();
        let m = self.models.as_mut().expect("loaded");
        self.listener_utterance = m.live.utterance;
        // a live step's failure only showed raw text for a moment: the whole is polished now
        match &polished {
            None => self.polish_failure = Some(PolishFailure::Run),
            Some(_) if self.polish_failure == Some(PolishFailure::Run) => self.polish_failure = None,
            Some(_) => {}
        }
        let result = match polished {
            Some(p) => (p, false),
            None => (m.live.raw(), true),
        };
        if !m.talk.stretches.is_empty() {
            let stretches = m.talk.stretches.clone();
            self.language.stretches(&stretches);
        }
        let line = self.talk_line("done", !result.0.is_empty());
        self.op(VoiceOp::Log(line));
        self.talk_logged = true;
        self.said = Some(result);
        self.done();
    }

    fn talk_line(&self, end: &str, typed: bool) -> String {
        let m = self.models.as_ref().expect("loaded");
        let engine = match &m.fun {
            None => session::talk_line_base(m.segments.kept, m.segments.dropped),
            Some(f) => {
                let (blocks, wholes, part_ends) = self.fun_counts.unwrap_or((f.blocks_so_far() as i32, -1, -1));
                session::talk_line_enhanced(self.odds.speech, blocks, wholes, part_ends)
            }
        };
        let gain = &self.read.gain;
        let capture =
            session::talk_line_capture(gain.env_peak, 20.0 * crate::fdlibm::log10(gain.peak_gain), self.vad_windows);
        session::talk_line(end, &engine, &capture, &self.quiet.summary(), typed)
    }

    fn behind_left(&self, text: &[u16]) -> Text {
        match &self.models {
            Some(m) if !self.left.is_empty() => m.live.behind(&self.left, text),
            _ => text.to_vec(),
        }
    }

    // the session's: what was heard composes in the field, the card shows it
    fn show(&mut self, mut heard: Heard) {
        if self.over || heard.utterance < self.utterance {
            return;
        }
        if !self.left.is_empty() {
            let whole = self.behind_left(&heard.whole);
            let settled = if heard.settled > 0 { heard.settled + whole.len() - heard.whole.len() } else { 0 };
            heard = Heard::new(whole, settled, heard.fallback, heard.utterance, heard.up_to);
        }
        self.heard_any = true;
        self.again = false;
        if self.before.len() == UNSEEN_KEPT {
            self.before.pop_front();
        }
        self.before.push_back(Before { talk: self.talk.clone(), up_to: self.shown_up_to.take() });
        self.shown_up_to = heard.up_to.clone();
        // the engine composes now (another finger typing): nothing typed meanwhile
        let in_field = self.config.composes && self.same_field && self.owns_composing;
        let step = self.talk.heard(&heard, in_field);
        self.op(VoiceOp::Show(self.talk.shown(&heard)));
        if in_field {
            self.composing = !step.composing.is_empty();
            self.op(VoiceOp::Compose { typed: step.typed, composing: step.composing });
        }
    }

    // the last [shows] never seen: the talk as it was before them
    fn unsee(&mut self, shows: usize) -> bool {
        let at = self.before.len().saturating_sub(shows);
        let Some(b) = self.before.drain(at..).next() else { return false };
        self.talk = b.talk;
        self.shown_up_to = b.up_to;
        true
    }

    // what was heard and not seen is of the new utterance: shown now, not with the next word, which may never come
    fn show_again(&mut self) {
        let Some(m) = &self.models else { return };
        let hearing = m.live.mark().hearing_raw;
        let put_in = m.talk.put_in.clone();
        self.steps.push_front(Step::Heard(hearing, put_in));
        // not with that step, which an earlier question may hold as the field goes
        self.restart_in();
        self.again = true;
    }

    fn rest_now(&self) -> Option<Text> {
        match &self.models {
            // the polish still asked of the platform
            Some(m) if self.again && self.live_utterance >= self.utterance => {
                self.talk.rest(Some(&self.behind_left(&m.live.raw())), true)
            }
            _ => self.talk.rest_now(),
        }
    }

    fn taken(&mut self, how: Taken) {
        self.composing = false;
        if how != Taken::Away {
            self.before.clear();
        }
        match how {
            Taken::Away => {}
            Taken::Left => {
                self.talk.kept();
                self.left = self.talk.last().to_vec();
                self.next_utterance();
            }
            Taken::Gone => {
                self.talk.consumed();
                self.left.clear();
                self.next_utterance();
            }
        }
    }

    // recognized text against recognized text, whatever the polish makes of either
    fn next_utterance(&mut self) {
        self.utterance += 1;
        let up_to = self.shown_up_to.take();
        // asked again before the recognizer took the last: the last one's mark still says what went
        let last = self.restarting.take();
        let up_to = up_to.or_else(|| last.and_then(|(to, m)| if to > self.live_utterance { m } else { None }));
        self.restarting = Some((self.utterance, up_to));
    }

    fn finish(&mut self, now: i64) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        self.op(VoiceOp::Hint(Hint::Recognizing));
        // the models not coming in, or a stretch not coming back: not waiting for good
        self.give_up_at = Some(now + if self.waiting { ROOM_MS } else { FINISH_MS });
        self.lift = Some(now);
        self.done();
    }

    // what was said, once both the stop and the last of it are in
    fn done(&mut self) {
        if !self.stopped || self.over {
            return;
        }
        let Some((heard, raw)) = self.said.clone() else { return };
        // all of it was said before the app took it: nothing of it left to type
        let said = (self.listener_utterance >= self.utterance).then(|| self.behind_left(&heard));
        match self.typed(self.talk.rest(said.as_deref(), raw)) {
            Some(text) => {
                self.put(text);
                let hint = self.polish_hint();
                self.end(hint);
            }
            None => {
                let message = if self.talk.typed_any { self.polish_hint() } else { Some(self.nothing()) };
                self.end(message);
            }
        }
    }

    // why nothing is typed
    fn nothing(&self) -> Message {
        if !self.same_field && self.quiet.voice() {
            Message::FieldLeft
        } else if self.models.is_none() {
            Message::NoModel
        } else {
            Message::Nothing
        }
    }

    // some of what was said while the models loaded, or on a hot phone, is not recognized yet, so it does not show
    fn unheard(&self) -> bool {
        let Some(m) = &self.models else { return true };
        let unshown = m.fun.as_ref().is_some_and(FunTalk::unshown);
        unshown
            || self.waited.is_some_and(|to| match &m.fun {
                Some(fun) => fun.behind(to),
                None => m.segments.fed() < to + TAIL_PADDING as i64,
            })
    }

    fn type_shown(&mut self, now: i64) {
        if self.stopped {
            return;
        }
        if self.unheard() {
            return self.finish(now);
        }
        self.stopped = true;
        let put = match self.typed(self.talk.rest_shown()) {
            Some(t) => {
                self.put(t);
                true
            }
            None => false,
        };
        let message = if put || self.talk.typed_any { self.polish_hint() } else { Some(self.nothing()) };
        self.end(message);
    }

    // what comes next is the ringtone or the call, not speech: no tail
    fn stop_now(&mut self, now: i64) {
        self.finish(now);
        if !self.over && self.capturing {
            self.capture_over();
            self.drain_if_heard();
        }
    }

    fn tick(&mut self, now: i64) {
        // a read that never comes leaves the tail unheard: the capture's own give-up then, from the lift itself where no
        // read came after it (the stop is set by a read's window)
        if self.capturing
            && let Some(lift) = self.lift
            && self.capture_end.stop_at.is_none()
            && now.wrapping_sub(lift) >= VoiceCaptureEnd::GIVE_UP_MS
        {
            let read = self.capture_end.read;
            self.capture_end.lift(None, read, lift, read);
        }
        if self.capturing && self.lift.is_some() && self.capture_end.over(self.capture_end.read, now) {
            self.capture_over();
            self.drain_if_heard();
        }
        if !self.stopped || self.give_up_at.is_none_or(|at| now < at) {
            return;
        }
        if self.gave_up {
            return self.end_typing_what_was_heard(Message::Nothing);
        }
        // the enhanced voice gives up itself, typing what is final: asked till then, waited for no longer than the base
        let overdue = match self.models.as_ref().and_then(|m| m.fun.as_ref()) {
            None => None,
            Some(_) if self.fun_done => Some(true),
            Some(f) if !f.released() => None,
            Some(_) => {
                let mut gave = false;
                self.with_fun(|fun, ctx| gave = fun.overdue(ctx.now));
                Some(gave)
            }
        };
        match overdue {
            None => self.end_typing_what_was_heard(Message::Nothing),
            Some(true) => {
                self.gave_up = true;
                self.give_up_at = Some(now + FINISH_MS);
            }
            Some(false) => self.give_up_at = Some(now + OVERDUE_ASK_MS),
        }
    }

    fn type_now(&mut self) {
        let left = match self.leaving_text() {
            Some(t) => {
                self.put(t);
                None
            }
            None => (self.unheard() && !self.talk.typed_any && self.quiet.voice()).then_some(Message::FieldLeft),
        };
        self.end(left);
    }

    // given up or failed: what was heard is typed; "nothing heard" only if nothing went in
    fn end_typing_what_was_heard(&mut self, message: Message) {
        let put = match self.typed(self.rest_now()) {
            Some(t) => {
                self.put(t);
                true
            }
            None => false,
        };
        let some = self.talk.typed_any || put;
        self.end(Some(match message {
            Message::Nothing if some => Message::CutShort,
            Message::Nothing => self.nothing(),
            m => m,
        }));
    }

    fn put(&mut self, text: Text) {
        self.composing = false;
        self.put_any = true;
        self.op(VoiceOp::Commit(text));
    }

    fn typed(&self, said: Option<Text>) -> Option<Text> {
        let text = said.map(|s| {
            if self.config.marks_as_spaces {
                trim_end(&s).to_vec()
            } else {
                end::apply(&s, self.config.field, self.config.end_mark, !self.talk.typed_any)
            }
        });
        session::typed(&text.unwrap_or_default(), self.same_field, self.password)
    }

    fn polish_hint(&mut self) -> Option<Message> {
        let why = self.polish_failure?;
        if self.config.polish_hinted.contains(&why) {
            return None;
        }
        self.config.polish_hinted.push(why);
        Some(Message::PolishFailed(why))
    }

    fn end(&mut self, message: Option<Message>) {
        self.end_as(message, "closed");
    }

    // [how]: the talk line's end for a talk not failed
    fn end_as(&mut self, message: Option<Message>, how: &str) {
        if self.over {
            return;
        }
        self.over = true;
        if !self.talk_logged && self.models.is_some() {
            self.talk_logged = true;
            let failed = matches!(
                message,
                Some(Message::NoModel | Message::NoMicrophone | Message::RecognitionFailed | Message::FunUnavailable)
            );
            let typed = self.put_any || self.talk.typed_any;
            let line = self.talk_line(if failed { "failed" } else { how }, typed);
            self.op(VoiceOp::Log(line));
        }
        // what composed goes, in the field it composed in only
        if self.composing && self.same_field {
            self.op(VoiceOp::Compose { typed: Text::new(), composing: Text::new() });
        }
        self.composing = false;
        self.close_mic();
        if self.fun_busy {
            self.op(VoiceOp::AbortFun);
        }
        if let Some(f) = self.models.as_mut().and_then(|m| m.fun.as_mut()) {
            f.cancel();
        }
        self.op(VoiceOp::Stop(message));
    }
}

/// The meter's level of a window, 0 to 1.
pub(crate) fn level(samples: &[f32]) -> f32 {
    let mut sum = 0f32;
    for s in samples {
        sum += s * s;
    }
    ((sum / samples.len() as f32).sqrt() * LEVEL_SCALE).clamp(0.0, 1.0)
}

//! `youmo-voice`'s talk for Android (engine-binding's `RustVoiceRun`): [RsVoiceRun] takes what happened and answers
//! what to do, the app's executor running the microphone, the models and the UI. Made through JNA once a talk; its
//! `push` through plain JNI in the app (`VoiceDoor`, JNA's crossing being most of a push's budget), through JNA under
//! Robolectric. What it asks of the engine (the user's words, the blocked phrases) it asks of [VoiceLanguage].

#[cfg(feature = "binding")]
use crate::UniFfiTag;
use crate::text::{Utf16, units};
use crate::{EngineError, RsVoiceSet};
#[cfg(feature = "binding")]
use jni_sys::{JNIEnv, JNINativeMethod, jbyteArray, jclass, jint, jlong};
use std::collections::{HashMap, HashSet};
#[cfg(feature = "binding")]
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
#[cfg(feature = "binding")]
use uniffi::{Lift, Lower};
use youmo_engine::voice::homophones::VoiceHomophones;
use youmo_voice::choice::{self, Language};
use youmo_voice::end::{self, FieldTraits, Mode};
use youmo_voice::fun::config::FunConfig;
use youmo_voice::fun::talk::{FunCall, FunCallKind, FunNotice, FunPace, FunResult};
use youmo_voice::fun::timing::{CalibrationState, Tier};
use youmo_voice::jtext::Text;
use youmo_voice::polish::{Labels, VoicePolishTags};
use youmo_voice::probe::VoiceProbe;
use youmo_voice::quiet::Sensitivity;
use youmo_voice::run::{
    Engine, Failure, Hint, Loaded, Message, PolishFailure, RecordTime, RunConfig, Taken, VadAnswer, VoiceEvent,
    VoiceOp, VoiceRun,
};
use youmo_voice::segments::SegmentResult;
use youmo_voice::writing::{Rule, VoiceWriting};

/// Samples as their little-endian f32 bytes: a FloatArray on the other side (uniffi.toml's custom type), not a list
/// of boxed floats.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Samples(pub Vec<f32>);

#[cfg(feature = "binding")]
uniffi::custom_type!(Samples, Vec<u8>, {
    // sized up front: a flat_map's size hint is 0, so collecting it regrows the buffer
    lower: |s| {
        let mut b = Vec::with_capacity(s.0.len() * 4);
        for f in &s.0 {
            b.extend_from_slice(&f.to_le_bytes());
        }
        b
    },
    try_lift: |b| {
        if !b.len().is_multiple_of(4) {
            return Err(uniffi::deps::anyhow::anyhow!("samples of {} bytes", b.len()));
        }
        Ok(Samples(b.as_chunks::<4>().0.iter().map(|p| f32::from_le_bytes(*p)).collect()))
    },
});

/// What the talk asks of the engine, each answered in time or not at all.
#[cfg_attr(feature = "binding", uniffi::export(with_foreign))]
pub trait VoiceLanguage: Send + Sync {
    fn boundaries(&self, texts: Vec<Utf16>) -> HashMap<Utf16, Vec<i32>>;
    fn log_probs(&self, texts: Vec<Utf16>) -> Option<Vec<f32>>;
    /// Of the homophones the app gave the talk with [RsLoaded] (Fun-ASR's: those put in unasked only).
    fn pick(&self, text: Utf16, before: Utf16, blocked: Vec<Utf16>) -> Option<Utf16>;
    fn stretches(&self, texts: Vec<Utf16>);
    fn alike(&self, text: Utf16) -> Vec<Utf16>;
}

struct Lang(Arc<dyn VoiceLanguage>);

impl Language for Lang {
    fn boundaries(&mut self, texts: &[Text]) -> HashMap<Text, Vec<i32>> {
        let asked = texts.iter().map(|t| Utf16(t.clone())).collect();
        self.0.boundaries(asked).into_iter().map(|(k, v)| (k.0, v)).collect()
    }

    fn log_probs(&mut self, texts: &[Text]) -> Option<Vec<f32>> {
        self.0.log_probs(texts.iter().map(|t| Utf16(t.clone())).collect())
    }

    fn pick(&mut self, _: &VoiceHomophones, text: &[u16], before: &[u16], blocked: &[Text]) -> Option<Text> {
        let blocked = blocked.iter().map(|t| Utf16(t.clone())).collect();
        self.0.pick(text.into(), before.into(), blocked).map(|t| t.0)
    }

    fn stretches(&mut self, texts: &[Text]) {
        self.0.stretches(texts.iter().map(|t| Utf16(t.clone())).collect());
    }

    fn alike(&mut self, text: &[u16]) -> Vec<Text> {
        units(self.0.alike(text.into()))
    }
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsEndMark {
    Auto,
    Keep,
    Drop,
}

/// The field's traits the end reads, and its app.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsVoiceField {
    pub is_search: bool,
    pub is_uri: bool,
    pub is_email: bool,
    pub sends: bool,
    pub is_short_message: bool,
    pub is_multi_line: bool,
    pub package: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsPolishFailure {
    Load,
    Run,
}

/// 灵敏度.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsSensitivity {
    Normal,
    High,
    Higher,
}

fn sensitivity(s: RsSensitivity) -> Sensitivity {
    match s {
        RsSensitivity::Normal => Sensitivity::Normal,
        RsSensitivity::High => Sensitivity::High,
        RsSensitivity::Higher => Sensitivity::Higher,
    }
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsRunConfig {
    pub as_it_goes: bool,
    pub composes: bool,
    pub end_mark: RsEndMark,
    /// None: no field, every end as a one-line field's would be not; `VoiceEnd`'s OTHER.
    pub field: Option<RsVoiceField>,
    pub polish_hinted: Vec<RsPolishFailure>,
    /// The voice pack is the enhanced one: what is said before its models are in is scored for its cuts.
    pub enhanced: bool,
    pub sensitivity: RsSensitivity,
    /// 标点换成空格: no end mark either.
    pub marks_as_spaces: bool,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsVoiceEngine {
    Base,
    Fun,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsPolishTags {
    pub ops: Vec<String>,
    pub afters: Vec<String>,
    pub nums: Vec<String>,
    pub guard: bool,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsWritingRule {
    pub said: Utf16,
    pub written: Utf16,
    pub after_number: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsCalibration {
    pub tick_ms0: f64,
    pub tick_ms_per_s: f64,
    pub whole_ms_per_s: f64,
    pub samples: i32,
}

#[derive(Clone)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsLoaded {
    pub engine: RsVoiceEngine,
    /// None: the tagger did not load.
    pub polish: Option<RsPolishTags>,
    pub fun_marks_strip: bool,
    pub units: bool,
    pub writing: Vec<RsWritingRule>,
    /// The engine's set of the user's words; none: none.
    pub homophones: Option<Arc<RsVoiceSet>>,
    pub blocked: Vec<Utf16>,
    pub held: Vec<Utf16>,
    pub calibration: RsCalibration,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsVadAnswer {
    pub speech: Option<bool>,
    pub odds: Option<f32>,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsSegment {
    pub text: Utf16,
    pub first_time: Option<f32>,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsHeard {
    pub nbest: Vec<Utf16>,
    pub scores: Vec<f32>,
    pub text: Utf16,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsFunResult {
    pub text: Utf16,
    pub ms: i64,
    pub hit_cap: bool,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsLabels {
    pub op: Vec<i32>,
    pub after: Vec<i32>,
    pub num: Vec<i32>,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsTaken {
    Away,
    Left,
    Gone,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsFailure {
    NoModel,
    NoMicrophone,
    MicrophoneLost,
    Recognition,
    FunUnavailable,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsTier {
    Stream,
    PartByPart,
}

#[derive(Clone)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsVoiceEvent {
    Loading,
    Loaded {
        loaded: RsLoaded,
    },
    /// [nano_time] 0: the record told no time.
    Pcm {
        samples: Samples,
        now: i64,
        frame_position: i64,
        nano_time: i64,
    },
    Vad {
        answers: Vec<RsVadAnswer>,
    },
    Partial {
        text: Utf16,
    },
    Endpoint {
        result: RsSegment,
        heard: RsHeard,
    },
    Final {
        result: RsSegment,
        heard: RsHeard,
    },
    FunText {
        result: Option<RsFunResult>,
        paced: bool,
        now: i64,
    },
    Tagged {
        labels: Option<RsLabels>,
    },
    Tick {
        now: i64,
    },
    UserStop {
        now: i64,
    },
    GoesOn,
    UserTypeShown {
        now: i64,
    },
    UserCancel,
    Interrupted {
        now: i64,
    },
    Leaving,
    FieldInfo {
        same_field: bool,
        password: bool,
        owns_composing: bool,
    },
    /// [unseen]: the last Shows answered before this and never done, with what composed with them.
    Taken {
        how: RsTaken,
        unseen: i32,
    },
    Failed {
        why: RsFailure,
    },
    Heat {
        tier: RsTier,
    },
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsVadAsk {
    pub for_silero: Samples,
    pub odds: Option<Samples>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsFunCallKind {
    Tick { is_final: bool },
    Whole,
    Seam { prefix: Utf16 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsFunPace {
    None,
    Draft,
    Fast,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsFunCall {
    pub kind: RsFunCallKind,
    pub samples: Samples,
    pub draft: Option<Utf16>,
    pub banned: Vec<Utf16>,
    pub hotwords: Vec<Utf16>,
    pub part_end_first: bool,
    pub pace: RsFunPace,
    pub target_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsHint {
    Loading,
    Loaded,
    Ready,
    Silent,
    Recognizing,
    Hot,
    Behind,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsMessage {
    Nothing,
    CutShort,
    PolishFailed { why: RsPolishFailure },
    NoModel,
    NoMicrophone,
    RecognitionFailed,
    FunUnavailable,
    FieldLeft,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsVoiceOp {
    RunVad {
        asks: Vec<RsVadAsk>,
    },
    FeedStream {
        samples: Samples,
    },
    FinishStream {
        padding: u32,
    },
    DecodeFun {
        call: RsFunCall,
    },
    AbortFun,
    /// Code points.
    RunTagger {
        text: Vec<i32>,
    },
    Show {
        text: Utf16,
    },
    Compose {
        typed: Utf16,
        composing: Utf16,
    },
    Commit {
        text: Utf16,
    },
    Level {
        level: f32,
    },
    Hint {
        hint: RsHint,
    },
    StopMic,
    Stop {
        message: Option<RsMessage>,
    },
    Log {
        line: String,
    },
}

/// One talk.
#[cfg_attr(feature = "binding", derive(uniffi::Object))]
pub struct RsVoiceRun {
    run: Mutex<VoiceRun>,
    // a panic past the run's lock leaves it half done as surely as one inside it
    broken: AtomicBool,
}

#[cfg_attr(feature = "binding", uniffi::export)]
impl RsVoiceRun {
    #[cfg_attr(feature = "binding", uniffi::constructor)]
    pub fn new(config: RsRunConfig, language: Arc<dyn VoiceLanguage>) -> Arc<Self> {
        let run = Mutex::new(VoiceRun::new(run_config(config), Box::new(Lang(language))));
        Arc::new(RsVoiceRun { run, broken: AtomicBool::new(false) })
    }

    /// What to do, in order; a panic answered as one, every push after it too.
    pub fn push(&self, event: RsVoiceEvent) -> Result<Vec<RsVoiceOp>, EngineError> {
        if self.broken.load(Ordering::Relaxed) {
            return Err(EngineError::Panic { reason: "an earlier push panicked".into() });
        }
        catch_unwind(AssertUnwindSafe(|| {
            let event = voice_event(event);
            let mut run =
                self.run.lock().map_err(|_| EngineError::Panic { reason: "an earlier push panicked".into() })?;
            Ok(run.push(event).into_iter().map(voice_op).collect())
        }))
        .unwrap_or_else(|payload| {
            self.broken.store(true, Ordering::Relaxed);
            Err(EngineError::Panic { reason: crate::error::caught(&*payload).0 })
        })
    }

    pub fn over(&self) -> bool {
        self.run.lock().map_or(true, |r| r.over())
    }

    /// The phone's speed as the enhanced voice learnt it this talk.
    pub fn calibration_after(&self) -> Option<RsCalibration> {
        self.run.lock().ok()?.calibration_after().map(|c| RsCalibration {
            tick_ms0: c.tick_ms0,
            tick_ms_per_s: c.tick_ms_per_s,
            whole_ms_per_s: c.whole_ms_per_s,
            samples: c.samples,
        })
    }

    /// What leaving the field now would type, none once over or broken; asks nothing of the language.
    pub fn leaving_text(&self) -> Option<Utf16> {
        if self.broken.load(Ordering::Relaxed) {
            return None;
        }
        // a panic here leaves nothing to type; the poisoned lock has the next push say so
        catch_unwind(AssertUnwindSafe(|| self.run.lock().ok()?.leaving_text().map(Utf16))).ok().flatten()
    }
}

/// The characters the recognizer writes as tokens of their own: the held ones are kept from its search.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn voice_recognizer_chars(fun: bool, tokens: Utf16) -> Vec<Utf16> {
    youmo_voice::post::recognizer_chars(fun, &tokens.0).into_iter().map(Utf16).collect()
}

fn run_config(c: RsRunConfig) -> RunConfig {
    let field = c.field.map_or(end::Field::Other, |f| {
        let traits = FieldTraits {
            is_search: f.is_search,
            is_uri: f.is_uri,
            is_email: f.is_email,
            sends: f.sends,
            is_short_message: f.is_short_message,
            is_multi_line: f.is_multi_line,
        };
        end::field(&traits, f.package.as_deref())
    });
    RunConfig {
        as_it_goes: c.as_it_goes,
        composes: c.composes,
        end_mark: match c.end_mark {
            RsEndMark::Auto => Mode::Auto,
            RsEndMark::Keep => Mode::Keep,
            RsEndMark::Drop => Mode::Drop,
        },
        field,
        polish_hinted: c.polish_hinted.into_iter().map(polish_failure).collect(),
        enhanced: c.enhanced,
        sensitivity: sensitivity(c.sensitivity),
        marks_as_spaces: c.marks_as_spaces,
    }
}

/// [youmo_voice::fun::timing::CalibrationState::streams]; null: nothing learnt yet.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn voice_streams(tick_ms0: f64, tick_ms_per_s: f64, samples: i32) -> Option<bool> {
    use youmo_voice::fun::timing::CalibrationState;
    CalibrationState { tick_ms0, tick_ms_per_s, whole_ms_per_s: 0.0, samples }.streams()
}

/// What of a talk's `text` still goes in after `shown`, which the app took; `left`: it stands in the field as text
/// ([youmo_voice::taken::rest_after]).
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn voice_rest_after(text: Utf16, shown: Utf16, left: bool) -> Utf16 {
    youmo_voice::taken::rest_after(&text.lossy(), &shown.lossy(), left).as_str().into()
}

/// silero's threshold for the base voice's detector, which the platform makes.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn voice_vad_threshold(s: RsSensitivity) -> f32 {
    sensitivity(s).threshold()
}

/// 试一试's state: per [RsSensitivity] in order, whether it hears speech now and whether it did since the probe opened.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsProbeState {
    pub level: f32,
    pub speaking: Vec<bool>,
    pub heard: Vec<bool>,
}

/// 灵敏度's 试一试 (`youmo_voice::probe`): the platform scores each window [RsVoiceProbe::pcm] gives with silero.
#[cfg_attr(feature = "binding", derive(uniffi::Object))]
pub struct RsVoiceProbe(Mutex<VoiceProbe>);

#[cfg_attr(feature = "binding", uniffi::export)]
impl RsVoiceProbe {
    #[cfg_attr(feature = "binding", uniffi::constructor)]
    pub fn new() -> Arc<Self> {
        Arc::new(RsVoiceProbe(Mutex::new(VoiceProbe::new())))
    }

    /// silero's inputs, each to be scored in order.
    pub fn pcm(&self, samples: Samples) -> Vec<Samples> {
        self.0.lock().map_or_else(|_| Vec::new(), |mut p| p.pcm(&samples.0).into_iter().map(Samples).collect())
    }

    pub fn scored(&self, odds: Vec<f32>) -> RsProbeState {
        let Ok(mut p) = self.0.lock() else { return RsProbeState { level: 0.0, speaking: vec![], heard: vec![] } };
        let s = p.scored(&odds);
        RsProbeState { level: s.level, speaking: s.speaking.to_vec(), heard: s.heard.to_vec() }
    }
}

fn polish_failure(f: RsPolishFailure) -> PolishFailure {
    match f {
        RsPolishFailure::Load => PolishFailure::Load,
        RsPolishFailure::Run => PolishFailure::Run,
    }
}

fn heard(h: RsHeard) -> choice::Heard {
    choice::Heard { nbest: units(h.nbest), scores: h.scores, text: h.text.0 }
}

fn segment(s: RsSegment) -> SegmentResult {
    SegmentResult { text: s.text.0, first_time: s.first_time }
}

fn loaded(l: RsLoaded) -> Loaded {
    fn strs(v: &[String]) -> Vec<&str> {
        v.iter().map(String::as_str).collect()
    }
    let polish = l.polish.map(|p| {
        let (ops, afters, nums) = (strs(&p.ops), strs(&p.afters), strs(&p.nums));
        (VoicePolishTags::new(&ops, &afters, &nums), p.guard)
    });
    let rules: Vec<Rule> = l
        .writing
        .into_iter()
        .map(|r| Rule { said: r.said.0, written: r.written.0, after_number: r.after_number })
        .collect();
    let writing = if !l.units && rules.is_empty() { VoiceWriting::none() } else { VoiceWriting::new(l.units, &rules) };
    let c = l.calibration;
    Loaded {
        engine: match l.engine {
            RsVoiceEngine::Base => Engine::Base,
            RsVoiceEngine::Fun => Engine::Fun,
        },
        polish,
        fun_marks_strip: l.fun_marks_strip,
        writing,
        homophones: Arc::new(l.homophones.map_or_else(VoiceHomophones::none, |s| s.0.clone())),
        blocked: units(l.blocked),
        held: units(l.held).into_iter().collect::<HashSet<_>>(),
        fun: FunConfig::default(),
        calibration: CalibrationState {
            tick_ms0: c.tick_ms0,
            tick_ms_per_s: c.tick_ms_per_s,
            whole_ms_per_s: c.whole_ms_per_s,
            samples: c.samples,
        },
    }
}

fn voice_event(e: RsVoiceEvent) -> VoiceEvent {
    match e {
        RsVoiceEvent::Loading => VoiceEvent::Loading,
        RsVoiceEvent::Loaded { loaded: l } => VoiceEvent::Loaded(Box::new(loaded(l))),
        RsVoiceEvent::Pcm { samples, now, frame_position, nano_time } => VoiceEvent::Pcm {
            samples: samples.0,
            now,
            at: (nano_time != 0).then_some(RecordTime { frame_position, nano_time }),
        },
        RsVoiceEvent::Vad { answers } => {
            VoiceEvent::Vad(answers.into_iter().map(|a| VadAnswer { speech: a.speech, odds: a.odds }).collect())
        }
        RsVoiceEvent::Partial { text } => VoiceEvent::Partial(text.0),
        RsVoiceEvent::Endpoint { result, heard: h } => {
            VoiceEvent::Endpoint { result: segment(result), heard: heard(h) }
        }
        RsVoiceEvent::Final { result, heard: h } => VoiceEvent::Final { result: segment(result), heard: heard(h) },
        RsVoiceEvent::FunText { result, paced, now } => VoiceEvent::FunText {
            result: result.map(|r| FunResult { text: r.text.0, ms: r.ms, hit_cap: r.hit_cap }),
            paced,
            now,
        },
        RsVoiceEvent::Tagged { labels } => {
            VoiceEvent::Tagged(labels.map(|l| Labels { op: l.op, after: l.after, num: l.num }))
        }
        RsVoiceEvent::Tick { now } => VoiceEvent::Tick { now },
        RsVoiceEvent::UserStop { now } => VoiceEvent::UserStop { now },
        RsVoiceEvent::GoesOn => VoiceEvent::GoesOn,
        RsVoiceEvent::UserTypeShown { now } => VoiceEvent::UserTypeShown { now },
        RsVoiceEvent::UserCancel => VoiceEvent::UserCancel,
        RsVoiceEvent::Interrupted { now } => VoiceEvent::Interrupted { now },
        RsVoiceEvent::Leaving => VoiceEvent::Leaving,
        RsVoiceEvent::FieldInfo { same_field, password, owns_composing } => {
            VoiceEvent::FieldInfo { same_field, password, owns_composing }
        }
        RsVoiceEvent::Taken { how, unseen } => VoiceEvent::TakenUnseen {
            how: match how {
                RsTaken::Away => Taken::Away,
                RsTaken::Left => Taken::Left,
                RsTaken::Gone => Taken::Gone,
            },
            unseen: unseen.max(0) as usize,
        },
        RsVoiceEvent::Failed { why } => VoiceEvent::Failed(match why {
            RsFailure::NoModel => Failure::NoModel,
            RsFailure::NoMicrophone => Failure::NoMicrophone,
            RsFailure::MicrophoneLost => Failure::MicrophoneLost,
            RsFailure::Recognition => Failure::Recognition,
            RsFailure::FunUnavailable => Failure::FunUnavailable,
        }),
        RsVoiceEvent::Heat { tier } => VoiceEvent::Heat(match tier {
            RsTier::Stream => Tier::Stream,
            RsTier::PartByPart => Tier::PartByPart,
        }),
    }
}

fn fun_call(c: FunCall) -> RsFunCall {
    RsFunCall {
        kind: match c.kind {
            FunCallKind::Tick { is_final } => RsFunCallKind::Tick { is_final },
            FunCallKind::Whole => RsFunCallKind::Whole,
            FunCallKind::Seam { prefix } => RsFunCallKind::Seam { prefix: Utf16(prefix) },
        },
        samples: Samples(c.samples),
        draft: c.draft.map(Utf16),
        banned: c.banned.into_iter().map(Utf16).collect(),
        hotwords: c.hotwords.into_iter().map(Utf16).collect(),
        part_end_first: c.part_end_first,
        pace: match c.pace {
            FunPace::None => RsFunPace::None,
            FunPace::Draft => RsFunPace::Draft,
            FunPace::Fast => RsFunPace::Fast,
        },
        target_ms: c.target_ms,
    }
}

fn voice_op(o: VoiceOp) -> RsVoiceOp {
    match o {
        VoiceOp::RunVad(asks) => RsVoiceOp::RunVad {
            asks: asks
                .into_iter()
                .map(|a| RsVadAsk { for_silero: Samples(a.for_silero), odds: a.odds.map(Samples) })
                .collect(),
        },
        VoiceOp::FeedStream(samples) => RsVoiceOp::FeedStream { samples: Samples(samples) },
        VoiceOp::FinishStream { padding } => RsVoiceOp::FinishStream { padding: padding as u32 },
        VoiceOp::DecodeFun(call) => RsVoiceOp::DecodeFun { call: fun_call(call) },
        VoiceOp::AbortFun => RsVoiceOp::AbortFun,
        VoiceOp::RunTagger(text) => RsVoiceOp::RunTagger { text: text.into_iter().map(|c| c as i32).collect() },
        VoiceOp::Show(text) => RsVoiceOp::Show { text: Utf16(text) },
        VoiceOp::Compose { typed, composing } => {
            RsVoiceOp::Compose { typed: Utf16(typed), composing: Utf16(composing) }
        }
        VoiceOp::Commit(text) => RsVoiceOp::Commit { text: Utf16(text) },
        VoiceOp::Level(level) => RsVoiceOp::Level { level },
        VoiceOp::Hint(h) => RsVoiceOp::Hint {
            hint: match h {
                Hint::Loading => RsHint::Loading,
                Hint::Loaded => RsHint::Loaded,
                Hint::Ready => RsHint::Ready,
                Hint::Silent => RsHint::Silent,
                Hint::Recognizing => RsHint::Recognizing,
                Hint::Notice(FunNotice::Hot) => RsHint::Hot,
                Hint::Notice(FunNotice::Behind) => RsHint::Behind,
                Hint::Notice(FunNotice::Stopped) => RsHint::Stopped,
            },
        },
        VoiceOp::StopMic => RsVoiceOp::StopMic,
        VoiceOp::Stop(message) => RsVoiceOp::Stop {
            message: message.map(|m| match m {
                Message::Nothing => RsMessage::Nothing,
                Message::CutShort => RsMessage::CutShort,
                Message::PolishFailed(why) => RsMessage::PolishFailed {
                    why: match why {
                        PolishFailure::Load => RsPolishFailure::Load,
                        PolishFailure::Run => RsPolishFailure::Run,
                    },
                },
                Message::NoModel => RsMessage::NoModel,
                Message::NoMicrophone => RsMessage::NoMicrophone,
                Message::RecognitionFailed => RsMessage::RecognitionFailed,
                Message::FunUnavailable => RsMessage::FunUnavailable,
                Message::FieldLeft => RsMessage::FieldLeft,
            }),
        },
        VoiceOp::Log(line) => RsVoiceOp::Log { line },
    }
}

#[cfg(feature = "binding")]
pub(crate) const CLASS: &[u8] = b"org/fcitx/fcitx5/android/engine/rs/VoiceDoor\0";

#[cfg(feature = "binding")]
/// # Safety
/// [handle] is `RsVoiceRun.uniffiCloneHandle()`'s, not yet released.
unsafe fn run<'a>(handle: jlong) -> &'a RsVoiceRun {
    // SAFETY: the handle is Arc::into_raw's of a live RsVoiceRun, its count held by VoiceDoor till release
    unsafe { &*(handle as u64 as usize as *const RsVoiceRun) }
}

#[cfg(feature = "binding")]
// the answer as JniDoor reads it: 0 then the ops, or 1 then the error; nothing unwinds across `extern "system"`
fn pushed(r: &RsVoiceRun, bytes: Option<Vec<u8>>) -> Vec<u8> {
    let answer = catch_unwind(AssertUnwindSafe(|| {
        let event = <RsVoiceEvent as Lift<UniFfiTag>>::try_read(&mut &bytes.unwrap_or_default()[..])
            .map_err(|e| EngineError::Panic { reason: format!("payload: {e}") })?;
        r.push(event)
    }))
    .unwrap_or_else(|payload| Err(EngineError::Panic { reason: crate::error::caught(&*payload).0 }));
    let mut buf = Vec::with_capacity(256);
    match answer {
        Ok(ops) => {
            buf.push(0);
            <Vec<RsVoiceOp> as Lower<UniFfiTag>>::write(ops, &mut buf);
        }
        Err(e) => {
            buf.push(1);
            <EngineError as Lower<UniFfiTag>>::write(e, &mut buf);
        }
    }
    buf
}

#[cfg(feature = "binding")]
unsafe extern "system" fn push(env: *mut JNIEnv, _: jclass, handle: jlong, event: jbyteArray) -> jbyteArray {
    // SAFETY: the caller's env and handle
    unsafe {
        let bytes = crate::jni_door::bytes_in(env, event);
        crate::jni_door::bytes_out(env, &pushed(run(handle), bytes))
    }
}

#[cfg(feature = "binding")]
unsafe extern "system" fn release(_: *mut JNIEnv, _: jclass, handle: jlong) {
    // SAFETY: the count VoiceDoor held, given back once
    let r = unsafe { Arc::from_raw(handle as u64 as usize as *const RsVoiceRun) };
    let _ = catch_unwind(AssertUnwindSafe(|| drop(r)));
}

#[cfg(feature = "binding")]
pub(crate) fn methods() -> [JNINativeMethod; 2] {
    use crate::jni_door::method;
    [method(b"push\0", b"(J[B)[B\0", push as *mut c_void), method(b"release\0", b"(J)V\0", release as *mut c_void)]
}

#[cfg(feature = "binding")]
/// # Safety
/// [env] is JNI_OnLoad's.
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let methods = methods();
    // SAFETY: the VM's own table, as JNI_OnLoad's
    unsafe {
        let f = &**env;
        let class = (f.v1_6.FindClass)(env, CLASS.as_ptr().cast());
        !class.is_null() && (f.v1_6.RegisterNatives)(env, class, methods.as_ptr(), methods.len() as jint) == 0
    }
}

#[cfg(all(test, feature = "binding"))]
mod tests {
    use super::*;

    struct Quiet;

    impl VoiceLanguage for Quiet {
        fn boundaries(&self, _: Vec<Utf16>) -> HashMap<Utf16, Vec<i32>> {
            HashMap::new()
        }
        fn log_probs(&self, _: Vec<Utf16>) -> Option<Vec<f32>> {
            None
        }
        fn pick(&self, _: Utf16, _: Utf16, _: Vec<Utf16>) -> Option<Utf16> {
            None
        }
        fn stretches(&self, _: Vec<Utf16>) {}
        fn alike(&self, _: Utf16) -> Vec<Utf16> {
            Vec::new()
        }
    }

    fn config() -> RsRunConfig {
        RsRunConfig {
            as_it_goes: false,
            composes: true,
            end_mark: RsEndMark::Auto,
            field: None,
            polish_hinted: vec![],
            enhanced: false,
            sensitivity: RsSensitivity::Normal,
            marks_as_spaces: false,
        }
    }

    fn write<T: Lower<UniFfiTag>>(v: T) -> Vec<u8> {
        let mut b = Vec::new();
        T::write(v, &mut b);
        b
    }

    // contract: VoiceDoor.kt writes the event with the generated converter and reads 0 then the ops
    #[test]
    fn a_push_through_jni_answers_what_uniffi_would() {
        let r = RsVoiceRun::new(config(), Arc::new(Quiet));
        let tone: Vec<f32> = (0..1600).map(|i| 0.1 * (i as f32 * 0.3).sin()).collect();
        let event = RsVoiceEvent::Pcm { samples: Samples(tone), now: 100, frame_position: 0, nano_time: 0 };
        let answer = pushed(&r, Some(write(event)));
        assert_eq!(answer[0], 0);
        let ops = <Vec<RsVoiceOp> as Lift<UniFfiTag>>::try_read(&mut &answer[1..]).unwrap();
        assert!(matches!(&ops[0], RsVoiceOp::Hint { hint: RsHint::Ready }), "{ops:?}");
        let RsVoiceOp::RunVad { asks } = ops.last().unwrap() else { panic!("{ops:?}") };
        assert_eq!(3, asks.len());
        assert_eq!(512, asks[0].for_silero.0.len());
    }

    // @Uat("VO-85")
    #[test]
    fn the_settings_reach_the_run_and_the_platforms_detector() {
        let c = run_config(RsRunConfig { sensitivity: RsSensitivity::Higher, marks_as_spaces: true, ..config() });
        assert_eq!((Sensitivity::Higher, true), (c.sensitivity, c.marks_as_spaces));
        assert_eq!(0.35, voice_vad_threshold(RsSensitivity::Normal));
        assert_eq!(0.15, voice_vad_threshold(RsSensitivity::Higher));
    }

    // @Uat("VO-85")
    #[test]
    fn the_probe_hears_at_each_sensitivity() {
        let p = RsVoiceProbe::new();
        assert_eq!(2, p.pcm(Samples(vec![0.01; 1100])).len());
        let s = p.scored(vec![0.3; 5]);
        assert_eq!((vec![false, true, true], vec![false, true, true]), (s.speaking, s.heard));
    }

    #[test]
    fn an_event_that_does_not_read_is_answered_as_a_panic_not_unwound() {
        let r = RsVoiceRun::new(config(), Arc::new(Quiet));
        let answer = pushed(&r, Some(vec![0xff, 0xff]));
        assert_eq!(answer[0], 1);
        assert!(matches!(
            <EngineError as Lift<UniFfiTag>>::try_read(&mut &answer[1..]).unwrap(),
            EngineError::Panic { .. }
        ));
    }

    #[test]
    fn samples_cross_as_little_endian_floats() {
        let s = Samples(vec![1.0, -0.5, f32::MIN_POSITIVE]);
        let bytes = write(s.clone());
        assert_eq!(&bytes[4..8], &1.0f32.to_le_bytes(), "after the length");
        assert_eq!(<Samples as Lift<UniFfiTag>>::try_read(&mut &bytes[..]).unwrap(), s);
    }

    #[test]
    fn a_cancel_ends_the_talk_and_later_pushes_do_nothing() {
        let r = RsVoiceRun::new(config(), Arc::new(Quiet));
        let ops = r.push(RsVoiceEvent::UserCancel).unwrap();
        assert_eq!(ops, vec![RsVoiceOp::StopMic, RsVoiceOp::Stop { message: None }]);
        assert!(r.over());
        assert!(r.push(RsVoiceEvent::Tick { now: 1 }).unwrap().is_empty());
    }
}

//! Voice input on HarmonyOS: youmo-voice's [VoiceRun] driven on a thread of its own, its ops done in order and each
//! model's answer pushed back as the next event, with no voice decision of its own (Android's `VoiceListener` as an
//! executor). ArkTS's microphone comes in a tenth of a second at a time; what the card and the field are to show goes
//! out to the keyboard's thread, which also answers the language's questions, the engine being there.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use youmo_engine::voice::homophones::VoiceHomophones;
use youmo_typist::voice::VoiceWords;
use youmo_voice::choice::Language;
use youmo_voice::fun::config::FunConfig;
use youmo_voice::fun::talk::{FunCall, FunNotice, FunResult};
use youmo_voice::fun::timing::{CalibrationState, MODERATE, Tier, heat_tier};
use youmo_voice::jtext::Text;
use youmo_voice::polish::{Labels, Tagger, VoicePolishTags, VoicePolishVocab};
use youmo_voice::run::{
    Engine, Failure, Hint, Loaded, Message, PolishFailure, RunConfig, Taken, VadAnswer, VadAsk, VoiceEvent, VoiceOp,
    VoiceRun,
};
use youmo_voice::session::{VoiceHold, Zone};
use youmo_voice::taken::rest_after;

use crate::voice_room::{Place, Room};
use crate::voice_watch::{self, Decode, Stage, Talked, Watch, timed};

pub const SAMPLE_RATE: usize = 16_000;
/// The microphone's samples go on to the talk a tenth of a second at a time.
pub const BLOCK: usize = SAMPLE_RATE / 10;
const TICK_MS: i64 = 50;
// as Android's VoiceEngine: an answer late is none, the talk not held up
const LANGUAGE_MS: u64 = 1000;
// the models kept after a talk, so the next one soon is instant; the enhanced pack's 700 MB let go sooner
const KEEP_MS: u64 = 2 * 60 * 1000;
const FUN_KEEP_MS: u64 = 60 * 1000;
// the enhanced pack's slowest load seen, with room
const LOAD_WAIT_MS: u64 = 30_000;
/// `VoiceTap.QUIET_MS`: a forgotten talk does not listen on for good.
const QUIET_MS: i64 = 60_000;
/// A talk's thread at one thing so long is not coming back: as long as the run itself waits for the last of it.
const HUNG_MS: i64 = 15_000;

/// Milliseconds of one monotonic clock, the talk's and its events' alike.
pub fn now_ms() -> i64 {
    crate::voice_watch::clock() as i64
}

/// `VoiceTap.Press`: what the user or the system did while a tapped talk listens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Mic,
    Mask,
    /// Off the mask (the bar's other buttons, the candidates): it then acts as usual.
    Outside,
    /// [QUIET_MS] with nothing new heard.
    Quiet,
    /// The field kept.
    Hidden,
    /// Another field, or the keyboard made anew.
    InputEnded,
    /// Another app took the sound (a call ringing, an alarm): what comes next is not speech.
    Interrupted,
    /// The held space let go in the talk's zone: the tail is heard out.
    Lift,
    /// The held touch taken by the system (a pulled-down shade): nothing typed.
    Dropped,
    /// A press after the lift: the tail ends now, what was said still typed.
    Again,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapState {
    Listening,
    Stopping,
    Over,
}

/// `VoiceTap`: tap to talk, as the presses end it; [hold]: the space held instead (`VoiceHoldSession`), which the
/// finger alone ends. What each act is to the talk is [VoiceTap::event]'s.
#[derive(Debug)]
pub struct VoiceTap {
    pub state: TapState,
    pub hold: bool,
}

impl Default for VoiceTap {
    fn default() -> Self {
        VoiceTap { state: TapState::Listening, hold: false }
    }
}

impl VoiceTap {
    /// The talk's event for [press] at [now], none for nothing.
    pub fn event(&mut self, press: Press, now: i64) -> Option<VoiceEvent> {
        use Press::*;
        match (self.state, press) {
            (TapState::Over, _) | (TapState::Stopping, Quiet) => None,
            // the finger holds the talk: no quiet ends it, and the keys under the card are not pressed
            (_, Mic | Mask | Outside | Quiet) if self.hold => None,
            (_, Dropped) => None,
            (TapState::Listening, Again) => None,
            // the field's connection about to go: what was heard typed now, stopping or not, as Android's `leave()`
            (_, InputEnded) => {
                self.state = TapState::Over;
                Some(VoiceEvent::Leaving)
            }
            (_, Hidden) => {
                self.state = TapState::Stopping;
                Some(VoiceEvent::UserStop { now })
            }
            (TapState::Listening, Interrupted) => {
                self.state = TapState::Stopping;
                Some(VoiceEvent::Interrupted { now })
            }
            (TapState::Listening, Quiet | Lift) => {
                self.state = TapState::Stopping;
                Some(VoiceEvent::UserStop { now })
            }
            // over at once, or once what was said while the models loaded, or on a hot phone, and shows nowhere is recognized
            (TapState::Listening, Mic | Mask | Outside) => {
                self.state = TapState::Stopping;
                Some(VoiceEvent::UserTypeShown { now })
            }
            // stopping already: the tail ends now, what was said still typed
            (TapState::Stopping, _) => Some(VoiceEvent::Interrupted { now }),
        }
    }
}

/// What the held finger's act is to the talk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldSaid {
    Press(Press),
    /// Dropped: nothing typed.
    Cancel,
    Nothing,
}

/// `VoiceHoldSession`: the space held to talk, on the keyboard's thread: sliding up [VoiceHold]'s cancel distance and
/// lifting there drops what was said.
#[derive(Debug)]
pub struct Holding {
    hold: VoiceHold,
}

impl Holding {
    pub fn new(cancel_distance: f32) -> Self {
        Holding { hold: VoiceHold::new(cancel_distance) }
    }

    /// [dy] from where the finger went down, up negative: whether it is now in the cancel zone, none if unchanged.
    pub fn moved(&mut self, dy: f32) -> Option<bool> {
        self.hold.moved(dy).then_some(self.hold.zone == Zone::Cancel)
    }

    pub fn lift(&mut self) -> HoldSaid {
        if self.hold.released {
            HoldSaid::Nothing
        } else if self.hold.release() {
            HoldSaid::Press(Press::Lift)
        } else {
            HoldSaid::Cancel
        }
    }

    /// Another press: once lifted it cuts the tail short, before that the finger on the space holds the talk.
    pub fn again(&self) -> HoldSaid {
        if self.hold.released { HoldSaid::Press(Press::Again) } else { HoldSaid::Nothing }
    }

    /// As a lift, with no tail.
    pub fn interrupted(&mut self) -> HoldSaid {
        if self.hold.release() { HoldSaid::Press(Press::Interrupted) } else { HoldSaid::Cancel }
    }

    /// The keyboard hidden, the field kept: the tail heard out and typed, in the cancel zone too, as Android's.
    pub fn hidden(&mut self) -> HoldSaid {
        self.hold.release();
        HoldSaid::Press(Press::Hidden)
    }

    /// The touch taken away: `VoiceSession.drop`.
    pub fn dropped(&mut self) -> HoldSaid {
        if self.hold.released { HoldSaid::Nothing } else { HoldSaid::Cancel }
    }

    /// What was heard typed now, as a tap's talk does; in the cancel zone, dropped.
    pub fn field_left(&mut self) -> HoldSaid {
        if !self.hold.released && self.hold.zone == Zone::Cancel {
            HoldSaid::Cancel
        } else {
            HoldSaid::Press(Press::InputEnded)
        }
    }
}

/// Android's rule ([heat_tier]) for HarmonyOS's thermal.ThermalLevel and power.DevicePowerMode, each below 0 unknown: its
/// HOT, where an app is to lower what is not critical, is Android's MODERATE. No forecast is told there.
pub fn phone_tier(level: i32, power_mode: i32) -> Tier {
    const HOT: i32 = 3;
    // MODE_POWER_SAVE, MODE_EXTREME_POWER_SAVE, MODE_CUSTOM_POWER_SAVE
    let saves = matches!(power_mode, 601 | 603 | 650);
    heat_tier(if level >= HOT { MODERATE } else { 0 }, None, saves)
}

/// Models dropped off the keyboard's thread: onnxruntime's and Fun-ASR's teardown takes a while.
fn let_go_apart<T: Send + 'static>(gone: Option<T>) {
    if let Some(g) = gone {
        let _ = std::thread::Builder::new().name("voice-let-go".into()).spawn(move || drop(g));
    }
}

/// The field a talk began in and its preview as the selection reports them. The keyboard's own writes come back as
/// selection changes later, any number of them late; each write's cursor is expected, and an echo of one is no news.
/// IME Kit's cursor read lags the keyboard's writes, so where a preview starts after text typed in its place is the
/// watch's count while the read still says what it said then; and ArkUI puts the cursor back at the preview's start
/// when the keyboard takes it off, before or after the keyboard's put of the tap's spot, so that move is answered once
/// with the put again, within [PreviewWatch::ECHO_MS].
#[derive(Default)]
pub struct PreviewWatch {
    field: String,
    at: Option<i32>,
    len: i32,
    expected: std::collections::VecDeque<(i32, i32)>,
    // where the next preview starts after text typed in the last one's place, and the cursor read then
    next_at: Option<(i32, i32)>,
    // the selection a tap away chose, in the field once the preview is off, and where the preview was
    put: Option<((i32, i32), i32)>,
    putting: Option<Putting>,
}

/// A put after a tap away, ArkUI's move back to where the preview was to be answered once, till [Putting::until].
struct Putting {
    to: (i32, i32),
    was_at: i32,
    until: i64,
    echoed: bool,
    answered: bool,
}

/// What a selection is to a put waiting on ArkUI: [Bounce::Put] the put again, [Bounce::Kept] no news, the preview
/// shown since staying, [Bounce::None] for [PreviewWatch::moved] to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bounce {
    Put(i32, i32),
    Kept,
    None,
}

impl PreviewWatch {
    const EXPECTED: usize = 16;
    /// How long after a put ArkUI's move back is taken for one: logged 10-100 ms on the emulator.
    pub const ECHO_MS: i64 = 300;

    pub fn begin(&mut self, field: &str) {
        *self = PreviewWatch { field: field.into(), ..PreviewWatch::default() };
    }

    /// The keyboard wrote: its preview [len] long from [at] (0: none shown now), the cursor then at [cursor].
    pub fn wrote(&mut self, at: i32, len: i32, cursor: i32) {
        self.at = (len > 0).then_some(at);
        self.len = len;
        self.expect((cursor, cursor));
    }

    fn expect(&mut self, selection: (i32, i32)) {
        if self.expected.len() == Self::EXPECTED {
            self.expected.pop_front();
        }
        self.expected.push_back(selection);
    }

    /// Where a preview shown now starts, the cursor read [read]: where the keyboard's last text left it, in the same
    /// write (no selection told since) and while the read is still the one taken then (late); else the read. Once.
    pub fn starts_at(&mut self, read: i32) -> i32 {
        match self.next_at.take() {
            Some((at, then)) if then == read => at,
            _ => read,
        }
    }

    /// The preview that was at [at] (-1: none, or not all of it went in) replaced by [len] units typed in its place, the
    /// cursor read [read] after.
    pub fn typed(&mut self, at: i32, len: i32, read: i32) {
        self.next_at = (at >= 0).then_some((at + len, read));
        if at >= 0 {
            self.expect((at + len, at + len));
        }
    }

    /// The selection told is the echo of something the keyboard wrote; whether that was the talk's.
    pub fn echo(&mut self, begin: i32, end: i32) -> bool {
        let at = self.expected.iter().position(|&e| e == (begin, end));
        if let Some(i) = at {
            self.expected.drain(..=i);
        }
        at.is_some()
    }

    /// The selection now [begin]..[end], the field [empty] around it: what that did to the preview.
    pub fn moved(&mut self, begin: i32, end: i32, empty: bool) -> Option<Taken> {
        // the count is for the preview shown right after the text; any selection since may be the user's or the app's
        self.next_at = None;
        if self.echo(begin, end) {
            return None;
        }
        let Some(at) = self.at else {
            // the user's or the app's, no preview showing: no tap away to put back
            self.put = None;
            return None;
        };
        let taken = if empty {
            Taken::Gone
        } else if begin == end && begin == at + self.len || begin != end && begin >= at && end <= at + self.len {
            // the preview's own cursor, or the editor showing the preview as a selection over it
            return None;
        } else {
            // the spot in the field without the preview: after it, its length less; in it, where it began
            let len = self.len;
            let off = |i: i32| {
                if i <= at {
                    i
                } else if i >= at + len {
                    i - len
                } else {
                    at
                }
            };
            self.put = Some(((off(begin), off(end)), at));
            Taken::Away
        };
        self.at = None;
        self.putting = None;
        Some(taken)
    }

    /// After a tap away, the preview off, at [now] ms: the selection to put where the tap chose, its echo expected.
    /// None after anything else.
    pub fn put_back(&mut self, now: i64) -> Option<(i32, i32)> {
        let (to, was_at) = self.put.take()?;
        self.expect(to);
        self.putting = (to != (was_at, was_at)).then_some(Putting {
            to,
            was_at,
            until: now + Self::ECHO_MS,
            echoed: false,
            answered: false,
        });
        Some(to)
    }

    /// Before [moved]: the selection now [begin]..[end] at [now] ms, to a put waiting on ArkUI. Its move back to where
    /// the preview was is answered once (a preview shown since stays, the move no tap); the wait ends with the put's
    /// echo after that, another selection, or [Self::ECHO_MS].
    pub fn bounced(&mut self, begin: i32, end: i32, now: i64) -> Bounce {
        self.next_at = None;
        let Some(mut p) = self.putting.take() else {
            return Bounce::None;
        };
        if now > p.until {
            return Bounce::None;
        }
        if (begin, end) == (p.was_at, p.was_at) && !p.answered {
            p.answered = true;
            let to = p.to;
            let echoed = p.echoed;
            if !echoed {
                self.putting = Some(p);
            }
            if self.at.is_some() {
                return Bounce::Kept;
            }
            // one echo for the put, one for this
            if !self.expected.contains(&to) || echoed {
                self.expect(to);
            }
            return Bounce::Put(to.0, to.1);
        }
        if (begin, end) == p.to {
            p.echoed = true;
            if !p.answered {
                self.putting = Some(p);
            }
        }
        Bounce::None
    }

    /// The field started again ([started]) or its attributes changed: whether it is the talk's field, and the preview
    /// still in it. Started again, or in another field, the preview is no longer the watch's: ArkUI dropped it, or it
    /// stays in the other field, whose selection says nothing of it.
    pub fn restarted(&mut self, field: &str, started: bool) -> (bool, bool) {
        let same = self.field == field;
        let owns = self.at.is_some();
        if started || !same {
            self.at = None;
            self.next_at = None;
            self.put = None;
            self.putting = None;
        }
        (same, owns)
    }

    /// Whether what the talk writes may go into [field]: never into another field or app.
    pub fn owns(&self, field: &str) -> bool {
        self.field == field
    }
}

/// `VoiceFunCalibration`: how fast Fun-ASR runs here as the talks taught it, kept in [path] for one device, pack
/// version and count of threads; another phone's (a restored backup) or another pack's starts again from nothing.
pub struct Calibrations {
    pub path: PathBuf,
    pub device: String,
    /// The models': what another count taught, a phone slow on several at that, says nothing of this one.
    pub threads: i32,
}

impl Calibrations {
    /// What an earlier version kept in [old], the keyboard's own files, moved to where the app reads it too.
    pub fn take_over(&self, old: &std::path::Path) {
        if self.path.exists() || !old.exists() {
            return;
        }
        // another file system: a rename of it would not do. Copied beside first: cut short, half a file is never read
        let new = self.path.with_extension("new");
        if std::fs::copy(old, &new).and_then(|_| std::fs::rename(&new, &self.path)).is_ok() {
            let _ = std::fs::remove_file(old);
        }
    }

    fn key(&self, engine: Engine, version: i32) -> String {
        let device = self.device.replace(['\t', '\n'], " ");
        format!("{device}|{}|v{version}|{} threads", pack::name(engine), self.threads)
    }

    pub fn load(&self, engine: Engine, version: i32) -> Option<CalibrationState> {
        let text = std::fs::read_to_string(&self.path).ok()?;
        let mut f = text.trim_end_matches('\n').split('\t');
        if f.next()? != self.key(engine, version) {
            return None;
        }
        let mut bits = || f.next().and_then(|b| u64::from_str_radix(b, 16).ok()).map(f64::from_bits);
        let (tick_ms0, tick_ms_per_s, whole_ms_per_s) = (bits()?, bits()?, bits()?);
        let samples = f.next()?.parse().ok()?;
        Some(CalibrationState { tick_ms0, tick_ms_per_s, whole_ms_per_s, samples })
    }

    /// Nothing learnt: what was known stays. Written whole or not at all.
    pub fn save(&self, engine: Engine, version: i32, s: &CalibrationState) {
        if s.samples <= 0 {
            return;
        }
        let line = format!(
            "{}\t{:x}\t{:x}\t{:x}\t{}\n",
            self.key(engine, version),
            s.tick_ms0.to_bits(),
            s.tick_ms_per_s.to_bits(),
            s.whole_ms_per_s.to_bits(),
            s.samples
        );
        let new = self.path.with_extension("new");
        let written = std::fs::write(&new, line).and_then(|()| std::fs::rename(&new, &self.path));
        if let Err(e) = written {
            crate::voice_log(&format!("calibration not kept: {e}"));
        }
    }
}

/// `VoiceCardStatus`: the card's status line as the talk goes.
#[derive(Debug, Default)]
pub struct CardStatus {
    mic_on: bool,
    models_in: bool,
    loading: bool,
    silent: bool,
    recognizing: bool,
    notice: Option<FunNotice>,
}

impl CardStatus {
    /// The line for [hint].
    pub fn line(&mut self, hint: Hint) -> &'static str {
        match hint {
            Hint::Loading => self.loading = true,
            Hint::Loaded => {
                self.loading = false;
                self.models_in = true;
            }
            Hint::Ready => self.mic_on = true,
            Hint::Silent => self.silent = true,
            Hint::Recognizing => {
                self.loading = false;
                self.recognizing = true;
            }
            Hint::Notice(n) => self.notice = Some(n),
        }
        match self.notice {
            Some(n) => notice(n),
            None if self.recognizing => "识别中…",
            None if self.silent && !self.mic_on => "麦克风没有声音",
            None if self.loading => "加载中…",
            None if self.mic_on && self.models_in => "正在听…",
            None => "准备中…",
        }
    }
}

fn notice(n: FunNotice) -> &'static str {
    match n {
        FunNotice::Hot => "手机有点热，说完一段出一段",
        FunNotice::Behind => "识别跟不上，说完会慢一些",
        FunNotice::Stopped => "识别跟不上太多，已停止收音",
    }
}

pub const FIELD_LEFT: &str = "离开了输入框，上次说的没有上屏";
/// Some of it is in the field.
pub const PARTLY_LEFT: &str = "离开了输入框，上次说的没有全部上屏";

/// What the notice bar says as a talk ends; none: nothing.
pub fn said(message: Message) -> &'static str {
    match message {
        Message::Nothing => "没有听清",
        Message::CutShort => "最后几个字可能没识别完",
        Message::PolishFailed(_) => "语音整理没有生效",
        Message::NoModel => "语音模型载入失败",
        Message::NoMicrophone => "无法使用麦克风",
        Message::RecognitionFailed => "语音识别出错",
        Message::FunUnavailable => "增强语音不可用：这个安装包载入不了它的运行库",
        Message::FieldLeft => FIELD_LEFT,
    }
}

/// silero's two instances: the base detector's flag and the cut odds'.
pub trait Vad: Send {
    fn windows(&mut self, asks: &[VadAsk]) -> Vec<VadAnswer>;
    /// For the next talk.
    fn reset(&mut self);
    /// What it was made with: a talk at another 灵敏度 makes its own.
    fn threshold(&self) -> f32;
    /// It failed: answering none since, and not kept for the next talk.
    fn failed(&self) -> bool {
        false
    }
}

/// The base recognizer's stream, one a talk.
pub trait Stream: Send {
    /// Fed, then decoded while it is ready: each decode's [VoiceEvent::Partial] or [VoiceEvent::Endpoint] in order;
    /// an error fails the talk, what was said before it kept.
    fn feed(&mut self, samples: &[f32], said: &mut Vec<VoiceEvent>) -> Result<(), String>;
    /// [padding] zeroes, the input finished and decoded: what the decodes said, then [VoiceEvent::Final].
    fn finish(&mut self, padding: usize, said: &mut Vec<VoiceEvent>) -> Result<(), String>;
}

pub trait Recognizer: Send {
    /// A stream listening for [hotwords] and never completing [blocked] (sherpa-onnx's `/`-apart lists).
    fn stream(&mut self, hotwords: &str, blocked: &str) -> Result<Box<dyn Stream>, String>;
}

/// Fun-ASR-Nano: its calls one at a time on its own thread, an abort from any.
pub trait Fun: Send {
    /// None: aborted. An error fails the talk.
    fn call(&mut self, call: &FunCall) -> Result<Option<FunResult>, String>;
    /// The part is done: what a skipped call with [FunCall::part_end_first] still does, as Android's.
    fn part_end(&mut self);
    /// The call under way returns soon with none, and every later one till [Fun::reset_abort].
    fn aborter(&self) -> Arc<dyn Fn() + Send + Sync>;
    fn reset_abort(&mut self);
    /// [run] once on each of the threads a call runs on, this one too: what only a thread itself may set.
    fn on_threads(&mut self, _run: extern "C" fn()) {}
}

/// The polish tagger's model: [ids] of shape [1, n], each output's [counts] floats.
pub trait TaggerModel: Send {
    fn run(&mut self, ids: &[i64], counts: [usize; 3]) -> Result<[Vec<f32>; 3], String>;
}

/// `VoicePolisher`: the tagger model with its vocabulary and labels (`polish-tagger.json`).
pub struct Polish {
    model: Box<dyn TaggerModel>,
    vocab: VoicePolishVocab,
    pub tags: VoicePolishTags,
    widths: [usize; 3],
}

impl Polish {
    /// [json]: `polish-tagger.json`'s bytes.
    pub fn new(model: Box<dyn TaggerModel>, json: &[u8]) -> Result<Polish, String> {
        let v: serde_json::Value = serde_json::from_slice(json).map_err(|e| e.to_string())?;
        let strings = |k: &str| -> Result<Vec<String>, String> {
            let a = v.get(k).and_then(|a| a.as_array()).ok_or(format!("no {k}"))?;
            a.iter().map(|s| s.as_str().map(str::to_string).ok_or(format!("{k} not strings"))).collect()
        };
        let id = |k: &str| v.get(k).and_then(|n| n.as_i64()).ok_or(format!("no {k}"));
        let (ops, afters, nums) = (strings("ops")?, strings("after")?, strings("num")?);
        // VoicePolishTags::new asserts these: a pack's file is told as a failure, not a panic
        if ops.first().map(String::as_str) != Some("keep") || ops.get(1).map(String::as_str) != Some("del") {
            return Err("ops do not start keep, del".into());
        }
        if afters.first().map(String::as_str) != Some("") || nums.first().map(String::as_str) != Some("none") {
            return Err("after or num do not start with nothing".into());
        }
        let vocab: Vec<Text> = strings("vocab")?.iter().map(|s| s.encode_utf16().collect()).collect();
        fn refs(v: &[String]) -> Vec<&str> {
            v.iter().map(String::as_str).collect()
        }
        let tags = std::panic::catch_unwind(|| VoicePolishTags::new(&refs(&ops), &refs(&afters), &refs(&nums)))
            .map_err(|_| "the labels do not read".to_string())?;
        Ok(Polish {
            model,
            vocab: VoicePolishVocab::new(&vocab, id("cls")?, id("sep")?, id("unk")?),
            widths: [ops.len(), afters.len(), nums.len()],
            tags,
        })
    }
}

impl Tagger for Polish {
    fn labels(&mut self, text: &[u32]) -> Option<Labels> {
        if text.is_empty() {
            return Some(Labels { op: Vec::new(), after: Vec::new(), num: Vec::new() });
        }
        let n = text.len();
        let ids = self.vocab.encode(text);
        // the export leaves [CLS] and [SEP]'s rows out already
        let counts = self.widths.map(|w| n * w);
        let [op, after, num] =
            self.model.run(&ids, counts).inspect_err(|e| crate::voice_log(&format!("polish: {e}"))).ok()?;
        let best = |l: &[f32], w: usize| VoicePolishVocab::best(l, n, w);
        Some(Labels {
            op: best(&op, self.widths[0]),
            after: best(&after, self.widths[1]),
            num: best(&num, self.widths[2]),
        })
    }
}

/// The voice pack as installed: its directory, the engine its manifest names, its version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackAt {
    pub dir: String,
    pub engine: Engine,
    pub version: i32,
}

/// A pack's models, read in once and kept a while after the talk.
pub struct Models {
    pub pack: PackAt,
    pub recognizer: Option<Box<dyn Recognizer>>,
    pub fun: Option<Box<dyn Fun>>,
    /// None: the polish did not load, voice typed without it.
    pub polish: Option<Polish>,
    /// The talk's to put in; last, so they are gone before their place is another's.
    pub place: Option<Arc<Place>>,
}

/// Reads a pack's models: on a thread of its own, the talk listening meanwhile.
pub trait Loader: Send + Sync {
    fn load(&self, pack: &PackAt) -> Result<Models, Failure>;
    /// silero at [threshold], made once and kept with the models.
    fn vad(&self, threshold: f32) -> Result<Box<dyn Vad>, String>;
}

/// The language's questions, asked of the engine on the keyboard's thread.
pub enum Ask {
    Boundaries(Vec<Text>),
    LogProbs(Vec<Text>),
    /// The homophones as one talk has them, the same [Arc] at each pick.
    Pick(Arc<VoiceHomophones>, Text, Text, Vec<Text>),
    Alike(Text),
    /// Handed over, not answered.
    Stretches(Vec<Text>),
}

pub enum Answer {
    Boundaries(HashMap<Text, Vec<i32>>),
    LogProbs(Option<Vec<f32>>),
    Pick(Option<Text>),
    Alike(Vec<Text>),
    /// No engine, or a question not to answer.
    None,
}

/// What the keyboard's thread is to do, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Turn {
    /// The card's status line.
    Status(&'static str),
    /// The card's text of what was heard.
    Show(String),
    /// Typed as said into the field, then what composes after it.
    Compose {
        typed: String,
        composing: String,
    },
    Commit(String),
    /// What it would have typed, the field another's or a password from here on.
    Untyped(String),
    /// The wave, from 0 to 1.
    Level(f32),
    /// The microphone closes.
    StopMic,
    /// The talk is over; [said]: the notice bar's, empty for none.
    End(&'static str),
}

enum In {
    Pcm(Vec<f32>, i64),
    Press(Press, i64),
    Event(VoiceEvent),
    /// The app took the text, the keyboard having been handed [seen] of the talk's Shows.
    Taken {
        how: Taken,
        seen: usize,
    },
    /// The models being loaded have their room.
    Placed,
    Loaded(Result<Models, Failure>),
    Fun(u64, Result<Option<FunResult>, String>, Vec<Decode>),
}

enum Out {
    Turn(Turn),
    /// The talk heard of a [In::Taken]: what it gives out from here on is what had not shown then.
    Told,
    Ask(u64, Ask),
    End(Option<Message>, Option<Box<Talked>>),
}

type Notify = Arc<dyn Fn() + Send + Sync>;

/// What talks leave for the next ones.
#[derive(Default)]
struct Kept {
    vad: Option<Box<dyn Vad>>,
    // each talk's end: a let-go meant for an earlier one keeps its hands off
    ended: u64,
    calibration: HashMap<(&'static str, i32), CalibrationState>,
    polish_hinted: Vec<PolishFailure>,
    calibrations: Option<Arc<Calibrations>>,
}

/// What a talk starts with besides the pack: the field's and the settings' (`VoiceSession`'s), the user's words.
pub struct Start {
    pub pack: PackAt,
    pub config: RunConfig,
    pub words: VoiceWords,
    pub writing: youmo_voice::writing::VoiceWriting,
    /// The space held, its cancel distance; none: tapped.
    pub hold: Option<f32>,
    /// 悬浮语音键盘's key pressed, the finger's till [Voice::goes_on].
    pub pressed: bool,
}

/// The language over the keyboard's thread: each question waits for its answer, or none past [LANGUAGE_MS].
struct Asking {
    out: Sender<Out>,
    notify: Notify,
    answers: Receiver<(u64, Answer)>,
    next: u64,
    // VoiceRun's homophones as one Arc each, by where they lie: copied once a talk, not at each pick. An address is never
    // another set's, as this lives no longer than the run whose Loaded holds them
    homophones: HashMap<usize, Arc<VoiceHomophones>>,
}

impl Asking {
    fn ask(&mut self, ask: Ask) -> Answer {
        self.next += 1;
        let id = self.next;
        if self.out.send(Out::Ask(id, ask)).is_err() {
            return Answer::None;
        }
        (self.notify)();
        let until = Instant::now() + Duration::from_millis(LANGUAGE_MS);
        timed(Stage::Ask, || {
            loop {
                let left = until.saturating_duration_since(Instant::now());
                match self.answers.recv_timeout(left) {
                    Ok((got, answer)) if got == id => return answer,
                    // a late answer to a question given up on
                    Ok(_) => continue,
                    Err(_) => return Answer::None,
                }
            }
        })
    }
}

impl Language for Asking {
    fn boundaries(&mut self, texts: &[Text]) -> HashMap<Text, Vec<i32>> {
        match self.ask(Ask::Boundaries(texts.to_vec())) {
            Answer::Boundaries(b) => b,
            _ => HashMap::new(),
        }
    }

    fn log_probs(&mut self, texts: &[Text]) -> Option<Vec<f32>> {
        match self.ask(Ask::LogProbs(texts.to_vec())) {
            Answer::LogProbs(l) => l,
            _ => None,
        }
    }

    fn pick(&mut self, homophones: &VoiceHomophones, text: &[u16], before: &[u16], blocked: &[Text]) -> Option<Text> {
        let at = homophones as *const VoiceHomophones as usize;
        let h = self.homophones.entry(at).or_insert_with(|| Arc::new(homophones.clone())).clone();
        match self.ask(Ask::Pick(h, text.to_vec(), before.to_vec(), blocked.to_vec())) {
            Answer::Pick(p) => p,
            _ => None,
        }
    }

    fn stretches(&mut self, texts: &[Text]) {
        self.next += 1;
        if self.out.send(Out::Ask(self.next, Ask::Stretches(texts.to_vec()))).is_ok() {
            (self.notify)();
        }
    }

    fn alike(&mut self, text: &[u16]) -> Vec<Text> {
        match self.ask(Ask::Alike(text.to_vec())) {
            Answer::Alike(a) => a,
            _ => Vec::new(),
        }
    }
}

// a Fun call's abort: the call under way is aborted only if it is the one meant, and one not begun yet is skipped.
// The thread outlives a talk, so its calls are numbered here, never again from 1: an abort a talk left behind
// skips none of the next talk's
#[derive(Default)]
struct FunGate {
    running: Option<u64>,
    aborted: u64,
    issued: u64,
}

/// Fun-ASR's thread: its calls one at a time, kept with the models.
struct FunThread {
    calls: Sender<(u64, FunCall, Sender<In>)>,
    gate: Arc<Mutex<FunGate>>,
    abort: Arc<dyn Fn() + Send + Sync>,
}

impl FunThread {
    fn start(mut fun: Box<dyn Fun>, place: Option<Arc<Place>>) -> std::io::Result<FunThread> {
        let (calls, called) = mpsc::channel::<(u64, FunCall, Sender<In>)>();
        let gate = Arc::new(Mutex::new(FunGate::default()));
        let abort = fun.aborter();
        let g = gate.clone();
        std::thread::Builder::new().name("voice-fun".into()).spawn(move || {
            for (n, call, back) in called {
                {
                    let mut g = g.lock().unwrap_or_else(|p| p.into_inner());
                    if g.aborted >= n {
                        if call.part_end_first {
                            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fun.part_end()));
                        }
                        let _ = back.send(In::Fun(n, Ok(None), Vec::new()));
                        continue;
                    }
                    fun.reset_abort();
                    g.running = Some(n);
                }
                // the thread and its pool kept with the models between talks: raised only while a call runs
                let busy = crate::VoiceBusy::new();
                fun.on_threads(crate::voice_thread_busy);
                let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fun.call(&call)))
                    .unwrap_or_else(|_| Err("a panic".into()));
                g.lock().unwrap_or_else(|p| p.into_inner()).running = None;
                let _ = back.send(In::Fun(n, made, voice_watch::take_decodes()));
                // off the text's way: after the send
                fun.on_threads(crate::voice_thread_idle);
                drop(busy);
            }
            drop(fun);
            drop(place);
        })?;
        Ok(FunThread { calls, gate, abort })
    }

    // the call's number, none when the thread is gone
    fn call(&self, call: FunCall, back: Sender<In>) -> Option<u64> {
        let mut g = self.gate.lock().unwrap_or_else(|p| p.into_inner());
        g.issued += 1;
        let n = g.issued;
        self.calls.send((n, call, back)).ok().map(|()| n)
    }

    fn abort(&self, n: u64) {
        let mut g = self.gate.lock().unwrap_or_else(|p| p.into_inner());
        g.aborted = g.aborted.max(n);
        if g.running == Some(n) {
            (self.abort)();
        }
    }
}

// the models as a talk holds them: Fun's on its thread
struct Held {
    pack: PackAt,
    recognizer: Option<Box<dyn Recognizer>>,
    fun: Option<FunThread>,
    polish: Option<Polish>,
    // last, as [Models::place]
    _place: Option<Arc<Place>>,
}

struct Talk {
    // its number among the process's talks, for [Loading]
    id: u64,
    pack: PackAt,
    run: VoiceRun,
    inbox: Receiver<In>,
    me: Sender<In>,
    out: Sender<Out>,
    notify: Notify,
    loader: Arc<dyn Loader>,
    room: &'static Room,
    kept: Arc<Mutex<Shelf>>,
    tap: VoiceTap,
    status: CardStatus,
    vad: Option<Box<dyn Vad>>,
    held: Option<Held>,
    stream: Option<Box<dyn Stream>>,
    fun_calls: u64,
    // the loader's answer still to come
    loading: bool,
    // its own loader still waits for the room
    waiting: bool,
    words: VoiceWords,
    writing: Option<youmo_voice::writing::VoiceWriting>,
    calibration: CalibrationState,
    last_heard: i64,
    // the Shows given out
    shows: usize,
    // none once the talk is over
    watch: Option<Watch>,
    beat: Beat,
}

// when the talk's thread last got on with something, [now_ms]
type Beat = Arc<std::sync::atomic::AtomicI64>;

fn beats(beat: &Beat) {
    beat.store(now_ms(), std::sync::atomic::Ordering::Relaxed);
}

/// What is kept between talks: the models with Fun's thread, a while after the last.
#[derive(Default)]
struct Shelf {
    kept: Kept,
    shelved: Option<Held>,
    loading: Option<Loading>,
}

/// A pack's models being read for talk [Loading::loader]: a talk begun on the same pack meanwhile (that one ended or
/// cancelled by the begin) is their [Loading::heir], so two loads of hundreds of MB never run at once.
struct Loading {
    pack: PackAt,
    loader: u64,
    heir: Option<Sender<In>>,
    placed: bool,
}

/// How a talk gets its models.
enum First {
    Kept(Box<Held>),
    Load,
    /// From another talk's load, as [In::Loaded]; [placed]: it has its room already.
    Coming {
        placed: bool,
    },
}

static TALKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

// the talk's load done (or never to be): its entry gone, the heir if one took it
fn load_over(kept: &Mutex<Shelf>, talk: u64) -> Option<Sender<In>> {
    kept.lock().unwrap_or_else(|p| p.into_inner()).loading.take_if(|l| l.loader == talk).and_then(|l| l.heir)
}

// the talk's load has its room: told to the heir there is, and to one to come at its begin
fn load_placed(kept: &Mutex<Shelf>, talk: u64) {
    let mut shelf = kept.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(l) = shelf.loading.as_mut().filter(|l| l.loader == talk) {
        l.placed = true;
        if let Some(heir) = &l.heir {
            let _ = heir.send(In::Placed);
        }
    }
}

impl Talk {
    fn send(&self, turn: Turn) {
        if self.out.send(Out::Turn(turn)).is_ok() {
            (self.notify)();
        }
    }

    fn watch(&mut self, note: impl FnOnce(&mut Watch)) {
        if let Some(w) = self.watch.as_mut() {
            note(w);
        }
    }

    fn run(mut self, first: First) {
        self.watch = Some(Watch::new(self.pack.engine, matches!(first, First::Kept(_))));
        match first {
            First::Kept(held) => self.loaded(*held),
            First::Coming { placed } => {
                self.push(VoiceEvent::Loading);
                if !placed {
                    self.push(VoiceEvent::Waiting);
                }
                self.loading = true;
            }
            First::Load => {
                self.push(VoiceEvent::Loading);
                self.push(VoiceEvent::Waiting);
                self.waiting = true;
                let (loader, room, me, pack) = (self.loader.clone(), self.room, self.me.clone(), self.pack.clone());
                let (kept, id) = (self.kept.clone(), self.id);
                let spawned = std::thread::Builder::new().name("voice-load".into()).spawn(move || {
                    // Fun-ASR's workers are made here, as their pool opens
                    let _busy = crate::VoiceBusy::new();
                    let place = Arc::new(room.talk());
                    let _ = me.send(In::Placed);
                    load_placed(&kept, id);
                    let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| loader.load(&pack)));
                    let made = made.unwrap_or(Err(Failure::NoModel));
                    let _ = me.send(In::Loaded(made.map(|m| Models { place: Some(place), ..m })));
                });
                self.loading = true;
                if spawned.is_err() {
                    self.arrived(Err(Failure::NoModel));
                }
            }
        }
        let mut tick = now_ms() + TICK_MS;
        while !self.run.over() {
            beats(&self.beat);
            let wait = Duration::from_millis((tick - now_ms()).max(0) as u64);
            match self.inbox.recv_timeout(wait) {
                // no record position read on HarmonyOS yet: the tail counts from the read
                Ok(In::Pcm(samples, now)) => {
                    self.watch(|w| w.heard(samples.len()));
                    self.push(VoiceEvent::Pcm { samples, now, at: None })
                }
                Ok(In::Press(press, now)) => {
                    if let Some(e) = self.tap.event(press, now) {
                        self.watch(|w| w.lifted(now as f64));
                        self.push(e);
                    }
                }
                Ok(In::Event(e)) => {
                    if matches!(e, VoiceEvent::GoesOn) {
                        self.tap.hold = false;
                    }
                    self.push(e);
                }
                Ok(In::Taken { how, seen }) => {
                    if self.out.send(Out::Told).is_ok() {
                        (self.notify)();
                    }
                    self.push(VoiceEvent::TakenUnseen { how, unseen: self.shows.saturating_sub(seen) });
                }
                Ok(In::Placed) => {
                    self.waiting = false;
                    self.push(VoiceEvent::Placed { now: now_ms() });
                }
                Ok(In::Loaded(models)) => self.arrived(models),
                Ok(In::Fun(n, made, calls)) => {
                    self.watch(|w| w.funs(calls));
                    match made {
                        _ if n != self.fun_calls => {}
                        Ok(result) => self.push(VoiceEvent::FunText { result, paced: false, now: now_ms() }),
                        Err(why) => {
                            crate::voice_log(&format!("fun: {why}"));
                            self.push(VoiceEvent::Failed(Failure::Recognition))
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                // never: the talk holds a sender of its own (the keyboard gone cancels it, [Voice]'s drop)
                Err(RecvTimeoutError::Disconnected) => self.push(VoiceEvent::UserCancel),
            }
            let now = now_ms();
            if now >= tick {
                tick = now + TICK_MS;
                if self.tap.state == TapState::Listening
                    && now - self.last_heard >= QUIET_MS
                    && let Some(e) = self.tap.event(Press::Quiet, now)
                {
                    self.push(e);
                }
                self.push(VoiceEvent::Tick { now });
            }
        }
        // a talk ended while its models load: kept for the next one all the same. Its loader tells when it has its room;
        // a talk on another's load may be told nothing more
        let most = Duration::from_millis(LOAD_WAIT_MS);
        let mut until = Instant::now() + most;
        while self.loading {
            let told = if self.waiting {
                self.inbox.recv().ok()
            } else {
                self.inbox.recv_timeout(until.saturating_duration_since(Instant::now())).ok()
            };
            match told {
                Some(In::Placed) => {
                    self.waiting = false;
                    until = Instant::now() + most;
                }
                Some(In::Loaded(models)) => {
                    self.held = self.handed_on(models).and_then(|m| m.ok()).and_then(|m| held(m).ok())
                }
                Some(_) => {}
                None => {
                    self.handed_on(Err(Failure::NoModel));
                }
            }
        }
        self.shelve();
    }

    // the models read: on to the heir if a talk took them meanwhile, else this talk's; none when handed on
    fn handed_on(&mut self, models: Result<Models, Failure>) -> Option<Result<Models, Failure>> {
        self.loading = false;
        let Some(heir) = load_over(&self.kept, self.id) else { return Some(models) };
        match heir.send(In::Loaded(models)) {
            Ok(()) => None,
            // the heir gone too
            Err(mpsc::SendError(In::Loaded(back))) => Some(back),
            Err(_) => None,
        }
    }

    fn arrived(&mut self, models: Result<Models, Failure>) {
        match self.handed_on(models) {
            Some(Ok(models)) => match held(models) {
                Ok(h) => self.loaded(h),
                Err(_) => self.push(VoiceEvent::Failed(Failure::NoModel)),
            },
            Some(Err(why)) => self.push(VoiceEvent::Failed(why)),
            // this talk was cancelled by the heir's begin
            None => {}
        }
    }

    fn loaded(&mut self, mut held: Held) {
        self.watch(Watch::loaded);
        let engine = held.pack.engine;
        if engine == Engine::Base {
            let (hot, blocked) = (&self.words.hotwords, self.words.search_blocked());
            match held.recognizer.as_mut().map(|r| r.stream(hot, &blocked)) {
                Some(Ok(s)) => self.stream = Some(s),
                made => {
                    if let Some(Err(why)) = made {
                        crate::voice_log(&format!("stream: {why}"));
                    }
                    self.held = Some(held);
                    return self.push(VoiceEvent::Failed(Failure::NoModel));
                }
            }
        }
        self.held = Some(held);
        let h = self.held.as_ref().expect("held");
        let loaded = Loaded {
            engine,
            polish: h.polish.as_ref().map(|p| (p.tags.clone(), true)),
            // Fun-ASR's own marks kept: written CER 13.98 kept against 14.34 with the polish's
            fun_marks_strip: false,
            writing: self.writing.take().unwrap_or_else(youmo_voice::writing::VoiceWriting::none),
            homophones: Arc::new(self.words.homophones.clone()),
            blocked: self.words.blocked_words(),
            held: self.words.held.iter().cloned().collect::<HashSet<_>>(),
            fun: FunConfig::default(),
            calibration: self.calibration,
        };
        self.push(VoiceEvent::Loaded(Box::new(loaded)));
    }

    // each op in order; a model's answer queued as the next event, after the ops already given
    fn push(&mut self, event: VoiceEvent) {
        if let VoiceEvent::FieldInfo { same_field, password, .. } = event
            && (!same_field || password)
            && let Some(text) = self.run.leaving_text()
        {
            self.send(Turn::Untyped(String::from_utf16_lossy(&text)));
        }
        let mut events = VecDeque::from([event]);
        while let Some(e) = events.pop_front() {
            for op in self.run.push(e) {
                self.op(op, &mut events);
                beats(&self.beat);
            }
        }
    }

    fn op(&mut self, op: VoiceOp, events: &mut VecDeque<VoiceEvent>) {
        match op {
            VoiceOp::RunVad(asks) => {
                let answers = match self.vad.as_mut() {
                    Some(v) => timed(Stage::Vad, || v.windows(&asks)),
                    None => {
                        asks.iter().map(|a| VadAnswer { speech: None, odds: a.odds.as_ref().map(|_| -1.0) }).collect()
                    }
                };
                events.push_back(VoiceEvent::Vad(answers));
            }
            VoiceOp::FeedStream(samples) => {
                let mut said = Vec::new();
                let fed = self.stream.as_mut().map_or(Ok(()), |s| timed(Stage::Decode, || s.feed(&samples, &mut said)));
                self.watch(|w| w.fed(samples.len()));
                events.extend(said);
                if let Err(why) = fed {
                    self.stream_failed(&why, events);
                }
            }
            VoiceOp::FinishStream { padding } => match self.stream.as_mut() {
                Some(s) => {
                    let mut said = Vec::new();
                    let done = timed(Stage::Decode, || s.finish(padding, &mut said));
                    events.extend(said);
                    if let Err(why) = done {
                        self.stream_failed(&why, events);
                    }
                }
                None => events.push_back(VoiceEvent::Failed(Failure::Recognition)),
            },
            VoiceOp::DecodeFun(call) => {
                match self.held.as_ref().and_then(|h| h.fun.as_ref()).and_then(|f| f.call(call, self.me.clone())) {
                    Some(n) => self.fun_calls = n,
                    None => events.push_back(VoiceEvent::Failed(Failure::FunUnavailable)),
                }
            }
            VoiceOp::AbortFun => {
                if let Some(f) = self.held.as_ref().and_then(|h| h.fun.as_ref()) {
                    f.abort(self.fun_calls);
                }
            }
            VoiceOp::RunTagger(text) => {
                let polish = self.held.as_mut().and_then(|h| h.polish.as_mut());
                let labels = polish.and_then(|p| timed(Stage::Tagger, || p.labels(&text)));
                events.push_back(VoiceEvent::Tagged(labels));
            }
            VoiceOp::Show(text) => {
                self.last_heard = now_ms();
                self.shows += 1;
                self.send(Turn::Show(String::from_utf16_lossy(&text)));
            }
            VoiceOp::Compose { typed, composing } => self.send(Turn::Compose {
                typed: String::from_utf16_lossy(&typed),
                composing: String::from_utf16_lossy(&composing),
            }),
            VoiceOp::Commit(text) => {
                self.send(Turn::Commit(String::from_utf16_lossy(&text)));
                if !text.is_empty() {
                    self.watch(Watch::typed);
                }
            }
            VoiceOp::Level(l) => self.send(Turn::Level(l)),
            VoiceOp::Hint(hint) => {
                let line = self.status.line(hint);
                self.send(Turn::Status(line));
            }
            VoiceOp::StopMic => {
                self.watch(Watch::mic_closed);
                self.send(Turn::StopMic);
            }
            VoiceOp::Stop(message) => {
                self.tap.state = TapState::Over;
                let talked = self.watch.take().map(|w| Box::new(w.over()));
                if self.out.send(Out::End(message, talked)).is_ok() {
                    (self.notify)();
                }
            }
            VoiceOp::Log(line) => crate::voice_numbers(&line),
        }
    }

    // as Android's recognizer throwing into VoiceListener: the talk fails, the stream not fed again
    fn stream_failed(&mut self, why: &str, events: &mut VecDeque<VoiceEvent>) {
        crate::voice_log(&format!("stream: {why}"));
        self.stream = None;
        events.push_back(VoiceEvent::Failed(Failure::Recognition));
    }

    // the models, silero and what the talk learnt kept for the next talk; let go a while after if none comes
    fn shelve(mut self) {
        let calibration = self.run.calibration_after();
        // it holds the recognizer too
        self.stream = None;
        let mut shelf = self.kept.lock().unwrap_or_else(|p| p.into_inner());
        let mut save = None;
        if let (Some(c), Some(h)) = (calibration, self.held.as_ref())
            && shelf.kept.calibration.insert((pack::name(h.pack.engine), h.pack.version), c) != Some(c)
            && let Some(file) = &shelf.kept.calibrations
        {
            save = Some((file.clone(), h.pack.engine, h.pack.version, c));
        }
        if let Some(mut v) = self.vad.take().filter(|v| !v.failed()) {
            v.reset();
            shelf.kept.vad = Some(v);
        }
        let shelved = self.held.take().map(|held| {
            let keep = if held.pack.engine == Engine::Fun { FUN_KEEP_MS } else { KEEP_MS };
            // models shelved by another talk meanwhile: torn down off the lock the keyboard's thread takes
            let_go_apart(shelf.shelved.replace(held));
            shelf.kept.ended += 1;
            (shelf.kept.ended, keep)
        });
        drop(shelf);
        // written off the lock too
        if let Some((file, engine, version, c)) = save {
            file.save(engine, version, &c);
        }
        let Some((ended, keep)) = shelved else { return };
        let (kept, room) = (self.kept.clone(), self.room);
        let _ = std::thread::Builder::new().name("voice-let-go".into()).spawn(move || {
            room.kept(Duration::from_millis(keep));
            let gone = {
                let mut shelf = kept.lock().unwrap_or_else(|p| p.into_inner());
                if shelf.kept.ended == ended { shelf.shelved.take() } else { None }
            };
            // dropped here, not under the lock: onnxruntime's and Fun-ASR's teardown takes a while
            drop(gone);
        });
    }
}

fn held(models: Models) -> std::io::Result<Held> {
    let place = models.place;
    let fun = models.fun.map(|f| FunThread::start(f, place.clone())).transpose()?;
    Ok(Held { pack: models.pack, recognizer: models.recognizer, fun, polish: models.polish, _place: place })
}

/// One keyboard's voice input: a talk at a time, its models kept between talks. Every call on the keyboard's thread,
/// none of them waiting on a talk.
pub struct Voice {
    loader: Arc<dyn Loader>,
    notify: Notify,
    room: &'static Room,
    shelf: Arc<Mutex<Shelf>>,
    talk: Option<TalkDoor>,
    holding: Option<Holding>,
    talked: Option<Box<Talked>>,
}

impl Drop for Voice {
    // the talk's thread would otherwise listen on for nobody till the quiet ends it
    fn drop(&mut self) {
        self.cancel();
    }
}

struct TalkDoor {
    to: Sender<In>,
    from: Receiver<Out>,
    answers: Sender<(u64, Answer)>,
    pcm: Vec<f32>,
    over: bool,
    // the Shows read, handed on or dropped
    seen: usize,
    // [In::Taken]s the talk has not heard of yet: what it shows till then went with no text, and is dropped
    takes: usize,
    // what those dropped would have typed as said: the talk's end, had it not heard by then, takes it for typed
    dropped: String,
    // what composes as last handed on, and what of it the app took that the talk has not heard of: its end holds that too
    composed: String,
    took: String,
    // the last of it left in the field as text, not sent: no caller says so yet, [PreviewWatch] knows gone and away alone
    left: bool,
    beat: Beat,
}

impl TalkDoor {
    fn new(to: Sender<In>, from: Receiver<Out>, answers: Sender<(u64, Answer)>) -> Self {
        let (pcm, dropped, composed, took) = Default::default();
        TalkDoor {
            to,
            from,
            answers,
            pcm,
            over: false,
            seen: 0,
            takes: 0,
            dropped,
            composed,
            took,
            left: false,
            beat: Beat::default(),
        }
    }

    // [text] the talk ends on, without what the app took before the talk heard of it
    fn last(&mut self, text: &str) -> String {
        let text = std::mem::take(&mut self.dropped) + text;
        if self.takes == 0 {
            return text;
        }
        rest_after(&text, &self.took, self.left)
    }
}

impl Voice {
    /// [notify]: [Voice::turn] may have something; called from the talk's thread.
    pub fn new(loader: Arc<dyn Loader>, notify: Notify, room: &'static Room) -> Self {
        Voice { loader, notify, room, shelf: Arc::default(), talk: None, holding: None, talked: None }
    }

    /// Fun-ASR's calibration kept across processes in [file].
    pub fn with_calibrations(self, file: Calibrations) -> Self {
        self.shelf.lock().unwrap_or_else(|p| p.into_inner()).kept.calibrations = Some(Arc::new(file));
        self
    }

    /// The pack replaced or gone: the models kept for it let go now, not at the next talk.
    pub fn let_go(&self) {
        let gone = self.shelf.lock().unwrap_or_else(|p| p.into_inner()).shelved.take();
        let_go_apart(gone);
    }

    /// The space is held for the talk on.
    pub fn holding(&self) -> bool {
        self.talking() && self.holding.is_some()
    }

    /// The held finger moved [dy] from where it went down: whether it is now in the cancel zone, none if unchanged.
    pub fn hold_moved(&mut self, dy: f32) -> Option<bool> {
        if !self.talking() {
            return None;
        }
        self.holding.as_mut()?.moved(dy)
    }

    fn held_said(&mut self, said: HoldSaid) {
        match said {
            HoldSaid::Press(p) => self.send(In::Press(p, now_ms())),
            HoldSaid::Cancel => self.cancel(),
            HoldSaid::Nothing => {}
        }
    }

    /// The field about to go: what was heard typed now; true when the talk was dropped with it instead (held in the
    /// cancel zone), when nothing of it may be typed.
    pub fn leave(&mut self) -> bool {
        let on = self.talking();
        self.press(Press::InputEnded);
        on && self.talk.is_none()
    }

    /// The last talk's numbers for the voice settings page, the text in the field [to_text] ms after the lift (below 0:
    /// none); empty when none was ended by a press.
    pub fn talked(&self, to_text: f64) -> String {
        self.talked.as_ref().map(|t| t.said(to_text)).unwrap_or_default()
    }

    /// The talk on hangs in a model's call: nothing told it is heard, and it would never end by itself.
    pub fn hung(&self) -> bool {
        let beat = |t: &TalkDoor| t.beat.load(std::sync::atomic::Ordering::Relaxed);
        self.talk.as_ref().is_some_and(|t| !t.over && now_ms() - beat(t) >= HUNG_MS)
    }

    /// A talk is on.
    pub fn talking(&self) -> bool {
        self.talk.as_ref().is_some_and(|t| !t.over)
    }

    /// The polish failures told already in this process: each said once.
    fn polish_hinted(&self) -> Vec<PolishFailure> {
        self.shelf.lock().unwrap_or_else(|p| p.into_inner()).kept.polish_hinted.clone()
    }

    /// A talk begins: the microphone is ArkTS's to open, its samples to [Voice::pcm]. One on still is dropped, and 测速
    /// stopped: the talk listens meanwhile, its models loaded once those measured are gone.
    pub fn begin(&mut self, mut start: Start) -> std::io::Result<()> {
        self.cancel();
        self.room.stop_measuring();
        self.talked = None;
        let (to, inbox) = mpsc::channel();
        let (out, from) = mpsc::channel();
        let (answers, answered) = mpsc::channel();
        let threshold = start.config.sensitivity.threshold();
        let id = TALKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let (vad, first, calibration) = {
            let mut shelf = self.shelf.lock().unwrap_or_else(|p| p.into_inner());
            let vad = shelf.kept.vad.take().filter(|v| v.threshold() == threshold);
            // a pack imported since: its own models, the old ones let go
            if shelf.shelved.as_ref().is_some_and(|h| h.pack != start.pack) {
                let_go_apart(shelf.shelved.take());
            }
            // taken: a let-go under way leaves them alone
            shelf.kept.ended += 1;
            let first = match shelf.shelved.take() {
                Some(h) => First::Kept(Box::new(h)),
                None => match shelf.loading.as_mut().filter(|l| l.pack == start.pack) {
                    Some(l) => {
                        l.heir = Some(to.clone());
                        First::Coming { placed: l.placed }
                    }
                    None => {
                        shelf.loading =
                            Some(Loading { pack: start.pack.clone(), loader: id, heir: None, placed: false });
                        First::Load
                    }
                },
            };
            let key = (pack::name(start.pack.engine), start.pack.version);
            if !shelf.kept.calibration.contains_key(&key)
                && let Some(c) = shelf.kept.calibrations.as_ref().and_then(|f| f.load(start.pack.engine, key.1))
            {
                shelf.kept.calibration.insert(key, c);
            }
            let c = shelf.kept.calibration.get(&key).copied().unwrap_or(CalibrationState::GUESS);
            (vad, first, c)
        };
        start.config.polish_hinted = self.polish_hinted();
        let (hold, pressed) = (start.hold, start.pressed);
        let pack = start.pack.clone();
        let language = Asking {
            out: out.clone(),
            notify: self.notify.clone(),
            answers: answered,
            next: 0,
            homophones: HashMap::new(),
        };
        let (loader, notify, kept, me) = (self.loader.clone(), self.notify.clone(), self.shelf.clone(), to.clone());
        let room = self.room;
        let beat = Beat::default();
        beats(&beat);
        let heard = beat.clone();
        let spawned = std::thread::Builder::new().name("voice".into()).spawn(move || {
            // silero, the base stream and the polish run here
            let _busy = crate::VoiceBusy::new();
            let vad =
                vad.or_else(|| loader.vad(threshold).inspect_err(|e| crate::voice_log(&format!("silero: {e}"))).ok());
            let (end, told, shelf) = (out.clone(), notify.clone(), kept.clone());
            let talk = Talk {
                id,
                pack,
                run: VoiceRun::new(start.config, Box::new(language)),
                inbox,
                me,
                out,
                notify,
                loader,
                room,
                kept,
                tap: VoiceTap { hold: hold.is_some() || pressed, ..VoiceTap::default() },
                status: CardStatus::default(),
                vad,
                held: None,
                stream: None,
                fun_calls: 0,
                loading: false,
                waiting: false,
                words: start.words,
                writing: Some(start.writing),
                calibration,
                last_heard: now_ms(),
                shows: 0,
                watch: None,
                beat: heard,
            };
            // as Android's door latches a panic: the talk ends as failed, the microphone closed, not left on
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| talk.run(first))).is_err() {
                crate::voice_log("voice: the talk panicked");
                if let Some(heir) = load_over(&shelf, id) {
                    let _ = heir.send(In::Loaded(Err(Failure::NoModel)));
                }
                if end.send(Out::End(Some(Message::RecognitionFailed), None)).is_ok() {
                    told();
                }
            }
        });
        // no talk to read it: the load this begin registered is no one's
        if spawned.is_err() {
            load_over(&self.shelf, id);
        }
        spawned?;
        self.talk = Some(TalkDoor { beat, ..TalkDoor::new(to, from, answers) });
        self.holding = hold.map(Holding::new);
        Ok(())
    }

    fn send(&self, msg: In) {
        if let Some(t) = &self.talk {
            let _ = t.to.send(msg);
        }
    }

    /// The microphone's 16-bit samples as read.
    pub fn pcm(&mut self, samples: &[i16]) {
        let Some(t) = self.talk.as_mut() else { return };
        t.pcm.extend(samples.iter().map(|&s| f32::from(s) / 32768.0));
        while t.pcm.len() >= BLOCK {
            let block: Vec<f32> = t.pcm.drain(..BLOCK).collect();
            let _ = t.to.send(In::Pcm(block, now_ms()));
        }
    }

    /// A recording in place of the microphone, for the tests on an emulator: fed at the microphone's pace, then a
    /// second of silence and the talk stopped as the quiet stops it (a tap would type only what shows by then, the
    /// recording's last words maybe not yet).
    pub fn clip(&self, samples: Vec<i16>) -> std::io::Result<()> {
        let Some(t) = &self.talk else { return Ok(()) };
        let to = t.to.clone();
        std::thread::Builder::new().name("voice-clip".into()).spawn(move || {
            let silence = std::iter::repeat_n(0, SAMPLE_RATE);
            let all: Vec<f32> = samples.into_iter().chain(silence).map(|s| f32::from(s) / 32768.0).collect();
            let start = Instant::now();
            for (n, block) in all.chunks(BLOCK).enumerate() {
                let due = start + Duration::from_millis(100 * n as u64);
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
                if to.send(In::Pcm(block.to_vec(), now_ms())).is_err() {
                    return;
                }
            }
            let _ = to.send(In::Press(Press::Quiet, now_ms()));
            // the tail is heard out of what the microphone goes on reading
            let quiet = vec![0.0; BLOCK];
            for _ in 0..30 {
                std::thread::sleep(Duration::from_millis(100));
                if to.send(In::Pcm(quiet.clone(), now_ms())).is_err() {
                    return;
                }
            }
        })?;
        Ok(())
    }

    /// While the space is held the finger's own acts ([Holding]) decide what the system's are.
    pub fn press(&mut self, press: Press) {
        let Some(h) = self.holding.as_mut().filter(|_| self.talk.as_ref().is_some_and(|t| !t.over)) else {
            return self.send(In::Press(press, now_ms()));
        };
        let said = match press {
            Press::Lift => h.lift(),
            Press::Again => h.again(),
            Press::Interrupted => h.interrupted(),
            Press::Hidden => h.hidden(),
            Press::InputEnded => h.field_left(),
            Press::Dropped => h.dropped(),
            Press::Mic | Press::Mask | Press::Outside | Press::Quiet => HoldSaid::Nothing,
        };
        self.held_said(said);
    }

    /// Begun by a press that was a tap ([VoiceEvent::GoesOn]).
    pub fn goes_on(&self) {
        self.send(In::Event(VoiceEvent::GoesOn));
    }

    /// The microphone could not be opened or read.
    pub fn failed(&self, why: Failure) {
        self.send(In::Event(VoiceEvent::Failed(why)));
    }

    /// The phone as it is now ([phone_tier]): the enhanced voice hears part by part while it is hot, or saves power.
    pub fn heat(&self, level: i32, power_mode: i32) {
        self.send(In::Event(VoiceEvent::Heat(phone_tier(level, power_mode))));
    }

    pub fn field(&self, same_field: bool, password: bool, owns_composing: bool) {
        self.send(In::Event(VoiceEvent::FieldInfo { same_field, password, owns_composing }));
    }

    /// What the app did with what the talk composed; sent or left as text, only what had shown went.
    pub fn taken(&mut self, how: Taken) {
        let Some(t) = self.talk.as_mut().filter(|_| how != Taken::Away) else {
            return self.send(In::Event(VoiceEvent::Taken(how)));
        };
        t.takes += 1;
        t.took += &std::mem::take(&mut t.composed);
        t.left = how == Taken::Left;
        let _ = t.to.send(In::Taken { how, seen: t.seen });
    }

    /// Slid away, the keyboard gone: nothing typed.
    pub fn cancel(&mut self) {
        self.holding = None;
        if let Some(t) = self.talk.take() {
            let _ = t.to.send(In::Event(VoiceEvent::UserCancel));
        }
    }

    /// What to do now, the language's questions answered by [answer] meanwhile.
    pub fn turn(&mut self, answer: &mut dyn FnMut(&Ask) -> Answer) -> Vec<Turn> {
        let Some(t) = self.talk.as_mut() else { return Vec::new() };
        let mut turns = Vec::new();
        while let Ok(out) = t.from.try_recv() {
            match out {
                Out::Told => {
                    t.takes -= 1;
                    t.dropped.clear();
                    t.took.clear();
                }
                Out::Turn(turn) => {
                    if matches!(turn, Turn::Show(_)) {
                        t.seen += 1;
                    }
                    match turn {
                        Turn::Show(_) if t.takes > 0 => {}
                        Turn::Compose { typed, .. } if t.takes > 0 => t.dropped.push_str(&typed),
                        Turn::Commit(text) => turns.push(Turn::Commit(t.last(&text))),
                        turn => {
                            if let Turn::Compose { composing, .. } = &turn {
                                t.composed.clone_from(composing);
                            }
                            turns.push(turn);
                        }
                    }
                }
                // a second, the talk having panicked after its own
                Out::End(..) if t.over => {}
                Out::End(message, talked) => {
                    t.over = true;
                    self.talked = talked;
                    // with no Commit of its own
                    if !t.dropped.is_empty() {
                        turns.push(Turn::Commit(t.last("")));
                    }
                    if let Some(Message::PolishFailed(why)) = message {
                        self.shelf.lock().unwrap_or_else(|p| p.into_inner()).kept.polish_hinted.push(why);
                    }
                    turns.push(Turn::End(message.map(said).unwrap_or("")));
                }
                Out::Ask(id, ask) => {
                    let a = answer(&ask);
                    if !matches!(ask, Ask::Stretches(_)) {
                        let _ = t.answers.send((id, a));
                    }
                }
            }
        }
        if t.over {
            self.talk = None;
            self.holding = None;
        }
        turns
    }
}

/// A voice pack in the data group: youmo-pack's shelf, under [root], its files unpacked for the models to read.
pub mod pack {
    use super::PackAt;
    use crate::packs::{Stopped, Watch};
    use std::fs::File;
    use std::io::{Read, Seek, SeekFrom};
    use std::path::{Path, PathBuf};
    use youmo_pack::manifest::{Manifest, PackKind};
    use youmo_pack::shelf::{CURRENT, Checker, ImportResult, Ports, Reason, Refusal, Shelf, Status, VerifyDue};
    use youmo_voice::run::Engine;

    // room past the files for the file system
    const MARGIN: u64 = 16 << 20;

    /// Why this phone cannot run a pack's engine ([youmo_pack::built::engine_refusal]); asked of an import alone.
    pub type Phone = fn(&str) -> Option<Reason>;

    struct Given {
        free: u64,
        phone: Phone,
    }

    impl Ports for Given {
        fn now_ms(&self) -> i64 {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
        }

        fn free_space(&self, _dir: &Path) -> u64 {
            self.free
        }

        fn refusal(&self, engine: &str) -> Option<Reason> {
            (self.phone)(engine)
        }

        fn log(&self, line: &str) {
            crate::voice_numbers(line);
        }
    }

    fn shelf(checker: Checker, root: &Path) -> Shelf {
        importing(checker, root, 0, |_| None)
    }

    fn importing(checker: Checker, root: &Path, free: u64, phone: Phone) -> Shelf {
        let s = Shelf::new(root.to_path_buf(), checker, MARGIN, Box::new(Given { free, phone }));
        s.load(false);
        s
    }

    fn engine_of(m: &Manifest) -> Engine {
        if m.engine == youmo_pack::built::FUN { Engine::Fun } else { Engine::Base }
    }

    /// `PackImports.name`: what the user calls it.
    pub fn name(engine: Engine) -> &'static str {
        match engine {
            Engine::Fun => "增强语音包",
            Engine::Base => "基础语音包",
        }
    }

    /// Bytes as the user reads them: GB past one, else MB, rounded up.
    pub fn shown_size(bytes: u64) -> String {
        shown(bytes, u64::div_ceil)
    }

    /// The room left, rounded down: too little never reads as the size needed.
    pub fn shown_free(bytes: u64) -> String {
        shown(bytes, |n, by| n / by)
    }

    fn shown(bytes: u64, rounded: fn(u64, u64) -> u64) -> String {
        if bytes >= 1_000_000_000 {
            let tenths = rounded(bytes, 100_000_000);
            format!("{}.{} GB", tenths / 10, tenths % 10)
        } else {
            format!("{} MB", rounded(bytes, 1_000_000))
        }
    }

    /// The installed voice pack; none without one this build takes.
    pub fn installed(checker: Checker, root: &Path) -> Option<PackAt> {
        let s = shelf(checker, root);
        let m = s.installed(PackKind::Voice).filter(|_| matches!(s.status(PackKind::Voice), Status::Ready(_)))?;
        let dir: PathBuf = s.dir(PackKind::Voice)?.join("voice");
        Some(PackAt { dir: dir.to_string_lossy().into_owned(), engine: engine_of(&m), version: m.version })
    }

    /// What there is under [root], as Android's `PackStatus`.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum State {
        Missing,
        Ready {
            engine: Engine,
            version: i32,
            size: u64,
        },
        /// [needed]: the oldest version this build takes.
        NeedsUpdate {
            engine: Engine,
            version: i32,
            needed: i32,
        },
        NeedsNewerApp {
            engine: Engine,
            version: i32,
        },
        Damaged {
            engine: Engine,
            version: i32,
        },
    }

    pub fn state(checker: Checker, root: &Path) -> State {
        let s = shelf(checker, root);
        match s.status(PackKind::Voice) {
            Status::Missing => State::Missing,
            Status::Ready(m) => State::Ready { engine: engine_of(&m), version: m.version, size: m.size() },
            Status::NeedsUpdate(m) => {
                State::NeedsUpdate { engine: engine_of(&m), version: m.version, needed: needed(&m) }
            }
            Status::NeedsNewerApp(m) => State::NeedsNewerApp { engine: engine_of(&m), version: m.version },
            Status::Damaged(m) => State::Damaged { engine: engine_of(&m), version: m.version },
        }
    }

    fn needed(m: &Manifest) -> i32 {
        youmo_pack::built::requirements()
            .get(&PackKind::Voice)
            .and_then(|r| r.min_version.get(&m.engine).copied())
            .unwrap_or(m.version)
    }

    /// The microphone's tip for a pack it cannot use (`VoiceFeature.packReady`); none for a ready one.
    pub fn tip(state: &State) -> Option<String> {
        Some(match state {
            State::Ready { .. } => return None,
            State::Missing => "请在幽默输入法 App 里导入语音包".into(),
            State::NeedsUpdate { needed, .. } => {
                format!("请在幽默输入法 App 里把语音包更新到 v{needed}")
            }
            State::NeedsNewerApp { version, .. } => format!("语音包 v{version} 是给更新版应用的：请更新幽默输入法"),
            State::Damaged { .. } => "语音包已损坏：请在幽默输入法 App 里重新导入".into(),
        })
    }

    /// The App's row (`pack_status_*`): which pack and in what state.
    pub fn line(state: &State) -> String {
        match state {
            State::Missing => "还没有语音包：语音输入要用它，可以不导入".into(),
            State::Ready { engine, version, size } => format!("{} v{version}（{}）", name(*engine), shown_size(*size)),
            State::NeedsUpdate { engine, version, needed } => {
                format!("{}需要更新到 v{needed}（现在是 v{version}）", name(*engine))
            }
            State::NeedsNewerApp { engine, version } => {
                format!("{} v{version} 是给更新版应用的：请更新幽默输入法", name(*engine))
            }
            State::Damaged { engine, version } => format!("{} v{version} 已损坏，请重新导入", name(*engine)),
        }
    }

    /// The pointer to the generation in use: another import, or none, reads otherwise. Cheap: one small file.
    pub fn stamp(root: &Path) -> String {
        std::fs::read_to_string(root.join(PackKind::Voice.id()).join(CURRENT)).unwrap_or_default()
    }

    /// Which slot the picked file is for by its signed manifest; none for one that is not a pack of ours.
    pub fn kind(checker: Checker, file: File, root: &Path) -> Option<PackKind> {
        shelf(checker, root).manifest_of(file).map(|m| m.kind)
    }

    /// The pack read through where it is due ([Shelf::due]), as Android does: once after its import, then every 30 days
    /// while [charging]. Whether it turned out damaged, which the shelf keeps.
    pub fn verify(checker: Checker, root: &Path, charging: bool) -> bool {
        let s = shelf(checker, root);
        let due = s.due(PackKind::Voice);
        (due == VerifyDue::Unverified || due == VerifyDue::Stale && charging) && s.verify(PackKind::Voice)
    }

    /// The settings row's estimate of how the enhanced pack keeps up here (`voice_estimate_*`); empty for another pack, or
    /// before a talk taught it.
    pub fn estimate(state: &State, kept: &super::Calibrations) -> &'static str {
        let State::Ready { engine: engine @ Engine::Fun, version, .. } = state else { return "" };
        match kept.load(*engine, *version).and_then(|c| c.streams()) {
            Some(true) => "估计：这台手机说话时就出字",
            Some(false) => "估计：这台手机说完一段出一段",
            None => "",
        }
    }

    /// What importing the pack in [file] from [offset] would replace, as the question asked first (Android's
    /// `pack_replace_engine`, `pack_replace_newer`); none: nothing to ask.
    /// Nor where the import would refuse it, which then says why.
    pub fn replacing(checker: Checker, phone: Phone, mut file: File, offset: u64, root: &Path) -> Option<String> {
        file.seek(SeekFrom::Start(offset)).ok()?;
        let s = importing(checker, root, 0, phone);
        let m = s.manifest_of(file)?;
        let r = s.replacing(&m)?;
        let (old, new) = (&r.installed, &m);
        if r.cross_engine {
            Some(format!(
                "导入{}（v{}，{}）会替换现在的{}（v{}，{}），要替换吗？",
                name(engine_of(new)),
                new.version,
                shown_size(new.size()),
                name(engine_of(old)),
                old.version,
                shown_size(old.size())
            ))
        } else if r.older {
            Some(format!("手机上是更新的 v{}，要换成 v{} 吗？", old.version, new.version))
        } else {
            None
        }
    }

    /// A voice pack put on the shelf: what it is, and what it replaced.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Imported {
        pub engine: Engine,
        pub version: i32,
        pub replaced: Option<(Engine, i32)>,
        /// The same pack was there, its files intact: nothing copied.
        pub already: bool,
    }

    // the import's reads fail once it is cancelled: the shelf then drops what it staged
    struct Watched<'a, R> {
        inner: R,
        watch: &'a Watch,
    }

    impl<R: Read> Read for Watched<'_, R> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.watch.cancelled() {
                return Err(std::io::Error::other("cancelled"));
            }
            self.inner.read(buf)
        }
    }

    /// The pack in [file] from [offset] for [length] bytes (a HAP's rawfile lies inside the HAP) put on the shelf at
    /// [root], [free] bytes free there, [watch] told how far it is and asked whether to stop. The pack in use is as
    /// it was unless all of the new one checks; the one it replaces is kept till [sweep].
    #[allow(clippy::too_many_arguments)]
    pub fn import_watched(
        checker: fn() -> Checker,
        phone: Phone,
        mut file: File,
        offset: u64,
        length: u64,
        root: &Path,
        free: u64,
        watch: &Watch,
    ) -> Result<Imported, Stopped> {
        let told = checker();
        let refused = |r: Refusal| Stopped::Refused(crate::packs::refused(&told, r));
        let io = |e: std::io::Error| Stopped::Refused(e.to_string());
        file.seek(SeekFrom::Start(offset)).map_err(io)?;
        let kind = told.begin_file(file.try_clone().map_err(io)?).map(|c| c.manifest().kind);
        match kind {
            Ok(PackKind::Voice) => {}
            Ok(PackKind::Text) => return Err(Stopped::Refused("这是文字包，不是语音包：请点「导入文字包」".into())),
            Err(r) => return Err(refused(r)),
        }
        file.seek(SeekFrom::Start(offset)).map_err(io)?;
        let s = importing(checker(), root, free, phone);
        let before = s.installed(PackKind::Voice);
        let input = Watched { inner: file.take(length), watch };
        let made = s.import(input, &mut |copied, total| watch.told(copied, total));
        // a cancel that came once all was read is too late: the pack is in place, and said so
        if watch.cancelled() && matches!(made, ImportResult::Refused(_)) {
            return Err(Stopped::Cancelled);
        }
        match made {
            ImportResult::Imported { manifest, replaced } => Ok(Imported {
                engine: engine_of(&manifest),
                version: manifest.version,
                replaced: replaced.map(|r| (engine_of(&r), r.version)),
                already: false,
            }),
            ImportResult::AlreadyThere(m) => {
                Ok(Imported { engine: engine_of(&m), version: m.version, replaced: None, already: true })
            }
            // the old one stays till the new one is in: room for both
            ImportResult::Refused(Refusal::NoSpace { need, free }) => Err(Stopped::Refused(match before {
                Some(_) => format!(
                    "空间不够：替换需要约 {} 空闲空间（旧包在新包装好后才删），现在只有 {}",
                    shown_size(need),
                    shown_free(free)
                ),
                None => format!("空间不够：导入需要约 {} 空闲空间，现在只有 {}", shown_size(need), shown_free(free)),
            })),
            ImportResult::Refused(r) => Err(refused(r)),
        }
    }

    /// [import_watched] with no one watching: its version, or what is told why not.
    pub fn import(
        checker: fn() -> Checker,
        phone: Phone,
        file: File,
        offset: u64,
        length: u64,
        root: &Path,
        free: u64,
    ) -> Result<i32, String> {
        match import_watched(checker, phone, file, offset, length, root, free, &Watch::default()) {
            Ok(i) => Ok(i.version),
            Err(Stopped::Refused(said)) => Err(said),
            Err(Stopped::Cancelled) => Err("cancelled".into()),
        }
    }

    /// The generations an import replaced, the one in use kept. A keyboard still reading an old one keeps its open
    /// files and maps.
    pub fn sweep(checker: Checker, root: &Path) {
        shelf(checker, root).sweep();
    }

    /// The voice pack gone: nothing names a generation in use, so all of them go.
    pub fn delete(checker: Checker, root: &Path) -> std::io::Result<()> {
        let dir = root.join(PackKind::Voice.id());
        match std::fs::remove_file(dir.join(CURRENT)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        shelf(checker, root).tidy();
        Ok(())
    }
}

/// `VoiceWritingManager.writing`: a talk's writing, [units] (单位写成符号) and the rules in [text] (语音写法's file),
/// with what is told once of a file this build reads only in part, or not at all (the rest still goes).
pub fn writing_of(units: bool, text: &str) -> (youmo_voice::writing::VoiceWriting, Option<String>) {
    use youmo_voice::writing::{VoiceWriting, parse};
    let read = parse(&text.encode_utf16().collect::<Vec<u16>>());
    let note = if read.newer {
        Some("语音写法是新版本的输入法存的，这个版本读不了，也不会改动它".to_string())
    } else if !read.skipped.is_empty() {
        Some(format!(
            "语音写法里有 {} 行读不懂，没有用上，其余照常：到 设置 → 语音输入 → 语音写法 看看",
            read.skipped.len()
        ))
    } else {
        None
    };
    let writing =
        if !units && read.rules.is_empty() { VoiceWriting::none() } else { VoiceWriting::new(units, &read.rules) };
    (writing, note)
}

/// `VoiceEndMark` by its name as stored; Auto for any other.
pub fn end_mark(name: &str) -> youmo_voice::end::Mode {
    match name {
        "Keep" => youmo_voice::end::Mode::Keep,
        "Drop" => youmo_voice::end::Mode::Drop,
        _ => youmo_voice::end::Mode::Auto,
    }
}

/// 怎么开始说话's line (`VoiceSettingsFragment.startLine`): [hold_talks] the space's long press set to talk, [toolbar]
/// the toolbar's setting as stored.
pub fn start_line(hold_talks: bool, toolbar: &str) -> &'static str {
    use youmo_board::toolbar::{Button, ToolbarConfig};
    use youmo_voice::session::VoiceStart;
    let bar = ToolbarConfig::parse(toolbar);
    let mic = bar.shows(Button::Voice);
    match VoiceStart::of(hold_talks, mic) {
        VoiceStart::HoldOrMic => "按住空格说话，或点工具栏的麦克风",
        VoiceStart::Hold => "按住空格说话",
        VoiceStart::Mic => "点工具栏的麦克风说话；长按空格没设成说话",
        VoiceStart::Neither => "长按空格没设成说话，工具栏上也没有麦克风",
    }
}

/// 语音写法's page (`VoiceWritingFragment`): the rules as a list, what the user is told of them.
pub mod writing_page {
    use youmo_voice::writing::{self, Problem, Rule};

    const REASONS_SHOWN: usize = 8;
    const LINE_SHOWN: usize = 24;

    fn u16s(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn text(t: &[u16]) -> String {
        String::from_utf16_lossy(t)
    }

    /// One row as plain strings.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Row {
        pub said: String,
        pub written: String,
        pub after_number: bool,
    }

    impl From<&Rule> for Row {
        fn from(r: &Rule) -> Self {
            Row { said: text(&r.said), written: text(&r.written), after_number: r.after_number }
        }
    }

    fn rules(rows: &[Row]) -> Vec<Rule> {
        rows.iter().map(|r| Rule::new(&r.said, &r.written, r.after_number)).collect()
    }

    pub fn said(problem: Problem) -> &'static str {
        match problem {
            Problem::NoSaid => "填上说法",
            Problem::SaidTooLong => "说法最多 16 个字",
            Problem::MarkInSaid => "说法里不能有空格和标点",
            Problem::NoWritten => "填上写法",
            Problem::WrittenTooLong => "写法最多 32 个字",
            Problem::TabInWritten => "写法里不能有 Tab 或换行",
            Problem::BadFlag => "第三格只能是「数字后」",
            Problem::TooMany => "语音写法最多 500 条",
            Problem::Newer => "是新版本的输入法写的，这个版本读不了",
        }
    }

    /// The file read: its rules, the lines kept as they are (written back after the rules), how many of those did not
    /// read, and whether a later version wrote it (then neither shown nor saved over).
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Page {
        pub rows: Vec<Row>,
        pub unread: Vec<String>,
        pub skipped: usize,
        pub newer: bool,
    }

    pub fn read(file: &str) -> Page {
        let r = writing::parse(&u16s(file));
        Page {
            rows: r.rules.iter().map(Row::from).collect(),
            unread: r.unread.iter().map(|l| text(l)).collect(),
            skipped: r.skipped.len(),
            newer: r.newer,
        }
    }

    pub fn format(rows: &[Row], unread: &[String]) -> String {
        let unread: Vec<Vec<u16>> = unread.iter().map(|l| u16s(l)).collect();
        text(&writing::format(&rules(rows), &unread))
    }

    /// The dialog's fields, trimmed, as a row in place of the one [was] names (none: a new one): the list as it then is,
    /// or what is wrong and under which field (`said` or `written`).
    pub fn edited(
        rows: &[Row],
        was: Option<&str>,
        said: &str,
        written: &str,
        after_number: bool,
    ) -> Result<Vec<Row>, (&'static str, &'static str)> {
        let (said, written) = (said.trim(), written.trim());
        if let Some(p) = writing::problem(&u16s(said), &u16s(written)) {
            let field = if matches!(p, Problem::NoSaid | Problem::SaidTooLong | Problem::MarkInSaid) {
                "said"
            } else {
                "written"
            };
            return Err((field, self::said(p)));
        }
        if rows.iter().any(|r| r.said == said && Some(r.said.as_str()) != was) {
            return Err(("said", "这个说法已经在列表里，点它编辑"));
        }
        let row = Row { said: said.into(), written: written.into(), after_number };
        let mut out = rows.to_vec();
        match was.and_then(|w| out.iter().position(|r| r.said == w)) {
            Some(i) => out[i] = row,
            None if out.len() >= writing::MAX_RULES => return Err(("said", "语音写法最多 500 条")),
            None => out.push(row),
        }
        Ok(out)
    }

    /// A file laid over [rows]: the list as it would be, and what the dialog says before anything changes; `changed`
    /// false when nothing would.
    pub fn imported(rows: &[Row], file: &str) -> (Vec<Row>, String, bool) {
        let read = writing::parse(&u16s(file));
        let made = writing::importing(&rules(rows), &read.rules);
        let skipped = read.skipped.len() + made.full.len();
        let mut said = format!("新增 {} 条，更新 {} 条，跳过 {} 行", made.added, made.updated, skipped);
        let reasons: Vec<String> = read
            .skipped
            .iter()
            .map(|s| {
                let line: String = text(&s.text).chars().take(LINE_SHOWN).collect();
                format!("第 {} 行「{line}」：{}", s.line, self::said(s.problem))
            })
            .chain(made.full.iter().map(|r| format!("「{}」：语音写法已满 500 条", text(&r.said))))
            .collect();
        for r in reasons.iter().take(REASONS_SHOWN) {
            said.push('\n');
            said.push_str(r);
        }
        if reasons.len() > REASONS_SHOWN {
            said.push_str("\n…");
        }
        (made.rules.iter().map(Row::from).collect(), said, made.added + made.updated > 0)
    }
}

/// The 16-bit mono samples of a WAV file's data chunk; its rate must be [SAMPLE_RATE].
pub fn wav(bytes: &[u8]) -> Result<Vec<i16>, String> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let (mut at, mut format) = (12, None);
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let len = u32::from_le_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]]) as usize;
        let body = &bytes[at + 8..(at + 8 + len).min(bytes.len())];
        if id == b"fmt " && body.len() >= 16 {
            let u16_at = |i: usize| u16::from_le_bytes([body[i], body[i + 1]]);
            let rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            format = Some((u16_at(0), u16_at(2), rate, u16_at(14)));
        } else if id == b"data" {
            return match format {
                Some((1, 1, rate, 16)) if rate as usize == SAMPLE_RATE => {
                    Ok(body.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect())
                }
                f => Err(format!("not 16 kHz mono 16-bit PCM: {f:?}")),
            };
        }
        // chunks are padded to an even length
        at += 8 + len + (len & 1);
    }
    Err("no data chunk".into())
}

// "0-3,8" as its cores, for voice_models' line of where a talk's models run (ohos alone)
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
pub(crate) fn cpu_list(list: &str) -> Vec<usize> {
    list.split(',')
        .filter_map(|r| match r.split_once('-') {
            Some((a, b)) => Some((a.trim().parse().ok()?..=b.trim().parse().ok()?).collect::<Vec<usize>>()),
            None => r.trim().parse().ok().map(|c| vec![c]),
        })
        .flatten()
        .collect()
}

// the allowed cores by top clock: "3100×1 2700×2", fastest first
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
pub(crate) fn clocks(allowed: &[usize], freqs: &[i64]) -> String {
    let mut by: Vec<(i64, usize)> = Vec::new();
    for &c in allowed {
        let mhz = freqs.get(c).copied().unwrap_or(0) / 1000;
        if mhz <= 0 {
            continue;
        }
        match by.iter_mut().find(|(m, _)| *m == mhz) {
            Some((_, n)) => *n += 1,
            None => by.push((mhz, 1)),
        }
    }
    by.sort_by_key(|b| std::cmp::Reverse(b.0));
    by.iter().map(|(m, n)| format!("{m}×{n}")).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use youmo_voice::choice::Heard;
    use youmo_voice::end::{Field, Mode};
    use youmo_voice::quiet::Sensitivity;
    use youmo_voice::segments::SegmentResult;

    fn t(s: &str) -> Text {
        s.encode_utf16().collect()
    }

    fn pack(engine: Engine) -> PackAt {
        PackAt { dir: "/pack".into(), engine, version: 4 }
    }

    // speech where the window is not silent
    // at [threshold]; failing for good after [fails_after] windows, as silero's -1
    struct LoudVad {
        threshold: f32,
        fails_after: Option<usize>,
        windows: usize,
    }

    impl Vad for LoudVad {
        fn windows(&mut self, asks: &[VadAsk]) -> Vec<VadAnswer> {
            asks.iter()
                .map(|a| {
                    self.windows += 1;
                    if self.failed() {
                        return VadAnswer { speech: None, odds: None };
                    }
                    let loud = a.for_silero.iter().any(|s| s.abs() > 0.01);
                    VadAnswer { speech: Some(loud), odds: a.odds.as_ref().map(|_| if loud { 0.9 } else { 0.05 }) }
                })
                .collect()
        }

        fn reset(&mut self) {}

        fn threshold(&self) -> f32 {
            self.threshold
        }

        fn failed(&self) -> bool {
            self.fails_after.is_some_and(|n| self.windows > n)
        }
    }

    struct FakeStream {
        fed: usize,
        says: Text,
        // a decode failing once this much is fed, or panicking
        breaks_at: Option<usize>,
        panics: bool,
    }

    impl Stream for FakeStream {
        fn feed(&mut self, samples: &[f32], said: &mut Vec<VoiceEvent>) -> Result<(), String> {
            self.fed += samples.len();
            if self.fed >= SAMPLE_RATE / 2 {
                said.push(VoiceEvent::Partial(self.says.clone()));
            }
            if self.breaks_at.is_some_and(|at| self.fed >= at) {
                if self.panics {
                    panic!("decode panicked");
                }
                return Err("decode failed".into());
            }
            Ok(())
        }

        fn finish(&mut self, _padding: usize, said: &mut Vec<VoiceEvent>) -> Result<(), String> {
            voice_watch::decoding(|| std::thread::sleep(Duration::from_millis(20)));
            let text = if self.fed > 0 { self.says.clone() } else { Text::new() };
            let heard = Heard { nbest: vec![text.clone()], scores: vec![0.0], text: text.clone() };
            said.push(VoiceEvent::Final { result: SegmentResult { text, first_time: Some(0.1) }, heard });
            Ok(())
        }
    }

    struct FakeRecognizer {
        lists: Arc<Mutex<Vec<(String, String)>>>,
        breaks_at: Option<usize>,
        panics: bool,
    }

    impl Recognizer for FakeRecognizer {
        fn stream(&mut self, hotwords: &str, blocked: &str) -> Result<Box<dyn Stream>, String> {
            self.lists.lock().unwrap().push((hotwords.into(), blocked.into()));
            let (breaks_at, panics) = (self.breaks_at, self.panics);
            Ok(Box::new(FakeStream { fed: 0, says: t("你好世界"), breaks_at, panics }))
        }
    }

    // each call slow, so an abort has one to cut short
    struct FakeFun {
        aborted: Arc<AtomicBool>,
        calls: Arc<AtomicUsize>,
        part_ends: Arc<AtomicUsize>,
        ms: u64,
    }

    impl Fun for FakeFun {
        fn call(&mut self, _call: &FunCall) -> Result<Option<FunResult>, String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            for _ in 0..self.ms {
                if self.aborted.load(Ordering::SeqCst) {
                    return Ok(None);
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            Ok(Some(FunResult { text: t("你好世界"), ms: 20, hit_cap: false }))
        }

        fn part_end(&mut self) {
            self.part_ends.fetch_add(1, Ordering::SeqCst);
        }

        fn aborter(&self) -> Arc<dyn Fn() + Send + Sync> {
            let a = self.aborted.clone();
            Arc::new(move || a.store(true, Ordering::SeqCst))
        }

        fn reset_abort(&mut self) {
            self.aborted.store(false, Ordering::SeqCst);
        }
    }

    #[derive(Default)]
    struct FakeLoader {
        fail: bool,
        // each load this slow
        load_ms: u64,
        breaks_at: Option<usize>,
        panics: bool,
        // silero failing after this many windows
        vad_fails_after: Option<usize>,
        loads: AtomicUsize,
        vads: AtomicUsize,
        lists: Arc<Mutex<Vec<(String, String)>>>,
        fun_calls: Arc<AtomicUsize>,
        // each Fun call this much slower
        fun_ms: u64,
        // the QoS each load's and each talk's thread had as it reached here
        qos: Arc<Mutex<Vec<(&'static str, i32)>>>,
    }

    impl Loader for FakeLoader {
        fn load(&self, pack: &PackAt) -> Result<Models, Failure> {
            self.loads.fetch_add(1, Ordering::SeqCst);
            self.qos.lock().unwrap().push(("load", crate::voice_qos()));
            std::thread::sleep(Duration::from_millis(self.load_ms));
            if self.fail {
                return Err(Failure::NoModel);
            }
            let base = pack.engine == Engine::Base;
            Ok(Models {
                pack: pack.clone(),
                recognizer: base.then(|| {
                    let (lists, breaks_at, panics) = (self.lists.clone(), self.breaks_at, self.panics);
                    Box::new(FakeRecognizer { lists, breaks_at, panics }) as Box<dyn Recognizer>
                }),
                fun: (!base).then(|| {
                    let calls = self.fun_calls.clone();
                    let ms = 20 + self.fun_ms;
                    Box::new(FakeFun { aborted: Arc::default(), calls, part_ends: Arc::default(), ms }) as Box<dyn Fun>
                }),
                polish: None,
                place: None,
            })
        }

        fn vad(&self, threshold: f32) -> Result<Box<dyn Vad>, String> {
            self.vads.fetch_add(1, Ordering::SeqCst);
            self.qos.lock().unwrap().push(("talk", crate::voice_qos()));
            Ok(Box::new(LoudVad { threshold, fails_after: self.vad_fails_after, windows: 0 }))
        }
    }

    fn start(engine: Engine) -> Start {
        let config = RunConfig {
            as_it_goes: false,
            composes: true,
            end_mark: Mode::Auto,
            field: Field::Chat,
            polish_hinted: Vec::new(),
            enhanced: matches!(engine, Engine::Fun),
            sensitivity: Sensitivity::Normal,
            marks_as_spaces: false,
        };
        Start {
            pack: pack(engine),
            config,
            words: VoiceWords::none(),
            writing: youmo_voice::writing::VoiceWriting::none(),
            pressed: false,
            hold: None,
        }
    }

    fn voice(loader: Arc<FakeLoader>) -> Voice {
        Voice::new(loader, Arc::new(|| {}), crate::voice_room::tests::room())
    }

    fn tone(loud: bool) -> Vec<i16> {
        (0..BLOCK).map(|i| if loud { (3000.0 * ((i as f32) * 0.3).sin()) as i16 } else { 0 }).collect()
    }

    // the keyboard's thread: turns taken till the talk ends, the language answering none
    fn till_end(v: &mut Voice, answer: &mut dyn FnMut(&Ask) -> Answer) -> Vec<Turn> {
        let mut all = Vec::new();
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            all.extend(v.turn(answer));
            if all.iter().any(|t| matches!(t, Turn::End(_))) {
                return all;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("never ended: {all:?}");
    }

    // the microphone read on till it closes, as after a lift: the tail heard out
    fn till_end_listening(v: &mut Voice) -> Vec<Turn> {
        let mut all = Vec::new();
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            v.pcm(&tone(false));
            all.extend(v.turn(&mut none));
            if all.iter().any(|t| matches!(t, Turn::End(_))) {
                return all;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("never ended: {all:?}");
    }

    // the talk's thread has shelved its models, as it does once it ends
    fn till_shelved(v: &Voice) {
        let until = Instant::now() + Duration::from_secs(10);
        while v.shelf.lock().unwrap().shelved.is_none() {
            assert!(Instant::now() < until, "never shelved");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    // turns taken till [shown] are all there
    fn till_shown(v: &mut Voice, shown: &[Turn]) -> Vec<Turn> {
        let mut all = Vec::new();
        let until = Instant::now() + Duration::from_secs(10);
        while !shown.iter().all(|s| all.contains(s)) {
            assert!(Instant::now() < until, "never shown: {all:?}");
            all.extend(v.turn(&mut none));
            std::thread::sleep(Duration::from_millis(5));
        }
        all
    }

    fn talk(v: &mut Voice, blocks: usize, loud: bool) {
        for _ in 0..blocks {
            v.pcm(&tone(loud));
        }
    }

    fn committed(turns: &[Turn]) -> Vec<String> {
        turns.iter().filter_map(|t| if let Turn::Commit(s) = t { Some(s.clone()) } else { None }).collect()
    }

    fn none(_: &Ask) -> Answer {
        Answer::None
    }

    #[test]
    fn a_base_talk_shows_what_it_hears_and_types_it_on_the_mic_tapped() {
        let loader = Arc::new(FakeLoader::default());
        let mut v = voice(loader.clone());
        let mut s = start(Engine::Base);
        s.words.hotwords = "你 好".into();
        s.words.blocked = "坏 词".into();
        v.begin(s).unwrap();
        talk(&mut v, 20, true);
        till_shown(&mut v, &[Turn::Show("你好世界".into()), Turn::Status("正在听…")]);
        v.press(Press::Mic);
        let turns = till_end(&mut v, &mut none);
        assert_eq!(vec!["你好世界".to_string()], committed(&turns));
        assert!(turns.contains(&Turn::StopMic));
        assert!(!v.talking());
        assert_eq!(vec![("你 好".to_string(), "坏 词".to_string())], *loader.lists.lock().unwrap());
    }

    // shown on the talk's side only as the app sent the text: it comes after it, once
    // @Uat("VO-29")
    #[test]
    fn what_had_not_shown_as_the_app_took_the_text_is_shown_after_it() {
        for how in [Taken::Gone, Taken::Left] {
            let mut v = voice(Arc::new(FakeLoader::default()));
            v.begin(start(Engine::Base)).unwrap();
            v.field(true, false, true);
            talk(&mut v, 20, true);
            // shown by the talk, not read here yet
            let door = v.talk.as_mut().unwrap();
            let (on, from) = mpsc::channel();
            let given = std::mem::replace(&mut door.from, from);
            loop {
                let out = given.recv_timeout(Duration::from_secs(10)).expect("never shown");
                let composes = matches!(out, Out::Turn(Turn::Compose { .. }));
                on.send(out).unwrap();
                if composes {
                    break;
                }
            }
            std::thread::spawn(move || given.into_iter().all(|out| on.send(out).is_ok()));
            v.taken(how);
            let whole = Turn::Compose { typed: String::new(), composing: "你好世界".into() };
            let turns = till_shown(&mut v, std::slice::from_ref(&whole));
            assert_eq!(1, turns.iter().filter(|t| **t == whole).count(), "{how:?} {turns:?}");
            assert_eq!(1, turns.iter().filter(|t| matches!(t, Turn::Show(_))).count(), "{how:?} {turns:?}");
            // what shows now is sent: nothing of it again
            v.taken(how);
            assert!(!v.leave());
            let turns = till_end(&mut v, &mut none);
            assert_eq!("", committed(&turns).concat(), "{how:?} {turns:?}");
        }
    }

    // what a talk types that ends on [after], the app having taken what composed by [shown] before the talk heard
    fn typed(how: Taken, shown: &Turn, after: &[Turn]) -> String {
        let mut v = voice(Arc::new(FakeLoader::default()));
        let ((to, inbox), (out, from), (answers, _asked)) = (mpsc::channel(), mpsc::channel(), mpsc::channel());
        v.talk = Some(TalkDoor::new(to, from, answers));
        let turn = |t: &Turn| out.send(Out::Turn(t.clone())).unwrap();
        turn(&Turn::Show("今天".into()));
        turn(shown);
        assert_eq!(2, v.turn(&mut none).len());
        v.taken(how);
        assert!(matches!(inbox.recv(), Ok(In::Taken { how: h, seen: 1 }) if h == how));
        after.iter().for_each(turn);
        out.send(Out::End(None, None)).unwrap();
        let turns = v.turn(&mut none);
        assert_eq!(Some(&Turn::End("")), turns.last());
        committed(&turns).concat()
    }

    // the talk ended before it heard that the text was taken: what had not shown is typed all the same, what had is not
    // @Uat("VO-29")
    #[test]
    fn a_talk_over_before_it_heard_the_text_was_taken_types_what_had_not_shown() {
        let compose = |typed: &str, composing: &str| Turn::Compose { typed: typed.into(), composing: composing.into() };
        let commit = |text: &str| Turn::Commit(text.into());
        let english = || vec![commit("Hello, how are you.")];
        let wrong: Vec<String> = [
            (
                "typed as said",
                Taken::Gone,
                compose("今天", ""),
                vec![compose("天气。", "走"), commit("走吧")],
                "天气。走吧",
            ),
            (
                "typed at the end",
                Taken::Gone,
                compose("", "今天"),
                vec![compose("", "今天天气"), commit("今天天气不错。")],
                "天气不错。",
            ),
            ("all of it shown", Taken::Gone, compose("", "今天天气"), vec![commit("今天天气。")], ""),
            ("written another way", Taken::Gone, compose("", "今天天汽"), vec![commit("今天天气很好")], "很好"),
            (
                "some of each",
                Taken::Gone,
                compose("今天", "天气"),
                vec![compose("天气很好，", "走"), commit("走吧")],
                "很好，走吧",
            ),
            ("nothing left to commit", Taken::Gone, compose("今天", "天气"), vec![compose("天气很好。", "")], "很好。"),
            ("sent, English on behind another mark", Taken::Gone, compose("", "Hello."), english(), "how are you."),
            (
                "left in the field, the same: its space stays",
                Taken::Left,
                compose("", "Hello."),
                english(),
                " how are you.",
            ),
            ("left with its space: no second", Taken::Left, compose("", "Hello. "), english(), "how are you."),
            ("left with the same mark", Taken::Left, compose("", "Hello,"), english(), " how are you."),
            ("left, no space in Chinese", Taken::Left, compose("", "今天。"), vec![commit("今天，很好")], "很好"),
        ]
        .into_iter()
        .filter_map(|(why, how, shown, after, given)| {
            let got = typed(how, &shown, &after);
            (got != given).then(|| format!("{why}: {got:?}, not {given:?}"))
        })
        .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    // heard: the run gives what had not shown out again itself
    #[test]
    fn once_the_talk_heard_the_text_was_taken_it_is_as_the_talk_says() {
        let mut v = voice(Arc::new(FakeLoader::default()));
        let ((to, _inbox), (out, from), (answers, _asked)) = (mpsc::channel(), mpsc::channel(), mpsc::channel());
        v.talk = Some(TalkDoor::new(to, from, answers));
        let turn = |t: Turn| out.send(Out::Turn(t)).unwrap();
        turn(Turn::Compose { typed: String::new(), composing: "走".into() });
        v.turn(&mut none);
        v.taken(Taken::Gone);
        turn(Turn::Show("走天气".into()));
        turn(Turn::Compose { typed: "天气。".into(), composing: "走".into() });
        out.send(Out::Told).unwrap();
        turn(Turn::Commit("走吧".into()));
        assert_eq!(vec![Turn::Commit("走吧".into())], v.turn(&mut none));
        assert_eq!((1, 0), v.talk.as_ref().map(|t| (t.seen, t.takes)).unwrap());
    }

    // over a selection only the layer has it: what the next field is offered
    #[test]
    fn told_of_another_field_it_hands_back_what_it_had_not_typed() {
        for (same, password) in [(false, false), (true, true)] {
            let mut v = voice(Arc::new(FakeLoader::default()));
            v.begin(start(Engine::Base)).unwrap();
            v.field(true, false, false);
            talk(&mut v, 20, true);
            till_shown(&mut v, &[Turn::Show("你好世界".into()), Turn::Status("正在听…")]);
            v.field(same, password, false);
            assert!(!v.leave());
            let turns = till_end(&mut v, &mut none);
            assert!(turns.contains(&Turn::Untyped("你好世界".into())), "{turns:?}");
            assert!(committed(&turns).is_empty(), "{turns:?}");
        }
    }

    // the echo of what was typed before the preview leaves the preview's own to come
    #[test]
    fn an_echo_of_something_else_leaves_the_previews_expected() {
        let mut w = PreviewWatch::default();
        w.begin("a");
        w.wrote(2, 2, 4);
        w.wrote(2, 4, 6);
        assert!(!w.echo(2, 2));
        assert_eq!(None, w.moved(4, 4, false));
        assert_eq!(None, w.moved(6, 6, false));
        assert_eq!(Some(Taken::Away), w.moved(2, 2, false), "a tap where the echo was");
    }

    #[test]
    fn the_next_talk_takes_the_kept_models() {
        let loader = Arc::new(FakeLoader::default());
        let mut v = voice(loader.clone());
        for _ in 0..2 {
            v.begin(start(Engine::Base)).unwrap();
            talk(&mut v, 10, true);
            // a tap types what shows: shown first
            till_shown(&mut v, &[Turn::Show("你好世界".into())]);
            v.press(Press::Mic);
            assert_eq!(1, committed(&till_end(&mut v, &mut none)).len());
            till_shelved(&v);
        }
        assert_eq!(1, loader.loads.load(Ordering::SeqCst));
        // another pack's version reads its own
        let mut s = start(Engine::Base);
        s.pack.version = 5;
        v.begin(s).unwrap();
        v.press(Press::Mic);
        till_end(&mut v, &mut none);
        assert_eq!(2, loader.loads.load(Ordering::SeqCst));
    }

    // @Uat("VO-85", "VO-88")
    #[test]
    fn silero_is_kept_for_the_next_talk_at_the_same_sensitivity_only() {
        let loader = Arc::new(FakeLoader::default());
        let mut v = voice(loader.clone());
        for (sensitivity, made) in [(Sensitivity::Normal, 1), (Sensitivity::Normal, 1), (Sensitivity::Higher, 2)] {
            let mut s = start(Engine::Base);
            s.config.sensitivity = sensitivity;
            v.begin(s).unwrap();
            talk(&mut v, 10, true);
            till_shown(&mut v, &[Turn::Show("你好世界".into())]);
            v.press(Press::Mic);
            till_end(&mut v, &mut none);
            // silero goes back with the models, under the same lock
            till_shelved(&v);
            assert_eq!(made, loader.vads.load(Ordering::SeqCst), "{sensitivity:?}");
        }
    }

    // silero failing mid-talk answers none: what was said is typed, not dropped as quiet; the next talk makes its own
    #[test]
    fn a_failed_silero_still_types_what_was_said_and_is_not_kept() {
        let loader = Arc::new(FakeLoader { vad_fails_after: Some(4), ..FakeLoader::default() });
        let mut v = voice(loader.clone());
        for made in [1, 2] {
            v.begin(start(Engine::Base)).unwrap();
            talk(&mut v, 10, true);
            till_shown(&mut v, &[Turn::Show("你好世界".into())]);
            v.press(Press::Mic);
            let turns = till_end(&mut v, &mut none);
            assert_eq!(vec!["你好世界".to_string()], committed(&turns));
            till_shelved(&v);
            assert_eq!(made, loader.vads.load(Ordering::SeqCst));
        }
    }

    #[test]
    fn a_recording_in_place_of_the_microphone_is_typed_whole() {
        let mut v = voice(Arc::new(FakeLoader::default()));
        v.begin(start(Engine::Base)).unwrap();
        let tone: Vec<i16> = (0..5).flat_map(|_| tone(true)).collect();
        v.clip(tone).unwrap();
        let turns = till_end(&mut v, &mut none);
        assert_eq!(vec!["你好世界".to_string()], committed(&turns));
    }

    #[test]
    fn nothing_said_types_nothing_and_says_so() {
        let mut v = voice(Arc::new(FakeLoader::default()));
        v.begin(start(Engine::Base)).unwrap();
        talk(&mut v, 5, false);
        v.press(Press::Mic);
        let turns = till_end(&mut v, &mut none);
        assert!(committed(&turns).is_empty());
        assert_eq!(Some(&Turn::End("没有听清")), turns.last());
    }

    #[test]
    fn models_failing_to_load_say_so() {
        let loader = Arc::new(FakeLoader { fail: true, ..FakeLoader::default() });
        let mut v = voice(loader);
        v.begin(start(Engine::Base)).unwrap();
        let turns = till_end(&mut v, &mut none);
        assert_eq!(Some(&Turn::End("语音模型载入失败")), turns.last());
    }

    // @Uat("VO-89")
    #[test]
    fn a_talk_begun_while_an_ended_one_loads_takes_its_models_and_loads_none() {
        let loader = Arc::new(FakeLoader { load_ms: 300, ..FakeLoader::default() });
        let mut v = voice(loader.clone());
        v.begin(start(Engine::Base)).unwrap();
        // cancelled while loading, then at once again: one load, its models the new talk's
        v.cancel();
        v.begin(start(Engine::Base)).unwrap();
        talk(&mut v, 10, true);
        v.press(Press::Interrupted);
        assert_eq!(vec!["你好世界".to_string()], committed(&till_end(&mut v, &mut none)));
        till_shelved(&v);
        assert_eq!(1, loader.loads.load(Ordering::SeqCst));
        // and a third on them as kept
        v.begin(start(Engine::Base)).unwrap();
        v.press(Press::Mic);
        till_end(&mut v, &mut none);
        assert_eq!(1, loader.loads.load(Ordering::SeqCst));
    }

    #[test]
    fn a_let_go_takes_the_kept_models_and_none_of_a_talk() {
        for engine in [Engine::Base, Engine::Fun] {
            let loader = Arc::new(FakeLoader::default());
            let mut v = voice(loader.clone());
            v.begin(start(engine)).unwrap();
            talk(&mut v, 10, true);
            v.let_go();
            v.press(Press::Interrupted);
            till_end(&mut v, &mut none);
            till_shelved(&v);
            assert_eq!(1, loader.loads.load(Ordering::SeqCst), "{engine:?}");
            v.let_go();
            assert!(v.shelf.lock().unwrap().shelved.is_none(), "{engine:?}");
        }
    }

    // @Uat("VO-92")
    #[test]
    fn a_measurement_waits_for_the_kept_models_to_be_let_go() {
        for engine in [Engine::Base, Engine::Fun] {
            let mut v = voice(Arc::new(FakeLoader::default()));
            v.begin(start(engine)).unwrap();
            talk(&mut v, 10, true);
            v.press(Press::Interrupted);
            till_end(&mut v, &mut none);
            till_shelved(&v);
            let mut m = v.room.measure();
            assert!(m.enter(), "{engine:?}");
            assert!(v.shelf.lock().unwrap().shelved.is_none());
        }
    }

    #[test]
    fn a_measurement_after_a_talk_cancelled_while_loading_waits_and_its_models_are_not_kept() {
        let loader = Arc::new(FakeLoader { load_ms: 300, ..FakeLoader::default() });
        let mut v = voice(loader.clone());
        v.begin(start(Engine::Base)).unwrap();
        while loader.loads.load(Ordering::SeqCst) == 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
        v.cancel();
        let at = Instant::now();
        let mut m = v.room.measure();
        assert!(m.enter());
        assert!(at.elapsed() > Duration::from_millis(200), "while it loads");
        assert!(v.shelf.lock().unwrap().shelved.is_none());
    }

    // @Uat("VO-93")
    #[test]
    fn a_talk_begun_while_measuring_stops_it_and_types_all_that_was_said() {
        let loader = Arc::new(FakeLoader::default());
        let mut v = voice(loader.clone());
        let mut m = v.room.measure();
        assert!(m.enter());
        v.begin(start(Engine::Base)).unwrap();
        assert!(m.stopped());
        talk(&mut v, 10, true);
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(0, loader.loads.load(Ordering::SeqCst), "no second set of models");
        drop(m);
        v.press(Press::Interrupted);
        assert_eq!(vec!["你好世界".to_string()], committed(&till_end(&mut v, &mut none)));
    }

    // @Uat("VO-89", "VO-93")
    #[test]
    fn a_tap_before_the_models_are_in_types_what_was_recorded() {
        for (engine, measured) in
            [(Engine::Base, false), (Engine::Base, true), (Engine::Fun, false), (Engine::Fun, true)]
        {
            let mut v = voice(Arc::new(FakeLoader { load_ms: 100, ..FakeLoader::default() }));
            let mut m = measured.then(|| v.room.measure());
            assert!(m.as_mut().is_none_or(crate::voice_room::Measuring::enter));
            v.begin(start(engine)).unwrap();
            talk(&mut v, 10, true);
            v.press(Press::Mic);
            // again: the tail ends, the talk goes on
            v.press(Press::Mic);
            if measured {
                std::thread::sleep(Duration::from_millis(100));
                assert!(!v.turn(&mut none).iter().any(|t| matches!(t, Turn::End(_))), "{engine:?}");
            }
            drop(m);
            let turns = till_end(&mut v, &mut none);
            assert_eq!(vec!["你好世界".to_string()], committed(&turns), "{engine:?} {measured}");
        }
    }

    // the enhanced voice's first call is still under way: what was said while the models loaded shows nowhere yet
    // @Uat("VO-89")
    #[test]
    fn a_tap_just_after_the_models_are_in_types_what_was_recorded_before() {
        let loader = Arc::new(FakeLoader { load_ms: 300, fun_ms: 280, ..FakeLoader::default() });
        let mut v = voice(loader);
        v.begin(start(Engine::Fun)).unwrap();
        talk(&mut v, 30, true);
        till_shown(&mut v, &[Turn::Status("正在听…")]);
        v.press(Press::Mic);
        let turns = till_end_listening(&mut v);
        assert_eq!(vec!["你好世界".to_string()], committed(&turns), "{turns:?}");
        assert!(turns.contains(&Turn::Status("识别中…")));
    }

    #[test]
    fn a_talk_hangs_once_its_thread_has_not_got_on_for_15_s() {
        let long_ago = |v: &Voice, ms: i64| {
            v.talk.as_ref().unwrap().beat.store(now_ms() - ms, Ordering::SeqCst);
        };
        let mut v = voice(Arc::new(FakeLoader::default()));
        assert!(!v.hung());
        v.begin(start(Engine::Base)).unwrap();
        // its thread ticks on, with nothing told it
        long_ago(&v, HUNG_MS);
        std::thread::sleep(Duration::from_millis(500));
        assert!(!v.hung());
        v.cancel();
        // one with no thread at the other end
        let (to, _inbox) = mpsc::channel();
        let (_out, from) = mpsc::channel();
        let (answers, _answered) = mpsc::channel();
        v.talk = Some(TalkDoor::new(to, from, answers));
        long_ago(&v, HUNG_MS - 5_000);
        assert!(!v.hung());
        long_ago(&v, HUNG_MS);
        assert!(v.hung());
        v.cancel();
        assert!(!v.hung());
    }

    // @Uat("VO-96")
    #[test]
    fn the_field_left_before_the_models_are_in_types_nothing_and_says_so() {
        for stopped in [false, true] {
            let loader = Arc::new(FakeLoader { load_ms: 300, ..FakeLoader::default() });
            let mut v = voice(loader);
            v.begin(start(Engine::Base)).unwrap();
            talk(&mut v, 10, true);
            if stopped {
                v.press(Press::Mic);
            }
            assert!(!v.leave());
            let turns = till_end(&mut v, &mut none);
            assert!(committed(&turns).is_empty());
            assert_eq!(Some(&Turn::End("离开了输入框，上次说的没有上屏")), turns.last());
        }
    }

    // @Uat("VO-89")
    #[test]
    fn a_tap_before_the_models_fail_to_load_says_they_did() {
        let mut v = voice(Arc::new(FakeLoader { fail: true, load_ms: 100, ..FakeLoader::default() }));
        v.begin(start(Engine::Base)).unwrap();
        talk(&mut v, 10, true);
        v.press(Press::Mic);
        assert_eq!(Some(&Turn::End("语音模型载入失败")), till_end(&mut v, &mut none).last());
    }

    // @Uat("VO-93")
    #[test]
    fn a_talk_on_the_load_of_one_cancelled_while_measuring_types_what_was_recorded() {
        let loader = Arc::new(FakeLoader::default());
        let mut v = voice(loader.clone());
        let mut m = v.room.measure();
        assert!(m.enter());
        v.begin(start(Engine::Base)).unwrap();
        v.begin(start(Engine::Base)).unwrap();
        assert!(!v.shelf.lock().unwrap().loading.as_ref().unwrap().placed);
        talk(&mut v, 10, true);
        v.press(Press::Mic);
        drop(m);
        // the tail's give-up, no more being read
        assert_eq!(vec!["你好世界".to_string()], committed(&till_end(&mut v, &mut none)));
        assert_eq!(1, loader.loads.load(Ordering::SeqCst));
    }

    #[test]
    fn a_decode_failing_ends_the_talk_as_failed_typing_what_was_heard() {
        let loader = Arc::new(FakeLoader { breaks_at: Some(SAMPLE_RATE / 2), ..FakeLoader::default() });
        let mut v = voice(loader);
        v.begin(start(Engine::Base)).unwrap();
        talk(&mut v, 10, true);
        let turns = till_end(&mut v, &mut none);
        assert_eq!(Some(&Turn::End("语音识别出错")), turns.last());
        assert_eq!(vec!["你好世界".to_string()], committed(&turns), "said before the error: kept");
        assert!(!v.talking());
    }

    #[test]
    fn a_panic_on_the_talk_s_thread_ends_the_talk_as_failed() {
        let loader = Arc::new(FakeLoader { breaks_at: Some(SAMPLE_RATE / 2), panics: true, ..FakeLoader::default() });
        let mut v = voice(loader);
        v.begin(start(Engine::Base)).unwrap();
        talk(&mut v, 10, true);
        let turns = till_end(&mut v, &mut none);
        assert_eq!(Some(&Turn::End("语音识别出错")), turns.last());
        assert_eq!(1, turns.iter().filter(|t| matches!(t, Turn::End(_))).count());
        assert!(!v.talking());
    }

    #[test]
    fn an_interruption_ends_the_talk_typing_what_was_heard() {
        let mut v = voice(Arc::new(FakeLoader::default()));
        v.begin(start(Engine::Base)).unwrap();
        talk(&mut v, 10, true);
        v.press(Press::Interrupted);
        let turns = till_end(&mut v, &mut none);
        assert_eq!(vec!["你好世界".to_string()], committed(&turns));
    }

    #[test]
    fn a_cancel_types_nothing() {
        let loader = Arc::new(FakeLoader::default());
        let mut v = voice(loader.clone());
        v.begin(start(Engine::Base)).unwrap();
        talk(&mut v, 10, true);
        v.cancel();
        assert!(!v.talking());
        assert!(v.turn(&mut none).is_empty());
        // the models still kept for the next talk
        till_shelved(&v);
        v.begin(start(Engine::Base)).unwrap();
        v.press(Press::Mic);
        till_end(&mut v, &mut none);
        assert_eq!(1, loader.loads.load(Ordering::SeqCst));
    }

    // @Uat("VO-89")
    #[test]
    fn the_enhanced_voice_decodes_on_its_thread_and_types_its_text() {
        let loader = Arc::new(FakeLoader::default());
        let mut v = voice(loader.clone());
        // the second on the first's Fun thread, kept: none of its calls skipped for an abort the first left
        for _ in 0..2 {
            v.begin(start(Engine::Fun)).unwrap();
            // at the microphone's pace: Fun ticks on what it has heard so far
            for _ in 0..30 {
                v.pcm(&tone(true));
                std::thread::sleep(Duration::from_millis(10));
            }
            talk(&mut v, 10, false);
            v.press(Press::Mic);
            let turns = till_end(&mut v, &mut none);
            assert_eq!(vec!["你好世界".to_string()], committed(&turns), "{turns:?}");
            assert!(loader.fun_calls.load(Ordering::SeqCst) >= 1);
            till_shelved(&v);
        }
        assert_eq!(1, loader.loads.load(Ordering::SeqCst));
    }

    // @Uat("VO-62")
    #[test]
    fn a_hot_phone_hears_the_enhanced_voice_part_by_part() {
        for (level, mode, hot) in [
            (-1, -1, false),
            (0, 600, false),
            (2, 602, false),
            (3, 600, true),
            (7, 600, true),
            (1, 601, true),
            (1, 603, true),
            (1, 650, true),
        ] {
            assert_eq!(phone_tier(level, mode) == Tier::PartByPart, hot, "{level} {mode}");
        }
        // three seconds of speech and no pause, the models in before it: a cool phone shows some of it and a tap types
        // that at once, a hot one shows none and the tap has its part recognized
        for (level, hot) in [(1, false), (3, true)] {
            let mut v = voice(Arc::new(FakeLoader::default()));
            v.begin(start(Engine::Fun)).unwrap();
            v.heat(level, 600);
            till_shown(&mut v, &[Turn::Status("准备中…")]);
            talk(&mut v, 30, true);
            if !hot {
                till_shown(&mut v, &[Turn::Show("你好世界".into())]);
            }
            v.press(Press::Mic);
            let turns = till_end_listening(&mut v);
            assert_eq!(vec!["你好世界".to_string()], committed(&turns), "{level}: {turns:?}");
            let shows = turns.iter().position(|t| matches!(t, Turn::Show(_)));
            let mic_closed = turns.iter().position(|t| *t == Turn::StopMic);
            assert!(!hot || shows > mic_closed, "{level}: {turns:?}");
        }
    }

    // a whole block's call of nothing, its part's end first or not
    fn whole_call(part_end_first: bool) -> FunCall {
        FunCall {
            kind: youmo_voice::fun::talk::FunCallKind::Whole,
            samples: Vec::new(),
            draft: None,
            banned: Vec::new(),
            hotwords: Vec::new(),
            part_end_first,
            pace: youmo_voice::fun::talk::FunPace::Fast,
            target_ms: 0,
        }
    }

    #[test]
    fn a_fun_abort_cuts_only_the_call_meant_and_skips_one_not_begun() {
        let aborted = Arc::new(AtomicBool::new(false));
        let calls = Arc::new(AtomicUsize::new(0));
        let part_ends = Arc::new(AtomicUsize::new(0));
        let fun = FakeFun { aborted: aborted.clone(), calls: calls.clone(), part_ends: part_ends.clone(), ms: 20 };
        let f = FunThread::start(Box::new(fun), None).unwrap();
        let (back, got) = mpsc::channel();
        f.abort(1);
        f.calls.send((1, whole_call(true), back.clone())).unwrap();
        f.calls.send((2, whole_call(false), back.clone())).unwrap();
        let first = got.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(first, In::Fun(1, Ok(None), _)));
        let second = got.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(second, In::Fun(2, Ok(Some(_)), _)));
        // the skipped one never reached the model, but its part ended as Android's does
        assert_eq!(1, calls.load(Ordering::SeqCst));
        assert_eq!(1, part_ends.load(Ordering::SeqCst));
    }

    // @Uat("VO-89")
    #[test]
    fn an_abort_a_talk_left_on_the_kept_fun_thread_skips_none_of_the_next_talk_s_calls() {
        let calls = Arc::new(AtomicUsize::new(0));
        let fun = FakeFun { aborted: Arc::default(), calls: calls.clone(), part_ends: Arc::default(), ms: 20 };
        let f = FunThread::start(Box::new(fun), None).unwrap();
        // a talk's three calls, aborted as it ends
        let (back, got) = mpsc::channel();
        let mut last = 0;
        for _ in 0..3 {
            last = f.call(whole_call(false), back.clone()).unwrap();
        }
        f.abort(last);
        while got.recv_timeout(Duration::from_secs(2)).is_ok_and(|i| !matches!(i, In::Fun(n, ..) if n == last)) {}
        // the next talk's first call is not one of those
        let (back, got) = mpsc::channel();
        let n = f.call(whole_call(false), back).unwrap();
        assert!(n > last);
        assert!(matches!(got.recv_timeout(Duration::from_secs(2)).unwrap(), In::Fun(m, Ok(Some(_)), _) if m == n));
    }

    // a model telling its thread's QoS as each call and each of its pool's threads sees it
    struct QosFun {
        calls: Arc<Mutex<Vec<i32>>>,
        pool: Arc<Mutex<Vec<i32>>>,
    }

    impl Fun for QosFun {
        fn call(&mut self, _call: &FunCall) -> Result<Option<FunResult>, String> {
            self.calls.lock().unwrap().push(crate::voice_qos());
            Ok(Some(FunResult { text: t("你好"), ms: 1, hit_cap: false }))
        }

        fn part_end(&mut self) {}

        fn aborter(&self) -> Arc<dyn Fn() + Send + Sync> {
            Arc::new(|| {})
        }

        fn reset_abort(&mut self) {}

        fn on_threads(&mut self, run: extern "C" fn()) {
            run();
            self.pool.lock().unwrap().push(crate::voice_qos());
        }
    }

    // @Uat("VO-97")
    #[test]
    fn a_voice_thread_asks_for_the_qos_while_busy_and_lets_it_go_after() {
        assert_eq!(-1, crate::voice_qos());
        {
            let _busy = crate::VoiceBusy::new();
            assert_eq!(5, crate::voice_qos());
        }
        assert_eq!(-1, crate::voice_qos());
    }

    // a model with no pool to tell of: its calls' thread raised all the same
    struct PlainFun(Arc<Mutex<Vec<i32>>>);

    impl Fun for PlainFun {
        fn call(&mut self, _call: &FunCall) -> Result<Option<FunResult>, String> {
            self.0.lock().unwrap().push(crate::voice_qos());
            Ok(Some(FunResult { text: t("你好"), ms: 1, hit_cap: false }))
        }

        fn part_end(&mut self) {}

        fn aborter(&self) -> Arc<dyn Fn() + Send + Sync> {
            Arc::new(|| {})
        }

        fn reset_abort(&mut self) {}
    }

    #[test]
    fn a_fun_without_a_pool_still_calls_at_the_voice_s_qos() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let f = FunThread::start(Box::new(PlainFun(calls.clone())), None).unwrap();
        let (back, got) = mpsc::channel();
        f.call(whole_call(false), back).unwrap();
        assert!(matches!(got.recv_timeout(Duration::from_secs(2)).unwrap(), In::Fun(_, Ok(Some(_)), _)));
        assert_eq!(vec![5], *calls.lock().unwrap());
    }

    #[test]
    fn a_talk_s_and_a_load_s_threads_work_at_the_voice_s_qos() {
        let loader = Arc::new(FakeLoader { load_ms: 30, ..FakeLoader::default() });
        let mut v = voice(loader.clone());
        let mut s = start(Engine::Base);
        s.hold = Some(100.0);
        v.begin(s).unwrap();
        talk(&mut v, 20, true);
        v.press(Press::Lift);
        assert_eq!(committed(&till_end_listening(&mut v)).concat(), "你好世界");
        let mut seen = loader.qos.lock().unwrap().clone();
        seen.sort();
        assert_eq!(vec![("load", 5), ("talk", 5)], seen);
        till_shelved(&v);
    }

    // @Uat("VO-97")
    #[test]
    fn the_kept_fun_thread_and_its_pool_are_raised_for_a_call_alone() {
        let (calls, pool) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
        let f = FunThread::start(Box::new(QosFun { calls: calls.clone(), pool: pool.clone() }), None).unwrap();
        for _ in 0..2 {
            let (back, got) = mpsc::channel();
            f.call(whole_call(false), back).unwrap();
            assert!(matches!(got.recv_timeout(Duration::from_secs(2)).unwrap(), In::Fun(_, Ok(Some(_)), _)));
        }
        assert_eq!(vec![5, 5], *calls.lock().unwrap());
        // raised before each call, back to the default after it, while the thread waits for the next talk
        let at = std::time::Instant::now();
        while pool.lock().unwrap().len() < 4 && at.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(vec![5, -1, 5, -1], *pool.lock().unwrap());
    }

    #[test]
    fn a_language_answer_late_is_none_and_one_on_time_is_used() {
        let (out, from) = mpsc::channel();
        let (answers, answered) = mpsc::channel();
        let mut asking =
            Asking { out, notify: Arc::new(|| {}), answers: answered, next: 0, homophones: HashMap::new() };
        let on_time = std::thread::spawn(move || {
            let Ok(Out::Ask(id, Ask::LogProbs(_))) = from.recv() else { panic!() };
            answers.send((id, Answer::LogProbs(Some(vec![-1.0])))).unwrap();
            let Ok(Out::Ask(_, Ask::LogProbs(_))) = from.recv() else { panic!() };
            // never answered: the keyboard's thread busy
            std::thread::sleep(Duration::from_millis(1500));
        });
        assert_eq!(Some(vec![-1.0]), asking.log_probs(&[t("你好")]));
        let asked = Instant::now();
        assert_eq!(None, asking.log_probs(&[t("你好")]));
        assert!(asked.elapsed() >= Duration::from_millis(LANGUAGE_MS));
        on_time.join().unwrap();
    }

    // @Uat("VO-89")
    #[test]
    fn the_tap_ends_a_talk_as_android_does() {
        let mut tap = VoiceTap::default();
        assert!(matches!(tap.event(Press::Interrupted, 1), Some(VoiceEvent::Interrupted { .. })));
        assert_eq!(TapState::Stopping, tap.state);
        assert!(tap.event(Press::Quiet, 2).is_none());
        assert!(matches!(tap.event(Press::Mic, 3), Some(VoiceEvent::Interrupted { .. })));
        let mut tap = VoiceTap::default();
        assert!(matches!(tap.event(Press::Hidden, 1), Some(VoiceEvent::UserStop { .. })));
        // stopping already, the field leaving: typed now, not waited for
        assert!(matches!(tap.event(Press::InputEnded, 2), Some(VoiceEvent::Leaving)));
        assert!(tap.event(Press::Mic, 3).is_none());
        // the talk may go on to recognize what its models' load held up: still the field's to end
        let mut tap = VoiceTap::default();
        assert!(matches!(tap.event(Press::Mic, 1), Some(VoiceEvent::UserTypeShown { .. })));
        assert!(matches!(tap.event(Press::Mic, 2), Some(VoiceEvent::Interrupted { .. })));
        assert!(matches!(tap.event(Press::InputEnded, 3), Some(VoiceEvent::Leaving)));
    }

    #[test]
    fn the_status_line_follows_the_hints() {
        let mut s = CardStatus::default();
        assert_eq!("加载中…", s.line(Hint::Loading));
        assert_eq!("麦克风没有声音", s.line(Hint::Silent));
        assert_eq!("加载中…", s.line(Hint::Ready));
        assert_eq!("正在听…", s.line(Hint::Loaded));
        assert_eq!("识别中…", s.line(Hint::Recognizing));
        assert_eq!("手机有点热，说完一段出一段", s.line(Hint::Notice(FunNotice::Hot)));
    }

    struct FakeTagger;

    impl TaggerModel for FakeTagger {
        fn run(&mut self, ids: &[i64], counts: [usize; 3]) -> Result<[Vec<f32>; 3], String> {
            // the text's ids without [CLS] and [SEP]: rows of keep, then a comma after the last
            let n = ids.len() - 2;
            let mut after = vec![0.0; counts[1]];
            after[(n - 1) * (counts[1] / n) + 1] = 1.0;
            Ok([vec![0.0; counts[0]], after, vec![0.0; counts[2]]])
        }
    }

    #[test]
    fn the_polish_reads_its_json_and_labels_by_the_model() {
        let json = r#"{"vocab":["[PAD]","[UNK]","[CLS]","[SEP]","你","好"],"cls":2,"sep":3,"unk":1,
            "ops":["keep","del"],"after":["","，"],"num":["none"]}"#;
        let mut p = Polish::new(Box::new(FakeTagger), json.as_bytes()).unwrap();
        let labels = p.labels(&['你' as u32, '好' as u32]).unwrap();
        assert_eq!(vec![0, 0], labels.op);
        assert_eq!(vec![0, 1], labels.after);
        assert!(
            Polish::new(
                Box::new(FakeTagger),
                br#"{"vocab":[],"cls":0,"sep":0,"unk":0,"ops":["del"],"after":[""],"num":["none"]}"#
            )
            .is_err()
        );
    }

    #[test]
    fn a_wav_reads_as_16_khz_mono_and_others_are_refused() {
        fn wav_of(rate: u32, channels: u16, data: &[i16]) -> Vec<u8> {
            let mut b = b"RIFF\0\0\0\0WAVE".to_vec();
            b.extend(b"LIST\x03\0\0\0abc\0");
            b.extend(b"fmt \x10\0\0\0");
            b.extend(1u16.to_le_bytes());
            b.extend(channels.to_le_bytes());
            b.extend(rate.to_le_bytes());
            b.extend((rate * 2).to_le_bytes());
            b.extend(2u16.to_le_bytes());
            b.extend(16u16.to_le_bytes());
            b.extend(b"data");
            b.extend((data.len() as u32 * 2).to_le_bytes());
            data.iter().for_each(|s| b.extend(s.to_le_bytes()));
            b
        }
        assert_eq!(Ok(vec![1, -2, 300]), wav(&wav_of(16_000, 1, &[1, -2, 300])));
        assert!(wav(&wav_of(44_100, 1, &[1])).is_err());
        assert!(wav(&wav_of(16_000, 2, &[1, 1])).is_err());
        assert!(wav(b"not a wav at all").is_err());
    }

    fn test_checker() -> youmo_pack::shelf::Checker {
        use ed25519_dalek::SigningKey;
        let key = SigningKey::from_bytes(&youmo_pack::testing::test_seed()).verifying_key().to_bytes();
        youmo_pack::shelf::Checker::new(vec![key], youmo_pack::built::requirements()).unwrap()
    }

    fn signed(kind: &str, engine: &str, version: i32, format: i32) -> Vec<u8> {
        use ed25519_dalek::{Signer, SigningKey};
        use sha2::{Digest, Sha256};
        let name = if kind == "text" { "engine/pinyin.data" } else { "voice/tokens.txt" };
        let data = b"<blk> 0\n".as_slice();
        let manifest = format!(
            r#"{{"pack":"{kind}","engine":"{engine}","version":{version},"format":{format},"key":"test","files":[{{"path":"{name}","size":{},"sha256":"{}"}}]}}"#,
            data.len(),
            youmo_pack::manifest::hex(&Sha256::digest(data))
        );
        let sig = SigningKey::from_bytes(&youmo_pack::testing::test_seed()).sign(manifest.as_bytes()).to_bytes();
        youmo_pack::testing::stored_zip(&[("manifest.json", manifest.as_bytes()), ("manifest.sig", &sig), (name, data)])
    }

    fn runs(_: &str) -> Option<youmo_pack::shelf::Reason> {
        None
    }

    // @Uat("SET-48")
    #[test]
    fn the_enhanced_pack_is_refused_on_a_phone_that_cannot_run_it_with_nothing_asked_or_copied() {
        use youmo_pack::built::*;
        let root = youmo_pack::testing::scratch("ohos-voice-phone");
        let at = root.join("picked");
        std::fs::write(&at, signed("voice", "xasr", VOICE_MIN_VERSION, VOICE_FORMAT)).unwrap();
        let open = || std::fs::File::open(&at).unwrap();
        let small: pack::Phone = |e| engine_refusal(e, Some(0), FUN_MEMORY - 1);
        let old: pack::Phone = |e| engine_refusal(e, Some(1), FUN_MEMORY);
        assert_eq!(Ok(VOICE_MIN_VERSION), pack::import(test_checker, small, open(), 0, u64::MAX, &root, 1 << 30));
        std::fs::write(&at, signed("voice", FUN, VOICE_FUN_MIN_VERSION, VOICE_FUN_FORMAT)).unwrap();
        for (phone, why) in [
            (small, "增强语音包要 6 GB 或更大内存的手机才能用。没有改动任何包"),
            (old, "增强语音包用不了：这台手机的处理器缺少它要的指令（ARMv8.2 点积和半精度）。没有改动任何包"),
        ] {
            assert_eq!(None, pack::replacing(test_checker(), phone, open(), 0, &root));
            assert_eq!(Err(why.to_string()), pack::import(test_checker, phone, open(), 0, u64::MAX, &root, 1 << 30));
            assert_eq!(Engine::Base, pack::installed(test_checker(), &root).unwrap().engine);
        }
        assert!(pack::replacing(test_checker(), runs, open(), 0, &root).is_some());
    }

    #[test]
    fn too_little_room_never_reads_as_the_size_needed() {
        for (need, free) in [(17_800_000, 17_200_000), (1_040_000_000, 1_020_000_000), (1_000_000_000, 999_900_000)] {
            assert_ne!(pack::shown_size(need), pack::shown_free(free));
        }
        assert_eq!((pack::shown_size(17_800_000), pack::shown_free(17_800_000)), ("18 MB".into(), "17 MB".into()));
        assert_eq!(pack::shown_size(1_040_000_000), "1.1 GB");
    }

    // @Uat("VO-60")
    #[test]
    fn the_settings_row_says_whether_the_enhanced_pack_writes_while_one_speaks() {
        let dir = youmo_pack::testing::scratch("ohos-voice-estimate");
        let kept = Calibrations { path: dir.join("calibration"), device: "phone".into(), threads: 1 };
        let ready = |engine| pack::State::Ready { engine, version: 2, size: 8 };
        let taught =
            |per_s: f64| CalibrationState { tick_ms0: 200.0, tick_ms_per_s: per_s, whole_ms_per_s: 0.0, samples: 1 };
        assert_eq!("", pack::estimate(&ready(Engine::Fun), &kept));
        kept.save(Engine::Fun, 2, &taught(100.0));
        assert_eq!("估计：这台手机说话时就出字", pack::estimate(&ready(Engine::Fun), &kept));
        kept.save(Engine::Fun, 2, &taught(101.0));
        assert_eq!("估计：这台手机说完一段出一段", pack::estimate(&ready(Engine::Fun), &kept));
        assert_eq!("", pack::estimate(&ready(Engine::Base), &kept));
        assert_eq!("", pack::estimate(&pack::State::Missing, &kept));
        // one the keyboard kept in its own files: taken once, and never over a newer
        let moved = Calibrations { path: dir.join("shared"), device: "phone".into(), threads: 1 };
        moved.take_over(&kept.path);
        assert_eq!(Some(taught(101.0)), moved.load(Engine::Fun, 2));
        assert!(!kept.path.exists());
        assert!(!dir.join("shared.new").exists());
        kept.save(Engine::Fun, 2, &taught(1.0));
        moved.take_over(&kept.path);
        assert_eq!(Some(taught(101.0)), moved.load(Engine::Fun, 2));
    }

    #[test]
    fn an_imported_voice_pack_is_read_through_once_and_a_changed_file_is_said() {
        use youmo_pack::built::*;
        let root = youmo_pack::testing::scratch("ohos-voice-verify");
        let at = root.join("picked");
        std::fs::write(&at, signed("voice", "xasr", VOICE_MIN_VERSION, VOICE_FORMAT)).unwrap();
        let open = || std::fs::File::open(&at).unwrap();
        assert!(!pack::verify(test_checker(), &root, true));
        pack::import(test_checker, runs, open(), 0, u64::MAX, &root, 1 << 30).unwrap();
        let file = Path::new(&pack::installed(test_checker(), &root).unwrap().dir).join("tokens.txt");
        assert!(!pack::verify(test_checker(), &root, false));
        std::fs::write(&file, b"<blk> 1\n").unwrap();
        assert!(!pack::verify(test_checker(), &root, true), "read through already, not due for 30 days");
        std::fs::write(&at, signed("voice", "xasr", VOICE_MIN_VERSION + 1, VOICE_FORMAT)).unwrap();
        pack::import(test_checker, runs, open(), 0, u64::MAX, &root, 1 << 30).unwrap();
        let file = Path::new(&pack::installed(test_checker(), &root).unwrap().dir).join("tokens.txt");
        std::fs::write(&file, b"<blk> 1\n").unwrap();
        assert!(pack::verify(test_checker(), &root, false));
        assert!(matches!(pack::state(test_checker(), &root), pack::State::Damaged { .. }));
    }

    #[test]
    fn a_voice_pack_is_unpacked_onto_the_shelf_and_found_there() {
        use youmo_pack::built::*;
        let root = youmo_pack::testing::scratch("ohos-voice-pack");
        assert_eq!(None, pack::installed(test_checker(), &root));
        let at = root.join("picked");
        std::fs::write(&at, signed("voice", "xasr", VOICE_MIN_VERSION, VOICE_FORMAT)).unwrap();
        assert_eq!(
            Ok(VOICE_MIN_VERSION),
            pack::import(test_checker, runs, std::fs::File::open(&at).unwrap(), 0, u64::MAX, &root, 1 << 30)
        );
        let found = pack::installed(test_checker(), &root).unwrap();
        assert_eq!((Engine::Base, VOICE_MIN_VERSION), (found.engine, found.version));
        assert!(Path::new(&found.dir).join("tokens.txt").exists(), "{}", found.dir);
        // inside another file, as a HAP's rawfile
        let packed = signed("voice", "xasr", VOICE_MIN_VERSION + 1, VOICE_FORMAT);
        let inside: Vec<u8> = b"hap".iter().copied().chain(packed.iter().copied()).chain(*b"more").collect();
        std::fs::write(&at, &inside).unwrap();
        let file = std::fs::File::open(&at).unwrap();
        assert_eq!(
            Ok(VOICE_MIN_VERSION + 1),
            pack::import(test_checker, runs, file, 3, packed.len() as u64, &root, 1 << 30)
        );
        // the enhanced one in its place
        std::fs::write(&at, signed("voice", FUN, VOICE_FUN_MIN_VERSION, VOICE_FUN_FORMAT)).unwrap();
        pack::import(test_checker, runs, std::fs::File::open(&at).unwrap(), 0, u64::MAX, &root, 1 << 30).unwrap();
        assert_eq!(Engine::Fun, pack::installed(test_checker(), &root).unwrap().engine);
        std::fs::write(&at, signed("text", "text", TEXT_MIN_VERSION, TEXT_FORMAT)).unwrap();
        assert_eq!(
            Err("这是文字包，不是语音包：请点「导入文字包」".into()),
            pack::import(test_checker, runs, std::fs::File::open(&at).unwrap(), 0, u64::MAX, &root, 1 << 30)
        );
        std::fs::write(&at, signed("voice", "xasr", VOICE_MIN_VERSION, VOICE_FORMAT)).unwrap();
        let said =
            pack::import(test_checker, runs, std::fs::File::open(&at).unwrap(), 0, u64::MAX, &root, 10).unwrap_err();
        // the enhanced one stays till the new one is in
        assert!(said.starts_with("空间不够：替换需要约 17 MB 空闲空间（旧包在新包装好后才删）"), "{said}");
    }

    #[test]
    fn the_sweep_waits_while_an_import_may_be_staging_in_the_app() {
        use youmo_pack::built::*;
        let root = youmo_pack::testing::scratch("ohos-voice-sweep");
        let at = root.join("picked");
        for version in [VOICE_MIN_VERSION, VOICE_MIN_VERSION + 1] {
            std::fs::write(&at, signed("voice", "xasr", version, VOICE_FORMAT)).unwrap();
            pack::import(test_checker, runs, std::fs::File::open(&at).unwrap(), 0, u64::MAX, &root, 1 << 30).unwrap();
        }
        let dir = root.join("voice");
        let generations = || {
            std::fs::read_dir(&dir)
                .unwrap()
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with('g') && e.path().is_dir())
                .count()
        };
        assert_eq!(2, generations());
        let staging = dir.join(".staging-1");
        std::fs::create_dir(&staging).unwrap();
        pack::sweep(test_checker(), &root);
        assert_eq!(2, generations());
        // one left from an import long gone says nothing
        let old = std::time::SystemTime::now() - Duration::from_secs(60 * 60);
        std::fs::File::open(&staging).unwrap().set_modified(old).unwrap();
        pack::sweep(test_checker(), &root);
        assert_eq!(1, generations());
        assert_eq!(VOICE_MIN_VERSION + 1, pack::installed(test_checker(), &root).unwrap().version);
    }

    // @Uat("VO-79")
    #[test]
    fn the_pack_row_and_the_microphone_say_what_there_is() {
        use youmo_pack::built::*;
        let root = youmo_pack::testing::scratch("ohos-voice-state");
        let missing = pack::state(test_checker(), &root);
        assert_eq!(pack::State::Missing, missing);
        assert_eq!(Some("请在幽默输入法 App 里导入语音包".to_string()), pack::tip(&missing));
        let at = root.join("picked");
        std::fs::write(&at, signed("voice", "xasr", VOICE_MIN_VERSION, VOICE_FORMAT)).unwrap();
        let said = pack::import(test_checker, runs, std::fs::File::open(&at).unwrap(), 0, u64::MAX, &root, 10);
        assert!(said.unwrap_err().starts_with("空间不够：导入需要约 17 MB 空闲空间，现在只有 0 MB"));
        pack::import(test_checker, runs, std::fs::File::open(&at).unwrap(), 0, u64::MAX, &root, 1 << 30).unwrap();
        let ready = pack::state(test_checker(), &root);
        assert_eq!(pack::State::Ready { engine: Engine::Base, version: VOICE_MIN_VERSION, size: 8 }, ready);
        assert_eq!(None, pack::tip(&ready));
        assert_eq!(format!("基础语音包 v{VOICE_MIN_VERSION}（1 MB）"), pack::line(&ready));
        let first = pack::stamp(&root);
        assert!(!first.is_empty());
        // the enhanced one in its place is asked about first, and is another generation
        std::fs::write(&at, signed("voice", FUN, VOICE_FUN_MIN_VERSION, VOICE_FUN_FORMAT)).unwrap();
        let asked = pack::replacing(test_checker(), runs, std::fs::File::open(&at).unwrap(), 0, &root).unwrap();
        assert_eq!(
            format!(
                "导入增强语音包（v{VOICE_FUN_MIN_VERSION}，1 MB）会替换现在的基础语音包（v{VOICE_MIN_VERSION}，1 MB），要替换吗？"
            ),
            asked
        );
        let watch = crate::packs::Watch::default();
        let made = pack::import_watched(
            test_checker,
            runs,
            std::fs::File::open(&at).unwrap(),
            0,
            u64::MAX,
            &root,
            1 << 30,
            &watch,
        );
        assert_eq!(
            Ok(pack::Imported {
                engine: Engine::Fun,
                version: VOICE_FUN_MIN_VERSION,
                replaced: Some((Engine::Base, VOICE_MIN_VERSION)),
                already: false
            }),
            made
        );
        assert_eq!(1.0, watch.progress());
        assert_ne!(first, pack::stamp(&root));
        // the old generation stays till swept
        let generations = || std::fs::read_dir(root.join("voice")).unwrap().count();
        assert_eq!(3, generations());
        pack::sweep(test_checker(), &root);
        assert_eq!(2, generations());
        // the same again: nothing copied, nothing asked
        assert_eq!(None, pack::replacing(test_checker(), runs, std::fs::File::open(&at).unwrap(), 0, &root));
        let again = pack::import_watched(
            test_checker,
            runs,
            std::fs::File::open(&at).unwrap(),
            0,
            u64::MAX,
            &root,
            1 << 30,
            &watch,
        );
        assert!(again.unwrap().already);
        // an older one of the same engine is asked about
        std::fs::write(&at, signed("voice", "xasr", VOICE_MIN_VERSION + 1, VOICE_FORMAT)).unwrap();
        pack::import(test_checker, runs, std::fs::File::open(&at).unwrap(), 0, u64::MAX, &root, 1 << 30).unwrap();
        std::fs::write(&at, signed("voice", "xasr", VOICE_MIN_VERSION, VOICE_FORMAT)).unwrap();
        assert_eq!(
            Some(format!("手机上是更新的 v{}，要换成 v{VOICE_MIN_VERSION} 吗？", VOICE_MIN_VERSION + 1)),
            pack::replacing(test_checker(), runs, std::fs::File::open(&at).unwrap(), 0, &root)
        );
        pack::delete(test_checker(), &root).unwrap();
        assert_eq!(pack::State::Missing, pack::state(test_checker(), &root));
        assert_eq!(0, generations());
        assert_eq!("", pack::stamp(&root));
    }

    // @Uat("VO-79")
    #[test]
    fn a_cancelled_import_leaves_the_pack_as_it_was() {
        use youmo_pack::built::*;
        let root = youmo_pack::testing::scratch("ohos-voice-cancel");
        let at = root.join("picked");
        std::fs::write(&at, signed("voice", "xasr", VOICE_MIN_VERSION, VOICE_FORMAT)).unwrap();
        let watch = crate::packs::Watch::default();
        watch.cancel();
        let made = pack::import_watched(
            test_checker,
            runs,
            std::fs::File::open(&at).unwrap(),
            0,
            u64::MAX,
            &root,
            1 << 30,
            &watch,
        );
        assert_eq!(Err(crate::packs::Stopped::Cancelled), made);
        assert_eq!(pack::State::Missing, pack::state(test_checker(), &root));
        assert!(
            std::fs::read_dir(root.join("voice")).is_ok_and(|mut d| d.next().is_none()) || !root.join("voice").exists()
        );
        std::fs::write(&at, signed("text", "text", TEXT_MIN_VERSION, TEXT_FORMAT)).unwrap();
        let text = pack::import_watched(
            test_checker,
            runs,
            std::fs::File::open(&at).unwrap(),
            0,
            u64::MAX,
            &root,
            1 << 30,
            &Watch::default(),
        );
        assert_eq!(Err(crate::packs::Stopped::Refused("这是文字包，不是语音包：请点「导入文字包」".into())), text);
        // cancelled once all was read: the pack is in, and the outcome says so
        std::fs::write(&at, signed("voice", "xasr", VOICE_MIN_VERSION, VOICE_FORMAT)).unwrap();
        let mut late = Watch::default();
        late.cancel_when_read = true;
        let made = pack::import_watched(
            test_checker,
            runs,
            std::fs::File::open(&at).unwrap(),
            0,
            u64::MAX,
            &root,
            1 << 30,
            &late,
        );
        assert!(late.cancelled());
        assert!(matches!(made, Ok(pack::Imported { already: false, .. })), "{made:?}");
        assert!(matches!(pack::state(test_checker(), &root), pack::State::Ready { .. }));
    }

    use crate::packs::Watch;

    // @Uat("VO-81")
    #[test]
    fn a_held_space_types_on_the_lift_and_drops_it_slid_up() {
        let loader = Arc::new(FakeLoader::default());
        let mut v = voice(loader.clone());
        let mut s = start(Engine::Base);
        s.hold = Some(100.0);
        v.begin(s).unwrap();
        assert!(v.holding());
        talk(&mut v, 10, true);
        // the keys under the card, the bar's microphone: the finger holds it
        v.press(Press::Mic);
        v.press(Press::Mask);
        std::thread::sleep(Duration::from_millis(100));
        assert!(committed(&v.turn(&mut none)).is_empty());
        assert_eq!(None, v.hold_moved(-50.0));
        assert_eq!(Some(true), v.hold_moved(-120.0));
        assert_eq!(Some(false), v.hold_moved(-80.0));
        v.press(Press::Lift);
        let turns = till_end_listening(&mut v);
        assert_eq!(vec!["你好世界".to_string()], committed(&turns));
        assert!(!v.holding());
        // slid up and let go there: nothing, and no talk left
        let mut s = start(Engine::Base);
        s.hold = Some(100.0);
        v.begin(s).unwrap();
        talk(&mut v, 10, true);
        assert_eq!(Some(true), v.hold_moved(-150.0));
        v.press(Press::Lift);
        assert!(!v.talking());
        std::thread::sleep(Duration::from_millis(100));
        assert!(v.turn(&mut none).is_empty());
    }

    // @Uat("VO-122", "VO-127")
    #[test]
    fn a_press_is_the_fingers_till_it_was_a_tap() {
        let mut v = voice(Arc::new(FakeLoader::default()));
        let pressed = || Start { pressed: true, ..start(Engine::Base) };
        v.begin(pressed()).unwrap();
        assert!(!v.holding(), "the space is not what is held");
        talk(&mut v, 10, true);
        v.press(Press::Mic);
        std::thread::sleep(Duration::from_millis(100));
        assert!(committed(&v.turn(&mut none)).is_empty(), "only the finger ends it");
        v.press(Press::Lift);
        assert_eq!(vec!["你好世界".to_string()], committed(&till_end_listening(&mut v)));
        // a tap: the next one ends it with what shows
        v.begin(pressed()).unwrap();
        v.goes_on();
        talk(&mut v, 20, true);
        till_shown(&mut v, &[Turn::Show("你好世界".into())]);
        v.press(Press::Mic);
        assert_eq!(vec!["你好世界".to_string()], committed(&till_end(&mut v, &mut none)));
    }

    // @Uat("VO-91")
    #[test]
    fn a_talks_numbers_are_there_once_it_ended_by_a_lift() {
        let mut v = voice(Arc::new(FakeLoader { load_ms: 30, ..FakeLoader::default() }));
        for said in ["模型：这次现装", "模型：上次留着的"] {
            let mut s = start(Engine::Base);
            s.hold = Some(100.0);
            v.begin(s).unwrap();
            assert_eq!(v.talked(0.0), "", "none while it is on");
            talk(&mut v, 20, true);
            std::thread::sleep(Duration::from_millis(60));
            v.press(Press::Lift);
            assert_eq!(committed(&till_end_listening(&mut v)).concat(), "你好世界");
            let told = v.talked(5000.0);
            assert!(told.starts_with(said), "{told}");
            assert!(told.contains("解码：1 块") && told.contains("松手时压着 0.0 s"), "{told}");
            assert!(told.contains("松手后（秒）：收尾录音"), "{told}");
            assert!(!told.contains("解码 0.00"), "{told}");
            till_shelved(&v);
        }
    }

    // @Uat("VO-81", "VO-82")
    #[test]
    fn a_press_after_the_lift_cuts_the_tail_and_the_field_left_types_what_shows() {
        let loader = Arc::new(FakeLoader::default());
        let mut v = voice(loader.clone());
        let mut s = start(Engine::Base);
        s.hold = Some(100.0);
        v.begin(s).unwrap();
        // before the lift another press is nothing
        v.press(Press::Again);
        talk(&mut v, 10, true);
        v.press(Press::Lift);
        v.press(Press::Again);
        assert_eq!(vec!["你好世界".to_string()], committed(&till_end(&mut v, &mut none)));
        // the field gone with the finger still down: what shows is typed
        let mut s = start(Engine::Base);
        s.hold = Some(100.0);
        v.begin(s).unwrap();
        talk(&mut v, 20, true);
        till_shown(&mut v, &[Turn::Show("你好世界".into())]);
        assert!(!v.leave());
        assert_eq!(vec!["你好世界".to_string()], committed(&till_end(&mut v, &mut none)));
        // lifted, the tail still heard: leaving types what was heard at once
        let mut s = start(Engine::Base);
        s.hold = Some(100.0);
        v.begin(s).unwrap();
        talk(&mut v, 20, true);
        till_shown(&mut v, &[Turn::Show("你好世界".into())]);
        v.press(Press::Lift);
        assert!(!v.leave());
        assert_eq!(vec!["你好世界".to_string()], committed(&till_end(&mut v, &mut none)));
        // in the cancel zone it goes with the field, nothing typed
        let mut s = start(Engine::Base);
        s.hold = Some(100.0);
        v.begin(s).unwrap();
        talk(&mut v, 20, true);
        v.hold_moved(-150.0);
        assert!(v.leave());
        assert!(!v.talking());
        // no talk: nothing dropped
        assert!(!v.leave());
    }

    // @Uat("VO-81")
    #[test]
    fn the_held_finger_decides_as_android_hold_session() {
        let mut h = Holding::new(100.0);
        assert_eq!(HoldSaid::Nothing, h.again());
        assert_eq!(Some(true), h.moved(-100.0));
        assert_eq!(HoldSaid::Cancel, h.field_left());
        assert_eq!(HoldSaid::Cancel, h.interrupted());
        let mut h = Holding::new(100.0);
        assert_eq!(HoldSaid::Press(Press::Interrupted), h.interrupted());
        assert_eq!(HoldSaid::Nothing, h.lift());
        assert_eq!(HoldSaid::Press(Press::Again), h.again());
        assert_eq!(HoldSaid::Press(Press::Hidden), h.hidden());
        assert_eq!(None, h.moved(-200.0));
        // hidden before the lift, in the cancel zone too: heard out and typed; the touch taken: nothing
        let mut h = Holding::new(100.0);
        assert_eq!(Some(true), h.moved(-150.0));
        assert_eq!(HoldSaid::Press(Press::Hidden), h.hidden());
        assert_eq!(HoldSaid::Nothing, h.lift());
        let mut h = Holding::new(100.0);
        assert_eq!(HoldSaid::Cancel, h.dropped());
        let mut tap = VoiceTap { hold: true, ..VoiceTap::default() };
        assert!(tap.event(Press::Quiet, 1).is_none());
        assert!(tap.event(Press::Again, 1).is_none());
        assert!(matches!(tap.event(Press::Lift, 2), Some(VoiceEvent::UserStop { now: 2 })));
        assert!(matches!(tap.event(Press::Again, 3), Some(VoiceEvent::Interrupted { now: 3 })));
    }

    // @Uat("VO-83")
    #[test]
    fn the_writing_reads_its_file_and_says_once_what_it_could_not() {
        let (w, note) = writing_of(false, "");
        assert!(w.is_empty() && note.is_none());
        let (w, note) = writing_of(true, "");
        assert!(!w.is_empty() && note.is_none());
        assert_eq!(t("50mg"), w.write(&t("50毫克"), &[]));
        let (w, note) = writing_of(false, "# youmo-voice-writing 1\n微信\tWeChat\n坏行\t\n");
        assert_eq!(t("发WeChat"), w.write(&t("发微信"), &[]));
        assert_eq!(
            Some("语音写法里有 1 行读不懂，没有用上，其余照常：到 设置 → 语音输入 → 语音写法 看看".into()),
            note
        );
        let (w, note) = writing_of(true, "# youmo-voice-writing 9\n微信\tWeChat\n");
        assert_eq!(t("发微信"), w.write(&t("发微信"), &[]));
        assert!(note.unwrap().starts_with("语音写法是新版本"));
        assert_eq!(Mode::Keep, end_mark("Keep"));
        assert_eq!(Mode::Drop, end_mark("Drop"));
        assert_eq!(Mode::Auto, end_mark("whatever"));
    }

    // @Uat("VO-81")
    #[test]
    fn how_to_start_follows_the_long_press_and_the_bar() {
        // the default bar pins the microphone
        assert_eq!("按住空格说话，或点工具栏的麦克风", start_line(true, ""));
        assert_eq!("点工具栏的麦克风说话；长按空格没设成说话", start_line(false, ""));
        assert_eq!("按住空格说话", start_line(true, "undo,|,emoji,!voice,hide"));
        assert_eq!("长按空格没设成说话，工具栏上也没有麦克风", start_line(false, "undo,|,emoji,!voice,hide"));
    }

    // @Uat("VO-83")
    #[test]
    fn the_writing_page_edits_imports_and_writes_back_what_it_did_not_read() {
        use writing_page::*;
        let page = read("# youmo-voice-writing 1\n# mine\n微信\tWeChat\n公里\tkm\t数字后\n坏 行\tx\n");
        assert_eq!(
            vec![
                Row { said: "微信".into(), written: "WeChat".into(), after_number: false },
                Row { said: "公里".into(), written: "km".into(), after_number: true }
            ],
            page.rows
        );
        assert_eq!((1, false), (page.skipped, page.newer));
        let back = format(&page.rows, &page.unread);
        assert!(back.contains("坏 行\tx") && back.contains("# mine") && back.contains("公里\tkm\t"), "{back}");
        assert_eq!(page.rows, read(&back).rows);
        assert_eq!(Err(("said", "这个说法已经在列表里，点它编辑")), edited(&page.rows, None, " 微信 ", "WX", false));
        assert_eq!(Err(("said", "说法里不能有空格和标点")), edited(&page.rows, None, "a b", "x", false));
        assert_eq!(Err(("written", "填上写法")), edited(&page.rows, None, "支付宝", " ", false));
        let renamed = edited(&page.rows, Some("微信"), "微信", "WX", false).unwrap();
        assert_eq!(("WX", 2), (renamed[0].written.as_str(), renamed.len()));
        assert_eq!(3, edited(&page.rows, None, "支付宝", "Alipay", false).unwrap().len());
        let (rows, said, changed) = imported(&page.rows, "微信\tWX\n淘宝\tTaobao\n坏 行\tz\n");
        assert!(changed);
        assert_eq!(3, rows.len());
        assert_eq!("新增 1 条，更新 1 条，跳过 1 行\n第 3 行「坏 行\tz」：说法里不能有空格和标点", said);
        assert!(!imported(&rows, "微信\tWX\n").2);
        assert!(read("# youmo-voice-writing 99\n").newer);
    }

    #[test]
    fn the_field_takes_the_preview_by_the_cursor_and_its_own_writes_come_back_as_no_news() {
        // a chat's empty field: the preview from 0, sent with the field emptied
        let mut w = PreviewWatch::default();
        w.begin("chat|1|0|5|说点什么");
        w.wrote(0, 4, 4);
        assert_eq!(None, w.moved(4, 4, false));
        assert_eq!(Some(Taken::Gone), w.moved(0, 0, true));
        assert_eq!(None, w.moved(0, 0, true));
        // what was typed and the preview after it, their echoes late and after the new preview is up
        w.wrote(0, 0, 0);
        w.wrote(0, 0, 3);
        w.wrote(3, 2, 5);
        assert_eq!(None, w.moved(0, 0, false));
        assert_eq!(None, w.moved(3, 3, false));
        assert_eq!(None, w.moved(5, 5, false));
        // the preview shown as a selection over it, and its own cursor: no news
        assert_eq!(None, w.moved(3, 5, false));
        assert_eq!(None, w.moved(5, 5, false));
        // the cursor put at the preview's start, or elsewhere: taken away, once
        assert_eq!(Some(Taken::Away), w.moved(3, 3, false));
        assert_eq!(None, w.moved(1, 1, false));
        w.wrote(1, 2, 3);
        assert_eq!(Some(Taken::Away), w.moved(9, 9, false));
        // a field started again: the talk's own or another
        assert_eq!((true, false), w.restarted("chat|1|0|5|说点什么", false));
        w.wrote(1, 2, 3);
        assert_eq!((false, true), w.restarted("chat|1|0|5|地址", false));
        assert!(w.owns("chat|1|0|5|说点什么") && !w.owns("other|2|0|5|"));
    }

    // @Uat("VO-82")
    #[test]
    fn a_tap_away_is_put_back_where_it_was_after_arkui_moves_the_cursor_to_the_preview() {
        // "ABC", the preview 5 long after it; a tap before "A": sel 0-0, then, the preview off, ArkUI's 3-3
        let mut w = PreviewWatch::default();
        w.begin("chat");
        w.wrote(3, 5, 3);
        assert_eq!(None, w.moved(8, 8, false));
        assert_eq!(Some(Taken::Away), w.moved(0, 0, false));
        w.wrote(3, 0, 8);
        assert_eq!(Some((0, 0)), w.put_back(1000));
        assert_eq!(None, w.put_back(1000));
        // ArkUI's move before the put's echo: put again, once; the one echo of the two puts then
        assert_eq!(Bounce::Put(0, 0), w.bounced(3, 3, 1010));
        assert_eq!(Bounce::None, w.bounced(0, 0, 1020));
        assert_eq!(None, w.moved(0, 0, false));
        // the talk's next preview where the read is
        assert_eq!(0, w.starts_at(0));
        w.wrote(0, 4, 0);
        assert_eq!(None, w.moved(4, 4, false));
        assert_eq!(Some(Taken::Away), w.moved(9, 9, false));
    }

    // @Uat("VO-82")
    #[test]
    fn the_put_s_echo_first_then_arkui_s_move_is_answered_once() {
        // the preview 31 long from 0, "你" after it; a tap at the end, 32: with the preview off that is 1
        let mut w = PreviewWatch::default();
        w.begin("chat");
        w.wrote(0, 31, 0);
        assert_eq!(None, w.moved(31, 31, false));
        assert_eq!(Some(Taken::Away), w.moved(32, 32, false));
        w.wrote(0, 0, 32);
        assert_eq!(Some((1, 1)), w.put_back(0));
        assert_eq!(Bounce::None, w.bounced(1, 1, 5));
        assert_eq!(None, w.moved(1, 1, false));
        assert_eq!(Bounce::Put(1, 1), w.bounced(0, 0, 20));
        // answered after the echo: the wait is over, and the second put's echo expected
        assert_eq!(Bounce::None, w.bounced(0, 0, 30));
        assert_eq!(None, w.moved(1, 1, false));
        // a tap into the preview: where it began; a selection across it: each side off it
        w.wrote(1, 6, 1);
        assert_eq!(Some(Taken::Away), w.moved(3, 3, false));
        assert_eq!(Some((1, 1)), w.put_back(100));
        w.wrote(1, 6, 7);
        assert_eq!(Some(Taken::Away), w.moved(0, 9, false));
        assert_eq!(Some((0, 3)), w.put_back(200));
        // a field emptied is no tap: nothing put back
        w.wrote(0, 2, 2);
        assert_eq!(Some(Taken::Gone), w.moved(0, 0, true));
        assert_eq!(None, w.put_back(300));
    }

    // @Uat("VO-82")
    #[test]
    fn the_user_s_own_move_back_after_the_echo_window_is_left_alone() {
        let mut w = PreviewWatch::default();
        w.begin("chat");
        w.wrote(3, 5, 3);
        assert_eq!(Some(Taken::Away), w.moved(0, 0, false));
        w.wrote(3, 0, 8);
        assert_eq!(Some((0, 0)), w.put_back(1000));
        assert_eq!(None, w.moved(0, 0, false));
        // ArkUI not moving it this time; later the user taps the blank of the box, the end, where the preview was
        assert_eq!(Bounce::None, w.bounced(3, 3, 1000 + PreviewWatch::ECHO_MS + 1));
        assert_eq!(None, w.moved(3, 3, false));
        assert_eq!(3, w.starts_at(3));
        // answered once and echoed: a move back within the window is the user's too
        w.wrote(3, 5, 3);
        assert_eq!(Some(Taken::Away), w.moved(0, 0, false));
        w.wrote(3, 0, 8);
        assert_eq!(Some((0, 0)), w.put_back(2000));
        assert_eq!(Bounce::Put(0, 0), w.bounced(3, 3, 2010));
        assert_eq!(Bounce::None, w.bounced(0, 0, 2020));
        assert_eq!(Bounce::None, w.bounced(3, 3, 2030));
    }

    // @Uat("VO-82")
    #[test]
    fn arkui_s_move_back_after_the_next_preview_leaves_the_preview() {
        let mut w = PreviewWatch::default();
        w.begin("chat");
        w.wrote(3, 5, 3);
        assert_eq!(Some(Taken::Away), w.moved(0, 0, false));
        w.wrote(3, 0, 8);
        assert_eq!(Some((0, 0)), w.put_back(1000));
        // speech back at once: the preview at the put before ArkUI's move comes
        w.wrote(0, 4, 0);
        assert_eq!(Bounce::Kept, w.bounced(3, 3, 1050));
        // answered once: the same selection again is for moved, where it is the first write's cursor, still expected
        assert_eq!(Bounce::None, w.bounced(3, 3, 1060));
        assert_eq!(None, w.moved(3, 3, false));
        // after that a tap there is the user's, into the preview: put back where it began
        assert_eq!(Some(Taken::Away), w.moved(3, 3, false));
        assert_eq!(Some((0, 0)), w.put_back(1070));
    }

    // @Uat("VO-82")
    #[test]
    fn the_preview_after_typed_text_starts_past_it_while_the_cursor_read_is_late() {
        // the preview 37 long from 0, "你" after it; 21 of it typed, the rest the next preview: the read still says 37
        let mut w = PreviewWatch::default();
        w.begin("chat");
        w.wrote(0, 37, 0);
        w.wrote(0, 0, 37);
        w.typed(0, 21, 37);
        w.wrote(-1, 0, 37);
        // all in one write, no selection told between
        assert_eq!(21, w.starts_at(37));
        w.wrote(21, 18, 37);
        // the typed text's cursor and the preview's own, never taken for a tap (the preview went, and with it what
        // showed when the field changed)
        assert_eq!(None, w.moved(21, 21, false));
        assert_eq!(None, w.moved(39, 39, false));
        assert_eq!(Some(Taken::Away), w.moved(2, 2, false));
        // once: the next read is the read
        assert_eq!(5, w.starts_at(5));
        // not all of it went in (a field's maxLength): the read
        w.typed(-1, 0, 9);
        assert_eq!(7, w.starts_at(7));
        assert_eq!(9, w.starts_at(9));
    }

    // @Uat("VO-82")
    #[test]
    fn a_send_or_a_tap_while_no_preview_shows_leaves_the_next_preview_to_the_read() {
        // a settled sentence typed, no preview after it; the app sends and empties the field
        let mut w = PreviewWatch::default();
        w.begin("chat");
        w.wrote(0, 12, 0);
        w.wrote(0, 0, 12);
        w.typed(0, 12, 0);
        w.wrote(-1, 0, 0);
        assert_eq!(None, w.moved(12, 12, false));
        assert_eq!(None, w.moved(0, 0, true));
        assert_eq!(0, w.starts_at(0));
        // the read unchanged since (0 then, 0 now): any selection told drops the count, the echo of the text too
        w.typed(0, 5, 0);
        assert_eq!(None, w.moved(5, 5, false));
        assert_eq!(0, w.starts_at(0));
        // a tap during a pause after a put: the read, not the put
        w.wrote(3, 5, 3);
        assert_eq!(Some(Taken::Away), w.moved(0, 0, false));
        w.wrote(3, 0, 8);
        assert_eq!(Some((0, 0)), w.put_back(0));
        assert_eq!(None, w.moved(0, 0, false));
        assert_eq!(Bounce::None, w.bounced(2, 2, 1000));
        assert_eq!(None, w.moved(2, 2, false));
        assert_eq!(2, w.starts_at(2));
    }

    // @Uat("VO-82")
    #[test]
    fn a_restart_in_the_same_field_forgets_the_preview_arkui_dropped() {
        let mut w = PreviewWatch::default();
        w.begin("chat");
        w.wrote(3, 5, 3);
        w.typed(3, 2, 3);
        assert_eq!((true, true), w.restarted("chat", true));
        // the next selection is the app's or the user's: no Away, nothing put
        assert_eq!(None, w.moved(1, 1, false));
        assert_eq!(None, w.put_back(0));
        assert_eq!(3, w.starts_at(3));
        // attributes changed, same field: the preview is still the watch's
        w.wrote(3, 5, 3);
        assert_eq!((true, true), w.restarted("chat", false));
        assert_eq!(Some(Taken::Away), w.moved(1, 1, false));
    }

    // @Uat("VO-82")
    #[test]
    fn a_tap_after_a_preview_of_a_surrogate_pair_counts_utf16_units() {
        // "ab", the preview "𠀀好" (3 units) after it, "c" after that; a tap after "c": 6, with the preview off 3
        let mut w = PreviewWatch::default();
        w.begin("chat");
        w.wrote(2, 3, 2);
        assert_eq!(None, w.moved(5, 5, false));
        assert_eq!(Some(Taken::Away), w.moved(6, 6, false));
        assert_eq!(Some((3, 3)), w.put_back(0));
    }

    // @Uat("VO-82")
    #[test]
    fn another_fields_selection_says_nothing_of_the_preview_left_in_the_first() {
        let mut w = PreviewWatch::default();
        w.begin("chat");
        w.wrote(1, 23, 1);
        assert_eq!((false, true), w.restarted("lines", false));
        assert_eq!((false, false), w.restarted("lines", true));
        assert_eq!(None, w.moved(0, 0, true));
        assert_eq!(None, w.put_back(0));
        assert!(!w.owns("lines"));
    }

    #[test]
    fn the_calibration_is_kept_for_one_device_and_pack_version() {
        let dir = youmo_pack::testing::scratch("ohos-voice-calibration");
        let file = Calibrations { path: dir.join("calibration"), device: "phone\tA".into(), threads: 1 };
        let taught = CalibrationState { tick_ms0: 40.5, tick_ms_per_s: 61.25, whole_ms_per_s: 0.1 + 0.2, samples: 3 };
        assert_eq!(None, file.load(Engine::Fun, 2));
        file.save(Engine::Fun, 2, &CalibrationState::NONE);
        assert_eq!(None, file.load(Engine::Fun, 2));
        file.save(Engine::Fun, 2, &taught);
        assert_eq!(Some(taught), file.load(Engine::Fun, 2));
        assert_eq!(None, file.load(Engine::Fun, 3));
        assert_eq!(None, file.load(Engine::Base, 2));
        let other = Calibrations { path: dir.join("calibration"), device: "phone B".into(), threads: 1 };
        assert_eq!(None, other.load(Engine::Fun, 2));
        // learnt on three threads, and by a version that kept no count
        let three = Calibrations { path: dir.join("calibration"), device: "phone\tA".into(), threads: 3 };
        three.save(Engine::Fun, 2, &taught);
        assert_eq!(None, file.load(Engine::Fun, 2));
        let line = std::fs::read_to_string(&file.path).unwrap().replace("|3 threads", "");
        std::fs::write(&file.path, line).unwrap();
        assert_eq!(None, file.load(Engine::Fun, 2));
    }
}

#[cfg(test)]
mod cpu_tests {
    use super::*;

    #[test]
    fn a_cpu_list_is_its_cores() {
        assert_eq!(vec![0, 1, 2, 3, 8], cpu_list("0-3,8"));
        assert_eq!(vec![5], cpu_list("5\n"));
        assert!(cpu_list("?").is_empty());
    }

    #[test]
    fn the_allowed_cores_clocks_fastest_first() {
        // a Kirin 9050 Pro's: two little cores, four middle, two big, one prime
        let freqs = [1_750_000, 1_750_000, 2_200_000, 2_200_000, 2_200_000, 2_200_000, 2_700_000, 2_700_000, 3_100_000];
        assert_eq!("3100×1 2700×2 2200×4 1750×2", clocks(&cpu_list("0-8"), &freqs));
        assert_eq!("1750×2", clocks(&cpu_list("0-1"), &freqs));
        // unreadable, or past the cores read
        assert_eq!("", clocks(&cpu_list("0-3"), &[0, 0, 0, 0]));
        assert_eq!("", clocks(&[20], &freqs));
    }
}

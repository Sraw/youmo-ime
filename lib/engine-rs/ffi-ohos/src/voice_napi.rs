//! Voice input for ArkTS ([crate::voice::Voice]): every call on the keyboard's thread, the engine's, which also
//! answers the talk's questions of the language at each [Voice::turn].

use std::collections::HashMap;
use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::{ArrayBuffer, AsyncTask, Function};
use napi_ohos::threadsafe_function::{ThreadsafeFunctionCallMode, UnknownReturnValue};
use napi_ohos::{Env, Result, Task};
use youmo_board::voice_ask::Now;
use youmo_engine_ffi::RsVoiceSet;
use youmo_typist::typist::Level;
use youmo_typist::voice::Language;
use youmo_voice::end::{self, FieldTraits};
use youmo_voice::jtext::Text;
use youmo_voice::quiet::Sensitivity;
use youmo_voice::run::{Engine as VoiceEngine, Failure, RunConfig, Taken};

use crate::ohos::{Engine, borrowed, failed, hilog};
use crate::packs::{Stopped, Watch};
use crate::voice::{self, Answer, Ask, Calibrations, Press, Start, Turn, pack, writing_page};
use crate::voice_ask_door::VoiceAskNow;
use crate::voice_models::{PackLoader, SileroOdds};
use crate::voice_room::{Measuring, ROOM, Unmeasured};

/// The voice pack installed under the data group's [root]: `engine` base or fun, its version, the models' directory.
#[napi(object)]
pub struct VoicePack {
    pub engine: String,
    pub version: i32,
    pub dir: String,
}

#[napi(catch_unwind)]
pub fn voice_pack(root: String) -> Option<VoicePack> {
    pack::installed(youmo_pack::built::checker(), Path::new(&root)).map(|p| VoicePack {
        engine: if p.engine == VoiceEngine::Fun { "fun" } else { "base" }.into(),
        version: p.version,
        dir: p.dir,
    })
}

fn engine_name(e: VoiceEngine) -> String {
    if e == VoiceEngine::Fun { "fun" } else { "base" }.into()
}

/// What the App's row and the microphone say of the pack: `state` missing, ready, needsUpdate, needsNewerApp or
/// damaged; [line] the row's, [tip] the microphone's (empty: ready).
#[napi(object)]
pub struct VoicePackState {
    pub state: String,
    pub engine: String,
    pub version: i32,
    pub line: String,
    pub tip: String,
}

#[napi(catch_unwind)]
pub fn voice_pack_state(root: String) -> VoicePackState {
    use pack::State::*;
    let st = pack::state(youmo_pack::built::checker(), Path::new(&root));
    let (state, engine, version) = match &st {
        Missing => ("missing", None, 0),
        Ready { engine, version, .. } => ("ready", Some(*engine), *version),
        NeedsUpdate { engine, version, .. } => ("needsUpdate", Some(*engine), *version),
        NeedsNewerApp { engine, version } => ("needsNewerApp", Some(*engine), *version),
        Damaged { engine, version } => ("damaged", Some(*engine), *version),
    };
    VoicePackState {
        state: state.into(),
        engine: engine.map(engine_name).unwrap_or_default(),
        version,
        line: pack::line(&st),
        tip: pack::tip(&st).unwrap_or_default(),
    }
}

/// Where the last talk's models were loaded to run, for the voice settings page's line of the last talk.
#[napi(object)]
pub struct VoiceCpu {
    pub threads: i32,
    /// The cores the voice's threads may run on, as "0-15".
    pub allowed: String,
    /// Those cores' top clocks, fastest first, as "3100×1 2700×2"; empty where unreadable.
    pub mhz: String,
    /// The voice threads' QoS level, -1 unknown.
    pub qos: i32,
}

/// None before a talk loaded its models in this process.
#[napi(catch_unwind)]
pub fn voice_cpu() -> Option<VoiceCpu> {
    crate::voice_models::last_cpu().map(|c| VoiceCpu { threads: c.threads, allowed: c.allowed, mhz: c.mhz, qos: c.qos })
}

/// [crate::voice_models::Speed], for the page's 测速.
#[napi(object)]
pub struct VoiceSpeed {
    pub threads: i32,
    pub asked: bool,
    pub load: f64,
    pub decode: f64,
    pub parts: Vec<f64>,
    pub own: f64,
    pub others: f64,
    pub mhz: f64,
    pub round: f64,
    pub wake: f64,
    pub memory: f64,
    pub asks: i32,
    pub asks_qos: i32,
    pub cpu: String,
}

pub struct VoiceSpeeding {
    root: String,
    clip: Vec<u8>,
    threads: i32,
    asked: bool,
    turn: Option<Measuring>,
}

impl Task for VoiceSpeeding {
    type Output = VoiceSpeed;
    type JsValue = VoiceSpeed;

    fn compute(&mut self) -> Result<VoiceSpeed> {
        let pack = pack::installed(youmo_pack::built::checker(), Path::new(&self.root));
        let unmeasured = |why: Unmeasured| failed(why.said().into());
        let unread = |e: String| {
            crate::voice_log(&format!("speed: {e}"));
            unmeasured(Unmeasured::Recognition)
        };
        let pack = pack.ok_or_else(|| unmeasured(Unmeasured::NoPack))?;
        let Some(mut turn) = self.turn.take() else { return Err(unmeasured(Unmeasured::Stopped)) };
        let clip: Vec<f32> =
            voice::wav(&self.clip).map_err(unread)?.into_iter().map(|s| f32::from(s) / 32768.0).collect();
        let (threads, asked) = (self.threads.clamp(1, 8), self.asked);
        // a thread of its own, as a talk's: the recognizer's helpers are made by one that asked for the QoS
        let run = move || {
            crate::voice_user_waits();
            crate::voice_models::speed(&pack, &clip, threads, asked, &mut turn)
        };
        let made = std::thread::Builder::new().name("voice-speed".into()).spawn(run);
        let made = made.map_err(|e| unread(e.to_string()))?;
        let made = made.join().map_err(|_| unmeasured(Unmeasured::Recognition))?;
        let s = made.map_err(unmeasured)?;
        Ok(VoiceSpeed {
            threads,
            asked,
            load: s.load_ms,
            decode: s.decode_ms,
            parts: s.parts_ms.to_vec(),
            own: s.own,
            others: s.others,
            mhz: s.plain.mhz,
            round: s.plain.round_us,
            wake: s.plain.wake_us,
            memory: s.gb_s,
            asks: s.asks,
            asks_qos: s.asks_qos,
            cpu: s.cpu,
        })
    }

    fn resolve(&mut self, _env: Env, made: VoiceSpeed) -> Result<VoiceSpeed> {
        Ok(made)
    }
}

/// The recording [clip] (16 kHz mono WAV) through the pack under [root] on [threads] threads, then plain work on as
/// many, off the calling thread; [asked]: the helpers ask for the same QoS as the one they help. The same in the App and
/// in the keyboard tells a slow phone from a slow keyboard. One at a time in a process, and none beside a talk's models:
/// those kept are let go for it, and a talk begun stops it. Refused saying why, for the page.
#[napi(catch_unwind)]
pub fn voice_speed(root: String, clip: ArrayBuffer, threads: i32, asked: bool) -> AsyncTask<VoiceSpeeding> {
    AsyncTask::new(VoiceSpeeding { root, clip: clip.to_vec(), threads, asked, turn: Some(ROOM.measure()) })
}

/// Every [voice_speed] called so far ends soon, refused.
#[napi(catch_unwind)]
pub fn voice_speed_stop() {
    ROOM.stop_measuring();
}

/// What a talk whose field went ends with: the keyboard says it too where only it knows, and keeps it for the next field.
/// `partly`: some of it is in.
#[napi(catch_unwind)]
pub fn voice_field_left(partly: bool) -> String {
    if partly { crate::voice::PARTLY_LEFT } else { crate::voice::FIELD_LEFT }.into()
}

/// What of a talk's text is not in a field left with the preview shown.
#[napi(catch_unwind)]
pub fn voice_rest_of(text: String, shown: String) -> String {
    youmo_voice::taken::rest_of(&text, &shown)
}

/// Changes whenever another pack, or none, is put in place: a keyboard holding models compares it at each field.
#[napi(catch_unwind)]
pub fn voice_stamp(root: String) -> String {
    pack::stamp(Path::new(&root))
}

/// What to ask before the pack in [fd] from [offset] replaces the one there; empty: nothing.
#[napi(catch_unwind)]
pub fn voice_replacing(fd: i32, offset: i64, root: String) -> Result<String> {
    let file = borrowed(fd)?;
    let at = offset.max(0) as u64;
    Ok(pack::replacing(youmo_pack::built::checker(), this_phone, file, at, Path::new(&root)).unwrap_or_default())
}

// what the import of a pack asks of the phone: nothing for one every phone runs
fn this_phone(engine: &str) -> Option<youmo_pack::shelf::Reason> {
    if engine != youmo_pack::built::FUN {
        return None;
    }
    let missing = crate::voice_models::cpu_missing();
    // unread, the pack is let in: said, or the gate would be off with nobody knowing
    let memory = crate::device_door::memory(Path::new("/")).unwrap_or_else(|| {
        hilog(Level::Warn, "memory", "/proc/meminfo does not read");
        u64::MAX
    });
    youmo_pack::built::engine_refusal(engine, missing, memory)
}

/// Which pack [fd] has, by its signed manifest: text, voice, or empty for no pack of ours; [fd] the caller's to close.
#[napi(catch_unwind)]
pub fn pack_kind(fd: i32, root: String) -> Result<String> {
    let kind = pack::kind(youmo_pack::built::checker(), borrowed(fd)?, Path::new(&root));
    Ok(kind.map(|k| k.id().to_string()).unwrap_or_default())
}

/// [pack::estimate] for [device]'s calibration kept at [calibration].
#[napi(catch_unwind)]
pub fn voice_estimate(root: String, calibration: String, device: String) -> String {
    let state = pack::state(youmo_pack::built::checker(), Path::new(&root));
    pack::estimate(&state, &calibrations(calibration, device)).into()
}

fn calibrations(path: String, device: String) -> Calibrations {
    Calibrations { path: path.into(), device, threads: crate::voice_models::THREADS }
}

/// The generations an import replaced, once no keyboard is to open them again.
#[napi(catch_unwind)]
pub fn voice_sweep(root: String) {
    pack::sweep(youmo_pack::built::checker(), Path::new(&root));
}

#[napi(catch_unwind)]
pub fn voice_delete(root: String) -> Result<()> {
    pack::delete(youmo_pack::built::checker(), Path::new(&root)).map_err(|e| failed(e.to_string()))
}

/// [VoiceImport::run]'s answer: `outcome` imported, already (the same pack was there), cancelled or refused ([said]:
/// why); [replaced] what went, as `<engine> <version>`, empty for nothing.
#[napi(object)]
pub struct VoiceImportDone {
    pub outcome: String,
    pub engine: String,
    pub version: i32,
    pub replaced: String,
    pub said: String,
}

/// One voice pack import, watched from the App's page while it runs.
#[napi]
pub struct VoiceImport {
    watch: Arc<Watch>,
}

pub struct VoiceImportRun {
    file: Option<File>,
    offset: u64,
    length: u64,
    root: String,
    free: u64,
    watch: Arc<Watch>,
}

impl Task for VoiceImportRun {
    type Output = VoiceImportDone;
    type JsValue = VoiceImportDone;

    fn compute(&mut self) -> Result<VoiceImportDone> {
        let Some(file) = self.file.take() else { return Err(failed("imported already".into())) };
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let root = Path::new(&self.root);
            pack::import_watched(
                youmo_pack::built::checker,
                this_phone,
                file,
                self.offset,
                self.length,
                root,
                self.free,
                &self.watch,
            )
        }))
        .map_err(|_| failed("the import panicked".into()))?;
        let none = String::new;
        Ok(match made {
            Ok(i) => VoiceImportDone {
                outcome: if i.already { "already" } else { "imported" }.into(),
                engine: engine_name(i.engine),
                version: i.version,
                replaced: i.replaced.map(|(e, v)| format!("{} {v}", engine_name(e))).unwrap_or_default(),
                said: none(),
            },
            Err(Stopped::Cancelled) => VoiceImportDone {
                outcome: "cancelled".into(),
                engine: none(),
                version: 0,
                replaced: none(),
                said: none(),
            },
            Err(Stopped::Refused(said)) => {
                VoiceImportDone { outcome: "refused".into(), engine: none(), version: 0, replaced: none(), said }
            }
        })
    }

    fn resolve(&mut self, _env: Env, made: VoiceImportDone) -> Result<VoiceImportDone> {
        Ok(made)
    }
}

#[napi]
impl VoiceImport {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        VoiceImport { watch: Arc::default() }
    }

    /// The pack in [fd] (the caller's to close once this returns) from [offset] for [length] bytes (-1: to its end) put
    /// on the shelf under the data group's [root], [free] bytes free there, off the calling thread. The pack in use is
    /// as it was unless all of the new one checks.
    #[napi(catch_unwind)]
    pub fn run(&self, fd: i32, offset: i64, length: i64, root: String, free: i64) -> Result<AsyncTask<VoiceImportRun>> {
        let file = Some(borrowed(fd)?);
        let (offset, length) = (offset.max(0) as u64, if length < 0 { u64::MAX } else { length as u64 });
        let free = free.max(0) as u64;
        Ok(AsyncTask::new(VoiceImportRun { file, offset, length, root, free, watch: self.watch.clone() }))
    }

    /// From 0 to 1.
    #[napi(catch_unwind)]
    pub fn progress(&self) -> f64 {
        self.watch.progress()
    }

    #[napi(catch_unwind)]
    pub fn cancel(&self) {
        self.watch.cancel();
    }
}

/// 怎么开始说话's line: [hold_talks] the space's long press set to talk, [toolbar] the toolbar's setting as stored.
#[napi(catch_unwind)]
pub fn voice_start_line(hold_talks: bool, toolbar: String) -> String {
    voice::start_line(hold_talks, &toolbar).into()
}

/// One of 语音写法's rules.
#[napi(object)]
pub struct VoiceRule {
    pub said: String,
    pub written: String,
    pub after_number: bool,
}

impl From<writing_page::Row> for VoiceRule {
    fn from(r: writing_page::Row) -> Self {
        VoiceRule { said: r.said, written: r.written, after_number: r.after_number }
    }
}

fn rows(rules: Vec<VoiceRule>) -> Vec<writing_page::Row> {
    rules
        .into_iter()
        .map(|r| writing_page::Row { said: r.said, written: r.written, after_number: r.after_number })
        .collect()
}

/// 语音写法's file read: [unread] the lines kept as they are, [skipped] how many did not read, [newer] a later
/// version's file, neither to be shown nor saved over.
#[napi(object)]
pub struct VoiceWritingPage {
    pub rules: Vec<VoiceRule>,
    pub unread: Vec<String>,
    pub skipped: u32,
    pub newer: bool,
}

#[napi(catch_unwind)]
pub fn voice_writing_read(text: String) -> VoiceWritingPage {
    let p = writing_page::read(&text);
    VoiceWritingPage {
        rules: p.rows.into_iter().map(Into::into).collect(),
        unread: p.unread,
        skipped: p.skipped as u32,
        newer: p.newer,
    }
}

#[napi(catch_unwind)]
pub fn voice_writing_format(rules: Vec<VoiceRule>, unread: Vec<String>) -> String {
    writing_page::format(&rows(rules), &unread)
}

/// The dialog's fields as a rule: the list as it then is, or [problem] and the [field] (said, written) it is under.
#[napi(object)]
pub struct VoiceWritingEdit {
    pub rules: Option<Vec<VoiceRule>>,
    pub field: String,
    pub problem: String,
}

/// [said] → [written] in place of the rule [was] names (null: a new one).
#[napi(catch_unwind)]
pub fn voice_writing_edited(
    rules: Vec<VoiceRule>,
    was: Option<String>,
    said: String,
    written: String,
    after_number: bool,
) -> VoiceWritingEdit {
    match writing_page::edited(&rows(rules), was.as_deref(), &said, &written, after_number) {
        Ok(r) => VoiceWritingEdit {
            rules: Some(r.into_iter().map(Into::into).collect()),
            field: String::new(),
            problem: String::new(),
        },
        Err((field, problem)) => VoiceWritingEdit { rules: None, field: field.into(), problem: problem.into() },
    }
}

/// A file laid over the list: [rules] as it would be, what the dialog says first, whether anything [changed].
#[napi(object)]
pub struct VoiceWritingImport {
    pub rules: Vec<VoiceRule>,
    pub said: String,
    pub changed: bool,
}

#[napi(catch_unwind)]
pub fn voice_writing_imported(rules: Vec<VoiceRule>, file: String) -> VoiceWritingImport {
    let (r, said, changed) = writing_page::imported(&rows(rules), &file);
    VoiceWritingImport { rules: r.into_iter().map(Into::into).collect(), said, changed }
}

/// A talk's settings, as the keyboard read them: `endMark` Auto, Keep or Drop; [sensitivity] 灵敏度 Normal, High or
/// Higher; [writing] 语音写法's file, [habits] 用我的输入习惯; [hold] the space's cancel distance in px for a held talk, 0
/// for a tapped one.
#[napi(object)]
pub struct VoiceTalk {
    pub end_mark: String,
    pub sensitivity: String,
    pub marks_as_spaces: bool,
    pub unit_symbols: bool,
    pub writing: String,
    pub habits: bool,
    pub hold: f64,
    /// 悬浮语音键盘's: pressed, not known yet to be a tap ([Voice::goes_on]).
    pub pressed: Option<bool>,
}

/// A voice pack imported: its version, or 0 and [said] why not.
#[napi(object)]
pub struct VoiceImported {
    pub version: i32,
    pub said: String,
}

pub struct VoiceImporting {
    file: Option<File>,
    offset: u64,
    length: u64,
    root: String,
    free: u64,
}

impl Task for VoiceImporting {
    type Output = VoiceImported;
    type JsValue = VoiceImported;

    fn compute(&mut self) -> Result<VoiceImported> {
        let Some(file) = self.file.take() else { return Err(failed("imported already".into())) };
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let root = Path::new(&self.root);
            pack::import(youmo_pack::built::checker, this_phone, file, self.offset, self.length, root, self.free)
        }))
        .map_err(|_| failed("the import panicked".into()))?;
        Ok(match made {
            Ok(version) => VoiceImported { version, said: String::new() },
            Err(said) => VoiceImported { version: 0, said },
        })
    }

    fn resolve(&mut self, _env: Env, made: VoiceImported) -> Result<VoiceImported> {
        Ok(made)
    }
}

/// The voice pack in [fd] (the caller's to close once this returns), from [offset] for [length] bytes (-1: to its
/// end), unpacked under [root], [free] bytes free there, off the calling thread.
#[napi(catch_unwind)]
pub fn voice_import(fd: i32, offset: i64, length: i64, root: String, free: i64) -> Result<AsyncTask<VoiceImporting>> {
    let file = Some(borrowed(fd)?);
    let (offset, length) = (offset.max(0) as u64, if length < 0 { u64::MAX } else { length as u64 });
    Ok(AsyncTask::new(VoiceImporting { file, offset, length, root, free: free.max(0) as u64 }))
}

/// The field a talk types into, as the editor says it (Android's `FieldTraits`).
#[napi(object)]
pub struct VoiceField {
    pub search: bool,
    pub uri: bool,
    pub email: bool,
    pub sends: bool,
    pub short_message: bool,
    pub multi_line: bool,
    pub package: String,
}

/// What the keyboard does now: `status` (the card's line, [text]), `show` (the heard text), `compose` ([text] typed,
/// then [composing] in the preview), `commit`, `level` (the wave, [level] 0 to 1), `stopMic`, `end` ([text]: the
/// notice bar's, empty for none).
#[napi(object)]
pub struct VoiceTurn {
    pub kind: String,
    pub text: String,
    pub composing: String,
    pub level: f64,
}

impl From<Turn> for VoiceTurn {
    fn from(t: Turn) -> Self {
        let (kind, text, composing, level) = match t {
            Turn::Status(s) => ("status", s.to_string(), String::new(), 0.0),
            Turn::Show(s) => ("show", s, String::new(), 0.0),
            Turn::Compose { typed, composing } => ("compose", typed, composing, 0.0),
            Turn::Commit(s) => ("commit", s, String::new(), 0.0),
            Turn::Untyped(s) => ("untyped", s, String::new(), 0.0),
            Turn::Level(l) => ("level", String::new(), String::new(), f64::from(l)),
            Turn::StopMic => ("stopMic", String::new(), String::new(), 0.0),
            Turn::End(s) => ("end", s.to_string(), String::new(), 0.0),
        };
        VoiceTurn { kind: kind.into(), text, composing, level }
    }
}

// how long the field's going waits for the run's commit before the preview as it stands is typed
const LEAVE_WAIT: std::time::Duration = std::time::Duration::from_millis(200);

/// [voice::PreviewWatch] for the keyboard's field.
#[napi]
pub struct VoicePreviewWatch {
    inner: voice::PreviewWatch,
}

#[napi]
impl VoicePreviewWatch {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        VoicePreviewWatch { inner: voice::PreviewWatch::default() }
    }

    #[napi(catch_unwind)]
    pub fn begin(&mut self, field: String) {
        self.inner.begin(&field);
    }

    #[napi(catch_unwind)]
    pub fn wrote(&mut self, at: i32, len: i32, cursor: i32) {
        self.inner.wrote(at, len, cursor);
    }

    /// [voice::PreviewWatch::starts_at].
    #[napi(catch_unwind)]
    pub fn starts_at(&mut self, read: i32) -> i32 {
        self.inner.starts_at(read)
    }

    #[napi(catch_unwind)]
    pub fn typed(&mut self, at: i32, len: i32, read: i32) {
        self.inner.typed(at, len, read);
    }

    /// [begin, end] to select after a tap away took the preview off, [now] in ms; empty for none.
    #[napi(catch_unwind)]
    pub fn put_back(&mut self, now: i64) -> Vec<i32> {
        self.inner.put_back(now).map_or_else(Vec::new, |(b, e)| vec![b, e])
    }

    /// Before [moved]: [begin, end] to select again (ArkUI moved the cursor back after a put), [0] for no news
    /// (the preview shown since stays), empty for [moved] to say.
    #[napi(catch_unwind)]
    pub fn bounced(&mut self, begin: i32, end: i32, now: i64) -> Vec<i32> {
        match self.inner.bounced(begin, end, now) {
            voice::Bounce::Put(b, e) => vec![b, e],
            voice::Bounce::Kept => vec![0],
            voice::Bounce::None => Vec::new(),
        }
    }

    /// In place of [moved] where the selection told is only the echo of what the keyboard wrote.
    #[napi(catch_unwind)]
    pub fn echo(&mut self, begin: i32, end: i32) {
        self.inner.echo(begin, end);
    }

    /// away, left (as text, counted as typed), gone, or empty for nothing.
    #[napi(catch_unwind)]
    pub fn moved(&mut self, begin: i32, end: i32, empty: bool) -> String {
        match self.inner.moved(begin, end, empty) {
            Some(Taken::Away) => "away".into(),
            Some(Taken::Left) => "left".into(),
            Some(Taken::Gone) => "gone".into(),
            None => String::new(),
        }
    }

    /// [same field, the preview still in it]; [started]: the field started again, not its attributes changed.
    #[napi(catch_unwind)]
    pub fn restarted(&mut self, field: String, started: bool) -> Vec<bool> {
        let (same, owns) = self.inner.restarted(&field, started);
        vec![same, owns]
    }

    #[napi(catch_unwind)]
    pub fn owns(&self, field: String) -> bool {
        self.inner.owns(&field)
    }
}

/// 灵敏度's 试一试 on the settings page: per sensitivity (Normal, High, Higher) whether it hears speech now and whether
/// it did since the probe opened; [level] the talk's meter's, 0 to 1.
#[napi(object)]
pub struct VoiceProbeState {
    pub level: f64,
    pub speaking: Vec<bool>,
    pub heard: Vec<bool>,
}

/// The microphone as a talk reads it, silero from [silero] (the HAP's) scoring each window (`youmo_voice::probe`).
/// One a page, [VoiceProbe::restart] at each 开始 and [VoiceProbe::close] when the page goes: silero's native memory
/// is not the collector's to see.
#[napi]
pub struct VoiceProbe {
    open: Option<(youmo_voice::probe::VoiceProbe, SileroOdds)>,
}

#[napi]
impl VoiceProbe {
    #[napi(constructor, catch_unwind)]
    pub fn new(silero: ArrayBuffer) -> Result<Self> {
        let silero = SileroOdds::new(&silero).map_err(failed)?;
        Ok(VoiceProbe { open: Some((youmo_voice::probe::VoiceProbe::new(), silero)) })
    }

    /// Nothing heard yet, for another try.
    #[napi(catch_unwind)]
    pub fn restart(&mut self) {
        if let Some((probe, silero)) = &mut self.open {
            *probe = youmo_voice::probe::VoiceProbe::new();
            silero.reset();
        }
    }

    /// silero let go; [VoiceProbe::pcm] hears nothing after.
    #[napi(catch_unwind)]
    pub fn close(&mut self) {
        self.open = None;
    }

    /// The microphone's samples as read: 16-bit little-endian mono at 16 kHz.
    #[napi(catch_unwind)]
    pub fn pcm(&mut self, samples: ArrayBuffer) -> VoiceProbeState {
        let Some((probe, silero)) = &mut self.open else {
            return VoiceProbeState { level: 0.0, speaking: vec![false; 3], heard: vec![false; 3] };
        };
        let s: Vec<f32> =
            samples.as_chunks::<2>().0.iter().map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0).collect();
        let odds: Vec<f32> = probe.pcm(&s).iter().map(|w| silero.odds(w)).collect();
        let state = probe.scored(&odds);
        VoiceProbeState {
            level: f64::from(state.level),
            speaking: state.speaking.to_vec(),
            heard: state.heard.to_vec(),
        }
    }
}

/// One keyboard's voice input.
#[napi]
pub struct Voice {
    inner: voice::Voice,
    // the talk's homophones made once for the engine's picks, by the Arc they came in
    set: Option<(usize, Arc<RsVoiceSet>)>,
    // the recognizer's characters by the models' directory: 27 thousand lines read once
    chars: HashMap<String, Arc<Vec<Text>>>,
    // 语音写法's file whose note was told: once for each file
    noted: Option<String>,
    note: String,
}

#[napi]
impl Voice {
    /// [silero]: the HAP's VAD model; [notice] is called, on this thread, when [turn] may have something; Fun-ASR's
    /// calibration kept in the file at [calibration] for [device], taken over from [before], an earlier version's place.
    #[napi(constructor, catch_unwind)]
    pub fn new(
        silero: ArrayBuffer,
        notice: Function<'_, (), UnknownReturnValue>,
        calibration: Option<String>,
        device: Option<String>,
        before: Option<String>,
    ) -> Result<Self> {
        let notice = notice.build_threadsafe_function::<()>().weak::<true>().build()?;
        let notify = Arc::new(move || {
            notice.call_with_return_value((), ThreadsafeFunctionCallMode::NonBlocking, |done, _| {
                let _ = done.inspect_err(|e| hilog(Level::Error, "voice's notice", &e.reason));
                Ok(())
            });
        });
        let loader = Arc::new(PackLoader { silero: silero.to_vec() });
        let mut inner = voice::Voice::new(loader, notify, &ROOM);
        if let Some(path) = calibration {
            let kept = calibrations(path, device.unwrap_or_default());
            if let Some(before) = before {
                kept.take_over(Path::new(&before));
            }
            inner = inner.with_calibrations(kept);
        }
        Ok(Voice { inner, set: None, chars: HashMap::new(), noted: None, note: String::new() })
    }

    /// A talk begins with the pack under [root], the microphone ArkTS's to open; false: no voice pack this build takes.
    /// [composes]: the field takes a preview, so what is said settles into it as it goes (a held talk's, only at the lift).
    #[napi(catch_unwind)]
    pub fn begin(
        &mut self,
        engine: Option<&Engine>,
        root: String,
        field: VoiceField,
        composes: bool,
        talk: VoiceTalk,
    ) -> Result<bool> {
        let Some(pack) = pack::installed(youmo_pack::built::checker(), Path::new(&root)) else { return Ok(false) };
        let at = std::time::Instant::now();
        let chars = self.chars(&pack);
        let words = match engine {
            Some(e) => e.typist.voice().words(&chars, talk.habits),
            None => youmo_typist::voice::VoiceWords::none(),
        };
        // on the keyboard's thread, before the microphone opens: watched for how long it holds both up
        crate::voice_numbers(&format!("voice words: ms={}", at.elapsed().as_millis()));
        let traits = FieldTraits {
            is_search: field.search,
            is_uri: field.uri,
            is_email: field.email,
            sends: field.sends,
            is_short_message: field.short_message,
            is_multi_line: field.multi_line,
        };
        let package = (!field.package.is_empty()).then_some(field.package.as_str());
        let hold = (talk.hold > 0.0).then_some(talk.hold as f32);
        let pressed = talk.pressed == Some(true);
        let config = RunConfig {
            // `VoiceHoldSession`: what is held is typed at the lift
            as_it_goes: composes && hold.is_none() && !pressed,
            composes,
            end_mark: end::Mode::by_name(&talk.end_mark),
            field: end::field(&traits, package),
            polish_hinted: Vec::new(),
            enhanced: matches!(pack.engine, VoiceEngine::Fun),
            sensitivity: Sensitivity::by_name(&talk.sensitivity),
            marks_as_spaces: talk.marks_as_spaces,
        };
        let (writing, note) = voice::writing_of(talk.unit_symbols, &talk.writing);
        self.note = match note {
            Some(n) if self.noted.as_deref() != Some(&talk.writing) => {
                self.noted = Some(talk.writing);
                n
            }
            _ => String::new(),
        };
        let start = Start { pack, config, words, writing, hold, pressed };
        self.set = None;
        self.inner.begin(start).map_err(|e| failed(e.to_string()))?;
        Ok(true)
    }

    fn chars(&mut self, pack: &voice::PackAt) -> Arc<Vec<Text>> {
        if let Some(c) = self.chars.get(&pack.dir) {
            return c.clone();
        }
        let tokens: Text = match pack.engine {
            VoiceEngine::Fun => Text::new(),
            VoiceEngine::Base => std::fs::read_to_string(Path::new(&pack.dir).join("tokens.txt"))
                .unwrap_or_default()
                .encode_utf16()
                .collect(),
        };
        let made = Arc::new(youmo_voice::post::recognizer_chars(pack.engine == VoiceEngine::Fun, &tokens));
        self.chars.insert(pack.dir.clone(), made.clone());
        made
    }

    /// The microphone's samples as read: 16-bit little-endian mono at 16 kHz.
    #[napi(catch_unwind)]
    pub fn pcm(&mut self, samples: ArrayBuffer) {
        let s: Vec<i16> = samples.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
        self.inner.pcm(&s);
    }

    /// What [begin] has to tell of 语音写法's file, once for each file; empty for nothing.
    #[napi(catch_unwind)]
    pub fn note(&self) -> String {
        self.note.clone()
    }

    /// What ended or stopped the talk: mic, mask, outside, hidden, inputEnded, interrupted, quiet; for a held one lift (the
    /// finger up) or again (a press after it).
    #[napi(catch_unwind)]
    pub fn press(&mut self, press: String) {
        let p = match press.as_str() {
            "mic" => Press::Mic,
            "mask" => Press::Mask,
            "outside" => Press::Outside,
            "hidden" => Press::Hidden,
            "inputEnded" => Press::InputEnded,
            "interrupted" => Press::Interrupted,
            "quiet" => Press::Quiet,
            "lift" => Press::Lift,
            "dropped" => Press::Dropped,
            "again" => Press::Again,
            _ => return hilog(Level::Warn, "voice", &format!("no such press: {press}")),
        };
        self.inner.press(p);
    }

    /// The microphone could not be opened or read.
    #[napi(catch_unwind)]
    pub fn no_microphone(&self) {
        self.inner.failed(Failure::NoMicrophone);
    }

    /// What became of what the talk composed: away (the cursor moved), left (kept as typed) or gone (sent, cleared).
    #[napi(catch_unwind)]
    pub fn taken(&mut self, how: String) {
        let t = match how.as_str() {
            "away" => Taken::Away,
            "left" => Taken::Left,
            "gone" => Taken::Gone,
            _ => return hilog(Level::Warn, "voice", &format!("no such taken: {how}")),
        };
        self.inner.taken(t);
    }

    /// thermal.getLevel and power.getPowerMode as they are now, below 0 where they could not be read.
    #[napi(catch_unwind)]
    pub fn heat(&self, level: i32, power_mode: i32) {
        self.inner.heat(level, power_mode);
    }

    /// The field now: another one, a password, or what composes there not the talk's own.
    #[napi(catch_unwind)]
    pub fn field(&self, same_field: bool, password: bool, owns_composing: bool) {
        self.inner.field(same_field, password, owns_composing);
    }

    /// The press was a tap: what is settled is typed as it is said from here.
    #[napi(catch_unwind)]
    pub fn goes_on(&self) {
        self.inner.goes_on();
    }

    /// Slid away or the keyboard gone: nothing typed.
    #[napi(catch_unwind)]
    pub fn cancel(&mut self) {
        self.inner.cancel();
    }

    #[napi(catch_unwind)]
    pub fn talking(&self) -> bool {
        self.inner.talking()
    }

    /// How far the talk's thread has got: the same looked at again and again, it hangs in a model's call and would never
    /// end the talk by itself.
    #[napi(catch_unwind)]
    pub fn beats(&self) -> u32 {
        self.inner.beats()
    }

    /// The field about to be let go (inputStop): the talk told to type what shows, and its turns up to that commit
    /// waited for here, a while at most, so they are written before the field goes (`VoiceSession.typeNow`). One turn
    /// "dropped" alone: the talk went with the field (held in the cancel zone), nothing of it typed.
    #[napi(catch_unwind)]
    pub fn leave(&mut self, engine: Option<&Engine>, now: VoiceAskNow) -> Vec<VoiceTurn> {
        if self.inner.leave() {
            return vec![VoiceTurn {
                kind: "dropped".into(),
                text: String::new(),
                composing: String::new(),
                level: 0.0,
            }];
        }
        let now = now.into();
        let end = std::time::Instant::now() + LEAVE_WAIT;
        let mut out = Vec::new();
        loop {
            let turns = self.turns(engine, now);
            let done = turns.iter().any(|t| t.kind == "commit" || t.kind == "end");
            out.extend(turns);
            if done || !self.inner.talking() || std::time::Instant::now() >= end {
                return out;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// The space is held for the talk on.
    #[napi(catch_unwind)]
    pub fn holding(&self) -> bool {
        self.inner.holding()
    }

    /// The held finger [dy] px from where it went down, up negative: 1 now in the cancel zone, 0 back in the talk's,
    /// -1 unchanged.
    #[napi(catch_unwind)]
    pub fn hold_moved(&mut self, dy: f64) -> i32 {
        match self.inner.hold_moved(dy as f32) {
            Some(cancel) => i32::from(cancel),
            None => -1,
        }
    }

    /// The last talk's numbers, a line each, for the voice settings page ([crate::voice_watch]); [to_text]: ArkTS's ms
    /// from the lift to the text in the field, below 0 for none.
    #[napi(catch_unwind)]
    pub fn talked(&self, to_text: f64) -> String {
        self.inner.talked(to_text)
    }

    /// Another pack, or none, in place: the models kept let go now.
    #[napi(catch_unwind)]
    pub fn let_go(&self) {
        self.inner.let_go();
    }

    /// The tests' recording at [path] (16 kHz mono WAV) in place of the microphone, then the talk stopped as the
    /// quiet stops it.
    #[napi(catch_unwind)]
    pub fn clip(&self, path: String) -> Result<()> {
        let bytes = std::fs::read(&path).map_err(|e| failed(format!("{path}: {e}")))?;
        let samples = voice::wav(&bytes).map_err(failed)?;
        self.inner.clip(samples).map_err(|e| failed(e.to_string()))
    }

    /// What to do now, the talk's questions answered by [engine]'s language meanwhile; what was said handed to it only
    /// where the field asks [now].
    #[napi(catch_unwind)]
    pub fn turn(&mut self, engine: Option<&Engine>, now: VoiceAskNow) -> Vec<VoiceTurn> {
        self.turns(engine, now.into())
    }
}

impl Voice {
    fn turns(&mut self, engine: Option<&Engine>, now: Now) -> Vec<VoiceTurn> {
        let language = engine.map(|e| e.typist.voice());
        let set = &mut self.set;
        let turns = self.inner.turn(&mut |ask| answer(language.as_ref(), set, ask, now));
        turns.into_iter().map(VoiceTurn::from).collect()
    }
}

fn answer(language: Option<&Language>, set: &mut Option<(usize, Arc<RsVoiceSet>)>, ask: &Ask, now: Now) -> Answer {
    let Some(l) = language else { return Answer::None };
    match ask {
        Ask::Boundaries(texts) => Answer::Boundaries(l.boundaries(texts)),
        Ask::LogProbs(texts) => Answer::LogProbs(l.log_probs(texts)),
        Ask::Pick(homophones, text, before, blocked) => {
            let at = Arc::as_ptr(homophones) as usize;
            if set.as_ref().is_none_or(|(was, _)| *was != at) {
                *set = l.set(homophones).map(|s| (at, s));
            }
            let Some((_, s)) = set.as_ref() else { return Answer::Pick(None) };
            Answer::Pick(l.pick(s.clone(), text, before, blocked))
        }
        Ask::Alike(text) => Answer::Alike(l.alike(text)),
        Ask::Stretches(texts) => {
            l.stretches(texts, now);
            Answer::None
        }
    }
}

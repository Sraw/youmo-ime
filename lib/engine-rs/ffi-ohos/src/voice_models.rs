//! The voice pack's models behind [crate::voice]'s traits, through libyoumo_voice.so's one table
//! (harmony/voice/door.h): sherpa-onnx's streaming recognizer and silero, Fun-ASR-Nano, the polish tagger. Settings
//! as Android's `VoiceEngine`, `FunEngine` and `VoicePolisher`.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use youmo_voice::choice::Heard;
use youmo_voice::fun::talk::{FunCall, FunCallKind, FunResult};
use youmo_voice::jtext::Text;
use youmo_voice::run::{Engine, Failure, SAMPLE_RATE, VadAnswer, VadAsk, WINDOW};
use youmo_voice::segments::SegmentResult;

use crate::voice::{Fun, Loader, Models, PackAt, Polish, Recognizer, Stream, TaggerModel, Vad};
use crate::voice_watch;

type P = *const c_void;

#[repr(C)]
struct RecognizerConfig {
    sample_rate: i32,
    feature_dim: i32,
    encoder: *const c_char,
    decoder: *const c_char,
    joiner: *const c_char,
    tokens: *const c_char,
    num_threads: i32,
    modeling_unit: *const c_char,
    bpe_vocab: *const c_char,
    enable_endpoint: i32,
    rule1_min_trailing_silence: f32,
    rule2_min_trailing_silence: f32,
    rule3_min_utterance_length: f32,
    decoding_method: *const c_char,
    max_active_paths: i32,
    hotwords_file: *const c_char,
    hotwords_score: f32,
}

#[repr(C)]
struct SherpaResult {
    text: *const c_char,
    token_count: i32,
    tokens: *const *const c_char,
    timestamp_count: i32,
    timestamps: *const f32,
    nbest_count: i32,
    nbest: *const *const c_char,
    nbest_scores: *const f32,
}

#[repr(C)]
struct VadConfig {
    model: *const c_char,
    threshold: f32,
    min_silence_duration: f32,
    min_speech_duration: f32,
    window_size: i32,
    max_speech_duration: f32,
    sample_rate: i32,
    num_threads: i32,
}

#[repr(C)]
#[derive(Default)]
struct FaStats {
    enc_ms: f32,
    prefill_ms: f32,
    dec_ms: f32,
    n_tokens: i32,
    n_audio: i32,
    n_draft: i32,
    n_accepted: i32,
    hit_cap: i32,
    loop_cut: i32,
}

type Strs = *const *const c_char;

/// door.h's `youmo_voice_door`, field for field.
#[repr(C)]
struct Door {
    version: u32,
    size: u32,
    sherpa_last_error: unsafe extern "C" fn() -> *const c_char,
    create_recognizer: unsafe extern "C" fn(*const RecognizerConfig) -> P,
    destroy_recognizer: unsafe extern "C" fn(P),
    create_stream: unsafe extern "C" fn(P, *const c_char, *const c_char) -> P,
    destroy_stream: unsafe extern "C" fn(P),
    accept_waveform: unsafe extern "C" fn(P, i32, *const f32, i32) -> i32,
    input_finished: unsafe extern "C" fn(P) -> i32,
    is_ready: unsafe extern "C" fn(P, P) -> i32,
    decode: unsafe extern "C" fn(P, P) -> i32,
    is_endpoint: unsafe extern "C" fn(P, P) -> i32,
    reset: unsafe extern "C" fn(P, P) -> i32,
    get_result: unsafe extern "C" fn(P, P) -> *const SherpaResult,
    destroy_result: unsafe extern "C" fn(*const SherpaResult),
    create_vad_from_bytes: unsafe extern "C" fn(*const VadConfig, *const c_void, usize, f32) -> P,
    destroy_vad: unsafe extern "C" fn(P),
    vad_accept_waveform: unsafe extern "C" fn(P, *const f32, i32) -> i32,
    vad_compute: unsafe extern "C" fn(P, *const f32, i32) -> f32,
    vad_empty: unsafe extern "C" fn(P) -> i32,
    vad_detected: unsafe extern "C" fn(P) -> i32,
    vad_clear: unsafe extern "C" fn(P) -> i32,
    vad_reset: unsafe extern "C" fn(P) -> i32,
    fa_cpu_missing: unsafe extern "C" fn() -> u32,
    fa_cpu_info: unsafe extern "C" fn(*mut c_char, i32) -> i32,
    fa_open: unsafe extern "C" fn(*const c_char, *const c_char, *const c_char, i32, u64, u32, *mut c_char, usize) -> P,
    fa_close: unsafe extern "C" fn(P),
    fa_tick: unsafe extern "C" fn(P, *const f32, i32, i32, i32, i32, *mut c_char, i32, *mut FaStats) -> i32,
    fa_part_end: unsafe extern "C" fn(P),
    fa_decode_whole: unsafe extern "C" fn(
        P,
        *const f32,
        i32,
        *const c_char,
        Strs,
        i32,
        Strs,
        i32,
        i32,
        *mut c_char,
        i32,
        *mut FaStats,
    ) -> i32,
    fa_decode_seam: unsafe extern "C" fn(
        P,
        *const f32,
        i32,
        *const c_char,
        *const c_char,
        Strs,
        i32,
        Strs,
        i32,
        i32,
        *mut c_char,
        i32,
        *mut FaStats,
    ) -> i32,
    fa_abort: unsafe extern "C" fn(P),
    fa_reset_abort: unsafe extern "C" fn(P),
    tagger_open: unsafe extern "C" fn(*const c_char, i32, *mut c_char, usize) -> P,
    tagger_run:
        unsafe extern "C" fn(P, *const i64, usize, *const *mut f32, *const usize, usize, *mut c_char, usize) -> i32,
    tagger_close: unsafe extern "C" fn(P),
}

const DOOR_VERSION: u32 = 1;

unsafe extern "C" {
    fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
}
const RTLD_NOW: c_int = 2;

fn text(p: *const c_char) -> String {
    // SAFETY: NUL-terminated by the library, read before its next call
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

fn said(why: &[c_char]) -> String {
    text(why.as_ptr())
}

/// libyoumo_voice.so's table: loaded at the first talk and kept, a failure tried again at the next.
fn door() -> Result<&'static Door, String> {
    static DOOR: OnceLock<&'static Door> = OnceLock::new();
    if let Some(d) = DOOR.get() {
        return Ok(d);
    }
    // SAFETY: the table is door.h's, static in the library, which is never unloaded
    let d = unsafe {
        let lib = dlopen(c"libyoumo_voice.so".as_ptr(), RTLD_NOW);
        if lib.is_null() {
            return Err(format!("libyoumo_voice.so: {}", text(dlerror())));
        }
        let table = dlsym(lib, c"youmo_voice_door".as_ptr());
        if table.is_null() {
            return Err("libyoumo_voice.so: no youmo_voice_door".into());
        }
        let get = std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> *const Door>(table);
        &*get()
    };
    if d.version != DOOR_VERSION || (d.size as usize) < size_of::<Door>() {
        return Err(format!("libyoumo_voice.so's table {} of {} bytes", d.version, d.size));
    }
    Ok(DOOR.get_or_init(|| d))
}

fn c(s: &str) -> Result<CString, String> {
    CString::new(s).map_err(|e| e.to_string())
}

fn utf16(s: &str) -> Text {
    s.encode_utf16().collect()
}

struct SherpaRecognizer {
    door: &'static Door,
    r: P,
}

// SAFETY: sherpa's recognizer and streams are used from one thread at a time, the talk's
unsafe impl Send for SherpaRecognizer {}
unsafe impl Sync for SherpaRecognizer {}

impl Drop for SherpaRecognizer {
    fn drop(&mut self) {
        // SAFETY: made here, every stream of it gone (each holds an Arc of it)
        unsafe { (self.door.destroy_recognizer)(self.r) }
    }
}

struct Base(Arc<SherpaRecognizer>);

impl Recognizer for Base {
    fn stream(&mut self, hotwords: &str, blocked: &str) -> Result<Box<dyn Stream>, String> {
        let (h, b) = (c(hotwords)?, c(blocked)?);
        let r = &self.0;
        // SAFETY: the recognizer is alive; the lists are NUL-terminated for the call
        let s = unsafe { (r.door.create_stream)(r.r, h.as_ptr(), b.as_ptr()) };
        if s.is_null() {
            // SAFETY: the library's message, read at once
            return Err(text(unsafe { (r.door.sherpa_last_error)() }));
        }
        Ok(Box::new(SherpaStream { r: r.clone(), s }))
    }
}

struct SherpaStream {
    r: Arc<SherpaRecognizer>,
    s: P,
}

// SAFETY: as the recognizer's
unsafe impl Send for SherpaStream {}

impl Drop for SherpaStream {
    fn drop(&mut self) {
        // SAFETY: made by this recognizer, dropped once
        unsafe { (self.r.door.destroy_stream)(self.s) }
    }
}

impl SherpaStream {
    // the door's -1 (an exception caught): sherpa's message, read on the thread it was set on
    fn why(&self) -> String {
        text(unsafe { (self.r.door.sherpa_last_error)() })
    }

    fn ok(&self, said: i32) -> Result<(), String> {
        if said < 0 { Err(self.why()) } else { Ok(()) }
    }

    // SAFETY of each call: the stream and its recognizer are alive, used on this thread alone
    fn result(&self) -> Result<(SegmentResult, Heard), String> {
        let d = self.r.door;
        let got = unsafe { (d.get_result)(self.r.r, self.s) };
        if got.is_null() {
            return Err(self.why());
        }
        let g = unsafe { &*got };
        let list = |p: *const *const c_char, n: i32| -> Vec<Text> {
            if p.is_null() { Vec::new() } else { (0..n as usize).map(|i| utf16(&text(unsafe { *p.add(i) }))).collect() }
        };
        let floats = |p: *const f32, n: i32| -> Vec<f32> {
            if p.is_null() || n <= 0 {
                Vec::new()
            } else {
                unsafe { std::slice::from_raw_parts(p, n as usize) }.to_vec()
            }
        };
        let said = utf16(&text(g.text));
        let first_time = floats(g.timestamps, g.timestamp_count).first().copied();
        let heard = Heard {
            nbest: list(g.nbest, g.nbest_count),
            scores: floats(g.nbest_scores, g.nbest_count),
            text: said.clone(),
        };
        unsafe { (d.destroy_result)(got) };
        Ok((SegmentResult { text: said, first_time }, heard))
    }

    // VoiceSegments' loop: each decode a partial, or an endpoint and the stream reset. A failed decode leaves the
    // stream ready: it ends the loop rather than spinning on it
    fn decode(&mut self, said: &mut Vec<youmo_voice::run::VoiceEvent>) -> Result<(), String> {
        use youmo_voice::run::VoiceEvent;
        let d = self.r.door;
        loop {
            match unsafe { (d.is_ready)(self.r.r, self.s) } {
                1 => {}
                r => return self.ok(r),
            }
            self.ok(voice_watch::decoding(|| unsafe { (d.decode)(self.r.r, self.s) }))?;
            match unsafe { (d.is_endpoint)(self.r.r, self.s) } {
                1 => {
                    let (result, heard) = self.result()?;
                    self.ok(unsafe { (d.reset)(self.r.r, self.s) })?;
                    said.push(VoiceEvent::Endpoint { result, heard });
                }
                r => {
                    self.ok(r)?;
                    said.push(VoiceEvent::Partial(self.result()?.0.text));
                }
            }
        }
    }
}

impl Stream for SherpaStream {
    fn feed(&mut self, samples: &[f32], said: &mut Vec<youmo_voice::run::VoiceEvent>) -> Result<(), String> {
        let d = self.r.door;
        // SAFETY: as [SherpaStream::result]'s; [samples] as long as said
        self.ok(unsafe { (d.accept_waveform)(self.s, SAMPLE_RATE, samples.as_ptr(), samples.len() as i32) })?;
        self.decode(said)
    }

    fn finish(&mut self, padding: usize, said: &mut Vec<youmo_voice::run::VoiceEvent>) -> Result<(), String> {
        let d = self.r.door;
        let zeros = vec![0f32; padding];
        // SAFETY: as [SherpaStream::feed]'s
        self.ok(unsafe { (d.accept_waveform)(self.s, SAMPLE_RATE, zeros.as_ptr(), zeros.len() as i32) })?;
        self.ok(unsafe { (d.input_finished)(self.s) })?;
        self.decode(said)?;
        let (result, heard) = self.result()?;
        said.push(youmo_voice::run::VoiceEvent::Final { result, heard });
        Ok(())
    }
}

// Android's VoiceEngine leaves these at sherpa's Kotlin defaults; 0 here would be the C API's 0.5 s and 20 s
const MIN_SILENCE_S: f32 = 0.25;
const MAX_SPEECH_S: f32 = 5.0;

/// silero, two instances: the base detector's flag of each window, and the cut odds' (Android's `Odds`).
pub(crate) struct Silero {
    door: &'static Door,
    flag: P,
    odds: P,
    threshold: f32,
    // the flag's instance failed: no flag from it again, as Android drops its detector
    failed: bool,
}

// SAFETY: used by the talk's thread alone
unsafe impl Send for Silero {}

impl Drop for Silero {
    fn drop(&mut self) {
        // SAFETY: made here, dropped once
        unsafe {
            (self.door.destroy_vad)(self.flag);
            (self.door.destroy_vad)(self.odds);
        }
    }
}

impl Silero {
    pub(crate) fn new(model: &[u8], threshold: f32) -> Result<Silero, String> {
        let (door, flag) = Silero::new_one(model, threshold)?;
        let (_, odds) = match Silero::new_one(model, threshold) {
            Ok(made) => made,
            Err(e) => {
                // SAFETY: made just now, dropped once
                unsafe { (door.destroy_vad)(flag) };
                return Err(e);
            }
        };
        Ok(Silero { door, flag, odds, threshold, failed: false })
    }

    fn new_one(model: &[u8], threshold: f32) -> Result<(&'static Door, P), String> {
        let door = door()?;
        let config = VadConfig {
            model: c"silero_vad.ort".as_ptr(),
            threshold,
            min_silence_duration: MIN_SILENCE_S,
            min_speech_duration: youmo_voice::quiet::MIN_SPEECH_S,
            window_size: WINDOW as i32,
            max_speech_duration: MAX_SPEECH_S,
            sample_rate: SAMPLE_RATE,
            num_threads: 1,
        };
        // SAFETY: the config's strings live through the call, which copies the bytes
        let made = unsafe { (door.create_vad_from_bytes)(&config, model.as_ptr().cast(), model.len(), 60.0) };
        if made.is_null() {
            return Err(text(unsafe { (door.sherpa_last_error)() }));
        }
        Ok((door, made))
    }
}

/// silero's odds alone, one instance: 试一试灵敏度 needs no flag of its own.
pub(crate) struct SileroOdds {
    door: &'static Door,
    odds: P,
}

// SAFETY: used by one thread at a time, the page's
unsafe impl Send for SileroOdds {}

impl Drop for SileroOdds {
    fn drop(&mut self) {
        // SAFETY: made here, dropped once
        unsafe { (self.door.destroy_vad)(self.odds) }
    }
}

impl SileroOdds {
    pub(crate) fn new(model: &[u8]) -> Result<SileroOdds, String> {
        let silero = Silero::new_one(model, youmo_voice::quiet::THRESHOLD)?;
        Ok(SileroOdds { door: silero.0, odds: silero.1 })
    }

    /// silero's odds of speech for a [youmo_voice::sound::VoiceOddsInput]'s window; below 0 when it failed.
    pub(crate) fn odds(&mut self, window: &[f32]) -> f32 {
        // SAFETY: the instance alive; the window as long as said
        unsafe { (self.door.vad_compute)(self.odds, window.as_ptr(), window.len() as i32) }
    }

    pub(crate) fn reset(&mut self) {
        // SAFETY: as [SileroOdds::odds]'
        unsafe {
            (self.door.vad_reset)(self.odds);
        }
    }
}

impl Vad for Silero {
    fn windows(&mut self, asks: &[VadAsk]) -> Vec<VadAnswer> {
        let d = self.door;
        asks.iter()
            .map(|a| {
                // SAFETY: both instances alive; each window as long as said
                let speech = (!self.failed).then(|| unsafe {
                    let fed = (d.vad_accept_waveform)(self.flag, a.for_silero.as_ptr(), a.for_silero.len() as i32);
                    if fed == 0 && (d.vad_empty)(self.flag) == 0 {
                        (d.vad_clear)(self.flag);
                    }
                    if fed == 0 { (d.vad_detected)(self.flag) } else { -1 }
                });
                // -1: it threw; none rather than silence, so what was said is not dropped as quiet
                let speech = match speech {
                    Some(-1) => {
                        self.failed = true;
                        crate::voice_log(&format!("vad: {}", text(unsafe { (d.sherpa_last_error)() })));
                        None
                    }
                    s => s.map(|s| s == 1),
                };
                let odds = a.odds.as_ref().map(|w| unsafe { (d.vad_compute)(self.odds, w.as_ptr(), w.len() as i32) });
                VadAnswer { speech, odds }
            })
            .collect()
    }

    fn reset(&mut self) {
        // SAFETY: as [Silero::windows]'
        unsafe {
            (self.door.vad_reset)(self.flag);
            (self.door.vad_reset)(self.odds);
        }
    }

    fn threshold(&self) -> f32 {
        self.threshold
    }

    fn failed(&self) -> bool {
        self.failed
    }
}

/// Fun-ASR-Nano's context; its calls on its thread, [Fun::aborter]'s from any.
struct FunAsr {
    door: &'static Door,
    ctx: P,
}

// SAFETY: fa.h: every call but fa_abort on one thread at a time; fa_abort from any
unsafe impl Send for FunAsr {}
unsafe impl Sync for FunAsr {}

impl Drop for FunAsr {
    fn drop(&mut self) {
        // SAFETY: opened here; no call runs (its thread has ended or holds this last Arc)
        unsafe { (self.door.fa_close)(self.ctx) }
    }
}

struct FunModel(Arc<FunAsr>);

// FunEngine's: the tokens a tick keeps as its draft, and a runaway repeat's stop
const KEEP: i32 = 6;
const OUT_CAP: usize = 16 << 10;

fn max_tokens(samples: usize) -> i32 {
    4 + (8 * samples / SAMPLE_RATE as usize) as i32
}

const FA_ABORTED: i32 = -1;

impl Fun for FunModel {
    fn call(&mut self, call: &FunCall) -> Result<Option<FunResult>, String> {
        let (d, ctx) = (self.0.door, self.0.ctx);
        let strings = |list: &[Text]| -> Result<Vec<CString>, String> {
            list.iter().map(|t| c(&String::from_utf16_lossy(t))).collect()
        };
        let (banned, hotwords) = (strings(&call.banned)?, strings(&call.hotwords)?);
        let (b, h): (Vec<_>, Vec<_>) =
            (banned.iter().map(|s| s.as_ptr()).collect(), hotwords.iter().map(|s| s.as_ptr()).collect());
        let draft = call.draft.as_ref().map(|t| c(&String::from_utf16_lossy(t))).transpose()?;
        let draft = draft.as_ref().map_or(std::ptr::null(), |s| s.as_ptr());
        // made before the part is ended: a prefix that does not convert fails the call with the part as it was
        let prefix = match &call.kind {
            FunCallKind::Seam { prefix } => Some(c(&String::from_utf16_lossy(prefix))?),
            _ => None,
        };
        let (pcm, n) = (call.samples.as_ptr(), call.samples.len() as i32);
        let most = max_tokens(call.samples.len());
        let mut out = vec![0u8; OUT_CAP];
        let mut st = FaStats::default();
        let o = out.as_mut_ptr().cast::<c_char>();
        let at = Instant::now();
        // SAFETY: the context is alive and called on this thread alone; every buffer as long as said
        if call.part_end_first {
            self.part_end();
        }
        let wrote = voice_watch::decoding(|| unsafe {
            match &call.kind {
                FunCallKind::Tick { is_final } => {
                    (d.fa_tick)(ctx, pcm, n, KEEP, most, i32::from(*is_final), o, OUT_CAP as i32, &mut st)
                }
                FunCallKind::Whole => (d.fa_decode_whole)(
                    ctx,
                    pcm,
                    n,
                    draft,
                    b.as_ptr(),
                    b.len() as i32,
                    h.as_ptr(),
                    h.len() as i32,
                    most,
                    o,
                    OUT_CAP as i32,
                    &mut st,
                ),
                FunCallKind::Seam { .. } => (d.fa_decode_seam)(
                    ctx,
                    pcm,
                    n,
                    prefix.as_ref().map_or(std::ptr::null(), |p| p.as_ptr()),
                    draft,
                    b.as_ptr(),
                    b.len() as i32,
                    h.as_ptr(),
                    h.len() as i32,
                    most,
                    o,
                    OUT_CAP as i32,
                    &mut st,
                ),
            }
        });
        let ms = at.elapsed().as_millis() as i64;
        match wrote {
            FA_ABORTED => Ok(None),
            w if w < 0 => Err(format!("Fun-ASR failed: {w}")),
            w => {
                let said = String::from_utf8_lossy(&out[..w as usize]);
                Ok(Some(FunResult { text: utf16(&said), ms, hit_cap: st.hit_cap != 0 }))
            }
        }
    }

    fn part_end(&mut self) {
        // SAFETY: on the calls' thread, between calls
        unsafe { (self.0.door.fa_part_end)(self.0.ctx) }
    }

    fn aborter(&self) -> Arc<dyn Fn() + Send + Sync> {
        let f = self.0.clone();
        // SAFETY: fa_abort is safe from any thread while the context is open, which the Arc keeps it
        Arc::new(move || unsafe { (f.door.fa_abort)(f.ctx) })
    }

    fn reset_abort(&mut self) {
        // SAFETY: on the calls' thread, between calls
        unsafe { (self.0.door.fa_reset_abort)(self.0.ctx) }
    }
}

struct TaggerOrt {
    door: &'static Door,
    t: P,
}

// SAFETY: run on the talk's thread alone
unsafe impl Send for TaggerOrt {}

impl Drop for TaggerOrt {
    fn drop(&mut self) {
        // SAFETY: opened here, closed once
        unsafe { (self.door.tagger_close)(self.t) }
    }
}

impl TaggerModel for TaggerOrt {
    fn run(&mut self, ids: &[i64], counts: [usize; 3]) -> Result<[Vec<f32>; 3], String> {
        let mut outs = counts.map(|n| vec![0f32; n]);
        let ptrs = [outs[0].as_mut_ptr(), outs[1].as_mut_ptr(), outs[2].as_mut_ptr()];
        let mut why = [0 as c_char; 256];
        // SAFETY: the model is open; each output as long as its count, [why] as said
        let ran = unsafe {
            (self.door.tagger_run)(
                self.t,
                ids.as_ptr(),
                ids.len(),
                ptrs.as_ptr(),
                counts.as_ptr(),
                3,
                why.as_mut_ptr(),
                why.len(),
            )
        };
        if ran == 0 { Ok(outs) } else { Err(said(&why)) }
    }
}

// VoiceEngine's and VoicePolisher's threads; FunEngine's: up to 3, a core left for the rest
const THREADS: i32 = 3;
const TAGGER_THREADS: i32 = 2;
const BEAM: i32 = 16;
const RULE2_SILENCE_S: f32 = 1.2;
const FA_REPACK: u32 = 1 | 2;
const ENCODER: &str = "funasr-encoder-q8_0.gguf";
const LLM: &str = "qwen3-0.6b-q4_k_m-trim20k.gguf";

fn fun_threads() -> i32 {
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get() as i32);
    THREADS.min(cpus - 1).max(1)
}

// Every CPU's top clock: one unreadable (offline, none there) as 0 as Android's FunEngine has it, so the big cores past
// an offline one are still offered
fn max_freqs() -> Vec<i64> {
    (0..64)
        .map(|i| {
            std::fs::read_to_string(format!("/sys/devices/system/cpu/cpu{i}/cpufreq/cpuinfo_max_freq"))
                .ok()
                .and_then(|f| f.trim().parse().ok())
                .unwrap_or(0)
        })
        .collect()
}

// the fastest cores by their top clock: a little core holds every tick back
fn cores(freqs: &[i64], n: usize) -> u64 {
    youmo_voice::fun::timing::pick_cores(freqs, -1, n) as u64
}

/// Where a talk's models were loaded to run: what a phone's slow voice needs told (the voice settings page's last
/// talk, the log's `voice threads:`), numbers only.
#[derive(Clone, Debug, Default)]
pub struct CpuSeen {
    pub threads: i32,
    /// The cores asked for (Fun-ASR's), 0 for any.
    pub cores: u64,
    /// The loading thread's own, which Fun-ASR's workers start with: a cpuset confining the keyboard shows here.
    pub allowed: String,
    /// The allowed cores' top clocks, fastest first, as "3100×1 2700×2"; empty where none could be read.
    pub mhz: String,
    pub qos: i32,
    /// A thread's that the loading one makes, as the recognizer's helpers are: whether they inherit it.
    pub helper_qos: i32,
}

static LAST_CPU: std::sync::Mutex<Option<CpuSeen>> = std::sync::Mutex::new(None);

/// The last load's, none before one.
pub fn last_cpu() -> Option<CpuSeen> {
    LAST_CPU.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

fn proc_field(file: &str, key: &str) -> Option<String> {
    std::fs::read_to_string(file).ok()?.lines().find_map(|l| l.strip_prefix(key).map(|v| v.trim().to_string()))
}

// Read on the loading thread: its cores and QoS are those Fun-ASR's workers start with; logged with the process's
// cores, cgroups, every core's clock and a new thread's QoS (whether the workers inherit it)
fn seen(engine: Engine, threads: i32, cores: u64, freqs: &[i64]) -> CpuSeen {
    let allowed = proc_field("/proc/thread-self/status", "Cpus_allowed_list:").unwrap_or_else(|| "?".into());
    let process = proc_field("/proc/self/status", "Cpus_allowed_list:").unwrap_or_else(|| "?".into());
    let cgroup = std::fs::read_to_string("/proc/self/cgroup")
        .map(|c| c.lines().collect::<Vec<_>>().join(";"))
        .unwrap_or_else(|_| "?".into());
    let all: Vec<String> =
        freqs.iter().enumerate().filter(|(_, f)| **f > 0).map(|(i, f)| format!("{i}:{}", f / 1000)).collect();
    let child = std::thread::Builder::new()
        .name("voice-qos".into())
        .spawn(crate::voice_qos)
        .ok()
        .and_then(|t| t.join().ok())
        .unwrap_or(-1);
    let s = CpuSeen {
        threads,
        cores,
        mhz: crate::voice::clocks(&crate::voice::cpu_list(&allowed), freqs),
        allowed,
        qos: crate::voice_qos(),
        helper_qos: child,
    };
    crate::voice_numbers(&format!(
        "voice threads: engine={engine:?} threads={} cores={:#x} allowed={} processAllowed={process} maxMHz=[{}] \
cgroup={cgroup} qos={} qosChild={child}",
        s.threads,
        s.cores,
        s.allowed,
        all.join(","),
        s.qos
    ));
    *LAST_CPU.lock().unwrap_or_else(|p| p.into_inner()) = Some(s.clone());
    s
}

/// The installed pack's models as their engine says, silero from the HAP.
pub struct PackLoader {
    pub silero: Vec<u8>,
}

impl PackLoader {
    fn base(dir: &Path, threads: i32) -> Result<Box<dyn Recognizer>, String> {
        let door = door()?;
        let f = |name: &str| c(&dir.join(name).to_string_lossy());
        let (encoder, decoder, joiner, tokens, bpe, hot) = (
            f("encoder.ort")?,
            f("decoder.ort")?,
            f("joiner.ort")?,
            f("tokens.txt")?,
            f("bpe.vocab")?,
            f("hotwords.txt")?,
        );
        let config = RecognizerConfig {
            sample_rate: SAMPLE_RATE,
            feature_dim: 80,
            encoder: encoder.as_ptr(),
            decoder: decoder.as_ptr(),
            joiner: joiner.as_ptr(),
            tokens: tokens.as_ptr(),
            num_threads: threads,
            modeling_unit: c"bpe".as_ptr(),
            bpe_vocab: bpe.as_ptr(),
            enable_endpoint: 1,
            rule1_min_trailing_silence: 0.0,
            rule2_min_trailing_silence: RULE2_SILENCE_S,
            rule3_min_utterance_length: 0.0,
            decoding_method: c"modified_beam_search".as_ptr(),
            max_active_paths: BEAM,
            hotwords_file: hot.as_ptr(),
            hotwords_score: youmo_typist::voice::SCORE,
        };
        // SAFETY: the config's strings live through the call
        let r = voice_watch::loading(|| unsafe { (door.create_recognizer)(&config) });
        if r.is_null() {
            return Err(text(unsafe { (door.sherpa_last_error)() }));
        }
        Ok(Box::new(Base(Arc::new(SherpaRecognizer { door, r }))))
    }

    fn fun(dir: &Path, threads: i32) -> Result<Box<dyn Fun>, Failure> {
        let door = door().map_err(|e| {
            crate::voice_log(&format!("fun: {e}"));
            Failure::FunUnavailable
        })?;
        // SAFETY: reads the CPU's features only
        if unsafe { (door.fa_cpu_missing)() } != 0 {
            return Err(Failure::FunUnavailable);
        }
        let f = |name: &str| c(&dir.join(name).to_string_lossy()).map_err(|_| Failure::NoModel);
        let (enc, llm) = (f(ENCODER)?, f(LLM)?);
        let freqs = max_freqs();
        let mask = seen(Engine::Fun, threads, cores(&freqs, threads as usize), &freqs).cores;
        let mut err = [0 as c_char; 256];
        // SAFETY: the paths live through the call; [err] as long as said
        let ctx = voice_watch::loading(|| unsafe {
            (door.fa_open)(
                c"".as_ptr(),
                enc.as_ptr(),
                llm.as_ptr(),
                threads,
                mask,
                FA_REPACK,
                err.as_mut_ptr(),
                err.len(),
            )
        });
        if ctx.is_null() {
            crate::voice_log(&format!("fun: {}", said(&err)));
            return Err(Failure::NoModel);
        }
        let mut info = [0 as c_char; 512];
        // SAFETY: as long as said; the bytes written then a NUL kept by the zeroes
        unsafe { (door.fa_cpu_info)(info.as_mut_ptr(), info.len() as i32 - 1) };
        crate::voice_numbers(&format!("fun cpu: {}", said(&info)));
        Ok(Box::new(FunModel(Arc::new(FunAsr { door, ctx }))))
    }

    fn polish(dir: &Path) -> Result<Polish, String> {
        let door = door()?;
        let json = std::fs::read(dir.join("polish-tagger.json")).map_err(|e| e.to_string())?;
        let path = c(&dir.join("polish-tagger.ort").to_string_lossy())?;
        let mut why = [0 as c_char; 256];
        // SAFETY: the path lives through the call; [why] as long as said
        let t = unsafe { (door.tagger_open)(path.as_ptr(), TAGGER_THREADS, why.as_mut_ptr(), why.len()) };
        if t.is_null() {
            return Err(said(&why));
        }
        Polish::new(Box::new(TaggerOrt { door, t }), &json)
    }
}

impl Loader for PackLoader {
    fn load(&self, pack: &PackAt) -> Result<Models, Failure> {
        let dir = PathBuf::from(&pack.dir);
        let at = Instant::now();
        let (recognizer, fun) = match pack.engine {
            Engine::Base => {
                seen(Engine::Base, THREADS, 0, &max_freqs());
                let r = Self::base(&dir, THREADS).map_err(|e| {
                    crate::voice_log(&format!("recognizer: {e}"));
                    Failure::NoModel
                })?;
                (Some(r), None)
            }
            Engine::Fun => (None, Some(Self::fun(&dir, fun_threads())?)),
        };
        // voice input without the polish rather than none
        let polish = Self::polish(&dir).inspect_err(|e| crate::voice_log(&format!("polish: {e}"))).ok();
        let models = Models { pack: pack.clone(), recognizer, fun, polish };
        crate::voice_numbers(&format!("voice load: engine={:?} ms={}", pack.engine, at.elapsed().as_millis()));
        Ok(models)
    }

    fn vad(&self, threshold: f32) -> Result<Box<dyn Vad>, String> {
        Ok(Box::new(Silero::new(&self.silero, threshold)?))
    }
}

/// 测速's answer for one count of threads: the fixed recording through the pack's engine, then plain work.
#[derive(Clone, Debug, Default)]
pub struct Speed {
    pub load_ms: f64,
    /// A decode's middle time: 1.92 s of sound the basic pack's, the whole recording the enhanced one's.
    pub decode_ms: f64,
    /// What its own thread had of a core, and the other threads together; below 0 unread.
    pub own: f64,
    pub others: f64,
    pub spin: voice_watch::Loop,
    /// Measured with one thread alone, else 0.
    pub gb_s: f64,
}

// the enhanced pack decodes the recording whole, so as often as the basic one's blocks
const SPEED_CALLS: usize = 3;

/// [clip] decoded on [threads] threads by [pack]'s recognizer, loaded for it and let go; on a thread of the caller's
/// with the QoS a talk's have.
pub fn speed(pack: &PackAt, clip: &[f32], threads: i32) -> Result<Speed, String> {
    let dir = Path::new(&pack.dir);
    voice_watch::take_decodes();
    let at = Instant::now();
    let load_ms;
    match pack.engine {
        Engine::Base => {
            let mut r = PackLoader::base(dir, threads)?;
            load_ms = at.elapsed().as_secs_f64() * 1e3;
            let (mut s, mut said) = (r.stream("", "")?, Vec::new());
            s.feed(clip, &mut said)?;
            s.finish(youmo_voice::run::TAIL_PADDING, &mut said)?;
        }
        Engine::Fun => {
            let mut f = PackLoader::fun(dir, threads).map_err(|e| format!("{e:?}"))?;
            load_ms = at.elapsed().as_secs_f64() * 1e3;
            let call = FunCall {
                kind: FunCallKind::Whole,
                samples: clip.to_vec(),
                draft: None,
                banned: Vec::new(),
                hotwords: Vec::new(),
                part_end_first: false,
                pace: youmo_voice::fun::talk::FunPace::Fast,
                target_ms: 0,
            };
            for _ in 0..SPEED_CALLS {
                f.call(&call)?;
            }
        }
    }
    let decodes = voice_watch::take_decodes();
    let (own, others) = voice_watch::shares(&decodes).unwrap_or((-1.0, -1.0));
    let decode_ms = voice_watch::median(decodes.iter().map(voice_watch::Decode::ms)).unwrap_or(0.0);
    let gb_s = if threads == 1 { voice_watch::memory() } else { 0.0 };
    Ok(Speed { load_ms, decode_ms, own, others, spin: voice_watch::spin(threads as usize), gb_s })
}

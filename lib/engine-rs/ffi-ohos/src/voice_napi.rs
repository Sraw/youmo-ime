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
use youmo_engine_ffi::RsVoiceSet;
use youmo_typist::typist::{Level, Typist};
use youmo_voice::end::{self, FieldTraits, Mode};
use youmo_voice::jtext::Text;
use youmo_voice::run::{Engine as VoiceEngine, Failure, RunConfig, Taken};

use crate::ohos::{Engine, borrowed, failed, hilog};
use crate::voice::{self, Answer, Ask, Press, Start, Turn, pack};
use crate::voice_models::PackLoader;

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
            pack::import(youmo_pack::built::checker, file, self.offset, self.length, Path::new(&self.root), self.free)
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
            Turn::Level(l) => ("level", String::new(), String::new(), f64::from(l)),
            Turn::StopMic => ("stopMic", String::new(), String::new(), 0.0),
            Turn::End(s) => ("end", s.to_string(), String::new(), 0.0),
        };
        VoiceTurn { kind: kind.into(), text, composing, level }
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
}

#[napi]
impl Voice {
    /// [silero]: the HAP's VAD model; [notice] is called, on this thread, when [turn] may have something.
    #[napi(constructor, catch_unwind)]
    pub fn new(silero: ArrayBuffer, notice: Function<'_, (), UnknownReturnValue>) -> Result<Self> {
        let notice = notice.build_threadsafe_function::<()>().weak::<true>().build()?;
        let notify = Arc::new(move || {
            notice.call_with_return_value((), ThreadsafeFunctionCallMode::NonBlocking, |done, _| {
                let _ = done.inspect_err(|e| hilog(Level::Error, "voice's notice", &e.reason));
                Ok(())
            });
        });
        let loader = Arc::new(PackLoader { silero: silero.to_vec() });
        Ok(Voice { inner: voice::Voice::new(loader, notify), set: None, chars: HashMap::new() })
    }

    /// A talk begins with the pack under [root], the microphone ArkTS's to open; false: no voice pack this build takes.
    /// [composes]: the field takes a preview, so what is said settles into it as it goes.
    #[napi(catch_unwind)]
    pub fn begin(&mut self, engine: Option<&Engine>, root: String, field: VoiceField, composes: bool) -> Result<bool> {
        let Some(pack) = pack::installed(youmo_pack::built::checker(), Path::new(&root)) else { return Ok(false) };
        let at = std::time::Instant::now();
        let chars = self.chars(&pack);
        let words = match engine {
            Some(e) => e.typist.voice_words(&chars, true),
            None => youmo_typist::voice::VoiceWords::none(),
        };
        // on the keyboard's thread, before the microphone opens: watched for how long it holds both up
        crate::voice_log(&format!("voice words: ms={}", at.elapsed().as_millis()));
        let traits = FieldTraits {
            is_search: field.search,
            is_uri: field.uri,
            is_email: field.email,
            sends: field.sends,
            is_short_message: field.short_message,
            is_multi_line: field.multi_line,
        };
        let package = (!field.package.is_empty()).then_some(field.package.as_str());
        let config = RunConfig {
            as_it_goes: composes,
            composes,
            end_mark: Mode::Auto,
            field: end::field(&traits, package),
            polish_hinted: Vec::new(),
        };
        let start = Start { pack, config, words, writing: youmo_voice::writing::VoiceWriting::none() };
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

    /// What ended or stopped the talk: mic, mask, outside, hidden, inputEnded or interrupted.
    #[napi(catch_unwind)]
    pub fn press(&self, press: String) {
        let p = match press.as_str() {
            "mic" => Press::Mic,
            "mask" => Press::Mask,
            "outside" => Press::Outside,
            "hidden" => Press::Hidden,
            "inputEnded" => Press::InputEnded,
            "interrupted" => Press::Interrupted,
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
    pub fn taken(&self, how: String) {
        let t = match how.as_str() {
            "away" => Taken::Away,
            "left" => Taken::Left,
            _ => Taken::Gone,
        };
        self.inner.taken(t);
    }

    /// The field now: another one, a password, or what composes there not the talk's own.
    #[napi(catch_unwind)]
    pub fn field(&self, same_field: bool, password: bool, owns_composing: bool) {
        self.inner.field(same_field, password, owns_composing);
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

    /// The tests' recording at [path] (16 kHz mono WAV) in place of the microphone, then the talk stopped as the
    /// quiet stops it.
    #[napi(catch_unwind)]
    pub fn clip(&self, path: String) -> Result<()> {
        let bytes = std::fs::read(&path).map_err(|e| failed(format!("{path}: {e}")))?;
        let samples = voice::wav(&bytes).map_err(failed)?;
        self.inner.clip(samples).map_err(|e| failed(e.to_string()))
    }

    /// What to do now, the talk's questions answered by [engine]'s language meanwhile.
    #[napi(catch_unwind)]
    pub fn turn(&mut self, engine: Option<&Engine>) -> Vec<VoiceTurn> {
        let typist = engine.map(|e| &e.typist);
        let set = &mut self.set;
        let turns = self.inner.turn(&mut |ask| answer(typist, set, ask));
        turns.into_iter().map(VoiceTurn::from).collect()
    }
}

fn answer(typist: Option<&Typist>, set: &mut Option<(usize, Arc<RsVoiceSet>)>, ask: &Ask) -> Answer {
    let Some(t) = typist else { return Answer::None };
    match ask {
        Ask::Boundaries(texts) => Answer::Boundaries(t.voice_boundaries(texts)),
        Ask::LogProbs(texts) => Answer::LogProbs(t.voice_log_probs(texts)),
        Ask::Pick(homophones, text, before, blocked) => {
            let at = Arc::as_ptr(homophones) as usize;
            if set.as_ref().is_none_or(|(was, _)| *was != at) {
                *set = t.voice_set(homophones).map(|s| (at, s));
            }
            let Some((_, s)) = set.as_ref() else { return Answer::Pick(None) };
            Answer::Pick(t.voice_pick(s.clone(), text, before, blocked))
        }
        Ask::Alike(text) => Answer::Alike(t.voice_alike(text)),
        Ask::Stretches(texts) => {
            t.voice_stretches(texts);
            Answer::None
        }
    }
}

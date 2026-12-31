//! The Rust engine bound for Android (and any JVM): one exported object, [RustEngine], whose methods are the app's
//! doors (`EngineDoors`), each run on the thread that made it, a panic caught and answered as an error.
// without the binding the exports the app alone calls are unused: what typist calls is the rest
#![cfg_attr(not(feature = "binding"), allow(dead_code))]

// every door catches its panic as an error; under abort one would end the host's process
#[cfg(panic = "abort")]
compile_error!("the doors catch panics with catch_unwind: build with panic = \"unwind\"");

mod aux_code_door;
mod background;
#[path = "../../backup/door/uniffi.rs"]
#[cfg(feature = "binding")]
mod backup;
#[cfg(feature = "binding")]
mod bar_door;
#[cfg(feature = "binding")]
mod board_door;
#[cfg(feature = "binding")]
mod board_touch_door;
mod bound;
mod cards;
mod convert;
#[cfg(feature = "binding")]
mod dictionary_door;
#[cfg(feature = "binding")]
mod edit_door;
mod error;
#[cfg(feature = "binding")]
mod files_bytes;
#[cfg(feature = "binding")]
mod files_door;
#[cfg(feature = "binding")]
mod floating_door;
#[cfg(feature = "binding")]
mod fun_door;
#[cfg(feature = "binding")]
mod fun_hints_door;
mod guide_door;
#[cfg(feature = "binding")]
mod hardware_door;
mod host;
#[cfg(feature = "binding")]
mod ink_door;
#[cfg(feature = "binding")]
mod jni_door;
#[cfg(feature = "binding")]
mod keys_door;
#[cfg(feature = "binding")]
mod last_commit_door;
#[cfg(feature = "binding")]
mod layouts_door;
#[cfg(feature = "binding")]
mod letter_door;
mod listener;
mod mapped;
#[cfg(feature = "binding")]
mod mark_offers_door;
#[cfg(feature = "binding")]
mod notice_door;
#[cfg(feature = "binding")]
mod opened_file_door;
mod owner;
mod pack_door;
#[cfg(feature = "binding")]
mod pages_door;
#[cfg(feature = "binding")]
mod panel_door;
#[cfg(feature = "binding")]
mod policy_door;
#[cfg(feature = "binding")]
mod popup_door;
#[cfg(feature = "binding")]
mod quickphrase_door;
mod replay_door;
#[cfg(feature = "binding")]
mod restored_methods_door;
mod scene;
#[cfg(feature = "binding")]
mod scene_door;
#[cfg(feature = "binding")]
mod scheme_door;
mod settings_door;
#[cfg(feature = "binding")]
mod skin_door;
#[cfg(feature = "binding")]
mod swipe_door;
#[cfg(feature = "binding")]
mod swipe_page_door;
mod text;
#[cfg(feature = "binding")]
mod touch_door;
#[cfg(feature = "binding")]
mod voice_board_door;
mod voice_door;
#[cfg(feature = "binding")]
mod voice_text_door;
#[cfg(feature = "binding")]
mod words_door;

#[cfg(test)]
mod tests;

#[cfg(feature = "debug-seams")]
pub use background::slow_engine_writes;
pub use bound::{Door, ThreadBound};
pub use convert::*;
pub use error::EngineError;
pub use host::*;
pub use listener::{AddressData, EngineListener, ErrorKind, Opened};
pub use owner::{large_models, map_file, map_region};
pub use text::Utf16;
pub use voice_door::Samples;

use background::Background;
use error::{caught, hook_panics};
use listener::{DoorClock, Tells, Told, kind_of};
use owner::{Files, Made, PinyinFile};
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use youmo_engine::data::Bytes;
use youmo_engine::learn::Simplifier;
use youmo_engine::learn::backup::learn_backup;
use youmo_engine::learn::clock::wall_time;
use youmo_engine::learn::control::{BackupResult, LearningResult, TakenBack};
use youmo_engine::phrase::{CommonWords, CustomPhrases};
use youmo_engine::platform::{LogFile, StdFile, StdFiles, UserFiles};
use youmo_engine::rerank::kernel::MatrixKernel;
use youmo_engine::runtime::Engines;
use youmo_engine::runtime::learner::OnError;
use youmo_engine::runtime::lexicon::{Additions, MergedRef};
use youmo_engine::runtime::removal::Removal;
use youmo_engine::runtime::settings::{EngineSettings, ModelLevel};
use youmo_engine::runtime::upkeep::Start;
use youmo_engine::session::{Action, Clock};
use youmo_engine::store::{Executor, Writer};
use youmo_engine::text::Text;
use youmo_engine_kernel::{Kind, Simd};

#[cfg(feature = "binding")]
uniffi::setup_scaffolding!();

/// What the app has added to pinyin (`Engines.Additions`), read by the app; the merged dictionaries' file by path
/// and the stamp `MergedDictionary.current` read with it.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsAdditions {
    pub phrases: String,
    pub dictionaries: String,
    pub common_words: String,
    pub rare_chars: String,
    pub dictionary: Option<RsMergedRef>,
    /// Where tables keep their index of the merged file's words.
    pub indexes: Option<String>,
    pub dictionary_stale: bool,
    /// The additions did not read: which dictionaries the user has is unknown.
    pub unread: bool,
    /// The app makes [indexes], the keyboard only opens them.
    #[cfg_attr(feature = "binding", uniffi(default = false))]
    pub indexes_made: bool,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsMergedRef {
    pub path: String,
    pub stamp: String,
}

/// What the engine starts with beyond the files the listener opens.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsStart {
    /// Where the user's data lives (`files/engine`); none: learning in memory alone.
    pub user_dir: Option<String>,
    /// Where this install's id lives, outside backups.
    pub install_file: Option<String>,
    pub app_version: String,
    /// libime's own learning files, an older build's: deleted with what the clears clear.
    pub legacy_files: Vec<String>,
    pub additions: Option<RsAdditions>,
    /// Compactions, backups and tables' indexes on threads of the engine's own; false: in place, as tests want.
    pub background: bool,
    /// A commit's prewarm left to [RustEngine::read_ahead] between keys, rather than holding the key.
    pub reads_ahead: bool,
    /// Traditional characters read as simplified by learning (OpenCC's tables, opened through the listener).
    pub simplifier: bool,
    /// The sentence model's kernel by its name (`NativeMatrixKernel`'s PORTABLE, MLAL, SDOT, or an x86-64 one; SDOT
    /// only where the CPU reports it or [kernel_tested]); none: the best this CPU reports.
    pub kernel: Option<String>,
    /// The app's CPU profile ran SDOT on every core and it passed (`SdotTrial.PASSED`): SDOT taken even where the CPU
    /// does not report it, as Kotlin's `useKernel(kind, tested)`.
    #[cfg_attr(feature = "binding", uniffi(default = false))]
    pub kernel_tested: bool,
    /// What a restore merged at a start brought of imports noted in the user's directory, where the host holds only so
    /// many.
    #[cfg_attr(feature = "binding", uniffi(default = false))]
    pub notes_restored: bool,
    pub time: Time,
}

/// The host's text as it shows the engine's (繁體), for a learning op or a card: the engine is lent to the doors it
/// calls, as the conversion asks `withheld`.
#[cfg_attr(feature = "binding", uniffi::export(with_foreign))]
pub trait TextShown: Send + Sync {
    fn shown(&self, text: Utf16) -> Utf16;
}

/// The host sends a long press's event for a candidate (`learning`'s act): the engine is lent to the doors it calls.
/// A `learning` from inside it with an act of its own answers a panic (the controls are lent out), unlike Kotlin's.
#[cfg_attr(feature = "binding", uniffi::export(with_foreign))]
pub trait CandidateAct: Send + Sync {
    fn act(&self, event: i32, index: i32, text: Utf16) -> bool;
}

const TRADITIONAL: &str = "learn/TSCharacters.txt";
const SIMPLIFIED: &str = "learn/STCharacters.txt";

// on the engine's thread alone
struct Inner {
    door: Door,
    clock: Rc<Clock>,
    // why the engine did not open, answered by every door
    failed: RefCell<Option<EngineError>>,
    // till the first door that needs the data: what the engine is made of, and the doors held for it
    unbuilt: RefCell<Option<Unbuilt>>,
    // being made: a listener's callback calling a door is a reentry, not a door on an engine closed
    building: Cell<bool>,
    // let go as the engine closes: a handle dropped off this thread leaks what it holds
    voice_chars: RefCell<Option<Arc<youmo_engine::voice::homophones::CharTable>>>,
}

// the engine's start, made at the first door that needs its data rather than holding the host's READY, as Kotlin's
// engine reads its data at first need
struct Unbuilt {
    files: Files,
    pinyin: PinyinRead,
    made: Made,
    // the start's, which the engine is made at
    time: Time,
    held: Vec<Held>,
}

// pinyin's data read on a thread of its own from the start, or in place where the engine has no threads
enum PinyinRead {
    Here,
    Apart(std::thread::JoinHandle<Read>),
}

// a panic as its message and trace, caught on the thread it happened on
type Read = Result<Result<PinyinFile, EngineError>, (String, String)>;

fn read_pinyin(bytes: Bytes) -> Read {
    catch_unwind(AssertUnwindSafe(|| PinyinFile::read(bytes))).map_err(|p| caught(&*p))
}

// the doors the host calls before READY, needing no data: answered as the engine would, done on it once made
enum Held {
    Settings(Box<EngineSettings>),
    UseHabits(Time, bool),
    AutoBackup(Time, bool),
}

/// The most the keyboard's going away waits for a disk that does not answer: on the host's thread, whose next key may
/// come at once in another field.
const HIDE_WAIT: Duration = Duration::from_millis(300);

#[cfg_attr(feature = "binding", derive(uniffi::Object))]
pub struct RustEngine {
    inner: ThreadBound<Inner>,
    listener: Arc<dyn EngineListener>,
    learn_clock: Arc<DoorClock>,
    tells: Arc<Tells>,
    bg: Option<Arc<Background>>,
    // writes what typing learned; not bg, whose folds would keep it from the disk for seconds
    learn: Option<Arc<Background>>,
    warm: Option<Arc<Background>>,
    panics: AtomicU32,
    // a panic opening it, which every door answers after: read on any thread, as [Inner::failed] is not
    broken: AtomicBool,
    kernel: Kind,
    // what the doors spent inside, for the boundary's cost (EngineDoorBenchmark): the rest is the crossing
    stats: DoorCounts,
}

#[derive(Default)]
struct DoorCounts {
    calls: AtomicU64,
    core_nanos: AtomicU64,
}

/// A voice session's homophones as the engine reads them: its words crossed once, not at every pick.
#[cfg_attr(feature = "binding", derive(uniffi::Object))]
pub struct RsVoiceSet(youmo_engine::voice::homophones::VoiceHomophones);

/// The doors called so far and the time spent inside them, the core's answer made into the records included.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsDoorStats {
    pub calls: u64,
    pub core_nanos: u64,
}

fn kernel_of(name: Option<&str>, tested: bool) -> &'static Simd {
    let kind = name.and_then(Kind::named).unwrap_or(Kind::BEST);
    if tested {
        // SAFETY: the app's CPU profile ran SDOT on each core and it passed
        unsafe { Simd::of_tested(kind) }
    } else {
        Simd::of(kind)
    }
}

// what a level past LOW reads first: the small model
fn reads_models(s: &EngineSettings) -> bool {
    s.model_level != ModelLevel::Low
}

fn additions(a: RsAdditions, listener: &Arc<dyn EngineListener>) -> Additions {
    let (l1, l2, l3, l4) = (listener.clone(), listener.clone(), listener.clone(), listener.clone());
    let refused = || std::io::Error::other("the app did not save it");
    Additions {
        phrases: a.phrases,
        dictionaries: a.dictionaries,
        save_phrases: Some(Rc::new(move |p: &CustomPhrases| {
            if l1.save_phrases(CustomPhrases::format(&p.all())) { Ok(()) } else { Err(refused()) }
        })),
        common_words: a.common_words,
        save_common_words: Some(Rc::new(
            move |w: &CommonWords| {
                if l2.save_common_words(w.format()) { Ok(()) } else { Err(refused()) }
            },
        )),
        rare_chars: a.rare_chars,
        dictionary: a.dictionary.map(|d| MergedRef { path: d.path, stamp: d.stamp }),
        indexes: a.indexes.map(|p| Arc::new(mapped::MappedFiles(Arc::new(StdFiles::new(p)))) as Arc<dyn UserFiles>),
        indexes_made: a.indexes_made,
        dictionary_stale: a.dictionary_stale,
        dictionary_pending: Some(Rc::new(move || l3.dictionary_pending())),
        merged_unreadable: Some(Rc::new(move || l4.merged_unreadable())),
        unread: a.unread,
    }
}

fn address(d: AddressData) -> learn_backup::AddressData {
    learn_backup::AddressData { counts: d.counts.0, addresses: d.addresses.0 }
}

impl RustEngine {
    fn at(&self, inner: &Inner, t: &Time) {
        self.learn_clock.now.store(t.now, Ordering::SeqCst);
        inner.clock.uptime.set(t.uptime);
        inner.clock.now.set(wall_time(t.now + i64::from(t.offset)));
    }

    /// Whether [im]'s session would take a hardware key ([Engines::would_take]).
    pub(crate) fn would_take(&self, im: &str, event: i32, arg: i32) -> Result<bool, EngineError> {
        self.call(None, |e, _| e.would_take(im, event, arg))
    }

    /// What [c] is to [im]'s session now ([Engines::reads_next]).
    pub(crate) fn reads_next(&self, im: &str, c: u16) -> Result<(bool, bool), EngineError> {
        self.call(None, |e, _| e.reads_next(im, c))
    }

    /// [f] through the door: on the engine's thread, the time set, a panic caught; what the engine told handed to
    /// the listener once the outermost call ends.
    fn call<R>(
        &self,
        time: Option<&Time>,
        f: impl for<'a> FnOnce(&mut Engines<'a>, &Door) -> R,
    ) -> Result<R, EngineError> {
        let inner = self.inner.get()?;
        if inner.building.get() {
            return Err(EngineError::Reentry);
        }
        self.build(inner);
        if let Some(e) = inner.failed.borrow().clone() {
            if inner.door.depth() == 0 {
                self.tells.deliver();
            }
            return Err(e);
        }
        if let Some(t) = time {
            self.at(inner, t);
        }
        let door = &inner.door;
        let outermost = door.depth() == 0;
        let t0 = Instant::now();
        let caught_out = catch_unwind(AssertUnwindSafe(|| door.with(|e| f(e, door))));
        // every door a crossing; the time only the outermost's, which holds the doors its acts call back
        if outermost {
            self.stats.core_nanos.fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
        }
        self.stats.calls.fetch_add(1, Ordering::Relaxed);
        let out = match caught_out {
            Ok(r) => r,
            Err(payload) => {
                let (message, trace) = caught(&*payload);
                self.panics.fetch_add(1, Ordering::SeqCst);
                self.listener.log(3, format!("the engine panicked: {trace}"));
                door.panicked_at();
                Err(EngineError::Panic { reason: message })
            }
        };
        door.settle();
        if door.depth() == 0 {
            self.tells.deliver();
        }
        out
    }
}

// the engine lent while the host converts: 繁體's conversion asks `withheld` back, as Kotlin's engine lets it
fn shown_by<'s>(
    shown: &'s Option<Arc<dyn TextShown>>,
    door: &'s Door,
) -> impl Fn(&mut Engines<'_>, &[u16]) -> Text + 's {
    move |engines: &mut Engines<'_>, t: &[u16]| match shown {
        Some(s) => door.lend(engines, || s.shown(Utf16(t.to_vec())).0),
        None => t.to_vec(),
    }
}

// the learning door's work, on the engine [door] holds
fn learning_in(
    e: &mut Engines<'_>,
    door: &Door,
    im: Option<&str>,
    op: RsLearningOp,
    shown: &Option<Arc<dyn TextShown>>,
    act: &Option<Arc<dyn CandidateAct>>,
) -> RsLearningResult {
    let op = op.into();
    let shown = shown_by(shown, door);
    let mut acted = |engines: &mut Engines<'_>, event: i32, index: i32, text: &[u16]| match act {
        Some(a) => door.lend(engines, || a.act(event, index, Utf16(text.to_vec()))),
        None => im.is_some_and(|im| engines.press_shown(im, event, index)),
    };
    e.learning_with(im, &op, &shown, &mut acted).into()
}

impl RustEngine {
    /// `set_settings` in the core's terms, as the host door passes them: held until the engine is made.
    fn settings(&self, settings: EngineSettings) -> Result<(), EngineError> {
        if self.held(|| Held::Settings(Box::new(settings.clone())))? {
            return Ok(());
        }
        self.call(None, |e, _| e.set_settings(settings))
    }

    /// The keyboard goes away: waits up to [timeout] for what typing learned to be written. Any thread.
    pub fn settle_learned(&self, timeout: Duration) -> bool {
        self.learn.as_ref().is_none_or(|b| b.settle(timeout))
    }

    /// The keyboard goes away, on the engine's own thread: what is learned and in memory alone goes on its way too, then
    /// [settle_learned](Self::settle_learned) for a moment.
    pub fn put_away(&self, time: &Time) {
        let _ = self.call(Some(time), |e, _| e.put_away());
        self.settle_learned(HIDE_WAIT);
    }

    /// For after [close_engine](Self::close_engine), any thread: what was learned and no write has begun for is given
    /// up, told as unkept; true if none is under way either, so the record is written to no more.
    pub fn abandons_learned(&self) -> impl Fn() -> bool + Send + Sync + 'static {
        let (learn, tells) = (self.learn.clone(), self.tells.clone());
        move || {
            let ended = learn.as_ref().is_none_or(|b| b.queued.abandon());
            // no door of a closed engine delivers what was told on its own thread
            tells.deliver();
            ended
        }
    }

    /// While the engine is not yet made: [held] kept for it, a crossing counted, true.
    fn held(&self, held: impl FnOnce() -> Held) -> Result<bool, EngineError> {
        let inner = self.inner.get()?;
        let mut unbuilt = inner.unbuilt.borrow_mut();
        let Some(u) = unbuilt.as_mut() else { return Ok(false) };
        let held = held();
        if let Held::Settings(s) = &held
            && self.bg.is_some()
            && reads_models(s)
        {
            u.files.read_small_ahead();
        }
        u.held.push(held);
        self.stats.calls.fetch_add(1, Ordering::Relaxed);
        Ok(true)
    }

    /// The engine made if not yet, at the outermost door: pinyin's data read or waited for, the rest built over it
    /// at the clocks of the start, then the held doors done in order. A failure is what every door answers after.
    fn build(&self, inner: &Inner) {
        if inner.door.depth() != 0 {
            return;
        }
        let Some(Unbuilt { mut files, pinyin, made, time, held }) = inner.unbuilt.borrow_mut().take() else { return };
        let last_settings = held.iter().rev().find_map(|h| if let Held::Settings(s) = h { Some(&**s) } else { None });
        if last_settings.is_some_and(|s| !reads_models(s)) {
            files.unread_small();
        }
        inner.building.set(true);
        let was = (inner.clock.uptime.get(), inner.clock.now.get(), self.learn_clock.now.load(Ordering::SeqCst));
        let start = Clock::shared();
        inner.clock.uptime.set(start.uptime.get());
        inner.clock.now.set(start.now.get());
        self.learn_clock.now.store(time.now, Ordering::SeqCst);
        let read = match pinyin {
            PinyinRead::Here => read_pinyin(files.pinyin()),
            PinyinRead::Apart(thread) => thread.join().unwrap_or_else(|p| Err(caught(&*p))),
        };
        let built = match read {
            Ok(Ok(data)) => {
                catch_unwind(AssertUnwindSafe(|| owner::open(files, data, made))).map(Ok).map_err(|p| caught(&*p))
            }
            Ok(Err(e)) => Ok(Err(e)),
            Err(panic) => Err(panic),
        };
        inner.clock.uptime.set(was.0);
        inner.clock.now.set(was.1);
        self.learn_clock.now.store(was.2, Ordering::SeqCst);
        inner.building.set(false);
        let failed = match built {
            Ok(Ok(l3)) => {
                *inner.door.cell.borrow_mut() = Some(l3);
                None
            }
            Ok(Err(e)) => Some(e),
            Err((message, trace)) => {
                self.panics.fetch_add(1, Ordering::SeqCst);
                self.broken.store(true, Ordering::SeqCst);
                self.listener.log(3, format!("the engine panicked opening: {trace}"));
                Some(EngineError::Panic { reason: message })
            }
        };
        if failed.is_some() {
            *inner.failed.borrow_mut() = failed;
            return;
        }
        for h in held {
            self.replay(inner, h);
        }
    }

    // a held door done now: its answer was given, so a panic is counted and logged, the sessions reset
    fn replay(&self, inner: &Inner, held: Held) {
        let door = &inner.door;
        let done = catch_unwind(AssertUnwindSafe(|| match held {
            Held::Settings(s) => door.with(|e| e.set_settings(*s)),
            Held::UseHabits(t, on) => {
                self.at(inner, &t);
                door.with(|e| e.set_use_habits(on))
            }
            Held::AutoBackup(t, on) => {
                self.at(inner, &t);
                let op = RsLearningOp::Backup { op: RsBackupOp::SetAuto { on } };
                door.with(|e| drop(learning_in(e, door, None, op, &None, &None)))
            }
        }));
        if let Err(payload) = done {
            let (_, trace) = caught(&*payload);
            self.panics.fetch_add(1, Ordering::SeqCst);
            self.listener.log(3, format!("the engine panicked on a door held for its start: {trace}"));
            door.panicked_at();
        }
    }
}

#[cfg_attr(feature = "binding", uniffi::export)]
impl RustEngine {
    /// The engine over the files [listener] opens. If pinyin's data does not open, every door answers why.
    #[cfg_attr(feature = "binding", uniffi::constructor)]
    pub fn open(listener: Arc<dyn EngineListener>, start: RsStart) -> Arc<RustEngine> {
        hook_panics();
        let tells = Tells::new(listener.clone());
        let learn_clock = Arc::new(DoorClock {
            now: start.time.now.into(),
            owner: std::thread::current().id(),
            listener: listener.clone(),
        });
        let clock = Clock::shared();
        let (bg, learn, warm) = if start.background {
            (
                Some(Background::writes("engine-bg", listener.clone())),
                Some(Background::writes("engine-learn", listener.clone())),
                Some(Background::start("engine-warm", listener.clone())),
            )
        } else {
            (None, None, None)
        };
        let kernel = kernel_of(start.kernel.as_deref(), start.kernel_tested);
        let made = catch_unwind(AssertUnwindSafe(|| -> Result<Unbuilt, EngineError> {
            let t = tells.clone();
            let on_error: OnError = Arc::new(move |e: std::io::Error| t.tell(Told::Error(kind_of(&e), e.to_string())));
            let mapped = Files::open(listener.clone(), kernel as &'static dyn MatrixKernel, on_error.clone())?;
            // the longest part of a start: read beside the host's own start where the engine may have threads
            let pinyin = if start.background {
                let bytes = mapped.pinyin();
                std::thread::Builder::new()
                    .name("engine-open".to_string())
                    .spawn(move || read_pinyin(bytes))
                    .map_or(PinyinRead::Here, PinyinRead::Apart)
            } else {
                PinyinRead::Here
            };
            let t = tells.clone();
            let (la, lp, ls) = (listener.clone(), listener.clone(), listener.clone());
            let start_parts = Start {
                simplifier: start.simplifier.then(|| {
                    Box::new(move || {
                        let read = |name: &str| owner::map(&*ls, name);
                        match (read(TRADITIONAL), read(SIMPLIFIED)) {
                            (Ok(t), Ok(s)) => Simplifier::read(&t, &s),
                            _ => Simplifier::none(),
                        }
                    }) as youmo_engine::runtime::factory::MakeSimplifier
                }),
                addresses: Some(Box::new(move || la.addresses().map(address))),
                put_addresses: Some(Box::new(move |d: &learn_backup::AddressData, merge: bool| {
                    lp.put_addresses(
                        AddressData { counts: d.counts.clone().into(), addresses: d.addresses.clone().into() },
                        merge,
                    )
                })),
                unkept: Some(Arc::new(move || t.tell(Told::Unkept))),
                install_file: start.install_file.clone().map(|f| Arc::new(StdFile::new(f)) as Arc<dyn LogFile>),
                app_version: start.app_version.clone(),
                legacy_files: start
                    .legacy_files
                    .iter()
                    .map(|f| Arc::new(StdFile::new(f)) as Arc<dyn LogFile>)
                    .collect(),
                background: bg.clone().map(|b| b as Arc<dyn Executor>),
                notes_restored: start.notes_restored,
                writer: learn.clone().map(|b| b as Arc<dyn Writer>),
                warm_ups: warm.clone().map(|b| b as Arc<dyn Executor>),
            };
            let files = start.user_dir.clone().map(|d| {
                let _ = std::fs::create_dir_all(&d);
                let files = Arc::new(StdFiles::new(d));
                // for its renames, which a scanner on the file would fail on Windows
                if cfg!(windows) { Arc::new(mapped::MappedFiles(files)) } else { files as Arc<dyn UserFiles> }
            });
            let (le, lt) = (listener.clone(), listener.clone());
            let made = Made {
                files,
                additions: start.additions.clone().map(|a| additions(a, &listener)),
                learn_clock: learn_clock.clone(),
                clock: clock.clone(),
                on_error,
                start: start_parts,
                emoji_shows: Box::new(move |t| le.shows(t.to_string(), true)),
                text_shows: Box::new(move |t| lt.shows(t.to_string(), false)),
                reads_ahead: start.reads_ahead,
            };
            Ok(Unbuilt { files: mapped, pinyin, made, time: start.time, held: Vec::new() })
        }));
        let mut panics = 0;
        let (unbuilt, failed) = match made {
            Ok(Ok(u)) => (Some(u), None),
            Ok(Err(e)) => (None, Some(e)),
            Err(payload) => {
                let (message, trace) = caught(&*payload);
                panics = 1;
                listener.log(3, format!("the engine panicked opening: {trace}"));
                (None, Some(EngineError::Panic { reason: message }))
            }
        };
        let engine = RustEngine {
            inner: ThreadBound::new(Inner {
                door: Door::new(None),
                clock,
                failed: RefCell::new(failed),
                unbuilt: RefCell::new(unbuilt),
                building: Cell::new(false),
                voice_chars: RefCell::new(None),
            }),
            listener,
            learn_clock,
            tells,
            bg,
            learn,
            warm,
            panics: AtomicU32::new(panics),
            broken: AtomicBool::new(panics > 0),
            kernel: kernel.kind(),
            stats: DoorCounts::default(),
        };
        if let Ok(inner) = engine.inner.get() {
            engine.at(inner, &start.time);
        }
        engine.tells.deliver();
        Arc::new(engine)
    }

    pub fn on_event(
        &self,
        time: Time,
        im: String,
        event: i32,
        arg: i32,
        learning: bool,
        payload: Option<RsAction>,
    ) -> Result<RsSnapshot, EngineError> {
        self.call(Some(&time), |e, _| {
            let payload: Option<Action> = payload.map(Into::into);
            e.make(&im)?;
            Ok(e.on_event(&im, event, arg, learning, payload.as_ref()).into())
        })?
    }

    pub fn candidates(&self, im: String, from: i32, count: i32) -> Result<Vec<RsChoice>, EngineError> {
        self.call(None, |e, _| e.candidates(&im, from, count).into_iter().map(Into::into).collect())
    }

    /// `Offer`s as their bits (FORGET 1, PIN 2, UNPIN 4, BLOCK 8, DELETE_PHRASE 16, DELETE_COMMON_WORD 32, DEMOTE 64,
    /// UNDEMOTE 128).
    pub fn offers(&self, im: String, index: i32) -> Result<u32, EngineError> {
        self.call(None, |e, _| e.offers(&im, index).0)
    }

    pub fn set_settings(&self, settings: RsSettings) -> Result<(), EngineError> {
        self.settings(EngineSettings::from(&settings))
    }

    /// The listener's [shows](EngineListener::shows) answers otherwise from now on: what was asked is asked again.
    pub fn fonts_told(&self) -> Result<(), EngineError> {
        self.call(None, |e, _| e.fonts_told())
    }

    pub fn use_habits(&self) -> Result<bool, EngineError> {
        self.call(None, |e, _| e.use_habits())
    }

    pub fn set_use_habits(&self, time: Time, on: bool) -> Result<(), EngineError> {
        if self.held(|| Held::UseHabits(time, on))? {
            return Ok(());
        }
        self.call(Some(&time), |e, _| e.set_use_habits(on))
    }

    /// [op] in [im] (none: the settings); [shown] the host's text of the engine's, none as it is; [act] none: the
    /// engine presses the candidate itself; given, the engine is lent to the doors it calls back.
    pub fn learning(
        &self,
        time: Time,
        im: Option<String>,
        op: RsLearningOp,
        shown: Option<Arc<dyn TextShown>>,
        act: Option<Arc<dyn CandidateAct>>,
    ) -> Result<RsLearningResult, EngineError> {
        if let (None, RsLearningOp::Backup { op: RsBackupOp::SetAuto { on } }) = (&im, &op) {
            // what the engine answers it: a backup op that cannot fail
            if self.held(|| Held::AutoBackup(time, *on))? {
                return Ok(LearningResult::Backup(BackupResult::default()).into());
            }
        }
        self.call(Some(&time), |e, door| learning_in(e, door, im.as_deref(), op, &shown, &act))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn context(
        &self,
        time: Time,
        im: String,
        before: Utf16,
        learning: bool,
        cleared: bool,
        started: bool,
        after: Option<Utf16>,
        selected: bool,
        said: bool,
    ) -> Result<bool, EngineError> {
        self.call(Some(&time), |e, _| {
            let mut c = youmo_engine::session::Context::of(before.0);
            c.cleared = cleared;
            c.started = started;
            c.after = after.map(|a| a.0);
            c.selected = selected;
            c.said = said;
            e.context(&im, &c, learning)
        })
    }

    /// The input method's session made, or why its data does not open.
    pub fn make(&self, time: Time, im: String) -> Result<(), EngineError> {
        self.call(Some(&time), |e, _| e.make(&im).map_err(Into::into))?
    }

    /// [ink] an `Ink` action.
    pub fn ink(&self, time: Time, ink: RsAction, shown: bool, im: String) -> Result<(), EngineError> {
        self.call(Some(&time), |e, _| {
            let ink: Action = ink.into();
            e.make(&im)?;
            e.ink(&ink, shown, &im);
            Ok(())
        })?
    }

    pub fn ink_sent(&self, time: Time, ink: RsAction, im: String) -> Result<(), EngineError> {
        self.call(Some(&time), |e, _| e.ink_sent(&ink.into(), &im))
    }

    pub fn ink_ended(&self) -> Result<i32, EngineError> {
        self.call(None, |e, _| e.ink_ended())
    }

    /// The glide's `Glide` action, read; none for none.
    pub fn glide(&self, time: Time, im: String, glide: RsGlidePath) -> Result<Option<RsAction>, EngineError> {
        self.call(Some(&time), |e, _| {
            let g = glide.into();
            e.make(&im)?;
            Ok(e.glide(&im, &g).map(Into::into))
        })?
    }

    pub fn table_keyboard(&self, im: String) -> Result<Option<RsTableKeyboard>, EngineError> {
        self.call(None, |e, _| e.table_keyboard(&im).map(Into::into))
    }

    pub fn table_keys(&self, im: String) -> Result<Vec<u16>, EngineError> {
        self.call(None, |e, _| e.table_keys(&im).into_iter().collect())
    }

    pub fn withheld(&self, text: Utf16) -> Result<bool, EngineError> {
        self.call(None, |e, _| e.withheld(&text.0))
    }

    /// [Self::withheld] of each text, in one call: a page's forms (繁體) asked at once.
    pub fn withheld_of(&self, texts: Vec<Utf16>) -> Result<Vec<bool>, EngineError> {
        self.call(None, |e, _| texts.iter().map(|t| e.withheld(&t.0)).collect())
    }

    /// Of [kind]; none: added, learned and blocked (`userWords()`).
    pub fn user_words(&self, kind: Option<RsUserWordKind>) -> Result<Vec<RsUserWord>, EngineError> {
        self.call(None, |e, _| {
            let words = match kind {
                Some(k) => e.user_words(k.into()),
                None => e.all_user_words(),
            };
            words.into_iter().map(Into::into).collect()
        })
    }

    pub fn user_word_counts(&self) -> Result<Vec<RsWordCount>, EngineError> {
        self.call(None, |e, _| {
            let mut v: Vec<RsWordCount> = e
                .user_word_counts()
                .into_iter()
                .map(|(k, n)| RsWordCount { kind: k.into(), count: n as u64 })
                .collect();
            v.sort_by_key(|c| c.kind as u8);
            v
        })
    }

    pub fn same_codes(&self, texts: Vec<Utf16>, ims: Vec<String>) -> Result<Vec<RsSameCodes>, EngineError> {
        self.call(None, |e, _| {
            let ims: Vec<&str> = ims.iter().map(String::as_str).collect();
            Ok(e.same_codes(&text::units(texts), &ims)?
                .into_iter()
                .map(|(text, codes)| RsSameCodes {
                    text: text.into(),
                    codes: codes.into_iter().map(|(im, code)| RsSameCode { im, code: code.into() }).collect(),
                })
                .collect())
        })?
    }

    pub fn add_word(&self, time: Time, text: String, pinyin: String) -> Result<bool, EngineError> {
        self.call(Some(&time), |e, _| e.add_word(&text, &pinyin))
    }

    pub fn block_word(&self, time: Time, text: String, pinyin: String) -> Result<bool, EngineError> {
        self.call(Some(&time), |e, _| e.block_word(&text, &pinyin))
    }

    pub fn remove_words(&self, time: Time, words: Vec<RsUserWord>) -> Result<(), EngineError> {
        self.call(Some(&time), |e, _| e.remove_words(&convert::user_words(words)))
    }

    pub fn pinyin_of(&self, text: Utf16) -> Result<Option<Utf16>, EngineError> {
        self.call(None, |e, _| e.pinyin_of(&text.0).map(Into::into))
    }

    pub fn pinyins_of(&self, texts: Vec<Utf16>) -> Result<Vec<RsTextOf>, EngineError> {
        self.call(None, |e, _| {
            let mut v: Vec<RsTextOf> = e
                .pinyins_of(&text::units(texts))
                .into_iter()
                .map(|(text, p)| RsTextOf { text: text.into(), value: p.map(Into::into) })
                .collect();
            v.sort_by(|a, b| a.text.0.cmp(&b.text.0));
            v
        })
    }

    pub fn char_syllables(&self) -> Result<Vec<RsCharSyllables>, EngineError> {
        self.call(None, |e, _| {
            let mut v: Vec<RsCharSyllables> =
                e.char_syllables().into_iter().map(|(char, syllables)| RsCharSyllables { char, syllables }).collect();
            v.sort_by_key(|c| c.char);
            v
        })
    }

    pub fn card(
        &self,
        im: String,
        index: i32,
        text: String,
        paged: bool,
        shown: Option<Arc<dyn TextShown>>,
    ) -> Result<Option<RsCandidateCard>, EngineError> {
        Ok(self.candidate_card(&im, index, &text, paged, shown)?.map(Into::into))
    }

    pub fn char_card_of(
        &self,
        char: String,
        reading: Option<RsCardReading>,
    ) -> Result<Option<RsCharCard>, EngineError> {
        Ok(self.character_card(&char, reading.map(Into::into))?.map(Into::into))
    }

    pub fn word_boundaries(&self, texts: Vec<Utf16>) -> Result<Vec<RsBoundaries>, EngineError> {
        self.call(None, |e, _| {
            let mut v: Vec<RsBoundaries> = e
                .word_boundaries(&text::units(texts))
                .into_iter()
                .map(|(text, ends)| RsBoundaries {
                    text: text.into(),
                    ends: ends.into_iter().map(|i| i as u32).collect(),
                })
                .collect();
            v.sort_by(|a, b| a.text.0.cmp(&b.text.0));
            v
        })
    }

    pub fn log_probs(&self, texts: Vec<Utf16>) -> Result<Vec<f32>, EngineError> {
        self.call(None, |e, _| e.log_probs(&text::units(texts)))
    }

    pub fn voice_homophones(&self, words: Vec<RsUserWord>) -> Result<RsHomophones, EngineError> {
        self.call(None, |e, _| (&e.voice_homophones(&convert::user_words(words))).into())
    }

    /// Each character's readings as voice's homophones pack them, copied once per engine for [RsHomophones]' users.
    pub fn voice_chars(&self) -> Result<Vec<RsCharSyllables>, EngineError> {
        let table = self.chars()?;
        let mut v: Vec<RsCharSyllables> =
            table.iter().map(|(&c, r)| RsCharSyllables { char: u32::from(c), syllables: r.clone() }).collect();
        v.sort_by_key(|c| c.char);
        Ok(v)
    }

    pub fn voice_pick(
        &self,
        homophones: RsHomophones,
        text: Utf16,
        before: Utf16,
        blocked: Vec<Utf16>,
    ) -> Result<Utf16, EngineError> {
        let chars = self.chars()?;
        self.call(None, |e, _| {
            let h = convert::homophones(homophones, Some(chars));
            e.voice_pick(&h, &text.0, &before.0, &text::units(blocked)).into()
        })
    }

    /// [homophones] converted once for a voice session's picks ([Self::voice_pick_in]); a value that does not
    /// convert answers a panic, counted.
    pub fn voice_set(&self, homophones: RsHomophones) -> Result<Arc<RsVoiceSet>, EngineError> {
        let chars = self.chars()?;
        self.call(None, |_, _| Arc::new(RsVoiceSet(convert::homophones(homophones, Some(chars)))))
    }

    /// [Self::voice_pick] over a session's [set].
    pub fn voice_pick_in(
        &self,
        set: Arc<RsVoiceSet>,
        text: Utf16,
        before: Utf16,
        blocked: Vec<Utf16>,
    ) -> Result<Utf16, EngineError> {
        self.call(None, |e, _| e.voice_pick(&set.0, &text.0, &before.0, &text::units(blocked)).into())
    }

    pub fn voice_stretches(&self, texts: Vec<Utf16>) -> Result<(), EngineError> {
        self.call(None, |e, _| e.voice_stretches(&text::units(texts)))
    }

    pub fn voice_alike(&self, text: Utf16) -> Result<Vec<Utf16>, EngineError> {
        self.call(None, |e, _| text::texts(e.voice_alike(&text.0)))
    }

    pub fn voice_said(&self, time: Time, text: Utf16, before: Option<Utf16>, hinted: bool) -> Result<(), EngineError> {
        self.call(Some(&time), |e, _| e.voice_said(&text.0, before.as_ref().map(|b| b.0.as_slice()), hinted))
    }

    pub fn voice_put_in(&self, time: Time, text: Utf16) -> Result<RsReply, EngineError> {
        self.call(Some(&time), |e, _| e.voice_put_in(&text.0).into())
    }

    pub fn voice_confirm(
        &self,
        time: Time,
        before: Option<Utf16>,
        after: Option<Utf16>,
    ) -> Result<Option<RsAsk>, EngineError> {
        self.call(Some(&time), |e, _| {
            e.voice_confirm(before.as_ref().map(|b| b.0.as_slice()), after.as_ref().map(|a| a.0.as_slice()))
                .map(Into::into)
        })
    }

    pub fn voice_edits_end(&self) -> Result<(), EngineError> {
        self.call(None, |e, _| e.voice_edits_end())
    }

    pub fn voice_remember(&self, time: Time, ask: RsAsk) -> Result<bool, EngineError> {
        self.call(Some(&time), |e, _| e.voice_remember(&ask.into()))
    }

    pub fn voice_forget(&self, time: Time, ask: RsAsk) -> Result<(), EngineError> {
        self.call(Some(&time), |e, _| e.voice_forget(&ask.into()))
    }

    /// Whether 生僻字屏蔽 holds nothing back till the next reload or settings: [rare_held] then answers none.
    pub fn rare_holds_none(&self) -> Result<bool, EngineError> {
        self.call(None, |e, _| e.rare_holds_none())
    }

    /// Of [texts], those 生僻字屏蔽 holds back (`rareHeld`; its cache by the list's identity is the app's).
    pub fn rare_held(&self, texts: Vec<Utf16>) -> Result<Vec<Utf16>, EngineError> {
        self.call(None, |e, _| text::texts(e.rare_held(&text::units(texts))))
    }

    pub fn rare_grid(&self) -> Result<Option<RsRareGrid>, EngineError> {
        self.call(None, |e, _| e.rare_grid().map(Into::into))
    }

    pub fn english_words(&self) -> Result<Vec<RsUserWord>, EngineError> {
        self.call(None, |e, _| e.english_words().into_iter().map(Into::into).collect())
    }

    pub fn add_english_word(&self, time: Time, text: Utf16) -> Result<bool, EngineError> {
        self.call(Some(&time), |e, _| e.add_english_word(&text.0))
    }

    pub fn import_words(&self, time: Time, lines: Vec<String>, file: String) -> Result<RsImported, EngineError> {
        self.call(Some(&time), |e, _| e.import_words(&lines, &file).into())
    }

    pub fn import_batches(&self) -> Result<Vec<RsImportBatch>, EngineError> {
        self.call(None, |e, _| e.import_batches().into_iter().map(Into::into).collect())
    }

    pub fn drop_import(&self, time: Time, batch: i32) -> Result<Option<u64>, EngineError> {
        self.call(Some(&time), |e, _| e.drop_import(batch).map(|n| n as u64))
    }

    pub fn restore_import(&self, time: Time, batch: i32) -> Result<bool, EngineError> {
        self.call(Some(&time), |e, _| e.restore_import(batch))
    }

    /// `importedWords`: none for [batch] is every batch's.
    pub fn imported_words(&self, batch: Option<i32>) -> Result<Vec<RsImportWord>, EngineError> {
        self.call(None, |e, _| e.imported_words(batch).into_iter().map(Into::into).collect())
    }

    pub fn restore_english_correction(&self, time: Time, texts: Vec<Utf16>) -> Result<(), EngineError> {
        self.call(Some(&time), |e, _| e.restore_english_correction(&text::units(texts)))
    }

    /// The additions read again (`reload`): none keeps no additions.
    pub fn reload(&self, time: Time, additions: Option<RsAdditions>) -> Result<(), EngineError> {
        self.call(Some(&time), |e, _| {
            e.reload(additions.map(|a| self::additions(a, &self.listener)).unwrap_or_default())
        })
    }

    /// Reads ahead a commit's context for up to [budget_micros]: true while more is left.
    pub fn read_ahead(&self, budget_micros: u64) -> Result<bool, EngineError> {
        // a budget past what the clock holds is no limit
        let until = Instant::now().checked_add(Duration::from_micros(budget_micros));
        self.call(None, |e, _| e.read_ahead(&mut || until.is_some_and(|u| Instant::now() >= u)))
    }

    /// Makes one piece of what the first keys would otherwise make (the word index, 笔画's order, English's keys),
    /// as Kotlin's engine warms them up after its start: true while more is left.
    pub fn warm_up(&self) -> Result<bool, EngineError> {
        // the engine's making is a piece of its own
        let unbuilt = self.inner.get()?.unbuilt.borrow().is_some();
        self.call(None, |e, _| unbuilt || e.warm_up())
    }

    /// Closes the engine (`close`): its files let go, no more background work taken; [await_writes] waits for what
    /// runs. Every door answers Closed after, an engine whose data did not open too. Called back from inside a door,
    /// Reentry, nothing closed.
    pub fn close_engine(&self) -> Result<(), EngineError> {
        let inner = self.inner.get()?;
        if inner.door.depth() != 0 || inner.building.get() {
            return Err(EngineError::Reentry);
        }
        // one never made has nothing to close: its data's reading, if still on, ends by itself; one that did not
        // open, nothing either (why it did not was answered and counted already)
        let unbuilt = inner.unbuilt.borrow_mut().take();
        let failed = inner.failed.borrow().is_some();
        let closed = if unbuilt.is_some() || failed { Ok(()) } else { self.call(None, |e, _| e.close()) };
        *inner.failed.borrow_mut() = Some(EngineError::Closed);
        if let Some(w) = &self.warm {
            let _ = w.close(Duration::ZERO);
        }
        for b in [&self.learn, &self.bg].into_iter().flatten() {
            let _ = b.queued.close(Duration::ZERO);
        }
        inner.door.cell.borrow_mut().take();
        inner.voice_chars.borrow_mut().take();
        match closed {
            Err(EngineError::Closed) => Ok(()),
            other => other,
        }
    }

    /// After [close]: waits up to [timeout_ms] for this engine's writes still running (what was learned,
    /// compactions, backups); false if they outlast it.
    pub fn await_writes(&self, timeout_ms: u64) -> bool {
        let until = Instant::now() + Duration::from_millis(timeout_ms);
        [&self.learn, &self.bg].into_iter().flatten().all(|b| b.close(until.saturating_duration_since(Instant::now())))
    }

    /// The doors called so far, those called back from inside an act included, and the time spent inside the
    /// outermost ones. Not a door: read on any thread, counting nothing itself.
    pub fn door_stats(&self) -> RsDoorStats {
        RsDoorStats {
            calls: self.stats.calls.load(Ordering::Relaxed),
            core_nanos: self.stats.core_nanos.load(Ordering::Relaxed),
        }
    }

    /// Work queued or running on the engine's own threads, zero when idle (UAT's idle signal).
    pub fn busy(&self) -> u64 {
        [&self.bg, &self.learn, &self.warm].iter().filter_map(|b| b.as_ref()).map(|b| b.busy() as u64).sum()
    }

    /// Panics caught at the doors and on the engine's threads.
    pub fn panics(&self) -> u32 {
        self.panics.load(Ordering::SeqCst)
            + [&self.bg, &self.learn, &self.warm]
                .iter()
                .filter_map(|b| b.as_ref())
                .map(|b| b.panics() as u32)
                .sum::<u32>()
    }

    /// Whether it panicked opening: every door fails after, so the host makes another. Read on any thread.
    pub fn broken(&self) -> bool {
        self.broken.load(Ordering::SeqCst)
    }

    /// The sentence model's kernel in use, by its name ([RsStart::kernel]).
    pub fn kernel(&self) -> String {
        self.kernel.name().to_string()
    }

    /// The files mapped so far, by name: pinyin's and the others opened at the start that were there, then the blobs
    /// read since (emoji, 拆字, a table's...): the app's self-check.
    pub fn mapped(&self) -> Result<Vec<String>, EngineError> {
        let inner = self.inner.get()?;
        if let Some(u) = inner.unbuilt.borrow().as_ref() {
            return Ok(u.files.names());
        }
        let cell = inner.door.cell.try_borrow().map_err(|_| EngineError::Reentry)?;
        Ok(cell.as_ref().map(|l3| l3.mapped().names()).unwrap_or_default())
    }
}

impl RustEngine {
    /// [RustEngine::context] of a field that shows nothing of [before] now: it ranks. Nothing is learned after it unless
    /// the user [typed] it there.
    pub fn context_unseen(
        &self,
        time: Time,
        im: String,
        before: Utf16,
        learning: bool,
        typed: bool,
    ) -> Result<bool, EngineError> {
        self.call(Some(&time), |e, _| {
            let mut c = youmo_engine::session::Context::of(before.0);
            c.cleared = true;
            if !typed {
                c.read_to = c.before.len();
            }
            e.context(&im, &c, learning)
        })
    }

    /// One timing of the sentence models on this machine ([owner::Mapped::time_models]); None without them, or before the
    /// engine's data was read.
    pub fn time_models(&self) -> Result<Option<Duration>, EngineError> {
        let inner = self.inner.get()?;
        let cell = inner.door.cell.try_borrow().map_err(|_| EngineError::Reentry)?;
        Ok(cell.as_ref().and_then(|l3| l3.mapped().time_models()))
    }
}

// dropped without closeEngine (the handle collected): the engine's threads told to end once their work is done
impl Drop for RustEngine {
    fn drop(&mut self) {
        for b in [&self.bg, &self.learn, &self.warm].into_iter().flatten() {
            let _ = b.queued.close(Duration::ZERO);
        }
    }
}

/// For the shells in Rust alone: Kotlin's word page undoes with [RsLearningOp::Undo].
impl RustEngine {
    /// `LearningOp.RemoveWords`; the text [put_back](Self::put_back) undoes it by, None where the disk refused it.
    pub fn remove_kept(&self, time: &Time, words: Vec<RsUserWord>) -> Result<Option<String>, EngineError> {
        self.call(Some(time), |e, _| e.remove_kept(&convert::user_words(words)).map(|r| r.text()))
    }

    /// The core's `undo_holds`.
    pub fn undo_holds(&self, time: &Time, token: i64) -> Result<bool, EngineError> {
        self.call(Some(time), |e, _| e.undo_holds(token))
    }

    /// The core's `forget_english_kept`, its undo as [remove_kept](Self::remove_kept)'s.
    pub fn forget_english_kept(&self, time: &Time, texts: Vec<Utf16>) -> Result<Option<String>, EngineError> {
        self.call(Some(time), |e, _| e.forget_english_kept(&text::units(texts)).map(|r| r.text()))
    }

    /// The core's `edit_word`.
    pub fn edit_word(&self, time: &Time, old: Vec<RsUserWord>, text: &str, pinyin: &str) -> Result<bool, EngineError> {
        self.call(Some(time), |e, _| e.edit_word(&convert::user_words(old), text, pinyin))
    }

    /// The core's `put_back_within`; [TakenBack::Gone] for an [undo] that does not read.
    pub fn put_back(&self, time: &Time, undo: &str, most: usize) -> Result<TakenBack, EngineError> {
        let Some(removal) = Removal::of(undo) else { return Ok(TakenBack::Gone) };
        self.call(Some(time), |e, _| e.put_back_within(&removal, most))
    }
}

impl RustEngine {
    /// The core's `purge_import`, for the typist: Android offers [drop_import](Self::drop_import)'s 撤销 instead.
    pub fn purge_import(&self, time: Time, batch: i32) -> Result<bool, EngineError> {
        self.call(Some(&time), |e, _| e.purge_import(batch))
    }

    /// The core's `dropped_import`: the text [put_back](Self::put_back) takes to undo it.
    pub fn dropped_import(&self, batch: i32) -> Result<Option<String>, EngineError> {
        self.call(None, |e, _| e.dropped_import(batch).map(|r| r.text()))
    }

    /// [rare_grid](Self::rare_grid) as the core has it, for Rust over this crate (the typist).
    pub fn rare_cells(&self) -> Result<Option<youmo_engine::user::RareGrid>, EngineError> {
        self.call(None, |e, _| e.rare_grid())
    }

    // a panic caught outside the doors' own catch (the JNI door reading its arguments): counted and logged as theirs
    fn panicked_outside(&self, trace: &str) {
        self.panics.fetch_add(1, Ordering::SeqCst);
        self.listener.log(3, format!("the engine panicked at its JNI door: {trace}"));
    }

    fn chars(&self) -> Result<Arc<youmo_engine::voice::homophones::CharTable>, EngineError> {
        let inner = self.inner.get()?;
        if let Some(c) = inner.voice_chars.borrow().as_ref() {
            return Ok(c.clone());
        }
        let table = self.call(None, |e, _| e.lexicon().borrow().assets().voice_chars())?;
        Ok(inner.voice_chars.borrow_mut().get_or_insert(table).clone())
    }
}

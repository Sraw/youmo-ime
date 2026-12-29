//! Handwriting on the keys: the pad, its reads and the keys typed beside them (youmo-board's `InkPad` and `InkKeys`) on
//! the keyboard's thread, the recognizer on one of its own by `LoadingReader`'s rules (the app's
//! `HandwritingRecognition`), through libyoumo_ink.so (harmony/ink/ink.h).

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::os::fd::AsRawFd;
use std::os::unix::fs::FileExt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, OnceLock, Weak};

use youmo_board::handwriting::{FINISH_MS, InkPad, Stroke, Writes};
use youmo_board::ink_keys::{InkAction, InkKeys, Step};
use youmo_engine::handwriting::InkReading;
use youmo_engine::handwriting::recognizer::{CHARACTERS, InkNets, InkRecognizer};
use youmo_engine::runtime::im;
use youmo_pack::DataSource;
use youmo_typist::opener::Stamp;
use youmo_typist::typist::{Level, Reply, Typist, to_sink};

/// A text pack's recognizer, loaded; made, used and dropped on the recognizer's thread.
pub trait Recognizer {
    fn read(&mut self, strokes: &[Stroke]) -> Result<InkReading, String>;
}

type Load = Arc<dyn Fn(&DataSource) -> Result<Box<dyn Recognizer>, String> + Send + Sync>;
type Pack = Option<(Stamp, Arc<DataSource>)>;
type Notify = Arc<dyn Fn() + Send + Sync>;

enum Ask {
    Pack(Pack),
    Load,
    Read(Vec<Stroke>),
}

enum Said {
    /// This pack's recognizer cannot load.
    Broken(Stamp),
    /// A read's end.
    Read(Option<InkReading>),
}

/// Loaded at its first load and kept. What cannot load is not tried again at every stroke, till another pack comes;
/// without a pack it is neither loaded nor given up.
struct Reader {
    load: Load,
    pack: Pack,
    recognizer: Option<Box<dyn Recognizer>>,
    broken: Option<Stamp>,
}

// a panic as a failure: the keys would wait for good on a read whose end is never said
fn caught<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| Err("a panic".to_string()))
}

impl Reader {
    fn pack(&mut self, pack: Pack) {
        if self.pack.as_ref().map(|p| p.0) != pack.as_ref().map(|p| p.0) {
            // what was loaded maps the old one's file
            self.recognizer = None;
        }
        self.pack = pack;
    }

    /// The pack now found broken, for the user to be told once.
    fn load(&mut self) -> Option<Stamp> {
        let (stamp, data) = self.pack.as_ref()?;
        if self.recognizer.is_some() || self.broken == Some(*stamp) {
            return None;
        }
        match caught(|| (self.load)(data)) {
            Ok(r) => {
                self.recognizer = Some(r);
                None
            }
            Err(e) => {
                to_sink(Level::Error, "handwriting cannot load: not tried again till another text pack", &e);
                self.broken = Some(*stamp);
                self.broken
            }
        }
    }

    fn read(&mut self, strokes: &[Stroke]) -> Option<InkReading> {
        let recognizer = self.recognizer.as_mut()?;
        // this read's failure alone, the next one run
        caught(|| recognizer.read(strokes)).inspect_err(|e| to_sink(Level::Warn, "handwriting not read", e)).ok()
    }

    // till the keyboard lets go of it, what it asked for before that then left
    fn run(mut self, asks: &Receiver<Ask>, kept: &Weak<()>, say: impl Fn(Said)) {
        for ask in asks.iter().take_while(|_| kept.strong_count() > 0) {
            match ask {
                Ask::Pack(pack) => self.pack(pack),
                Ask::Load => self.load().into_iter().for_each(|s| say(Said::Broken(s))),
                Ask::Read(strokes) => {
                    self.load().into_iter().for_each(|s| say(Said::Broken(s)));
                    say(Said::Read(self.read(&strokes)));
                }
            }
        }
    }
}

struct Thread {
    _kept: Arc<()>,
    asks: Sender<Ask>,
    says: Receiver<Said>,
}

impl Thread {
    fn start(load: Load, notify: Notify) -> std::io::Result<Thread> {
        let (asks, asked) = channel();
        let (said, says) = channel();
        let kept = Arc::new(());
        let keeps = Arc::downgrade(&kept);
        std::thread::Builder::new().name("handwriting".to_string()).spawn(move || {
            let reader = Reader { load, pack: None, recognizer: None, broken: None };
            reader.run(&asked, &keeps, |s| {
                // no one left to hear it: the keyboard is gone
                if said.send(s).is_ok() {
                    notify();
                }
            });
        })?;
        Ok(Thread { _kept: kept, asks, says })
    }
}

/// What the keyboard is to do next ([Handwriting::turn]).
#[derive(Debug, PartialEq, Eq)]
pub enum Turn {
    /// [Handwriting::deliver], the reply then applied as a key's.
    Reading,
    /// A key held ([Handwriting::press]) to do now.
    Key(u32),
    /// The text pack's recognizer cannot load: the user told, 手写 turned off. Once a pack, and again at each
    /// [Handwriting::warm_up] of it.
    Unloadable,
}

/// On the keyboard's thread. After [Handwriting::up], [Handwriting::press], [Handwriting::took] and each notice the
/// keyboard does [Handwriting::turn]'s steps till there is none, never from within a step.
/// Nothing is loaded, nor its thread started, before [Handwriting::warm_up] or the first stroke's read.
pub struct Handwriting {
    pad: InkPad,
    keys: InkKeys<u32>,
    pause: i64,
    // None once closed
    start: Option<(Load, Notify)>,
    thread: Option<Thread>,
    pack: Pack,
    broken: Option<Stamp>,
    // 手写 turned on over a recognizer given up before
    tell: bool,
    // the input method heard last: what is being read is for it
    method: String,
    // the reading of the step being done
    given: Option<(InkReading, i32)>,
    // the last the engine was told
    told: Option<(InkReading, i32)>,
}

impl Handwriting {
    /// [notify], on either thread: there may be a [Handwriting::turn], asked for once the keyboard is done with what it
    /// is doing.
    pub fn new(
        load: impl Fn(&DataSource) -> Result<Box<dyn Recognizer>, String> + Send + Sync + 'static,
        notify: impl Fn() + Send + Sync + 'static,
    ) -> Handwriting {
        let pad = InkPad::default();
        Handwriting {
            keys: InkKeys::new(&pad),
            pad,
            pause: FINISH_MS,
            start: Some((Arc::new(load), Arc::new(notify))),
            thread: None,
            pack: None,
            broken: None,
            tell: false,
            method: String::new(),
            given: None,
            told: None,
        }
    }

    /// The engine was opened, or is gone (None): what was written was for the one before.
    pub fn engine(&mut self, typist: Option<&Typist>) {
        self.restart();
        self.keys.ended = -1;
        self.method = typist.map(Typist::method).unwrap_or_default().to_string();
        self.pack = typist.and_then(|t| {
            let data = t.data().inspect_err(|e| to_sink(Level::Error, "handwriting: the text pack", &e.to_string()));
            data.ok().map(|(stamp, data)| (stamp, Arc::new(data)))
        });
        self.keys.loadable = self.loadable();
        if self.thread.is_some() {
            self.ask(Ask::Pack(self.pack.clone()));
        }
    }

    fn notice(&self) {
        if let Some((_, notify)) = &self.start {
            notify();
        }
    }

    fn switched(&mut self, typist: &Typist) -> bool {
        let was = std::mem::replace(&mut self.method, typist.method().to_string());
        was != self.method
    }

    // what waits for a run was not for another input method; but behind the key that switched to it, in its turn, it was
    fn heard(&mut self, typist: &Typist) {
        if self.switched(typist) && self.keys.busy() && !self.keys.doing() {
            self.restart();
        }
    }

    // false where no recognizer hears it
    fn ask(&mut self, ask: Ask) -> bool {
        if self.thread.is_none() {
            let Some((load, notify)) = &self.start else { return false };
            match Thread::start(load.clone(), notify.clone()) {
                Ok(t) => {
                    let _ = t.asks.send(Ask::Pack(self.pack.clone()));
                    self.thread = Some(t);
                }
                Err(e) => to_sink(Level::Error, "no handwriting thread", &e.to_string()),
            }
        }
        self.thread.as_ref().is_some_and(|t| t.asks.send(ask).is_ok())
    }

    /// False once the pack's recognizer could not load, till another text pack comes.
    pub fn loadable(&self) -> bool {
        self.start.is_some() && self.pack.as_ref().is_none_or(|p| self.broken != Some(p.0))
    }

    /// 手写 turned on, or the keyboard shown or an engine opened with it on: the first stroke does not wait for the
    /// models. Given up before, they are not tried again but the user told why 手写 goes off.
    pub fn warm_up(&mut self) {
        if self.loadable() {
            self.ask(Ask::Load);
        } else if self.start.is_some() {
            self.tell = true;
            self.notice();
        }
    }

    /// Whether the letters are written on now; [writes]'s `recognizer_loadable` is this one's.
    pub fn writes(&self, writes: Writes) -> bool {
        Writes { recognizer_loadable: self.loadable(), ..writes }.on()
    }

    /// The pen up for [ms] ends a character; from the next stroke on.
    pub fn set_pause(&mut self, ms: i64) {
        self.pause = ms.max(1);
    }

    pub fn down(&mut self, typist: Option<&Typist>, x: f32, y: f32) {
        self.beside(typist);
        self.pad.finish_off();
        self.pad.down(x, y);
    }

    pub fn moved(&mut self, x: f32, y: f32) {
        self.pad.moved(x, y);
    }

    pub fn up(&mut self, now: i64) {
        if let Some(read) = self.pad.up(now) {
            self.keys.read(read);
        }
        self.finish_later(now);
    }

    /// The touch cancelled; the strokes before still end their piece.
    pub fn cancel(&mut self, now: i64) {
        self.pad.cancel();
        if !self.pad.finished().is_empty() {
            self.finish_later(now);
        }
    }

    fn finish_later(&mut self, now: i64) {
        self.pad.set_finish_ms(self.pause);
        self.pad.finish_later(now);
    }

    /// When [Handwriting::tick] is due, `i64::MAX` for never.
    pub fn wake_at(&self) -> i64 {
        self.pad.wake_at()
    }

    /// The strokes of the character that ended by the pen's pause, to fade.
    pub fn tick(&mut self, now: i64) -> Option<Vec<Stroke>> {
        self.pad.tick(now)
    }

    /// ⌫ would take a stroke back: a hold of it that begins now stops short of the field.
    pub fn written(&self) -> bool {
        !self.pad.finished().is_empty()
    }

    /// A stroke is under the pen or not read yet, or the pause after the last is still on.
    pub fn busy(&self) -> bool {
        self.pad.under_pen().is_some() || self.written() || self.keys.busy()
    }

    /// The strokes written, the one under the pen last.
    pub fn strokes(&self) -> Vec<Stroke> {
        self.pad.finished().iter().cloned().chain(self.pad.under_pen().map(Stroke::from)).collect()
    }

    /// The keys moved under the ink (a new width): what it read stays typed.
    pub fn wipe(&mut self) {
        self.pad.finish_off();
        self.pad.next();
    }

    /// Another field, or the keyboard hidden: the readings and the keys still to come were not for what follows.
    pub fn restart(&mut self) {
        self.keys.restart(&mut self.pad);
        self.given = None;
        self.told = None;
    }

    /// The same field's input restarting, before the engine's input ends, which puts in what it was told and ends the
    /// piece: the ink goes on as another piece ([InkKeys::go_on]), its reading taken back from the engine till
    /// [Handwriting::told_again]. The engine's answer to that.
    pub fn go_on(&mut self, typist: &mut Typist, learning: bool) -> Option<Reply> {
        let (was, now) = self.keys.go_on(&mut self.pad)?;
        if let Some((_, piece)) = self.given.as_mut().filter(|g| g.1 == was) {
            *piece = now;
        }
        self.told = self.told.take().filter(|t| t.1 == was).map(|(reading, _)| (reading, now));
        self.told.as_ref()?;
        tell(typist, was, InkReading::NONE, learning)
    }

    /// What [Handwriting::go_on] took back, told again once the field's input has started.
    pub fn told_again(&mut self, typist: &mut Typist, learning: bool) -> Option<Reply> {
        let (reading, piece) = self.told.clone().filter(|t| t.1 == self.pad.piece())?;
        tell(typist, piece, reading, learning)
    }

    // BaseKeyboard.listened's; a keyboard never written on has no read to wait for and no stroke to take back
    fn beside(&mut self, typist: Option<&Typist>) -> bool {
        typist.is_some_and(|t| {
            self.heard(t);
            im::writes_on_keys(t.method())
        })
    }

    /// Whether to do the key now; false: held, a [Turn::Key] later, or never after a [Handwriting::restart] or an input
    /// method switched to out of its turn. Held only where the input method writes on keys.
    pub fn press(&mut self, typist: Option<&Typist>, key: u32) -> bool {
        !self.beside(typist) || self.keys.press(key, &self.pad).is_some()
    }

    /// As a key is done, now or in its turn: true where the pad took it (⌫ a stroke), the engine then not told. A key
    /// done at once is the pad's only where the input method writes on keys; one held was pressed where it did.
    pub fn took(&mut self, typist: Option<&Typist>, action: InkAction, now: i64) -> bool {
        if !self.beside(typist) && !self.keys.doing() {
            return false;
        }
        let strokes = self.pad.finished().len();
        let took = self.keys.took(action, &mut self.pad, now);
        // the pause is set for a stroke taken back, as for one written: what else is timed goes on as it began
        if took && (1..strokes).contains(&self.pad.finished().len()) {
            self.finish_later(now);
        }
        took
    }

    pub fn turn(&mut self) -> Option<Turn> {
        let turn = self.next_turn();
        // a step that throws ends the keyboard's loop: what waits behind it is asked for again
        if turn.is_some() {
            self.notice();
        }
        turn
    }

    fn next_turn(&mut self) -> Option<Turn> {
        self.keys.done();
        if std::mem::take(&mut self.tell) && !self.loadable() {
            return Some(Turn::Unloadable);
        }
        loop {
            match self.thread.as_ref().map(|t| t.says.try_recv()) {
                Some(Ok(Said::Read(reading))) => self.keys.ran(reading),
                Some(Ok(Said::Broken(stamp))) => {
                    let was = self.loadable();
                    self.broken = Some(stamp);
                    self.keys.loadable = self.loadable();
                    // one found broken once another came is nothing to tell
                    if was && !self.keys.loadable {
                        return Some(Turn::Unloadable);
                    }
                    continue;
                }
                Some(Err(TryRecvError::Disconnected)) => {
                    self.thread = None;
                    self.keys.ran(None);
                }
                Some(Err(TryRecvError::Empty)) | None => {}
            }
            match self.keys.turn()? {
                Step::Run(strokes) => {
                    if !self.ask(Ask::Read(strokes)) {
                        self.thread = None;
                        self.keys.ran(None);
                    }
                }
                Step::Reading { reading, piece } => {
                    if self.given.replace((reading, piece)).is_some() {
                        to_sink(
                            Level::Warn,
                            "handwriting",
                            "a reading was never delivered: turn called within its step?",
                        );
                    }
                    return Some(Turn::Reading);
                }
                Step::Key(key) => return Some(Turn::Key(key)),
            }
        }
    }

    /// [Turn::Reading]'s, not delivered yet.
    #[cfg(feature = "replay")]
    pub fn given(&self) -> Option<&InkReading> {
        self.given.as_ref().map(|g| &g.0)
    }

    /// [Turn::Reading]'s to the engine; None where there is none any more, the input method writes on no keys or the
    /// engine failed (logged).
    pub fn deliver(&mut self, typist: &mut Typist, learning: bool) -> Option<Reply> {
        let (reading, piece) = self.given.take()?;
        // one no [Handwriting::followed] told of
        if self.switched(typist) {
            self.restart();
            return None;
        }
        self.told = Some((reading.clone(), piece));
        tell(typist, piece, reading, learning)
    }

    /// After each of the engine's answers, a switch of the input method among them: the strokes of the piece it ended,
    /// to fade.
    pub fn followed(&mut self, typist: &Typist) -> Option<Vec<Stroke>> {
        let written = self.pad.finished().to_vec();
        self.heard(typist);
        if im::writes_on_keys(typist.method()) {
            let latest = caught(|| typist.ink_ended());
            let latest = latest.inspect_err(|e| to_sink(Level::Error, "handwriting's end not heard", e)).ok()?;
            self.keys.ended = latest;
            if self.pad.ended(latest) {
                self.pad.finish_off();
            }
        }
        (!written.is_empty() && self.pad.finished().is_empty()).then_some(written)
    }

    /// The keyboard is gone: a run going ends by itself, heard by no one, and the models go with their thread.
    pub fn close(&mut self) {
        self.restart();
        self.start = None;
        self.thread = None;
        self.pack = None;
        self.keys.loadable = false;
        self.keys.ran(None);
    }
}

fn tell(typist: &mut Typist, piece: i32, reading: InkReading, learning: bool) -> Option<Reply> {
    let told = caught(|| typist.ink(piece, reading, learning));
    told.inspect_err(|e| to_sink(Level::Error, "handwriting not typed", e)).ok().flatten()
}

type OpenModel = unsafe extern "C" fn(c_int, u64, u64, *mut c_char, usize) -> *mut c_void;
type RunModel =
    unsafe extern "C" fn(*mut c_void, *const f32, *const i64, usize, *mut f32, usize, *mut c_char, usize) -> c_int;
type CloseModel = unsafe extern "C" fn(*mut c_void);

unsafe extern "C" {
    fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
}
const RTLD_NOW: c_int = 2;

/// libyoumo_ink.so; never unloaded, onnxruntime's threads and statics being its own.
pub struct Library {
    open: OpenModel,
    run: RunModel,
    close: CloseModel,
}

fn said(why: &[c_char]) -> String {
    // SAFETY: [why] began as zeros and the library ends what it writes there with a NUL
    unsafe { CStr::from_ptr(why.as_ptr()) }.to_string_lossy().into_owned()
}

impl Library {
    pub fn load(name: &str) -> Result<Library, String> {
        let path = CString::new(name).map_err(|e| e.to_string())?;
        // SAFETY: NUL-terminated names; the symbols are ink.h's, of these types
        unsafe {
            let lib = dlopen(path.as_ptr(), RTLD_NOW);
            if lib.is_null() {
                let why = dlerror();
                let why = if why.is_null() { "".into() } else { CStr::from_ptr(why).to_string_lossy() };
                return Err(format!("{name}: {why}"));
            }
            let symbol = |of: &CStr| match dlsym(lib, of.as_ptr()) {
                p if p.is_null() => Err(format!("{name}: no {of:?}")),
                p => Ok(p),
            };
            Ok(Library {
                open: std::mem::transmute::<*mut c_void, OpenModel>(symbol(c"youmo_ink_open")?),
                run: std::mem::transmute::<*mut c_void, RunModel>(symbol(c"youmo_ink_run")?),
                close: std::mem::transmute::<*mut c_void, CloseModel>(symbol(c"youmo_ink_close")?),
            })
        }
    }

    /// The HAP's own, loaded once; a failure is not kept, another text pack tries again.
    fn shared() -> Result<&'static Library, String> {
        static LIBRARY: OnceLock<Library> = OnceLock::new();
        if let Some(l) = LIBRARY.get() {
            return Ok(l);
        }
        let l = Library::load("libyoumo_ink.so")?;
        Ok(LIBRARY.get_or_init(|| l))
    }
}

struct Model<'l> {
    library: &'l Library,
    model: *mut c_void,
}

impl Drop for Model<'_> {
    fn drop(&mut self) {
        // SAFETY: opened by this library, closed here alone, on the thread that runs it
        unsafe { (self.library.close)(self.model) }
    }
}

impl<'l> Model<'l> {
    fn open(library: &'l Library, data: &DataSource, name: &str) -> Result<Self, String> {
        let (file, region) = data.open_region(name).map_err(|e| e.to_string())?;
        let mut why = [0; 256];
        // SAFETY: [file] is open for the call, which maps what it keeps; [why] is as long as said
        let model =
            unsafe { (library.open)(file.as_raw_fd(), region.offset, region.length, why.as_mut_ptr(), why.len()) };
        if model.is_null() { Err(format!("{name}: {}", said(&why))) } else { Ok(Model { library, model }) }
    }

    fn run(&self, x: &[f32], shape: &[i64], classes: usize) -> Result<Vec<f32>, String> {
        if shape.iter().product::<i64>() != x.len() as i64 {
            return Err(format!("{} numbers of {shape:?}", x.len()));
        }
        let (mut out, mut why) = (vec![0f32; classes], [0; 256]);
        let (w, n) = (why.as_mut_ptr(), why.len());
        // SAFETY: the model is open; [x] is as long as [shape] says, [out] as [classes], [why] as [n]
        let ran = unsafe {
            (self.library.run)(self.model, x.as_ptr(), shape.as_ptr(), shape.len(), out.as_mut_ptr(), classes, w, n)
        };
        if ran == 0 { Ok(out) } else { Err(said(&why)) }
    }
}

struct Models<'l> {
    image: Model<'l>,
    path: Model<'l>,
}

impl InkNets for Models<'_> {
    fn image(&mut self, x: &[f32], shape: [i64; 4], classes: usize) -> Result<Vec<f32>, String> {
        self.image.run(x, &shape, classes)
    }

    fn path(&mut self, x: &[f32], shape: [i64; 3], classes: usize) -> Result<Vec<f32>, String> {
        self.path.run(x, &shape, classes)
    }
}

impl<N: InkNets> Recognizer for InkRecognizer<N> {
    fn read(&mut self, strokes: &[Stroke]) -> Result<InkReading, String> {
        self.character(strokes, CHARACTERS).map_err(|e| e.to_string())
    }
}

fn bytes(data: &DataSource, name: &str) -> Result<Vec<u8>, String> {
    let (file, region) = data.open_region(name).map_err(|e| e.to_string())?;
    let mut out = vec![0; region.length as usize];
    file.read_exact_at(&mut out, region.offset).map_err(|e| format!("{name}: {e}"))?;
    Ok(out)
}

/// The text pack's recognizer (the app's `AssetRecognizer`): both models opened at once, so one onnxruntime refuses is
/// found as it loads.
pub fn recognizer(library: &'static Library, data: &DataSource) -> Result<Box<dyn Recognizer>, String> {
    let image = Model::open(library, data, "handwriting/char_image.ort")?;
    let path = Model::open(library, data, "handwriting/char_path.ort")?;
    let chars = bytes(data, "handwriting/chars.txt")?;
    let prior = bytes(data, "handwriting/prior.data")?;
    let prior = prior.as_chunks().0.iter().map(|&b| f32::from_le_bytes(b)).collect();
    let made = InkRecognizer::new(Models { image, path }, &String::from_utf8_lossy(&chars), prior);
    Ok(Box::new(made.map_err(|e| e.to_string())?))
}

/// [recognizer] by the HAP's library.
pub fn load(data: &DataSource) -> Result<Box<dyn Recognizer>, String> {
    recognizer(Library::shared()?, data)
}

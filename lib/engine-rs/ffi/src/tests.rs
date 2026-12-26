//! The door as the app uses it, over the parity fixture: typing and learning answer as the core does, the latch lends
//! the engine to acts three deep, panics are caught and the engine goes on, other threads are refused.

use super::*;
use std::collections::HashMap;
use std::fs::File;
use std::os::fd::IntoRawFd;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use youmo_engine::PinyinData;
use youmo_engine::learn::clock::LearnClock;
use youmo_engine::runtime::assets::{Blobs, MergedFiles, files};
use youmo_engine::runtime::dump::{DumpBlobs, dump_settings, with_engines};
use youmo_engine::runtime::im;
use youmo_engine::runtime::keyboard::event;
use youmo_engine::runtime::settings::EngineSettings;

fn parity() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity")
}

/// The app's files as the parity fixture lays them out; [prefix] bytes before pinyin's data, as an APK's asset sits
/// at an offset in the APK.
#[derive(Default)]
pub(crate) struct Files {
    prefix: usize,
    logs: Mutex<Vec<String>>,
    errors: Mutex<Vec<(ErrorKind, String)>>,
    opened: Mutex<Vec<String>>,
    scratch: Option<PathBuf>,
    // a region longer than the file, as a length read from a file since renamed over the one opened
    overlong: bool,
    // pinyin's data not data at all, as a file damaged after its import
    garbled: bool,
    // pinyin's data panics the listener's open, as a host's callback might
    panic_opening: bool,
    // files there but not data at all
    damaged: &'static [&'static str],
    // the rerank fixture's two models as the sentence models
    models: bool,
    unkept: AtomicU32,
    // an engine each open asks a door of, and what it answered
    reenter: Mutex<Option<std::sync::Weak<RustEngine>>>,
    reentered: Mutex<Vec<String>>,
}

impl Files {
    /// Pinyin's data not data at all.
    pub(crate) fn garbled() -> Self {
        Files { garbled: true, ..Files::default() }
    }

    pub(crate) fn logged(&self) -> Vec<String> {
        self.logs.lock().unwrap().clone()
    }

    // a door asked of the engine [reenter] names, as a listener's callback might
    fn probe(&self) {
        if let Some(e) = self.reenter.lock().unwrap().as_ref().and_then(|w| w.upgrade()) {
            self.reentered.lock().unwrap().push(format!("{:?}", e.withheld("你".into())));
        }
    }
}

impl EngineListener for Files {
    fn open(&self, path: String) -> Opened {
        self.opened.lock().unwrap().push(path.clone());
        self.probe();
        assert!(!(self.panic_opening && path == files::PINYIN_DATA), "opening pinyin");
        let file = if path == files::PINYIN_DATA && self.garbled || self.damaged.contains(&path.as_str()) {
            parity().join("rerank/script.tsv")
        } else if path == files::PINYIN_DATA {
            parity().join("fixture.data")
        } else if self.models && path == files::SENTENCE_MODEL {
            parity().join("rerank/model-a.safetensors")
        } else if self.models && path == files::LARGE_MODEL {
            parity().join("rerank/model-b.safetensors")
        } else if Path::new(&path).is_absolute() {
            PathBuf::from(&path)
        } else {
            parity().join("engine/files").join(&path)
        };
        let Ok(bytes) = std::fs::read(&file) else { return Opened::Missing { message: "no file".into() } };
        if path == files::PINYIN_DATA && self.prefix > 0 {
            let dir = self.scratch.clone().unwrap();
            let packed = dir.join("apk");
            let mut all = vec![0x5a; self.prefix];
            all.extend_from_slice(&bytes);
            std::fs::write(&packed, all).unwrap();
            let f = File::open(packed).unwrap();
            return Opened::Region { fd: f.into_raw_fd(), offset: self.prefix as u64, length: bytes.len() as u64 };
        }
        let f = File::open(file).unwrap();
        let length = if self.overlong { bytes.len() as u64 + 65536 } else { bytes.len() as u64 };
        Opened::Region { fd: f.into_raw_fd(), offset: 0, length }
    }

    fn on_error(&self, kind: ErrorKind, message: String) {
        self.errors.lock().unwrap().push((kind, message));
    }

    fn unkept(&self) {
        self.unkept.fetch_add(1, Ordering::SeqCst);
    }

    fn shows(&self, _text: String, _emoji: bool) -> bool {
        true
    }

    fn now(&self) -> i64 {
        NOW
    }

    fn offset(&self, _at: i64) -> i32 {
        8 * 3_600_000
    }

    fn save_phrases(&self, _text: String) -> bool {
        true
    }

    fn save_common_words(&self, _text: String) -> bool {
        true
    }

    fn dictionary_pending(&self) -> bool {
        false
    }

    fn merged_unreadable(&self) {}

    fn addresses(&self) -> Option<AddressData> {
        None
    }

    fn put_addresses(&self, _data: AddressData, _merge: bool) {}

    fn log(&self, _level: i32, message: String) {
        self.logs.lock().unwrap().push(message);
    }
}

const NOW: i64 = 1_765_000_000_000;

fn time() -> Time {
    Time { now: NOW, uptime: 1000, offset: 8 * 3_600_000 }
}

pub(crate) fn start(user_dir: Option<String>) -> RsStart {
    RsStart {
        user_dir,
        install_file: None,
        app_version: "0.7.1".into(),
        legacy_files: Vec::new(),
        additions: None,
        background: false,
        reads_ahead: false,
        simplifier: false,
        kernel: None,
        kernel_tested: false,
        notes_restored: false,
        time: time(),
    }
}

fn rs_settings(s: &EngineSettings) -> RsSettings {
    RsSettings {
        shuangpin: s.shuangpin.clone(),
        shuangpin_keys_shown: s.shuangpin_keys_shown,
        shuangpin_unpaired_slips: s.shuangpin_unpaired_slips,
        fuzzy: s.fuzzy.iter().map(|f| f.name().to_string()).collect(),
        fuzzy_even: s.fuzzy_even,
        typos: s.typos,
        key_twice: s.corrections.twice,
        key_missed: s.corrections.missed,
        keys_swapped: s.corrections.swapped,
        prediction: s.prediction,
        space_picks_prediction: s.space_picks_prediction,
        emoji: s.emoji,
        chaizi: s.chaizi,
        built_in_phrases: s.built_in_phrases,
        page_size: s.page_size,
        model_level: s.model_level.key().to_uppercase(),
        latin_words: s.latin_words,
        abbreviations: s.abbreviations,
        tables: HashMap::new(),
        nine_keys: RsNineKeys::Named { name: "nine".into() },
        own_keys: s.own_keys.clone(),
        english_suggest: s.english_suggest,
        english_auto_space: s.english_auto_space,
        english_sentence_caps: s.english_sentence_caps,
        candidate_reading: s.candidate_reading.key().to_uppercase(),
        stroke_singles: s.stroke_singles,
        stroke_mode: s.stroke_mode.key().into(),
        wubi98: s.wubi98,
        symbols: s.symbols,
        aux_code: s.aux_code.key().into(),
        aux_mode: s.aux_mode.key().into(),
        aux_button: s.aux_button,
        aux_direct: s.aux_direct,
        tone_mode: s.tone_mode.key().into(),
    }
}

fn engine(files: Arc<Files>) -> Arc<RustEngine> {
    let e = RustEngine::open(files, start(None));
    e.set_settings(rs_settings(&dump_settings())).unwrap();
    e
}

fn key(e: &RustEngine, c: char) -> RsSnapshot {
    e.on_event(time(), im::PINYIN.into(), event::CHAR, c as i32, true, None).unwrap()
}

fn texts(choices: &[RsChoice]) -> Vec<String> {
    choices.iter().map(|c| c.text.lossy()).collect()
}

// the core's own engine over the same files, as the parity checks make it
fn core_answers(keys: &str) -> (Vec<String>, String) {
    let buf = std::fs::read(parity().join("fixture.data")).unwrap();
    let data = PinyinData::open(&buf, true).unwrap();
    let blobs = DumpBlobs(Some(parity().join("engine/files")));
    with_engines(&data, &blobs, |e| {
        let mut preedit = String::new();
        for c in keys.chars() {
            preedit = String::from_utf16_lossy(&e.on_event(im::PINYIN, event::CHAR, c as i32, true, None).preedit);
        }
        (e.candidates(im::PINYIN, 0, 10).into_iter().map(|c| String::from_utf16_lossy(&c.text)).collect(), preedit)
    })
}

// a warm-up that never ends fails here rather than hangs the test
fn warmed(e: &RustEngine) -> bool {
    (0..100).any(|_| !e.warm_up().unwrap())
}

#[test]
fn the_starts_warm_up_ends_and_typing_after_answers_as_the_core() {
    let e = engine(Arc::new(Files::default()));
    assert!(warmed(&e));
    assert!(!e.warm_up().unwrap(), "nothing left once done");
    assert_eq!(read(&e), [false; 4], "at low no model read, nor English unasked");
    for c in "ni".chars() {
        key(&e, c);
    }
    assert_eq!(texts(&e.candidates(im::PINYIN.into(), 0, 10).unwrap()), core_answers("ni").0);
}

#[test]
fn typing_answers_as_the_core_however_pinyin_is_read() {
    let (core, preedit) = core_answers("ni");
    assert!(!core.is_empty());
    let rows = [
        (
            "an APK's asset, at an offset in it",
            Files { prefix: 4099, scratch: Some(tempdir("offset")), ..Files::default() },
            false,
        ),
        ("read on the engine-open thread, as the app starts it", Files::default(), true),
    ];
    let mut failed = Vec::new();
    for (why, files, background) in rows {
        let e = RustEngine::open(Arc::new(files), RsStart { background, ..start(None) });
        e.set_settings(rs_settings(&dump_settings())).unwrap();
        let mut s = None;
        for c in "ni".chars() {
            s = Some(key(&e, c));
        }
        let typed = (texts(&e.candidates(im::PINYIN.into(), 0, 10).unwrap()), s.unwrap().preedit.lossy());
        if typed != (core.clone(), preedit.clone()) {
            failed.push(format!("{why}: {typed:?}"));
        }
        e.close_engine().unwrap();
        if e.candidates(im::PINYIN.into(), 0, 1) != Err(EngineError::Closed) || !e.await_writes(5000) {
            failed.push(format!("{why}: not closed"));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

// typed [keys], the [at]th candidate picked, then typed again: what the second typing shows
fn core_learns(keys: &str, at: i32) -> Vec<String> {
    let buf = std::fs::read(parity().join("fixture.data")).unwrap();
    let data = PinyinData::open(&buf, true).unwrap();
    let blobs = DumpBlobs(Some(parity().join("engine/files")));
    with_engines(&data, &blobs, |e| {
        for c in keys.chars() {
            e.on_event(im::PINYIN, event::CHAR, c as i32, true, None);
        }
        e.on_event(im::PINYIN, event::PICK, at, true, None);
        for c in keys.chars() {
            e.on_event(im::PINYIN, event::CHAR, c as i32, true, None);
        }
        e.candidates(im::PINYIN, 0, 10).into_iter().map(|c| String::from_utf16_lossy(&c.text)).collect()
    })
}

#[test]
fn a_word_picked_is_learned_as_the_core_learns_it_and_kept_on_disk() {
    let dir = tempdir("learn");
    let files = Arc::new(Files::default());
    let open = || {
        let e = RustEngine::open(files.clone(), start(Some(dir.to_string_lossy().into())));
        e.set_settings(rs_settings(&dump_settings())).unwrap();
        e
    };
    let typed = |e: &RustEngine| {
        for c in "nihao".chars() {
            key(e, c);
        }
        texts(&e.candidates(im::PINYIN.into(), 0, 10).unwrap())
    };
    let e = open();
    let before = typed(&e);
    let at = 3;
    let s = e.on_event(time(), im::PINYIN.into(), event::PICK, at, true, None).unwrap();
    assert_eq!(s.commit.lossy(), before[at as usize]);
    let after = typed(&e);
    assert_eq!(after, core_learns("nihao", at));
    assert_ne!(after, before, "the pick moved it");
    e.on_event(time(), im::PINYIN.into(), event::RESET, event::RESET_DROP, true, None).unwrap();
    e.close_engine().unwrap();
    assert!(e.await_writes(5000));
    assert!(std::fs::read_dir(&dir).unwrap().next().is_some(), "learning written under the user's directory");
    assert_eq!(typed(&open()), after, "read back from the disk");
}

/// Acts that answer through the doors, as the host's `triggerAction` does: each reads a door on the engine lent,
/// acts again from inside its own act down to three deep, then sends the host's event and reads again.
#[derive(Clone)]
struct Acts {
    engine: std::sync::Weak<RustEngine>,
    depth: Arc<AtomicU32>,
    deepest: Arc<AtomicU32>,
    answers: Arc<Mutex<Vec<String>>>,
    panic_at: Option<u32>,
}

impl CandidateAct for Acts {
    fn act(&self, event: i32, index: i32, text: Utf16) -> bool {
        let e = self.engine.upgrade().unwrap();
        let depth = self.depth.fetch_add(1, Ordering::SeqCst) + 1;
        self.deepest.fetch_max(depth, Ordering::SeqCst);
        if self.panic_at == Some(depth) {
            panic!("the host's act threw");
        }
        let mut answers = vec![format!("{depth} keyboard {:?}", e.table_keyboard(im::PINYIN.into()).map(|_| ()))];
        if depth < 3 {
            // another long press from inside this one, before the host has sent the first's event
            let on = RsOnCandidate { act: RsCandidateAct::Unpin, index, text: text.clone() };
            let again: Arc<dyn CandidateAct> = Arc::new(self.clone());
            let r = e.learning(time(), Some(im::PINYIN.into()), RsLearningOp::OnCandidate { on }, None, Some(again));
            answers.push(format!("{depth} inner {:?}", r.map(|_| ())));
        }
        // the host's own event for the press, then a read as `follow` does, after the inner act let go
        let s = e.on_event(time(), im::PINYIN.into(), event, index, true, None);
        answers.push(format!("{depth} event {:?}", s.map(|_| ())));
        answers.push(format!("{depth} ink {:?}", e.ink_ended().map(|_| ())));
        self.answers.lock().unwrap().extend(answers);
        self.depth.fetch_sub(1, Ordering::SeqCst);
        true
    }
}

fn acts(e: &Arc<RustEngine>, panic_at: Option<u32>) -> Acts {
    Acts {
        engine: Arc::downgrade(e),
        depth: Arc::default(),
        deepest: Arc::default(),
        answers: Arc::default(),
        panic_at,
    }
}

// typed till candidates show: the first the session offers to pin, and its text
fn pinnable(e: &RustEngine) -> (i32, Utf16) {
    for c in "ni".chars() {
        key(e, c);
    }
    let shown = e.candidates(im::PINYIN.into(), 0, 10).unwrap();
    let i = (0..shown.len()).find(|&i| e.offers(im::PINYIN.into(), i as i32).unwrap() & 2 != 0).expect("one to pin");
    (i as i32, shown[i].text.clone())
}

fn pin(e: &Arc<RustEngine>, act: Option<Arc<dyn CandidateAct>>) -> Result<RsLearningResult, EngineError> {
    let (index, text) = pinnable(e);
    let on = RsOnCandidate { act: RsCandidateAct::Pin, index, text };
    e.learning(time(), Some(im::PINYIN.into()), RsLearningOp::OnCandidate { on }, None, act)
}

#[test]
fn acts_reach_the_doors_three_deep_and_the_outer_act_after_the_inner() {
    let files = Arc::new(Files::default());
    // a custom phrase's 取消置顶 acts without holding the learning's controls, so acts nest
    let mut st = start(None);
    st.additions = Some(RsAdditions { phrases: "nh,1=你好\n".into(), ..RsAdditions::default() });
    let e = RustEngine::open(files, st);
    e.set_settings(rs_settings(&dump_settings())).unwrap();
    for c in "nh".chars() {
        key(&e, c);
    }
    let shown = e.candidates(im::PINYIN.into(), 0, 10).unwrap();
    let index = (0..shown.len()).find(|&i| e.offers(im::PINYIN.into(), i as i32).unwrap() & 16 != 0).expect("a phrase");
    let on = RsOnCandidate { act: RsCandidateAct::Unpin, index: index as i32, text: shown[index].text.clone() };
    let act = acts(&e, None);
    let r = e.learning(
        time(),
        Some(im::PINYIN.into()),
        RsLearningOp::OnCandidate { on },
        None,
        Some(Arc::new(act.clone())),
    );
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(act.deepest.load(Ordering::SeqCst), 3);
    let answers = act.answers.lock().unwrap();
    // each act: a read, the act inside (not the third), the host's event, a read after
    assert_eq!(answers.len(), 3 + 4 + 4, "{answers:?}");
    assert!(answers.iter().all(|a| a.contains("Ok(")), "{answers:?}");
    assert_eq!(e.panics(), 0);
    // a door outside any act borrows afresh
    assert!(e.candidates(im::PINYIN.into(), 0, 3).is_ok());
}

#[test]
fn an_act_under_the_controls_acting_again_panics_there_and_the_outer_goes_on() {
    let files = Arc::new(Files::default());
    let e = engine(files);
    let act = acts(&e, None);
    let r = pin(&e, Some(Arc::new(Acts { panic_at: None, ..act.clone() })));
    assert!(r.is_ok(), "{r:?}");
    let answers = act.answers.lock().unwrap().clone();
    // 置顶 holds the controls while it acts: the inner op's act cannot have them, caught there
    assert!(answers.iter().any(|a| a.starts_with("1 inner Err(Panic")), "{answers:?}");
    assert!(answers.iter().filter(|a| a.starts_with("1 ")).all(|a| a.contains("inner") || a.contains("Ok(")));
    assert_eq!(e.panics(), 1);
    assert!(e.candidates(im::PINYIN.into(), 0, 3).is_ok());
}

#[test]
fn an_act_panicking_is_caught_and_the_next_key_types() {
    let files = Arc::new(Files::default());
    let e = engine(files.clone());
    let r = pin(&e, Some(Arc::new(acts(&e, Some(1)))));
    assert!(matches!(r, Err(EngineError::Panic { ref reason }) if reason.contains("threw")), "{r:?}");
    assert_eq!(e.panics(), 1);
    assert!(!e.broken(), "a door's panic, not the engine's");
    assert!(files.logs.lock().unwrap().iter().any(|l| l.contains("threw")));
    // the sessions reset: the next key starts afresh, as the core's would
    let s = key(&e, 'n');
    assert_eq!(s.preedit.lossy(), core_answers("n").1);
    assert_eq!(texts(&e.candidates(im::PINYIN.into(), 0, 10).unwrap()), core_answers("n").0);
}

#[test]
fn an_inner_call_panicking_leaves_the_outer_act_going_and_resets_after_it() {
    struct Panicky;
    impl TextShown for Panicky {
        fn shown(&self, _text: Utf16) -> Utf16 {
            panic!("a card's text");
        }
    }
    struct Inner {
        engine: std::sync::Weak<RustEngine>,
        seen: Mutex<Vec<String>>,
    }
    impl CandidateAct for Inner {
        fn act(&self, event: i32, index: i32, _text: Utf16) -> bool {
            let e = self.engine.upgrade().unwrap();
            let card = e.card(im::PINYIN.into(), index, "不是它".into(), false, Some(Arc::new(Panicky)));
            // a card's callback under a call on the lent engine finds it lent again
            let calls = Arc::new(Calls(Mutex::new(Some(self.engine.clone())), Mutex::new(Vec::new())));
            let _ = e.card(im::PINYIN.into(), index, "不是它".into(), false, Some(calls.clone()));
            self.seen.lock().unwrap().extend(calls.1.lock().unwrap().iter().cloned());
            self.seen.lock().unwrap().push(format!("{:?}", card.map(|_| ())));
            let after = e.on_event(time(), im::PINYIN.into(), event, index, true, None);
            self.seen.lock().unwrap().push(format!("{:?}", after.map(|_| ())));
            true
        }
    }
    let files = Arc::new(Files::default());
    let e = engine(files);
    let inner = Arc::new(Inner { engine: Arc::downgrade(&e), seen: Mutex::new(Vec::new()) });
    let r = pin(&e, Some(inner.clone()));
    assert!(r.is_ok(), "{r:?}");
    let seen = inner.seen.lock().unwrap().clone();
    assert!(seen[0].starts_with("Ok("), "{seen:?}");
    assert!(seen[1].starts_with("Err(Panic"), "{seen:?}");
    assert_eq!(seen.last().unwrap(), "Ok(())", "the outer act goes on after the inner panic");
    assert_eq!(e.panics(), 1);
    // reset once the outermost call ended: nothing typed is left
    let s = key(&e, 'n');
    assert_eq!(s.preedit.lossy(), core_answers("n").1);
}

// a text callback that reads a door
struct Calls(Mutex<Option<std::sync::Weak<RustEngine>>>, Mutex<Vec<String>>);

impl TextShown for Calls {
    fn shown(&self, text: Utf16) -> Utf16 {
        let e = self.0.lock().unwrap().as_ref().unwrap().upgrade().unwrap();
        self.1.lock().unwrap().push(format!("{:?}", e.withheld(text.clone())));
        text
    }
}

/// 繁體 as the host shows it: each text asked of the engine's blocks first (`ChineseConverter.kept`), then marked.
struct Traditional {
    engine: std::sync::Weak<RustEngine>,
    seen: Mutex<Vec<String>>,
}

impl TextShown for Traditional {
    fn shown(&self, text: Utf16) -> Utf16 {
        let e = self.engine.upgrade().unwrap();
        self.seen.lock().unwrap().push(format!("{:?}", e.withheld(text.clone())));
        let mut t = text.0;
        t.push(u16::from(b'*'));
        Utf16(t)
    }
}

#[test]
fn a_shown_callback_reaches_the_doors_for_a_long_press_its_card_and_a_block() {
    let files = Arc::new(Files::default());
    let e = engine(files);
    let traditional = Arc::new(Traditional { engine: Arc::downgrade(&e), seen: Mutex::new(Vec::new()) });
    let shown: Option<Arc<dyn TextShown>> = Some(traditional.clone());
    for c in "ni".chars() {
        key(&e, c);
    }
    let first = e.candidates(im::PINYIN.into(), 0, 1).unwrap()[0].text.clone();
    let mut marked = first.0.clone();
    marked.push(u16::from(b'*'));
    // the long press: the menu asked by the text as shown
    let on = RsOnCandidate { act: RsCandidateAct::Menu, index: 0, text: Utf16(marked.clone()) };
    let menu = e.learning(time(), Some(im::PINYIN.into()), RsLearningOp::OnCandidate { on }, shown.clone(), None);
    assert!(matches!(&menu, Ok(RsLearningResult::Menu { menu }) if menu.text.0 == first.0), "{menu:?}");
    // its card, as the menu heads with it
    let card = e.card(im::PINYIN.into(), 0, String::from_utf16_lossy(&marked), false, shown.clone());
    assert!(matches!(card, Ok(Some(_))), "{card:?}");
    // a block looks for the pressed one's look-alikes as shown
    let on = RsOnCandidate { act: RsCandidateAct::Block, index: 0, text: first };
    let block = e.learning(time(), Some(im::PINYIN.into()), RsLearningOp::OnCandidate { on }, shown, None);
    assert!(matches!(block, Ok(RsLearningResult::Done { .. })), "{block:?}");
    let seen = traditional.seen.lock().unwrap().clone();
    assert!(seen.len() > 2, "{seen:?}");
    assert!(seen.iter().all(|s| s.starts_with("Ok(")), "{seen:?}");
    assert_eq!(e.panics(), 0);
    assert!(e.candidates(im::PINYIN.into(), 0, 1).is_ok());
}

#[test]
fn a_listener_calling_back_is_refused_not_a_panic() {
    let files = Arc::new(Files::default());
    let e = engine(files.clone());
    *files.reenter.lock().unwrap() = Some(Arc::downgrade(&e));
    // 拆字 and emoji opened at their first need, from inside the typing door
    for c in "nihao".chars() {
        key(&e, c);
    }
    let seen = files.reentered.lock().unwrap().clone();
    assert!(!seen.is_empty());
    assert!(seen.iter().all(|s| s == "Err(Reentry)"), "{seen:?}");
    assert_eq!(e.panics(), 0);
    assert!(e.candidates(im::PINYIN.into(), 0, 1).is_ok());
}

#[test]
fn other_threads_are_refused_and_a_drop_there_leaks() {
    let files = Arc::new(Files::default());
    let e = engine(files);
    key(&e, 'n');
    let moved = e.clone();
    let off = std::thread::spawn(move || moved.candidates(im::PINYIN.into(), 0, 1)).join().unwrap();
    assert_eq!(off, Err(EngineError::OffThread));
    let dropped = Arc::new(AtomicBool::new(false));
    let d = dropped.clone();
    std::thread::spawn(move || {
        drop(e);
        d.store(true, Ordering::SeqCst);
    })
    .join()
    .unwrap();
    assert!(dropped.load(Ordering::SeqCst), "dropped off the thread without a panic");
}

#[test]
fn without_pinyin_every_door_answers_why() {
    struct NoPack;
    impl EngineListener for NoPack {
        fn open(&self, _path: String) -> Opened {
            Opened::Unavailable { kind: "text".into(), status: "missing".into() }
        }
        fn on_error(&self, _kind: ErrorKind, _message: String) {}
        fn unkept(&self) {}
        fn shows(&self, _text: String, _emoji: bool) -> bool {
            true
        }
        fn now(&self) -> i64 {
            NOW
        }
        fn offset(&self, _at: i64) -> i32 {
            0
        }
        fn save_phrases(&self, _text: String) -> bool {
            true
        }
        fn save_common_words(&self, _text: String) -> bool {
            true
        }
        fn dictionary_pending(&self) -> bool {
            false
        }
        fn merged_unreadable(&self) {}
        fn addresses(&self) -> Option<AddressData> {
            None
        }
        fn put_addresses(&self, _data: AddressData, _merge: bool) {}
        fn log(&self, _level: i32, _message: String) {}
    }
    let e = RustEngine::open(Arc::new(NoPack), start(None));
    let why = EngineError::PackUnavailable { kind: "text".into(), status: "missing".into() };
    assert_eq!(e.on_event(time(), im::PINYIN.into(), event::CHAR, 'n' as i32, true, None), Err(why.clone()));
    assert_eq!(e.make(time(), im::PINYIN.into()), Err(why));
}

#[test]
fn the_blobs_a_session_reads_are_mapped_once() {
    let files = Arc::new(Files::default());
    let e = engine(files.clone());
    // 拆字 and emoji read at their first need
    for c in "nihao".chars() {
        key(&e, c);
    }
    let first = files.opened.lock().unwrap().len();
    for c in "nihao".chars() {
        key(&e, c);
    }
    assert_eq!(files.opened.lock().unwrap().len(), first, "nothing opened twice");
    assert!(files.opened.lock().unwrap().contains(&files::PINYIN_DATA.to_string()));
}

#[test]
fn the_self_check_names_the_files_opened_at_the_start_and_the_blobs_read_since() {
    let e = engine(Arc::new(Files::default()));
    let at_start = e.mapped().unwrap();
    // the fixture has english and stroke, no charinfo or models
    assert_eq!(at_start, [files::ENGLISH_DATA, files::PINYIN_DATA, files::STROKE_DATA]);
    for c in "nihao".chars() {
        key(&e, c);
    }
    let after = e.mapped().unwrap();
    assert!(after.len() > at_start.len(), "the blobs a session read: {after:?}");
    assert!(at_start.iter().all(|n| after.contains(n)), "{after:?}");
    assert!(after.windows(2).all(|w| w[0] < w[1]), "sorted, once each: {after:?}");
}

fn tempdir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("youmo-ffi-{}-{name}-{:?}", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// contract: the names RustConvert.kt writes (Kotlin's entries' names; a table's group and `KeyLabels.key`)
#[test]
fn settings_cross_by_the_kotlin_entries_names() {
    use youmo_engine::runtime::{factory::table_options, shelf::table_method};
    let mut s = rs_settings(&dump_settings());
    s.model_level = "MEDIUM".into();
    s.candidate_reading = "ZHUYIN".into();
    s.fuzzy = vec!["Z_ZH".into(), "AN_ANG".into()];
    s.tables.insert("Wubi".into(), RsTableSettings { key_labels: Some("Roots".into()), ..RsTableSettings::default() });
    s.nine_keys = RsNineKeys::Named { name: "g14".into() };
    let e: EngineSettings = (&s).into();
    assert_eq!(e.model_level, youmo_engine::runtime::settings::ModelLevel::Medium);
    assert_eq!(e.candidate_reading, youmo_engine::reading::ReadingStyle::Zhuyin);
    assert_eq!(e.fuzzy.iter().map(|f| f.name()).collect::<Vec<_>>(), ["Z_ZH", "AN_ANG"]);
    let wubi = table_options(table_method(im::WUBI).unwrap(), &e);
    assert_eq!(wubi.key_labels, youmo_engine::table::KeyLabels::Roots, "read by the table, not just carried");
    assert_eq!(&e.nine_keys, youmo_engine::pinyin::NineKeyLetters::g14());
}

// @Uat("ST-599")
#[test]
fn each_correction_crosses_alone() {
    for on in 0..3 {
        let mut s = rs_settings(&dump_settings());
        (s.key_twice, s.key_missed, s.keys_swapped) = (on == 0, on == 1, on == 2);
        let e: EngineSettings = (&s).into();
        assert_eq!([e.corrections.twice, e.corrections.missed, e.corrections.swapped], [on == 0, on == 1, on == 2]);
        let back = crate::convert::rs_settings(&e, s.nine_keys.clone());
        assert_eq!((back.key_twice, back.key_missed, back.keys_swapped), (on == 0, on == 1, on == 2));
    }
}

fn merged_file(line: &str, stamp: &str) -> Vec<u8> {
    youmo_engine::user::dictionary_compiler::compile(&[&[line]], stamp, "", &|_, _| false, &["made-up"])
        .expect("compiled")
        .bytes
}

fn merged_additions(path: &Path, stamp: &str) -> RsAdditions {
    RsAdditions {
        phrases: String::new(),
        dictionaries: "made-up".into(),
        common_words: String::new(),
        rare_chars: String::new(),
        dictionary: Some(RsMergedRef { path: path.to_string_lossy().into_owned(), stamp: stamp.into() }),
        indexes: None,
        dictionary_stale: false,
        unread: false,
        indexes_made: false,
    }
}

// the merged file the engine reads now: its stamp, none when unknown
fn merged_stamp(e: &RustEngine) -> Option<String> {
    e.call(None, |e, _| e.lexicon().borrow_mut().dictionary().map(|f| f.stamp.clone())).unwrap()
}

fn merged_mapped(e: &RustEngine) -> usize {
    e.inner.get().unwrap().door.cell.borrow().as_ref().unwrap().mapped().merged().count()
}

#[test]
fn a_merged_file_made_again_under_its_name_is_read_anew_at_reload() {
    let dir = tempdir("merged");
    let path = dir.join("merged.ymd");
    std::fs::write(&path, merged_file("甲乙 jia'yi 0", "s1")).unwrap();
    let mut s = start(None);
    s.additions = Some(merged_additions(&path, "s1"));
    let e = RustEngine::open(Arc::new(Files::default()), s);
    assert_eq!(merged_stamp(&e), Some("s1".into()));
    // as the app's compiler does: written beside, renamed over
    let beside = dir.join("merged.ymd.tmp");
    std::fs::write(&beside, merged_file("乙甲 yi'jia 0", "s2")).unwrap();
    std::fs::rename(&beside, &path).unwrap();
    e.reload(time(), Some(merged_additions(&path, "s2"))).unwrap();
    assert_eq!(merged_stamp(&e), Some("s2".into()), "the new file, not the first one's mapping");
    e.reload(time(), Some(merged_additions(&path, "s2"))).unwrap();
    assert_eq!(merged_stamp(&e), Some("s2".into()));
    assert_eq!(merged_mapped(&e), 2, "the same file again is the mapping kept");
}

#[test]
fn a_region_past_the_files_end_is_an_error_not_a_mapping() {
    let files = Files { overlong: true, ..Files::default() };
    let e = owner::map(&files, files::ENGLISH_DATA).map(|_| ()).expect_err("past its end");
    assert_eq!(e.kind(), std::io::ErrorKind::InvalidData, "{e}");
    assert!(owner::map(&Files::default(), files::ENGLISH_DATA).is_ok());
}

#[test]
fn dropped_unclosed_on_another_thread_the_engines_threads_end() {
    let mut s = start(None);
    s.background = true;
    let e = RustEngine::open(Arc::new(Files::default()), s);
    key(&e, 'n');
    let threads: Vec<Arc<background::Background>> = [&e.bg, &e.learn, &e.warm].into_iter().flatten().cloned().collect();
    assert_eq!(threads.len(), 3);
    std::thread::spawn(move || drop(e)).join().unwrap();
    let until = std::time::Instant::now() + Duration::from_secs(10);
    while !threads.iter().all(|b| b.ended()) && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(threads.iter().all(|b| b.ended()), "its threads ended");
}

#[test]
fn told_off_the_engines_thread_is_handed_over_at_once() {
    let files = Arc::new(Files::default());
    let tells = Tells::new(files.clone());
    tells.tell(Told::Unkept);
    assert_eq!(files.unkept.load(Ordering::SeqCst), 0, "on the engine's thread kept till the door closes");
    let t = tells.clone();
    std::thread::spawn(move || t.tell(Told::Unkept)).join().unwrap();
    assert_eq!(files.unkept.load(Ordering::SeqCst), 1, "a background thread's at once");
    tells.deliver();
    assert_eq!(files.unkept.load(Ordering::SeqCst), 2);
}

#[test]
fn a_value_that_does_not_convert_answers_a_panic_counted() {
    let e = engine(Arc::new(Files::default()));
    let word = RsVoiceWord { text: "你好".into(), readings: Vec::new(), bonus: 0.0 };
    let h = RsHomophones { words: vec![word], own: Vec::new(), added: 0 };
    let r = e.voice_pick(h.clone(), "你好".into(), "".into(), Vec::new());
    assert!(matches!(r, Err(EngineError::Panic { .. })), "{r:?}");
    assert_eq!(e.panics(), 1);
    assert!(matches!(e.voice_set(h), Err(EngineError::Panic { .. })), "a session's set the same");
    assert_eq!(e.panics(), 2);
    let h = RsHomophones { words: Vec::new(), own: Vec::new(), added: 1 };
    assert!(matches!(e.voice_pick(h, "你".into(), "".into(), Vec::new()), Err(EngineError::Panic { .. })));
    assert_eq!(e.panics(), 3);
    let reading = RsInkReading { texts: vec!["你".into(), "尔".into()], scores: vec![1.0] };
    let ink = RsAction::Ink { piece: 1, reading: Some(reading) };
    let r = e.ink(time(), ink, true, im::PINYIN.into());
    assert!(matches!(r, Err(EngineError::Panic { .. })), "an ink of more texts than scores: {r:?}");
    assert_eq!(e.panics(), 4);
    assert!(e.read_ahead(u64::MAX).is_ok(), "a budget past the clock's reach is none");
    key(&e, 'n');
}

#[test]
fn closing_from_inside_an_act_is_refused_and_the_engine_goes_on() {
    struct Closes(std::sync::Weak<RustEngine>, Mutex<Option<Result<(), EngineError>>>);
    impl CandidateAct for Closes {
        fn act(&self, _event: i32, _index: i32, _text: Utf16) -> bool {
            *self.1.lock().unwrap() = Some(self.0.upgrade().unwrap().close_engine());
            true
        }
    }
    let e = engine(Arc::new(Files::default()));
    let closes = Arc::new(Closes(Arc::downgrade(&e), Mutex::new(None)));
    assert!(pin(&e, Some(closes.clone())).is_ok());
    assert_eq!(*closes.1.lock().unwrap(), Some(Err(EngineError::Reentry)));
    assert!(e.candidates(im::PINYIN.into(), 0, 1).is_ok(), "still open");
    e.close_engine().unwrap();
    assert_eq!(e.candidates(im::PINYIN.into(), 0, 1), Err(EngineError::Closed));
}

// a door called back from an act is inside the outer one's time: counted as a call, its time once
#[test]
fn a_door_inside_an_act_counts_as_a_call_and_its_time_once() {
    struct Nested(std::sync::Weak<RustEngine>, bool);
    impl CandidateAct for Nested {
        fn act(&self, _event: i32, index: i32, text: Utf16) -> bool {
            let e = self.0.upgrade().unwrap();
            if self.1 {
                std::thread::sleep(std::time::Duration::from_millis(150));
            } else {
                let on = RsOnCandidate { act: RsCandidateAct::Unpin, index, text };
                let inner: Arc<dyn CandidateAct> = Arc::new(Nested(self.0.clone(), true));
                assert!(
                    e.learning(time(), Some(im::PINYIN.into()), RsLearningOp::OnCandidate { on }, None, Some(inner))
                        .is_ok()
                );
            }
            true
        }
    }
    let mut st = start(None);
    st.additions = Some(RsAdditions { phrases: "nh,1=你好\n".into(), ..RsAdditions::default() });
    let e = RustEngine::open(Arc::new(Files::default()), st);
    e.set_settings(rs_settings(&dump_settings())).unwrap();
    for c in "nh".chars() {
        key(&e, c);
    }
    let shown = e.candidates(im::PINYIN.into(), 0, 10).unwrap();
    let index = (0..shown.len()).find(|&i| e.offers(im::PINYIN.into(), i as i32).unwrap() & 16 != 0).expect("a phrase");
    let on = RsOnCandidate { act: RsCandidateAct::Unpin, index: index as i32, text: shown[index].text.clone() };
    let before = e.door_stats();
    let t0 = std::time::Instant::now();
    let outer: Arc<dyn CandidateAct> = Arc::new(Nested(Arc::downgrade(&e), false));
    assert!(e.learning(time(), Some(im::PINYIN.into()), RsLearningOp::OnCandidate { on }, None, Some(outer)).is_ok());
    let wall = t0.elapsed().as_nanos() as u64;
    let after = e.door_stats();
    assert_eq!(after.calls - before.calls, 2, "the outer door and the one inside its act");
    let core = after.core_nanos - before.core_nanos;
    assert!(core >= 150_000_000 && core <= wall, "core {core} ns, the call {wall} ns");
}

#[test]
fn withheld_of_answers_each_as_withheld() {
    let e = engine(Arc::new(Files::default()));
    assert!(e.block_word(time(), "臺".into(), "tai".into()).unwrap());
    let mut texts: Vec<Utf16> = ["臺", "風", ""].iter().map(|&t| t.into()).collect();
    texts.push(Utf16(vec![0xd83d]));
    let one: Vec<bool> = texts.iter().map(|t| e.withheld(t.clone()).unwrap()).collect();
    assert_eq!(e.withheld_of(texts).unwrap(), one);
    assert_eq!(one, [true, false, false, false]);
    assert!(e.withheld_of(Vec::new()).unwrap().is_empty());
}

// the doors only uatTest's word-list and English cases asked of Kotlin's engine: as the core answers them
#[test]
fn imported_and_exported_words_answer_as_the_core() {
    let lines = vec!["幽默测试 you'mo'ce'shi".to_string(), "你好 ni'hao".to_string(), "!拟好 ni'hao".to_string()];
    let e = engine(Arc::new(Files::default()));
    let imported = e.import_words(time(), lines.clone(), "list.txt".into()).unwrap();
    let words = e.imported_words(None).unwrap();
    let batch = words.first().map(|w| w.batch);
    let buf = std::fs::read(parity().join("fixture.data")).unwrap();
    let data = PinyinData::open(&buf, true).unwrap();
    let blobs = DumpBlobs(Some(parity().join("engine/files")));
    let (core_words, core_export) = with_engines(&data, &blobs, |c| {
        c.import_words(&lines, "list.txt");
        let w: Vec<(String, String, i32)> = c
            .imported_words(None)
            .into_iter()
            .map(|w| (String::from_utf16_lossy(&w.text), String::from_utf16_lossy(&w.pinyin), w.batch))
            .collect();
        (w, c.export_words())
    });
    let ours: Vec<(String, String, i32)> = words.iter().map(|w| (w.text.lossy(), w.pinyin.lossy(), w.batch)).collect();
    assert_eq!(ours, core_words);
    assert!(imported.imported > 0 && !ours.is_empty(), "{imported:?}");
    assert_eq!(e.imported_words(batch).unwrap().len(), ours.len());
    assert!(e.imported_words(Some(-1)).unwrap().is_empty());
    assert_eq!(e.export_words().unwrap().iter().map(Utf16::lossy).collect::<Vec<_>>(), core_export);
    e.restore_english_correction(time(), vec!["teh".into()]).unwrap();
    e.close_engine().unwrap();
    assert_eq!(e.export_words(), Err(EngineError::Closed));
}

fn made(e: &RustEngine) -> bool {
    e.inner.get().unwrap().door.cell.borrow().is_some()
}

// the small model begun on its own thread before the engine is made
fn begun_ahead(e: &RustEngine) -> bool {
    e.inner.get().unwrap().unbuilt.borrow().as_ref().unwrap().files.reads_small_ahead()
}

fn read(e: &RustEngine) -> [bool; 4] {
    e.inner.get().unwrap().door.cell.borrow().as_ref().unwrap().mapped().read()
}

fn auto_backup(on: bool) -> RsLearningOp {
    RsLearningOp::Backup { op: RsBackupOp::SetAuto { on } }
}

#[test]
fn the_hosts_doors_before_ready_wait_for_the_first_that_needs_the_data_and_end_as_if_made_at_once() {
    let held = RustEngine::open(Arc::new(Files::default()), start(None));
    let low = rs_settings(&dump_settings());
    let mut pinyin_low = low.clone();
    pinyin_low.page_size = 7;
    held.set_settings(low.clone()).unwrap();
    held.set_use_habits(time(), false).unwrap();
    let answered = held.learning(time(), None, auto_backup(true), None, None).unwrap();
    held.set_settings(pinyin_low.clone()).unwrap();
    assert!(!made(&held), "nothing read for the settings, the habits' switch, the backups' switch");
    assert_eq!(held.door_stats().calls, 4, "each a crossing");
    assert!(!held.use_habits().unwrap(), "the habits' switch as the host left it");
    assert!(made(&held));

    let at_once = RustEngine::open(Arc::new(Files::default()), start(None));
    assert!(at_once.use_habits().unwrap(), "made by a door that reads it");
    at_once.set_settings(low).unwrap();
    at_once.set_use_habits(time(), false).unwrap();
    assert_eq!(answered, at_once.learning(time(), None, auto_backup(true), None, None).unwrap());
    at_once.set_settings(pinyin_low).unwrap();
    for e in [&held, &at_once] {
        for c in "ni".chars() {
            key(e, c);
        }
    }
    let page = |e: &RustEngine| texts(&e.candidates(im::PINYIN.into(), 0, 20).unwrap());
    assert_eq!(page(&held), page(&at_once));
    let kept = |e: &RustEngine| e.learning(time(), None, RsLearningOp::Backup { op: RsBackupOp::Kept }, None, None);
    assert_eq!(kept(&held).unwrap(), kept(&at_once).unwrap());
}

#[test]
fn a_damaged_pinyin_answers_at_the_first_door_that_needs_it_and_every_one_after_till_closed() {
    let rows = [(false, "read in place (tests, a JVM host)"), (true, "read on the engine-open thread (the app's)")];
    let mut failed = Vec::new();
    for (background, why_row) in rows {
        let files = Files { garbled: true, ..Files::default() };
        let e = RustEngine::open(Arc::new(files), RsStart { background, ..start(None) });
        let mut check = |ok: bool, what: String| {
            if !ok {
                failed.push(format!("{why_row}: {what}"));
            }
        };
        e.set_settings(rs_settings(&dump_settings())).unwrap();
        let why = e.make(time(), im::PINYIN.into()).unwrap_err();
        check(matches!(&why, EngineError::Data { file, .. } if file == files::PINYIN_DATA), format!("{why:?}"));
        let again = e.set_settings(rs_settings(&dump_settings()));
        check(again == Err(why.clone()), format!("settings {again:?}"));
        let warmed = e.warm_up();
        check(warmed == Err(why), format!("warm up {warmed:?}"));
        // the host's close of an engine that did not open: done, nothing counted for it, Closed after
        check(e.close_engine() == Ok(()), "closed".into());
        check(e.make(time(), im::PINYIN.into()) == Err(EngineError::Closed), "Closed after".into());
        check(e.panics() == 0, format!("{} panics", e.panics()));
    }
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn what_was_told_as_the_engine_failed_is_handed_over_at_the_next_door() {
    let files = Arc::new(Files { garbled: true, ..Files::default() });
    let e = RustEngine::open(files.clone(), start(None));
    assert!(e.make(time(), im::PINYIN.into()).is_err());
    // told on the engine's thread as its making went wrong, kept till a door ends
    e.tells.tell(Told::Error(ErrorKind::Data, "told as it failed".into()));
    assert!(e.make(time(), im::PINYIN.into()).is_err());
    assert!(files.errors.lock().unwrap().iter().any(|(_, m)| m == "told as it failed"));
}

#[test]
fn closed_before_any_door_needed_the_data_nothing_is_read() {
    let files = Arc::new(Files::default());
    let e = RustEngine::open(files.clone(), RsStart { background: true, ..start(None) });
    e.set_settings(rs_settings(&dump_settings())).unwrap();
    assert_eq!(e.close_engine(), Ok(()));
    assert!(!made(&e));
    assert_eq!(e.make(time(), im::PINYIN.into()), Err(EngineError::Closed));
}

// the large models read are counted for the whole process: these tests read them one at a time
static MODELS_READ: Mutex<()> = Mutex::new(());

#[test]
fn english_character_info_and_the_models_are_read_at_their_first_ask() {
    let _one = MODELS_READ.lock().unwrap_or_else(|e| e.into_inner());
    let e = RustEngine::open(Arc::new(Files { models: true, ..Files::default() }), start(None));
    let mut medium = rs_settings(&dump_settings());
    medium.model_level = "MEDIUM".into();
    e.set_settings(medium.clone()).unwrap();
    // [english, char info, small model, large model]
    assert_eq!(e.mapped().unwrap().len(), 5, "mapped at the start: {:?}", e.mapped());
    for c in "nihao".chars() {
        key(&e, c);
    }
    assert_eq!(read(&e), [false, false, true, false], "pinyin at medium: the small model alone");
    while e.warm_up().unwrap() {}
    assert_eq!(read(&e), [false, false, true, false], "nothing warmed that the fields have not asked");

    let mut high = medium;
    high.model_level = "HIGH".into();
    e.set_settings(high).unwrap();
    assert!(e.warm_up().unwrap() || read(&e)[3], "high's large model, a piece of its own");
    while e.warm_up().unwrap() {}
    assert!(read(&e)[3]);

    e.on_event(time(), im::ENGLISH.into(), event::CHAR, 'h' as i32, true, None).unwrap();
    assert_eq!(read(&e), [true, false, true, true], "English read for its first key; character info never asked");
    assert_eq!(crate::large_models(), 1);
    // what its first key left unmade, warmed after
    assert!(warmed(&e));
    // iOS closes the engine at a memory warning by this count: it goes back down
    e.close_engine().unwrap();
    assert!(e.await_writes(5000));
    assert_eq!(crate::large_models(), 0);
}

#[test]
fn english_a_model_or_the_strokes_that_do_not_read_are_told_once_and_the_rest_types_on() {
    let _one = MODELS_READ.lock().unwrap_or_else(|e| e.into_inner());
    for damaged in [&[files::ENGLISH_DATA][..], &[files::SENTENCE_MODEL], &[files::LARGE_MODEL], &[files::STROKE_DATA]]
    {
        let files = Arc::new(Files { models: true, damaged, ..Files::default() });
        let e = RustEngine::open(files.clone(), start(None));
        let mut high = rs_settings(&dump_settings());
        high.model_level = "HIGH".into();
        e.set_settings(high).unwrap();
        for _ in 0..2 {
            for c in "ni".chars() {
                assert!(!key(&e, c).candidates.is_empty());
            }
            e.on_event(time(), im::PINYIN.into(), event::RESET, 0, true, None).unwrap();
            let s = e.on_event(time(), im::ENGLISH.into(), event::CHAR, 't' as i32, true, None).unwrap();
            assert_eq!(s.candidates[0].lossy(), "t");
            e.on_event(time(), im::ENGLISH.into(), event::RESET, 0, true, None).unwrap();
            assert!(warmed(&e));
        }
        let told: Vec<_> = files.errors.lock().unwrap().iter().map(|(_, m)| m.clone()).collect();
        assert!(told.len() == 1 && told[0].contains(damaged[0]), "{damaged:?}: {told:?}");
    }
}

#[test]
fn the_small_model_is_read_apart_from_a_start_past_low_and_not_at_low() {
    // the levels the host sets before the engine is made, the last the one it starts at
    let rows: [(&[&str], bool); 4] =
        [(&["LOW"], false), (&["MEDIUM"], true), (&["HIGH"], true), (&["MEDIUM", "LOW"], false)];
    let typed = |e: &RustEngine| {
        for c in "nihao".chars() {
            key(e, c);
        }
        texts(&e.candidates(im::PINYIN.into(), 0, 10).unwrap())
    };
    let _one = MODELS_READ.lock().unwrap_or_else(|e| e.into_inner());
    let mut failed = Vec::new();
    for (levels, read_small) in rows {
        let open = |background| {
            let e = RustEngine::open(
                Arc::new(Files { models: true, ..Files::default() }),
                RsStart { background, ..start(None) },
            );
            for level in levels {
                e.set_settings(RsSettings { model_level: level.to_string(), ..rs_settings(&dump_settings()) }).unwrap();
            }
            e
        };
        let (apart, here) = (open(true), open(false));
        let ahead = begun_ahead(&apart);
        if ahead != (levels[0] != "LOW") {
            failed.push(format!("{levels:?}: begun ahead {ahead}"));
        }
        if typed(&apart) != typed(&here) {
            failed.push(format!("{levels:?}: typed otherwise than read in place"));
        }
        if read(&apart)[2] != read_small || read(&here)[2] != read_small {
            failed.push(format!("{levels:?}: read {:?}, in place {:?}", read(&apart), read(&here)));
        }
        for e in [&apart, &here] {
            e.close_engine().unwrap();
            assert!(e.await_writes(5000));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn the_records_clock_is_the_doors_on_the_engines_thread_and_the_listeners_elsewhere() {
    let door = NOW - 86_400_000;
    let listener: Arc<dyn EngineListener> = Arc::new(Files::default());
    let clock = Arc::new(DoorClock { now: door.into(), owner: std::thread::current().id(), listener });
    assert_eq!(clock.now(), door, "the door's time");
    let c = clock.clone();
    assert_eq!(std::thread::spawn(move || c.now()).join().unwrap(), NOW, "a compaction's thread: the listener's");
}

#[test]
fn the_kernel_is_sdot_where_the_profiles_self_test_ran_it() {
    let kernel = |name: Option<&str>, tested| {
        let st = RsStart { kernel: name.map(str::to_string), kernel_tested: tested, ..start(None) };
        RustEngine::open(Arc::new(Files::default()), st).kernel()
    };
    let (arm, dot) = (cfg!(target_arch = "aarch64"), youmo_engine_kernel::has_dotprod());
    let reported = if dot { "SDOT" } else { "MLAL" };
    // off arm64 the portable loop alone
    let rows = [
        (Some("SDOT"), true, if arm { "SDOT" } else { "PORTABLE" }, "the profile's self-test trusted"),
        (Some("SDOT"), false, if arm { reported } else { "PORTABLE" }, "no self-test: what the CPU reports"),
        (None, false, if arm { reported } else { "PORTABLE" }, "no profile: what the CPU reports"),
        (Some("MLAL"), true, if arm { "MLAL" } else { "PORTABLE" }, "MLAL kept though SDOT was tested"),
        (Some("PORTABLE"), false, "PORTABLE", "PORTABLE forced"),
    ];
    let failed: Vec<String> = rows
        .iter()
        .filter_map(|&(name, tested, expected, why)| {
            let got = kernel(name, tested);
            (got != expected).then(|| format!("{why}: {name:?} tested {tested}: {got}, not {expected}"))
        })
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn closing_lets_the_voices_characters_go() {
    let e = engine(Arc::new(Files::default()));
    e.voice_chars().unwrap();
    assert!(e.inner.get().unwrap().voice_chars.borrow().is_some());
    e.close_engine().unwrap();
    // a handle dropped off the engine's thread leaks what is left
    assert!(e.inner.get().unwrap().voice_chars.borrow().is_none());
    assert_eq!(e.voice_chars(), Err(EngineError::Closed));
}

#[test]
fn a_sessions_set_picks_as_its_homophones_crossed_at_each_pick() {
    let e = engine(Arc::new(Files::default()));
    let word = |text: &str, pinyin: &str| RsUserWord {
        text: text.into(),
        pinyin: pinyin.into(),
        kind: RsUserWordKind::Added,
        count: 1.0,
        never_corrected: false,
        last_used: 0,
        idle: 0,
        order: 0,
        voice_always: false,
        table: "".into(),
    };
    let h = e.voice_homophones(vec![word("拟好", "ni'hao"), word("你号", "ni'hao")]).unwrap();
    let set = e.voice_set(h.clone()).unwrap();
    for text in ["你好", "拟好", "你号啊"] {
        let each = e.voice_pick(h.clone(), text.into(), "".into(), Vec::new()).unwrap();
        assert_eq!(e.voice_pick_in(set.clone(), text.into(), "".into(), Vec::new()).unwrap(), each, "{text}");
    }
}

#[test]
fn a_merged_file_made_again_lets_the_earlier_ones_pages_go_which_still_read() {
    let dir = tempdir("merged-pages");
    let path = dir.join("merged.ymd");
    let (first, second) = (merged_file("甲乙 jia'yi 0", "s1"), merged_file("乙甲 yi'jia 0", "s2"));
    std::fs::write(&path, &first).unwrap();
    let merged = owner::Merged::over(Arc::new(Files::default()));
    let p = path.to_string_lossy();
    let old = merged.map(&p).unwrap();
    std::fs::write(dir.join("merged.ymd.tmp"), &second).unwrap();
    std::fs::rename(dir.join("merged.ymd.tmp"), &path).unwrap();
    let new = merged.map(&p).unwrap();
    assert_eq!(merged.released(), 1);
    assert_eq!(&old[..], &first[..], "read again from the file it maps");
    assert_eq!(&new[..], &second[..]);
    assert_eq!(merged.map(&p).unwrap().as_ptr(), new.as_ptr(), "the same file: its mapping");
    assert_eq!(merged.released(), 1);
}

#[test]
fn a_blob_let_go_by_the_engine_is_unmapped_and_mapped_again_at_its_next_ask() {
    let files = Arc::new(Files::default());
    let blobs = owner::FdBlobs::new(files.clone());
    let name = "engine/emoji.data";
    let opened = || files.opened.lock().unwrap().iter().filter(|p| *p == name).count();
    let held = blobs.load(name).unwrap();
    let again = blobs.load(name).unwrap();
    assert_eq!((opened(), again.as_ptr()), (1, held.as_ptr()), "held: mapped once");
    drop((held, again));
    assert!(!blobs.holds(name), "let go with the engine's last hold");
    assert!(!blobs.load(name).unwrap().is_empty());
    assert_eq!(opened(), 2);
    assert_eq!(blobs.names(), [name], "the self-check names it still");
}

// a restored backup's learning that does not read: set aside and told by a kind of its own, so the host says it
// @Uat("PR-76")
#[test]
fn a_stash_that_does_not_read_is_set_aside_and_told_apart() {
    use youmo_engine::learn::backup::restore_stash;
    let dir = tempdir("stash");
    let stash = dir.join(restore_stash::DIR).join("1000");
    std::fs::create_dir_all(&stash).unwrap();
    std::fs::write(stash.join(restore_stash::BACKUP), [1, 2, 3]).unwrap();
    let files = Arc::new(Files::default());
    let e = RustEngine::open(files.clone(), start(Some(dir.to_string_lossy().into())));
    e.set_settings(rs_settings(&dump_settings())).unwrap();
    key(&e, 'n');
    e.close_engine().unwrap();
    assert!(e.await_writes(5000));
    let told: Vec<_> = files.errors.lock().unwrap().iter().filter(|(_, m)| m.contains("set aside")).cloned().collect();
    assert_eq!(told.iter().map(|(k, _)| *k).collect::<Vec<_>>(), [ErrorKind::RestoreUnreadable], "{told:?}");
    assert!(dir.join(restore_stash::UNREADABLE).is_dir());
    assert!(!stash.exists());
}

// what undoing a whole restore asks: the 退回恢复前 copy is its own only where its stash alone was merged since
#[test]
fn the_copy_before_a_restore_lists_the_stashes_merged_since() {
    use youmo_engine::learn::backup::{backups, restore_stash};
    let dir = tempdir("stashes");
    let listed = |stashes: &[&str], then: Option<RsBackupOp>| {
        for s in stashes {
            let stash = dir.join(restore_stash::DIR).join(s);
            std::fs::create_dir_all(&stash).unwrap();
            std::fs::write(stash.join("learn.log"), youmo_engine::learn::records::FORMAT.header()).unwrap();
        }
        let e = RustEngine::open(Arc::new(Files::default()), start(Some(dir.to_string_lossy().into())));
        e.set_settings(rs_settings(&dump_settings())).unwrap();
        key(&e, 'n');
        if let Some(op) = then {
            e.learning(time(), None, RsLearningOp::Backup { op }, None, None).unwrap();
        }
        e.close_engine().unwrap();
        assert!(e.await_writes(5000));
        assert!(!dir.join(restore_stash::DIR).exists(), "merged");
        let kept = dir.join(backups::DIR);
        assert_eq!(kept.join(backups::BEFORE_RESTORE).exists(), kept.join(backups::BEFORE_RESTORE_STASHES).exists());
        std::fs::read(kept.join(backups::BEFORE_RESTORE_STASHES)).map(|b| backups::parse_stashes(&b)).ok()
    };
    assert_eq!(listed(&["1000"], None), Some(vec![1000]));
    assert_eq!(listed(&[], None), Some(vec![1000]));
    assert_eq!(listed(&["2000", "3000"], None), Some(vec![1000, 2000, 3000]), "one copy, from before all three");
    assert_eq!(listed(&[], Some(RsBackupOp::Revert)), None);
    assert_eq!(backups::parse_stashes(b"1000\nx\n"), Vec::<i64>::new());
}

// @Uat("LC-41")
#[test]
fn a_panic_opening_is_broken() {
    let at_start = Arc::new(Files { panic_opening: true, ..Files::default() });
    let e = RustEngine::open(at_start.clone(), start(None));
    assert!(e.broken(), "a panic as the files open");
    assert!(matches!(e.withheld("你".into()), Err(EngineError::Panic { .. })));
    assert_eq!(e.panics(), 1);
    assert!(at_start.logged().iter().any(|l| l.starts_with("the engine panicked opening")));

    // pinyin read on a thread of its own, panicking there: found as the first door builds the engine
    let files = Arc::new(Files::default());
    let e = engine(files.clone());
    assert!(!e.broken());
    e.inner.get().unwrap().unbuilt.borrow_mut().as_mut().unwrap().pinyin =
        PinyinRead::Apart(std::thread::spawn(|| -> Read { panic!("reading pinyin") }));
    assert!(matches!(e.withheld("你".into()), Err(EngineError::Panic { .. })));
    assert!(e.broken(), "read on any thread");
    assert!(std::thread::scope(|s| s.spawn(|| e.broken()).join().unwrap()));
    assert!(matches!(e.make(time(), im::PINYIN.into()), Err(EngineError::Panic { .. })), "every door after");
}

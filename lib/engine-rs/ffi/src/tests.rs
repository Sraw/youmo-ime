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
use youmo_engine::runtime::assets::files;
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
struct Files {
    prefix: usize,
    logs: Mutex<Vec<String>>,
    errors: Mutex<Vec<(ErrorKind, String)>>,
    opened: Mutex<Vec<String>>,
    scratch: Option<PathBuf>,
    // a region longer than the file, as a length read from a file since renamed over the one opened
    overlong: bool,
    unkept: AtomicU32,
}

impl EngineListener for Files {
    fn open(&self, path: String) -> Opened {
        self.opened.lock().unwrap().push(path.clone());
        let file = if path == files::PINYIN_DATA {
            parity().join("fixture.data")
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

fn start(user_dir: Option<String>) -> RsStart {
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
        time: time(),
    }
}

fn rs_settings(s: &EngineSettings) -> RsSettings {
    RsSettings {
        shuangpin: s.shuangpin.clone(),
        shuangpin_keys_shown: s.shuangpin_keys_shown,
        shuangpin_unpaired_slips: s.shuangpin_unpaired_slips,
        fuzzy: s.fuzzy.iter().map(|f| f.name().to_string()).collect(),
        typos: s.typos,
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
        candidate_reading: s.candidate_reading.key().to_uppercase(),
        stroke_singles: s.stroke_singles,
        wubi98: s.wubi98,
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

#[test]
fn typing_answers_as_the_core_over_an_asset_at_an_offset() {
    let dir = tempdir("offset");
    let files = Arc::new(Files { prefix: 4099, scratch: Some(dir), ..Files::default() });
    let e = engine(files.clone());
    let mut s = None;
    for c in "ni".chars() {
        s = Some(key(&e, c));
    }
    let shown = e.candidates(im::PINYIN.into(), 0, 10).unwrap();
    let (core, preedit) = core_answers("ni");
    assert_eq!(texts(&shown), core);
    assert_eq!(s.unwrap().preedit.lossy(), preedit);
    assert!(!core.is_empty());
    e.close_engine().unwrap();
    assert_eq!(e.candidates(im::PINYIN.into(), 0, 1), Err(EngineError::Closed));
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
            // a callback under a call on the lent engine finds none lent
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
    assert_eq!(seen[0], "Err(Reentry)", "{seen:?}");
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

#[test]
fn a_callback_with_nothing_lent_is_refused_not_a_panic() {
    let files = Arc::new(Files::default());
    let e = engine(files);
    let calls = Arc::new(Calls(Mutex::new(Some(Arc::downgrade(&e))), Mutex::new(Vec::new())));
    for c in "ni".chars() {
        key(&e, c);
    }
    let on = RsOnCandidate { act: RsCandidateAct::Menu, index: 0, text: "不是它".into() };
    let _ = e.learning(time(), Some(im::PINYIN.into()), RsLearningOp::OnCandidate { on }, Some(calls.clone()), None);
    let seen = calls.1.lock().unwrap().clone();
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

fn tempdir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("youmo-ffi-{}-{name}-{:?}", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn settings_cross_by_the_kotlin_entries_names() {
    let mut s = rs_settings(&dump_settings());
    s.model_level = "MEDIUM".into();
    s.candidate_reading = "ZHUYIN".into();
    s.fuzzy = vec!["Z_ZH".into(), "AN_ANG".into()];
    s.tables.insert("wubi".into(), RsTableSettings { key_labels: Some("ROOTS".into()), ..RsTableSettings::default() });
    s.nine_keys = RsNineKeys::Named { name: "g14".into() };
    let e: EngineSettings = (&s).into();
    assert_eq!(e.model_level, youmo_engine::runtime::settings::ModelLevel::Medium);
    assert_eq!(e.candidate_reading, youmo_engine::reading::ReadingStyle::Zhuyin);
    assert_eq!(e.fuzzy.iter().map(|f| f.name()).collect::<Vec<_>>(), ["Z_ZH", "AN_ANG"]);
    assert_eq!(e.tables["wubi"].key_labels.as_deref(), Some("ROOTS"));
    assert_eq!(&e.nine_keys, youmo_engine::pinyin::NineKeyLetters::g14());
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
    }
}

// the merged file the engine reads now: its stamp, none when unknown
fn merged_stamp(e: &RustEngine) -> Option<String> {
    e.call(None, |e, _| e.lexicon().borrow_mut().dictionary().map(|f| f.stamp.clone())).unwrap()
}

fn merged_mapped(e: &RustEngine) -> usize {
    e.inner.get().unwrap().door.cell.borrow().as_ref().unwrap().mapped().merged.count()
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
    let threads: Vec<Arc<background::Background>> = [&e.bg, &e.warm].into_iter().flatten().cloned().collect();
    assert_eq!(threads.len(), 2);
    std::thread::spawn(move || drop(e)).join().unwrap();
    let until = std::time::Instant::now() + Duration::from_secs(10);
    while !threads.iter().all(|b| b.ended()) && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(threads.iter().all(|b| b.ended()), "both threads ended");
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
    let r = e.voice_pick(h, "你好".into(), "".into(), Vec::new());
    assert!(matches!(r, Err(EngineError::Panic { .. })), "{r:?}");
    assert_eq!(e.panics(), 1);
    let h = RsHomophones { words: Vec::new(), own: Vec::new(), added: 1 };
    assert!(matches!(e.voice_pick(h, "你".into(), "".into(), Vec::new()), Err(EngineError::Panic { .. })));
    assert_eq!(e.panics(), 2);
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

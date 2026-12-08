//! The typist over the parity fixture packed as a resource pack: what each key gives the field, learning kept
//! across opens, and the marks typed for keys the engine leaves.

use crate::opener::Opener;
use crate::typist::{
    IN_CLOSE, Key, LearnedWord, OpenError, PhraseLine, Reply, StoreLock, Typist, WordKind, WordPut, is_phrase_key,
    nine_key, phrases_of, phrases_text, syllable, word_reads,
};
use std::fs::{File, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use youmo_engine::PinyinData;
use youmo_engine::pinyin::Fuzzy;
use youmo_engine::runtime::dump::{DumpBlobs, with_engines};
use youmo_engine::runtime::im;
use youmo_engine::runtime::keyboard::event;
use youmo_engine::runtime::settings::EngineSettings;
use youmo_pack::testing::{scratch, stored_zip};

const ZONE: i32 = 8 * 3_600_000;
const NOW: Duration = Duration::ZERO;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data")
}

fn pack(name: &str) -> PathBuf {
    let p = scratch(name).join("text.youmopack");
    let data = std::fs::read(fixture()).unwrap();
    std::fs::write(&p, stored_zip(&[("manifest.json", b"{}"), ("engine/pinyin.data", &data)])).unwrap();
    p
}

fn typed(t: &mut Typist, keys: &str) -> Reply {
    let mut last = Reply::default();
    for c in keys.chars() {
        last = t.key(Key::Char(c), true).unwrap();
    }
    last
}

// the core's first page for [keys] over the same file, its settings the engine's defaults
fn core_page(keys: &str) -> Vec<String> {
    core_page_with(keys, Default::default())
}

fn core_page_with(keys: &str, settings: EngineSettings) -> Vec<String> {
    let buf = std::fs::read(fixture()).unwrap();
    let data = PinyinData::open(&buf, true).unwrap();
    with_engines(&data, &DumpBlobs(None), |e| {
        e.set_settings(settings);
        let mut s = None;
        for c in keys.chars() {
            s = Some(e.on_event(im::PINYIN, event::CHAR, c as i32, true, None));
        }
        s.unwrap().candidates.iter().map(|c| String::from_utf16_lossy(c)).collect()
    })
}

#[test]
fn letters_show_the_cores_page_and_space_commits_its_first() {
    let mut t = Typist::open(&pack("page"), None, ZONE, NOW).unwrap();
    let shown = typed(&mut t, "ni");
    assert_eq!(shown.preedit, "ni");
    assert_eq!(shown.candidates, core_page("ni"));
    let first = shown.candidates[0].clone();
    let r = t.key(Key::Space, true).unwrap();
    assert_eq!((r.commit, r.preedit, r.candidates.is_empty()), (first, String::new(), true));
}

#[test]
fn a_tap_picks_on_the_page_shown_after_paging() {
    let mut t = Typist::open(&pack("pick"), None, ZONE, NOW).unwrap();
    let first_page = typed(&mut t, "n");
    assert!(first_page.has_next_page);
    let next = t.key(Key::PageDown, true).unwrap();
    assert!(next.has_previous_page && !next.candidates.is_empty());
    assert_ne!(next.candidates, first_page.candidates);
    assert_eq!(t.pick(0, true).unwrap().commit, next.candidates[0]);
}

#[test]
fn the_whole_list_runs_on_past_the_page_and_picks_by_its_own_count() {
    let mut t = Typist::open(&pack("whole"), None, ZONE, NOW).unwrap();
    let page = typed(&mut t, "n").candidates;
    let whole = t.candidates(0, 100).unwrap();
    assert!(whole.len() > page.len() && whole.starts_with(&page));
    let next = t.key(Key::PageDown, true).unwrap();
    assert_eq!(t.candidates(0, 100).unwrap(), whole, "the same list whatever page is shown");
    assert!(!next.candidates.is_empty());
    let at = page.len();
    assert_eq!(t.pick_at(at as i32, true).unwrap().commit, whole[at]);
}

#[test]
fn the_nine_keys_spell_by_digits_and_pick_a_syllable() {
    let mut t = Typist::open(&pack("nine"), None, ZONE, NOW).unwrap();
    t.set_nine(true).unwrap();
    t.key(Key::Char(nine_key(6).unwrap()), true).unwrap();
    let r = t.key(Key::Char(nine_key(4).unwrap()), true).unwrap();
    assert!(!r.candidates.is_empty() && r.syllables.contains(&"ni".to_string()), "{r:?}");
    let at = r.syllables.iter().position(|s| s == "ni").unwrap() as i32;
    let picked = t.key(Key::Char(syllable(at, r.syllables_id).unwrap()), true).unwrap();
    assert!(picked.preedit.starts_with("ni"), "{picked:?}");
    assert_eq!((nine_key(10), syllable(-1, 0)), (None, None));
    // back to letters: what was typed is dropped
    assert_eq!(t.set_nine(false).unwrap().preedit, "");
    assert_eq!(typed(&mut t, "ni").preedit, "ni");
}

#[test]
fn keys_the_engine_leaves_are_done_for_the_field() {
    let mut t = Typist::open(&pack("left"), None, ZONE, NOW).unwrap();
    let r = t.key(Key::Backspace, true).unwrap();
    assert!(r.handed_back && r.delete_before == 0, "the keyboard deletes it after the commit, as Android's app");
    assert_eq!(t.key(Key::Space, true).unwrap().commit, " ");
    assert!(t.key(Key::Enter, true).unwrap().handed_back);
    assert_eq!(t.key(Key::Char(','), true).unwrap().commit, "，");
    assert_eq!(t.key(Key::Char('3'), true).unwrap().commit, "3");
    assert_eq!(t.key(Key::Char('.'), true).unwrap().commit, "。", "after a digit too, as Android's default");
    // composing: Backspace takes a letter, Enter commits the letters, a mark commits the first candidate before it
    typed(&mut t, "ni");
    let r = t.key(Key::Backspace, true).unwrap();
    assert_eq!((r.preedit.as_str(), r.delete_before), ("n", 0));
    assert_eq!(t.key(Key::Enter, true).unwrap().commit, "n");
    let first = typed(&mut t, "ni").candidates[0].clone();
    assert_eq!(t.key(Key::Char('.'), true).unwrap().commit, format!("{first}。"));
}

#[test]
fn reset_drops_what_is_typed() {
    let mut t = Typist::open(&pack("reset"), None, ZONE, NOW).unwrap();
    typed(&mut t, "ni");
    let r = t.reset().unwrap();
    assert_eq!((r.commit.as_str(), r.preedit.as_str()), ("", ""));
    assert_eq!(t.key(Key::Space, true).unwrap().commit, " ");
}

fn rank_after(p: &Path, dir: &Path, word: &str) -> usize {
    let mut t = Typist::open(p, Some(dir), ZONE, NOW).unwrap();
    let at = typed(&mut t, "ni").candidates.iter().position(|c| c == word).unwrap();
    t.close(5000).unwrap();
    at
}

#[test]
fn a_pick_is_learned_into_the_user_directory_and_kept_across_opens() {
    let p = pack("learn");
    let dir = scratch("learn-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    // the fifth is a whole reading (乯i); the last two cover the n alone and leave the i to type on
    let was = 4;
    let word = typed(&mut t, "ni").candidates[was].clone();
    assert_eq!(t.pick(was as i32, true).unwrap().commit, word);
    assert!(t.close(5000).unwrap());
    assert!(dir.join("learn.log").exists(), "learn.log written");
    assert!(rank_after(&p, &dir, &word) < was);
    // nothing learned in a field that must not be
    let other = scratch("learn-off");
    let mut t = Typist::open(&p, Some(&other), ZONE, NOW).unwrap();
    typed(&mut t, "ni");
    t.pick(was as i32, false).unwrap();
    t.close(5000).unwrap();
    assert_eq!(rank_after(&p, &other, &word), was);
}

// a word in no dictionary, made of two picks, twice: the user's own word, what the word page lists as learned
fn make_a_word(t: &mut Typist) -> String {
    let mut made = String::new();
    for _ in 0..2 {
        // 亭 for wo, then 乩 for men: 亭乩 is not on the first page as a word
        let at = |r: &Reply, c: &str| r.candidates.iter().position(|x| x == c).unwrap() as i32;
        let shown = typed(t, "women");
        let rest = t.pick(at(&shown, "亭"), true).unwrap();
        made = t.pick(at(&rest, "乩"), true).unwrap().commit;
    }
    made
}

#[test]
fn a_learned_word_is_listed_and_forgotten_for_the_next_open() {
    let p = pack("words");
    let dir = scratch("words-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    let made = make_a_word(&mut t);
    let learned = t.learned_words().unwrap();
    let w = LearnedWord { text: made, pinyin: "wo men".into() };
    assert_eq!(learned, vec![w.clone()]);
    assert!(t.close(5000).unwrap());
    // the app's word page: another open of the same directory, as the keyboard has let go
    let mut page = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    assert_eq!(page.learned_words().unwrap(), learned, "kept across opens");
    assert!(page.forget(&w.text, &w.pinyin).unwrap());
    assert!(!page.forget(&w.text, &w.pinyin).unwrap(), "forgotten already");
    assert!(page.close(5000).unwrap());
    let t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    assert_eq!(t.learned_words().unwrap(), Vec::<LearnedWord>::new());
}

#[test]
fn one_open_at_a_time_on_a_user_directory() {
    let p = pack("lock");
    let dir = scratch("lock-user");
    let mut first = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    // flock's locks are the open file's, so a second open in this process stands for another process
    let t0 = Instant::now();
    assert_eq!(Typist::open(&p, Some(&dir), ZONE, Duration::from_millis(50)).err(), Some(OpenError::Busy));
    assert!(t0.elapsed() >= Duration::from_millis(50), "waited before giving up");
    // memory alone needs no lock
    assert!(Typist::open(&p, None, ZONE, NOW).is_ok());
    first.close(5000).unwrap();
    let unclosed = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    assert!(Typist::open(&p, Some(&dir), ZONE, NOW).is_err(), "held until closed");
    // only that the lock is let go: the fields dropping would let go of it too; that a drop waits out the writes
    // first is close's (a_close_whose_writes_outlast_it_keeps_the_lock_until_they_end)
    drop(unclosed);
    assert!(Typist::open(&p, Some(&dir), ZONE, NOW).is_ok(), "let go when dropped unclosed");
}

// the lock on [dir] as another process would hold it
fn held(dir: &Path) -> StoreLock {
    let f = File::create(format!("{}.lock", dir.display())).unwrap();
    f.try_lock().unwrap();
    let store = StoreLock::new(Some(f));
    // its engine closed, its writes running
    store.engine_closed();
    store
}

#[test]
fn a_close_whose_writes_outlast_it_keeps_the_lock_until_they_end() {
    let p = pack("keep");
    let dir = scratch("keep-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    // the engine's writes, running until the test ends them
    let ended = Arc::new(AtomicBool::new(false));
    let e = ended.clone();
    let writes = move |ms: u64| {
        let until = Instant::now() + Duration::from_millis(ms);
        while !e.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        e.load(Ordering::SeqCst)
    };
    assert!(!t.close_awaiting(0, writes).unwrap(), "the writes outlast the close");
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(Typist::open(&p, Some(&dir), ZONE, NOW).err(), Some(OpenError::Busy), "kept while they run");
    ended.store(true, Ordering::SeqCst);
    assert!(Typist::open(&p, Some(&dir), ZONE, Duration::from_secs(5)).is_ok(), "let go when they end");
}

#[test]
fn let_go_lets_go_after_the_wait_either_way() {
    let p = pack("letgo");
    let dir = scratch("letgo-user");
    let store = held(&dir);
    let t0 = Instant::now();
    assert!(!store.let_go(Duration::from_millis(30)), "the writes did not end");
    assert!(t0.elapsed() >= Duration::from_millis(30));
    assert!(!store.held());
    assert!(Typist::open(&p, Some(&dir), ZONE, NOW).is_ok());
    assert!(store.let_go(Duration::ZERO), "nothing left to wait for");
}

#[test]
fn an_open_engine_keeps_its_store_through_a_let_go() {
    // as a keyboard told it is to be suspended before its main thread closed the engine: let go of, the close would
    // fold and rename over what another process wrote meanwhile
    let p = pack("open-letgo");
    let dir = scratch("open-letgo-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    typed(&mut t, "ni");
    t.pick(4, true).unwrap();
    let store = t.store();
    let t0 = Instant::now();
    assert!(!store.let_go(Duration::from_millis(30)), "not let go");
    assert!(t0.elapsed() >= Duration::from_millis(30), "waited for a close first");
    assert!(store.held());
    assert_eq!(Typist::open(&p, Some(&dir), ZONE, NOW).err(), Some(OpenError::Busy), "no other process has it");
    assert!(t.key(Key::Char('n'), true).is_ok(), "typing goes on");
    assert!(t.close(5000).unwrap());
    assert!(store.let_go(Duration::ZERO), "closed: nothing left to wait for");
    assert!(Typist::open(&p, Some(&dir), ZONE, NOW).is_ok());
    // during the engine's own close in close (its fold's rename), still not to be let go of
    let dir = scratch("closing-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    let store = t.store();
    let looked = Arc::new(AtomicBool::new(false));
    let (s, l) = (store.clone(), looked.clone());
    IN_CLOSE.with(|probe| {
        *probe.borrow_mut() = Some(Box::new(move || {
            assert!(!s.let_go(Duration::ZERO), "not while the engine closes");
            assert!(s.held());
            l.store(true, Ordering::SeqCst);
        }))
    });
    let closed = t.close(5000);
    IN_CLOSE.with(|probe| probe.borrow_mut().take());
    assert!(closed.unwrap());
    assert!(looked.load(Ordering::SeqCst), "close went through closing");
    assert!(!store.held(), "let go once it closed");
    drop(t);
    // memory alone has no store to keep
    let m = Typist::open(&p, None, ZONE, NOW).unwrap();
    assert!(!m.store().held());
    assert!(m.store().let_go(Duration::ZERO));
}

#[test]
fn a_lock_that_cannot_be_made_for_another_reason_fails_the_open() {
    let root = scratch("nolock-root");
    // a lock whose file cannot be made (here: a link into a directory that is not there), its directory writable
    std::os::unix::fs::symlink("/nonexistent/youmo/engine.lock", root.join("engine.lock")).unwrap();
    let e = Typist::open(&pack("nolock"), Some(&root.join("engine")), ZONE, NOW).err();
    assert!(matches!(e, Some(OpenError::Failed(_))), "{e:?}");
}

#[test]
fn a_user_directory_that_cannot_be_made_learns_in_memory() {
    let t = Typist::open(&pack("nodir"), Some(Path::new("/nonexistent/youmo/engine")), ZONE, NOW).unwrap();
    assert!(!t.keeps() && !t.user_dir_ready());
    assert!(t.take_logs().iter().any(|l| l.starts_with("learning in memory")));
    assert!(!Path::new("/nonexistent/youmo/engine.lock").exists());
}

fn listing(d: &Path) -> Vec<(String, u64)> {
    let mut v: Vec<_> = std::fs::read_dir(d)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (e.file_name().to_string_lossy().into_owned(), e.metadata().unwrap().len())
        })
        .collect();
    v.sort();
    v
}

fn set_mode(paths: &[&Path], mode: u32) {
    for p in paths {
        std::fs::set_permissions(p, Permissions::from_mode(mode)).unwrap();
    }
}

#[test]
fn a_store_that_may_not_be_written_is_read_without_a_lock_and_left_as_it_was() {
    let p = pack("ro");
    let root = scratch("ro-root");
    let dir = root.join("engine");
    std::fs::create_dir(&dir).unwrap();
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    let made = make_a_word(&mut t);
    assert!(t.close(5000).unwrap());
    // as a keyboard without 完全访问 finds the App Group on a device: read-only, no lock made there
    std::fs::remove_file(root.join("engine.lock")).unwrap();
    let files: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    let writable = |on: bool| {
        set_mode(
            &files.iter().filter(|f| f.is_file()).map(PathBuf::as_path).collect::<Vec<_>>(),
            if on { 0o644 } else { 0o444 },
        );
        let dirs: Vec<&Path> = [root.as_path(), dir.as_path()]
            .into_iter()
            .chain(files.iter().filter(|f| f.is_dir()).map(PathBuf::as_path))
            .collect();
        set_mode(&dirs, if on { 0o755 } else { 0o555 });
    };
    writable(false);
    if File::create(root.join("probe")).is_ok() {
        // root ignores the modes: nothing here is read-only
        writable(true);
        eprintln!("skipped: the modes are not enforced for this user");
        return;
    }
    let (before, files) = (listing(&root), listing(&dir));
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    // a learn.log that does not open for appending is not replayed either (the engine's rule: memory alone)
    assert!(!t.learned_words().unwrap().iter().any(|w| w.text == made));
    make_a_word(&mut t);
    typed(&mut t, "ni");
    t.key(Key::Space, true).unwrap();
    t.close(5000).unwrap();
    let after = (listing(&root), listing(&dir));
    writable(true);
    assert_eq!(after, (before, files), "nothing written, no lock made");
}

#[test]
fn a_pack_without_pinyin_does_not_open() {
    let p = scratch("empty").join("text.youmopack");
    std::fs::write(&p, stored_zip(&[("manifest.json", b"{}")])).unwrap();
    let e = Typist::open(&p, None, ZONE, NOW).err().unwrap();
    assert!(e.to_string().contains("pinyin.data"), "{e}");
    assert!(Typist::open(Path::new("/nonexistent/text.youmopack"), None, ZONE, NOW).is_err());
}

#[test]
fn marks_are_the_apps_tables_as_the_host_types_them() {
    let mut t = Typist::open(&pack("marks"), None, ZONE, NOW).unwrap();
    let mut typed = |c: char| t.key(Key::Char(c), true).unwrap().commit;
    // the table's first for its key; a key it has not, itself
    assert_eq!(typed('^'), "……");
    assert_eq!(typed('~'), "～");
    assert_eq!(typed('$'), "$");
    assert_eq!(typed('@'), "@");
    // a pair's halves in turn
    assert_eq!((typed('"'), typed('"'), typed('"')), ("“".into(), "”".into(), "“".into()));
    t.reset().unwrap();
    assert_eq!(t.key(Key::Char('"'), true).unwrap().commit, "“", "a reset starts the pair anew");
    let keys = t.punctuation_keys();
    assert!(keys.contains(&(",".into(), "，".into())) && keys.contains(&("[".into(), "【".into())), "{keys:?}");
    assert_eq!(keys.iter().filter(|(k, _)| k == "[").count(), 1, "a key's first mark alone");
}

#[test]
fn keys_by_name() {
    assert_eq!(Key::named("a"), Some(Key::Char('a')));
    assert_eq!(Key::named("，"), Some(Key::Char('，')));
    assert_eq!(Key::named("space"), Some(Key::Space));
    assert_eq!(Key::named("pageDown"), Some(Key::PageDown));
    assert_eq!(Key::named(""), None);
    assert_eq!(Key::named("shift"), None);
}

// the fixture has no sentence models, so the levels' pages are alike: what is held here is the names
#[test]
fn the_model_level_is_taken_by_its_names_alone_and_typing_goes_on() {
    let mut t = Typist::open(&pack("level"), None, ZONE, NOW).unwrap();
    for level in ["LOW", "MEDIUM", "HIGH"] {
        t.set_model_level(level).unwrap();
    }
    assert!(t.set_model_level("high").is_err(), "the engine would read it as HIGH");
    assert!(t.set_model_level("BOGUS").is_err());
    t.set_model_level("LOW").unwrap();
    assert_eq!(typed(&mut t, "ni").candidates, core_page("ni"));
    assert!(t.mapped().unwrap().iter().any(|m| m.contains("pinyin.data")), "{:?}", t.mapped());
}

#[test]
fn fuzzy_pairs_are_taken_by_their_names_and_read_as_the_core_reads_them() {
    let mut t = Typist::open(&pack("fuzzy"), None, ZONE, NOW).unwrap();
    let fuzzy = EngineSettings { fuzzy: vec![Fuzzy::LN], ..Default::default() };
    let plain = core_page("li");
    let with = core_page_with("li", fuzzy);
    assert_ne!(plain, with, "the fixture reads li apart from ni");
    t.set_settings("HIGH", &["L_N".to_string()]).unwrap();
    assert_eq!(typed(&mut t, "li").candidates, with);
    t.reset().unwrap();
    assert!(t.set_settings("HIGH", &["l_n".to_string()]).is_err(), "the engine would drop it");
    t.set_settings("HIGH", &[]).unwrap();
    assert_eq!(typed(&mut t, "li").candidates, plain);
}

#[test]
fn clearing_what_was_learned_puts_a_pick_back_where_it_was() {
    let p = pack("clear");
    let dir = scratch("clear-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    let was = 4;
    let word = typed(&mut t, "ni").candidates[was].clone();
    t.pick(was as i32, true).unwrap();
    assert!(t.close(5000).unwrap());
    assert!(rank_after(&p, &dir, &word) < was, "learned");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    let at = |t: &mut Typist| typed(t, "ni").candidates.iter().position(|c| *c == word);
    assert!(at(&mut t).unwrap() < was, "learned, in this session");
    t.reset().unwrap();
    assert!(t.clear_learned(false).unwrap());
    assert_eq!(at(&mut t), Some(was), "cleared in the same session, before any close");
    t.reset().unwrap();
    assert!(t.close(5000).unwrap());
    assert_eq!(rank_after(&p, &dir, &word), was, "cleared, and kept cleared across opens");
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let path = e.unwrap().path();
        let into = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_dir(&path, &into);
        } else {
            std::fs::copy(&path, &into).unwrap();
        }
    }
}

#[test]
fn a_clear_is_on_disk_before_any_close_and_one_in_memory_alone_is_not_kept() {
    let p = pack("clear-kill");
    let dir = scratch("clear-kill-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    let was = 4;
    let word = typed(&mut t, "ni").candidates[was].clone();
    t.pick(was as i32, true).unwrap();
    assert!(t.close(5000).unwrap());
    let t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    assert!(t.clear_learned(false).unwrap());
    // the files as a process killed now leaves them
    let killed = scratch("clear-kill-after");
    copy_dir(&dir, &killed);
    drop(t);
    assert_eq!(rank_after(&p, &killed, &word), was, "cleared on disk without a close");
    // in memory alone it clears memory: keeping a request for a store is the platform's, by keeps()
    let m = Typist::open(&p, None, ZONE, NOW).unwrap();
    assert!(!m.keeps());
    assert!(m.clear_learned(false).unwrap());
}

fn files_in(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read(&p).unwrap()))
        .collect();
    v.sort();
    v
}

#[test]
fn a_user_directory_not_writable_at_the_open_is_never_written_by_that_engine() {
    let p = pack("locked");
    let dir = scratch("locked-user");
    let was = 4;
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    let word = typed(&mut t, "ni").candidates[was].clone();
    t.pick(was as i32, true).unwrap();
    assert!(t.close(5000).unwrap());
    let learned = rank_after(&p, &dir, &word);
    assert!(learned < was);
    let kept = files_in(&dir);
    // el2 before the first unlock: a directory this user can neither read nor write
    set_mode(&[&dir], 0o000);
    if std::fs::write(dir.join("probe"), b"").is_ok() {
        set_mode(&[&dir], 0o700);
        eprintln!("skipped: permissions do not hold for this user (root)");
        return;
    }
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    assert!(t.take_logs().iter().any(|l| l.starts_with("learning in memory")));
    assert!(!t.user_dir_ready());
    assert_eq!(typed(&mut t, "ni").candidates.iter().position(|c| *c == word), Some(was), "not read: in memory");
    t.pick(0, true).unwrap();
    // unlocked while it is open: it says so, and its learning still stays in memory
    set_mode(&[&dir], 0o700);
    assert!(t.user_dir_ready());
    typed(&mut t, "ni");
    t.pick(1, true).unwrap();
    assert!(t.close(5000).unwrap());
    assert_eq!(files_in(&dir), kept);
    // opened again, as the keyboard does then: the learning there is read
    assert_eq!(rank_after(&p, &dir, &word), learned);
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    assert!(!t.user_dir_ready(), "nothing waited for");
    t.close(5000).unwrap();
}

#[test]
fn a_pack_that_failed_is_tried_again_only_once_it_changes() {
    let opener = Opener::new();
    let dir = scratch("retry");
    let p = dir.join("text.youmopack");
    std::fs::write(&p, stored_zip(&[("manifest.json", b"{}")])).unwrap();
    assert!(opener.open(&p, None, ZONE, NOW).is_err());
    assert!(opener.open(&p, None, ZONE, NOW).unwrap().is_none(), "the same file: not tried");
    // an import renames a new file over it
    let next = dir.join("text.youmopack.part");
    std::fs::copy(pack("retry-good"), &next).unwrap();
    std::fs::rename(&next, &p).unwrap();
    let opened = opener.open(&p, None, ZONE, NOW).unwrap().unwrap();
    assert!(!opened.keeps(), "no user directory");
}

#[test]
fn a_busy_store_opens_the_engine_on_memory_alone() {
    let p = pack("busy");
    let dir = scratch("busy-user").join("engine");
    let mut holder = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    assert!(holder.keeps());
    let mut opened = Opener::new().open(&p, Some(&dir), ZONE, Duration::ZERO).unwrap().unwrap();
    assert!(!opened.keeps());
    assert!(opened.take_logs().iter().any(|l| l.contains("the learning store is in use")));
    assert!(!typed(&mut opened, "ni").candidates.is_empty(), "types all the same");
    opened.close(5000).unwrap();
    holder.close(5000).unwrap();
    assert!(Opener::new().open(&p, Some(&dir), ZONE, NOW).unwrap().unwrap().keeps());
}

#[test]
fn custom_phrases_are_offered_at_their_place_and_off_ones_not() {
    let p = pack("phrases");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    let before = typed(&mut t, "ni").candidates;
    t.reset().unwrap();
    t.set_phrases("ni,2=你的地址\nni,-1=关掉的\n").unwrap();
    let shown = typed(&mut t, "ni").candidates;
    assert_eq!(shown[1], "你的地址");
    assert_eq!(shown[0], before[0]);
    assert!(!shown.iter().any(|c| c == "关掉的"));
    t.reset().unwrap();
    t.set_phrases("").unwrap();
    assert_eq!(typed(&mut t, "ni").candidates, before, "none: the built-in ones alone");
}

#[test]
fn the_phrase_file_reads_and_writes_as_the_engine_does() {
    let lines = phrases_of("; a comment\nDz,1=北京\ndz,-2=off\nml,1=\n多\n行\nkb,1=\"\"\n");
    let line = |k: &str, o: i32, v: &str| PhraseLine { key: k.into(), order: o, value: v.into() };
    // each key's by order, the keys as the engine lists them
    assert_eq!(lines, vec![line("dz", -2, "off"), line("dz", 1, "北京"), line("kb", 1, ""), line("ml", 1, "多\n行")]);
    assert_eq!(phrases_of(&phrases_text(&lines)), lines);
    assert!(is_phrase_key("dz"));
    assert!(!is_phrase_key("d'z"));
    assert!(!is_phrase_key(""));
}

fn texts_of(t: &Typist, kind: WordKind) -> Vec<(String, String)> {
    t.user_words(kind).unwrap().into_iter().map(|w| (w.text, w.pinyin)).collect()
}

#[test]
fn a_word_added_by_hand_reads_its_own_pinyin_is_typed_and_deleted() {
    let p = pack("added");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    assert!(!typed(&mut t, "women").candidates.iter().any(|c| c == "亭乩"));
    t.reset().unwrap();
    assert_eq!(t.put_word("亭乩", " ", false).unwrap(), WordPut::Put("wo men".into()));
    assert_eq!(texts_of(&t, WordKind::Added), vec![("亭乩".to_string(), "wo men".to_string())]);
    assert!(typed(&mut t, "women").candidates.iter().any(|c| c == "亭乩"));
    t.reset().unwrap();
    let rows = t.user_words(WordKind::Added).unwrap();
    assert_eq!(t.remove_words(WordKind::Learned, &rows).unwrap(), 0, "only of the kind named");
    assert_eq!(t.remove_words(WordKind::Added, &rows).unwrap(), 1);
    assert!(texts_of(&t, WordKind::Added).is_empty());
    assert!(!typed(&mut t, "women").candidates.iter().any(|c| c == "亭乩"));
}

#[test]
fn a_word_whose_pinyin_does_not_read_it_or_is_unknown_is_not_put() {
    let p = pack("unput");
    let t = Typist::open(&p, None, ZONE, NOW).unwrap();
    assert_eq!(t.put_word("亭乩", "wo", false).unwrap(), WordPut::Invalid);
    assert_eq!(t.put_word("abc", "", false).unwrap(), WordPut::Unknown);
    assert!(texts_of(&t, WordKind::Added).is_empty());
    // what the word page fills in for the user to check, none where the dictionary has no reading
    assert_eq!(t.pinyin_of(" 亭乩 ").unwrap(), Some("wo men".to_string()));
    assert_eq!(t.pinyin_of("abc").unwrap(), None);
    assert!(word_reads("亭乩", "wo men"));
    assert!(!word_reads("亭乩", "wo"));
}

// the word pages' mailbox writes its done mark after the op: the op must be on disk by then
#[test]
fn words_put_and_removed_are_kept_across_opens_of_the_user_directory() {
    let p = pack("kept-words");
    let dir = scratch("kept-words-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    assert_eq!(t.put_word("亭乩", "", false).unwrap(), WordPut::Put("wo men".into()));
    assert!(t.close(5000).unwrap());
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    assert_eq!(texts_of(&t, WordKind::Added), vec![("亭乩".to_string(), "wo men".to_string())]);
    let rows = t.user_words(WordKind::Added).unwrap();
    assert_eq!(t.remove_words(WordKind::Added, &rows).unwrap(), 1);
    assert!(t.close(5000).unwrap());
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    assert!(texts_of(&t, WordKind::Added).is_empty());
    t.close(5000).unwrap();
}

#[test]
fn a_blocked_word_is_not_offered_until_shown_again() {
    let p = pack("blocked");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    let first = typed(&mut t, "ni").candidates[0].clone();
    t.reset().unwrap();
    assert_eq!(t.put_word(&first, "ni", true).unwrap(), WordPut::Put("ni".into()));
    assert_eq!(texts_of(&t, WordKind::Blocked), vec![(first.clone(), "ni".to_string())]);
    assert!(!typed(&mut t, "ni").candidates.contains(&first));
    t.reset().unwrap();
    let rows = t.user_words(WordKind::Blocked).unwrap();
    assert_eq!(t.remove_words(WordKind::Blocked, &rows).unwrap(), 1);
    assert_eq!(typed(&mut t, "ni").candidates[0], first);
}

#[test]
fn a_learned_word_is_listed_with_its_uses_and_removed() {
    let p = pack("learned-rows");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    let made = make_a_word(&mut t);
    let rows = t.user_words(WordKind::Learned).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].text.as_str(), rows[0].pinyin.as_str(), rows[0].table.as_str()), (made.as_str(), "wo men", ""));
    assert!(rows[0].count > 0.0);
    assert_eq!(WordKind::named("learned"), Some(WordKind::Learned));
    assert_eq!(WordKind::named("Learned"), None);
    assert_eq!(t.remove_words(WordKind::Learned, &rows).unwrap(), 1);
    assert!(t.user_words(WordKind::Learned).unwrap().is_empty());
}

//! The typist over the parity fixture packed as a resource pack: what each key gives the field, learning kept
//! across opens, and the marks typed for keys the engine leaves.

use crate::common_words::{common_word, common_words_of, common_words_text};
use crate::opener::Opener;
use crate::rare_chars::{Group, RarePage, Row, Search};
use crate::typist::{
    IN_CLOSE, ItemList, ItemRow, Key, LearnedWord, OpenError, PhraseLine, Reply, StoreLock, Typist, WordKind, WordPage,
    WordPut, is_phrase_key, nine_key, phrases_of, phrases_text, stroke_key, syllable, word_reads,
};
use crate::word_files::{
    BatchRow, ImportDone, MAX_LEARNED, MAX_LINES, MAX_TEXT, MAX_WORDS, Prepared, Refusal, charset_shown, prepare,
};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use youmo_board::toolbar::Button;
use youmo_engine::PinyinData;
use youmo_engine::data::Level;
use youmo_engine::pinyin::{Fuzzy, ZhuyinKeys};
use youmo_engine::runtime::dump::{DumpBlobs, with_engines};
use youmo_engine::runtime::im;
use youmo_engine::runtime::keyboard::event;
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::stroke::FilterAct;
use youmo_engine::user::dictionary_format::Reason;
use youmo_engine_ffi::{
    RsCandidateAct, RsCode, RsLearningOp, RsLearningResult, RsListedItem, RsNineKeys, RsOnCandidate, RsPlatformFacts,
    Time, Utf16,
};
use youmo_pack::testing::{scratch, stored_zip};

mod addresses;
mod flipped_habits;
mod old_order;
mod saving;
mod word_pages;

pub(crate) const ZONE: i32 = 8 * 3_600_000;
// not zero: a child process another test starts holds a copy of every lock until it execs
pub(crate) const NOW: Duration = Duration::from_millis(500);

pub(crate) fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data")
}

pub(crate) fn pack(name: &str) -> PathBuf {
    let p = scratch(name).join("text.youmopack");
    let data = std::fs::read(fixture()).unwrap();
    std::fs::write(&p, stored_zip(&[("manifest.json", b"{}"), ("engine/pinyin.data", &data)])).unwrap();
    p
}

impl Typist {
    /// [Typist::pick] of what is shown there now.
    pub(crate) fn pick_nth(&mut self, index: i32, learning: bool) -> Result<Reply, String> {
        let text = self.shown_now().candidates.get(index as usize).cloned().unwrap_or_default();
        self.pick(index, &text, learning)
    }

    pub(crate) fn pick_nth_of_all(&mut self, index: i32, learning: bool) -> Result<Reply, String> {
        let text = self.candidates(index, 1)?.pop().unwrap_or_default();
        self.pick_at(index, &text, learning)
    }
}

pub(crate) fn typed(t: &mut Typist, keys: &str) -> Reply {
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
    assert_eq!(t.pick_nth(0, true).unwrap().commit, next.candidates[0]);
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
    assert_eq!(t.pick_nth_of_all(at as i32, true).unwrap().commit, whole[at]);
}

// the finger was on its way to a word as the next key changed the list
#[test]
fn a_pick_of_a_word_no_longer_there_does_nothing() {
    for whole in [false, true] {
        let mut t = Typist::open(&pack("stale"), None, ZONE, NOW).unwrap();
        if whole {
            t.show_whole_list().unwrap();
        }
        let seen = typed(&mut t, "n").candidates;
        let now = typed(&mut t, "i");
        let at = (0..now.candidates.len()).find(|&i| seen[i] != now.candidates[i]).expect("a list that changes");
        let stale = [(at, seen[at].as_str()), (at, ""), (500, seen[at].as_str())];
        for (at, text) in stale {
            assert_eq!(t.pick(at as i32, text, true).unwrap(), now, "{at} {text}");
            assert_eq!(t.pick_at(at as i32, text, true).unwrap(), now, "{at} {text}");
        }
        assert_eq!(t.pick(at as i32, &now.candidates[at], true).unwrap().commit, now.candidates[at]);
        assert_eq!(t.learned_words().unwrap(), []);
    }
}

#[test]
fn the_whole_lists_first_ones_come_with_how_many_there_are_and_what_space_takes() {
    let mut t = Typist::open(&pack("bar"), None, ZONE, NOW).unwrap();
    t.show_whole_list().unwrap();
    assert_eq!(t.shown_now().total, 0);
    let few = typed(&mut t, "ni");
    assert_eq!(few.candidates, t.candidates(0, 1000).unwrap());
    assert_eq!(few.total as usize, few.candidates.len());
    assert!(few.candidates.len() > core_page("ni").len(), "past the engine's page");
    assert_eq!((few.lead, few.lead_in, few.predicting), (0, 0, false));
    assert_eq!(t.commit_first(true).unwrap().commit, few.candidates[0]);
    t.quick_phrase(true).unwrap();
    let many = typed(&mut t, "\\");
    let all = t.candidates(0, 1000).unwrap();
    assert!(all.len() > 16 && all[..16] == many.candidates, "{many:?}");
    assert_eq!(many.total as usize, all.len());
    assert_eq!(t.pick(20, &all[20], true).unwrap().commit, all[20]);
}

// @Uat("PY-134")
#[test]
fn the_cross_puts_predictions_away_and_keeps_what_came_before() {
    let pair = |away: fn(&mut Typist) -> Result<Reply, String>| {
        let mut t = Typist::open(&pack("cross"), None, ZONE, NOW).unwrap();
        t.show_whole_list().unwrap();
        let mut word = |keys: &str| {
            typed(&mut t, keys);
            let r = t.key(Key::Space, true).unwrap();
            let put_away = away(&mut t).unwrap();
            assert!(put_away.candidates.is_empty() && !put_away.predicting, "{put_away:?}");
            r
        };
        let first = word("ni").commit;
        for _ in 0..5 {
            word("hao");
            word("ni");
        }
        let r = word("hao");
        assert!(r.predicting && r.lead == -1 && r.total == r.candidates.len() as i32, "{r:?}");
        r.candidates.contains(&first)
    };
    assert!(pair(Typist::drop_predictions), "the two words typed one after the other");
    assert!(!pair(Typist::reset), "what a reset forgets");
}

/// The first of what may come next is not what is typed: a character swiped after a word goes in alone.
// @Uat("KB-489")
#[test]
fn a_picked_character_takes_no_prediction_with_it() {
    let mut t = Typist::open(&pack("picked-next"), None, ZONE, NOW).unwrap();
    for name in ["picked:3", "picked:i", "picked:keypad:3"] {
        typed(&mut t, "hao");
        assert!(t.pick_nth(0, true).unwrap().predicting);
        let r = t.key(Key::named(name).unwrap(), true).unwrap();
        assert_eq!((r.commit, r.predicting), (name[name.len() - 1..].to_string(), false));
    }
}

#[test]
fn where_space_takes_a_prediction_it_is_told_which_and_when() {
    let mut t = Typist::open(&pack("space"), None, ZONE, NOW).unwrap();
    t.show_whole_list().unwrap();
    t.set_options("LOW", &[("SpacePicksPrediction".into(), "True".into())]).unwrap();
    typed(&mut t, "hao");
    let r = t.pick_nth(0, true).unwrap();
    assert!(r.predicting && r.lead >= 0 && r.lead_in > 0, "{r:?}");
}

#[test]
fn candidate_readings_come_one_a_character_when_asked() {
    let mut t = Typist::open(&pack("readings"), None, ZONE, NOW).unwrap();
    assert!(typed(&mut t, "hao").readings.is_empty(), "候选词注音 off");
    t.reset().unwrap();
    t.set_options("HIGH", &options(&[("CandidateReading", "Pinyin")])).unwrap();
    let r = typed(&mut t, "hao");
    assert_eq!(r.readings.len(), r.candidates.len(), "{r:?}");
    assert_eq!(r.readings[0].len(), r.candidates[0].chars().count(), "{r:?}");
    assert!(r.readings[0][0].starts_with('h'), "{r:?}");
}

#[test]
fn the_nine_keys_spell_by_digits_and_pick_a_syllable() {
    let mut t = Typist::open(&pack("nine"), None, ZONE, NOW).unwrap();
    t.set_nine(true).unwrap();
    t.key(Key::Char(nine_key(6).unwrap()), true).unwrap();
    let r = t.key(Key::Char(nine_key(4).unwrap()), true).unwrap();
    assert!(!r.candidates.is_empty() && r.syllables.contains(&"ni".to_string()), "{r:?}");
    // the key's letters come after, said apart from a syllable spelt alike; the rest as shown
    let said = |s: &str| r.syllables_said[r.syllables.iter().position(|x| x == s).unwrap()].clone();
    assert_eq!((said("M"), said("ni")), ("字母 M".to_string(), "ni".to_string()), "{r:?}");
    let at = r.syllables.iter().position(|s| s == "ni").unwrap() as i32;
    let picked = t.key(Key::Char(syllable(at, r.syllables_id).unwrap()), true).unwrap();
    assert!(picked.preedit.starts_with("ni"), "{picked:?}");
    assert_eq!((nine_key(10), syllable(-1, 0)), (None, None));
    // back to letters: what was typed is dropped
    assert_eq!(t.set_nine(false).unwrap().preedit, "");
    assert_eq!(typed(&mut t, "ni").preedit, "ni");
}

// @Uat("T9-97")
#[test]
fn the_nine_keys_spell_by_the_users_letters() {
    let mut t = Typist::open(&pack("nine-letters"), None, ZONE, NOW).unwrap();
    t.set_nine_letters("abcn,defi,gh,jkl,mo,pqrs,tuv,wxyz").unwrap();
    t.set_nine(true).unwrap();
    t.key(Key::Char(nine_key(2).unwrap()), true).unwrap();
    let r = t.key(Key::Char(nine_key(3).unwrap()), true).unwrap();
    assert!(r.syllables.contains(&"ni".to_string()), "{r:?}");
    // as the boards draw them: lower case, a–z alone, each once
    t.set_nine(false).unwrap();
    t.set_nine_letters("ABCN,dDeEfI1,gh,jkl,mo,pqrs,tuv,wxyz").unwrap();
    t.set_nine(true).unwrap();
    t.key(Key::Char(nine_key(2).unwrap()), true).unwrap();
    let r = t.key(Key::Char(nine_key(3).unwrap()), true).unwrap();
    assert!(r.syllables.contains(&"ni".to_string()), "{r:?}");
    // the engine reads them normalized either way: what is told the host is the facts, which the platform's settings
    // carry back; told the same facts again, the host has nothing new to send
    let resent = |t: &Typist, nine_keys: RsNineKeys| {
        let facts = RsPlatformFacts { nine_keys, has_wubi98: t.has_wubi98() };
        t.host.set_platform_facts(t.time(), facts).unwrap().settings.is_some()
    };
    let groups = ["abcn", "defi", "gh", "jkl", "mo", "pqrs", "tuv", "wxyz"].map(String::from).to_vec();
    assert!(!resent(&t, RsNineKeys::Nine { groups }), "told as the boards draw them");
    t.set_nine(false).unwrap();
    t.set_nine_letters("ABC,def,GHI,jkl,mno,pqrs,tuv,wxyz").unwrap();
    assert!(!resent(&t, RsNineKeys::Named { name: "nine".into() }), "the phone's, by its name");
    t.set_nine(true).unwrap();
    // anything not eight keys: a phone's
    t.set_nine(false).unwrap();
    t.set_nine_letters("").unwrap();
    t.set_nine(true).unwrap();
    t.key(Key::Char(nine_key(6).unwrap()), true).unwrap();
    let r = t.key(Key::Char(nine_key(4).unwrap()), true).unwrap();
    assert!(r.syllables.contains(&"ni".to_string()), "{r:?}");
}

#[test]
fn a_keypad_digit_is_itself_or_a_pick_on_the_nine_keys() {
    let mut t = Typist::open(&pack("keypad"), None, ZONE, NOW).unwrap();
    t.set_nine(true).unwrap();
    let idle = t.key(Key::Keypad('8'), true).unwrap();
    assert_eq!((idle.commit.as_str(), idle.preedit.as_str()), ("8", ""));
    t.key(Key::Char(nine_key(6).unwrap()), true).unwrap();
    let shown = t.key(Key::Char(nine_key(4).unwrap()), true).unwrap();
    assert!(shown.candidates.len() > 1, "{shown:?}");
    assert_eq!(t.key(Key::Keypad('2'), true).unwrap().commit, shown.candidates[1]);
}

#[test]
fn committing_the_first_takes_the_whole_lists_and_drops_the_rest() {
    let mut t = Typist::open(&pack("first"), None, ZONE, NOW).unwrap();
    t.set_nine(true).unwrap();
    let mut shown = Reply::default();
    for d in [6, 4, 4, 2, 6] {
        shown = t.key(Key::Char(nine_key(d).unwrap()), true).unwrap();
    }
    let first = shown.candidates[0].clone();
    let next = t.key(Key::PageDown, true).unwrap();
    assert!(next.has_previous_page && next.candidates[0] != first, "{next:?}");
    let r = t.commit_first(true).unwrap();
    assert_eq!((r.commit, r.preedit.as_str(), r.candidates.len()), (first, "", 0));
    assert_eq!(t.key(Key::Space, true).unwrap().commit, " ", "nothing left to commit");
    let r = t.commit_first(true).unwrap();
    assert_eq!((r.commit.as_str(), r.handed_back), ("", false), "nothing typed");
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
    assert_eq!(t.pick_nth(was as i32, true).unwrap().commit, word);
    assert!(t.close(5000).unwrap());
    assert!(dir.join("learn.log").exists(), "learn.log written");
    assert!(rank_after(&p, &dir, &word) < was);
    // nothing learned in a field that must not be
    let other = scratch("learn-off");
    let mut t = Typist::open(&p, Some(&other), ZONE, NOW).unwrap();
    typed(&mut t, "ni");
    t.pick_nth(was as i32, false).unwrap();
    t.close(5000).unwrap();
    assert_eq!(rank_after(&p, &other, &word), was);
}

#[test]
fn learning_set_aside_unread_is_told_once() {
    let p = pack("aside");
    let dir = scratch("aside-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    typed(&mut t, "ni");
    t.pick_nth(4, true).unwrap();
    assert!(!t.take_kept_aside());
    assert!(t.close(5000).unwrap());
    let log = dir.join("learn.log");
    let mut bytes = std::fs::read(&log).unwrap();
    // past the header, garbled: no torn append, damage
    let at = bytes.len() - 3;
    bytes[at] ^= 0xFF;
    bytes.push(0x5A);
    std::fs::write(&log, bytes).unwrap();
    let t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    assert!(t.take_kept_aside(), "told");
    assert!(!t.take_kept_aside(), "once");
}

// a word in no dictionary, made of two picks, twice: the user's own word, what the word page lists as learned
fn make_a_word(t: &mut Typist) -> String {
    let mut made = String::new();
    for _ in 0..2 {
        // 京 for wo, then 乩 for men: 京乩 is not on the first page as a word
        let at = |r: &Reply, c: &str| r.candidates.iter().position(|x| x == c).unwrap() as i32;
        let shown = typed(t, "women");
        let rest = t.pick_nth(at(&shown, "京"), true).unwrap();
        made = t.pick_nth(at(&rest, "乩"), true).unwrap().commit;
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
    page.remove_words(WordKind::Learned, &page.user_words(WordKind::Learned).unwrap()).unwrap();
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
fn a_slow_disk_holds_up_no_key_and_another_process_sees_all_or_what_was_written_before_the_lock_went() {
    // process-wide: back to none however the test ends
    struct Slowed;
    impl Drop for Slowed {
        fn drop(&mut self) {
            youmo_engine_ffi::slow_engine_writes(0);
        }
    }
    let p = pack("slow-disk");
    let dir = scratch("slow-disk-user").join("user");
    let log = || std::fs::read(dir.join("learn.log")).unwrap();
    let open = |wait| Typist::open(&p, Some(&dir), ZONE, wait);
    // the last candidate each time, till all is in the field; what went in
    let pick = |t: &mut Typist| {
        let mut shown = typed(t, "ni");
        let mut put_in = String::new();
        while !shown.preedit.is_empty() {
            let at = shown.candidates.len() - 1;
            let word = shown.candidates[at].clone();
            let t0 = Instant::now();
            shown = t.pick(at as i32, &word, true).unwrap();
            assert!(t0.elapsed() < Duration::from_millis(500), "{:?}", t0.elapsed());
            put_in += &shown.commit;
        }
        assert!(!put_in.is_empty());
    };
    open(NOW).unwrap().close(5000).unwrap();
    let _slowed = Slowed;
    youmo_engine_ffi::slow_engine_writes(1000);
    let mut first = open(NOW).unwrap();
    first.set_options("LOW", &[]).unwrap();
    let was = log();
    pick(&mut first);
    assert_eq!(log(), was, "not written yet");
    assert_eq!(first.close(0), Ok(false));
    assert_eq!(open(Duration::from_millis(50)).err(), Some(OpenError::Busy), "kept until it is");
    let mut second = open(Duration::from_secs(20)).unwrap();
    second.set_options("LOW", &[]).unwrap();
    assert!(log().len() > was.len() && log().starts_with(&was));
    // to be suspended: what is not written yet is given up, said, and nothing goes over the next one's writes
    let was = log();
    pick(&mut second);
    let store = second.store();
    assert_eq!(second.close(0), Ok(false));
    assert!(!store.let_go(Duration::ZERO) && !store.held());
    assert!(second.take_unkept());
    assert_eq!(open(NOW).unwrap().close(0), Ok(true));
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(log(), was);
}

#[test]
fn a_write_under_way_keeps_the_store_through_a_let_go() {
    let dir = scratch("under-way-user");
    let store = held(&dir);
    let ended = Arc::new(AtomicBool::new(false));
    let e = ended.clone();
    assert!(store.abandon.set(Box::new(move || e.load(Ordering::SeqCst))).is_ok());
    assert!(!store.let_go(Duration::ZERO) && store.held());
    ended.store(true, Ordering::SeqCst);
    assert!(!store.let_go(Duration::ZERO) && !store.held());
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
    t.pick_nth(4, true).unwrap();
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
    // a lock whose file cannot be made (here: a link into a directory that is not there), its directory writable;
    // a file link on Windows, which refuses a junction (a directory) as denied, the read-only container's error
    let (gone, lock) = (Path::new("/nonexistent/youmo/engine.lock"), root.join("engine.lock"));
    if cfg!(windows) {
        if let Err(e) = youmo_os_file::testing::link_file(gone, &lock) {
            assert!(youmo_os_file::testing::no_privilege(&e), "{e}");
            eprintln!("skipped: Windows makes a symlink only with the privilege (Developer Mode)");
            return;
        }
    } else {
        youmo_os_file::testing::link_dir(gone, &lock).unwrap();
    }
    let e = Typist::open(&pack("nolock"), Some(&root.join("engine")), ZONE, NOW).err();
    assert!(matches!(e, Some(OpenError::Failed(_))), "{e:?}");
}

#[test]
fn an_open_that_fails_after_taking_the_lock_lets_go_of_it() {
    // no pinyin: the engine fails at its first door, the user directory's lock taken by then
    let bad = scratch("given-up").join("text.youmopack");
    std::fs::write(&bad, stored_zip(&[("manifest.json", b"{}")])).unwrap();
    let dir = scratch("given-up-user");
    let e = Typist::open(&bad, Some(&dir), ZONE, NOW).err();
    assert!(matches!(e, Some(OpenError::Failed(_))), "{e:?}");
    assert!(Path::new(&format!("{}.lock", dir.display())).exists(), "the lock was taken");
    // closed as a close is (StoreLock::after_writes, whose keeping while writes run is
    // a_close_whose_writes_outlast_it_keeps_the_lock_until_they_end's): none ran, so let go at once
    assert!(Typist::open(&pack("given-up-good"), Some(&dir), ZONE, NOW).is_ok());
}

#[test]
fn a_user_directory_that_cannot_be_made_learns_in_memory() {
    // under a file: no system makes a directory there, whoever asks (Windows lets anyone make one at the drive's root)
    let file = scratch("nodir-user").join("file");
    std::fs::write(&file, "").unwrap();
    let t = Typist::open(&pack("nodir"), Some(&file.join("youmo/engine")), ZONE, NOW).unwrap();
    assert!(!t.keeps() && !t.user_dir_ready());
    assert!(t.take_logs().iter().any(|l| l.starts_with("learning in memory")));
    assert!(!file.join("youmo/engine.lock").exists());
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
        youmo_os_file::testing::set_mode(p, mode);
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
        // CI runs as a user they hold for: skipped there, the test would pass having checked nothing
        assert!(std::env::var_os("CI").is_none(), "skipped on CI");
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
    assert_eq!(Key::named("keypad:8"), Some(Key::Keypad('8')));
    assert_eq!(["keypad:", "keypad:a", "keypad:12"].map(Key::named), [None; 3]);
}

// the fixture has no sentence models, so the levels' pages are alike: what is held here is the names
#[test]
fn the_model_level_is_taken_by_its_names_alone_and_typing_goes_on() {
    let mut t = Typist::open(&pack("level"), None, ZONE, NOW).unwrap();
    for level in ["LOW", "MEDIUM", "HIGH"] {
        t.set_options(level, &[]).unwrap();
    }
    assert!(t.set_options("high", &[]).is_err(), "the engine would read it as HIGH");
    assert!(t.set_options("BOGUS", &[]).is_err());
    t.set_options("LOW", &[]).unwrap();
    assert_eq!(typed(&mut t, "ni").candidates, core_page("ni"));
    assert!(t.mapped().unwrap().iter().any(|m| m.contains("pinyin.data")), "{:?}", t.mapped());
}

// every input method's data of the parity fixture, 98's tables but where [wubi98]
fn full_pack(name: &str, wubi98: bool) -> PathBuf {
    let files = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/engine/files/engine");
    let mut names = vec!["english.data", "stroke.data", "table/cj.data", "table/erbi.data", "table/wbpy.data"];
    names.extend(["table/wbx.data", "table/zrm.data"]);
    if wubi98 {
        names.extend(["table/wbx98.data", "table/wbpy98.data"]);
    }
    let mut all = vec![("manifest.json".to_string(), b"{}".to_vec())];
    all.push(("engine/pinyin.data".to_string(), std::fs::read(fixture()).unwrap()));
    all.extend(names.iter().map(|n| (format!("engine/{n}"), std::fs::read(files.join(n)).unwrap())));
    let entries: Vec<(&str, &[u8])> = all.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect();
    let p = scratch(name).join("text.youmopack");
    std::fs::write(&p, stored_zip(&entries)).unwrap();
    p
}

fn options(of: &[(&str, &str)]) -> Vec<(String, String)> {
    of.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

#[test]
fn the_methods_are_those_the_pack_has_the_data_for() {
    let t = Typist::open(&pack("few"), None, ZONE, NOW).unwrap();
    assert_eq!(t.methods(), [im::PINYIN, im::SHUANGPIN, im::ENGLISH, im::T9]);
    let mut t = Typist::open(&full_pack("every", false), None, ZONE, NOW).unwrap();
    assert_eq!(t.methods().len(), 10, "{:?}", t.methods());
    assert!(t.set_method(im::WUBI98, true).is_err(), "a setting of 五笔's, no input method");
    assert!(t.set_method("engine-nothing", true).is_err());
    assert_eq!(t.set_method(im::PINYIN, true).unwrap(), None, "pinyin at first");
    assert_eq!(t.method(), im::PINYIN);
}

#[test]
fn every_method_types_and_a_switch_commits_what_is_typed_as_return_does() {
    let mut t = Typist::open(&full_pack("switch", true), None, ZONE, NOW).unwrap();
    let keys = [
        (im::SHUANGPIN, "ni"),
        (im::WUBI, "a"),
        (im::WUBI_PINYIN, "a"),
        (im::CANGJIE, "c"),
        (im::ERBI, "n"),
        (im::ZIRANMA, "d"),
        (im::STROKE, "h"),
        (im::PINYIN, "ni"),
    ];
    for (method, keys) in keys {
        t.set_method(method, true).unwrap();
        let r = typed(&mut t, keys);
        assert!(!r.preedit.is_empty() && !r.candidates.is_empty(), "{method}: {r:?}");
        let entered = t.key(Key::Enter, true).unwrap();
        assert!(!entered.commit.is_empty() && !entered.handed_back, "{method}: {entered:?}");
        typed(&mut t, keys);
        let left = t.set_method(im::ENGLISH, true).unwrap().unwrap();
        assert_eq!((left.commit, left.preedit, left.candidates.len()), (entered.commit, String::new(), 0), "{method}");
    }
    // what was left does not come back
    t.set_method(im::PINYIN, true).unwrap();
    assert_eq!(typed(&mut t, "n").preedit, "n");
}

#[test]
fn a_switch_between_pinyins_letters_and_its_nine_keys_commits_what_is_typed() {
    let mut t = Typist::open(&pack("nine-switch"), None, ZONE, NOW).unwrap();
    typed(&mut t, "ni");
    let r = t.set_method(im::T9, true).unwrap().unwrap();
    assert_eq!((r.commit.as_str(), r.preedit.as_str(), r.candidates.len()), ("ni", "", 0));
    let entered = [Key::Char(nine_key(6).unwrap()), Key::Char(nine_key(4).unwrap()), Key::Enter];
    let entered = entered.map(|k| t.key(k, true).unwrap())[2].commit.clone();
    for k in [6, 4] {
        t.key(Key::Char(nine_key(k).unwrap()), true).unwrap();
    }
    let r = t.set_method(im::PINYIN, true).unwrap().unwrap();
    assert_eq!((r.commit, r.preedit.as_str(), r.candidates.len()), (entered, "", 0));
    assert_eq!(typed(&mut t, "wo").preedit, "wo");
}

#[test]
fn a_method_whose_data_does_not_open_leaves_the_typing_as_it_was() {
    let data = std::fs::read(fixture()).unwrap();
    let p = scratch("half").join("text.youmopack");
    let entries: [(&str, &[u8]); 3] =
        [("manifest.json", b"{}"), ("engine/pinyin.data", &data), ("engine/table/wbx.data", b"half a table")];
    std::fs::write(&p, stored_zip(&entries)).unwrap();
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    assert!(t.methods().iter().any(|m| m == im::WUBI));
    typed(&mut t, "ni");
    assert!(t.set_method(im::WUBI, true).is_err());
    assert_eq!(t.method(), im::PINYIN);
    assert_eq!(typed(&mut t, "h").preedit, "ni h");
}

#[test]
fn a_tables_keyboard_shows_its_roots_by_the_version_typed_and_its_look_up() {
    let mut t = Typist::open(&full_pack("boards", true), None, ZONE, NOW).unwrap();
    assert_eq!(t.table_board(false, "Text", false).unwrap(), None);
    let label = |t: &Typist, c: char| {
        t.table_board(false, "Text", false).unwrap().unwrap().labels.into_iter().find(|l| l.0 == c).map(|l| l.1)
    };
    t.set_method(im::CANGJIE, true).unwrap();
    assert_eq!(label(&t, 'a').as_deref(), Some("日"));
    let look_up = Key::Char('\u{F0104}');
    let before = t.table_board(false, "Text", false).unwrap().unwrap();
    assert!(before.look_up_key && !before.looking_up && before.keys.contains('*') && before.roots.is_empty());
    t.key(look_up, true).unwrap();
    assert!(t.table_board(false, "Text", false).unwrap().unwrap().looking_up);
    t.set_method(im::WUBI, true).unwrap();
    assert_eq!((label(&t, 'x'), t.table_board(false, "Text", false).unwrap().unwrap().look_up_key), (None, false));
    let set = |t: &Typist, version: &str, labels: &str| {
        t.set_options("HIGH", &options(&[("WubiVersion", version), ("Wubi/KeyLabels", labels)])).unwrap();
    };
    set(&t, "86", "Names");
    assert_eq!((label(&t, 'x').as_deref(), label(&t, 'z').as_deref()), (Some("纟"), Some("")));
    set(&t, "98", "Roots");
    assert_eq!(label(&t, 'x').as_deref(), Some("幺弓\n匕母"));
    assert_eq!(
        t.table_board(false, "Text", false).unwrap().unwrap().roots.iter().find(|r| r.0 == 'x').unwrap().1,
        "幺 弓 匕 母"
    );
    // 紧凑: too low for two lines of roots
    let low = t.table_board(true, "Text", false).unwrap().unwrap();
    assert_eq!(low.labels.iter().find(|l| l.0 == 'x').unwrap().1, "幺");
    assert_eq!(low.roots, []);
    set(&t, "98", "Letters");
    assert_eq!(t.table_board(true, "Text", false).unwrap().unwrap().labels, []);
}

#[test]
fn strokes_are_typed_by_their_layouts_names() {
    let mut t = Typist::open(&full_pack("strokes", false), None, ZONE, NOW).unwrap();
    t.set_method(im::STROKE, true).unwrap();
    let press = |t: &mut Typist, name: &str| t.key(Key::Char(stroke_key(name).unwrap()), true).unwrap();
    let r = press(&mut t, "h");
    assert!(!r.preedit.is_empty() && !r.candidates.is_empty(), "{r:?}");
    assert_eq!(press(&mut t, "clear").preedit, "");
    assert_eq!(press(&mut t, "zero").commit, "0");
    assert_eq!(stroke_key("q"), None);
}

#[test]
fn another_keyboards_code_types_nothing_and_leaves_what_is_shown() {
    let mut t = Typist::open(&full_pack("codes", false), None, ZONE, NOW).unwrap();
    t.set_method(im::WUBI, true).unwrap();
    let shown = typed(&mut t, "a");
    let after = t.key(Key::Char(nine_key(5).unwrap()), true).unwrap();
    assert_eq!((&after.commit, &after.preedit, &after.candidates), (&String::new(), &shown.preedit, &shown.candidates));
    t.set_method(im::ENGLISH, true).unwrap();
    t.set_word_hints(false);
    // the nine keys' English digit 2, and their B pinned by a long press
    let code = |c: u32| Key::Char(char::from_u32(c).unwrap());
    assert_eq!(t.key(code(0xF0042), true).unwrap().commit, "");
    assert_eq!(t.key(code(0xF0060 + 27), true).unwrap().commit, "B");
}

#[test]
fn english_types_its_own_marks_and_words_and_itself_where_it_may_not_suggest() {
    let mut t = Typist::open(&full_pack("english", false), None, ZONE, NOW).unwrap();
    t.set_method(im::ENGLISH, true).unwrap();
    assert!(t.punctuation_keys().is_empty());
    assert_eq!(t.key(Key::Char('"'), true).unwrap().commit, "\"");
    let r = typed(&mut t, "th");
    assert_eq!((r.preedit.as_str(), r.commit.as_str()), ("th", ""));
    assert_eq!(t.commit_first(true).unwrap().commit, "th", "as typed, not the first candidate");
    typed(&mut t, "th");
    assert_eq!(t.set_method(im::PINYIN, true).unwrap().unwrap().commit, "th");
    assert_eq!(t.key(Key::Char(','), true).unwrap().commit, "，");
    t.set_method(im::ENGLISH, true).unwrap();
    let as_is = |t: &mut Typist| {
        for learning in [true, false] {
            let r = t.key(Key::Char('t'), learning).unwrap();
            assert_eq!((r.commit.as_str(), r.preedit.as_str(), r.candidates.len()), ("t", "", 0));
            assert_eq!(t.key(Key::Space, learning).unwrap().commit, " ");
            assert_eq!(t.key(Key::Keypad('5'), learning).unwrap().commit, "5");
            let back = t.key(Key::Backspace, learning).unwrap();
            assert_eq!((back.commit.as_str(), back.delete_before, back.handed_back), ("", 0, true));
            assert!(t.key(Key::Enter, learning).unwrap().handed_back);
            assert_eq!(t.key(Key::Char(nine_key(6).unwrap()), learning).unwrap().commit, "", "no text");
        }
    };
    t.set_word_hints(false);
    as_is(&mut t);
    t.set_word_hints(true);
    t.set_options("HIGH", &options(&[("EnglishSuggest", "False")])).unwrap();
    as_is(&mut t);
    t.set_options("HIGH", &[]).unwrap();
    assert_eq!(typed(&mut t, "th").preedit, "th");
}

// @Uat("EN-62")
#[test]
fn english_is_offered_but_put_in_as_typed_where_it_may_not_correct() {
    let mut t = Typist::open(&full_pack("no-corrects", false), None, ZONE, NOW).unwrap();
    t.set_method(im::ENGLISH, true).unwrap();
    let goes = |t: &mut Typist, key: Key| {
        let offered = !typed(t, "recieve").candidates.is_empty();
        (offered, t.key(key, true).unwrap().commit)
    };
    assert_eq!(goes(&mut t, Key::Space), (true, "receive ".into()));
    t.set_corrects(false);
    assert_eq!(goes(&mut t, Key::Space), (true, "recieve ".into()));
    assert_eq!(goes(&mut t, Key::Char(',')), (true, "recieve,".into()));
    assert_eq!(t.key(Key::Space, true).unwrap().commit, " ");
    // a hardware keyboard's space or mark corrects nowhere, and is the app's to type
    for corrects in [true, false] {
        t.set_corrects(corrects);
        for mark in [' ', ','] {
            assert_eq!(typed(&mut t, "recieve").preedit, "recieve");
            let (r, taken) = t.hardware_key(mark as i32, 0, false, true).unwrap();
            assert_eq!((r.commit.as_str(), taken), ("recieve", false), "{mark:?}, corrects: {corrects}");
        }
    }
    // a code's field learns nothing either
    t.field("", None, false, true, false).unwrap();
    let r = "hel".chars().map(|c| t.key(Key::Char(c), false).unwrap()).last().unwrap();
    assert!(!r.candidates.is_empty(), "offered though not learned");
}

// @Uat("TM-04", "TM-05", "TM-12")
#[test]
fn a_terminals_marks_are_half_width_by_a_toggle_of_their_own_and_nothing_is_learned() {
    let mut t = Typist::open(&full_pack("terminal", false), None, ZONE, NOW).unwrap();
    t.set_method(im::PINYIN, true).unwrap();
    let comma = |t: &mut Typist| t.key(Key::Char(','), true).unwrap().commit;
    let shown = |t: &Typist| t.bar_toggles().unwrap().into_iter().find(|b| b.0 == Button::Punctuation).unwrap().1;
    assert_eq!(comma(&mut t), "，");
    t.set_terminal(true).unwrap();
    assert!(!shown(&t) && t.punctuation_keys().is_empty(), "before a key");
    assert_eq!(comma(&mut t), ",");
    t.flip(Button::Punctuation).unwrap();
    assert_eq!(comma(&mut t), "，");
    t.flip(Button::Punctuation).unwrap();
    t.set_terminal(false).unwrap();
    assert!(shown(&t));
    assert_eq!(comma(&mut t), "，", "every other field's stays");
    t.set_terminal(true).unwrap();
    assert_eq!(comma(&mut t), ",");
    t.set_method(im::ENGLISH, true).unwrap();
    assert_eq!(t.key(Key::Char('l'), true).unwrap().commit, "l");

    // a caller that says it learns learns nothing there, and as before past it
    let mut t = Typist::open(&pack("terminal-words"), Some(&scratch("terminal-words-user")), ZONE, NOW).unwrap();
    for (terminal, learned) in [(true, 0), (false, 1)] {
        t.set_terminal(terminal).unwrap();
        make_a_word(&mut t);
        assert_eq!(t.learned_words().unwrap().len(), learned, "terminal: {terminal}");
    }
}

#[test]
fn options_are_the_schemas_keys_and_reach_the_engine() {
    let mut t = Typist::open(&full_pack("options", true), None, ZONE, NOW).unwrap();
    for bad in [("Nothing", "True"), ("Wubi/Nothing", "True"), ("Wubi/Hint", "true"), ("ShuangpinProfile", "Xiaohé")] {
        t.set_options("HIGH", &options(&[bad, ("ShuangpinKeysShown", "True")])).unwrap();
        let said = t.take_logs();
        assert!(said.iter().any(|l| l.contains("no such setting") && l.contains(bad.0)), "{bad:?}: {said:?}");
        // the others are set all the same
        t.set_method(im::SHUANGPIN, true).unwrap();
        assert_eq!(typed(&mut t, "hc").preedit, "hc", "{bad:?}");
        t.set_method(im::PINYIN, true).unwrap();
    }
    assert!(t.set_options("AUTO", &[]).is_err());
    for d in youmo_settings::schema().iter().filter(|d| d.store == youmo_settings::schema::Store::Engine) {
        let value = match d.default.as_ref().unwrap() {
            youmo_settings::schema::Value::Bool(b) => if *b { "True" } else { "False" }.to_string(),
            youmo_settings::schema::Value::Int(n) => n.to_string(),
            youmo_settings::schema::Value::Text(s) => s.clone(),
            other => panic!("{}: {other:?}", d.key),
        };
        t.set_options("HIGH", &[(d.key.to_string(), value)]).unwrap();
        assert!(!t.take_logs().iter().any(|l| l.contains("no such setting")), "{}", d.key);
    }
    t.set_method(im::SHUANGPIN, true).unwrap();
    let read = |t: &mut Typist, scheme: &str, keys: &str| {
        t.set_options("HIGH", &options(&[("ShuangpinProfile", scheme)])).unwrap();
        let r = typed(t, keys);
        t.reset().unwrap();
        r.preedit
    };
    assert_eq!((read(&mut t, "Ziranma", "hk"), read(&mut t, "Xiaohe", "hc")), ("hao".into(), "hao".into()));
    // 98's table, 86's where the pack has none
    let mut mapped = Vec::new();
    for (name, has) in [("with98", true), ("without98", false)] {
        let mut t = Typist::open(&full_pack(name, has), None, ZONE, NOW).unwrap();
        t.set_options("HIGH", &options(&[("WubiVersion", "98")])).unwrap();
        t.set_method(im::WUBI, true).unwrap();
        assert!(!typed(&mut t, "a").candidates.is_empty(), "{name}");
        mapped.push((t.has_wubi98(), t.mapped().unwrap().iter().any(|m| m.contains("wbx98"))));
    }
    assert_eq!(mapped, [(true, true), (false, false)]);
}

#[test]
fn fuzzy_pairs_are_taken_by_their_names_and_read_as_the_core_reads_them() {
    let mut t = Typist::open(&pack("fuzzy"), None, ZONE, NOW).unwrap();
    let fuzzy = EngineSettings { fuzzy: vec![Fuzzy::LN], ..Default::default() };
    let plain = core_page("li");
    let with = core_page_with("li", fuzzy);
    assert_ne!(plain, with, "the fixture reads li apart from ni");
    t.set_options("HIGH", &[("Fuzzy/L_N".into(), "True".into())]).unwrap();
    assert_eq!(typed(&mut t, "li").candidates, with);
    t.reset().unwrap();
    t.set_options("HIGH", &[]).unwrap();
    assert_eq!(typed(&mut t, "li").candidates, plain);
}

#[test]
fn a_layouts_own_groups_type_pinyin() {
    let mut t = Typist::open(&pack("own-keys"), None, ZONE, NOW).unwrap();
    let groups = ["q", "we", "rt", "y", "u", "io", "p", "a", "sd", "fg", "hjk", "l", "z", "xc", "v", "bn", "m"];
    let key = |c: char| {
        let at = groups.iter().position(|g| g.contains(c)).unwrap() as i32;
        char::from_u32((youmo_engine::runtime::keyboard::CUSTOM_BLOCK.0 + at) as u32).unwrap()
    };
    let keys: String = "ni".chars().map(key).collect();
    t.set_own_keys(Some(groups.map(String::from).to_vec())).unwrap();
    let first = typed(&mut t, &keys);
    assert!(first.candidates.contains(&core_page("ni")[0]), "{first:?}");
    t.reset().unwrap();
    // the settings sent anew keep them
    t.set_options("HIGH", &[]).unwrap();
    assert!(typed(&mut t, &keys).candidates.contains(&core_page("ni")[0]));
    t.reset().unwrap();
    t.set_own_keys(None).unwrap();
    assert_eq!(typed(&mut t, "ni").candidates, core_page("ni"));
}

#[test]
fn an_own_l_and_semicolon_key_lists_no_semicolon_where_the_scheme_types_none() {
    let mut t = Typist::open(&pack("own-l"), None, ZONE, NOW).unwrap();
    let groups = ["q", "we", "rt", "y", "u", "io", "p", "a", "sd", "fg", "hjk", "l;", "z", "xc", "v", "bn", "m"];
    use youmo_engine::runtime::keyboard::{CUSTOM_BLOCK, SHUANGPIN_OWN};
    for (im, scheme) in [(im::PINYIN, "Ziranma"), (im::SHUANGPIN, "Ziranma"), (im::SHUANGPIN, "Xiaohe")] {
        t.set_options("HIGH", &[("ShuangpinProfile".into(), scheme.into())]).unwrap();
        t.set_own_keys(Some(groups.map(String::from).to_vec())).unwrap();
        t.set_method(im, false).unwrap();
        let block = if im == im::PINYIN { CUSTOM_BLOCK } else { SHUANGPIN_OWN };
        for keys in [vec![11], vec![15, 11], vec![15, 5, 11]] {
            let keys: String = keys.into_iter().map(|at| char::from_u32((block.0 + at) as u32).unwrap()).collect();
            let r = typed(&mut t, &keys);
            let said = format!("{im} {scheme} {r:?}");
            assert!(!r.candidates.is_empty() && !said.contains(';'), "{said}");
            t.reset().unwrap();
        }
    }
}

#[test]
fn clearing_what_was_learned_puts_a_pick_back_where_it_was() {
    let p = pack("clear");
    let dir = scratch("clear-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    let was = 4;
    let word = typed(&mut t, "ni").candidates[was].clone();
    t.pick_nth(was as i32, true).unwrap();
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

// [from]'s files as they were at one moment: the engine's threads may still be writing there, so they are read until
// two reads agree (a temporary file listed may be renamed away before it is read)
fn copy_at_once(from: &Path, to: &Path) {
    let mut last = None;
    for _ in 0..500 {
        let now = read_files(from).ok();
        if now.is_some() && now == last {
            break;
        }
        last = now;
        std::thread::sleep(Duration::from_millis(10));
    }
    for (name, bytes) in last.expect("the files read") {
        let into = to.join(name);
        std::fs::create_dir_all(into.parent().unwrap()).unwrap();
        std::fs::write(into, bytes).unwrap();
    }
}

#[test]
fn a_clear_is_on_disk_before_any_close_and_one_in_memory_alone_is_not_kept() {
    let p = pack("clear-kill");
    let dir = scratch("clear-kill-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    let was = 4;
    let word = typed(&mut t, "ni").candidates[was].clone();
    t.pick_nth(was as i32, true).unwrap();
    assert!(t.close(5000).unwrap());
    let t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    assert!(t.clear_learned(false).unwrap());
    // the files as a process killed now leaves them
    let killed = scratch("clear-kill-after");
    copy_at_once(&dir, &killed);
    drop(t);
    assert_eq!(rank_after(&p, &killed, &word), was, "cleared on disk without a close");
    // in memory alone it clears memory: keeping a request for a store is the platform's, by keeps()
    let m = Typist::open(&p, None, ZONE, NOW).unwrap();
    assert!(!m.keeps());
    assert!(m.clear_learned(false).unwrap());
}

// by their paths under [dir]
fn read_files(dir: &Path) -> std::io::Result<Vec<(String, Vec<u8>)>> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        if p.is_dir() {
            v.extend(read_files(&p)?.into_iter().map(|(n, b)| (format!("{name}/{n}"), b)));
        } else {
            v.push((name, std::fs::read(&p)?));
        }
    }
    v.sort();
    Ok(v)
}

fn files_in(dir: &Path) -> Vec<(String, Vec<u8>)> {
    read_files(dir).unwrap()
}

#[test]
fn a_user_directory_not_writable_at_the_open_is_never_written_by_that_engine() {
    let p = pack("locked");
    let dir = scratch("locked-user");
    let was = 4;
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    let word = typed(&mut t, "ni").candidates[was].clone();
    t.pick_nth(was as i32, true).unwrap();
    assert!(t.close(5000).unwrap());
    let learned = rank_after(&p, &dir, &word);
    assert!(learned < was);
    let kept = files_in(&dir);
    // el2 before the first unlock: a directory this user can neither read nor write
    set_mode(&[&dir], 0o000);
    if std::fs::write(dir.join("probe"), b"").is_ok() {
        set_mode(&[&dir], 0o700);
        eprintln!("skipped: permissions do not hold for this user (root)");
        // CI runs as a user they hold for: skipped there, the test would pass having checked nothing
        assert!(std::env::var_os("CI").is_none(), "skipped on CI");
        return;
    }
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    assert!(t.take_logs().iter().any(|l| l.starts_with("learning in memory")));
    assert!(!t.user_dir_ready());
    assert_eq!(typed(&mut t, "ni").candidates.iter().position(|c| *c == word), Some(was), "not read: in memory");
    t.pick_nth(0, true).unwrap();
    // unlocked while it is open: it says so, and its learning still stays in memory
    set_mode(&[&dir], 0o700);
    assert!(t.user_dir_ready());
    typed(&mut t, "ni");
    t.pick_nth(1, true).unwrap();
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
    t.set_additions("ni,2=你的地址\nni,-1=关掉的\n", "", "").unwrap();
    let shown = typed(&mut t, "ni").candidates;
    assert_eq!(shown[1], "你的地址");
    assert_eq!(shown[0], before[0]);
    assert!(!shown.iter().any(|c| c == "关掉的"));
    t.reset().unwrap();
    t.set_additions("", "", "").unwrap();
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
    assert_eq!(t.remove_words(WordKind::Learned, &rows).unwrap().count, 0, "only of the kind named");
    assert_eq!(t.remove_words(WordKind::Added, &rows).unwrap().count, 1);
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
    assert_eq!(t.remove_words(WordKind::Added, &rows).unwrap().count, 1);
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
    assert_eq!(t.remove_words(WordKind::Blocked, &rows).unwrap().count, 1);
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
    assert_eq!(t.remove_words(WordKind::Learned, &rows).unwrap().count, 1);
    assert!(t.user_words(WordKind::Learned).unwrap().is_empty());
}

// a long press on the first of "n"'s candidates past the first that takes [act], as the keyboard's menu does it
fn act_on(t: &mut Typist, act: RsCandidateAct) -> String {
    let shown = typed(t, "n").candidates;
    let took = (1..shown.len()).find(|&i| {
        let on = RsOnCandidate { act, index: i as i32, text: Utf16::from(shown[i].as_str()) };
        let time = Time { now: 1_700_000_000_000, uptime: 0, offset: ZONE };
        let op = RsLearningOp::OnCandidate { on };
        let done = t.engine.learning(time, Some(im::PINYIN.to_string()), op, None, None);
        matches!(done, Ok(RsLearningResult::Done { .. }))
    });
    t.reset().unwrap();
    shown[took.expect("one that takes it")].clone()
}

// 每页候选数 as the settings give it is where 往后排 puts a word
#[test]
fn a_word_put_back_goes_right_past_the_page_as_set() {
    for size in [3, 5] {
        let p = pack(&format!("page-size-{size}"));
        let dir = scratch(&format!("page-size-user-{size}"));
        let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
        t.set_options("HIGH", &options(&[("PageSize", &size.to_string())])).unwrap();
        let back = act_on(&mut t, RsCandidateAct::Demote);
        typed(&mut t, "n");
        let words = t.candidates_read(0, 40).unwrap().words;
        assert_eq!(words.iter().position(|w| *w == back), Some(size), "{back}: {words:?}");
    }
}

#[test]
fn pins_and_words_put_back_are_listed_under_their_keys_and_taken_off() {
    let p = pack("items");
    let dir = scratch("items-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    let was = typed(&mut t, "n").candidates;
    t.reset().unwrap();
    let pinned = act_on(&mut t, RsCandidateAct::Pin);
    assert_eq!(typed(&mut t, "n").candidates[0], pinned);
    t.reset().unwrap();
    let pins = t.list_items(ItemList::Pins).unwrap();
    assert_eq!(pins.len(), 1);
    let pin = &pins[0];
    assert_eq!((pin.text.as_str(), pin.shown.as_str(), pin.form.as_str(), pin.old), (&*pinned, "n", "full", false));
    let back = act_on(&mut t, RsCandidateAct::Demote);
    let demoted = t.list_items(ItemList::Demoted).unwrap();
    assert_eq!(demoted.iter().map(|i| i.text.as_str()).collect::<Vec<_>>(), vec![back.as_str()]);
    assert_eq!(t.remove_items(ItemList::Demoted, &pins).unwrap(), 0, "only off the list named");
    assert_eq!(t.remove_items(ItemList::Pins, &pins).unwrap(), 1);
    assert_eq!(t.remove_items(ItemList::Demoted, &demoted).unwrap(), 1);
    assert!(t.close(5000).unwrap());
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    for list in ["pins", "no_predict", "demoted", "table_blocks"] {
        assert_eq!(t.list_items(ItemList::named(list).unwrap()).unwrap(), vec![], "{list}");
    }
    assert_eq!(ItemList::named("PINS"), None);
    assert_eq!(typed(&mut t, "n").candidates, was);
}

// @Uat("PY-94")
#[test]
fn an_items_keys_are_shown_by_the_keyboard_they_are_typed_on() {
    let row = |kind: &str, keys: &str| {
        let code = Some(RsCode { kind: Utf16::from(kind), keys: Utf16::from(keys) });
        let text = Utf16::from("你");
        let (prev, reading) = (Utf16::from(""), Utf16::from(""));
        ItemRow::of(&RsListedItem { code, prev, text, reading, blocked: false, demoted: false })
    };
    let g18 = youmo_engine::pinyin::NineKeyLetters::g18().tag();
    let g14 = youmo_engine::pinyin::NineKeyLetters::g14().tag();
    let nine = youmo_engine::pinyin::NineKeyLetters::nine_sp();
    for (kind, form, scheme) in [
        ("qp", "full", ""),
        ("hw", "handwriting", ""),
        ("zy:nine", "zhuyin_nine", ""),
        ("zy:dachen", "zhuyin_full", ""),
        ("tb:strokes", "strokes", ""),
        ("tb:wbx", "table", ""),
        ("sp:Ziranma", "shuangpin", "Ziranma"),
        (&format!("spk:Xiaohe:{g18}"), "shuangpin_keys18", "Xiaohe"),
        (&format!("spk:Xiaohe:{g14}"), "shuangpin_keys14", "Xiaohe"),
        ("spk:Xiaohe:abcdef,ghijkl", "shuangpin_keys_own", "Xiaohe"),
        ("t9:abc", "nine_keys", ""),
        ("t9m:abc", "nine_keys", ""),
        (&format!("qk:{g18}"), "keys18", ""),
        (&format!("qk:{g14}"), "keys14", ""),
        ("qk:abcdef,ghijkl", "keys_own", ""),
        (&format!("tb:engine-wubi98:{g18}"), "table_keys18", "五笔98"),
        (&format!("tb:engine-wubi98:{g14}"), "table_keys14", "五笔98"),
        ("tb:engine-cangjie:abc,def,ghi,jkl,mno,pqrs,tuv,wxyz", "table_nine", "仓颉"),
        ("tb:engine-erbi:abcdef,ghijkl", "table_keys_own", "二笔"),
    ] {
        let r = row(kind, "ni");
        assert_eq!((r.form.as_str(), r.scheme.as_str()), (form, scheme), "{kind}");
    }
    let tables = [
        ("tb:engine-wubi", Some("五笔")),
        ("tb:engine-ziranma", Some("自然码")),
        ("tb:own", None),
        ("tb:strokes", None),
        ("qp", None),
    ];
    for (kind, table) in tables {
        assert_eq!(row(kind, "ni").table_name(), table, "{kind}");
    }
    // a layout's own groups written as 双拼's nine keys are filed: the codes tell them apart
    let kind = format!("spk:Xiaohe:{}", nine.tag());
    let typed =
        |keys: &youmo_engine::pinyin::NineKeyLetters| row(&kind, &String::from_utf16(&keys.codes[4..6]).unwrap());
    let own = youmo_engine::pinyin::NineKeyLetters::custom(&nine.tag().split(',').collect::<Vec<_>>());
    let (nine, own) = (typed(nine), typed(&own));
    assert_eq!((nine.form.as_str(), nine.shown.as_str()), ("shuangpin_nine", "mno pqrs"));
    assert_eq!((own.form.as_str(), own.shown.as_str()), ("shuangpin_keys_own", "mno pqrs"));
    assert_eq!(row("tb:strokes", "hs'p").shown, "一丨'丿");
    assert_eq!(row("tb:wbx", "hs").shown, "hs");
    let tone = String::from_utf16(&[ZhuyinKeys::tone_code(3)]).unwrap();
    assert!(row("zy:dachen", &tone).old, "a tone typed is read no more");
    assert!(!row("zy:dachen", "ni").old && !row("qp", &tone).old);
}

#[test]
fn without_the_habits_nothing_learned_is_used_nor_learned_till_they_are_back() {
    let p = pack("habits");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    assert!(t.use_habits().unwrap(), "on at the open");
    let was = typed(&mut t, "ni").candidates;
    t.pick_nth(4, true).unwrap();
    let learned = typed(&mut t, "ni").candidates;
    assert_ne!(learned, was);
    t.reset().unwrap();
    t.set_use_habits(false).unwrap();
    assert_eq!(typed(&mut t, "ni").candidates, was);
    t.pick_nth(3, true).unwrap();
    t.set_use_habits(true).unwrap();
    assert_eq!(typed(&mut t, "ni").candidates, learned, "what was learned before, and no more");
}

#[test]
fn clearing_all_takes_the_users_words_pins_and_blocks_and_leaves_the_phrases() {
    let p = pack("clear-all");
    let dir = scratch("clear-all-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    let was = typed(&mut t, "n").candidates;
    t.reset().unwrap();
    t.set_additions("dz,1=北京\n", "", "").unwrap();
    act_on(&mut t, RsCandidateAct::Pin);
    t.put_word("亭乩", "", false).unwrap();
    t.put_word(&was[0], "", true).unwrap();
    assert!(t.clear_learned(false).unwrap());
    assert_eq!(t.list_items(ItemList::Pins).unwrap().len(), 1, "the plain clear leaves them");
    assert_eq!((texts_of(&t, WordKind::Added).len(), texts_of(&t, WordKind::Blocked).len()), (1, 1));
    assert!(t.clear_learned(true).unwrap());
    assert_eq!(typed(&mut t, "dz").candidates[0], "北京");
    t.reset().unwrap();
    assert!(t.close(5000).unwrap());
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    assert!(t.list_items(ItemList::Pins).unwrap().is_empty());
    assert!(texts_of(&t, WordKind::Added).is_empty() && texts_of(&t, WordKind::Blocked).is_empty());
    assert_eq!(typed(&mut t, "n").candidates, was);
}

fn prepared(bytes: &[u8], name: &str, out: &Path) -> Result<Prepared, Refusal> {
    prepare(&mut &*bytes, name, out)
}

#[test]
fn an_export_is_a_backup_another_install_restores_and_a_cut_one_changes_nothing() {
    let (p, dir) = (pack("export"), scratch("export-files"));
    let file = dir.join("export.fxlb");
    let a = Typist::open(&p, Some(&dir.join("a")), ZONE, NOW).unwrap();
    a.put_word("你泥", "ni ni", false).unwrap();
    a.put_word("泥你", "ni ni", true).unwrap();
    std::fs::write(dir.join("list"), "泥泥 ni'ni 5\n").unwrap();
    a.import_prepared(&dir.join("list"), "表.txt", Some(1)).unwrap();
    assert!(!a.export_words(&file).unwrap().empty);
    let made_by = a.export_words(&file).unwrap().install;
    let bytes = std::fs::read(&file).unwrap();

    let b = Typist::open(&p, Some(&dir.join("b")), ZONE, NOW).unwrap();
    let out = dir.join("in");
    // known by its head, whatever its name
    match prepared(&bytes, "words.txt", &out) {
        Ok(Prepared::Backup { made: Some((time, install)) }) => assert!(time > 0 && install == made_by && install != 0),
        other => panic!("{other:?}"),
    }
    assert_eq!(b.import_prepared(&out, "words.txt", None), Ok(ImportDone::Restored));
    assert_eq!(texts_of(&b, WordKind::Added), [("你泥".to_string(), "ni ni".to_string())]);
    assert_eq!(texts_of(&b, WordKind::Blocked), [("泥你".to_string(), "ni ni".to_string())]);
    assert_eq!(
        b.import_batches().unwrap().iter().map(|r| (r.file.as_str(), r.left)).collect::<Vec<_>>(),
        [("表.txt", 1)]
    );

    let c = Typist::open(&p, Some(&dir.join("c")), ZONE, NOW).unwrap();
    let cut = dir.join("cut");
    assert!(matches!(prepared(&bytes[..bytes.len() - 1], "export.fxlb", &cut), Err(Refusal::Backup)));
    assert!(matches!(prepared("你泥 ni ni".as_bytes(), "Export.FXLB", &cut), Err(Refusal::Backup)));
    assert!(!cut.exists());
    std::fs::write(&cut, &bytes[..bytes.len() - 1]).unwrap();
    assert!(c.import_prepared(&cut, "export.fxlb", None).is_err());
    assert_eq!(texts_of(&c, WordKind::Added), []);
    assert_eq!(c.import_prepared(&dir.join("none"), "", None), Ok(ImportDone::Gone));
}

#[test]
fn a_word_list_is_a_batch_listed_and_dropped_and_the_users_own_comes_back_as_it_was() {
    let (p, dir) = (pack("lists"), scratch("lists-files"));
    let t = Typist::open(&p, Some(&dir.join("user")), ZONE, NOW).unwrap();
    let out = dir.join("in");
    // GBK with Windows' line ends
    let gbk = b"\xc4\xe3\xc4\xe0 ni'ni 5\r\n\xc4\xe0\xc4\xe3 ni'ni 3\r\n";
    match prepared(gbk, "表.txt", &out) {
        Ok(Prepared::Words { words: 2, detected: Some(d) }) => assert_eq!(charset_shown(d.charset), Some("GBK")),
        other => panic!("{other:?}"),
    }
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "你泥 ni'ni 5\n泥你 ni'ni 3\n");
    let done = ImportDone::Words { imported: 2, added: 0, blocked: 0, unread: 0 };
    assert_eq!(t.import_prepared(&out, "表.txt", Some(2)), Ok(done));
    let batches = t.import_batches().unwrap();
    assert_eq!(batches.iter().map(|b| (b.file.as_str(), b.left)).collect::<Vec<_>>(), [("表.txt", 2)]);
    // with the two there, no more than the limit less two
    assert_eq!(t.import_prepared(&out, "", Some(MAX_WORDS - 1)), Ok(ImportDone::Full));
    // an id listed before a clear is another batch's after it
    assert_eq!(t.drop_import(&BatchRow { file: "别的".to_string(), ..batches[0].clone() }), Ok(None));
    assert_eq!(t.drop_import(&batches[0]), Ok(Some(2)));
    assert_eq!(t.import_batches().unwrap(), []);

    let own = "# youmo-words 1\n你泥 ni'ni\n!泥你 ni'ni\n";
    assert_eq!(prepared(own.as_bytes(), "own.txt", &out).unwrap(), Prepared::Words { words: 0, detected: None });
    let done = ImportDone::Words { imported: 0, added: 1, blocked: 1, unread: 0 };
    assert_eq!(t.import_prepared(&out, "own.txt", Some(0)), Ok(done));
    assert_eq!(texts_of(&t, WordKind::Added)[0].0, "你泥");
    assert_eq!(texts_of(&t, WordKind::Blocked)[0].0, "泥你");
}

#[test]
fn a_prepared_list_is_its_words_and_whose_it_is() {
    let (p, dir) = (pack("kept-lines"), scratch("kept-lines-files"));
    let t = Typist::open(&p, Some(&dir.join("user")), ZONE, NOW).unwrap();
    let out = dir.join("in");
    // told past more blank lines than the head a file's kind is read from
    let blank = "\r\n".repeat(100_000);
    let long = format!("{} {}", "你".repeat(22_000), "ni'".repeat(22_000));
    let own = format!("\u{FEFF}{blank}# youmo-words 1\n\n# 注\n  # 注\n你泥 ni'ni\n{long}\n{blank}~ 泥你 ni'ni 2.0");
    assert_eq!(prepared(own.as_bytes(), "own.txt", &out).unwrap(), Prepared::Words { words: 0, detected: None });
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "# youmo-words 1\n你泥 ni'ni\n0\n~ 泥你 ni'ni 2.0\n");
    let done = ImportDone::Words { imported: 0, added: 2, blocked: 0, unread: 1 };
    assert_eq!(t.import_prepared(&out, "own.txt", Some(0)), Ok(done));
    assert!(!t.export_words(&dir.join("export.fxlb")).unwrap().empty);
    assert!(t.clear_learned(true).unwrap());
    assert!(t.export_words(&dir.join("export.fxlb")).unwrap().empty);
    // an export's mark under another comment is another's list
    prepared("# 词库\n# youmo-words 1\n你泥 ni'ni 5\n".as_bytes(), "a.txt", &out).unwrap();
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "# 词库\n你泥 ni'ni 5\n");
}

#[test]
fn an_import_not_on_the_disk_is_said_and_done_again_by_another_engine() {
    let (p, dir) = (pack("unsaved"), scratch("unsaved-files"));
    let (out, backup) = (dir.join("in"), dir.join("backup"));
    let open = |user: &str| Typist::open(&p, Some(&dir.join(user)), ZONE, NOW).unwrap();
    std::fs::write(&out, "# youmo-words 1\n你泥 ni'ni\n").unwrap();
    let mut t = open("lists");
    // where the list is written before it is renamed
    let blocked = dir.join("lists/words.added.new");
    std::fs::create_dir_all(blocked.join("x")).unwrap();
    assert_eq!(t.import_prepared(&out, "", Some(0)), Ok(ImportDone::Unsaved));
    t.export_words(&backup).unwrap();
    std::fs::create_dir_all(dir.join("restored/words.added.new/x")).unwrap();
    assert_eq!(open("restored").import_prepared(&backup, "", None), Ok(ImportDone::Unsaved));
    std::fs::remove_dir_all(&blocked).unwrap();
    assert!(t.close(5000).unwrap());
    let done = ImportDone::Words { imported: 0, added: 1, blocked: 0, unread: 0 };
    assert_eq!(open("lists").import_prepared(&out, "", Some(0)), Ok(done));

    // English's blocks are a list of their own
    std::fs::write(&out, "# youmo-words 1\n!@en teh\n").unwrap();
    std::fs::create_dir_all(dir.join("english/words.en.blocked.new/x")).unwrap();
    assert_eq!(open("english").import_prepared(&out, "", Some(0)), Ok(ImportDone::Unsaved));

    // a record that does not open
    std::fs::write(&out, "你泥 ni'ni 5\n").unwrap();
    std::fs::create_dir_all(dir.join("record/learn.log/x")).unwrap();
    assert_eq!(open("record").import_prepared(&out, "", Some(1)), Ok(ImportDone::Unsaved));
}

#[test]
fn the_imported_words_a_keyboard_holds_bound_a_list_and_a_restore_but_not_the_users_own() {
    let (p, dir) = (pack("within"), scratch("within-files"));
    let (one, two, own, backup) = (dir.join("1"), dir.join("2"), dir.join("own"), dir.join("backup"));
    std::fs::write(&one, "泥泥 ni'ni 5\n").unwrap();
    std::fs::write(&two, "你泥 ni'ni 5\n泥你 ni'ni 5\n").unwrap();
    std::fs::write(&own, "# youmo-words 1\n你你 ni'ni\n").unwrap();
    let files = |t: &Typist| t.import_batches().unwrap().into_iter().map(|b| b.file).collect::<Vec<_>>();
    let done = |imported, added| Ok((ImportDone::Words { imported, added, blocked: 0, unread: 0 }, 0));

    let a = Typist::open(&p, Some(&dir.join("a")), ZONE, NOW).unwrap();
    assert_eq!(a.import_within(&two, "two", Some(2), 2), done(2, 0));
    assert_eq!(a.import_within(&one, "one", Some(1), 2), Ok((ImportDone::Full, 0)));
    assert_eq!(a.import_within(&own, "own", Some(0), 2), done(0, 1), "full, and still the user's own");
    a.export_words(&backup).unwrap();

    let b = Typist::open(&p, Some(&dir.join("b")), ZONE, NOW).unwrap();
    b.import_within(&one, "one", Some(1), 2).unwrap();
    assert_eq!(b.import_within(&backup, "", None, 2), Ok((ImportDone::Restored, 2)));
    assert_eq!(files(&b), ["one"], "what was there stays");
    assert_eq!(texts_of(&b, WordKind::Added)[0].0, "你你");
}

#[test]
fn a_restore_onto_a_phone_past_the_limit_takes_none_of_its_own_lists() {
    let (p, dir) = (pack("over"), scratch("over-files"));
    let list = dir.join("list");
    let import = |t: &Typist, name: &str, lines: &str| {
        std::fs::write(&list, lines).unwrap();
        t.import_prepared(&list, name, Some(lines.lines().count())).unwrap();
    };
    let files = |t: &Typist| t.import_batches().unwrap().into_iter().map(|b| b.file).collect::<Vec<_>>();
    let copy = |name: &str, lists: &[(&str, &str)]| {
        let t = Typist::open(&p, Some(&dir.join(name)), ZONE, NOW).unwrap();
        t.put_word("你你", "ni ni", false).unwrap();
        lists.iter().for_each(|(file, lines)| import(&t, file, lines));
        let to = dir.join(format!("{name}.fxlb"));
        t.export_words(&to).unwrap();
        to
    };
    let (mine, theirs) = (("mine", "你泥 ni'ni 5\n泥你 ni'ni 5\n"), ("theirs", "泥泥 ni'ni 5\n"));
    for (name, backup, dropped) in [
        ("none", copy("none-from", &[]), 0),
        ("some", copy("some-from", &[mine, theirs]), 1),
        ("shared", copy("shared-from", &[mine]), 0),
    ] {
        let phone = Typist::open(&p, Some(&dir.join(name)), ZONE, NOW).unwrap();
        import(&phone, mine.0, mine.1);
        assert_eq!(phone.import_within(&backup, "", None, 1), Ok((ImportDone::Restored, dropped)), "{name}");
        assert_eq!(files(&phone), ["mine"], "{name}");

        // the same merged as an engine opens
        let user = dir.join(format!("{name}-waiting"));
        let open = || Opener::new().open(&p, Some(&user), ZONE, Duration::ZERO).unwrap().unwrap();
        let mut phone = open();
        import(&phone, mine.0, mine.1);
        phone.close(5000).unwrap();
        let stash = user.join("learn.restore/1");
        std::fs::create_dir_all(&stash).unwrap();
        std::fs::copy(&backup, stash.join("learning.fxlb")).unwrap();
        let phone = open();
        assert_eq!(phone.trim_restored(&user, 1), Ok(dropped), "{name}");
        assert_eq!(files(&phone), ["mine"], "{name}");
    }
}

#[test]
fn a_restore_the_keyboard_merged_is_trimmed_later_but_no_list_imported_since() {
    let (p, dir) = (pack("later"), scratch("later-files"));
    let (list, user) = (dir.join("in"), dir.join("user"));
    let open = || Opener::new().open(&p, Some(&user), ZONE, Duration::ZERO).unwrap().unwrap();
    let import = |t: &Typist, name: &str, line: &str| {
        std::fs::write(&list, line).unwrap();
        t.import_prepared(&list, name, Some(1)).unwrap();
    };
    let files = |t: &Typist| t.import_batches().unwrap().into_iter().map(|b| b.file).collect::<Vec<_>>();
    let wait = |name: &str, bytes: &[u8]| {
        let stash = user.join("learn.restore").join(name);
        std::fs::create_dir_all(&stash).unwrap();
        std::fs::write(stash.join("learning.fxlb"), bytes).unwrap();
    };
    let other = Typist::open(&p, Some(&dir.join("other")), ZONE, NOW).unwrap();
    import(&other, "theirs", "你泥 ni'ni 5\n");
    other.export_words(&dir.join("copy")).unwrap();

    open().close(5000).unwrap();
    wait("1", &std::fs::read(dir.join("copy")).unwrap());
    open().close(5000).unwrap();
    let mut keyboard = open();
    import(&keyboard, "since", "泥你 ni'ni 5\n");
    keyboard.close(5000).unwrap();
    let mut app = open();
    assert_eq!(app.trim_restored(&user, 0), Ok(1));
    assert_eq!(files(&app), ["since"]);
    assert_eq!(app.trim_restored(&user, 0), Ok(0), "once");
    app.close(5000).unwrap();

    // one that does not read brings nothing, and the copy there is of the restore before it
    wait("2", b"no backup");
    let app = open();
    assert_eq!(app.trim_restored(&user, 0), Ok(0));
    assert_eq!(files(&app), ["since"]);
}

#[test]
fn a_restore_trimmed_leaves_the_words_the_users_lists_have_too() {
    let (p, dir) = (pack("trimmed-shared"), scratch("trimmed-shared-files"));
    let (list, user) = (dir.join("in"), dir.join("user"));
    let open = || Opener::new().open(&p, Some(&user), ZONE, Duration::ZERO).unwrap().unwrap();
    let import = |t: &Typist, name: &str, lines: &str| {
        std::fs::write(&list, lines).unwrap();
        t.import_prepared(&list, name, Some(lines.lines().count())).unwrap();
    };
    let other = Typist::open(&p, Some(&dir.join("other")), ZONE, NOW).unwrap();
    import(&other, "theirs", "你泥 ni'ni 5\n泥你 ni'ni 5\n泥泥 ni'ni 5\n");
    other.export_words(&dir.join("copy")).unwrap();

    // one list from before the restore, one the user brought in after it, which the restored one had first
    let mut t = open();
    import(&t, "before", "你泥 ni'ni 5\n");
    t.close(5000).unwrap();
    let stash = user.join("learn.restore/1");
    std::fs::create_dir_all(&stash).unwrap();
    std::fs::rename(dir.join("copy"), stash.join("learning.fxlb")).unwrap();
    let mut t = open();
    import(&t, "since", "泥你 ni'ni 5\n");
    t.close(5000).unwrap();
    let mut t = open();
    assert_eq!(t.trim_restored(&user, 2), Ok(1), "the one no list of the user's has");
    let left = |t: &Typist| t.import_batches().unwrap().into_iter().map(|b| (b.file, b.left)).collect::<Vec<_>>();
    let both = ["since", "before"].map(|file| (file.to_string(), 1));
    assert_eq!(left(&t), both);
    t.close(5000).unwrap();
    assert_eq!(left(&open()), both);
}

#[test]
fn every_restore_merged_before_the_app_looks_is_trimmed_and_nothing_else() {
    let (p, dir) = (pack("twice"), scratch("twice-files"));
    let list = dir.join("in");
    let import = |t: &Typist, name: &str, line: &str| {
        std::fs::write(&list, line).unwrap();
        t.import_prepared(&list, name, Some(1)).unwrap();
    };
    let files = |t: &Typist| t.import_batches().unwrap().into_iter().map(|b| b.file).collect::<Vec<_>>();
    let backup = |name: &str, line: &str| {
        let t = Typist::open(&p, Some(&dir.join(name)), ZONE, NOW).unwrap();
        import(&t, name, line);
        t.export_words(&dir.join(format!("{name}.fxlb"))).unwrap();
        dir.join(format!("{name}.fxlb"))
    };
    let (first, second) = (backup("first", "你泥 ni'ni 5\n"), backup("second", "泥泥 ni'ni 5\n"));
    let (own, restored) = ("泥你 ni'ni 5\n", |user: &Path, name: &str, from: &Path| {
        let stash = user.join("learn.restore").join(name);
        std::fs::create_dir_all(&stash).unwrap();
        std::fs::copy(from, stash.join("learning.fxlb")).unwrap();
    });
    let open = |user: &Path| Opener::new().open(&p, Some(user), ZONE, Duration::ZERO).unwrap().unwrap();

    // merged, but not deleted: merged again once the user has imported a list
    let user = dir.join("left");
    restored(&user, "1", &first);
    let mut t = open(&user);
    import(&t, "own", own);
    t.close(5000).unwrap();
    restored(&user, "1", &first);
    let mut t = open(&user);
    assert_eq!(t.trim_restored(&user, 0), Ok(1));
    assert_eq!(files(&t), ["own"]);
    t.close(5000).unwrap();
    // and again after what it brought was taken back
    restored(&user, "1", &first);
    let t = open(&user);
    assert_eq!((t.trim_restored(&user, 0), files(&t)), (Ok(1), vec!["own".to_string()]));

    // two of them, the user's list between
    let user = dir.join("two");
    restored(&user, "1", &first);
    let mut t = open(&user);
    import(&t, "own", own);
    t.close(5000).unwrap();
    restored(&user, "2", &second);
    let t = open(&user);
    assert_eq!((t.trim_restored(&user, 0), files(&t)), (Ok(2), vec!["own".to_string()]));

    // left before the copy that is there was made, by a restore on the page
    let user = dir.join("dated");
    let mut t = open(&user);
    import(&t, "own", own);
    t.import_prepared(&second, "", None).unwrap();
    t.close(5000).unwrap();
    restored(&user, "1", &first);
    let t = open(&user);
    assert_eq!((t.trim_restored(&user, 0), files(&t)), (Ok(1), vec!["second".to_string(), "own".to_string()]));

    // a revert, and a clear, whose ids begin anew
    for clear in [false, true] {
        let user = dir.join(format!("anew-{clear}"));
        restored(&user, "1", &first);
        let t = open(&user);
        assert!(user.join("learn.restored").exists());
        if clear {
            t.clear_learned(true).map(|_| ()).unwrap()
        } else {
            t.revert_words().unwrap()
        }
        assert!(!user.join("learn.restored").exists(), "{clear}");
    }
}

#[test]
fn a_restore_waiting_is_merged_at_the_opening_trimmed_and_taken_back() {
    let (p, dir) = (pack("waiting"), scratch("waiting-files"));
    let (list, user) = (dir.join("in"), dir.join("user"));
    let open = || Opener::new().open(&p, Some(&user), ZONE, Duration::ZERO).unwrap().unwrap();
    let import = |t: &Typist, name: &str, lines: &str| {
        std::fs::write(&list, lines).unwrap();
        t.import_prepared(&list, name, Some(lines.lines().count())).unwrap();
    };
    let files = |t: &Typist| t.import_batches().unwrap().into_iter().map(|b| b.file).collect::<Vec<_>>();
    let added = |t: &Typist| texts_of(t, WordKind::Added).into_iter().map(|w| w.0).collect::<Vec<_>>();

    let other = Typist::open(&p, Some(&dir.join("other")), ZONE, NOW).unwrap();
    import(&other, "theirs", "你泥 ni'ni 5\n泥你 ni'ni 5\n");
    other.put_word("你你", "ni ni", false).unwrap();
    other.export_words(&dir.join("copy")).unwrap();

    let mut t = open();
    import(&t, "mine", "泥泥 ni'ni 5\n");
    t.close(5000).unwrap();
    let stash = user.join("learn.restore/1");
    std::fs::create_dir_all(&stash).unwrap();
    std::fs::rename(dir.join("copy"), stash.join("learning.fxlb")).unwrap();

    let mut t = open();
    assert_eq!((files(&t).len(), added(&t)), (2, vec!["你你".to_string()]));
    assert_eq!(t.trim_restored(&user, 2), Ok(2));
    assert_eq!(files(&t), ["mine"]);
    t.close(5000).unwrap();
    assert!(!stash.exists());

    let mut t = open();
    t.revert_words().unwrap();
    t.close(5000).unwrap();
    let t = open();
    assert_eq!((files(&t), added(&t)), (vec!["mine".to_string()], vec![]));
}

#[test]
fn a_batch_taken_back_leaves_the_file_unless_another_holds_the_store() {
    let (p, dir) = (pack("purged"), scratch("purged-files"));
    let (list, user) = (dir.join("in"), dir.join("user"));
    let open = || Opener::new().open(&p, Some(&user), ZONE, Duration::ZERO).unwrap().unwrap();
    let learned = || std::fs::read(user.join("learn.log")).unwrap();
    let has = |log: &[u8], name: &str| log.windows(name.len()).any(|w| w == name.as_bytes());
    let import = |t: &Typist, name: &str, line: &str| {
        std::fs::write(&list, line).unwrap();
        t.import_prepared(&list, name, Some(1)).unwrap();
    };
    let mut keyboard = open();
    import(&keyboard, "first", "你泥 ni'ni 5\n");
    import(&keyboard, "second", "泥你 ni'ni 5\n");
    let batches = keyboard.import_batches().unwrap();
    let first = batches.iter().find(|b| b.file == "first").unwrap();

    let was = learned();
    assert!(has(&was, "first"));
    let mut app = open();
    assert!(!app.keeps());
    assert_eq!(app.purge_import(first), Ok(0));
    app.close(5000).unwrap();
    assert!(learned() == was, "the keyboard's record as it was");
    keyboard.close(5000).unwrap();

    let mut app = open();
    assert_eq!(app.purge_import(first), Ok(1));
    assert!(app.record_saved().unwrap() && !has(&learned(), "first"));
    // the engine goes on, and writes to the new file
    import(&app, "third", "你泥 ni'ni 5\n");
    app.close(5000).unwrap();
    let files: Vec<String> = open().import_batches().unwrap().into_iter().map(|b| b.file).collect();
    assert_eq!(files, ["third", "second"]);
}

#[test]
fn a_kept_backup_is_restored_and_taken_back() {
    let (p, dir) = (pack("kept-backups"), scratch("kept-backups-files"));
    let (user, copy) = (dir.join("user"), dir.join("copy"));
    let t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    let added = || texts_of(&t, WordKind::Added).into_iter().map(|w| w.0).collect::<Vec<_>>();
    t.set_auto_backup(false).unwrap();
    assert_eq!(t.kept_backups(), Ok((vec![], None)));
    t.put_word("你泥", "ni ni", false).unwrap();
    t.export_words(&copy).unwrap();
    t.remove_words(WordKind::Added, &t.user_words(WordKind::Added).unwrap()).unwrap();
    let kept = user.join(youmo_engine::learn::backup::backups::DIR);
    std::fs::create_dir_all(&kept).unwrap();
    std::fs::rename(&copy, kept.join("learn-1.fxlb")).unwrap();
    let (rows, revert) = t.kept_backups().unwrap();
    assert_eq!((rows.len(), revert), (1, None), "{:?}", std::fs::read_dir(&kept).unwrap().collect::<Vec<_>>());
    assert!(rows[0].own && added().is_empty());
    assert_eq!(t.restore_kept(&rows[0].name, MAX_WORDS), Ok((ImportDone::Restored, 0)));
    assert!(added() == ["你泥"] && t.kept_backups().unwrap().1.is_some());
    assert_eq!(t.revert_restore(), Ok(ImportDone::Restored));
    assert!(added().is_empty());
    t.delete_backup(&rows[0].name).unwrap();
    assert!(t.kept_backups().unwrap().0.is_empty() && t.restore_kept(&rows[0].name, MAX_WORDS).is_err());
}

#[test]
fn a_change_in_memory_alone_is_told() {
    let (p, dir) = (pack("told"), scratch("told-files"));
    let open = |user: &str| Typist::open(&p, Some(&dir.join(user)), ZONE, NOW).unwrap();
    let put = |t: &Typist| t.kept(|t| t.put_word("你泥", "ni ni", false)).unwrap().is_some();
    assert!(put(&open("fine")));
    std::fs::create_dir_all(dir.join("lists/words.added.new/x")).unwrap();
    assert!(!put(&open("lists")));
    // a record that does not open
    std::fs::create_dir_all(dir.join("record/learn.log/x")).unwrap();
    let t = open("record");
    assert!(t.keeps() && !t.record_saved().unwrap());
    assert!(!put(&t));
}

#[test]
fn a_picked_file_of_no_words_or_past_the_limits_is_refused_and_nothing_written() {
    let out = scratch("refused-in").join("in");
    let format = |bytes: &[u8], name: &str| match prepared(bytes, name, &out) {
        Err(Refusal::Format(r)) => r,
        other => panic!("{other:?}"),
    };
    assert_eq!(format(b"\0\x01\x02\x03", "film.mp4"), Reason::Binary);
    assert_eq!(format(b"", "empty.txt"), Reason::NoWords);
    assert_eq!(format(b"no cells", "a.scel"), Reason::Unreadable);
    assert_eq!(format(b"no trie", "A.DICT"), Reason::Unreadable);
    assert_eq!(format(&vec![b'\n'; MAX_TEXT + 1], "long.txt"), Reason::TooLarge);
    let words = "你泥 ni'ni 1\n".repeat(MAX_WORDS + 1);
    assert!(matches!(prepared(words.as_bytes(), "many.txt", &out), Err(Refusal::Words)));
    // the user's own export is held to its lines
    let own = format!("# youmo-words 1\n{}", "你 ni\n".repeat(MAX_LINES + 1));
    assert!(matches!(prepared(own.as_bytes(), "own.txt", &out), Err(Refusal::Words)));
    let learned = format!("# youmo-words 1\n{}", "~ 你 ni 1.0\n".repeat(MAX_LEARNED + 1));
    assert!(matches!(prepared(learned.as_bytes(), "own.txt", &out), Err(Refusal::Words)));
    assert!(!out.exists());
}

#[test]
fn common_words_are_listed_checked_imported_and_typed() {
    let mut t = Typist::open(&pack("common-words"), None, ZONE, NOW).unwrap();
    let strings = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let word = common_word("你泥", "ni ni", &strings(&[" 米 ", "", "糸"])).unwrap();
    assert_eq!((word.pinyin.as_str(), &word.replacements), ("ni'ni", &strings(&["米", "糸"])));
    // two characters' initials spell a syllable off full pinyin's 26 keys
    assert_eq!((&word.keys, word.full_only), (&strings(&["nini", "nn"]), true));
    assert_eq!(common_word("你泥", "ni", &strings(&["米"])), Err("NO_PINYIN"));
    assert_eq!(common_word("你泥", "ni ni", &strings(&["a b"])), Err("BLANK_IN_REPLACEMENT"));

    // what the file has that is not read stays in it
    let file = common_words_text(std::slice::from_ref(&word), "# youmo-common-words 1\n# 我的\n你[ni]\t尔\n").unwrap();
    assert_eq!(file, "# youmo-common-words 1\n你泥[ni'ni]\t米\t糸\n# 我的\n");
    assert_eq!(common_words_of(&file), Some(vec![word.clone()]));
    let later = "# youmo-common-words 2\n";
    assert_eq!(common_words_of(later), None);
    assert!(common_words_text(&[], later).is_err());

    // a word without its pinyin takes the dictionary's
    let made =
        t.import_common_words(std::slice::from_ref(&word), "你泥[ni'ni] 泥\n亭乩 尼\nx 尼\n".as_bytes()).unwrap();
    assert_eq!((made.added, made.updated, made.full.len()), (1, 1, 0));
    assert_eq!(made.skipped, [(3, "x 尼".to_string(), "NO_PINYIN")]);
    assert_eq!(made.list.iter().map(|w| w.pinyin.as_str()).collect::<Vec<_>>(), ["ni'ni", "wo'men"]);
    assert_eq!(
        t.import_common_words(&[], b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").err().unwrap(),
        youmo_engine::user::word_lists::NOT_TEXT
    );
    // a word list picked by mistake: the first reasons alone, a line's start, and no more than so many lines
    let wrong = |lines: usize, end: &str| {
        t.import_common_words(&[], format!("x{}{end}", "y".repeat(99)).repeat(lines).as_bytes())
    };
    let made = wrong(20_000, "\r\n").unwrap();
    assert_eq!((made.passed, made.skipped.len(), made.skipped[0].1.len()), (20_000, 8, 64));
    assert!(wrong(20_001, "\n").is_err() && wrong(20_001, "\r").is_err());

    t.set_additions("", &file, "").unwrap();
    assert_eq!(typed(&mut t, "nini").candidates[..2], ["米", "糸"]);
    t.reset().unwrap();
    t.set_additions("", "", "").unwrap();
    assert!(!typed(&mut t, "nini").candidates.contains(&"糸".to_string()));
}

// the parity grid's data: a few hundred made-up characters of every group
fn rare_pack(name: &str) -> PathBuf {
    let p = scratch(name).join("text.youmopack");
    let read = |name: &str| std::fs::read(fixture().with_file_name("user").join(name)).unwrap();
    let (data, levels) = (read("rare-pinyin.data"), read("rare-levels.data"));
    let files: [(&str, &[u8]); 3] =
        [("manifest.json", b"{}"), ("engine/pinyin.data", &data), ("engine/charlevels.data", &levels)];
    std::fs::write(&p, stored_zip(&files)).unwrap();
    p
}

fn rare_shown(p: &RarePage, rows: &[Row]) -> String {
    let row = |r: &Row| match *r {
        Row::Cell(i) => p.cell(i).unwrap().0,
        Row::Letter(l) => (l as char).into(),
        Row::Head(level, n) => format!("{}{n}", level.name()),
    };
    rows.iter().map(row).collect::<Vec<_>>().join(" ")
}

#[test]
fn rare_characters_are_listed_changed_taken_back_and_held() {
    let mut t = Typist::open(&rare_pack("rare"), None, ZONE, NOW).unwrap();
    let mut p = t.rare_page("").unwrap().unwrap();
    let held = |p: &RarePage| p.groups().iter().map(|g| g.held).collect::<Vec<_>>();
    let group = |level, total, held, undrawn| Group { level, total, held, unread: 0, undrawn };
    assert_eq!(p.groups()[..2], [group(Level::Ext, 9, 9, 0), group(Level::L3, 18, 0, 0)]);
    assert_eq!((p.on(), p.held_count()), (false, 0), "off until turned on");
    assert_eq!(rare_shown(&p, &p.rows(Level::Ext)), "h 𠀴 l 𠁵 m 𠁛 n 𠄄 x 𠁎 y 𠀚 𠃝 z 𠃷 𠁁");
    // what the phone cannot draw is left out of the rows and samples
    let cell = |p: &RarePage, c: &str| p.chars().iter().position(|x| x == c).unwrap();
    assert_eq!(p.samples(Level::Ext)[0], "𠮷", "picked, though no cell");
    let picked = ["𠮷", "𡃁", "𨋢", "𠹷", "𦧲"].map(|c| cell(&p, c));
    p.set_undrawn(&[&picked[..], &[cell(&p, "𠁵"), cell(&p, "𠀚")]].concat());
    assert_eq!(rare_shown(&p, &p.rows(Level::Ext)), "h 𠀴 m 𠁛 n 𠄄 x 𠁎 y 𠃝 z 𠃷 𠁁");
    assert_eq!(p.groups()[0], group(Level::Ext, 9, 9, 2));
    assert_eq!(p.samples(Level::Ext), ["𩵋", "𠀴", "𠁛", "𠄄", "𠃝", "𠃷"]);

    let Search::Rows(rows) = p.search(" 𠃷").unwrap() else { panic!() };
    assert_eq!(rare_shown(&p, &rows), "EXT1 z 𠃷");
    let Search::Rows(rows) = p.search("XING").unwrap() else { panic!() };
    assert!(rare_shown(&p, &rows).starts_with("EXT2 h 𠀴 x 𠁎 L3"));
    assert_eq!(p.search("，").unwrap(), Search::NotOurs("，".into()));
    assert_eq!(p.search("q").unwrap(), Search::Rows(vec![]));

    p.set_on(true).unwrap();
    assert!(!p.can_undo(), "the switch is no step");
    p.set(&[cell(&p, "𠃷")], false).unwrap();
    assert_eq!(held(&p), [8, 0, 0, 0]);
    assert_eq!(p.held_in("𠃷𠄄我𠄄").unwrap(), ["𠄄"]);
    p.check_group(Level::Ext).unwrap();
    assert_eq!(held(&p), [9, 0, 0, 0], "some held: all");
    assert!(p.undo() && !p.undo());
    assert_eq!((held(&p), p.changes()), (vec![8, 0, 0, 0], 2));
    p.check_group(Level::L3).unwrap();
    p.check_group(Level::L3).unwrap();
    assert_eq!(held(&p), [8, 0, 0, 0], "all held: none");
    assert!(p.can_undo());

    // laid over the file as it is then, its own lines kept; a change made meanwhile is still to save
    let file = p.updated("on\t0\nlater\tyes\n").unwrap();
    assert_eq!(file, "# youmo-rare-chars 1\non\t1\ngroups\tEXT\nallow\t𠃷\nblock\t\nlater\tyes\n");
    assert!(!p.undo(), "on its way to the file");
    let sent = p.changes();
    p.reset().unwrap();
    p.saved(&file, sent).unwrap();
    assert_eq!((p.changes(), p.can_undo(), held(&p)), (1, false, vec![9, 0, 0, 0]));

    let mut offered = |text: &str| {
        t.set_additions("", "", text).unwrap();
        let shown = typed(&mut t, "zhong").candidates;
        t.reset().unwrap();
        shown.contains(&"𠃷".to_string())
    };
    assert!(offered("") && offered(&file), "let through");
    assert!(!offered(&p.updated(&file).unwrap()), "held");

    // a later version's is off, and neither changed nor written over
    let later = "# youmo-rare-chars 2\non\t1\n";
    assert!(offered(later) && p.updated(later).is_err());
    let mut p = t.rare_page(later).unwrap().unwrap();
    assert!(p.newer() && p.reset().is_err() && p.changes() == 0);
    // without the levels there is no page
    assert!(Typist::open(&pack("rare-none"), None, ZONE, NOW).unwrap().rare_page("").unwrap().is_none());
}

#[test]
fn a_glide_reads_as_the_letters_it_goes_over() {
    let mut t = Typist::open(&pack("glide"), None, ZONE, NOW).unwrap();
    let centres: Vec<_> = ["qwertyuiop", "asdfghjkl", "zxcvbnm"]
        .iter()
        .zip([0.5, 1.0, 2.0])
        .enumerate()
        .flat_map(|(row, (keys, left))| {
            keys.encode_utf16().enumerate().map(move |(i, c)| (c, (left + i as f32, 1.5 * row as f32)))
        })
        .collect();
    let line = |word: &str| -> Vec<f32> {
        let at = |c: u16| centres.iter().find(|k| k.0 == c).unwrap().1;
        let keys: Vec<_> = word.encode_utf16().map(at).collect();
        keys.windows(2)
            .flat_map(|w| (0..=10).map(move |i| (w[0], w[1], i as f32 / 10.0)))
            .flat_map(|(a, b, s)| [a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s])
            .collect()
    };
    assert!(t.glides());
    // words the fixture has
    for (word, read) in [("maguo", "ma'guo"), ("quren", "qu'ren"), ("leyi", "le'yi")] {
        let shown = t.glide(line(word), &centres, (false, false), true).unwrap().unwrap();
        assert_eq!(shown.preedit, read);
        t.reset().unwrap();
        assert_eq!(shown.candidates.first(), typed(&mut t, word).candidates.first(), "{word}");
        t.reset().unwrap();
    }
}

#[test]
fn what_is_typed_cleared_is_typed_again() {
    let mut t = Typist::open(&pack("cleared"), None, ZONE, NOW).unwrap();
    let before = typed(&mut t, "nihao");
    let (r, again) = t.clear_typed(true).unwrap();
    assert_eq!((r.preedit.as_str(), r.candidates.len(), again), ("", 0, true));
    let r = t.retype(true).unwrap().unwrap();
    assert_eq!((r.preedit, r.candidates), (before.preedit, before.candidates));
    assert_eq!(t.retype(true).unwrap(), None);
    t.clear_typed(true).unwrap();
    t.set_nine(true).unwrap();
    assert_eq!(t.retype(true).unwrap(), None, "typed on other keys");
}

#[test]
fn a_stroke_by_name() {
    assert_eq!(Key::named("stroke:h"), Some(Key::Stroke('h')));
    assert_eq!((Key::named("stroke:a"), Key::named("stroke:hs"), Key::named("stroke:")), (None, None, None));
    let mut t = Typist::open(&pack("stroke-key"), None, ZONE, NOW).unwrap();
    assert!(t.filters_by_strokes());
    let idle = t.key(Key::Stroke('z'), true).unwrap();
    assert!(idle.commit.is_empty() && idle.preedit.is_empty(), "{idle:?}");
    let typing = typed(&mut t, "nihao");
    let drawn = t.key(Key::Stroke('p'), true).unwrap();
    assert!(drawn.commit.is_empty() && !drawn.handed_back && drawn.preedit.starts_with(&typing.preedit), "{drawn:?}");
}

#[test]
fn a_stroke_and_a_tone_filter_what_every_method_composes_and_write_nothing() {
    let mut t = Typist::open(&full_pack("filters", true), None, ZONE, NOW).unwrap();
    let methods = [(im::WUBI, "a"), (im::WUBI_PINYIN, "a"), (im::CANGJIE, "c"), (im::ERBI, "n"), (im::ZIRANMA, "d")];
    for (method, keys) in methods {
        t.set_method(method, true).unwrap();
        assert!(t.filters_by_strokes(), "{method}");
        let all = typed(&mut t, keys);
        let drawn = t.key(Key::Stroke('h'), true).unwrap();
        assert!(drawn.commit.is_empty() && !drawn.handed_back, "{method}: {drawn:?}");
        assert_eq!(drawn.preedit, format!("{} 一", all.preedit), "{method}");
        assert_ne!(drawn.candidates, all.candidates, "{method}");
        let toned = t.key(Key::Filter(FilterAct::Tone(2)), true).unwrap();
        assert_eq!((toned.commit.as_str(), toned.preedit), ("", format!("{}ˊ", drawn.preedit)), "{method}");
        t.key(Key::named("backspace").unwrap(), true).unwrap();
        let back = t.key(Key::named("backspace").unwrap(), true).unwrap();
        assert_eq!((back.preedit, back.candidates), (all.preedit, all.candidates), "{method}");
        t.reset().unwrap();
    }
    t.set_method(im::STROKE, true).unwrap();
    assert!(!t.filters_by_strokes());
    let all = typed(&mut t, "h");
    let toned = t.key(Key::Filter(FilterAct::Tone(2)), true).unwrap();
    assert_eq!((toned.commit.as_str(), toned.preedit), ("", format!("{} ˊ", all.preedit)));
}

#[test]
fn the_bars_filter_by_name() {
    assert_eq!(Key::named("filter:stroke:h"), Some(Key::Filter(FilterAct::Stroke(b'h' as u16))));
    assert_eq!(Key::named("filter:tone:4"), Some(Key::Filter(FilterAct::Tone(4))));
    assert_eq!(Key::named("filter:singles:on"), Some(Key::Filter(FilterAct::Singles(true))));
    assert_eq!(Key::named("filter:singles:off"), Some(Key::Filter(FilterAct::Singles(false))));
    assert_eq!(Key::named("filter:clear"), Some(Key::Filter(FilterAct::Clear)));
    for bad in ["filter:tone:5", "filter:tone:0", "filter:stroke:a", "filter:singles", "filter:"] {
        assert_eq!(Key::named(bad), None, "{bad}");
    }
}

// 展开候选's bar on pinyin: lone characters for as long as the input, tones over them, backspace the last tone first
// @Uat("PY-145", "PY-187")
#[test]
fn the_bar_lists_lone_characters_and_tones_till_the_input_ends() {
    let alone = |r: &Reply| !r.candidates.is_empty() && r.candidates.iter().all(|c| c.chars().count() == 1);
    let mut t = Typist::open(&pack("filter-bar"), None, ZONE, NOW).unwrap();
    let idle = t.key(Key::Filter(FilterAct::Singles(true)), true).unwrap();
    assert!(idle.preedit.is_empty() && idle.candidates.is_empty() && !idle.singles_only, "{idle:?}");
    let typing = typed(&mut t, "nihao");
    assert!(!alone(&typing), "{typing:?}");
    let singles = t.key(Key::Filter(FilterAct::Singles(true)), true).unwrap();
    assert!(alone(&singles) && singles.preedit == typing.preedit && singles.singles_only, "{singles:?}");
    let toned = t.key(Key::Filter(FilterAct::Tone(3)), true).unwrap();
    assert!(toned.preedit.ends_with(" ˇ") && alone(&toned), "{toned:?}");
    // the fixture has no readings, so none is dropped by tone here: core's filter tests hold which are
    // the tone back, then pinyin's own backspace: lone characters stay
    let back = t.key(Key::Backspace, true).unwrap();
    assert_eq!((back.preedit.as_str(), back.candidates.clone()), (typing.preedit.as_str(), singles.candidates.clone()));
    let shorter = t.key(Key::Backspace, true).unwrap();
    assert!(shorter.preedit.len() < typing.preedit.len() && alone(&shorter), "{shorter:?}");
    let all = t.key(Key::Filter(FilterAct::Singles(false)), true).unwrap();
    assert!(!alone(&all) && !all.singles_only, "{all:?}");
    t.key(Key::Filter(FilterAct::Singles(true)), true).unwrap();
    // picks till the input ends (unlearned, so the order stays): the next starts with every candidate
    let mut picked = t.pick_nth(0, false).unwrap();
    for n in 0.. {
        if picked.preedit.is_empty() {
            break;
        }
        assert!(n < 32, "a pick that leaves the input as it was: {picked:?}");
        // the fixture's lone characters may read less than a syllable, leaving none for the rest
        if picked.candidates.is_empty() {
            t.key(Key::Filter(FilterAct::Singles(false)), true).unwrap();
        }
        picked = t.pick_nth(0, false).unwrap();
    }
    let next = typed(&mut t, "nihao");
    assert_eq!((next.candidates, next.singles_only), (typing.candidates, false));
}

#[test]
fn the_bars_clear_drops_tones_and_keeps_lone_characters() {
    let mut t = Typist::open(&pack("filter-clear"), None, ZONE, NOW).unwrap();
    let typing = typed(&mut t, "hao");
    let singles = t.key(Key::Filter(FilterAct::Singles(true)), true).unwrap();
    t.key(Key::Filter(FilterAct::Tone(4)), true).unwrap();
    t.key(Key::Filter(FilterAct::Tone(1)), true).unwrap();
    let cleared = t.key(Key::Filter(FilterAct::Clear), true).unwrap();
    assert_eq!((cleared.preedit, cleared.candidates), (typing.preedit, singles.candidates));
}

// 双拼, 逐字: each character picked takes its own stroke, the next one's filters what is left, and backspace past it
// gives the pick back with its stroke
// @Uat("PY-347")
#[test]
fn a_stroke_a_character_outlasts_the_picks_of_the_characters_before_it() {
    let mut t = Typist::open(&full_pack("per-char", false), None, ZONE, NOW).unwrap();
    t.set_method(im::SHUANGPIN, true).unwrap();
    t.set_options("HIGH", &options(&[("StrokeMode", "PerChar")])).unwrap();
    typed(&mut t, "womfui");
    for stroke in ['n', 'h'] {
        t.key(Key::Stroke(stroke), true).unwrap();
    }
    let drawn = t.key(Key::Stroke('p'), true).unwrap();
    assert_eq!((drawn.preedit.as_str(), drawn.candidates[0].as_str()), ("wo men shi 丶一丿", "亭乨于"));
    let one = drawn.candidates.iter().position(|c| c == "亭").expect("a character of the start") as i32;
    let after_tap = t.pick_nth(one, false).unwrap();
    assert_eq!((after_tap.commit.as_str(), after_tap.preedit.as_str()), ("", "亭men shi 一丿"));
    let left = t.candidates(0, 100).unwrap();
    let next = left.iter().position(|c| c == "乨").unwrap_or_else(|| panic!("{left:?}")) as i32;
    assert_eq!(t.pick_nth_of_all(next, false).unwrap().preedit, "亭乨shi 丿");
    t.reset().unwrap();
    typed(&mut t, "womfui");
    for stroke in ['n', 'h', 'p'] {
        t.key(Key::Stroke(stroke), true).unwrap();
    }
    t.pick_nth(one, false).unwrap();
    let mut back = [(); 6].map(|_| t.key(Key::Backspace, true).unwrap().preedit);
    back.reverse();
    assert_eq!(back[0], "wo 丶", "{back:?}");
    let next = typed(&mut t, "ui");
    assert!(!next.preedit.contains('丶'), "a key drops it: {next:?}");
}

// what is typed goes in for the user (a long press's symbol): a picked character never goes with strokes that keep
// nothing of the rest, nor with a first candidate reading only part of it
// @Uat("PY-347")
#[test]
fn committing_the_first_puts_in_what_was_picked_and_all_that_is_left() {
    let mut t = Typist::open(&full_pack("per-char-commit", false), None, ZONE, NOW).unwrap();
    t.set_method(im::SHUANGPIN, true).unwrap();
    t.set_options("HIGH", &options(&[("StrokeMode", "PerChar")])).unwrap();
    let after_ting = |t: &mut Typist, strokes: [char; 3]| {
        typed(t, "womfui");
        for stroke in strokes {
            t.key(Key::Stroke(stroke), true).unwrap();
        }
        let one =
            t.candidates(0, 100).unwrap().iter().position(|c| c == "亭").expect("a character of the start") as i32;
        t.pick_nth_of_all(one, false).unwrap()
    };
    // with none left for the rest: what it commits without strokes
    typed(&mut t, "womfui");
    t.key(Key::Stroke('n'), true).unwrap();
    let one = t.candidates(0, 100).unwrap().iter().position(|c| c == "亭").expect("a character of the start") as i32;
    assert_eq!(t.pick_nth_of_all(one, false).unwrap().preedit, "亭men shi");
    let plain = t.commit_first(false).unwrap().commit;
    assert!(plain.starts_with('亭') && plain.chars().count() == 3, "{plain}");
    let left = after_ting(&mut t, ['n', 'n', 'n']);
    assert_eq!((left.preedit.as_str(), left.candidates.len()), ("亭men shi 丶丶", 0));
    let r = t.commit_first(false).unwrap();
    assert_eq!((r.commit, r.preedit.as_str()), (plain, ""));
    let left = after_ting(&mut t, ['n', 's', 's']);
    assert_eq!((left.preedit.as_str(), left.candidates[0].as_str()), ("亭men shi 丨丨", "乫"));
    let r = t.commit_first(false).unwrap();
    assert!(r.commit.starts_with("亭乫") && r.commit.chars().count() == 3 && r.preedit.is_empty(), "{r:?}");
    // nothing picked: strokes that keep nothing drop it all, as ever
    typed(&mut t, "womfui");
    let none = ['z'; 6].map(|s| t.key(Key::Stroke(s), true).unwrap());
    let none = &none[5];
    assert_eq!((none.preedit.is_empty(), none.candidates.len()), (false, 0));
    assert_eq!(t.commit_first(true).unwrap().commit, "");
}

#[test]
fn the_cursor_moves_in_what_is_typed() {
    let mut t = Typist::open(&pack("cursor"), None, ZONE, NOW).unwrap();
    let r = typed(&mut t, "nihao");
    assert_eq!(r.preedit_cursor as usize, r.preedit.len());
    let left = t.key(Key::named("left").unwrap(), true).unwrap();
    assert!(left.preedit_cursor < r.preedit_cursor && !left.handed_back && left.cursor_back == 0, "{left:?}");
    let x = t.key(Key::Char('x'), true).unwrap();
    assert!(x.preedit.contains('x') && !x.preedit.ends_with('x'), "{}", x.preedit);
    let right = t.key(Key::named("right").unwrap(), true).unwrap();
    assert!(right.preedit_cursor > x.preedit_cursor, "{right:?}");
    // past the start the key stays in what is typed
    for _ in 0..9 {
        let r = t.key(Key::Left, true).unwrap();
        assert_eq!((r.cursor_back, r.preedit.is_empty()), (0, false));
    }
}

// how often the first word is in the learning log after ni, a pick, [between], hao, a pick
fn first_word_learned(name: &str, between: fn(&mut Typist, &str)) -> usize {
    let dir = scratch(name);
    let mut t = Typist::open(&pack(name), Some(&dir), ZONE, NOW).unwrap();
    typed(&mut t, "ni");
    let first = t.pick_nth(0, true).unwrap().commit;
    between(&mut t, &first);
    typed(&mut t, "hao");
    t.pick_nth(3, true).unwrap();
    t.close(5000).unwrap();
    let log = std::fs::read(dir.join("learn.log")).unwrap();
    log.windows(first.len()).filter(|w| *w == first.as_bytes()).count()
}

#[test]
fn a_field_that_shows_no_text_learns_no_pair_with_what_was_written() {
    let paired = first_word_learned("unseen-paired", |_, _| {});
    let unseen = first_word_learned("unseen", |t, before| t.unseen_field(before, true).unwrap());
    let reset = first_word_learned("unseen-reset", |t, _| drop(t.reset().unwrap()));
    assert_eq!((unseen, reset), (paired - 1, paired - 1), "the second pick's record has no word before it");
}

// how often vex is in what English learned of vex, [between], the
fn vex_learned(name: &str, between: &dyn Fn(&mut Typist)) -> usize {
    let dir = scratch(name);
    let mut t = Typist::open(&full_pack(name, false), Some(&dir), ZONE, NOW).unwrap();
    t.set_method(im::ENGLISH, true).unwrap();
    for word in ["vex", "the"] {
        typed(&mut t, word);
        assert_eq!(t.key(Key::Space, true).unwrap().commit, format!("{word} "));
        if word == "vex" {
            between(&mut t);
        }
    }
    t.close(5000).unwrap();
    let log = std::fs::read(dir.join("learn.log")).unwrap();
    log.windows(3).filter(|w| w == b"vex").count()
}

#[test]
fn english_words_typed_one_after_another_are_learned_so_where_the_app_shows_no_text() {
    type Between<'a> = &'a dyn Fn(&mut Typist);
    let unseen = |t: &mut Typist| t.unseen_field("vex ", true).unwrap();
    let left = |t: &mut Typist, key: Key| assert!(t.key(key, true).unwrap().handed_back);
    let rows: [(&str, bool, Between); 9] = [
        ("shown", true, &|_| {}),
        ("unseen", true, &unseen),
        ("unseen-letter-taken-back", true, &|t| {
            unseen(t);
            typed(t, "a");
            assert!(!t.key(Key::Backspace, true).unwrap().handed_back);
        }),
        ("read", false, &|t| t.read_before("vex ").unwrap()),
        ("unseen-empty", false, &|t| {
            unseen(t);
            t.field("", None, false, false, true).unwrap();
        }),
        ("unseen-return", false, &|t| {
            unseen(t);
            left(t, Key::Enter);
        }),
        ("unseen-backspace", true, &|t| {
            unseen(t);
            left(t, Key::Backspace);
        }),
        ("empty", false, &|t| t.field("", None, false, false, true).unwrap()),
        ("reset", false, &|t| drop(t.reset().unwrap())),
    ];
    let alone = vex_learned("english-alone", &|t| drop(t.reset().unwrap()));
    let got: Vec<_> = rows.iter().map(|(name, _, between)| (*name, vex_learned(name, between) - alone)).collect();
    assert_eq!(got, rows.map(|(name, pairs, _)| (name, usize::from(pairs))));
}

#[test]
fn candidate_readings_come_one_per_character_while_asked_for() {
    let mut t = Typist::open(&pack("readings-asked"), None, ZONE, NOW).unwrap();
    assert!(typed(&mut t, "hao").readings.is_empty(), "none asked for");
    t.reset().unwrap();
    t.set_options("HIGH", &options(&[("CandidateReading", "Pinyin")])).unwrap();
    let r = typed(&mut t, "hao");
    assert_eq!(r.readings.len(), r.candidates.len(), "{r:?}");
    let one = r.candidates.iter().position(|c| c.chars().count() == 1).expect("a character offered");
    assert!(r.readings[one].len() == 1 && r.readings[one][0].starts_with('h'), "{r:?}");
    let page = t.candidates_read(0, 4).unwrap();
    assert_eq!(
        (&page.words[..], &page.readings[..]),
        (&r.candidates[..4], &r.readings[..4]),
        "the expanded page's the same"
    );
}

// 展开候选's bar on a table: a key past the code commits the first lone character shown, and the code it starts
// lists every candidate again
// @Uat("TBL-93")
#[test]
fn a_tables_top_commits_the_first_lone_character_and_the_next_code_lists_all() {
    let mut t = Typist::open(&full_pack("filter-top", false), None, ZONE, NOW).unwrap();
    t.set_method(im::WUBI, true).unwrap();
    let alone = typed(&mut t, "k");
    t.reset().unwrap();
    let typing = typed(&mut t, "jk");
    let singles = t.key(Key::Filter(FilterAct::Singles(true)), true).unwrap();
    let first = singles.candidates[0].clone();
    assert!(
        first.chars().count() == 1 && first != typing.candidates[0] && singles.singles_only,
        "{typing:?} {singles:?}"
    );
    let topped = t.key(Key::Char('k'), true).unwrap();
    assert_eq!(
        (topped.commit, topped.preedit, topped.candidates, topped.singles_only),
        (first, alone.preedit, alone.candidates, false)
    );
}

// the bar's top follows 顶字, not 直接上屏: 五码顶字 tops the lone character shown, 顶字 off takes the key into the code
// @Uat("TBL-97")
#[test]
fn a_tables_filtered_top_is_top_on_nexts_alone() {
    let rows = [
        // 顶字 on, 直接上屏 off: the filtered lone character goes up, k starts anew
        ("False", "True", "topped"),
        // 直接上屏 on, 顶字 off: nothing goes up, k is the code's third key
        ("True", "False", "into the code"),
    ];
    for (auto, top, why) in rows {
        let mut t = Typist::open(&full_pack(&format!("filter-top-{auto}"), false), None, ZONE, NOW).unwrap();
        t.set_method(im::WUBI, true).unwrap();
        t.set_options("HIGH", &options(&[("Wubi/AutoSelect", auto), ("Wubi/TopOnNext", top)])).unwrap();
        let alone = typed(&mut t, "k");
        t.reset().unwrap();
        let longer = typed(&mut t, "jkk");
        t.reset().unwrap();
        typed(&mut t, "jk");
        let first = filter(&mut t, FilterAct::Singles(true)).candidates[0].clone();
        let next = t.key(Key::Char('k'), true).unwrap();
        if top == "True" {
            assert_eq!((&next.commit, &next.preedit), (&first, &alone.preedit), "{why}: {next:?}");
        } else {
            assert_eq!((next.commit.as_str(), &next.preedit), ("", &longer.preedit), "{why}: {next:?}");
        }
    }
}

// a pack with an aux code table giving `hao`'s second, third and fourth lone characters codes the first has not
fn aux_pack(name: &str) -> (PathBuf, Vec<String>) {
    aux_pack_of(name, ["zz", "ab", "ac", "bc"])
}

// the pack's tables beside 自然码's: each types by its own codes, one the pack lacks offers nothing and fails nothing, and
// 乱序17 takes those coded by initials
// @Uat("PY-431")
#[test]
fn an_aux_code_of_the_text_packs_is_offered_where_the_pack_has_its_table() {
    let (plain, lone) = aux_pack("aux-of-the-pack");
    // characters the engine tells a table of initials by, as 墨奇码 and as 五笔 86 code them
    let initials = format!("{}=qx\n林=mm\n钱=jj\n打=fd\n说=yx\n河=dk\n花=cb\n地=ty\n妈=nm\n笑=vy\n轻=ig\n", lone[1]);
    let shapes = format!("{}=qf\n林=ss\n钱=qg\n打=rs\n说=yu\n河=is\n花=aw\n地=fb\n妈=vc\n笑=tt\n轻=lc\n", lone[1]);
    let data = std::fs::read(fixture()).unwrap();
    let files: [(&str, &[u8]); 4] = [
        ("manifest.json", b"{}"),
        ("engine/pinyin.data", &data),
        ("engine/table/auxcode-moqi.data", initials.as_bytes()),
        ("engine/table/auxcode-wubi86.data", shapes.as_bytes()),
    ];
    let p = scratch("aux-of-the-pack-tables").join("tables.youmopack");
    std::fs::write(&p, stored_zip(&files)).unwrap();
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    assert_eq!(t.aux_codes_lacking(), ["Moran", "Hexing", "Huma", "Wubi98"]);
    let mut kept = |scheme: &str| {
        t.reset().unwrap();
        t.set_options("HIGH", &options(&[("AuxCode", scheme)])).unwrap();
        if !typed(&mut t, "hao").aux_code_offered {
            return None;
        }
        filter(&mut t, FilterAct::Aux);
        t.key(Key::Char('q'), true).unwrap();
        Some(t.key(Key::Char(if scheme == "Moqi" { 'x' } else { 'f' }), true).unwrap().candidates)
    };
    assert_eq!(kept("Moqi"), Some(vec![lone[1].clone()]));
    assert_eq!(kept("Wubi86"), Some(vec![lone[1].clone()]));
    assert_eq!(kept("Moran"), None, "no table of it in the pack");
    assert_eq!(kept("NewerThanThis"), None, "a later version's scheme is Off");
    t.set_method(im::SHUANGPIN, true).unwrap();
    let mut on_luan17 = |scheme: &str| {
        t.reset().unwrap();
        t.set_options("HIGH", &options(&[("ShuangpinProfile", "Luan17"), ("AuxCode", scheme)])).unwrap();
        typed(&mut t, "hb").aux_code_offered
    };
    assert!(on_luan17("Moqi"));
    assert!(!on_luan17("Wubi86"));
    let old = Typist::open(&plain, None, ZONE, NOW).unwrap();
    assert_eq!(old.aux_codes_lacking().len(), 6, "a pack before v5");
}

// the same with [codes] for its first four
fn aux_pack_of(name: &str, codes: [&str; 4]) -> (PathBuf, Vec<String>) {
    let mut t = Typist::open(&pack(name), None, ZONE, NOW).unwrap();
    let r = typed(&mut t, "hao");
    let lone: Vec<String> = r.candidates.iter().filter(|c| c.chars().count() == 1).take(4).cloned().collect();
    assert_eq!(lone.len(), 4, "{r:?}");
    let table: String = lone.iter().zip(codes).map(|(c, code)| format!("{c}={code}\n")).collect();
    let p = scratch(name).join("aux.youmopack");
    let data = std::fs::read(fixture()).unwrap();
    let files: [(&str, &[u8]); 3] =
        [("manifest.json", b"{}"), ("engine/pinyin.data", &data), ("engine/auxcode.data", table.as_bytes())];
    std::fs::write(&p, stored_zip(&files)).unwrap();
    (p, lone)
}

fn filter(t: &mut Typist, act: FilterAct) -> Reply {
    t.key(Key::Filter(act), true).unwrap()
}

// @Uat("SP-133")
#[test]
fn shuangpins_last_keys_are_the_code_without_the_form_key_where_the_setting_says() {
    let (p, lone) = aux_pack("aux-direct");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    t.set_method(im::SHUANGPIN, true).unwrap();
    for (button, direct) in [("True", "True"), ("True", "False"), ("False", "True"), ("False", "False")] {
        t.reset().unwrap();
        let set = [
            ("ShuangpinProfile", "Ziranma"),
            ("AuxCode", "Ziranma"),
            ("AuxCodeButton", button),
            ("AuxCodeDirect", direct),
        ];
        t.set_options("HIGH", &options(&set)).unwrap();
        // hk is 自然码's hao, ab the second of its lone characters
        let r = typed(&mut t, "hkab");
        assert_eq!(r.aux_code_offered, button == "True", "{set:?}: {r:?}");
        let first = (r.candidates[0].as_str(), r.preedit.as_str());
        assert_eq!(first == (lone[1].as_str(), "hao ·ab"), direct == "True", "{set:?}: {r:?}");
    }
}

// 辅助码 on pinyin: 形 offered while typing, letters typed into the code keep the first characters whose code fits,
// backspace takes a letter then the code, space picks the filtered first
// @Uat("PY-340")
#[test]
fn an_aux_code_keeps_the_candidates_whose_first_character_fits_and_space_picks_the_first_kept() {
    let (p, lone) = aux_pack("aux-code");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    let off = typed(&mut t, "hao");
    assert!(!off.aux_code_offered && !off.aux_code_on, "the setting's off: {off:?}");
    let all = off.candidates.clone();
    t.reset().unwrap();
    t.set_options("HIGH", &options(&[("AuxCode", "Ziranma")])).unwrap();
    assert!(!t.key(Key::Filter(FilterAct::Aux), true).unwrap().aux_code_on, "nothing typed");
    let typing = typed(&mut t, "hao");
    assert!(typing.aux_code_offered && !typing.aux_code_on && typing.candidates == all, "{typing:?}");
    let on = filter(&mut t, FilterAct::Aux);
    assert!(on.aux_code_on && on.candidates == all && on.preedit == format!("{} ·", typing.preedit), "{on:?}");
    // a lone character's codes drawn above it, as 拆字's readings
    let at = on.candidates.iter().position(|c| *c == lone[1]).unwrap();
    assert_eq!(on.readings[at], vec!["ab".to_string()], "{on:?}");
    let a = t.key(Key::Char('a'), true).unwrap();
    assert_eq!(
        (a.candidates.clone(), a.preedit.clone()),
        (vec![lone[1].clone(), lone[2].clone()], format!("{} ·a", typing.preedit))
    );
    let ac = t.key(Key::Char('c'), true).unwrap();
    assert_eq!(ac.candidates, vec![lone[2].clone()]);
    let past = t.key(Key::Char('d'), true).unwrap();
    assert_eq!((past.candidates, past.preedit), (ac.candidates.clone(), ac.preedit.clone()), "past the longest code");
    t.key(Key::Backspace, true).unwrap();
    t.key(Key::Backspace, true).unwrap();
    let begun = t.key(Key::Backspace, true).unwrap();
    assert!(!begun.aux_code_on && begun.preedit == typing.preedit && begun.candidates == all, "{begun:?}");
    filter(&mut t, FilterAct::Aux);
    t.key(Key::Char('b'), true).unwrap();
    let picked = t.key(Key::Space, true).unwrap();
    assert_eq!((picked.commit.as_str(), picked.aux_code_on), (lone[3].as_str(), false));
    let next = typed(&mut t, "hao");
    assert!(next.aux_code_offered && !next.aux_code_on, "{next:?}");
}

// 18 键: pinyin and the aux code typed by the grouped keys' codes, a key's every letter fitting its place
// @Uat("PY-341")
#[test]
fn an_aux_code_typed_on_the_18_keys_takes_any_letter_of_a_key() {
    let (p, lone) = aux_pack("aux-keys18");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    t.set_options("HIGH", &options(&[("AuxCode", "Ziranma")])).unwrap();
    // the platforms' 18 keys, a key's index after PINYIN_18's first, as nine_key's digits
    let g18 = youmo_engine::pinyin::NineKeyLetters::g18();
    use youmo_engine::runtime::keyboard::{G18_FIRST, PINYIN_18};
    let code =
        |letter: char| char::from_u32((PINYIN_18.0 + i32::from(g18.key(letter as u16)) - G18_FIRST) as u32).unwrap();
    let key = |t: &mut Typist, letter: char| t.key(Key::Char(code(letter)), true).unwrap();
    let mut typing = Reply::default();
    for c in "hao".chars() {
        typing = key(&mut t, c);
    }
    assert!(typing.aux_code_offered && typing.candidates.contains(&lone[1]), "{typing:?}");
    assert!(filter(&mut t, FilterAct::Aux).aux_code_on);
    key(&mut t, 'a');
    // xc's c: lone[2]'s ac fits, lone[1]'s ab does not
    let xc = key(&mut t, 'c');
    assert_eq!(xc.candidates, vec![lone[2].clone()], "{xc:?}");
    assert!(xc.preedit.ends_with(" ·ax"), "a key shown by its first letter: {xc:?}");
    t.key(Key::Backspace, true).unwrap();
    // bn's b: lone[1]'s ab
    let bn = key(&mut t, 'n');
    assert_eq!(bn.candidates, vec![lone[1].clone()], "{bn:?}");
    let picked = t.key(Key::Space, true).unwrap();
    assert_eq!(picked.commit, lone[1]);
}

// 乱序17: a code's letter typed by the key labelled with the initial it stands for, a, e and o by Q, the codes and
// what is typed shown as the keys' labels; the setting is the one the other schemes read
// @Uat("SP-95")
#[test]
fn an_aux_code_on_luan17_is_typed_by_the_initials_on_its_keys() {
    let (p, lone) = aux_pack_of("aux-luan17", ["zz", "jv", "ks", "ou"]);
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    t.set_method(im::SHUANGPIN, true).unwrap();
    t.set_options("HIGH", &options(&[("ShuangpinProfile", "Luan17"), ("AuxCode", "Ziranma")])).unwrap();
    let typing = typed(&mut t, "hb");
    assert!(typing.aux_code_offered && lone.iter().all(|c| typing.candidates.contains(c)), "{typing:?}");
    let on = filter(&mut t, FilterAct::Aux);
    let code = |c: &String| on.readings[on.candidates.iter().position(|x| x == c).unwrap()].clone();
    assert_eq!(
        lone.iter().map(code).collect::<Vec<_>>(),
        [["WZWZ"], ["JKZh"], ["JKMS"], ["QSh"]].map(|c| c.map(String::from))
    );
    let mut key = |k: Key| t.key(k, true).unwrap();
    let j = key(Key::Char('j'));
    assert_eq!(j.candidates, [lone[1].clone(), lone[2].clone()], "j and k");
    assert!(j.preedit.ends_with(" ·JK"), "{j:?}");
    let jz = key(Key::Char('z'));
    assert_eq!(jz.candidates, [lone[1].clone()]);
    assert!(jz.preedit.ends_with(" ·JKZh"), "{jz:?}");
    key(Key::Backspace);
    assert_eq!(key(Key::Char('m')).candidates, [lone[2].clone()], "s is on M");
    key(Key::Backspace);
    key(Key::Backspace);
    let q = key(Key::Char('q'));
    assert_eq!(q.candidates, [lone[3].clone()], "no initial");
    assert!(key(Key::Char('s')).preedit.ends_with(" ·QSh"));
    assert_eq!(key(Key::Space).commit, lone[3]);
    // the same setting, another scheme: the letters themselves
    t.set_options("HIGH", &options(&[("ShuangpinProfile", "Xiaohe"), ("AuxCode", "Ziranma")])).unwrap();
    typed(&mut t, "hc");
    filter(&mut t, FilterAct::Aux);
    let jv = t.key(Key::Char('j'), true).unwrap();
    assert_eq!((jv.candidates, jv.readings), (vec![lone[1].clone()], vec![vec!["jv".to_string()]]));
}

// @Uat("HK-71")
#[test]
fn on_luan17_a_hardware_key_its_keyboard_has_not_is_that_letter() {
    let (p, lone) = aux_pack_of("aux-luan17-hard", ["zz", "jv", "ks", "ou"]);
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    t.set_method(im::SHUANGPIN, true).unwrap();
    t.set_options("HIGH", &options(&[("ShuangpinProfile", "Luan17"), ("AuxCode", "Ziranma")])).unwrap();
    typed(&mut t, "hb");
    filter(&mut t, FilterAct::Aux);
    let mut key = |k: Key| t.key(k, true).unwrap();
    assert_eq!(key(Key::Char('k')).candidates, [lone[2].clone()], "k alone, not JK's j");
    key(Key::Backspace);
    let o = key(Key::Char('o'));
    assert_eq!(o.candidates, [lone[3].clone()], "o alone");
    let u = key(Key::Char('u'));
    assert_eq!((u.candidates, u.preedit.ends_with(" ·QSh")), (vec![lone[3].clone()], true), "u is Sh's");
}

// an imported table types on 乱序17 only where its letters stand for initials; elsewhere any does
// @Uat("SP-96")
#[test]
fn on_luan17_an_imported_table_not_coded_by_initials_offers_no_aux_code() {
    let (p, lone) = aux_pack("aux-luan17-imported");
    let dir = scratch("aux-luan17-imported-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    t.set_method(im::SHUANGPIN, true).unwrap();
    let offered = |t: &mut Typist, scheme: &str, keys: &str, table: &str| {
        t.reset().unwrap();
        youmo_engine::stroke::aux_code::import_into(&dir, table.as_bytes()).unwrap();
        t.set_options("HIGH", &options(&[("ShuangpinProfile", scheme), ("AuxCode", "Imported")])).unwrap();
        typed(t, keys).aux_code_offered
    };
    // ten of the characters the engine tells such a table by, as 自然码 and as 五笔 86 code them
    let by_initials = format!("{}=jv\n林=mm\n钱=jd\n打=fd\n说=yh\n河=dk\n花=ch\n地=tb\n妈=nm\n笑=vy\n轻=ig\n", lone[1]);
    let by_shape = format!("{}=qf\n林=ss\n钱=qg\n打=rs\n说=yu\n河=ik\n花=aw\n地=fb\n妈=vc\n笑=tt\n轻=lc\n", lone[1]);
    assert!(offered(&mut t, "Luan17", "hb", &by_initials));
    assert!(!offered(&mut t, "Luan17", "hb", &by_shape));
    assert!(offered(&mut t, "Xiaohe", "hc", &by_shape) && offered(&mut t, "Xiaohe", "hc", &by_initials));
}

// `` ` `` as 形 while typing, as itself (ending the input) otherwise; 形 again drops the code; 注音's nine keys have none
// @Uat("PY-341")
#[test]
fn a_grave_starts_and_ends_an_aux_code_and_some_keyboards_have_none() {
    let (p, lone) = aux_pack("aux-grave");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    t.set_options("HIGH", &options(&[("AuxCode", "Ziranma")])).unwrap();
    let typing = typed(&mut t, "hao");
    assert!(t.key(Key::Char('`'), true).unwrap().aux_code_on);
    let a = t.key(Key::Char('a'), true).unwrap();
    assert_eq!(a.candidates, vec![lone[1].clone(), lone[2].clone()]);
    let out = t.key(Key::Char('`'), true).unwrap();
    assert!(!out.aux_code_on && out.candidates == typing.candidates && out.preedit == typing.preedit, "{out:?}");
    t.reset().unwrap();
    // nothing typed: the punctuation's own choice, as before
    let plain = t.key(Key::Char('`'), true).unwrap();
    assert!(!plain.aux_code_on && plain.candidates.first().map(String::as_str) == Some("`"), "{plain:?}");
    t.reset().unwrap();
    use youmo_engine::runtime::keyboard::ZHUYIN_NINE;
    let zhuyin = t.key(Key::Char(char::from_u32(ZHUYIN_NINE.0 as u32).unwrap()), true).unwrap();
    assert!(!zhuyin.preedit.is_empty() && !zhuyin.aux_code_offered, "注音's nine keys: {zhuyin:?}");
}

fn nine(t: &mut Typist, digits: &str) -> Reply {
    let mut r = Reply::default();
    for d in digits.chars() {
        r = t.key(Key::Char(nine_key(d.to_digit(10).unwrap()).unwrap()), true).unwrap();
    }
    r
}

fn reading_above(r: &Reply, c: &str) -> Vec<String> {
    r.readings[r.candidates.iter().position(|x| x == c).unwrap()].clone()
}

// 九键: any letter of the key pressed, the letters above and on the code row as the keys print them
// @Uat("PY-384")
#[test]
fn an_aux_code_on_the_nine_keys_takes_any_letter_of_a_key() {
    let (p, lone) = aux_pack_of("aux-nine", ["zz", "jv", "ja", "ku"]);
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    t.set_options("HIGH", &options(&[("AuxCode", "Ziranma")])).unwrap();
    t.set_nine(true).unwrap();
    let typing = nine(&mut t, "426");
    assert!(typing.aux_code_offered && lone.iter().all(|c| typing.candidates.contains(c)), "{typing:?}");
    let on = filter(&mut t, FilterAct::Aux);
    assert!(on.aux_code_on && on.preedit == format!("{} ·", typing.preedit), "{on:?}");
    assert_eq!(reading_above(&on, &lone[1]), ["jv"]);
    let five = nine(&mut t, "5");
    assert_eq!(five.candidates, lone[1..].to_vec(), "{five:?}");
    assert_eq!(five.syllables, typing.syllables, "the left column stays");
    let both = nine(&mut t, "8");
    assert_eq!(both.candidates, [lone[1].clone(), lone[3].clone()], "{both:?}");
    assert_eq!(both.preedit, format!("{} ·jv", typing.preedit), "the first one's letters");
    t.key(Key::Backspace, true).unwrap();
    assert_eq!(nine(&mut t, "2").candidates, [lone[2].clone()]);
    assert_eq!(nine(&mut t, "9").candidates, [lone[2].clone()], "past the longest code");
    assert_eq!(t.key(Key::Space, true).unwrap().commit, lone[2]);
    // 分词 ends the code, as on the 14 and 18 keys, and separates
    nine(&mut t, "426");
    filter(&mut t, FilterAct::Aux);
    nine(&mut t, "5");
    let apart = nine(&mut t, "1");
    assert!(!apart.aux_code_on && apart.preedit.ends_with('\''), "{apart:?}");
}

// 连按选字母: while the code is typed a letter reached by pressing again is that key pressed, not the letter alone
#[test]
fn an_aux_code_on_the_nine_keys_takes_a_letter_pressed_again_as_its_key() {
    let (p, lone) = aux_pack_of("aux-nine-again", ["zz", "jv", "jk", "ku"]);
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    t.set_options("HIGH", &options(&[("AuxCode", "Ziranma")])).unwrap();
    t.set_nine(true).unwrap();
    nine(&mut t, "426");
    filter(&mut t, FilterAct::Aux);
    nine(&mut t, "5");
    use youmo_engine::runtime::keyboard::letter_key;
    let again = char::from_u32(letter_key(b'k'.into(), true) as u32).unwrap();
    let r = t.key(Key::Char(again), true).unwrap();
    assert_eq!((r.candidates.clone(), r.aux_code_on), (vec![lone[2].clone()], true), "{r:?}");
}

// 按键字母: a code goes by the user's own keys, shown as far as they type it
#[test]
fn an_aux_code_on_the_nine_keys_goes_by_the_users_own_letters() {
    let (p, lone) = aux_pack_of("aux-nine-own", ["zz", "jv", "qa", "ku"]);
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    t.set_options("HIGH", &options(&[("AuxCode", "Ziranma")])).unwrap();
    t.set_nine_letters("abcj,def,ghi,kl,mno,prs,tu,wxyz").unwrap();
    t.set_nine(true).unwrap();
    nine(&mut t, "426");
    let on = filter(&mut t, FilterAct::Aux);
    assert_eq!(reading_above(&on, &lone[1]), ["j"], "v is on no key");
    assert!(reading_above(&on, &lone[2]).is_empty(), "nor is q");
    assert_eq!(nine(&mut t, "2").candidates, [lone[1].clone()], "j on 2");
    t.key(Key::Backspace, true).unwrap();
    assert_eq!(nine(&mut t, "5").candidates, [lone[3].clone()]);
}

// @Uat("PY-384")
#[test]
fn an_aux_code_on_shuangpins_nine_keys_takes_any_letter_of_a_key() {
    let (p, lone) = aux_pack_of("aux-sp-nine", ["zz", "jv", "ja", "ku"]);
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    t.set_method(im::SHUANGPIN, true).unwrap();
    t.set_options("HIGH", &options(&[("ShuangpinProfile", "Ziranma"), ("AuxCode", "Ziranma")])).unwrap();
    use youmo_engine::pinyin::NineKeyLetters;
    let key = |t: &mut Typist, l: char| {
        let code = NineKeyLetters::nine_sp().key(l as u16);
        t.key(Key::Char(char::from_u32(code.into()).unwrap()), true).unwrap()
    };
    key(&mut t, 'h');
    let typing = key(&mut t, 'k');
    assert!(typing.aux_code_offered && typing.candidates.contains(&lone[1]), "{typing:?}");
    filter(&mut t, FilterAct::Aux);
    key(&mut t, 'j');
    let both = key(&mut t, 'v');
    assert_eq!(both.candidates, [lone[1].clone(), lone[3].clone()], "{both:?}");
    // the key of 微软's ing types no letter of a code
    assert!(!key(&mut t, ';').aux_code_on);
}

// 逐字: a letter a character, as many as there are characters; a pick uses its own up, backspace gives them back
// @Uat("PY-385")
#[test]
fn an_aux_code_a_character_each_goes_on_past_a_pick() {
    let mut t = Typist::open(&pack("aux-each-of"), None, ZONE, NOW).unwrap();
    // a word of two unlike characters for the same syllable twice
    let whole = typed(&mut t, "haohao").candidates;
    let word = whole.iter().find(|w| w.chars().count() == 2 && w.chars().next() != w.chars().last()).unwrap().clone();
    let (x, y) = (word.chars().next().unwrap().to_string(), word.chars().last().unwrap().to_string());
    let coded = |name: &str, a: &str, b: &str| {
        let p = scratch(name).join("aux.youmopack");
        let (data, table) = (std::fs::read(fixture()).unwrap(), format!("{x}={a}\n{y}={b}\n"));
        let files: [(&str, &[u8]); 3] =
            [("manifest.json", b"{}"), ("engine/pinyin.data", &data), ("engine/auxcode.data", table.as_bytes())];
        std::fs::write(&p, stored_zip(&files)).unwrap();
        Typist::open(&p, None, ZONE, NOW).unwrap()
    };
    let mut t = coded("aux-each", "ab", "bc");
    t.set_options("HIGH", &options(&[("AuxCode", "Ziranma"), ("AuxCodeMode", "PerChar")])).unwrap();
    let typing = typed(&mut t, "haohao");
    let on = filter(&mut t, FilterAct::Aux);
    let at = on.candidates.iter().position(|c| *c == word).unwrap();
    assert_eq!(on.readings[at], ["a", "b"], "each character's first letter over it: {on:?}");
    let a = t.key(Key::Char('a'), true).unwrap();
    assert!(!a.candidates.is_empty() && a.candidates.iter().all(|c| c.starts_with(&x)), "{a:?}");
    let ab = t.key(Key::Char('b'), true).unwrap();
    assert_eq!((&ab.candidates[0], &ab.preedit), (&word, &format!("{} ·ab", typing.preedit)), "{ab:?}");
    let past = t.key(Key::Char('c'), true).unwrap();
    assert_eq!(past.preedit, ab.preedit, "no letter past the characters typed");
    let at = past.candidates.iter().position(|c| *c == x).unwrap();
    let rest = t.key(Key::Char(char::from_digit(at as u32 + 1, 10).unwrap()), true).unwrap();
    assert!(rest.aux_code_on && rest.preedit.ends_with(" ·b") && rest.candidates[0] == y, "{rest:?}");
    // the rest's letter, the code, its keys, then the pick, whose letter returns
    t.key(Key::Backspace, true).unwrap();
    assert!(!t.key(Key::Backspace, true).unwrap().aux_code_on);
    let back = (0..3).map(|_| t.key(Key::Backspace, true).unwrap()).last().unwrap();
    assert!(back.aux_code_on && back.preedit == "hao ·a", "{back:?}");
    // 首字: the second letter is the same character's
    t.reset().unwrap();
    t.set_options("HIGH", &options(&[("AuxCode", "Ziranma")])).unwrap();
    typed(&mut t, "haohao");
    filter(&mut t, FilterAct::Aux);
    t.key(Key::Char('b'), true).unwrap();
    let bc = t.key(Key::Char('c'), true).unwrap();
    assert!(!bc.candidates.is_empty() && bc.candidates.iter().all(|c| c.starts_with(&y)), "{bc:?}");
    // 任意字: both letters the same character's, wherever it stands
    t.reset().unwrap();
    t.set_options("HIGH", &options(&[("AuxCode", "Ziranma"), ("AuxCodeMode", "Any")])).unwrap();
    typed(&mut t, "haohao");
    filter(&mut t, FilterAct::Aux);
    t.key(Key::Char('b'), true).unwrap();
    let bc = t.key(Key::Char('c'), true).unwrap();
    let at = bc.candidates.iter().position(|c| *c == word).unwrap();
    assert_eq!(bc.readings[at], ["", "bc"], "{bc:?}");
    assert!(bc.candidates.iter().all(|c| c.contains(&y)), "{bc:?}");
    // 首字: every code of the first character over it, nothing over the next
    let mut t = coded("aux-each-head", &format!("ab\n{x}=cd"), "bc");
    t.set_options("HIGH", &options(&[("AuxCode", "Ziranma")])).unwrap();
    typed(&mut t, "haohao");
    let on = filter(&mut t, FilterAct::Aux);
    let at = on.candidates.iter().position(|c| *c == word).unwrap();
    assert_eq!(
        (&on.readings[at][..], on.hints.is_empty()),
        (&["ab cd".to_string(), String::new()][..], true),
        "{on:?}"
    );
    // codes spelt as syllables are drawn as they are, not toned or in 注音
    let mut t = coded("aux-each-syllables", "ou", "la");
    for style in ["Off", "Pinyin", "Zhuyin"] {
        t.reset().unwrap();
        let ways = [("AuxCode", "Ziranma"), ("AuxCodeMode", "Any"), ("CandidateReading", style)];
        t.set_options("HIGH", &options(&ways)).unwrap();
        typed(&mut t, "haohao");
        let on = filter(&mut t, FilterAct::Aux);
        let at = on.candidates.iter().position(|c| *c == word).unwrap();
        assert_eq!(on.readings[at], ["ou", "la"], "{style}: {on:?}");
    }
}

// a code that keeps nothing holds space and punctuation rather than commit what it turned away; the expanded list shows the codes; the
// long press's menu keeps a code begun
#[test]
fn an_aux_code_keeping_nothing_holds_space_the_whole_list_shows_codes_and_the_menu_keeps_the_code() {
    let (p, lone) = aux_pack("aux-none");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    t.set_options("HIGH", &options(&[("AuxCode", "Ziranma")])).unwrap();
    let typing = typed(&mut t, "hao");
    filter(&mut t, FilterAct::Aux);
    let a = t.key(Key::Char('a'), true).unwrap();
    let WordPage { words: list, readings, .. } = t.candidates_read(0, 10).unwrap();
    assert_eq!((list, readings), (a.candidates.clone(), vec![vec!["ab".to_string()], vec!["ac".to_string()]]));
    t.key(Key::Backspace, true).unwrap();
    let none = t.key(Key::Char('q'), true).unwrap();
    assert!(none.candidates.is_empty() && none.aux_code_on, "{none:?}");
    for k in [Key::Space, Key::Char(',')] {
        let held = t.key(k, true).unwrap();
        assert!(held.commit.is_empty() && held.aux_code_on && held.preedit == none.preedit, "{held:?}");
    }
    t.key(Key::Backspace, true).unwrap();
    let actions = t.host.candidate_actions(t.time(), 0).unwrap();
    assert!(!actions.is_empty(), "{lone:?}");
    t.host.trigger_candidate_action(t.time(), 0, actions[0].id, typing.candidates[0].clone()).unwrap();
    let kept = t.key(Key::Char('a'), true).unwrap();
    assert!(kept.aux_code_on && kept.preedit == a.preedit, "{kept:?}");
}

// the bar and the expanded list read past the first page: their candidates show the codes too, before a letter and after
#[test]
fn candidates_past_the_first_page_show_their_aux_codes() {
    let (p, lone) = aux_pack("aux-past-page");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    t.set_options("HIGH", &options(&[("AuxCode", "Ziranma"), ("PageSize", "3"), ("StrokeSingles", "0")])).unwrap();
    typed(&mut t, "hao");
    let on = filter(&mut t, FilterAct::Aux);
    let WordPage { words: list, readings, .. } = t.candidates_read(0, 40).unwrap();
    let at = list.iter().position(|c| *c == lone[3]).unwrap();
    assert!(at >= on.candidates.len(), "{on:?}");
    assert_eq!(readings[at], ["bc"], "{list:?}");
    // a letter typed: the candidates kept
    let a = t.key(Key::Char('b'), true).unwrap();
    assert_eq!((&a.candidates[0], &a.readings[0][..]), (&lone[3], &["bc".to_string()][..]), "{a:?}");
    let page = t.candidates_read(0, 40).unwrap();
    assert_eq!((page.words, page.readings), (a.candidates, a.readings));
}

// 候选词注音 on: a typed aux code's codes are drawn above in its place, as they are, not read as pinyin
#[test]
fn with_candidate_readings_on_the_aux_codes_are_drawn_above_as_they_are() {
    let (p, lone) = aux_pack("aux-reading");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    for style in ["Pinyin", "Zhuyin"] {
        t.reset().unwrap();
        t.set_options("HIGH", &options(&[("AuxCode", "Ziranma"), ("CandidateReading", style)])).unwrap();
        typed(&mut t, "hao");
        filter(&mut t, FilterAct::Aux);
        let a = t.key(Key::Char('a'), true).unwrap();
        assert_eq!(a.candidates, vec![lone[1].clone(), lone[2].clone()], "{style}");
        assert_eq!(a.readings, vec![vec!["ab".to_string()], vec!["ac".to_string()]], "{style}: {a:?}");
    }
}

// no user directory yet (before the first unlock): no imported table and no 形, the rest typed as ever; the
// platforms open the engine anew once the directory can be written, and its sessions read the table then
#[test]
fn with_no_user_directory_an_imported_table_offers_no_aux_code() {
    let (p, _) = aux_pack("aux-no-dir");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    t.set_options("HIGH", &options(&[("AuxCode", "Imported")])).unwrap();
    let r = typed(&mut t, "hao");
    assert!(!r.aux_code_offered && !r.candidates.is_empty(), "{r:?}");
    assert!(!filter(&mut t, FilterAct::Aux).aux_code_on);
}

// an imported table in the user directory, read again once it changed
// @Uat("ST-370")
#[test]
fn an_imported_table_is_read_from_the_user_directory_as_an_input_starts() {
    let (p, lone) = aux_pack("aux-imported");
    let dir = scratch("aux-imported-user");
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    t.set_options("HIGH", &options(&[("AuxCode", "Imported")])).unwrap();
    assert!(!typed(&mut t, "hao").aux_code_offered, "none imported");
    t.reset().unwrap();
    youmo_engine::stroke::aux_code::import_into(&dir, format!("{}=qq\n", lone[2]).as_bytes()).unwrap();
    assert!(typed(&mut t, "hao").aux_code_offered);
    filter(&mut t, FilterAct::Aux);
    assert_eq!(t.key(Key::Char('q'), true).unwrap().candidates, vec![lone[2].clone()]);
}

// @Uat("PY-420")
#[test]
fn a_tap_on_the_code_lists_the_syllable_and_a_cursor_moved_does_not() {
    let mut t = Typist::open(&pack("tap-code"), None, ZONE, NOW).unwrap();
    let r = typed(&mut t, "nihao");
    assert_eq!((r.preedit.as_str(), r.code_syllables.as_slice(), r.syllable_listed), ("ni hao", &[0, 1, 3, 5][..], -1));
    assert_eq!(t.move_cursor(1).unwrap().syllable_listed, -1);
    let r = t.tap_code(1).unwrap();
    assert_eq!((r.preedit.as_str(), r.syllable_listed), ("ni hao", 0));
    assert!(r.candidates.iter().all(|c| c.chars().count() == 1), "{r:?}");
    let whole = t.move_cursor(6).unwrap();
    assert_eq!((whole.preedit.as_str(), whole.syllable_listed), ("ni hao", -1));
}

// a syllable listed is filtered by strokes or 单 as any list is, and the one picked changes it alone
// @Uat("PY-420")
#[test]
fn a_syllable_listed_is_filtered_and_the_pick_is_its_own() {
    let strokes = "hspnz".chars().map(Key::Stroke);
    let mut kept_by = 0;
    for act in strokes.chain([Key::Filter(FilterAct::Singles(true))]) {
        let mut t = Typist::open(&full_pack("tap-filter", false), None, ZONE, NOW).unwrap();
        let typing = typed(&mut t, "nihaoma");
        assert_eq!(typing.preedit, "ni hao ma");
        let listed = t.tap_code(4).unwrap().candidates;
        assert!(!listed.is_empty() && listed.iter().all(|c| c.chars().count() == 1), "{listed:?}");
        let kept = t.key(act, true).unwrap();
        assert!(kept.candidates.iter().all(|c| listed.contains(c)), "{act:?} {kept:?}");
        // no character of it starts with this stroke
        if kept.candidates.is_empty() {
            continue;
        }
        kept_by += 1;
        assert_eq!(kept.syllable_listed, 1, "{act:?}");
        let last = kept.candidates.last().unwrap().clone();
        let picked = t.pick_nth(kept.candidates.len() as i32 - 1, false).unwrap();
        assert_eq!((picked.commit.as_str(), picked.syllable_listed), ("", -1), "{act:?}");
        assert_eq!(picked.preedit.replace([' ', '\''], ""), format!("ni{last}ma"), "{act:?}");
        let back = t.key(Key::Backspace, true).unwrap();
        assert_eq!(back.preedit, "ni hao ma", "{act:?}");
    }
    assert!(kept_by >= 2, "{kept_by}");
}

/// The board's own code keys still type; what a swipe or a long press picks never does, but U.
// @Uat("KB-489", "KB-490")
#[test]
fn what_a_swipe_or_a_long_press_picks_is_no_code_of_any_methods() {
    let mut t = Typist::open(&full_pack("picks", true), None, ZONE, NOW).unwrap();
    let past = [
        (im::PINYIN, "ni", "3i'Z*"),
        (im::SHUANGPIN, "ni", "3i'Z;"),
        (im::WUBI, "a", "3zAZ"),
        (im::WUBI_PINYIN, "a", "3z'"),
        (im::CANGJIE, "c", "3a*"),
        (im::ERBI, "n", "3a;,."),
        (im::ZIRANMA, "d", "3a'"),
        (im::STROKE, "h", "3hs'*"),
    ];
    for (method, keys, picks) in past {
        t.set_method(method, true).unwrap();
        for c in picks.chars() {
            typed(&mut t, keys);
            let first = t.commit_first(true).unwrap().commit;
            typed(&mut t, keys);
            let r = t.key(Key::Picked { c, keypad: false }, true).unwrap();
            assert!(r.commit.starts_with(&first) && r.commit.len() > first.len(), "{method} {c}: {first} {}", r.commit);
            assert!(r.preedit.is_empty(), "{method} {c}: {}", r.preedit);
            let alone = t.key(Key::Picked { c, keypad: false }, true).unwrap();
            assert!(!alone.commit.is_empty() && alone.preedit.is_empty(), "{method} {c}, nothing typed");
            t.reset().unwrap();
        }
    }
    t.set_method(im::SHUANGPIN, true).unwrap();
    assert!(!t.key(Key::Picked { c: 'U', keypad: false }, true).unwrap().preedit.is_empty(), "拆字");
}

//! What a finger does past typing a key: where it touched one, and a held candidate's menu.

use crate::common_words::common_words_text;
use crate::menu::{MenuLine, TABLES, WORDS};
use crate::touch::{KeyBox, Tap};
use crate::typist::{ItemList, Key, Reply, Typist, UserList, Went, list_merged};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use youmo_engine::runtime::im;
use youmo_engine::runtime::keyboard::{AGAIN, event};
use youmo_engine_ffi::EngineError;
use youmo_host::key::{KeyStates, KeySyms};
use youmo_pack::testing::{scratch, stored_zip};

fn repo(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").join(path)
}

fn open(name: &str, user_dir: Option<&Path>) -> Typist {
    let p = scratch(name).join("text.youmopack");
    let data = std::fs::read(repo("lib/engine-rs/parity/fixture.data")).unwrap();
    std::fs::write(&p, stored_zip(&[("manifest.json", b"{}"), ("engine/pinyin.data", &data)])).unwrap();
    Typist::open(&p, user_dir, 8 * 3_600_000, Duration::ZERO).unwrap()
}

fn typed(t: &mut Typist, keys: &str) -> Reply {
    keys.chars().map(|c| t.key(Key::Char(c), true).unwrap()).last().unwrap()
}

// 40 by 56 dp keys, the second row half a key in, the third one and a half
fn qwerty() -> Vec<KeyBox> {
    let row = |keys: &str, at: f32, top: f32| {
        let key = |(i, char): (usize, char)| {
            let left = at + 40.0 * i as f32;
            KeyBox { char, left, top, right: left + 40.0, bottom: top + 56.0, stacked: false }
        };
        keys.chars().enumerate().map(key).collect::<Vec<_>>()
    };
    [row("qwertyuiop", 0.0, 0.0), row("asdfghjkl", 20.0, 56.0), row("zxcvbnm", 60.0, 112.0)].concat()
}

fn tap(keys: &[KeyBox], c: char, dx: f32) -> Tap<'_> {
    let hit = keys.iter().position(|k| k.char == c).unwrap();
    let k = keys[hit];
    Tap { keys, hit, x: (k.left + k.right) / 2.0 + dx * (k.right - k.left), y: (k.top + k.bottom) / 2.0 }
}

#[test]
fn a_touch_is_told_by_its_key_and_the_keys_around() {
    let keys = qwerty();
    let t = tap(&keys, 'g', 0.4).touch().unwrap();
    assert!((t.dx - 0.4).abs() < 1e-5 && t.dy == 0.0 && (t.width_dp, t.height_dp) == (40.0, 56.0), "{t:?}");
    let near: String = t.near.iter().map(|n| char::from(n.char as u8)).collect();
    assert_eq!(near, "fhtyv");
    assert_eq!((t.near[1].nx, t.near[1].ny, t.near[2].nx, t.near[2].ny), (1.0, 0.0, -0.5, -1.0));
    // a split keyboard's second g: the copy nearest counts
    let mut split = qwerty();
    split.push(KeyBox { char: 'h', left: 1000.0, top: 56.0, right: 1040.0, bottom: 112.0, stacked: false });
    assert_eq!(tap(&split, 'g', 0.0).touch().unwrap().near[1].nx, 1.0);
    // a key two rows high is beside both
    let tall = KeyBox { char: '0', left: 400.0, top: 0.0, right: 440.0, bottom: 112.0, stacked: false };
    let with_tall = [qwerty(), vec![tall]].concat();
    let near: String =
        tap(&with_tall, '0', 0.0).touch().unwrap().near.iter().map(|n| char::from(n.char as u8)).collect();
    assert_eq!(near, "pl");
    // stacked letters are told of the key hit and of those around it
    let mut stacked = qwerty();
    stacked.iter_mut().filter(|k| k.char == 'g').for_each(|k| k.stacked = true);
    let (g, h) = (tap(&stacked, 'g', 0.0).touch().unwrap(), tap(&stacked, 'h', 0.0).touch().unwrap());
    assert!(g.stacked && g.near.iter().all(|n| !n.stacked));
    assert!(!h.stacked && h.near.iter().any(|n| n.stacked && n.char == u16::from(b'g')));
    assert!(Tap { keys: &keys, hit: 99, x: 0.0, y: 0.0 }.touch().is_none());
}

// ime-core's KeyBoxes is held to the same table; the numbers are ten-thousandths
#[test]
fn where_a_tap_fell_is_told_as_android_tells_it() {
    let dir = repo("lib/engine-rs/parity/touch");
    youmo_golden::hold_fields(dir.to_str().unwrap(), "key-boxes", |f| {
        let of = |s: &str| s.parse::<f32>().unwrap();
        let key = |s: &str| {
            let k: Vec<&str> = s.split(' ').collect();
            let char = k[0].parse().unwrap();
            KeyBox { char, left: of(k[1]), top: of(k[2]), right: of(k[3]), bottom: of(k[4]), stacked: false }
        };
        let keys: Vec<KeyBox> = f[0].split(';').map(key).collect();
        let Some(t) = (Tap { keys: &keys, hit: f[1].parse().unwrap(), x: of(f[2]), y: of(f[3]) }).touch() else {
            return vec!["-".into()];
        };
        let said = |vs: [f32; 4]| vs.map(|v| ((f64::from(v) * 10_000.0).round() as i64).to_string()).join(" ");
        let near = t.near.iter().map(|n| format!("{} {}", n.char as u8 as char, said([n.nx, n.ny, n.nw, n.nh])));
        std::iter::once(said([t.dx, t.dy, t.width_dp, t.height_dp])).chain(near).collect()
    });
}

#[test]
fn a_letter_touched_by_its_neighbour_is_read_as_that_too() {
    let mut t = open("touch", None);
    let keys = qwerty();
    let wo = typed(&mut t, "wo").candidates[0].clone();
    let mut at = |dx: f32| {
        t.reset().unwrap();
        typed(&mut t, "w");
        t.key_at(Key::Char('i'), tap(&keys, 'i', dx), true).unwrap().candidates[0].clone()
    };
    assert_ne!(at(0.0), wo);
    assert_eq!(at(0.48), wo);
}

fn line(lines: &[MenuLine], label: &str) -> MenuLine {
    lines.iter().find(|l| l.label == label).unwrap_or_else(|| panic!("{label}: {lines:?}")).clone()
}

// @Uat("PY-29")
#[test]
fn a_held_candidate_is_pinned_put_back_blocked_and_each_taken_back() {
    let dir = scratch("menu-user").join("user");
    let mut t = open("menu", Some(&dir));
    let shown = typed(&mut t, "n").candidates;
    let (first, second) = (shown[0].clone(), shown[1].clone());
    let lines = t.menu(1, &second, true, true).unwrap();
    let done = t.menu_act(line(&lines, "固定首位").id).unwrap();
    assert_eq!((done.said.clone(), done.reply.candidates[0].clone()), (format!("已固定「{second}」"), second.clone()));
    assert_eq!(t.list_items(ItemList::Pins).unwrap().len(), 1);
    let undone = t.undo_act(done.undo).unwrap();
    assert_eq!((undone.said.as_str(), &undone.reply.candidates), ("", &shown));
    assert_eq!(t.undo_act(done.undo).unwrap().said, "已经撤销不了了");
    // 往后排, by its place in the whole list
    let lines = t.menu(0, &first, false, true).unwrap();
    let done = t.menu_act(line(&lines, "往后排").id).unwrap();
    assert!(!done.reply.candidates.contains(&first) && done.said == format!("已把「{first}」往后排"), "{done:?}");
    assert_eq!(t.list_items(ItemList::Demoted).unwrap().len(), 1);
    t.undo_act(done.undo).unwrap();
    // 屏蔽 asks first: the line itself does nothing
    let lines = t.menu(0, &first, true, true).unwrap();
    let block = line(&lines, "屏蔽");
    let asks: Vec<_> = block.then.iter().map(|l| (l.label.as_str(), l.enabled)).collect();
    let reach = format!("以后打字、手写、语音、联想都不再出现「{first}」。");
    assert_eq!(asks, [(reach.as_str(), false), ("取消", true), ("确定屏蔽", true)]);
    assert_eq!(t.menu_act(block.id).unwrap().reply.candidates, shown);
    let done = t.menu_act(block.then[2].id).unwrap();
    assert!(!done.reply.candidates.contains(&first) && done.said == format!("已屏蔽「{first}」"), "{done:?}");
    t.undo_act(done.undo).unwrap();
    // 为什么排在这, with its report to copy
    let lines = t.menu(0, &first, true, true).unwrap();
    let why = line(&lines, "为什么排在这").then;
    assert_eq!((why[0].enabled, why[1].label.as_str()), (false, "复制给开发者"));
    assert!(t.menu_act(why[1].id).unwrap().copy.is_some_and(|c| c.contains(&first)));
    // the engine's word gone from under the menu: said, not left with nothing copied
    t.engine.on_event(t.time(), im::PINYIN.into(), event::RESET, event::RESET_DROP, true, None).unwrap();
    let done = t.menu_act(why[1].id).unwrap();
    assert_eq!((done.said.as_str(), done.copy), ("候选已经变了，没做", None));
}

// @Uat("WD-43")
#[test]
fn a_phrase_and_a_common_word_are_deleted_from_the_held_candidate() {
    let mut t = open("menu-additions", None);
    let made = t.import_common_words(&[], "尼尼[ni'ni] 米 糸\n".as_bytes()).unwrap();
    let common = common_words_text(&made.list, "").unwrap();
    t.set_additions("dz,1=北京\nyx,1=邮箱\n", &common, "").unwrap();
    let saved: Arc<Mutex<Vec<(UserList, String, String)>>> = Arc::default();
    let to = saved.clone();
    t.keep_lists(Some(Box::new(move |list, was, now| {
        to.lock().unwrap().push((list, was.into(), now.into()));
        Ok(())
    })));
    for (keys, word, label, said) in [
        ("dz", "北京", "从自定义短语中删除", "已从自定义短语中删除「北京」"),
        ("nini", "米", "从常用词中删除", "已从常用词中删除「米」"),
    ] {
        assert_eq!(typed(&mut t, keys).candidates[0], word);
        let l = line(&t.menu(0, word, true, true).unwrap(), label);
        assert!(l.listed && l.then.is_empty());
        let done = t.menu_act(l.id).unwrap();
        assert_eq!((done.said.as_str(), done.undo), (said, 0));
        t.reset().unwrap();
        assert!(!typed(&mut t, keys).candidates.contains(&word.to_string()));
        t.reset().unwrap();
    }
    let rows = saved.lock().unwrap().clone();
    assert_eq!(rows[0], (UserList::Phrases, "dz,1=北京\nyx,1=邮箱\n".into(), "yx,1=邮箱\n".into()));
    assert_eq!((rows[1].0, &rows[1].1), (UserList::CommonWords, &common));
    assert!(!rows[1].2.contains('米') && rows[1].2.contains('糸'), "{}", rows[1].2);
}

// @Uat("WD-43")
#[test]
fn a_built_in_date_is_turned_off_in_a_file_that_was_not_there() {
    let mut t = open("menu-built-in", None);
    let saved: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
    let to = saved.clone();
    t.keep_lists(Some(Box::new(move |_, was, now| {
        to.lock().unwrap().push((was.into(), now.into()));
        Ok(())
    })));
    let shown = typed(&mut t, "xq").candidates;
    let at = shown.iter().position(|c| c.starts_with("星期")).unwrap_or_else(|| panic!("{shown:?}"));
    let id = line(&t.menu(at as i32, &shown[at], true, true).unwrap(), "从自定义短语中删除").id;
    t.menu_act(id).unwrap();
    let off = "xq,-2=#星期$weekday_cn\nxq,3=#周$weekday_cn\n";
    assert_eq!(*saved.lock().unwrap(), [(String::new(), off.to_string())]);
    assert_eq!(list_merged(UserList::Phrases, "", off, "").unwrap(), off);
}

// @Uat("WD-43")
#[test]
fn no_line_takes_a_phrase_out_in_a_field_that_keeps_nothing() {
    let mut t = open("menu-additions-private", None);
    t.set_additions("dz,1=北京\n", "", "").unwrap();
    typed(&mut t, "dz");
    assert!(t.menu(0, "北京", true, false).unwrap().is_empty());
}

// @Uat("WD-84")
#[test]
fn a_phrase_not_written_out_stays_and_is_said() {
    let mut t = open("menu-additions-refused", None);
    t.set_additions("dz,1=北京\n", "", "").unwrap();
    typed(&mut t, "dz");
    let delete = |t: &mut Typist| {
        let id = line(&t.menu(0, "北京", true, true).unwrap(), "从自定义短语中删除").id;
        t.menu_act(id).unwrap()
    };
    // no way to write them, then a disk that refuses
    let done = delete(&mut t);
    assert_eq!((done.said.as_str(), done.undo), ("没存下：腾出空间，再试一次", 0));
    t.keep_lists(Some(Box::new(|_, _, _| Err(std::io::ErrorKind::StorageFull.into()))));
    assert_eq!(delete(&mut t).said, "没存下：腾出空间，再试一次");
    assert!(!t.take_unkept(), "said once, and of no learned word");
    t.reset().unwrap();
    assert_eq!(typed(&mut t, "dz").candidates[0], "北京");
    t.keep_lists(Some(Box::new(|_, _, _| Ok(()))));
    assert_eq!(delete(&mut t).said, "已从自定义短语中删除「北京」");
}

// words.blocked cannot be written while a directory stands where its next version goes
// @Uat("WD-84")
#[test]
fn an_act_the_disk_refused_is_taken_back_and_can_be_tried_again() {
    let dir = scratch("menu-refused").join("user");
    let at = dir.join("words.blocked.new");
    std::fs::create_dir_all(at.join("x")).unwrap();
    let mut t = open("menu-refused-pack", Some(&dir));
    let shown = typed(&mut t, "n").candidates;
    let first = shown[0].clone();
    let block = |t: &mut Typist| {
        let id = line(&t.menu(0, &first, true, true).unwrap(), "屏蔽").then[2].id;
        t.menu_act(id).unwrap()
    };
    assert!(!t.take_unkept());
    let done = block(&mut t);
    assert_eq!((done.said.as_str(), done.undo), ("没存下：腾出空间，再试一次", 0));
    assert_eq!(done.reply.candidates, shown);
    assert!(t.take_unkept() && !t.take_unkept(), "told once");
    // what the record takes is done, whatever a list refused before
    let lines = t.menu(1, &shown[1], true, true).unwrap();
    let pin = t.menu_act(line(&lines, "固定首位").id).unwrap();
    assert_eq!(pin.said, format!("已固定「{}」", shown[1]));
    assert_eq!(t.undo_act(pin.undo).unwrap().said, "");

    std::fs::remove_dir_all(&at).unwrap();
    let done = block(&mut t);
    assert_eq!(done.said, format!("已屏蔽「{first}」"));
    assert!(!done.reply.candidates.contains(&first));
    // back in the list, and blocked again at the next start
    std::fs::create_dir_all(at.join("x")).unwrap();
    let undone = t.undo_act(done.undo).unwrap();
    assert_eq!(
        (undone.said.as_str(), undone.reply.candidates),
        ("撤销没存下：键盘重启后可能变回去，请腾出空间", shown)
    );
}

#[test]
fn a_menu_whose_list_changed_does_nothing_and_says_so() {
    let mut t = open("menu-stale", None);
    let shown = typed(&mut t, "n").candidates;
    let lines = t.menu(1, &shown[1], true, true).unwrap();
    t.reset().unwrap();
    let done = t.menu_act(line(&lines, "固定首位").id).unwrap();
    assert_eq!((done.said.as_str(), done.undo), ("候选已经变了，没做", 0));
    typed(&mut t, "n");
    assert_eq!(t.menu(1, &shown[1], true, false).unwrap(), [], "a field not to learn from");
    assert_eq!(t.menu(1, "no such", true, true).unwrap(), []);
    t.reset().unwrap();
    let marks = typed(&mut t, "$").candidates;
    assert_eq!(t.menu(0, &marks[0], true, true).unwrap(), []);
}

// a menu left open with the word at the same place in another list: pinned, it would be under the other keys
#[test]
fn a_menu_is_of_the_list_it_was_asked_for_though_the_word_is_there_again() {
    let dir = scratch("menu-again-user").join("user");
    let mut t = open("menu-again", Some(&dir));
    let shown = typed(&mut t, "n").candidates;
    let lines = t.menu(1, &shown[1], true, true).unwrap();
    t.reset().unwrap();
    assert_eq!(typed(&mut t, "n").candidates, shown);
    let done = t.menu_act(line(&lines, "固定首位").id).unwrap();
    assert_eq!((done.said.as_str(), done.undo), ("候选已经变了，没做", 0));
    // another candidate held before the tap: the line is not that one's
    let first = t.menu(0, &shown[0], true, true).unwrap();
    t.menu(1, &shown[1], true, true).unwrap();
    assert_eq!(t.menu_act(line(&first, "固定首位").id).unwrap().said, "候选已经变了，没做");
    assert_eq!(t.list_items(ItemList::Pins).unwrap().len(), 0);
}

#[test]
fn the_list_is_told_anew_by_what_changes_it_alone() {
    let mut t = open("menu-lists", None);
    let shown = typed(&mut t, "n").candidates;
    let was = t.lists();
    let lines = t.menu(1, &shown[1], true, true).unwrap();
    let why = line(&lines, "为什么排在这");
    t.menu_act(why.id).unwrap();
    assert!(t.menu_act(why.then[1].id).unwrap().copy.is_some());
    t.candidates(0, 20).unwrap();
    assert_eq!(t.lists(), was);
    t.menu_act(line(&lines, "往后排").id).unwrap();
    let acted = t.lists();
    assert_ne!(acted, was);
    t.key(Key::Char('i'), true).unwrap();
    assert_ne!(t.lists(), acted);
}

#[test]
fn the_menus_texts_are_the_apps() {
    let xml = std::fs::read_to_string(repo("app/src/main/res/values-zh-rCN/strings.xml")).unwrap();
    let app = |name: &str| {
        let at = xml.find(&format!("name=\"{name}\"")).unwrap_or_else(|| panic!("{name}"));
        let rest = &xml[at + xml[at..].find('>').unwrap() + 1..];
        let rest = rest.trim_start();
        let text = if rest.starts_with("<item") { &rest[rest.find('>').unwrap() + 1..] } else { rest };
        text[..text.find('<').unwrap()].to_string()
    };
    // `cancel` is the system's
    for (name, text) in WORDS.iter().filter(|w| w.0 != "cancel") {
        assert_eq!(*text, app(name), "{name}");
    }
    for (im, name) in TABLES {
        assert_eq!(name, app(&im.replace("engine-", "im_")), "{im}");
    }
}

// English without suggestions lets its keys through: the code that rereads a list (an act undone) is none of them
#[test]
fn a_list_reread_in_english_without_suggestions_types_nothing() {
    let mut t = open("typist-reread-english", None);
    t.set_word_hints(false);
    t.set_method("keyboard-us", true).unwrap();
    assert_eq!(t.key(Key::Char('a'), true).unwrap().commit, "a");
    assert_eq!(t.press(KeySyms::from_unicode(AGAIN), None).unwrap().commit, "");
}

#[test]
fn the_nine_keys_are_pinyins_whatever_was_typed_with() {
    let mut t = open("typist-nine-from-english", None);
    t.set_method("keyboard-us", true).unwrap();
    t.set_nine(false).unwrap();
    assert_eq!(t.method(), "engine-pinyin");
    assert!(typed(&mut t, "wo").candidates.len() > 1);
}

// the router resets a session that failed and tells that answer: the failure is only in the host's count
#[test]
fn a_failure_the_hosts_answer_does_not_tell_is_an_error() {
    let mut t = open("typist-failed-key", None);
    assert_eq!(typed(&mut t, "w").preedit, "w");
    // one whose data the pack lacks, behind the typist's back
    t.host.set_current_input_method(t.time(), "engine-wubi".into()).unwrap();
    t.host.send_key(t.time(), 'g' as i32, KeyStates::VIRTUAL, false, true, 0, None).unwrap();
    t.host.set_current_input_method(t.time(), "engine-pinyin".into()).unwrap();
    assert!(t.key(Key::Char('o'), true).is_err());
    t.reset().unwrap();
    // one of the expanded candidates' is not the next key's
    t.host.set_current_input_method(t.time(), "engine-wubi".into()).unwrap();
    t.host.send_key(t.time(), 'g' as i32, KeyStates::VIRTUAL, false, true, 0, None).unwrap();
    t.host.set_current_input_method(t.time(), "engine-pinyin".into()).unwrap();
    t.candidates(0, 5).unwrap();
    assert_eq!(typed(&mut t, "w").preedit, "w");
}

#[test]
fn shift_delete_forgets_what_the_highlighted_candidate_learned() {
    let dir = scratch("forget-hl-user").join("user");
    let mut t = open("forget-hl", Some(&dir));
    t.hardware_paging(true).unwrap();
    let shown = typed(&mut t, "ni");
    assert_eq!(shown.page_cursor, 0, "{shown:?}");
    assert!(t.forget_highlighted(true).unwrap().is_none(), "nothing learned: no line to forget by");
    let first = shown.candidates[0].clone();
    t.pick_nth(0, true).unwrap();
    typed(&mut t, "ni");
    assert!(t.forget_highlighted(false).unwrap().is_none(), "a field not to learn from");
    let done = t.forget_highlighted(true).unwrap().expect("learned");
    assert_eq!(done.said, format!("已忘掉「{first}」学到的"), "{done:?}");
    assert_ne!(done.undo, 0);
    t.reset().unwrap();
    assert!(t.forget_highlighted(true).unwrap().is_none(), "nothing shown");
}

/// A character a swipe or a long press picks: the first candidate, then it by the app, never a code nor a pick.
// @Uat("KB-489")
#[test]
fn a_picked_character_ends_what_is_typed() {
    let mut t = open("picked", None);
    let picked = |t: &mut Typist, keys: &str, name: &str| {
        keys.chars().for_each(|c| drop(t.key(Key::Char(c), true).unwrap()));
        let r = t.key(Key::named(name).unwrap(), true).unwrap();
        (r.commit, r.preedit)
    };
    let first = typed(&mut t, "nihao").candidates[0].clone();
    for (name, c) in [("picked:3", '3'), ("picked:keypad:3", '3'), ("picked:i", 'i'), ("picked:Z", 'Z')] {
        assert_eq!((format!("{first}{c}"), String::new()), picked(&mut t, "", name), "{name}");
        assert_eq!((c.to_string(), String::new()), picked(&mut t, "", name), "{name}, nothing typed");
        typed(&mut t, "nihao");
    }
    let (commit, preedit) = picked(&mut t, "", "picked:'");
    assert!(commit.starts_with(&first) && commit != first && preedit.is_empty(), "{commit} {preedit}");
    assert!(Key::named("picked:space").is_none());
}

// the field as the app shows it, told where the cursor went
struct Shown {
    before: String,
    after: String,
}

impl Shown {
    fn go(&mut self, t: &mut Typist, before: &str, after: &str) {
        (self.before, self.after) = (before.into(), after.into());
        t.moved().unwrap();
        self.tell(t, false);
    }

    fn tell(&self, t: &mut Typist, selected: bool) {
        t.field(&self.before, Some(&self.after), selected, false, true).unwrap();
    }

    fn pick(&mut self, t: &mut Typist, keys: &str, word: &str) {
        let shown = typed(t, keys);
        let at = shown.candidates.iter().position(|c| c == word).unwrap_or_else(|| panic!("{word}: {shown:?}"));
        self.before += &t.pick(at as i32, word, true).unwrap().commit;
    }

    fn backspace(&mut self, t: &mut Typist) {
        assert!(t.key(Key::Backspace, true).unwrap().handed_back);
        self.before.pop();
    }
}

// nh, its first picked, then the text after it; gone back to, taken off and typed whole. What nh gives first after that
fn corrected(name: &str, go_back: impl Fn(&mut Shown, &mut Typist)) -> String {
    let mut t = open(name, None);
    // first behind the same text once it was chosen there twice running
    for _ in 0..2 {
        t.field("甲", Some(""), false, true, true).unwrap();
        let mut f = Shown { before: "甲".into(), after: String::new() };
        f.pick(&mut t, "nh", "乴义");
        f.pick(&mut t, "w", "京");
        go_back(&mut f, &mut t);
        f.pick(&mut t, "nihao", "乲义");
        t.reset().unwrap();
    }
    t.field("甲", Some(""), false, true, true).unwrap();
    typed(&mut t, "nh").candidates[0].clone()
}

// @Uat("PY-64")
#[test]
fn a_word_gone_back_to_and_typed_again_is_learned_as_chosen_there() {
    let back = |f: &mut Shown, t: &mut Typist| {
        f.go(t, "甲乴义", "京");
        f.backspace(t);
        f.backspace(t);
    };
    assert_eq!(corrected("moved-back", back), "乲义");
    // selected and taken off by one Backspace, as its sides then show
    let selected = |f: &mut Shown, t: &mut Typist| {
        t.moved().unwrap();
        t.field("甲", Some("京"), true, false, true).unwrap();
        t.key(Key::Backspace, true).unwrap();
        f.go(t, "甲", "京");
    };
    assert_eq!(corrected("moved-back-selected", selected), "乲义");
}

// @Uat("PY-64")
#[test]
fn a_word_typed_where_the_field_is_not_surely_the_same_is_only_used() {
    // the field does not read: nothing told of where the cursor went
    let unread = |f: &mut Shown, t: &mut Typist| {
        (f.before, f.after) = ("甲乴义".into(), "京".into());
        t.reset().unwrap();
        f.backspace(t);
        f.backspace(t);
    };
    assert_eq!(corrected("moved-unread", unread), "乴义");
    // the app changed what stands after it
    let changed = |f: &mut Shown, t: &mut Typist| {
        f.go(t, "甲乴义", "别的");
        f.backspace(t);
        f.backspace(t);
    };
    assert_eq!(corrected("moved-changed", changed), "乴义");
    // typed over a selection: what it replaced is not known
    let over = |_: &mut Shown, t: &mut Typist| {
        t.moved().unwrap();
        t.field("甲", Some("京"), true, false, true).unwrap();
    };
    assert_eq!(corrected("moved-over", over), "乴义");
    // the app puts the cursor elsewhere, and what is taken off there is another's
    let elsewhere = |f: &mut Shown, t: &mut Typist| {
        f.go(t, "甲乴义京乙", "");
        f.backspace(t);
        f.backspace(t);
    };
    assert_eq!(corrected("moved-elsewhere", elsewhere), "乴义");
}

// @Uat("PY-64")
#[test]
fn a_word_typed_over_a_selection_and_deleted_is_not_used() {
    let mut t = open("over-selection", None);
    for _ in 0..3 {
        t.field("甲", Some(""), false, true, true).unwrap();
        t.field("甲", Some(""), true, false, true).unwrap();
        let mut f = Shown { before: "甲".into(), after: String::new() };
        f.pick(&mut t, "nh", "乭义");
        t.drop_predictions().unwrap();
        // no field told: the keyboard's own write
        f.backspace(&mut t);
        f.backspace(&mut t);
        t.reset().unwrap();
    }
    t.field("甲", Some(""), false, true, true).unwrap();
    assert_eq!(typed(&mut t, "nh").candidates[0], "乴义");
}

// @Uat("PY-64")
#[test]
fn only_the_first_backspace_takes_a_selection() {
    let mut t = open("selection-once", None);
    t.field("甲", Some(""), true, false, true).unwrap();
    assert!(t.key(Key::Backspace, true).unwrap().handed_back);
    assert!(!t.selected);
}

#[test]
fn the_cursor_at_the_front_of_a_text_is_no_field_sent() {
    let mut t = open("moved-front", None);
    for _ in 0..2 {
        t.field("", Some(""), false, true, true).unwrap();
        let mut f = Shown { before: String::new(), after: String::new() };
        f.pick(&mut t, "nh", "乴义");
        f.go(&mut t, "", "乴义");
        f.go(&mut t, "乴义", "");
        f.backspace(&mut t);
        f.backspace(&mut t);
        f.pick(&mut t, "nihao", "乲义");
        t.reset().unwrap();
    }
    t.field("", Some(""), false, true, true).unwrap();
    assert_eq!(typed(&mut t, "nh").candidates[0], "乲义");
}

#[test]
fn what_went_in_before_a_failure_is_known_after_it() {
    let mut t = open("typist-went", None);
    let word = typed(&mut t, "ni").candidates[0].clone();
    assert!(!t.begins());
    let sent = t.host.send_key(t.time(), KeySyms::SPACE, KeyStates::VIRTUAL, false, true, 0, None);
    assert!(t.told([sent, Err(EngineError::Closed)]).is_err());
    assert_eq!(t.went(), Went { commit: word.clone(), done: true, ..Went::default() });
    t.begins();
    assert_eq!(t.went(), Went::default());
    // the word goes in, and the key after it is the program's
    typed(&mut t, "ni");
    t.begins();
    let sent = t.host.send_key(t.time(), '@' as i32, 0, false, false, 0, None);
    assert!(sent.as_ref().is_ok_and(|o| !o.answer));
    assert!(t.told([sent, Err(EngineError::Closed)]).is_err());
    assert!(t.went().commit.starts_with(&word) && !t.went().done, "{:?}", t.went());
    // an answer before the failed one: what the failed one was asked is not done
    typed(&mut t, "ni");
    t.begins();
    let sent = t.host.send_key(t.time(), KeySyms::SPACE, KeyStates::VIRTUAL, false, true, 0, None);
    t.told([sent]).unwrap();
    assert!(t.told([Err(EngineError::Closed)]).is_err());
    assert_eq!(t.went(), Went { commit: word, ..Went::default() });
}

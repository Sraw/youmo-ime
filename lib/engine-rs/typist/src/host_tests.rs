//! What the host does around the engine, through the typist's doors: marks on offer, full width, 繁體, quick input,
//! Unicode input and the files they keep.

use crate::host::{CHAR_SELECT, OPENCC, strings};
use crate::typist::{Key, Reply, Toggle, Typist};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use youmo_engine::runtime::im;
use youmo_engine::text::u16s;
use youmo_host::chinese_converter::OpenCcData;
use youmo_pack::testing::{scratch, stored_zip};

fn repo(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").join(path)
}

fn open(pack: &Path) -> Typist {
    Typist::open(pack, None, 8 * 3_600_000, Duration::ZERO).unwrap()
}

// pinyin's fixture with [more]
fn pack(name: &str, more: &[(&str, &[u8])]) -> PathBuf {
    let p = scratch(name).join("text.youmopack");
    let data = std::fs::read(repo("lib/engine-rs/parity/fixture.data")).unwrap();
    let mut entries: Vec<(&str, &[u8])> = vec![("manifest.json", b"{}"), ("engine/pinyin.data", &data)];
    entries.extend(more);
    std::fs::write(&p, stored_zip(&entries)).unwrap();
    p
}

fn key(t: &mut Typist, c: char) -> Reply {
    t.key(Key::Char(c), true).unwrap()
}

fn typed(t: &mut Typist, keys: &str) -> Reply {
    keys.chars().map(|c| key(t, c)).last().unwrap()
}

fn toggle(t: &Typist, name: &str) -> Toggle {
    t.toggles().unwrap().into_iter().find(|s| s.name == name).unwrap_or_else(|| panic!("{:?}", t.toggles()))
}

#[test]
fn a_key_of_several_marks_offers_them_and_the_next_key_takes_the_first() {
    let mut t = open(&pack("several", &[]));
    let r = key(&mut t, '$');
    assert_eq!((r.commit.as_str(), r.preedit.as_str()), ("", "$"));
    assert_eq!(r.candidates, ["$", "￥", "＄"]);
    assert_eq!(r.hints.iter().map(String::is_empty).collect::<Vec<_>>(), [false, true, true], "half width said");
    assert_eq!(t.pick_nth(1, true).unwrap().commit, "￥");
    key(&mut t, '$');
    let r = key(&mut t, 'n');
    assert_eq!((r.commit.as_str(), r.preedit.as_str()), ("$", "n"));
    t.reset().unwrap();
    key(&mut t, '$');
    let r = t.key(Key::Backspace, true).unwrap();
    assert_eq!((r.commit.as_str(), r.preedit.as_str(), r.handed_back), ("", "", false), "taken back");
    key(&mut t, '$');
    assert_eq!(t.commit_first(true).unwrap().commit, "$");
}

#[test]
fn full_width_types_wide_characters_till_turned_off() {
    let mut t = open(&pack("wide", &[]));
    let id = toggle(&t, "fullwidth").id;
    t.toggle(id).unwrap();
    assert!(toggle(&t, "fullwidth").on);
    assert_eq!(key(&mut t, '3').commit, "３");
    assert_eq!(t.key(Key::Space, true).unwrap().commit, "　");
    assert_eq!(t.take_files(), [], "not kept, as on Android");
    t.toggle(id).unwrap();
    assert_eq!(key(&mut t, '3').commit, "3");
    t.set_method(im::ENGLISH, true).unwrap();
    assert_eq!(t.toggles().unwrap(), []);
}

#[test]
fn traditional_converts_what_is_shown_and_typed_and_is_kept_by_input_method() {
    let pairs = |p: &[(&str, &str)]| p.iter().map(|(k, v)| (u16s(k), u16s(v))).collect::<Vec<_>>();
    let mut t = open(&pack("plain", &[]));
    let simplified = typed(&mut t, "ni").candidates[0].clone();
    let dicts = [pairs(&[]), pairs(&[(&simplified, "繁")]), pairs(&[])];
    let p = pack("traditional", &[(OPENCC, &OpenCcData::write(&dicts).unwrap())]);
    let mut t = open(&p);
    assert_eq!(typed(&mut t, "ni").candidates[0], simplified);
    let r = t.toggle(toggle(&t, "chttrans").id).unwrap();
    assert_eq!((r.candidates[0].as_str(), r.tip.is_empty()), ("繁", true), "redrawn as typed");
    assert_eq!(t.candidates(0, 1).unwrap(), ["繁"]);
    assert_eq!(t.key(Key::Space, true).unwrap().commit, "繁");
    let kept = t.take_files();
    assert_eq!((kept.len(), kept[0].0.as_str(), t.take_files().len()), (1, "conf/chttrans.conf", 0));
    let mut next = open(&p);
    next.set_files(&[(kept[0].0.clone(), kept[0].1.clone().into_bytes())]).unwrap();
    assert!(toggle(&next, "chttrans").on);
    assert_eq!(typed(&mut next, "ni").candidates[0], "繁");
    next.set_method(im::SHUANGPIN, true).unwrap();
    assert!(!toggle(&next, "chttrans").on);
    // no data: 繁體 shows 简体
    let mut none = open(&pack("untraditional", &[]));
    none.toggle(toggle(&none, "chttrans").id).unwrap();
    assert_eq!(typed(&mut none, "ni").candidates[0], simplified);
}

#[test]
fn a_keypad_digit_in_quick_input_is_the_keywords_or_picks() {
    let mut t = open(&pack("quick-keypad", &[]));
    let mine = "#youmo-quickphrase-v2\n2fa code\ndz home\ndz3 work\n".as_bytes().to_vec();
    t.set_files(&[("data/quickphrase.d/mine.mb".into(), mine)]).unwrap();
    let keypad = |t: &mut Typist, name: &str| t.key(Key::named(name).unwrap(), true).unwrap();
    t.quick_phrase(true).unwrap();
    // nothing typed, it is the keyword's first
    let r = keypad(&mut t, "keypad:2");
    assert!(r.quick_phrase && r.preedit == "2" && r.commit.is_empty(), "{r:?}");
    t.reset().unwrap();
    t.quick_phrase(true).unwrap();
    keypad(&mut t, "d");
    keypad(&mut t, "z");
    let shown = keypad(&mut t, "keypad:9");
    // no ninth candidate on the page: typed on
    assert!(shown.quick_phrase && shown.preedit == "dz9" && shown.commit.is_empty(), "{shown:?}");
    keypad(&mut t, "backspace");
    let r = keypad(&mut t, "keypad:2");
    assert_eq!((r.commit.as_str(), r.quick_phrase), ("work", false));
    // the column's marks too
    for mark in ["+", "-", "*", "/", ",", "=", "."] {
        t.reset().unwrap();
        t.quick_phrase(true).unwrap();
        keypad(&mut t, "d");
        keypad(&mut t, "z");
        let r = keypad(&mut t, mark);
        assert!(r.quick_phrase && r.preedit == format!("dz{mark}") && r.commit.is_empty(), "{r:?}");
    }
}

#[test]
fn quick_input_lists_the_users_entries_and_the_apps_and_keeps_when_one_was_used() {
    let mut t = open(&pack("quick", &[]));
    let mine = b"#youmo-quickphrase-v2\nyx me@example.com\n".to_vec();
    t.set_files(&[("data/quickphrase.d/mine.mb".into(), mine.clone())]).unwrap();
    typed(&mut t, "ni");
    let r = t.quick_phrase(true).unwrap();
    assert!(r.quick_phrase && r.aux.starts_with("快速输入"), "{r:?}");
    let r = typed(&mut t, "yx");
    assert!(r.candidates.contains(&"me@example.com".to_string()), "{r:?}");
    let at = r.candidates.iter().position(|c| c == "me@example.com").unwrap() as i32;
    let r = t.pick_nth(at, true).unwrap();
    assert_eq!((r.commit.as_str(), r.quick_phrase), ("me@example.com", false));
    let kept = t.take_files();
    assert_eq!(kept.len(), 1);
    assert!(kept[0].0 == "data/quickphrase.d/mine.used" && kept[0].1.contains("me@example.com"), "{kept:?}");
    // the app's own table, in English too
    t.set_method(im::ENGLISH, true).unwrap();
    t.quick_phrase(true).unwrap();
    let built_in = typed(&mut t, "\\alpha");
    assert!(built_in.candidates.contains(&"α".to_string()), "{built_in:?}");
    t.reset().unwrap();
    t.set_method(im::PINYIN, true).unwrap();
    let r = t.quick_phrase(true).unwrap();
    let add = r.candidates.iter().position(|c| c == "＋添加").expect("＋添加") as i32;
    assert!(t.pick_nth(add, true).unwrap().add_phrase);
    // the habits off, the user's are not listed
    t.set_use_habits(false).unwrap();
    t.quick_phrase(true).unwrap();
    assert!(!typed(&mut t, "yx").candidates.contains(&"me@example.com".to_string()));
}

// @Uat("QU-07", "QU-32")
#[test]
fn unicode_input_finds_a_character_by_its_code_where_there_is_the_data() {
    let data = std::fs::read(repo("app/src/main/host-assets/pkgdata/unicode/charselectdata")).unwrap();
    let mut t = open(&pack("unicode", &[(CHAR_SELECT, &data)]));
    let r = t.unicode(true).unwrap();
    assert!(r.aux.starts_with("Unicode：") && r.candidates.is_empty(), "opened, nothing listed: {r:?}");
    let r = typed(&mut t, "4e00");
    assert!(r.candidates[0].contains('一'), "{r:?}");
    // the app's names carry printf's marks, which the host's search fills as its own
    assert_eq!(r.hints[0], "中日韩统一表意文字-4E00", "{r:?}");
    assert_eq!(t.pick_nth(0, true).unwrap().commit, "一");
    let mut none = open(&pack("no-unicode", &[]));
    assert_eq!(none.unicode(true).unwrap().aux, "");
    assert_eq!(typed(&mut none, "ni").preedit, "ni");
}

// before the app's own text: a temp mode's first listed goes in; with none, nothing, and the word under it is left alone
#[test]
fn commit_first_in_a_temp_mode_takes_its_first_and_nothing_where_none_is_listed() {
    let data = std::fs::read(repo("app/src/main/host-assets/pkgdata/unicode/charselectdata")).unwrap();
    let mut t = open(&pack("first-temp", &[(CHAR_SELECT, &data)]));
    let mine = b"#youmo-quickphrase-v2\nyx me@example.com\n".to_vec();
    t.set_files(&[("data/quickphrase.d/mine.mb".into(), mine)]).unwrap();
    t.quick_phrase(true).unwrap();
    let shown = typed(&mut t, "yx").candidates[0].clone();
    let r = t.commit_first(true).unwrap();
    assert_eq!((r.commit, r.quick_phrase), (shown, false));
    t.unicode(true).unwrap();
    let r = t.commit_first(true).unwrap();
    assert_eq!((r.commit.as_str(), r.aux.as_str()), ("", ""), "opened, nothing listed");
    t.unicode(true).unwrap();
    assert!(typed(&mut t, "zzzz").candidates.is_empty());
    assert_eq!(t.commit_first(true).unwrap().commit, "");
}

// its word is in the field already, but quick input's keyword is not
#[test]
fn commit_first_in_quick_input_opened_from_english_takes_its_first() {
    let mut t = open(&pack("english-quick", &[]));
    let mine = b"#youmo-quickphrase-v2\nyx me@example.com\n".to_vec();
    t.set_files(&[("data/quickphrase.d/mine.mb".into(), mine)]).unwrap();
    t.set_method(im::ENGLISH, true).unwrap();
    t.quick_phrase(true).unwrap();
    let shown = typed(&mut t, "yx").candidates[0].clone();
    let r = t.commit_first(true).unwrap();
    assert_eq!((r.commit, r.quick_phrase), (shown, false));
}

// their keys, not the end of a word of English's
#[test]
fn quick_input_and_unicode_opened_from_english_keep_their_space_and_marks_where_it_may_not_correct() {
    let data = std::fs::read(repo("app/src/main/host-assets/pkgdata/unicode/charselectdata")).unwrap();
    let mut t = open(&pack("english-quick-code", &[(CHAR_SELECT, &data)]));
    let mine = b"#youmo-quickphrase-v2\nyx me@example.com\n".to_vec();
    t.set_files(&[("data/quickphrase.d/mine.mb".into(), mine)]).unwrap();
    t.set_method(im::ENGLISH, true).unwrap();
    let mut seen = [true, false].map(|corrects| {
        t.set_corrects(corrects);
        ["yx ", "yx,", "1+2", "1+2 ", "U4f60 "].map(|keys| {
            t.reset().unwrap();
            let keys = match keys.strip_prefix('U') {
                Some(code) => (t.unicode(true).unwrap(), code).1,
                None => (t.quick_phrase(true).unwrap(), keys).1,
            };
            let said: Vec<Reply> =
                keys.chars().map(|c| t.key(if c == ' ' { Key::Space } else { Key::Char(c) }, true).unwrap()).collect();
            let commit: String = said.iter().map(|r| r.commit.as_str()).collect();
            let last = said.last().unwrap();
            (commit, last.preedit.clone(), last.quick_phrase)
        })
    });
    assert_eq!(seen[0][0].0, "me@example.com");
    assert_eq!(seen[0][2], (String::new(), "1+2".into(), true));
    assert_eq!(std::mem::take(&mut seen[0]), seen[1]);
}

// @Uat("QU-302")
#[test]
fn a_tap_on_quick_inputs_code_row_moves_its_cursor() {
    let mut t = open(&pack("quick-cursor", &[]));
    t.quick_phrase(true).unwrap();
    typed(&mut t, "gz");
    let r = t.move_cursor(1).unwrap();
    assert!(r.quick_phrase && r.preedit == "gz", "{r:?}");
    let r = key(&mut t, 'a');
    assert!(r.quick_phrase && r.preedit == "gaz", "{r:?}");
}

#[test]
fn a_clipboard_search_begun_anew_takes_the_open_ones_readings() {
    let mut t = open(&pack("clip-matcher", &[]));
    let word = u16s(&typed(&mut t, "ni").candidates[0]);
    let open = t.clip_matcher();
    assert_eq!(open.find(&word, "ni"), Some(0..1), "{}", String::from_utf16_lossy(&word));
    assert!(Arc::ptr_eq(&open, &t.clip_matcher()));
    let held = Arc::downgrade(&open);
    drop(open);
    assert!(held.upgrade().is_none(), "none held once no search is open");
    assert!(t.clip_matcher().find(&word, "ni").is_some());
}

#[test]
fn a_pair_typed_together_puts_the_cursor_between() {
    let mut t = open(&pack("paired", &[]));
    let conf = b"TypePairedPunctuationsTogether=True\n".to_vec();
    t.set_files(&[("conf/punctuation.conf".into(), conf)]).unwrap();
    let r = key(&mut t, '"');
    assert_eq!((r.commit.as_str(), r.cursor_back), ("“”", 1));
    assert_eq!(key(&mut t, ',').cursor_back, 0);
}

#[test]
fn the_hosts_texts_are_the_apps() {
    let xml = std::fs::read_to_string(repo("app/src/main/res/values-zh-rCN/strings.xml")).unwrap();
    let app = |name: &str| {
        let at = xml.find(&format!("name=\"host_{name}\"")).unwrap_or_else(|| panic!("{name}"));
        let text = &xml[at + xml[at..].find('>').unwrap() + 1..];
        text[..text.find("</string>").unwrap()].trim_matches('"').replace("&lt;", "<")
    };
    let all = |names: &[&str]| names.iter().map(|n| app(n)).collect::<Vec<_>>();
    let s = strings();
    let offers =
        ["forget", "pin", "delete_phrase", "block", "delete_phrase", "delete_common_word", "demote", "undemote"];
    assert_eq!(s.offers, all(&offers.map(|o| format!("offer_{o}")).each_ref().map(String::as_str)));
    let tips = ["tip_punctuation_enabled", "tip_punctuation_disabled", "tip_traditional", "tip_simplified"];
    assert_eq!(s.tips, all(&tips));
    let names = [
        "cjk_ideograph",
        "hangul_syllable",
        "non_private_high_surrogate",
        "private_high_surrogate",
        "low_surrogate",
        "private_use",
        "tangut_ideograph",
        "plane15_private_use",
        "plane16_private_use",
        "not_assigned",
    ];
    assert_eq!(s.char_names, all(&names));
    let rest = [&s.default_group, &s.half, &s.quick_phrase_aux, &s.quick_phrase_add, &s.quick_phrase_hint];
    let named = ["default_group", "half", "quick_phrase_aux", "quick_phrase_add", "quick_phrase_hint"];
    assert_eq!(rest.map(String::clone).to_vec(), all(&named));
    assert_eq!([s.unicode_aux, s.unicode_hint].to_vec(), all(&["unicode_aux", "unicode_hint"]));
}

#[test]
fn the_bars_toggles_are_offered_and_flipped_by_button() {
    use crate::bar_toggles::{button, offer};
    use youmo_board::toolbar::{Button, Situation};
    let mut t = open(&pack("bar-toggles", &[]));
    let all = [(Button::TradSimp, false), (Button::FullWidth, false), (Button::Punctuation, true)];
    assert_eq!(t.bar_toggles().unwrap(), all);
    let mut s = Situation::default();
    offer(&mut s, &t.bar_toggles().unwrap());
    assert!(s.trad_simp && s.full_width && s.punctuation);
    t.flip(Button::FullWidth).unwrap().unwrap();
    assert_eq!(key(&mut t, '3').commit, "３");
    assert_eq!(t.take_files(), [], "全角 not kept");
    t.flip(button("punctuation").unwrap()).unwrap().unwrap();
    assert_eq!(t.bar_toggles().unwrap()[2], (Button::Punctuation, false));
    let kept = t.take_files();
    assert_eq!(kept.iter().map(|k| k.0.as_str()).collect::<Vec<_>>(), ["conf/punctuation.conf"]);
    let next = open(&pack("bar-toggles-next", &[]));
    next.set_files(&[(kept[0].0.clone(), kept[0].1.clone().into_bytes())]).unwrap();
    assert_eq!(next.bar_toggles().unwrap()[2], (Button::Punctuation, false), "read back");
    assert!(t.flip(Button::Clipboard).unwrap().is_none(), "no engine toggle");
    assert_eq!(button("clipboard"), None);
    t.set_method(im::ENGLISH, true).unwrap();
    assert_eq!(t.bar_toggles().unwrap(), []);
    assert!(t.flip(Button::FullWidth).unwrap().is_none());
    offer(&mut s, &[]);
    assert!(!s.trad_simp && !s.full_width && !s.punctuation);
}

// @Uat("TM-05")
#[test]
fn a_terminals_marks_are_read_from_the_marks_file() {
    let read = |conf: &[u8]| {
        let files = crate::host::UserFiles::of(&[("conf/punctuation.conf".into(), conf.to_vec())]).read();
        (files.punctuation_enabled, files.punctuation_enabled_in_terminal)
    };
    assert_eq!(read(b"Enabled=False\nEnabledInTerminal=True\n"), (false, true));
    assert_eq!(read(b"Enabled=True\n"), (true, false), "an older version's");
}

// @Uat("QU-310")
#[test]
fn quick_inputs_notes_are_told_past_the_bars_candidates() {
    let mut t = open(&pack("quick-notes", &[]));
    let mine: String = (0..20).map(|i| format!("k{i} text{i}\n")).collect();
    let mine = format!("#youmo-quickphrase-v2\n{mine}").into_bytes();
    t.set_files(&[("data/quickphrase.d/mine.mb".into(), mine)]).unwrap();
    let r = t.quick_phrase(true).unwrap();
    assert!(r.hints.len() < 20, "{r:?}");
    let page = t.candidates_read(0, 100).unwrap();
    let noted =
        page.words.iter().zip(&page.hints).take(20).filter(|(w, h)| w.strip_prefix("text") == h.strip_prefix('k'));
    assert_eq!((page.words.len(), page.hints.len(), noted.count()), (21, 21, 20), "{page:?}");
}

#[test]
fn quick_inputs_entry_is_told_for_its_menu_and_gone_from_the_open_list_once_deleted() {
    let mut t = open(&pack("quick-menu", &[]));
    let mine = |lines: &str| {
        ("data/quickphrase.d/mine.mb".to_string(), format!("#youmo-quickphrase-v2\n{lines}").into_bytes())
    };
    t.set_files(&[mine("ab hello\ncd world\n")]).unwrap();
    assert_eq!(t.quick_phrase_at(0).unwrap(), None);
    t.quick_phrase(true).unwrap();
    let at = |t: &Typist, i| t.quick_phrase_at(i).unwrap().map(|f| (f.key, f.content, f.mine));
    assert_eq!(at(&t, 1), Some(("cd".into(), "world".into(), true)));
    // ＋添加
    assert_eq!(at(&t, 2), None);
    t.set_files(&[mine("cd world\n")]).unwrap();
    let shown = t.shown_now();
    assert!(shown.quick_phrase && shown.candidates[0] == "world" && shown.commit.is_empty(), "{shown:?}");
}

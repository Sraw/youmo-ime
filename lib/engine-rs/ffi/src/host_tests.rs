// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::*;
use crate::tests::{Files, start};
use crate::{RsAdditions, RsStart};
use std::path::PathBuf;
use youmo_engine::runtime::assets::files;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn pkg() -> PathBuf {
    repo().join("app/src/main/host-assets/pkgdata")
}

fn time(uptime: i64) -> Time {
    Time { now: 1_765_000_000_000 + uptime, uptime, offset: 0 }
}

// a directory's files by their path in it, as the platform gives them
fn given(dir: &std::path::Path) -> HashMap<String, Vec<u8>> {
    fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut HashMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                // the names as the app hands them over: `/` between, whatever the system's separator
                let parts: Vec<_> = p.strip_prefix(root).unwrap().iter().map(|c| c.to_string_lossy()).collect();
                let name = parts.join("/");
                out.insert(name, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = HashMap::new();
    walk(dir, dir, &mut out);
    out
}

fn modules(background: bool) -> RsModuleInputs {
    RsModuleInputs { files: module_files(Vec::new()), data: Some(Arc::new(Asked::new(None))), background }
}

// the app's module data, counting what the host asked of it
struct Asked {
    converter: Option<Vec<u8>>,
    char_select: Option<Vec<u8>>,
    panics: bool,
    converters: std::sync::atomic::AtomicUsize,
    char_selects: std::sync::atomic::AtomicUsize,
}

impl Asked {
    fn new(converter: Option<Vec<u8>>) -> Self {
        Asked {
            converter,
            char_select: std::fs::read(pkg().join("unicode/charselectdata")).ok(),
            panics: false,
            converters: 0.into(),
            char_selects: 0.into(),
        }
    }

    fn counts(&self) -> (usize, usize) {
        (self.converters.load(Ordering::SeqCst), self.char_selects.load(Ordering::SeqCst))
    }
}

impl RsModuleData for Asked {
    fn converter(&self) -> Option<Vec<u8>> {
        self.converters.fetch_add(1, Ordering::SeqCst);
        assert!(!self.panics, "read failed");
        self.converter.clone()
    }

    fn char_select_data(&self) -> Option<Vec<u8>> {
        self.char_selects.fetch_add(1, Ordering::SeqCst);
        assert!(!self.panics, "read failed");
        self.char_select.clone()
    }
}

fn module_files(mine: Vec<RsQuickPhraseEntry>) -> RsModuleFiles {
    RsModuleFiles {
        punctuation: std::fs::read_to_string(pkg().join("punctuation/punc.mb.zh_CN")).unwrap(),
        punctuation_enabled: true,
        punctuation_enabled_in_terminal: false,
        half_width_after_latin_or_number: false,
        type_paired_together: false,
        chttrans_enabled: Vec::new(),
        quick_phrase_dirs: vec![
            given(&repo().join("lib/ime-core/src/test/resources/host/quickphrase-fixture/user")),
            given(&pkg()),
        ],
        mine,
        used: Vec::new(),
    }
}

fn setup() -> RsHostSetup {
    RsHostSetup {
        profile: None,
        first_run: true,
        show_input_method_information: false,
        auto_level: "HIGH".into(),
        strings: None,
    }
}

fn open(engine: &Arc<RustEngine>, background: bool) -> Arc<RustHost> {
    open_with(engine, modules(background))
}

fn open_with(engine: &Arc<RustEngine>, m: RsModuleInputs) -> Arc<RustHost> {
    let host = open_host(engine.clone(), time(0), setup(), Some(m)).unwrap().host;
    host.activate(time(1), 1).unwrap();
    host.set_capabilities(time(1), 34).unwrap();
    host.focus(time(1), true).unwrap();
    host
}

fn typed(host: &RustHost, at: i64, keys: &str) {
    for c in keys.chars() {
        host.send_key(time(at), c as i32, 0, false, false, -1, None).unwrap();
    }
}

#[test]
fn a_host_opened_off_the_engines_thread_is_refused() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let made = std::thread::spawn(move || open_host(engine, time(0), setup(), None).err()).join().unwrap();
    assert_eq!(Some(EngineError::OffThread), made);
}

#[test]
fn closing_the_host_lets_the_engine_go_and_every_entry_after_answers_closed() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let host = open(&engine, false);
    typed(&host, 2, "ni");
    assert!(Arc::strong_count(&engine) > 1);
    let off = host.clone();
    assert_eq!(Some(EngineError::OffThread), std::thread::spawn(move || off.close_host().err()).join().unwrap());
    host.close_host().unwrap();
    assert_eq!(1, Arc::strong_count(&engine), "the host's door and modules hold the engine no more");
    assert_eq!(Err(EngineError::Closed), host.is_empty());
    assert_eq!(Some(EngineError::Closed), host.tick(time(3)).err());
    host.close_host().unwrap();
}

#[test]
fn a_door_refused_inside_a_key_is_counted_not_thrown() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let host = open(&engine, false);
    engine.close_engine().unwrap();
    typed(&host, 2, "n");
    assert!(host.failures().unwrap().values().sum::<u64>() > 0, "{:?}", host.failures());
}

#[test]
fn quick_inputs_book_built_on_its_own_thread_is_the_one_typed_through() {
    for background in [false, true] {
        let engine = RustEngine::open(Arc::new(Files::default()), start(None));
        let host = open(&engine, background);
        host.trigger_quick_phrase(time(2)).unwrap();
        typed(&host, 3, "sm");
        assert!(!host.candidates(time(3), 0, 4).unwrap().is_empty(), "background {background}");
    }
}

fn shown(host: &RustHost, at: i64) -> Vec<String> {
    host.candidates(time(at), 0, 4).unwrap().iter().map(|c| String::from_utf16_lossy(&c.text.0)).collect()
}

// @Uat("QU-32")
#[test]
fn unicode_input_opens_with_nothing_listed_then_finds_what_is_typed() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let host = open(&engine, false);
    host.trigger_unicode(time(2)).unwrap();
    assert!(shown(&host, 2).is_empty(), "{:?}", shown(&host, 2));
    typed(&host, 3, "4e9a");
    assert_eq!(Some("亚"), shown(&host, 3).first().map(String::as_str));
    host.close_host().unwrap();
}

// @Uat("QU-07")
#[test]
fn the_apps_character_names_with_printfs_marks_name_a_character_by_its_code() {
    let xml = std::fs::read_to_string(repo().join("app/src/main/res/values-zh-rCN/strings.xml")).unwrap();
    let app = |name: &str| {
        let at = xml.find(&format!("name=\"host_{name}\"")).unwrap_or_else(|| panic!("{name}"));
        let text = &xml[at + xml[at..].find('>').unwrap() + 1..];
        text[..text.find("</string>").unwrap()].replace("&lt;", "<").replace("&gt;", ">")
    };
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
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let mut s = setup();
    s.strings = Some(RsHostStrings {
        default_group: "默认".into(),
        half: String::new(),
        offers: Vec::new(),
        tips: Vec::new(),
        quick_phrase_aux: String::new(),
        quick_phrase_add: String::new(),
        quick_phrase_hint: String::new(),
        unicode_aux: String::new(),
        unicode_hint: String::new(),
        char_names: names.iter().map(|n| app(n)).collect(),
    });
    let host = open_host(engine.clone(), time(0), s, Some(modules(false))).unwrap().host;
    host.activate(time(1), 1).unwrap();
    host.focus(time(1), true).unwrap();
    let named = |at: i64, code: &str| {
        host.reset(time(at), false).unwrap();
        host.trigger_unicode(time(at)).unwrap();
        typed(&host, at, code);
        String::from_utf16_lossy(&host.candidates(time(at), 0, 1).unwrap()[0].comment.0)
    };
    assert_eq!("中日韩统一表意文字-4F60", named(2, "4f60"));
    assert_eq!("西夏文表意文字-17000", named(3, "17000"));
    assert_eq!("韩文音节 GA", named(4, "ac00"));
    host.close_host().unwrap();
}

#[test]
fn reloaded_module_files_are_the_ones_typed_through_and_an_open_list_is_redrawn() {
    for background in [false, true] {
        let engine = RustEngine::open(Arc::new(Files::default()), start(None));
        let mut m = modules(background);
        let mine = RsQuickPhraseEntry {
            key: "wz".into(),
            content: "幽默".into(),
            note: String::new(),
            folder: String::new(),
            variables: false,
        };
        m.files = module_files(vec![mine]);
        let host = open_with(&engine, m);
        host.trigger_quick_phrase(time(2)).unwrap();
        typed(&host, 3, "wz");
        assert!(shown(&host, 3).contains(&"幽默".to_string()), "background {background}");
        let out = host.reload_modules(time(4), module_files(Vec::new())).unwrap();
        assert!(!out.events.is_empty(), "the open list redrawn: background {background}");
        assert!(!shown(&host, 4).contains(&"幽默".to_string()), "background {background}");
        host.close_host().unwrap();
    }
}

#[test]
fn a_making_that_panicked_is_none_at_every_asking_not_a_panic() {
    for background in [false, true] {
        let later: Arc<Later<u8>> = Later::new(background, || panic!("unreadable"));
        assert_eq!((None, None), (later.get(), later.get()));
    }
    assert_eq!(Some(7), Later::new(true, || 7u8).get());
}

#[test]
fn the_apps_strings_name_the_default_group_quick_inputs_texts_and_the_tips() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let mut s = setup();
    s.strings = Some(RsHostStrings {
        default_group: "默认".into(),
        half: "（半角）".into(),
        offers: vec!["忘掉".into()],
        tips: vec!["全角开".into(), "全角关".into()],
        quick_phrase_aux: "快速输入".into(),
        quick_phrase_add: "＋添加".into(),
        quick_phrase_hint: "打字找".into(),
        unicode_aux: "Unicode".into(),
        unicode_hint: "码位".into(),
        char_names: vec!["汉字 {}".into()],
    });
    let host = open_host(engine.clone(), time(0), s, Some(modules(false))).unwrap().host;
    assert!(host.profile().unwrap().contains("Name=默认"), "{}", host.profile().unwrap());
    host.activate(time(1), 1).unwrap();
    host.focus(time(1), true).unwrap();
    let out = host.trigger_quick_phrase(time(2)).unwrap();
    let aux = out.events.iter().find_map(|e| match e {
        RsHostEvent::InputPanel { aux_up, .. } => {
            Some(aux_up.strings.iter().map(|s| String::from_utf16_lossy(&s.0)).collect::<String>())
        }
        _ => None,
    });
    assert_eq!(Some("快速输入打字找".to_string()), aux, "the aux and the empty list's hint, both the app's");
    host.reset(time(3), true).unwrap();
    let toggled = |at| {
        let out = host.send_key(time(at), '.' as i32, 1 << 2, false, false, -1, None).unwrap();
        out.events.into_iter().find_map(|e| if let RsHostEvent::Tip { text } = e { Some(text) } else { None })
    };
    assert_eq!(Some("全角关".to_string()), toggled(4), "Ctrl+.'s tip in the app's words");
    assert_eq!(Some("全角开".to_string()), toggled(5));
    host.close_host().unwrap();
}

#[test]
fn a_keys_answer_says_what_the_engine_typed_and_a_refused_door_says_failed() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let host = open(&engine, false);
    let out = host.send_key(time(2), 'n' as i32, 0, false, false, -1, None).unwrap();
    let a = out.answered.expect("the engine answered");
    assert!(a.typing && a.failure.is_none(), "{a:?}");
    assert_eq!(host.current_input_method().unwrap(), a.im);
    let none = host.status_area().map(|_| ()).and_then(|()| host.tick(time(3))).unwrap();
    assert_eq!(None, none.answered, "no engine call, no answer");
    engine.close_engine().unwrap();
    let out = host.send_key(time(4), 'i' as i32, 0, false, false, -1, None).unwrap();
    assert_eq!(Some(EngineError::Closed), out.answered.expect("told").failure);
}

#[test]
fn an_input_method_whose_data_does_not_open_says_why_in_every_keys_answer() {
    let engine = RustEngine::open(Arc::new(Files::garbled()), start(None));
    let host = open(&engine, false);
    for (at, key) in [(2, 'n'), (3, 'i')] {
        let a = host.send_key(time(at), key as i32, 0, false, false, -1, None).unwrap().answered.expect("answered");
        assert!(
            matches!(&a.failure, Some(EngineError::Data { file, .. }) if file == files::PINYIN_DATA) && !a.typing,
            "{a:?}"
        );
    }
}

#[test]
fn quick_inputs_entry_at_an_index_and_the_users_own_hidden_with_the_habits_off() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let mut m = modules(false);
    let mine = RsQuickPhraseEntry {
        key: "wz".into(),
        content: "幽默".into(),
        note: "n".into(),
        folder: String::new(),
        variables: false,
    };
    m.files = module_files(vec![mine]);
    let host = open_with(&engine, m);
    host.trigger_quick_phrase(time(2)).unwrap();
    typed(&host, 3, "wz");
    let at = shown(&host, 3).iter().position(|t| t == "幽默").expect("listed");
    let found = host.quick_phrase_at(at as i32).unwrap().expect("an entry");
    assert_eq!(
        ("wz", "幽默", true, "n"),
        (found.key.as_str(), found.content.as_str(), found.mine, found.note.as_str())
    );
    assert_eq!(None, host.quick_phrase_at(-1).unwrap());
    host.reset(time(4), true).unwrap();
    let nine: Vec<String> = ["abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"].map(String::from).to_vec();
    host.set_quick_phrase_hooks(nine, None, false).unwrap();
    host.trigger_quick_phrase(time(5)).unwrap();
    typed(&host, 6, "wz");
    assert!(!shown(&host, 6).contains(&"幽默".to_string()));
    host.close_host().unwrap();
}

// @Uat("QU-34")
#[test]
fn quick_inputs_open_list_is_viewed_by_the_folders_its_entries_are_in() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let mut m = modules(false);
    let entry = |key: &str, content: &str, folder: &str| RsQuickPhraseEntry {
        key: key.into(),
        content: content.into(),
        note: String::new(),
        folder: folder.into(),
        variables: false,
    };
    m.files = module_files(vec![
        entry("dz", "地址", "工作"),
        entry("yx", "邮箱", ""),
        entry("hh", "哈哈", "聊天"),
        entry("gs", "公司", "工作"),
    ]);
    let host = open_with(&engine, m);
    assert!(host.quick_list_folders().unwrap().is_empty(), "not open");
    host.trigger_quick_phrase(time(2)).unwrap();
    // 未分类 first, then the page's order
    assert_eq!(host.quick_list_folders().unwrap(), ["", "工作", "聊天"]);
    let all = host.candidates(time(2), 0, 10).unwrap();
    let text = |i: i32| String::from_utf16_lossy(&all[i as usize].text.0);
    let rows = host.quick_list_rows("工作".into()).unwrap();
    let texts: Vec<String> = rows.iter().map(|&i| text(i)).collect();
    assert_eq!(texts.len(), 3);
    assert_eq!(texts[..2].iter().filter(|t| *t == "地址" || *t == "公司").count(), 2, "{texts:?}");
    assert_eq!(rows.last().map(|&i| i as usize), Some(all.len() - 1), "＋添加 in every folder");
    assert_eq!(host.quick_list_rows(String::new()).unwrap().iter().map(|&i| text(i)).next().as_deref(), Some("邮箱"));
    assert_eq!(host.quick_list_rows("没有".into()).unwrap(), [all.len() as i32 - 1]);
    typed(&host, 3, "d");
    assert!(host.quick_list_folders().unwrap().is_empty(), "a key typed");
    host.close_host().unwrap();
}

// @Uat("QU-34")
#[test]
fn quick_inputs_list_in_one_folder_has_none_to_view_it_by() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let mut m = modules(false);
    let entry = |key: &str, folder: &str| RsQuickPhraseEntry {
        key: key.into(),
        content: key.into(),
        note: String::new(),
        folder: folder.into(),
        variables: false,
    };
    m.files = module_files(vec![entry("a", "工作"), entry("b", "工作")]);
    let host = open_with(&engine, m);
    host.trigger_quick_phrase(time(2)).unwrap();
    assert!(host.quick_list_folders().unwrap().is_empty());
    host.close_host().unwrap();
}

#[test]
fn what_is_cleared_is_typed_again_only_on_the_keyboard_it_was_typed_on() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let host = open(&engine, false);
    assert_eq!(None, host.clear_typed(time(2), Some("26".into())).unwrap().typing, "nothing typed");
    typed(&host, 3, "ni");
    let cleared = host.clear_typed(time(4), Some("26".into())).unwrap();
    let typing = cleared.typing.expect("typed");
    assert_eq!(Some(2), typing.keys.as_ref().map(Vec::len));
    assert!(host.is_empty().unwrap());
    assert!(!host.retype(time(5), typing.clone(), Some("9".into())).unwrap().answer);
    assert!(host.is_empty().unwrap());
    assert!(host.retype(time(6), typing, Some("26".into())).unwrap().answer);
    assert!(!host.is_empty().unwrap());
    host.close_host().unwrap();
}

#[test]
fn the_platforms_facts_lie_over_the_settings_and_the_ones_the_engine_took_come_back() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let host = open(&engine, false);
    let nine = RsNineKeys::Nine {
        groups: ["ab", "cd", "efg", "hij", "klm", "nopq", "rstu", "vwxyz"].map(String::from).to_vec(),
    };
    let told = RsPlatformFacts { nine_keys: nine.clone(), has_wubi98: false };
    assert_eq!(
        None,
        host.set_platform_facts(time(2), told.clone()).unwrap().settings,
        "nothing sent before the host's own"
    );
    let s = host
        .configure(time(3), "ShuangpinProfile=Xiaohe\nWubiVersion=98\nPageSize=7\n".into(), false)
        .unwrap()
        .settings
        .unwrap();
    assert_eq!(("Xiaohe", 7, false, &nine), (s.shuangpin.as_str(), s.page_size, s.wubi98, &s.nine_keys));
    // the own keys and the facts changing keep what the host chose, not a copy the platform held
    let own = Some(vec!["qw".to_string(), "er".to_string()]);
    let s = host.set_own_keys(time(4), own.clone()).unwrap().settings.unwrap();
    assert_eq!(
        ("Xiaohe", 7, false, &nine, &own),
        (s.shuangpin.as_str(), s.page_size, s.wubi98, &s.nine_keys, &s.own_keys)
    );
    let packed = RsPlatformFacts { nine_keys: RsNineKeys::Named { name: "standard".into() }, has_wubi98: true };
    let s = host.set_platform_facts(time(5), packed.clone()).unwrap().settings.unwrap();
    assert_eq!(("Xiaohe", 7, true, &own), (s.shuangpin.as_str(), s.page_size, s.wubi98, &s.own_keys));
    assert_eq!(packed.nine_keys, s.nine_keys);
    assert_eq!(None, host.set_platform_facts(time(6), packed).unwrap().settings, "the same facts send nothing");
    assert_eq!(None, host.send_key(time(7), 'n' as i32, 0, false, false, -1, None).unwrap().settings);
    // what came back is what the engine types with: read back, the same settings
    let back = EngineSettings::from(&s);
    assert_eq!(s, rs_settings(&back, s.nine_keys.clone()));
}

// @Uat("EN-47")
#[test]
fn the_sentence_capitals_setting_reaches_the_engine() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let host = open(&engine, false);
    assert_eq!(None, host.set_sentence_caps(time(2), false).unwrap().settings, "no settings yet to send with it");
    let s = host.configure(time(3), "PageSize=7\n".into(), false).unwrap().settings.unwrap();
    assert_eq!((7, false), (s.page_size, s.english_sentence_caps), "the options saved leave it");
    assert!(host.set_sentence_caps(time(4), true).unwrap().settings.unwrap().english_sentence_caps);
    assert_eq!(None, host.set_sentence_caps(time(5), true).unwrap().settings);
}

// 0.7.3's table firsts move by the 调频 stored: the defaults told while the options file is not read leave them be
#[test]
fn an_old_table_first_stays_till_the_users_options_are_told() {
    use youmo_engine::learn::testing::{firsts_in, record_of_073};
    let dir = std::env::temp_dir().join(format!("youmo-ffi-old-order-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    record_of_073(&dir);
    let run = |options: &[(&str, bool)]| {
        let engine = RustEngine::open(Arc::new(Files::default()), start(Some(dir.to_string_lossy().into())));
        let host = open(&engine, false);
        for (text, stand_in) in options {
            host.configure(time(2), (*text).into(), *stand_in).unwrap();
        }
        typed(&host, 3, "ni");
        host.close_host().unwrap();
        engine.close_engine().unwrap();
        assert!(engine.await_writes(5000));
        firsts_in(&dir)
    };
    let cloud = Some("云".to_string());
    let stored = "[Wubi]\nOrderPolicy=Freq\n";
    assert_eq!(run(&[("", true)]), (cloud.clone(), None, false));
    assert_eq!(run(&[("", true), (stored, false)]), (None, cloud, true));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_entry_tells_when_the_next_timer_is_due_so_the_platform_asks_no_more() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let shown = RsHostSetup { show_input_method_information: true, ..setup() };
    let host = open_host(engine, time(0), shown, Some(modules(false))).unwrap().host;
    host.activate(time(1), 1).unwrap();
    host.set_capabilities(time(1), 34).unwrap();
    host.focus(time(1), true).unwrap();
    // the name shown a while after the switch: its timer is the entry's to tell
    let out = host.toggle(time(5)).unwrap();
    assert!(out.next_due.is_some_and(|d| d > 5), "{:?}", out.next_due);
    assert_eq!(host.next_due().unwrap(), out.next_due);
    let after = host.tick(time(out.next_due.unwrap())).unwrap();
    assert_eq!(host.next_due().unwrap(), after.next_due);
}

// 买 → 買: a conversion the test engine's candidates show
fn s2tw() -> Vec<u8> {
    let d = |m: &[(&str, &str)]| {
        m.iter().map(|(k, v)| (k.encode_utf16().collect(), v.encode_utf16().collect())).collect::<Vec<_>>()
    };
    OpenCcData::write(&[d(&[]), d(&[("买", "買")]), d(&[])]).unwrap()
}

fn traditional(asked: &Arc<Asked>, background: bool) -> RsModuleInputs {
    let mut m = modules(background);
    m.files.chttrans_enabled = vec!["engine-pinyin".into()];
    m.data = Some(asked.clone());
    m
}

#[test]
fn the_module_data_is_not_read_at_the_making_and_read_once_at_its_first_use() {
    for background in [false, true] {
        let engine = RustEngine::open(Arc::new(Files::default()), start(None));
        let asked = Arc::new(Asked::new(Some(s2tw())));
        let host = open_host(engine.clone(), time(0), setup(), Some(traditional(&asked, background))).unwrap().host;
        assert_eq!((0, 0), asked.counts(), "background {background}");
        host.activate(time(1), 1).unwrap();
        host.set_capabilities(time(1), 34).unwrap();
        host.focus(time(1), true).unwrap();
        assert_eq!((0, 0), asked.counts(), "background {background}: nothing to convert yet");
        typed(&host, 2, "ni");
        assert_eq!((1, 0), asked.counts(), "background {background}");
        assert!(shown(&host, 2).iter().any(|c| c.contains('買')), "{:?}", shown(&host, 2));
        host.reset(time(3), false).unwrap();
        typed(&host, 4, "ni");
        for at in [5, 7] {
            host.trigger_unicode(time(at)).unwrap();
            host.reset(time(at + 1), false).unwrap();
        }
        assert_eq!((1, 1), asked.counts(), "background {background}");
        host.close_host().unwrap();
    }
}

#[test]
fn first_uses_from_many_threads_at_once_read_the_data_once_on_the_hosts_thread() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let asked = Arc::new(Asked::new(Some(s2tw())));
    let host = open_with(&engine, traditional(&asked, true));
    let gate = Arc::new(std::sync::Barrier::new(5));
    let others: Vec<_> = (0..4)
        .map(|i| {
            let (host, gate) = (host.clone(), gate.clone());
            std::thread::spawn(move || {
                gate.wait();
                let unicode = host.trigger_unicode(time(2)).err();
                let key = host.send_key(time(2), 'n' as i32, 0, false, false, -1, None).err();
                (i, unicode, key)
            })
        })
        .collect();
    gate.wait();
    host.trigger_unicode(time(2)).unwrap();
    host.reset(time(3), false).unwrap();
    typed(&host, 4, "ni");
    for t in others {
        let (i, unicode, key) = t.join().unwrap();
        assert_eq!((Some(EngineError::OffThread), Some(EngineError::OffThread)), (unicode, key), "thread {i}");
    }
    assert_eq!((1, 1), asked.counts());
    host.close_host().unwrap();
}

#[test]
fn data_that_fails_to_read_leaves_unicode_off_and_text_simplified_and_the_host_answering() {
    for panics in [false, true] {
        let engine = RustEngine::open(Arc::new(Files::default()), start(None));
        let asked = Arc::new(Asked { char_select: None, panics, ..Asked::new(None) });
        let host = open_with(&engine, traditional(&asked, false));
        typed(&host, 2, "ni");
        assert!(shown(&host, 2).iter().any(|c| c.contains('买')), "panics {panics}: {:?}", shown(&host, 2));
        host.reset(time(3), false).unwrap();
        host.trigger_unicode(time(4)).unwrap();
        assert!(shown(&host, 4).is_empty(), "panics {panics}: Unicode stays off");
        host.reset(time(4), false).unwrap();
        typed(&host, 5, "ni");
        assert_eq!((1, 1), asked.counts(), "panics {panics}: asked once, not again at each use");
        host.close_host().unwrap();
    }
}

// contract: jni_door's hostSendKey and releaseHost read uniffiCloneHandle()'s value as the Arc's pointer: a UniFFI
// whose handles are not fails here, not as a use after free
#[test]
fn uniffis_cloned_handle_for_a_host_is_the_arcs_pointer_with_a_count_of_its_own() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let host = open_host(engine, time(0), setup(), None).unwrap().host;
    let lowered = <RustHost as uniffi::FfiConverterArc<crate::UniFfiTag>>::lower(host.clone());
    // SAFETY: lower's handle is from_arc's, as the Kotlin object's is
    let cloned = unsafe { lowered.clone_arc_handle::<RustHost>() }.as_raw();
    assert_eq!(cloned as usize as *const RustHost, Arc::as_ptr(&host));
    assert_eq!(Arc::strong_count(&host), 3);
    // SAFETY: the two counts taken above, given back as releaseHost and the Kotlin object's free do
    unsafe { (Arc::from_raw(cloned as usize as *const RustHost), Arc::from_raw(lowered.as_pointer::<RustHost>())) };
    assert_eq!(Arc::strong_count(&host), 1);
}

// 简繁 asks the engine which forms the user blocked: one it cannot ask about is held back, never typed unasked
#[test]
fn forms_the_engine_cannot_be_asked_about_are_withheld() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    engine.close_engine().unwrap();
    let mut i = inputs(modules(false), &engine, &Arc::default());
    let form: Text = "買".encode_utf16().collect();
    assert!((i.withheld)(&form));
    assert_eq!(vec![true, true], (i.withheld_of.as_mut().expect("asked at once"))(&[form.clone(), form]));
}

// phrases of variables first of their code, as the app hands custom phrases over
fn phrased(phrases: &str) -> RsStart {
    let additions = RsAdditions {
        phrases: phrases.into(),
        dictionaries: String::new(),
        common_words: String::new(),
        rare_chars: String::new(),
        dictionary: None,
        indexes: None,
        dictionary_stale: false,
        unread: false,
        indexes_made: false,
    };
    RsStart { additions: Some(additions), ..start(None) }
}

fn committed(out: &RsHostOut) -> Vec<String> {
    let commit = |e: &RsHostEvent| match e {
        RsHostEvent::Commit { text, .. } => Some(String::from_utf16_lossy(&text.0)),
        _ => None,
    };
    out.events.iter().filter_map(commit).collect()
}

// @Uat("QU-340")
#[test]
fn a_candidate_of_variables_says_and_types_the_moments_value_however_it_is_picked() {
    // 05:46:40 at 0
    type Pick = fn(&RustHost, Time, &str) -> RsHostOut;
    let ways: [(&str, Pick); 4] = [
        ("tapped", |h, t, text| h.select(t, 0, text.into()).unwrap()),
        ("space", |h, t, _| h.send_key(t, ' ' as i32, 0, false, false, -1, None).unwrap()),
        ("a digit", |h, t, _| h.send_key(t, '1' as i32, 0, false, false, -1, None).unwrap()),
        ("the first taken", |h, t, _| h.commit_first(t).unwrap()),
    ];
    for (why, pick) in ways {
        let engine = RustEngine::open(Arc::new(Files::default()), phrased("nihao,1=#$fullhour:$minute:$second"));
        let host = open(&engine, false);
        typed(&host, 0, "nihao");
        let first = host.candidates(time(0), 0, 1).unwrap().remove(0);
        let text = String::from_utf16_lossy(&first.text.0);
        assert_eq!("05:46:40", text, "{why}");
        let now = first.now.expect("of variables");
        assert_eq!(("05:46:40", "$fullhour:$minute:$second"), (now.text.lossy().as_str(), now.template.as_str()));
        let later = host.candidate_now(time(2_000), 0).unwrap().map(|t| t.lossy());
        assert_eq!(Some("05:46:42".into()), later, "{why}");
        assert_eq!(vec!["05:46:45"], committed(&pick(&host, time(5_000), &text)), "{why}");
        host.close_host().unwrap();
    }
}

// an iPhone's bar pages: a place on its page is not one in the whole list
#[test]
fn a_page_down_the_whole_lists_first_is_still_told_apart_from_the_pages() {
    let phrases: Vec<_> = (1..=9).map(|i| format!("nihao,{i}={}", if i == 1 { "#$second" } else { "词" })).collect();
    let engine = RustEngine::open(Arc::new(Files::default()), phrased(&phrases.join("\n")));
    let host = open(&engine, false);
    host.set_candidate_paging_mode(time(0), 1).unwrap();
    typed(&host, 0, "nihao");
    let now = |of_all: bool| {
        let word = if of_all { host.candidate_of_all_now(time(0), 0) } else { host.candidate_now(time(0), 0) };
        word.unwrap().map(|t| t.lossy())
    };
    assert_eq!([Some("40".to_string()), Some("40".into())], [now(false), now(true)]);
    host.offset_candidate_page(time(0), 1).unwrap();
    assert_eq!([None, Some("40".to_string())], [now(false), now(true)]);
    host.close_host().unwrap();
}

#[test]
fn a_candidate_of_no_variable_has_nothing_to_keep_current() {
    let engine = RustEngine::open(Arc::new(Files::default()), phrased("nihao,1=$fullhour\nnihao,2=#$$5"));
    let host = open(&engine, false);
    typed(&host, 0, "nihao");
    let all = host.candidates(time(0), 0, 4).unwrap();
    assert_eq!("$fullhour", all[0].text.lossy());
    assert!(all.iter().all(|c| c.now.is_none()), "{all:?}");
    assert_eq!(None, host.candidate_now(time(0), 0).unwrap());
    host.close_host().unwrap();
}

// @Uat("QU-341")
#[test]
fn quick_inputs_entry_of_variables_is_listed_and_typed_as_now_and_one_without_the_tick_as_it_is() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let mut m = modules(false);
    let mine = |variables, content: &str| RsQuickPhraseEntry {
        key: "wz".into(),
        content: content.into(),
        note: String::new(),
        folder: String::new(),
        variables,
    };
    m.files = module_files(vec![mine(true, "到 $minute:$second"), mine(false, "$minute")]);
    let host = open_with(&engine, m);
    host.trigger_quick_phrase(time(0)).unwrap();
    typed(&host, 0, "wz");
    let all = host.candidates(time(1_000), 0, 8).unwrap();
    let at = |text: &str| all.iter().position(|c| c.text.lossy() == text).expect("listed") as i32;
    let (timed, plain) = (at("到 46:40"), at("$minute"));
    assert_eq!(None, all[plain as usize].now);
    let found = host.quick_phrase_at(timed).unwrap().expect("an entry");
    assert_eq!(("到 $minute:$second", true), (found.content.as_str(), found.variables));
    let now = host.candidate_now(time(3_000), timed).unwrap().map(|t| t.lossy());
    assert_eq!(Some("到 46:43".into()), now);
    let out = host.select(time(9_000), timed, "到 46:40".into()).unwrap();
    assert_eq!(vec!["到 46:49"], committed(&out));
    host.trigger_quick_phrase(time(10_000)).unwrap();
    typed(&host, 10_000, "wz");
    let plain = shown(&host, 10_000).iter().position(|t| t == "$minute").expect("listed") as i32;
    assert_eq!(vec!["$minute"], committed(&host.select(time(11_000), plain, "$minute".into()).unwrap()));
    host.close_host().unwrap();
}

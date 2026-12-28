// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! HostCore with the modules plugged in: KeyRouterPunctuationTest and ChineseModulesHostTest (ime-core tests), case
//! for case, the expected values the Kotlin host's. The punctuation profile stands for the Kotlin test's fake: the
//! same marks per key.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use youmo_engine::learn::control::{LearningOp, LearningResult};
use youmo_engine::runtime::engines::EngineHost;
use youmo_engine::runtime::im;
use youmo_engine::runtime::keyboard::event;
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::session::{Action, Choice, Offers, Snapshot};
use youmo_engine::text::{Text, u16s};
use youmo_host::chinese_converter::{ChineseConverter, OpenCcData};
use youmo_host::chinese_modules::{ChineseModules, ModuleInputs};
use youmo_host::engine_options::EngineOptions;
use youmo_host::host_core::{HostCore, HostSetup, INFO_MILLIS};
use youmo_host::host_events::{HostEvent, Persist};
use youmo_host::im_group::KEYBOARD_US;
use youmo_host::input_context::Capability;
use youmo_host::key::{Key, KeyStates, KeySyms, UNICODE};
use youmo_host::key_router::HostStrings;
use youmo_host::module_configs;
use youmo_host::panel::LayoutHint;
use youmo_host::profile::Profile;
use youmo_host::punctuation::{PunctuationConfig, PunctuationProfile};
use youmo_host::quickphrase_book::QuickPhraseBook;
use youmo_host::quickphrase_table::{PkgDataDir, QuickPhraseTable};

/// What a CHAR composes (none: every key passed on), and the events seen; the settings told; what the app typed itself.
#[derive(Clone, Default)]
struct Engine(Arc<Mutex<(String, Vec<i32>)>>, Arc<Mutex<Vec<EngineSettings>>>, Arc<Mutex<String>>);

impl EngineHost for Engine {
    fn event(&mut self, _im: &str, ev: i32, arg: i32, _learning: bool, _payload: Option<&Action>) -> Snapshot {
        let mut s = self.0.lock().unwrap();
        s.1.push(ev);
        if ev == event::TYPED {
            self.2.lock().unwrap().push(char::from_u32(arg as u32).unwrap());
        }
        let composing = !s.0.is_empty() && ev == event::CHAR;
        let preedit = if composing { u16s(&s.0) } else { Text::new() };
        Snapshot::new(Text::new(), preedit, Vec::new(), 0, false, false, composing, false)
    }
    fn candidates(&mut self, _im: &str, _from: i32, _count: i32) -> Vec<Choice> {
        Vec::new()
    }
    fn offers(&mut self, _im: &str, _index: i32) -> Offers {
        Offers::NONE
    }
    fn settings(&mut self, settings: EngineSettings) {
        self.1.lock().unwrap().push(settings);
    }
    fn learning(&mut self, _im: Option<&str>, _op: &LearningOp) -> LearningResult {
        unreachable!()
    }
}

fn text(t: &[u16]) -> String {
    String::from_utf16(t).unwrap()
}

fn listed() -> Vec<String> {
    HostSetup::new(Profile::default("D")).available
}

fn core_with(inputs: ModuleInputs, strings: HostStrings, engine: Engine) -> HostCore<'static> {
    let mut setup = HostSetup::new(Profile::load(None, &listed(), "D"));
    setup.first_run = true;
    setup.strings = strings.clone();
    HostCore::new(Box::new(engine), setup, Some(ChineseModules::new(inputs, &strings)))
}

struct Punc {
    core: HostCore<'static>,
    log: Vec<HostEvent>,
}

impl Punc {
    fn new() -> Self {
        let mut inputs = ModuleInputs::new(PunctuationProfile::parse(". 。\n. ．\n\" “ ”\n\" ＂\n, ，\n"));
        inputs.punctuation_config = PunctuationConfig { half_width_after_latin_or_number: false, ..Default::default() };
        let mut core = core_with(inputs, HostStrings::english(), Engine::default());
        core.activate(1);
        core.set_capabilities(Capability::PREEDIT | Capability::COMMIT_STRING_WITH_CURSOR);
        core.focus(true);
        core.take_events();
        Self { core, log: Vec::new() }
    }

    fn key(&mut self, sym: i32, states: i32) -> bool {
        let r = self.core.send_key(Key::new(sym, states), false, false, -1, None);
        self.log.extend(self.core.take_events());
        r
    }

    fn select(&mut self, i: i32) -> bool {
        let r = self.core.select(i, "");
        self.log.extend(self.core.take_events());
        r
    }

    fn commits(&self) -> Vec<String> {
        self.log.iter().filter_map(|e| if let HostEvent::Commit(t, _) = e { Some(text(t)) } else { None }).collect()
    }

    fn last_candidates(&self) -> Vec<String> {
        self.log
            .iter()
            .rev()
            .find_map(
                |e| if let HostEvent::Candidates { candidates, .. } = e { Some(candidates.clone()) } else { None },
            )
            .unwrap()
            .iter()
            .map(|c| text(&c.text))
            .collect()
    }
}

#[test]
fn a_key_with_one_mark_commits_it() {
    let mut p = Punc::new();
    assert!(p.key(',' as i32, 0));
    assert_eq!(vec!["，"], p.commits());
}

#[test]
fn a_key_with_several_offers_them_the_first_going_in_with_the_next_key() {
    let mut p = Punc::new();
    assert!(p.key('.' as i32, 0));
    assert!(p.commits().is_empty());
    assert_eq!(vec!["。", "．"], p.last_candidates());
    // the marks above them are not a code the app may write into the field
    let Some(HostEvent::InputPanel { preedit, code, .. }) =
        p.log.iter().rev().find(|e| matches!(e, HostEvent::InputPanel { .. }))
    else {
        panic!()
    };
    assert_eq!("。", text(&preedit.text()));
    assert!(!code);
    p.key(',' as i32, 0);
    assert_eq!(vec!["。", "，"], p.commits());
}

#[test]
fn a_shortcut_puts_the_first_mark_in_before_the_app_has_the_key() {
    let mut p = Punc::new();
    p.key('.' as i32, 0);
    let keys = p.log.len();
    assert!(!p.key('V' as i32, KeyStates::CTRL));
    assert_eq!(vec!["。"], p.commits());
    // the commit first, so that the app's paste lands after it
    let commit = p.log.iter().position(|e| matches!(e, HostEvent::Commit(..))).unwrap();
    let key = p.log.iter().rposition(|e| matches!(e, HostEvent::Key { .. })).unwrap();
    assert!((keys..key).contains(&commit));
}

#[test]
fn backspace_takes_the_marks_back_space_picks_the_first_and_types_nothing_more() {
    let mut p = Punc::new();
    p.key('.' as i32, 0);
    assert!(p.key(KeySyms::BACKSPACE, 0));
    assert!(p.commits().is_empty());
    assert!(p.core.is_empty());
    p.key('.' as i32, 0);
    assert!(p.key(KeySyms::SPACE, 0));
    assert_eq!(vec!["。"], p.commits());
}

#[test]
fn a_pairs_half_turns_back_while_offered_and_again_as_it_goes_in() {
    let mut p = Punc::new();
    p.key('"' as i32, 0);
    assert!(p.select(0));
    assert_eq!(vec!["“"], p.commits());
    // turned back while offered, turned once as it went in: the next goes in as the closing half
    p.key('"' as i32, 0);
    assert!(p.select(0));
    assert_eq!(vec!["“", "”"], p.commits());
}

#[test]
fn a_keypad_key_types_no_mark() {
    let mut p = Punc::new();
    assert!(!p.key(KeySyms::KP_0 + 1, 0));
    assert!(p.commits().is_empty());
}

#[test]
fn english_types_the_keys_own() {
    let mut p = Punc::new();
    p.core.set_current_input_method(KEYBOARD_US);
    p.core.take_events();
    p.core.send_key(Key::of(',' as i32), false, true, -1, None);
    p.log.extend(p.core.take_events());
    assert!(p.commits().is_empty());
    assert!(p.log.iter().any(|e| matches!(e, HostEvent::Key { sym, .. } if *sym == ',' as i32)));
}

// ---- ChineseModulesHostTest

const PINYIN: &str = youmo_engine::runtime::im::PINYIN;

struct Mods {
    core: HostCore<'static>,
    log: Vec<HostEvent>,
    engine: Engine,
}

impl Mods {
    fn new() -> Self {
        let mut inputs = ModuleInputs::new(PunctuationProfile::parse(". 。\n, ，\n"));
        inputs.punctuation_config = PunctuationConfig { half_width_after_latin_or_number: false, ..Default::default() };
        Self::with(inputs)
    }

    /// With the app's Unicode data and no marks.
    fn unicode() -> Self {
        let mut inputs = ModuleInputs::new(PunctuationProfile::parse(""));
        inputs.char_select_data = Box::new(|| {
            Some(
                std::fs::read(
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("../../../app/src/main/host-assets/pkgdata/unicode/charselectdata"),
                )
                .unwrap(),
            )
        });
        Self::with(inputs)
    }

    fn with(mut inputs: ModuleInputs) -> Self {
        let dir = Mem(vec![("data/QuickPhrase.mb", "dz 北京市\ndzz 海淀区\n")]);
        let book = Arc::new(QuickPhraseBook::new(QuickPhraseTable::load(&[&dir]), Vec::new(), HashMap::new()));
        inputs.quick_phrases = Box::new(move || book.clone());
        let mut strings = HostStrings::english();
        strings.tips = ["PunctuationEnabled", "PunctuationDisabled", "TraditionalEnabled", "SimplifiedEnabled"]
            .map(|t| format!("tip:{t}"));
        strings.quick_phrase.aux = "快速输入: ".into();
        let engine = Engine::default();
        let mut setup = HostSetup::new(Profile::load(None, &listed(), "Default"));
        setup.first_run = true;
        setup.strings = strings.clone();
        let core = HostCore::new(Box::new(engine.clone()), setup, Some(ChineseModules::new(inputs, &strings)));
        Self { core, log: Vec::new(), engine }
    }

    fn open(&mut self, caps: i64) {
        self.core.activate(1);
        self.core.set_capabilities(caps);
        self.core.focus(true);
        self.core.advance(2 * INFO_MILLIS);
        self.pull();
    }

    fn pull(&mut self) {
        self.log.extend(self.core.take_events());
    }

    fn type_virtual(&mut self, keys: &str) {
        for c in keys.chars() {
            self.core.send_key(Key::of(c as i32), false, true, -1, None);
        }
        self.pull();
    }

    fn last_panel(&self) -> (String, String, bool) {
        self.log
            .iter()
            .rev()
            .find_map(|e| match e {
                HostEvent::InputPanel { preedit, aux_up, code, .. } => {
                    Some((text(&preedit.text()), text(&aux_up.text()), *code))
                }
                _ => None,
            })
            .unwrap()
    }

    fn last_list(&self) -> Vec<String> {
        self.log
            .iter()
            .rev()
            .find_map(
                |e| if let HostEvent::Candidates { candidates, .. } = e { Some(candidates.clone()) } else { None },
            )
            .unwrap()
            .iter()
            .map(|c| text(&c.text))
            .collect()
    }

    fn commits(&self) -> Vec<String> {
        self.log.iter().filter_map(|e| if let HostEvent::Commit(t, _) = e { Some(text(t)) } else { None }).collect()
    }

    fn told(&mut self) -> Vec<String> {
        let v = self
            .log
            .iter()
            .filter_map(|e| if let HostEvent::InputMethodChanged(im) = e { Some(im.clone()) } else { None })
            .collect();
        self.log.clear();
        v
    }

    fn act(&mut self, name: &str) {
        let id = self.core.status_area().iter().find(|e| e.name == name).unwrap().id;
        self.core.activate_action(id);
        self.pull();
    }

    fn toggle(&mut self) {
        self.core.toggle();
        self.pull();
    }

    fn last_status(&self) -> (Vec<String>, String, Vec<(String, String)>, bool) {
        self.log
            .iter()
            .rev()
            .find_map(|e| match e {
                HostEvent::StatusArea { entries, im, punctuation, full_width } => Some((
                    entries.iter().map(|e| e.name.clone()).collect(),
                    im.clone(),
                    marks(punctuation),
                    *full_width,
                )),
                _ => None,
            })
            .unwrap()
    }

    fn persisted(&self) -> Vec<Persist> {
        self.log.iter().filter_map(|e| if let HostEvent::Persist(p) = e { Some(p.clone()) } else { None }).collect()
    }

    fn icon(&self, name: &str) -> String {
        self.core.status_area().into_iter().find(|e| e.name == name).unwrap().icon
    }
}

fn marks(m: &[(Text, Text)]) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = m.iter().map(|(k, v)| (text(k), text(v))).collect();
    v.sort();
    v
}

fn start_marks() -> Vec<(String, String)> {
    marks(&[(u16s(","), u16s("，")), (u16s("."), u16s("。"))])
}

#[test]
fn a_chinese_input_method_puts_the_three_toggles_up_english_none_each_told_as_a_status_area_event() {
    let mut m = Mods::new();
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    let mut names: Vec<String> = m.core.status_area().into_iter().map(|e| e.name).collect();
    names.sort();
    assert_eq!(vec!["chttrans", "fullwidth", "punctuation"], names);
    let (entries, im, _, _) = m.last_status();
    assert_eq!(PINYIN, im);
    assert_eq!(3, entries.len());
    m.toggle();
    assert_eq!(KEYBOARD_US, m.core.current_input_method());
    assert!(m.core.status_area().is_empty());
    assert!(m.last_status().0.is_empty());
}

#[test]
fn the_punctuation_keys_marks_go_out_with_the_status_switched_in_its_event() {
    let mut m = Mods::new();
    assert_eq!(start_marks(), marks(&m.core.punctuation_keys()));
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    assert_eq!(start_marks(), m.last_status().2);
    m.act("punctuation");
    assert!(m.last_status().2.is_empty());
    assert!(m.core.punctuation_keys().is_empty());
    m.act("punctuation");
    assert_eq!(start_marks(), m.last_status().2);
    m.log.clear();
    m.core.with_modules(|mods, told| mods.punctuation.set_profile(PunctuationProfile::parse(", 、\n"), told));
    m.pull();
    assert_eq!(vec![(",".to_string(), "、".to_string())], m.last_status().2);
    m.toggle();
    assert!(m.last_status().2.is_empty());
}

// @Uat("TM-05")
#[test]
fn a_terminal_types_half_width_marks_until_turned_its_toggle_its_own_and_kept() {
    let mut m = Mods::new();
    m.open(Capability::CLIENT_UNFOCUS_COMMIT | Capability::TERMINAL);
    assert!(m.last_status().2.is_empty(), "half width in a terminal");
    assert!(m.core.punctuation_keys().is_empty());
    assert_eq!(start_marks(), marks(&m.core.start_punctuation_keys()), "a fresh host's keys by the ordinary toggle");
    assert_eq!("fcitx-punc-inactive", m.icon("punctuation"));
    m.act("punctuation");
    assert_eq!(start_marks(), m.last_status().2, "toggled by hand there");
    m.core.send_key(Key::new('.' as i32, KeyStates::CTRL), false, false, -1, None);
    m.pull();
    assert!(m.last_status().2.is_empty(), "Ctrl+. toggles the terminal's too");
    m.act("punctuation");
    assert_eq!(Some(&Persist::ConfChanged(module_configs::PUNCTUATION.into())), m.persisted().last());
    let kept = module_configs::punctuation(m.core.conf(module_configs::PUNCTUATION, None).as_deref());
    assert!(kept.enabled && kept.enabled_in_terminal, "{kept:?}");
    // the same app's other field: the other toggle, on
    m.core.set_capabilities(Capability::CLIENT_UNFOCUS_COMMIT);
    m.pull();
    assert_eq!(start_marks(), m.last_status().2);
    m.act("punctuation");
    assert!(m.last_status().2.is_empty(), "turned off and saved");
    assert_eq!(Some(&Persist::ConfChanged(module_configs::PUNCTUATION.into())), m.persisted().last());
    // the terminal kept what it was toggled to
    m.core.set_capabilities(Capability::CLIENT_UNFOCUS_COMMIT | Capability::TERMINAL);
    m.pull();
    assert_eq!(start_marks(), m.last_status().2);
    let kept = module_configs::punctuation(m.core.conf(module_configs::PUNCTUATION, None).as_deref());
    assert!(!kept.enabled && kept.enabled_in_terminal, "{kept:?}");
}

#[test]
fn the_start_keys_are_a_new_hosts_not_the_current_contexts() {
    let mut m = Mods::new();
    let started = marks(&m.core.punctuation_keys());
    assert_eq!(start_marks(), started);
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    m.act("fullwidth");
    m.toggle();
    assert_eq!(KEYBOARD_US, m.core.current_input_method());
    assert_eq!(started, marks(&m.core.start_punctuation_keys()));
    m.toggle();
    m.act("punctuation");
    m.toggle();
    assert!(m.core.start_punctuation_keys().is_empty());
}

// @Uat("TBL-69")
#[test]
fn a_chinese_methods_marks_are_told_with_english_the_first() {
    let mut m = Mods::new();
    m.core.set_input_methods(&[KEYBOARD_US.to_string(), "engine-pinyin".to_string()]);
    assert!(m.core.start_punctuation_keys().is_empty(), "a new host's first keyboard is English's");
    assert_eq!(start_marks(), marks(&m.core.chinese_punctuation_keys()));
}

// @Uat("PY-433")
#[test]
fn a_chinese_session_is_told_what_the_app_typed_for_a_key_it_passed_on() {
    let mut inputs = ModuleInputs::new(PunctuationProfile::parse(". 。\n. ．\n, ，\n^ ……\n( （ ）\n"));
    inputs.punctuation_config = PunctuationConfig { half_width_after_latin_or_number: false, ..Default::default() };
    let mut m = Mods::with(inputs);
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    let typed = |m: &mut Mods, keys: &str| {
        m.type_virtual(keys);
        std::mem::take(&mut *m.engine.2.lock().unwrap())
    };
    assert_eq!(typed(&mut m, " 1,^"), " 1，……");
    assert_eq!(typed(&mut m, "("), "（", "the cursor stands before the other half");
    assert_eq!(typed(&mut m, "."), "", "the marks are on offer");
    m.core.send_key(Key::of(KeySyms::BACKSPACE), false, true, -1, None);
    assert_eq!(typed(&mut m, " "), " ", "the marks were put away");
    typed(&mut m, ".");
    m.core.select(1, "");
    assert_eq!(typed(&mut m, ""), "．");
    m.act("fullwidth");
    assert_eq!(typed(&mut m, " a"), "\u{3000}ａ");
    m.act("fullwidth");
    m.core.send_key(Key::of(' ' as i32), false, false, -1, None);
    assert_eq!(typed(&mut m, ""), "", "the app reports a hardware key's text");
    m.core.send_key(Key::of(KeySyms::RETURN), false, true, -1, None);
    m.core.send_key(Key::of(' ' as i32), true, true, -1, None);
    assert_eq!(typed(&mut m, ""), "", "a line's end, and a key let go");
    m.engine.0.lock().unwrap().0 = "n".into();
    assert_eq!(typed(&mut m, "n"), "", "the session took it");
    m.engine.0.lock().unwrap().0.clear();
    m.toggle();
    assert_eq!(typed(&mut m, " "), "", "English");
    for flags in [Capability::SENSITIVE, Capability::TERMINAL | Capability::SENSITIVE, Capability::PASSWORD] {
        let mut m = Mods::new();
        m.open(flags);
        assert_eq!(typed(&mut m, " ,"), "", "{flags}");
    }
}

#[test]
fn full_width_goes_out_with_the_status() {
    let mut m = Mods::new();
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    assert!(!m.last_status().3);
    m.act("fullwidth");
    assert!(m.last_status().3);
    m.toggle();
    assert!(!m.last_status().3, "English has not the toggle");
}

#[test]
fn a_status_area_tap_toggles_is_saved_at_once_and_tells_the_area_anew_no_tip() {
    let mut m = Mods::new();
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    m.log.clear();
    m.act("chttrans");
    assert_eq!(vec![PINYIN.to_string()], m.core.modules().unwrap().chttrans.enabled_im());
    assert_eq!(Some(&Persist::ConfChanged(module_configs::CHTTRANS.into())), m.persisted().last());
    assert_eq!("fcitx-chttrans-active", m.icon("chttrans"));
    assert_eq!(1, m.log.iter().filter(|e| matches!(e, HostEvent::StatusArea { .. })).count());
    assert!(!m.log.iter().any(|e| matches!(e, HostEvent::Tip(_))));
    assert!(m.core.conf(module_configs::CHTTRANS, None).unwrap().contains(&format!("0={PINYIN}")));
}

#[test]
fn toggling_traditional_sends_the_composing_text_again() {
    let mut m = Mods::new();
    m.engine.0.lock().unwrap().0 = "n".into();
    m.open(Capability::CLIENT_UNFOCUS_COMMIT | Capability::PREEDIT);
    m.core.set_input_methods(&[PINYIN.to_string(), KEYBOARD_US.to_string()]);
    m.core.set_current_input_method(PINYIN);
    m.core.send_key(Key::of('n' as i32), false, true, -1, None);
    m.pull();
    let shows_n = |log: &[HostEvent]| {
        log.iter().any(|e| matches!(e, HostEvent::InputPanel { preedit, .. } if text(&preedit.text()) == "n"))
    };
    assert!(shows_n(&m.log), "{:?}", m.log);
    m.log.clear();
    m.act("chttrans");
    assert!(shows_n(&m.log), "{:?}", m.log);
}

#[test]
fn chttrans_read_again_takes_the_files_input_methods_and_saves_nothing() {
    let mut m = Mods::new();
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    m.log.clear();
    m.core.with_modules(|mods, _| mods.chttrans.reload(vec![PINYIN.to_string()]));
    m.pull();
    assert_eq!("fcitx-chttrans-active", m.icon("chttrans"));
    assert!(m.persisted().is_empty());
}

#[test]
fn ctrl_period_tips_in_the_apps_words_and_saves_punctuation() {
    let mut m = Mods::new();
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    m.core.send_key(Key::new('.' as i32, KeyStates::CTRL), false, false, -1, None);
    m.pull();
    let tips: Vec<&HostEvent> = m.log.iter().filter(|e| matches!(e, HostEvent::Tip(_))).collect();
    assert_eq!(vec![&HostEvent::Tip("tip:PunctuationDisabled".into())], tips);
    assert_eq!(Some(&Persist::ConfChanged(module_configs::PUNCTUATION.into())), m.persisted().last());
    assert!(m.core.conf(module_configs::PUNCTUATION, None).unwrap().lines().any(|l| l == "Enabled=False"));
}

#[test]
fn a_chinese_key_the_session_passes_on_types_the_modules_mark() {
    let mut m = Mods::new();
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    m.log.clear();
    assert!(m.core.send_key(Key::of(',' as i32), false, true, -1, None));
    m.pull();
    let commits: Vec<&HostEvent> = m.log.iter().filter(|e| matches!(e, HostEvent::Commit(..))).collect();
    assert_eq!(vec![&HostEvent::Commit(u16s("，"), -1)], commits);
}

#[test]
fn the_quick_input_button_shows_its_code_above_the_candidates_typing_filters_a_tap_commits() {
    let mut m = Mods::new();
    m.open(Capability::PREEDIT | Capability::CLIENT_UNFOCUS_COMMIT);
    m.core.trigger_quick_phrase();
    m.pull();
    let uid = m.core.contexts.active().unwrap();
    assert!(
        !m.core.contexts.get(uid).unwrap().has(Capability::PREEDIT),
        "the code above the candidates, not in the app"
    );
    assert_eq!("快速输入: type a key, or tap + Add for your own", m.last_panel().1);
    m.engine.0.lock().unwrap().1.clear();
    m.type_virtual("dz");
    assert!(m.engine.0.lock().unwrap().1.is_empty(), "the engine sees none of the temp mode's keys");
    assert_eq!(vec!["北京市", "海淀区"], m.last_list());
    let (preedit, _, code) = m.last_panel();
    assert_eq!("dz", preedit);
    assert!(!code, "quick input's code is not written into the field");
    m.log.clear();
    assert!(m.core.select(1, "海淀区"));
    m.pull();
    assert_eq!(vec!["海淀区"], m.commits());
    assert!(m.core.is_empty(), "the panel cleared as the mode leaves");
}

#[test]
fn a_temp_modes_panel_goes_out_once_per_key_at_the_events_end() {
    let mut m = Mods::new();
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    m.core.trigger_quick_phrase();
    m.pull();
    m.log.clear();
    m.type_virtual("d");
    assert_eq!(1, m.log.iter().filter(|e| matches!(e, HostEvent::InputPanel { .. })).count());
    assert_eq!(1, m.log.iter().filter(|e| matches!(e, HostEvent::Candidates { .. })).count());
}

#[test]
fn unicode_with_no_data_does_not_start_the_key_stays_the_apps() {
    let mut m = Mods::new();
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    m.core.trigger_unicode();
    assert!(m.core.is_empty());
}

#[test]
fn the_unicode_button_with_the_data_searches_by_name_and_a_tap_commits() {
    let mut m = Mods::unicode();
    m.open(Capability::PREEDIT | Capability::CLIENT_UNFOCUS_COMMIT);
    m.core.trigger_unicode();
    m.pull();
    assert!(m.last_panel().1.starts_with("Unicode"), "{}", m.last_panel().1);
    m.type_virtual("degree");
    let list = m.last_list();
    let degree = list.iter().position(|c| c == "°").unwrap_or_else(|| panic!("° among {:?}", &list[..5]));
    m.log.clear();
    assert!(m.core.select(degree as i32, "°"));
    m.pull();
    assert_eq!(vec!["°"], m.commits());
}

// two open at once would show the one and send the keys to the other
// @Uat("QU-58")
#[test]
fn quick_input_and_unicode_end_each_other() {
    let mut m = Mods::unicode();
    m.open(Capability::PREEDIT | Capability::CLIENT_UNFOCUS_COMMIT);
    m.core.trigger_quick_phrase();
    m.core.trigger_unicode();
    m.pull();
    assert!(m.last_panel().1.starts_with("Unicode"), "{}", m.last_panel().1);
    m.type_virtual("degree");
    assert!(m.last_list().contains(&"°".to_string()));
    m.core.trigger_quick_phrase();
    m.pull();
    assert!(m.last_panel().1.starts_with("快速输入"), "{}", m.last_panel().1);
    m.type_virtual("dz");
    assert_eq!(vec!["北京市", "海淀区"], m.last_list());
    assert!(m.core.select(1, "海淀区"));
    m.pull();
    assert!(m.core.is_empty(), "neither is left open behind the other");
    m.engine.0.lock().unwrap().1.clear();
    m.type_virtual("d");
    assert!(!m.engine.0.lock().unwrap().1.is_empty(), "the keys are the engine's again");
}

#[test]
fn the_paged_window_is_vertical_for_unicode() {
    let mut m = Mods::unicode();
    m.open(Capability::PREEDIT | Capability::CLIENT_UNFOCUS_COMMIT);
    m.core.set_candidate_paging_mode(1);
    m.core.trigger_unicode();
    m.type_virtual("degree");
    let hint = m.log.iter().rev().find_map(|e| match e {
        HostEvent::Paged { layout_hint, .. } => Some(*layout_hint),
        _ => None,
    });
    assert_eq!(Some(LayoutHint::Vertical), hint);
}

// @Uat("SET-05", "SET-08")
#[test]
fn the_globe_key_enumerates_the_group_round_english_then_back_to_pinyin() {
    let mut m = Mods::new();
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    assert_eq!(vec![PINYIN.to_string(), KEYBOARD_US.to_string()], m.core.contexts.group.input_methods);
    m.core.enumerate(true);
    assert_eq!(KEYBOARD_US, m.core.current_input_method());
    m.core.enumerate(true);
    assert_eq!(PINYIN, m.core.current_input_method());
}

#[test]
fn engine_options_reach_the_router_and_the_engines() {
    let mut m = Mods::new();
    let mut options = EngineOptions::new();
    options.load("PageSize=9\n");
    m.core.configure(&options);
    assert_eq!(9, m.core.router.options.page_size);
    assert!(m.core.router.options.english_suggest);
    assert_eq!(9, m.engine.1.lock().unwrap().last().unwrap().page_size);
}

#[test]
fn a_new_shuangpin_scheme_tells_shuangpins_keyboard_anew() {
    const SHUANGPIN: &str = youmo_engine::runtime::im::SHUANGPIN;
    let options = |text: &str| {
        let mut o = EngineOptions::new();
        o.load(text);
        o
    };
    let mut m = Mods::new();
    m.core.configure(&options(""));
    m.core.set_input_methods(&[PINYIN.to_string(), SHUANGPIN.to_string()]);
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    m.core.set_current_input_method(SHUANGPIN);
    m.pull();
    m.told();
    m.core.configure(&options("ShuangpinProfile=MS\n"));
    m.pull();
    assert_eq!(vec![SHUANGPIN.to_string()], m.told());
    assert_eq!("MICROSOFT", m.engine.1.lock().unwrap().last().unwrap().scheme_name());
    // the same scheme again, or another option: nothing to tell
    m.core.configure(&options("ShuangpinProfile=MS\nPageSize=9\n"));
    m.pull();
    assert!(m.told().is_empty());
    // on pinyin the keyboard is pinyin's, which no scheme changes
    m.core.set_current_input_method(PINYIN);
    m.pull();
    m.told();
    m.core.configure(&options(""));
    m.pull();
    assert!(m.told().is_empty());
}

/// Kotlin's entry (name, label, language) is the platform's to look up here: the events carry the name.
#[test]
fn the_events_carry_the_input_methods_name_the_keys_parts_and_the_status_areas_ids() {
    let mut m = Mods::new();
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    let HostEvent::StatusArea { entries, im, .. } =
        m.log.iter().rev().find(|e| matches!(e, HostEvent::StatusArea { .. })).unwrap().clone()
    else {
        unreachable!()
    };
    assert_eq!(
        m.core.status_area().iter().map(|e| e.id).collect::<Vec<_>>(),
        entries.iter().map(|e| e.id).collect::<Vec<_>>()
    );
    assert_eq!(m.core.current_input_method(), im);
    assert_eq!(Some(&event::RESET), m.engine.0.lock().unwrap().1.last());
}

struct Mem(Vec<(&'static str, &'static str)>);

impl PkgDataDir for Mem {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.iter().find(|(p, _)| *p == path).map(|(_, v)| v.as_bytes().to_vec())
    }
    fn list(&self, dir: &str) -> Vec<String> {
        let prefix = format!("{dir}/");
        self.0.iter().filter_map(|(p, _)| p.strip_prefix(&prefix).map(str::to_string)).collect()
    }
}

#[test]
fn a_switch_filters_what_it_commits_as_the_new_input_method() {
    // Kotlin's chttrans reads the context's input method in the callback: by then the new one
    let mut inputs = ModuleInputs::new(PunctuationProfile::parse(". 。\n. ．\n"));
    inputs.punctuation_config = PunctuationConfig { half_width_after_latin_or_number: false, ..Default::default() };
    inputs.chttrans_enabled = vec![PINYIN.to_string()];
    inputs.converter = Box::new(|| {
        let d = |m: &[(&str, &str)]| m.iter().map(|(k, v)| (u16s(k), u16s(v))).collect::<Vec<_>>();
        let data = OpenCcData::write(&[d(&[]), d(&[("。", "☆")]), d(&[])]).unwrap();
        ChineseConverter::s2tw(&OpenCcData::read(data).unwrap()).ok()
    });
    let mut m = Mods::with(inputs);
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    m.type_virtual(".");
    assert!(m.commits().is_empty());
    m.toggle();
    assert_eq!(KEYBOARD_US, m.core.current_input_method());
    assert_eq!(vec!["。"], m.commits());
}

#[test]
fn quick_input_reads_the_layouts_own_keys_as_their_letters() {
    let groups = ["abc", "def", "ghi", "jkl", "mno", "pq rs", "tuv", "wxyz"];
    let own = youmo_engine::runtime::settings::own_of(&groups).unwrap();
    let mut m = Mods::new();
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    m.core.configure(&EngineOptions::new());
    m.core.set_own_keys(Some(groups.iter().map(|g| g.to_string()).collect()));
    assert_eq!(
        Some(groups.iter().map(|g| g.to_string()).collect()),
        m.engine.1.lock().unwrap().last().unwrap().own_keys
    );
    m.core.trigger_quick_phrase();
    for g in [1, 7] {
        m.core.send_key(Key::of(UNICODE | own.codes[g] as i32), false, true, -1, None);
    }
    m.pull();
    assert_eq!("dw", m.last_panel().0);
    assert!(m.last_list().contains(&"北京市".to_string()), "{:?}", m.last_list());
}

#[test]
fn a_modules_file_to_save_goes_out_with_no_context_active() {
    let mut m = Mods::new();
    m.core.with_modules(|mods, told| mods.punctuation.set_config(PunctuationConfig::default(), told));
    m.pull();
    assert_eq!(Some(&Persist::ConfChanged(module_configs::PUNCTUATION.into())), m.persisted().last());
}

// a converter that failed to load (as before HarmonyOS's first unlock) is read again when the files are: the next
// commit converts
// @Uat("SET-23b")
#[test]
fn a_reload_reads_a_converter_that_failed_again() {
    let mut inputs = ModuleInputs::new(PunctuationProfile::parse(". 。\n"));
    inputs.punctuation_config = PunctuationConfig { half_width_after_latin_or_number: false, ..Default::default() };
    inputs.chttrans_enabled = vec![PINYIN.to_string()];
    let loads = Arc::new(Mutex::new(0));
    let counted = loads.clone();
    inputs.converter = Box::new(move || {
        let mut n = counted.lock().unwrap();
        *n += 1;
        if *n == 1 {
            return None;
        }
        let d = |m: &[(&str, &str)]| m.iter().map(|(k, v)| (u16s(k), u16s(v))).collect::<Vec<_>>();
        let data = OpenCcData::write(&[d(&[]), d(&[("。", "☆")]), d(&[])]).unwrap();
        ChineseConverter::s2tw(&OpenCcData::read(data).unwrap()).ok()
    });
    let mut m = Mods::with(inputs);
    m.open(Capability::CLIENT_UNFOCUS_COMMIT);
    m.type_virtual("..");
    assert_eq!(vec!["。", "。"], m.commits());
    assert_eq!(1, *loads.lock().unwrap(), "not read at every commit");
    let book = Arc::new(QuickPhraseBook::default());
    m.core.reload_modules(youmo_host::chinese_modules::ModuleFiles {
        punctuation_profile: PunctuationProfile::parse(". 。\n"),
        punctuation_config: PunctuationConfig { half_width_after_latin_or_number: false, ..Default::default() },
        chttrans_enabled: vec![PINYIN.to_string()],
        quick_phrases: Box::new(move || book.clone()),
    });
    m.log.clear();
    m.type_virtual(".");
    assert_eq!(vec!["☆"], m.commits());
}

/// What a swipe or a long press picks while something is typed: what is typed goes in first, then it, as with nothing
/// typed; the session never reads it as a code of its own.
// @Uat("KB-489", "KB-490")
#[test]
fn a_picked_character_goes_in_after_what_is_typed_and_is_no_code() {
    let picked = |im: &str, c: char| {
        let mut m = Mods::new();
        m.core.set_input_methods(&[im.to_string()]);
        m.open(Capability::CLIENT_UNFOCUS_COMMIT);
        m.engine.0.lock().unwrap().0 = "ni".into();
        m.type_virtual("n");
        m.engine.0.lock().unwrap().1.clear();
        let took = m.core.send_key(Key::new(c as i32, KeyStates::VIRTUAL | KeyStates::PICKED), false, true, -1, None);
        m.pull();
        let events = m.engine.0.lock().unwrap().1.clone();
        (took, events, m.commits())
    };
    let past = vec![event::COMMIT_FIRST, event::TYPED];
    for (im, c) in [
        (im::PINYIN, 'i'),
        (im::SHUANGPIN, 'I'),
        (im::SHUANGPIN, 'n'),
        (im::WUBI, 'z'),
        (im::PINYIN, '3'),
        (im::PINYIN, '\''),
    ] {
        assert_eq!((false, past.clone(), vec![]), picked(im, c), "{im} {c}: the app types it itself");
    }
    for (im, c) in [(im::CANGJIE, '*'), (im::ERBI, ';'), (im::STROKE, '*'), (im::WUBI, 'U')] {
        assert_eq!((false, past.clone(), vec![]), picked(im, c), "{im} {c}");
    }
    assert_eq!((true, past, vec!["，".into()]), picked(im::PINYIN, ','));
    // 拆字 begins on U, and 二笔's `/` is on no key of its keyboard
    for (im, c) in [(im::PINYIN, 'U'), (im::SHUANGPIN, 'U'), (im::ERBI, '/')] {
        assert_eq!(
            (true, vec![event::CHAR]),
            {
                let (a, b, _) = picked(im, c);
                (a, b)
            },
            "{im} {c}"
        );
    }
}

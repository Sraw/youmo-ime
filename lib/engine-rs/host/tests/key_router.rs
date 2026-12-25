// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! KeyRouterCodesTest and KeyRouterPreeditMarksTest (ime-core tests), on the router alone: a recording host stands in
//! for the host core, the key accepted standing for "not handed back".

use youmo_engine::learn::control::{LearningOp, LearningResult};
use youmo_engine::runtime::engines::EngineHost;
use youmo_engine::runtime::im::{self, TableBoard};
use youmo_engine::runtime::keyboard::{
    G14_FIRST, G18_FIRST, NINE_SP_FIRST, SHUANGPIN_TAPS, SHUANGPIN_TAPS_18, STROKE_KEYS, TAP_STEPS, TAPS, TAPS_18,
    event, stroke_key, table_as_itself, table_look_up, table_tap, tap_key,
};
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::session::{Action, Choice, Offers, Snapshot};
use youmo_engine::text::{Text, u16s};
use youmo_host::formatted_text::TextFormatFlag;
use youmo_host::input_context::{Capability, InputContext, InputState};
use youmo_host::key::{Key, KeyEvent, KeySyms};
use youmo_host::key_router::{KeyRouter, RouterHost};

#[derive(Default)]
struct Fake {
    fails: bool,
    /// A CHAR answered with this preedit and marks, handled; else unhandled.
    preedit: Option<(String, Vec<(i32, i32)>)>,
    events: Vec<(String, i32)>,
    kinds: Vec<i32>,
}

impl EngineHost for Fake {
    fn event(&mut self, im_name: &str, ev: i32, arg: i32, _learning: bool, _payload: Option<&Action>) -> Snapshot {
        self.events.push((im_name.to_string(), arg));
        self.kinds.push(ev);
        assert!(!self.fails, "the 14 keys' session not made");
        match &self.preedit {
            Some((p, marks)) if ev == event::CHAR => {
                let mut s = Snapshot::new(Text::new(), u16s(p), vec![u16s("谢谢")], 0, false, false, true, false);
                s.preedit_marks.clone_from(marks);
                s
            }
            _ => Snapshot::new(Text::new(), Text::new(), Vec::new(), 0, false, false, false, false),
        }
    }

    fn candidates(&mut self, _im: &str, _from: i32, _count: i32) -> Vec<Choice> {
        Vec::new()
    }

    fn offers(&mut self, _im: &str, _index: i32) -> Offers {
        Offers::NONE
    }

    fn settings(&mut self, _settings: EngineSettings) {}

    fn learning(&mut self, _im: Option<&str>, _op: &LearningOp) -> LearningResult {
        unreachable!()
    }
}

#[derive(Default)]
struct Host {
    engine: Fake,
    commits: Vec<Text>,
}

impl RouterHost for Host {
    fn engine(&mut self) -> &mut dyn EngineHost {
        &mut self.engine
    }

    fn commit(&mut self, _ic: &mut InputContext, text: Text, _cursor: i32) {
        self.commits.push(text);
    }

    fn delete_surrounding(&mut self, _ic: &mut InputContext, _before: i32, _after: i32) {}

    fn forward_key(&mut self, _ic: &mut InputContext, _key: Key) {}

    fn update_preedit(&mut self, _ic: &mut InputContext) {}

    fn update_panel(&mut self, _ic: &mut InputContext) {}
}

fn context(capabilities: i64) -> InputContext {
    let mut ic = InputContext::new(1, InputState::default());
    ic.capabilities = capabilities;
    ic
}

fn g14(c: char) -> i32 {
    G14_FIRST + (c as i32 - 'a' as i32)
}

fn nine_sp(digit: char) -> i32 {
    NINE_SP_FIRST + (digit as i32 - '2' as i32)
}

// `Keyboard.pinyin18Tap`
fn pinyin18_tap(code: i32, at: f32) -> i32 {
    TAPS_18.0 + (code - G18_FIRST) * TAP_STEPS + (at.clamp(0.0, 1.0) * (TAP_STEPS - 1) as f32).round() as i32
}

/// Whether the router took the key: one it did not goes back to the application.
fn send(r: &mut KeyRouter, ic: &mut InputContext, h: &mut Host, im_name: &str, c: i32, is_virtual: bool) -> bool {
    let mut e = KeyEvent::new(Key::of(KeySyms::from_unicode(c)), false, is_virtual, -1, None);
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.key_event(ic, im_name, &mut e, h)));
    assert!(caught.is_ok(), "the router let a failure through");
    e.accepted()
}

// scene/tests/common's quiet, copied here and in settings/tests/device_parity.rs (other crates, with no test crate
// in common): a change to one goes to the others.
thread_local!(static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

// One hook for the whole binary, silent only on a thread inside `quiet`: a global silent hook would hide the other
// tests' failures, and tests swapping it in parallel could put another's silent one back as "the original".
fn quiet<T>(f: impl FnOnce() -> T) -> T {
    static HOOK: std::sync::Once = std::sync::Once::new();
    HOOK.call_once(|| {
        let loud = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !QUIET.get() {
                loud(info)
            }
        }));
    });
    let was = QUIET.replace(true);
    let r = f();
    QUIET.set(was);
    r
}

const PREEDIT_COMMIT: i64 = Capability::PREEDIT | Capability::COMMIT_STRING_WITH_CURSOR;

fn codes() -> Vec<i32> {
    let mut c = vec![g14('a'), g14('b'), g14('z'), 0xF8C0, 0xF8D9, nine_sp('2'), nine_sp('9')];
    c.extend([tap_key(g14('b') as u16, 0.75), TAPS.0, TAPS.1 - 1]);
    c
}

fn grouped_or_tap(c: i32) -> bool {
    (G18_FIRST..=NINE_SP_FIRST + 8).contains(&c)
        || [TAPS, TAPS_18, SHUANGPIN_TAPS, SHUANGPIN_TAPS_18].iter().any(|b| b.has(c))
}

#[test]
fn a_code_pinyin_fails_to_take_is_swallowed() {
    let (mut r, mut ic, mut h) = (KeyRouter::default(), context(PREEDIT_COMMIT), Host::default());
    h.engine.fails = true;
    quiet(|| {
        for c in codes() {
            assert!(send(&mut r, &mut ic, &mut h, im::PINYIN, c, true));
        }
    });
    assert!(h.commits.is_empty());
    assert!(!r.engine.failures.is_empty());
}

#[test]
fn a_code_in_another_input_method_is_swallowed() {
    for im_name in [im::ENGLISH, im::WUBI] {
        let (mut r, mut ic, mut h) = (KeyRouter::default(), context(PREEDIT_COMMIT), Host::default());
        for c in codes() {
            assert!(send(&mut r, &mut ic, &mut h, im_name, c, true));
        }
        assert!(h.commits.is_empty());
        assert!(h.engine.events.iter().all(|(_, a)| !grouped_or_tap(*a)), "{im_name}");
    }
}

#[test]
fn a_code_of_another_input_methods_keyboard_is_swallowed() {
    let tap = tap_key(g14('b') as u16, 0.75);
    // pinyin's 18 keys' tap pinyin's though 双拼's 18 keys send its G18 code (0xF8C1)
    let tap18 = pinyin18_tap(0xF8C1, 0.75);
    let (own14, own18) = (SHUANGPIN_TAPS.0 + 29, SHUANGPIN_TAPS_18.0 + 29);
    for (im_name, read) in
        [(im::PINYIN, vec![g14('b'), tap, tap18]), (im::SHUANGPIN, vec![0xF8C1, nine_sp('6'), own14, own18])]
    {
        let (mut r, mut ic, mut h) = (KeyRouter::default(), context(PREEDIT_COMMIT), Host::default());
        for c in [g14('b'), 0xF8C1, nine_sp('6'), g14('w'), tap, tap18, own14, own18] {
            assert!(send(&mut r, &mut ic, &mut h, im_name, c, true));
        }
        assert!(h.commits.is_empty());
        let told: Vec<i32> = h.engine.events.iter().map(|e| e.1).filter(|&c| grouped_or_tap(c)).collect();
        assert_eq!(read, told, "{im_name}");
    }
}

#[test]
fn a_tables_keys_of_several_letters_are_every_tables_to_read_and_no_others() {
    let g18 = youmo_engine::pinyin::NineKeyLetters::g18().codes[1];
    let codes = [
        table_tap(TableBoard::Keys18, g18, 0.25, 0.5),
        table_tap(TableBoard::Keys14, g14('b') as u16, 0.25, 0.5),
        table_tap(TableBoard::Nine, u16::from(b'9'), 0.25, 0.5),
        table_tap(TableBoard::Own, 0xF840, 0.25, 0.5),
        table_as_itself(TableBoard::Nine, b'1'),
        table_look_up(TableBoard::Own),
    ];
    for im_name in im::TABLES.into_iter().chain([im::PINYIN, im::SHUANGPIN, im::STROKE, im::ENGLISH]) {
        let (mut r, mut ic, mut h) = (KeyRouter::default(), context(PREEDIT_COMMIT), Host::default());
        for c in codes {
            assert!(send(&mut r, &mut ic, &mut h, im_name, c, true), "{c:x}");
        }
        assert!(h.commits.is_empty());
        let told: Vec<i32> = h.engine.events.iter().map(|e| e.1).filter(|c| codes.contains(c)).collect();
        assert_eq!(told, if im::is_table(im_name) { codes.to_vec() } else { Vec::new() }, "{im_name}");
    }
}

#[test]
fn a_tap_is_pinyins_to_read() {
    let (mut r, mut ic, mut h) = (KeyRouter::default(), context(PREEDIT_COMMIT), Host::default());
    let tap = tap_key(g14('b') as u16, 0.75);
    send(&mut r, &mut ic, &mut h, im::PINYIN, tap, true);
    let told: Vec<_> = h.engine.events.iter().filter(|e| e.1 == tap).cloned().collect();
    assert_eq!(told, [(im::PINYIN.to_string(), tap)]);
}

#[test]
fn a_stroke_is_read_by_every_chinese_input_method_but_strokes_and_never_typed() {
    let stroke = stroke_key(b'n' as u16);
    let ims = [(im::PINYIN, true), (im::SHUANGPIN, true), (im::WUBI, true), (im::STROKE, false), (im::ENGLISH, false)];
    for (im_name, told) in ims {
        for fails in [false, true] {
            let (mut r, mut ic, mut h) = (KeyRouter::default(), context(PREEDIT_COMMIT), Host::default());
            h.engine.fails = fails;
            quiet(|| assert!(send(&mut r, &mut ic, &mut h, im_name, stroke, true)));
            assert!(h.commits.is_empty());
            let got: Vec<_> = h.engine.events.iter().filter(|e| e.1 == stroke).cloned().collect();
            let want = if told { vec![(im_name.to_string(), stroke)] } else { Vec::new() };
            assert_eq!(want, got, "{im_name}");
        }
    }
}

#[test]
fn a_stroke_key_is_strokes_to_read_and_never_typed() {
    let keys: Vec<i32> = (STROKE_KEYS.0..STROKE_KEYS.1).collect();
    for im_name in [im::STROKE, im::PINYIN, im::WUBI, im::ENGLISH] {
        let (mut r, mut ic, mut h) = (KeyRouter::default(), context(PREEDIT_COMMIT), Host::default());
        for &k in &keys {
            assert!(send(&mut r, &mut ic, &mut h, im_name, k, true));
        }
        assert!(h.commits.is_empty());
        let told: Vec<_> = h.engine.events.iter().filter(|e| STROKE_KEYS.has(e.1)).cloned().collect();
        let want: Vec<_> =
            if im_name == im::STROKE { keys.iter().map(|&k| (im_name.to_string(), k)).collect() } else { Vec::new() };
        assert_eq!(want, told, "{im_name}");
    }
}

#[test]
fn a_hardware_mark_reaches_shuangpin_as_a_hardware_char() {
    let (mut r, mut ic, mut h) = (KeyRouter::default(), context(PREEDIT_COMMIT), Host::default());
    send(&mut r, &mut ic, &mut h, im::SHUANGPIN, ';' as i32, false);
    send(&mut r, &mut ic, &mut h, im::SHUANGPIN, ';' as i32, true);
    send(&mut r, &mut ic, &mut h, im::SHUANGPIN, 'a' as i32, false);
    let kinds: Vec<i32> =
        h.engine.kinds.iter().copied().filter(|&k| k == event::CHAR || k == event::HARD_CHAR).collect();
    assert_eq!(kinds, [event::HARD_CHAR, event::CHAR, event::CHAR]);
}

fn shown(preedit: &str, marks: &[(i32, i32)]) -> (Vec<String>, Vec<i32>) {
    let (mut r, mut ic, mut h) =
        (KeyRouter::default(), context(Capability::COMMIT_STRING_WITH_CURSOR), Host::default());
    h.engine.preedit = Some((preedit.to_string(), marks.to_vec()));
    send(&mut r, &mut ic, &mut h, im::PINYIN, 'x' as i32, true);
    let p = &ic.panel.preedit;
    (p.strings.iter().map(|s| String::from_utf16_lossy(s)).collect(), p.flags.clone())
}

const C: i32 = TextFormatFlag::CORRECTED;

#[test]
fn each_marked_place_is_a_piece_of_its_own() {
    assert_eq!(shown("xie xie", &[(0, 2)]), (vec!["xie".into(), " xie".into()], vec![C, 0]));
    let (strings, flags) = shown("ni hao ma", &[(3, 5), (7, 8)]);
    assert_eq!(strings, ["ni ", "hao", " ", "ma"]);
    assert_eq!(flags, [0, C, 0, C]);
}

#[test]
fn no_mark_or_a_bad_one_leaves_it_whole() {
    assert_eq!(shown("xie xie", &[]).0, ["xie xie"]);
    // past the end, or before one already taken: dropped
    assert_eq!(shown("xie xie", &[(4, 6), (2, 3), (6, 9)]), (vec!["xie ".into(), "xie".into()], vec![0, C]));
}

fn key(r: &mut KeyRouter, ic: &mut InputContext, h: &mut Host, im_name: &str, sym: i32, is_virtual: bool) -> bool {
    let mut e = KeyEvent::new(Key::new(sym, 0), false, is_virtual, -1, None);
    r.key_event(ic, im_name, &mut e, h);
    e.accepted()
}

// @Uat("KB-62", "T9-103")
#[test]
fn retype_goes_to_the_engine_as_escape_and_never_to_the_app_an_escape_key_does() {
    // 九键's 重输 (the screen's Clear) with nothing typed: the engine leaves it, and the app would type U+001B
    let as_is = Capability::NO_WORD_HINTS;
    for (im_name, caps) in [(im::PINYIN, 0), (im::SHUANGPIN, 0), (im::ENGLISH, 0), (im::ENGLISH, as_is)] {
        let (mut r, mut ic, mut h) = (KeyRouter::default(), context(PREEDIT_COMMIT | caps), Host::default());
        assert!(key(&mut r, &mut ic, &mut h, im_name, KeySyms::CLEAR, true), "{im_name} {caps}");
        assert!(h.commits.is_empty(), "{im_name} {caps}");
        if caps == 0 {
            assert_eq!(h.engine.kinds, [event::ESCAPE], "{im_name}: the engine clears what is typed");
        }
        // an Escape key, a layout's or a hardware one, with nothing typed is the app's (Termux, a dialog to close)
        for is_virtual in [true, false] {
            assert!(!key(&mut r, &mut ic, &mut h, im_name, KeySyms::ESCAPE, is_virtual), "{im_name} {caps}");
        }
    }
}

use super::*;
use crate::addresses_door::*;
use crate::boards_door::{BoardKey, BoardNow, letter_keys, nine_one};
use crate::clears::*;
use crate::double_space_door::*;
use crate::field_door::*;
use crate::field_walk::{FieldWalk, WalkFound, WalkStep, swipe_lines};
use crate::fx_door::*;
use crate::layouts_door::layout_gestures;
use crate::menu_door::*;
use crate::methods_door::*;
use crate::offers_door::*;
use crate::pet_door::*;
use crate::swipe_door::{command_group_names, command_names, press_of, press_taps};
use crate::touch_door::*;
use std::cell::Cell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

mod shown;

thread_local! {
    // the next door of this thread panics inside its [calm]
    static BREAKS: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn breaks() {
    if BREAKS.take() {
        panic!("a door's, made by its test");
    }
}

#[test]
fn a_panic_is_answered_nothing_counted_and_kept() {
    let before = panic_count();
    let got = calm(|| -1, || -> i64 { panic!("a test's") });
    assert_eq!(got, -1);
    assert!(panic_count() > before);
    assert!(take_panics().iter().any(|l| l.contains("a test's")));
    assert_eq!(calm(|| -1, || 5), 5);
}

/// The doors the keyboard calls and [calls] does not, by why a panic in them is not caught.
const UNCAUGHT: [(&str, &[&str]); 6] = [
    (
        "makes the object it answers, for which Swift has no nil",
        &[
            "AddressStrip::new",
            "BarFold::new",
            "ChosenLayouts::new",
            "Clips::new",
            "ColumnTouch::new",
            "EmojiBook::new",
            "EmojiQuery::new",
            "FieldWalk::after",
            "FieldWalk::edge",
            "FieldWalk::lines",
            "FieldWalk::whole",
            "InputMethods::new",
            "KeyTouches::new",
            "Opener::new",
            "PopupKeys::new",
            "PopupKeys::open",
            "PopupOpen::menu",
            "QuickPhrases::new",
            "SceneLayout::new",
            "SceneMeasurer::new",
            "SceneTheme::new",
            "SentenceShift::new",
            "LastCommit::new",
            "MarkOffers::new",
            "StickyPad::new",
            "ThemeGuard::keyboard",
            "Themes::keyboard",
        ],
    ),
    (
        "caught within: youmo-scene's wire answers a panic as the scene's problem",
        &[
            "scene_build",
            "scene_menu",
            "scene_menu_keys",
            "scene_popup",
            "scene_popup_keys",
            "scene_preview",
            "scene_preview_words",
        ],
    ),
    (
        "constants, or a copy of a field: nothing in it can panic, though a key asks it",
        &[
            "ColumnChange::lists",
            "ColumnMenu::entries",
            "InputMethods::current",
            "InputMethods::enabled",
            "Keyboard::keeps",
            "Keyboard::method",
            "bubble_stays",
            "code_row_enlarged_size",
            "edit_menu",
            "expanded_columns",
            "expanded_zones",
            "menu_icon",
        ],
    ),
    (
        "asked as the engine opens, the keyboard is laid out or its pet is set up, and no answer is harmless",
        &["Keyboard::methods", "KeyboardPet::looks", "keyboard_room"],
    ),
    ("what catches and tells the others' panics", &["hook_panics", "panic_count", "take_panics"]),
    (
        "the app's pages alone call it; the keyboard's call of that name is another's",
        &["LayoutPage::ask", "LayoutPage::ended", "LayoutPage::open", "Themes::ended", "Themes::refuse"],
    ),
];

/// The names and signatures of the doors [source], as rustfmt writes it, exports without `throws`.
fn doors(source: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut lines = source.lines();
    while let Some(line) = lines.next() {
        if !line.starts_with("#[uniffi::export") {
            continue;
        }
        let head = lines.by_ref().find(|l| !l.starts_with('#') && !l.starts_with("//")).unwrap();
        let (of, body): (String, Vec<&str>) = match head.strip_prefix("impl ") {
            Some(name) => {
                (format!("{}::", name.trim_end_matches(" {")), lines.by_ref().take_while(|l| *l != "}").collect())
            }
            None => (String::new(), std::iter::once(head).chain(lines.by_ref().take_while(|l| *l != "}")).collect()),
        };
        let indent = if of.is_empty() { "" } else { "    " };
        for (i, l) in body.iter().enumerate() {
            let Some(rest) = l.strip_prefix(indent).and_then(|l| l.strip_prefix("pub fn ")) else { continue };
            let end = body[i..].iter().position(|l| l.ends_with('{')).unwrap();
            let signature = body[i..=i + end].concat();
            if !signature.contains("-> Result<") {
                found.push((format!("{of}{}", rest.split('(').next().unwrap()), signature));
            }
        }
    }
    found
}

fn files(dir: &Path, kind: &str, deep: bool) -> String {
    let mut text = String::new();
    for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
        if f.is_dir() {
            if deep {
                text += &files(&f, kind, deep);
            }
        } else if f.extension().is_some_and(|e| e == kind) {
            text += &std::fs::read_to_string(&f).unwrap();
            text.push('\n');
        }
    }
    text
}

fn words(text: &str) -> HashSet<&str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_').collect()
}

/// The doors without `throws` the keyboard's Swift calls, each by its name there and an object's where the object is
/// named in the Swift or answered by such a door: one of a new file or a new call is found by itself.
fn asked_by_the_keyboard() -> BTreeSet<String> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let ios = here.join("../../../ios");
    let swift = files(&ios.join("Keyboard"), "swift", true) + &files(&ios.join("Shared"), "swift", true);
    let code: String = swift.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    let named = words(&code);
    let mut called = HashSet::new();
    for (at, _) in code.match_indices('(') {
        called.extend(code[..at].rsplit(|c: char| !c.is_alphanumeric() && c != '_').next());
    }
    let all = doors(&files(&here.join("src"), "rs", false));
    let object = |name: &str| name.split_once("::").map(|(of, _)| of.to_string());
    let mut objects: HashSet<String> = all.iter().filter_map(|(n, _)| object(n)).collect();
    let mut known: HashSet<String> = objects.iter().filter(|o| named.contains(o.as_str())).cloned().collect();
    loop {
        let asked: Vec<_> = all
            .iter()
            .filter(|(name, _)| {
                let (of, door) = name.split_once("::").unwrap_or(("", name));
                (of.is_empty() || known.contains(of))
                    && if door == "new" { called.contains(of) } else { called.contains(camel(door).as_str()) }
            })
            .collect();
        objects.retain(|o| !known.contains(o));
        let more: Vec<_> =
            objects.iter().filter(|o| asked.iter().any(|(_, s)| words(s).contains(o.as_str()))).cloned().collect();
        if more.is_empty() {
            return asked.into_iter().map(|(name, _)| name.clone()).collect();
        }
        known.extend(more);
    }
}

/// As UniFFI names it in Swift.
fn camel(name: &str) -> String {
    let mut parts = name.split('_');
    let first = parts.next().unwrap().to_string();
    parts.fold(first, |all, p| all + &p[..1].to_uppercase() + &p[1..])
}

fn seen() -> Around {
    Around { before: "前".into(), selected: String::new(), after: String::new() }
}

fn frame() -> TouchBox {
    TouchBox { left: 0.0, top: 0.0, right: 9.0, bottom: 9.0 }
}

fn live() -> TouchLive {
    TouchLive {
        clock: 0,
        long_press_ms: 300,
        up: true,
        down: true,
        space_moves: true,
        glide: false,
        stroke_lift: None,
        plain_keys: false,
        tones: false,
        left: false,
        right: false,
        glide_setting: false,
        guard: true,
        nine: false,
        composing: false,
        password: false,
        multi_line: false,
        in_field: false,
        gestures: None,
    }
}

fn board_now() -> BoardNow {
    BoardNow { time: 0, composing: false, marks: HashMap::new(), nine_one: Vec::new(), upper: false, spells: false }
}

fn board_key() -> BoardKey {
    BoardKey { id: String::new(), send: "4".into(), label: "GHI".into(), letters: "ghi".into() }
}

fn no_edit(edits: Vec<FieldEdit>) {
    assert!(edits.is_empty());
}

fn live_theme() -> std::sync::Arc<crate::scene::SceneTheme> {
    let state =
        r#"<pet place="keyboard" size="40dp"><state name="idle" sheet="i.png" frames="1" columns="1" fps="1"/></pet>"#;
    let text = youmo_scene::built_in::theme("pixel").unwrap().replace("</theme>", &format!("{state}</theme>"));
    crate::scene::SceneTheme::new(text, false, HashMap::new(), HashMap::new(), Some("/t".into()))
}

fn ask() -> PetAsk {
    PetAsk {
        above: false,
        bar_height_dp: 44.0,
        density: 3.0,
        low_memory: false,
        actions: String::new(),
        spots: String::new(),
        long_press_ms: 300,
        double_ms: 300,
        slop: 24.0,
    }
}

fn pet() -> std::sync::Arc<KeyboardPet> {
    keyboard_pet(live_theme(), ask()).unwrap()
}

type Door = (&'static str, Box<dyn Fn()>);

/// Each door called, what it answers where it panicked checked where Swift acts on it.
fn calls(data: &str, user: &str) -> Vec<Door> {
    let touches = KeyTouches::new(2.0);
    let t = move |f: fn(&KeyTouches)| {
        let touches = touches.clone();
        Box::new(move || f(&touches)) as Box<dyn Fn()>
    };
    let popup = PopupOpen::menu(2, 9.0, 9.0, 0, 0, false, frame(), frame(), Vec::new());
    let p = move |f: fn(&PopupOpen)| {
        let popup = popup.clone();
        Box::new(move || f(&popup)) as Box<dyn Fn()>
    };
    let letters = letter_keys("EnglishNine".into(), String::new(), "Off".into(), String::new()).unwrap();
    let l = move |f: fn(&crate::boards_door::LetterKeys)| {
        let letters = letters.clone();
        Box::new(move || f(&letters)) as Box<dyn Fn()>
    };
    let keys = PopupKeys::new(3, 1, 0, 0, 9, 0, frame(), frame(), false);
    let pk = move |f: fn(&PopupKeys)| {
        let keys = keys.clone();
        Box::new(move || f(&keys)) as Box<dyn Fn()>
    };
    // no book is there: read as empty
    let strip = AddressStrip::new("/nowhere/addresses".into());
    let a = move |f: fn(&AddressStrip)| {
        let strip = strip.clone();
        Box::new(move || f(&strip)) as Box<dyn Fn()>
    };
    let pet = pet();
    let keyboard = crate::Keyboard::on_store(data.into(), user.into(), 0, 0, false, None).unwrap();
    let shown = shown::calls(user, &keyboard, &pet);
    let with_pet = move |f: fn(&KeyboardPet)| {
        let pet = pet.clone();
        Box::new(move || f(&pet)) as Box<dyn Fn()>
    };
    let methods = InputMethods::new();
    let m = move |f: fn(&InputMethods)| {
        let methods = methods.clone();
        Box::new(move || f(&methods)) as Box<dyn Fn()>
    };
    let shift = SentenceShift::new();
    let shifted = shift.clone();
    let k = move |f: fn(&crate::Keyboard)| {
        let keyboard = keyboard.clone();
        Box::new(move || f(&keyboard)) as Box<dyn Fn()>
    };
    let mut all: Vec<Door> = vec![
        ("field_start", Box::new(|| field_start(seen()))),
        ("field_pairs", Box::new(|| field_pairs(true))),
        (
            "layout_gestures",
            Box::new(|| {
                assert!(layout_gestures("/nowhere".into(), Vec::new(), String::new(), String::new()).is_none())
            }),
        ),
        ("field_quote_open", Box::new(|| assert!(!field_quote_open()))),
        ("field_quote_left_open", Box::new(|| assert!(!field_quote_left_open()))),
        ("field_end", Box::new(field_end)),
        (
            "field_ready",
            Box::new(|| {
                let ready = field_ready(seen(), "engine-pinyin".into(), Some("a".into()), None, false, false);
                assert!(matches!(ready, FieldReady::Reset));
            }),
        ),
        ("field_drop", Box::new(field_drop)),
        ("field_ran", Box::new(|| field_ran(1))),
        ("field_blind", Box::new(|| assert!(!field_blind()))),
        ("field_told", Box::new(|| assert!(matches!(field_told(seen(), FieldNews::Text), FieldTold::Moved)))),
        (
            "field_write",
            Box::new(|| {
                assert!(field_write("好".into(), String::new(), 0, Vec::new(), seen(), None, 0).is_none());
            }),
        ),
        ("field_back", Box::new(|| assert_eq!(field_back(1), 0))),
        ("field_type", Box::new(|| no_edit(field_type("好".into(), seen())))),
        ("field_paste", Box::new(|| no_edit(field_paste("好".into(), seen())))),
        ("field_replace", Box::new(|| no_edit(field_replace("好".into(), "前".into(), seen()).unwrap()))),
        ("field_look", Box::new(|| no_edit(field_look(seen())))),
        ("field_looked", Box::new(|| no_edit(field_looked(None).unwrap()))),
        ("field_look_ms", Box::new(|| assert_eq!(field_look_ms(), 0))),
        ("field_sure", Box::new(|| assert!(matches!(field_sure(Some(1), seen()), FieldReady::Reset)))),
        ("field_rewrites", Box::new(|| assert!(!field_rewrites("好".into(), seen())))),
        ("field_found", Box::new(|| assert!(!field_found()))),
        ("field_glided", Box::new(field_glided)),
        ("field_enter", Box::new(|| no_edit(field_enter("\n".into(), seen())))),
        ("field_backspace", Box::new(|| no_edit(field_backspace(seen())))),
        ("KeyTouches::set_swipes", t(|t| t.set_swipes(String::new()))),
        ("KeyTouches::keys", t(|t| assert!(t.keys(Vec::new()).is_empty()))),
        ("KeyTouches::set_live", t(|t| t.set_live(live()))),
        ("KeyTouches::typed", t(|t| t.typed(true))),
        ("KeyTouches::reset_typing", t(|t| t.reset_typing())),
        ("KeyTouches::down", t(|t| assert_eq!(t.down(1, 0.0, 0.0, vec![1], 0, 0), -1))),
        ("KeyTouches::moved", t(|t| assert_eq!(t.moved(1, 0.0, 0.0, 0, 0), -1))),
        ("KeyTouches::moved_all", t(|t| assert_eq!(t.moved_all(Vec::new(), Vec::new(), 0, 0), -1))),
        ("KeyTouches::up", t(|t| assert_eq!(t.up(1, 0.0, 0.0, 0, 0), -1))),
        ("KeyTouches::lost", t(|t| assert_eq!(t.lost(1, 0), -1))),
        ("KeyTouches::cancel", t(|t| assert_eq!(t.cancel(0), -1))),
        ("KeyTouches::wake", t(|t| assert_eq!(t.wake(0), -1))),
        ("KeyTouches::actions", t(|t| assert!(t.actions(0).is_empty()))),
        ("KeyTouches::run_action", t(|t| assert_eq!(t.run_action(0, 0, 0), -1))),
        (
            "KeyTouches::acts",
            t(|t| {
                let acts = t.acts();
                assert!(acts.acts.is_empty() && acts.wake_at == -1);
            }),
        ),
        ("scroll_rest_item", Box::new(|| assert_eq!(scroll_rest_item(30.0, 10.0, 9, 2), 0))),
        (
            "method_menu",
            Box::new(|| {
                let menu = method_menu(vec!["engine-pinyin".into()], String::new(), 5, None);
                assert!(menu.methods.is_empty() && menu.start == 0 && menu.current.is_none());
            }),
        ),
        ("PopupKeys::columns", pk(|k| assert_eq!(k.columns(), 1))),
        ("PopupKeys::room", pk(|k| assert_eq!(k.room(), None))),
        ("PopupOpen::left", p(|p| assert_eq!(p.left(), 0))),
        ("PopupOpen::top", p(|p| assert_eq!(p.top(), 0))),
        ("PopupOpen::rows", p(|p| assert!(p.rows().is_empty()))),
        ("PopupOpen::moved", p(|p| assert!(!p.moved(0.0, 0.0)))),
        ("PopupOpen::selected", p(|p| assert_eq!(p.selected(), -1))),
        ("PopupOpen::picked", p(|p| assert_eq!(p.picked(), -1))),
        ("PopupOpen::said", p(|p| assert!(p.said(Vec::new()).is_empty()))),
        ("clears_start", Box::new(clears_start)),
        ("clears_deleting", Box::new(|| clears_deleting(seen()))),
        ("clears_edited", Box::new(clears_edited)),
        ("clears_moved", Box::new(clears_moved)),
        ("clears_kept", Box::new(|| assert!(!clears_kept()))),
        ("clears_reach", Box::new(|| assert_eq!(clears_reach("字".into()), 0))),
        (
            "clears_clear",
            Box::new(|| assert_eq!(clears_clear(seen(), false), ClearsCleared { presses: 0, kept: false })),
        ),
        ("clears_after", Box::new(|| assert!(!clears_after("字".into(), false)))),
        ("selection_known", Box::new(|| assert!(!selection_known("字".into())))),
        ("swipe_lines", Box::new(|| assert_eq!(swipe_lines("字".into(), 1, 1), 1))),
        (
            "FieldWalk::next",
            Box::new(|| {
                let found = WalkFound { column: -1, ..WalkFound::default() };
                assert_eq!(FieldWalk::edge(seen(), 0, true).next(seen(), 0), WalkStep::Done { found });
            }),
        ),
        ("clears_swiped", Box::new(|| assert!(!clears_swiped(seen(), 1, false)))),
        ("clears_typed", Box::new(|| assert!(!clears_typed(seen(), true)))),
        ("clears_restore", Box::new(|| assert_eq!(clears_restore(seen(), false), ClearsBack::default()))),
        ("LetterKeys::press", l(|l| assert!(l.press(board_key(), 0.5, 0.5, board_now()).is_none()))),
        ("LetterKeys::picked", l(|l| assert!(l.picked("g".into(), false).is_none()))),
        ("LetterKeys::peek", l(|l| assert!(l.peek("4".into(), 0).is_none()))),
        ("LetterKeys::typing_chars", l(|l| assert_eq!(l.typing_chars(vec![board_key(), board_key()]), ["", ""]))),
        ("LetterKeys::set_table_keys", l(|l| l.set_table_keys("abc".into()))),
        ("LetterKeys::own_groups", l(|l| assert!(l.own_groups().is_empty()))),
        ("LetterKeys::reset", l(|l| l.reset())),
        ("double_space_twice", Box::new(|| assert!(!double_space_twice(1, false, false)))),
        ("double_space_second", Box::new(|| assert_eq!(double_space_second(false, 32), SecondSpace::Space))),
        ("double_space_text", Box::new(|| assert!(double_space_text("Question".into(), false).is_none()))),
        (
            "AddressStrip::start",
            a(|a| assert!(!a.start("a".into(), "email".into(), Some(seen()), false, None, None, true))),
        ),
        ("AddressStrip::seen", a(|a| a.seen(Some(seen())))),
        ("AddressStrip::suggest", a(|a| assert!(a.suggest("a@".into(), String::new(), false, false).is_empty()))),
        ("AddressStrip::reads", a(|a| assert!(!a.reads()))),
        ("AddressStrip::pause", a(|a| assert!(!a.pause(true)))),
        ("AddressStrip::resume", a(|a| assert!(!a.resume()))),
        ("AddressStrip::unlearn", a(|a| assert!(!a.unlearn()))),
        ("worked_sum", Box::new(|| assert!(worked_sum("1+1=".into(), None, false).is_none()))),
        ("KeyboardPet::shown", with_pet(|p| p.shown(0))),
        ("KeyboardPet::hidden", with_pet(|p| p.hidden(0))),
        ("KeyboardPet::frame", with_pet(|p| assert!(p.frame(0).is_none()))),
        ("KeyboardPet::key", with_pet(|p| assert!(!p.key("a".into(), 0)))),
        ("KeyboardPet::wants", with_pet(|p| assert!(!p.wants(0.0, 0.0, 0, false)))),
        ("KeyboardPet::down", with_pet(|p| assert!(!p.down(0.0, 0.0, 0, false)))),
        ("KeyboardPet::held", with_pet(|p| assert!(!p.held(0)))),
        ("KeyboardPet::moved", with_pet(|p| assert!(p.moved(0.0, 0.0).is_none()))),
        ("KeyboardPet::up", with_pet(|p| assert_eq!(p.up(0.0, 0.0, 0), PetUp::default()))),
        ("KeyboardPet::timeout", with_pet(|p| assert_eq!(p.timeout(0), PetUp::default()))),
        ("KeyboardPet::other_finger", with_pet(|p| p.other_finger(true, 0))),
        ("KeyboardPet::tap_now", with_pet(|p| assert_eq!(p.tap_now(0), PetUp::default()))),
        ("KeyboardPet::cancel", with_pet(|p| p.cancel(0))),
        ("KeyboardPet::running", with_pet(|p| p.running(true))),
        ("KeyboardPet::reader", with_pet(|p| assert!(!p.reader().shown))),
        ("KeyboardPet::perform", with_pet(|p| assert!(p.perform("tap".into(), false, 0).is_none()))),
        ("KeyboardPet::step", with_pet(|p| assert_eq!(p.step("left".into()), PetStep::default()))),
        ("InputMethods::switch_next", m(|m| assert!(!m.switch_next()))),
        ("InputMethods::choose", m(|m| m.choose("engine-pinyin".into()))),
        ("InputMethods::switch_first", m(|m| assert!(!m.switch_first()))),
        ("InputMethods::switch_quick", m(|m| assert!(!m.switch_quick(0, true)))),
        ("InputMethods::switch_language", m(|m| assert!(!m.switch_language()))),
        ("InputMethods::switch_named", m(|m| assert!(m.switch_named("im_wubi".into()).is_none()))),
        ("InputMethods::quick_target", m(|m| assert!(m.quick_target(0, true).is_none()))),
        ("InputMethods::previous", m(|m| assert!(m.previous().is_none()))),
        ("Keyboard::keep_lists", k(|k| k.keep_lists("/nowhere".into()))),
        ("Keyboard::set_word_hints", k(|k| k.set_word_hints(true))),
        ("Keyboard::set_corrects", k(|k| k.set_corrects(true))),
        ("Keyboard::font_asks", k(|k| assert!(k.font_asks().emoji.is_empty()))),
        ("Keyboard::punctuation_keys", k(|k| assert!(k.punctuation_keys().is_empty()))),
        ("Keyboard::set_offset", k(|k| k.set_offset(0))),
        ("Keyboard::lists", k(|k| assert_eq!(k.lists(), 0))),
        ("Keyboard::take_kept_aside", k(|k| assert!(!k.take_kept_aside()))),
        ("Keyboard::take_unkept", k(|k| assert!(!k.take_unkept()))),
        ("Keyboard::learning_saved", k(|k| assert!(k.learning_saved()))),
        ("stroke_key", Box::new(|| assert!(stroke_key("h".into()).is_none()))),
        ("is_table", Box::new(|| assert!(!is_table("wbx".into())))),
        ("method_glides", Box::new(|| assert!(!method_glides("engine-pinyin".into())))),
        ("method_filters", Box::new(|| assert!(!method_filters("engine-pinyin".into())))),
        (
            "letters",
            Box::new(|| {
                assert_eq!(
                    crate::methods_door::letters("engine-t9".into(), String::new(), String::new(), false).board,
                    "Text"
                )
            }),
        ),
        (
            "types_as_is",
            Box::new(|| {
                assert!(!types_as_is("_".into(), "engine-pinyin".into(), String::new(), false, String::new()));
            }),
        ),
        ("press_of", Box::new(|| assert!(press_of("press_z".into()).is_none()))),
        ("command_names", Box::new(|| assert!(command_names().is_empty()))),
        ("command_group_names", Box::new(|| assert!(command_group_names().is_empty()))),
        ("press_taps", Box::new(|| assert!(!press_taps("full".into())))),
        ("space_held", Box::new(|| assert!(space_held("Enumerate".into()).is_none()))),
        ("picked_as_is", Box::new(|| assert!(!picked_as_is("3".into())))),
        ("table_extra", Box::new(|| assert!(table_extra(";".into(), String::new()).is_none()))),
        ("field_capitals", Box::new(|| assert!(field_capitals(false, true, Capitals::All) == Capitals::Never))),
        ("caps_wanted", Box::new(|| assert!(!caps_wanted(Capitals::All, String::new())))),
        ("SentenceShift::next", Box::new(move || assert_eq!(shift.next("lock".into(), false), "lock"))),
        ("SentenceShift::changed", Box::new(move || shifted.changed())),
        (
            "key_sound",
            Box::new(|| {
                let choice = key_sound(Some(true), String::new(), String::new(), Vec::new(), Vec::new(), 50);
                assert!(!choice.own && !choice.theme);
            }),
        ),
        ("particle_ends", Box::new(|| assert!(particle_ends(3, 1.0, 1).is_empty()))),
        (
            "nine_one",
            Box::new(|| {
                assert!(nine_one(HashMap::new(), String::new(), String::new(), false, String::new()).is_empty())
            }),
        ),
        ("filter_bar", Box::new(|| assert_eq!(filter_bar("engine-pinyin".into()), 0))),
        ("clip_filter_row", Box::new(|| assert!(crate::kept_door::clip_filter_row(0.0).stays))),
        (
            "command_picks",
            Box::new(|| assert!(crate::kept_door::command_picks("candidate_2".into(), true, false).is_none())),
        ),
        ("takes_new_line", Box::new(|| assert!(!crate::kept_door::takes_new_line(true, false, true)))),
        ("word_before", Box::new(|| assert_eq!(crate::kept_door::word_before("a b".into(), None), 1))),
        (
            "setting_rows",
            Box::new(|| assert!(crate::settings_door::setting_rows(HashMap::new(), Vec::new()).is_empty())),
        ),
        ("large_models", Box::new(|| assert_eq!(crate::large_models(), 0))),
        ("layout_tap", Box::new(|| assert!(crate::unicode_door::layout_tap("newline".into()).is_none()))),
        ("key_menu", Box::new(|| assert!(crate::unicode_door::key_menu(vec!["newline".into()]).items.is_empty()))),
        (
            "key_bubbles",
            Box::new(|| assert!(!crate::unicode_door::key_bubbles(None, "letter".into(), Some("q".into()), None))),
        ),
        ("method_table", Box::new(|| assert!(crate::guide_door::method_table().is_empty()))),
        (
            "quick_input_letters",
            Box::new(|| assert_eq!(crate::methods_door::quick_input_letters("Stroke".into()), "Stroke")),
        ),
        ("syllable_key", Box::new(|| assert!(crate::syllable_key(0, 0).is_none()))),
        // nowhere to keep it: the other tests' lines are not to go to a file
        ("journal_open", Box::new(|| crate::journal_door::journal_open("/dev/null/none".into(), true, false))),
        ("journal_detail", Box::new(|| crate::journal_door::journal_detail("test".into(), String::new()))),
        ("journal_note", Box::new(|| crate::journal_door::journal_note(false, "test".into(), String::new()))),
    ];
    all.extend(shown);
    all
}

/// Each door the keyboard calls panics in its turn and answers "nothing happened"; a new one is either called here or
/// named in [UNCAUGHT].
#[test]
fn every_door_of_a_key_or_a_touch_drops_a_panic() {
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("data");
    std::fs::create_dir_all(data.join("engine")).unwrap();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data");
    std::fs::copy(fixture, data.join("engine/pinyin.data")).unwrap();
    let calls = calls(&data.to_string_lossy(), &home.path().join("user").to_string_lossy());
    let uncaught = UNCAUGHT.iter().flat_map(|(_, doors)| doors.iter().copied());
    let named: BTreeSet<String> = calls.iter().map(|(n, _)| *n).chain(uncaught).map(String::from).collect();
    let asked = asked_by_the_keyboard();
    let missed: Vec<_> = asked.difference(&named).collect();
    let stale: Vec<_> = named.difference(&asked).collect();
    assert!(missed.is_empty() && stale.is_empty(), "neither called here nor in UNCAUGHT: {missed:?}; gone: {stale:?}");
    let mut loose = Vec::new();
    for (name, call) in &calls {
        BREAKS.set(true);
        let answered = catch_unwind(AssertUnwindSafe(call)).is_ok();
        if BREAKS.replace(false) || !answered {
            loose.push(*name);
        }
    }
    assert!(loose.is_empty(), "no panic caught, or not answered as nothing: {loose:?}");
}

/// After a panic nothing the field or 恢复 knew is gone by: it may be half changed.
#[test]
fn a_panic_in_the_field_or_a_clear_starts_it_anew() {
    let typed = || drop(field_type("“".into(), seen()));
    field_start(seen());
    field_pairs(true);
    typed();
    assert!(field_quote_open());
    BREAKS.set(true);
    no_edit(field_backspace(seen()));
    assert!(!field_quote_open());
    clears_clear(seen(), false);
    BREAKS.set(true);
    clears_deleting(seen());
    assert_eq!(clears_restore(Around { before: String::new(), ..seen() }, false), ClearsBack::default());
}

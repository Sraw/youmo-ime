use super::*;
use crate::boards_door::{BoardKey, BoardNow, letter_keys};
use crate::clears::*;
use crate::double_space_door::*;
use crate::field_door::*;
use crate::touch_door::*;
use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};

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

/// The sources whose every door a key or a touch goes through.
const SOURCES: [&str; 5] = [
    include_str!("../field_door.rs"),
    include_str!("../touch_door.rs"),
    include_str!("../clears.rs"),
    include_str!("../boards_door.rs"),
    include_str!("../double_space_door.rs"),
];

/// Not caught: Swift has no nil for the object they make, or a page or a field's start asks them, no key.
const UNCAUGHT: [&str; 11] = [
    "KeyTouches::new",
    "PopupKeys::new",
    "PopupKeys::open",
    "PopupOpen::menu",
    "two_finger_shown",
    "two_finger_with",
    "two_finger_offered",
    "edit_menu",
    "letter_keys",
    "board_choices",
    "nine_spells",
];

/// The names of the doors [source], as rustfmt writes it, exports without `throws`.
fn doors(source: &str) -> Vec<String> {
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
            if !body[i..=i + end].concat().contains("-> Result<") {
                found.push(format!("{of}{}", rest.split('(').next().unwrap()));
            }
        }
    }
    found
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
        gestures: None,
    }
}

fn board_now() -> BoardNow {
    BoardNow { time: 0, composing: false, marks: HashMap::new(), upper: false, spells: false }
}

fn board_key() -> BoardKey {
    BoardKey { id: String::new(), send: "4".into(), label: "GHI".into(), letters: "ghi".into() }
}

fn no_edit(edits: Vec<FieldEdit>) {
    assert!(edits.is_empty());
}

type Door = (&'static str, Box<dyn Fn()>);

/// Each door called, what it answers where it panicked checked where Swift acts on it.
fn calls() -> Vec<Door> {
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
    let keys = PopupKeys::new(3, 1, 0, 0, 9, 0, frame(), frame());
    vec![
        ("field_start", Box::new(|| field_start(seen()))),
        ("field_pairs", Box::new(|| field_pairs(true))),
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
        ("field_replace", Box::new(|| no_edit(field_replace("好".into(), "前".into(), seen())))),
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
        ("PopupKeys::columns", Box::new(move || assert_eq!(keys.columns(), 1))),
        ("PopupOpen::left", p(|p| assert_eq!(p.left(), 0))),
        ("PopupOpen::top", p(|p| assert_eq!(p.top(), 0))),
        ("PopupOpen::rows", p(|p| assert!(p.rows().is_empty()))),
        ("PopupOpen::moved", p(|p| assert!(!p.moved(0.0, 0.0)))),
        ("PopupOpen::selected", p(|p| assert_eq!(p.selected(), -1))),
        ("PopupOpen::picked", p(|p| assert_eq!(p.picked(), -1))),
        ("clears_start", Box::new(clears_start)),
        ("clears_deleting", Box::new(|| clears_deleting(seen()))),
        ("clears_edited", Box::new(clears_edited)),
        ("clears_moved", Box::new(clears_moved)),
        (
            "clears_clear",
            Box::new(|| assert_eq!(clears_clear(seen(), false), ClearsCleared { presses: 0, kept: false })),
        ),
        ("clears_swiped", Box::new(|| assert!(!clears_swiped(seen(), 1, false)))),
        ("clears_typed", Box::new(|| assert!(!clears_typed(seen(), true)))),
        ("clears_restore", Box::new(|| assert_eq!(clears_restore(seen(), false), ClearsBack::default()))),
        ("LetterKeys::press", l(|l| assert!(l.press(board_key(), 0.5, 0.5, board_now()).is_none()))),
        ("LetterKeys::picked", l(|l| assert!(l.picked("g".into(), false).is_none()))),
        ("LetterKeys::peek", l(|l| assert!(l.peek("4".into(), 0).is_none()))),
        ("LetterKeys::typing_chars", l(|l| assert_eq!(l.typing_chars(vec![board_key(), board_key()]), ["", ""]))),
        ("LetterKeys::reset", l(|l| l.reset())),
        ("double_space_twice", Box::new(|| assert!(!double_space_twice(1, false, false)))),
        ("double_space_second", Box::new(|| assert_eq!(double_space_second(false, 32), SecondSpace::Space))),
        ("double_space_text", Box::new(|| assert!(double_space_text("Question".into(), false).is_none()))),
    ]
}

/// Each door a key or a touch goes through panics in its turn and answers "nothing happened"; a new one is either
/// called here or named in [UNCAUGHT].
#[test]
fn every_door_of_a_key_or_a_touch_drops_a_panic() {
    let calls = calls();
    let exported: BTreeSet<String> = SOURCES.iter().flat_map(|s| doors(s)).collect();
    let named: BTreeSet<String> = calls.iter().map(|(n, _)| *n).chain(UNCAUGHT).map(String::from).collect();
    assert_eq!(exported, named);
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

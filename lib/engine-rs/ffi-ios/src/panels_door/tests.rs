use super::*;
use youmo_scene::built_in;

fn said(id: &str, role: Option<&str>, label: Option<&str>, a11y: &str, states: &[u8]) -> KeySaid {
    KeySaid {
        id: id.into(),
        role: role.map(Into::into),
        label: label.map(Into::into),
        a11y: a11y.into(),
        states: states.to_vec(),
        long_press: None,
    }
}

#[test]
fn keys_are_said_in_androids_words() {
    let locked = KeyState::ALL.iter().position(|s| *s == KeyState::Locked).unwrap() as u8;
    let keys = || {
        vec![
            said("q", None, Some("q"), "", &[]),
            said("shift", Some("shift"), None, "a11y_key_shift", &[locked]),
            said("lock", Some("lock"), None, "a11y_key_panel_lock", &[]),
            said("lock", Some("lock"), None, "a11y_key_panel_lock", &[locked]),
            said("enter", Some("enter"), None, "发送", &[]),
        ]
    };
    let told = |number_pad| -> Vec<_> {
        keys_speech(keys(), number_pad).into_iter().map(|w| (w.label, w.value.unwrap_or_default())).collect()
    };
    let is = |all: [(&str, &str); 5]| all.map(|(l, v)| (l.to_string(), v.to_string()));
    let lock = |off, on| is([("q", ""), ("大小写", "大写锁定"), (off, ""), (on, ""), ("发送", "")]);
    assert_eq!(told(true), lock("锁定", "解锁"));
    // a symbol panel's lock is what a pick does, which 锁定 would not say
    assert_eq!(told(false), lock("选完符号后停留", "选完符号后返回"));
}

#[test]
fn every_name_the_built_in_layouts_say_has_words() {
    let names = ["qwerty", "symbols", "number", "nine", "stroke", "luan17", "grouped-bottom", "emoji", "emoticon"];
    for name in names.into_iter().chain(["emoji-search", "expanded-side", "expanded-bottom"]) {
        let text = built_in::layout(name).unwrap_or_else(|| panic!("{name}"));
        for (i, _) in text.match_indices("a11y=\"a11y_") {
            let word = text[i + 6..].split('"').next().unwrap();
            let asked = if word == "a11y_key_panel_lock" { "a11y_key_panel_lock_on" } else { word };
            assert!(a11y_words::word(asked, false).is_some(), "{name}: {word}");
        }
    }
}

#[test]
fn the_bar_shows_what_works_in_androids_order() {
    let works = |w: &[&str]| w.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    let keys = |b: &[BarButton]| b.iter().map(|b| b.key.clone()).collect::<Vec<_>>();
    let s = bar_slots(String::new(), works(&["hide", "emoji"]), 393, 44, false, false);
    assert!(s.more_only && s.menu);
    assert_eq!(keys(&s.pinned), ["emoji", "hide"]);
    let s = bar_slots(String::new(), works(&["hide", "emoji", "clipboard"]), 393, 44, false, false);
    assert_eq!((s.more_only, keys(&s.toolbar)), (false, works(&["clipboard", "more"])));
    let s = bar_slots("undo,|,hide,|,globe".into(), works(&["hide", "globe", "undo"]), 393, 44, true, false);
    assert_eq!((s.menu, keys(&s.left), keys(&s.toolbar)), (false, works(&["globe"]), works(&["undo", "more"])));
}

// @Uat("TB-392")
#[test]
fn a_button_goes_where_the_menu_says_and_is_refused_where_nothing_fits() {
    let names = ["undo", "redo", "clipboard", "globe", "emoji", "voice", "hide", "word_hint", "quick_input"];
    let works = names.map(String::from).to_vec();
    let moved = |stored: &str, key: &str, place: &str| {
        bar_moved(stored.into(), works.clone(), key.into(), place.into(), None, 393, 44, true, 0, false)
            .map(|m| m.stored)
    };
    let keys = |b: &[BarButton]| b.iter().map(|b| b.key.clone()).collect::<Vec<_>>().join(" ");
    assert!(bar_press_menu(String::new(), "globe".into()));
    let pinned = moved("", "globe", "left").unwrap();
    assert!(!bar_press_menu(pinned.clone(), "globe".into()), "its own long press: the list of input methods");
    // 9 slots of 44 in 393: ⋯'s, 🌐, 表情 语音 ⌄ (手写 is not here): four more fit, not five
    let two = moved(&pinned, "undo", "left").unwrap();
    let three = moved(&two, "redo", "right").unwrap();
    let full = moved(&moved(&three, "clipboard", "left").unwrap(), "quick_input", "right").unwrap();
    assert_eq!(moved(&full, "word_hint", "left"), None);
    let menu = bar_menu(full.clone(), works.clone(), "word_hint".into(), 393, 44, true, 0, false).unwrap();
    assert_eq!(menu.here.as_deref(), Some("panel"));
    let fits: Vec<&str> = menu.places.iter().filter(|p| p.fits).map(|p| p.place.as_str()).collect();
    assert_eq!(fits, ["panel", "hidden"]);
    let s = bar_slots(full, works.clone(), 393, 44, false, false);
    assert!(s.more_only && s.menu && !s.addresses, "the menu key is ⋯");
    let page = bar_page(three, works.clone(), 393, 44, true);
    assert_eq!((keys(&page.left), keys(&page.pinned)), ("globe undo".into(), "redo emoji voice hide".into()));
    assert_eq!((keys(&page.panel), keys(&page.hidden)), ("quick_input word_hint".into(), String::new()));
    let stepped = bar_stepped(String::new(), works.clone(), "undo".into(), true, 393, 44, true).unwrap();
    // past ← →, which this keyboard does not have
    assert!(stepped.stored.starts_with("redo,cursor_move,undo,") && stepped.displaced.is_empty());
    assert!(keys(&bar_page(stepped.stored, works, 393, 44, true).toolbar).starts_with("redo undo "));
    assert!(bar_swiped_across(-40.0, 5.0, 30.0) && !bar_swiped_across(10.0, 0.0, 30.0));
}

// @Uat("PR-05")
#[test]
fn a_passwords_bar_has_the_number_row_where_there_is_room() {
    let works = |w: &[&str]| w.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    let keys = |b: &[BarButton]| b.iter().map(|b| b.key.clone()).collect::<Vec<_>>();
    let s = bar_slots(String::new(), works(&["hide", "emoji", "clipboard"]), 393, 44, false, true);
    assert_eq!(keys(&s.toolbar), ["number_row", "clipboard", "more"]);
    let icon = &s.toolbar[0].icon;
    assert_eq!(icon, "number-row");
    // room for the menu key, which is ⋯, the sides' and one more
    let full = "|,undo,redo,emoji,hide,|,globe,clipboard,+quick_input";
    let all = works(&["undo", "redo", "emoji", "hide", "globe", "clipboard", "quick_input"]);
    let s = bar_slots(full.into(), all.clone(), 8 * 44, 44, false, true);
    assert_eq!((s.more_only, keys(&s.left)), (true, works(&["globe", "clipboard", "number_row"])));
    let s = bar_slots(full.into(), all, 7 * 44, 44, false, true);
    // else in ⋯'s panel, after the user's own there
    assert_eq!(
        (keys(&s.left), &keys(&s.panel)[..2]),
        (works(&["globe", "clipboard"]), &works(&["quick_input", "number_row"])[..])
    );
}

// @Uat("PR-05")
#[test]
fn the_number_row_covers_a_passwords_bar_till_put_away() {
    let fold = BarFold::new();
    fold.field_started(true);
    assert!(fold.open(false) && fold.offers_number_row() && !fold.number_row_shown());
    fold.ask_number_row(true);
    assert!(!fold.open(false) && fold.number_row_shown());
    fold.ask_number_row(false);
    assert!(fold.open(false) && !fold.number_row_shown());
    fold.layout_switched(true);
    assert!(!fold.open(false) && !fold.offers_number_row(), "the digits are on the keys");
    fold.layout_switched(false);
    fold.ask_number_row(true);
    fold.field_started(false);
    assert!(!fold.open(false) && !fold.number_row_shown() && !fold.offers_number_row());
}

#[test]
fn recent_picks_keep_to_the_habits_and_go_with_a_clear() {
    let kept = || RecentPicks { texts: vec!["😀".into(), "🎉".into()], times: vec![10, 20] };
    assert_eq!(recent_shown(kept(), 21, true), ["🎉", "😀"]);
    assert!(recent_shown(kept(), 21, false).is_empty());
    assert!(recent_used(kept(), 21, "👍".into(), 30, false).is_none());
    assert_eq!(recent_used(kept(), 2, "👍".into(), 30, true).unwrap().texts, ["🎉", "👍"]);
    assert_eq!(recent_cleared(kept(), 15).texts, ["😀"]);
    assert!(recent_cleared(kept(), 0).texts.is_empty());
}

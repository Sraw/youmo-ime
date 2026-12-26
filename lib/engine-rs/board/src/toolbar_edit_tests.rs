// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Where buttons are put and what is stored of it.

use super::*;

const ALL: fn(Button) -> bool = |_| true;

/// 0.7.3's list with 快速输入 pinned, 主题 on the toolbar, 语音 taken off.
const ARRANGED_073: &str = "undo,-redo,cursor_move,clipboard,theme,-voice,-trad_simp,-full_width,-punctuation,-floating,\
-one_handed,-habits,-clear_recent,-input_method_settings,-keyboard,-word_hint,-cursor_left,-cursor_right,\
-key_sound,-vibration,|,quick_input,emoji,handwriting,hide";

fn room(slots: i32) -> Room {
    Room { row_px: slots * 100, preferred_px: 100, menu: true, reserved: 0, digits: false }
}

fn keys(buttons: &[Button]) -> Vec<&'static str> {
    buttons.iter().map(|b| b.key()).collect()
}

fn put(raw: &str, button: Button, to: Place, at: Option<usize>, slots: i32) -> Moved {
    ToolbarConfig::parse(raw).moved(button, to, at, room(slots), ALL).unwrap()
}

fn open(config: &ToolbarConfig, slots: i32) -> Vec<&'static str> {
    keys(&config.page(room(slots), ALL).slots.toolbar)
}

// @Uat("TB-390")
#[test]
fn a_bar_never_arranged_has_the_panel_it_always_had_and_the_rest_hidden() {
    let page = ToolbarConfig::parse("").page(room(10), ALL);
    assert_eq!(keys(&page.slots.toolbar), ["undo", "redo", "cursor_move", "clipboard", "more"]);
    assert_eq!(keys(&page.slots.overflow), ["globe"]);
    let panel = "theme input_method_settings key_settings keyboard one_handed floating voice_board habits clear_recent trad_simp \
                 punctuation full_width";
    assert_eq!(keys(&page.layout.panel), panel.split_whitespace().collect::<Vec<_>>());
    let hidden = ["quick_input", "word_hint", "cursor_left", "cursor_right", "key_sound", "vibration"];
    assert_eq!(keys(&page.hidden), hidden);
}

// @Uat("TB-390")
#[test]
fn a_list_of_0_7_3_keeps_its_bar_and_what_it_took_off_is_hidden_unless_the_panel_had_it() {
    let c = ToolbarConfig::parse(ARRANGED_073);
    let page = c.page(room(12), ALL);
    assert_eq!(keys(&page.slots.toolbar), ["undo", "cursor_move", "clipboard", "theme", "globe", "more"]);
    assert_eq!(keys(&page.layout.pinned), ["quick_input", "emoji", "handwriting", "hide"]);
    for b in [Button::Redo, Button::Voice, Button::WordHint, Button::CursorLeft, Button::KeySound] {
        assert_eq!(c.place(b), Place::Hidden, "{b:?}");
    }
    for b in [Button::Floating, Button::Habits, Button::TradSimp, Button::KeySettings] {
        assert_eq!(c.place(b), Place::Panel, "{b:?}");
    }
    assert!(!page.layout.panel.contains(&Button::Theme), "on the page each is once");
    assert!(!c.serialize().contains(['+', '!']), "nothing said that the user did not choose");
}

// @Uat("TB-392")
#[test]
fn till_the_user_moves_one_the_panel_repeats_its_own_that_are_on_the_bar() {
    let own = "theme input_method_settings key_settings keyboard one_handed floating voice_board habits clear_recent trad_simp \
               punctuation full_width";
    let panel = |c: &ToolbarConfig, slots: i32| {
        let layout = c.layout(&Situation::everything(true));
        keys(&layout.slots(slots * 100, 100, 0).panel).join(" ")
    };
    let c = ToolbarConfig::parse("undo,redo,floating,cursor_move,globe,habits,|,theme,hide,|,keyboard");
    // 🌐 and 习惯 have no slot: 习惯 is where it always was
    assert_eq!(panel(&c, 9), format!("globe {own}"));
    assert_eq!(panel(&ToolbarConfig::parse(ARRANGED_073), 20), own);
    let moved = c.moved(Button::Undo, Place::Left, None, room(12), ALL).unwrap().config;
    let one = "input_method_settings key_settings one_handed voice_board clear_recent trad_simp punctuation full_width";
    assert_eq!(panel(&moved, 20), one, "the first change gives each one home, though it moved none of these");
    let stored = moved.serialize();
    assert!(stored.ends_with(",keyboard,undo,+"), "{stored}");
    assert_eq!(ToolbarConfig::parse(&stored), moved);
    read_073(&stored);
}

// @Uat("TB-392")
#[test]
fn a_panel_may_have_some_of_its_own_first_and_repeat_only_some() {
    const OWN: &Own = &Own {
        buttons: &[Button::QuickPhrase, Button::Keyboard, Button::Habits],
        repeated: &[Button::Habits],
        first: 1,
    };
    let panel = |raw: &str| {
        let layout = ToolbarConfig::parse_for(raw, OWN).layout(&Situation::everything(true));
        keys(&layout.slots(500, 100, 0).panel).join(" ")
    };
    assert_eq!(panel("undo,redo,keyboard,-globe,|,hide,habits"), "quick_input redo keyboard habits");
    assert_eq!(panel("undo,redo,quick_input,-globe,|,hide,keyboard"), "redo quick_input habits");
    assert_eq!(panel("undo,redo,-globe,|,hide,habits,+"), "quick_input redo keyboard");
}

// what 0.7.3 reads: names after `-` or bare, any other token skipped
fn read_073(raw: &str) -> Vec<(String, bool)> {
    let known = |b: &&Button| ![Button::Globe, Button::KeySettings, Button::VoiceBoard, Button::More].contains(b);
    let mut missing: Vec<&str> = Button::settable().collect::<Vec<_>>().iter().filter(known).map(|b| b.key()).collect();
    let mut out = vec![];
    for token in raw.split(',') {
        let name = token.strip_prefix('-').unwrap_or(token);
        if let Some(i) = missing.iter().position(|b| *b == name) {
            out.push((missing.remove(i).to_owned(), !token.starts_with('-')));
        }
    }
    assert!(missing.is_empty(), "{missing:?} not in {raw}");
    out
}

// @Uat("TB-391")
#[test]
fn a_hidden_one_and_one_put_in_the_panel_are_off_the_bar_for_an_older_version_and_stay_for_this() {
    let mut c = ToolbarConfig::parse(ARRANGED_073);
    for (button, to) in [
        (Button::Floating, Place::Hidden),
        (Button::CursorLeft, Place::Panel),
        (Button::Clipboard, Place::Panel),
        (Button::Theme, Place::Hidden),
    ] {
        c = c.moved(button, to, None, room(10), ALL).unwrap().config;
        assert_eq!(c.place(button), to);
    }
    let stored = c.serialize();
    assert!(stored.ends_with(",hide,+,++,+cursor_left,+clipboard,!floating,!theme"), "{stored}");
    assert_eq!(ToolbarConfig::parse(&stored), c);
    let old = read_073(&stored);
    let was = read_073(ARRANGED_073);
    for (name, shown) in &old {
        let off = ["floating", "cursor_left", "clipboard", "theme"].contains(&name.as_str());
        assert_eq!(*shown, !off && was.contains(&(name.clone(), true)), "{name}");
    }
    let panel = keys(&c.page(room(10), ALL).layout.panel);
    assert_eq!(panel[panel.len() - 2..], ["cursor_left", "clipboard"], "the newest last");
    assert!(!panel.contains(&"floating") && !panel.contains(&"theme"));

    // 0.7.3 writes back what it read: the two are off the bar still, each where 0.7.3 itself had it
    let names: Vec<String> = old.iter().map(|(n, on)| if *on { n.clone() } else { format!("-{n}") }).collect();
    let back = ToolbarConfig::parse(&names.join(","));
    assert_eq!((back.place(Button::Theme), back.place(Button::Clipboard)), (Place::Panel, Place::Hidden));
}

// @Uat("TB-391")
#[test]
fn a_newer_versions_names_are_written_back() {
    let raw = "undo,later,|,hide,-other,|,globe,+third,!other,+undo,!more,!theme,+theme";
    let c = ToolbarConfig::parse(raw);
    let stored = c.serialize();
    let parts: Vec<&str> = stored.split(",|,").collect();
    assert!(parts[0].starts_with("undo,") && parts[0].ends_with(",later"), "{stored}");
    assert_eq!(parts[1], "hide,-other");
    assert_eq!(parts[2], "globe,+third,!other,+,+theme", "a shown one's mark and ⋯'s dropped, one mark a button");
    let moved = c.moved(Button::Undo, Place::Left, None, room(10), ALL).unwrap().config.serialize();
    for name in ["later", "-other", "+third", "!other"] {
        assert!(moved.split(',').any(|t| t == name), "{name}: {moved}");
    }
}

// @Uat("TB-392")
#[test]
fn one_dropped_on_the_toolbar_takes_that_slot_and_the_last_goes_to_the_panels_front() {
    // ten slots: the arrow, four at the right and ⋯ leave four
    let m = put("", Button::Floating, Place::Toolbar, Some(2), 10);
    assert_eq!(open(&m.config, 10), ["undo", "redo", "floating", "cursor_move", "more"]);
    assert_eq!(m.displaced, [Button::Clipboard]);
    let page = m.config.page(room(10), ALL);
    assert_eq!(keys(&page.slots.overflow), ["clipboard", "globe"]);
    assert!(put("", Button::Floating, Place::Toolbar, Some(2), 14).displaced.is_empty(), "a wider bar has them all");
}

// @Uat("TB-392")
#[test]
fn chosen_from_the_menu_a_full_toolbar_shows_it_in_its_last_slot() {
    let m = put("", Button::Theme, Place::Toolbar, None, 10);
    assert_eq!(open(&m.config, 10), ["undo", "redo", "cursor_move", "theme", "more"]);
    assert_eq!(m.displaced, [Button::Clipboard]);
    // the one with no slot, there already as the list has it
    let globe = put("", Button::Globe, Place::Toolbar, None, 10);
    assert_eq!(open(&globe.config, 10), ["undo", "redo", "cursor_move", "globe", "more"]);
    // room to spare: after the last
    let wide = put("", Button::Theme, Place::Toolbar, None, 14);
    assert_eq!(open(&wide.config, 14), ["undo", "redo", "cursor_move", "clipboard", "globe", "theme", "more"]);
    // a pet's slots are none of the toolbar's
    let pet = Room { reserved: 1, ..room(10) };
    let m = ToolbarConfig::parse("").moved(Button::Theme, Place::Toolbar, None, pet, ALL).unwrap();
    let toolbar: Vec<_> = m.config.toolbar.iter().filter(|i| i.shown).map(|i| i.button.key()).collect();
    assert_eq!(toolbar[..4], ["undo", "redo", "theme", "cursor_move"]);
}

// @Uat("TB-392")
#[test]
fn a_pin_takes_a_slot_of_the_toolbars_and_says_whose() {
    let m = put("", Button::Globe, Place::Left, None, 10);
    assert_eq!(keys(&m.config.page(room(10), ALL).layout.left), ["globe"]);
    assert_eq!(m.displaced, [Button::Clipboard]);
    let m = put("undo,redo,|,emoji,hide,|,globe", Button::Undo, Place::Right, Some(1), 10);
    assert_eq!(keys(&m.config.page(room(10), ALL).layout.pinned), ["emoji", "undo", "hide"]);
    assert!(m.displaced.is_empty());
}

// @Uat("TB-392")
#[test]
fn the_two_sides_may_take_every_slot_and_one_more_is_refused() {
    // 10 slots, the four at the right and ⋯'s: five more fit
    let five = [Button::Undo, Button::Redo, Button::Globe, Button::Clipboard, Button::Theme];
    let mut c = ToolbarConfig::parse("");
    for b in five {
        assert!(c.menu(b, room(10), ALL).unwrap().places[..2].iter().all(|(_, fits)| *fits), "{b:?}");
        c = c.moved(b, Place::Left, None, room(10), ALL).unwrap().config;
    }
    let page = c.page(room(10), ALL);
    assert_eq!((page.layout.left.len(), page.layout.pinned.len(), page.slots.count), (5, 4, 10));
    assert!(page.slots.menu && page.slots.more_only, "no middle: the menu key is ⋯");
    assert_eq!(keys(&page.slots.toolbar), ["more"]);
    let full =
        |c: &ToolbarConfig, b| c.menu(b, room(10), ALL).unwrap().places.iter().map(|(_, f)| *f).collect::<Vec<_>>();
    assert_eq!(full(&c, Button::Habits), [false, false, false, true, true]);
    assert_eq!(c.moved(Button::Habits, Place::Left, Some(0), room(10), ALL), None);
    assert!(c.moved(Button::Undo, Place::Right, None, room(10), ALL).is_some(), "across: no more pinned");
    // ⋯ hidden, its slot is free, and no other has one to open: the freed one stays empty till a pin takes it
    let hidden = c.moved(Button::More, Place::Hidden, None, room(10), ALL).unwrap().config;
    let page = hidden.page(room(10), ALL);
    assert!(!page.slots.menu && page.slots.more_only && page.slots.toolbar.is_empty(), "no arrow, and none comes back");
    let all = hidden.moved(Button::Habits, Place::Left, None, room(10), ALL).unwrap().config;
    assert_eq!(all.page(room(10), ALL).slots.count, 10);
    assert_eq!(full(&all, Button::Floating), [false, false, false, true, true]);
    assert_eq!(full(&all, Button::More), [false, false, false, true], "nor has ⋯ a slot to come back to");
}

// @Uat("TB-392")
#[test]
fn a_pin_that_takes_the_last_slots_says_whom_it_sends_to_the_panel() {
    // 7 slots: the arrow, undo, ⋯ and the four
    let stored = "undo,|,emoji,handwriting,voice,hide";
    assert_eq!(keys(&ToolbarConfig::parse(stored).page(room(7), ALL).slots.toolbar), ["undo", "more"]);
    let m = put(stored, Button::Globe, Place::Left, None, 7);
    assert_eq!(keys(&m.displaced), ["undo"]);
    let page = m.config.page(room(7), ALL);
    assert_eq!((keys(&page.slots.toolbar), keys(&page.slots.overflow)), (vec!["more"], vec!["undo"]));
    assert!(page.slots.more_only);
}

// @Uat("TB-392")
#[test]
fn a_bar_never_arranged_in_0_8_0_keeps_two_slots_to_open_and_the_first_move_frees_them() {
    let eight = "undo,redo,cursor_move,|,emoji,handwriting,voice,hide,theme,floating,habits,clipboard";
    let six = "undo,redo,cursor_move,clipboard,|,emoji,handwriting,voice,hide,theme,floating";
    for (raw, slots, count) in [(eight, 10, 11), (six, 8, 9), (six, 12, 12), ("", 7, 7), ("", 6, 7)] {
        let page = ToolbarConfig::parse(raw).page(room(slots), ALL);
        let shown = keys(&page.slots.toolbar);
        assert_eq!(page.slots.count, count, "{raw} on {slots}");
        assert!(page.slots.menu && !page.slots.more_only && page.slots.addresses, "{raw} on {slots}");
        assert_eq!((shown[0], *shown.last().unwrap()), ("undo", "more"), "{raw} on {slots}");
        let layout = ToolbarConfig::parse(raw).layout(&Situation::everything(true));
        assert_eq!(layout.slots(slots * 100, 100, 0).count, count, "the keyboard's as the page's");
    }
    // one shut away and back again is the same bar, arranged: the pinned may have every slot now
    let c = ToolbarConfig::parse(eight).moved(Button::Voice, Place::Hidden, None, room(10), ALL).unwrap().config;
    assert_eq!(c.page(room(10), ALL).slots.count, 10);
    let back = c.moved(Button::Voice, Place::Right, None, room(10), ALL).unwrap();
    assert_eq!(keys(&back.displaced), ["undo"]);
    let page = back.config.page(room(10), ALL);
    assert!(page.slots.count == 10 && page.slots.more_only);
}

// @Uat("TB-392")
#[test]
fn a_move_is_refused_for_narrower_slots_than_are_drawn_and_only_a_side_that_gains_one_takes_the_middle() {
    let eight = "undo,redo,cursor_move,|,emoji,handwriting,voice,hide,theme,floating,habits,clipboard";
    let c = ToolbarConfig::parse(eight);
    // 11 slots: the arrow's, 撤销's and ⋯'s before the eight
    let menu = c.menu(Button::Globe, room(10), ALL).unwrap();
    assert!(menu.places.iter().all(|(_, fits)| *fits) && !menu.two_free, "{menu:?}");
    let over = c.moved(Button::Globe, Place::Toolbar, Some(0), room(10), ALL).unwrap();
    assert_eq!(keys(&over.displaced), ["undo"]);
    let page = over.config.page(room(10), ALL);
    assert_eq!((page.slots.count, keys(&page.slots.toolbar)), (11, vec!["globe", "more"]));
    let stored = over.config.serialize();
    assert_eq!(ToolbarConfig::parse(&stored).page(room(10), ALL), page, "{stored}");
    let right = over.config.moved(Button::Emoji, Place::Right, Some(2), room(10), ALL).unwrap().config;
    let left = right.moved(Button::Emoji, Place::Left, None, room(10), ALL).unwrap().config;
    assert_eq!(left.page(room(10), ALL).slots.count, 11, "none gained, the middle kept");
    // nine: 12 slots, two of them free
    let c = ToolbarConfig::parse(&format!("{eight},globe"));
    assert_eq!(c.page(room(10), ALL).slots.count, 12);
    let full = c.moved(Button::Undo, Place::Left, None, room(10), ALL).unwrap().config;
    let page = full.page(room(10), ALL);
    assert!(page.slots.count == 11 && page.slots.more_only, "no narrower than it was");
    assert!(full.moved(Button::Redo, Place::Left, None, room(10), ALL).is_none());
    // a floating one of seven slots, five pinned: two to open
    let five = ToolbarConfig::parse("undo,|,emoji,handwriting,voice,hide,theme");
    assert!(five.moved(Button::Clipboard, Place::Toolbar, None, room(7), ALL).is_some());
}

// @Uat("TB-392")
#[test]
fn a_pet_takes_the_toolbars_slots_of_a_bar_never_arranged_and_narrows_none() {
    let layout = ToolbarConfig::parse("").layout(&Situation::everything(true));
    for (slots, reserved, shown) in [(10, 2, 3), (10, 4, 1), (7, 3, 1)] {
        let s = layout.slots(slots * 100, 100, reserved);
        assert_eq!((s.count, s.toolbar.len()), (slots, shown), "{slots} with {reserved}");
        assert_eq!(s.toolbar.last(), Some(&Button::More));
    }
}

// @Uat("TB-392")
#[test]
fn a_slot_in_view_too_few_for_the_opened_bar_is_not_said_to_be_full() {
    // 10 slots, eight pinned and ⋯ in the arrow's place: one free
    let mut c = ToolbarConfig::parse("");
    for b in [Button::Undo, Button::Redo, Button::Globe, Button::Clipboard] {
        c = c.moved(b, Place::Left, None, room(10), ALL).unwrap().config;
    }
    let fits = |m: &Menu| m.places.iter().map(|(_, fits)| *fits).collect::<Vec<_>>();
    let menu = c.menu(Button::Habits, room(10), ALL).unwrap();
    assert_eq!((fits(&menu), menu.two_free), (vec![true, true, false, true, true], true));
    let two = c.moved(Button::Undo, Place::Panel, None, room(10), ALL).unwrap().config;
    let menu = two.menu(Button::Habits, room(10), ALL).unwrap();
    assert!(fits(&menu)[2] && !menu.two_free, "with two free it opens");
    // with the arrow taken off one is enough
    let full = c.moved(Button::Habits, Place::Left, None, room(10), ALL).unwrap().config;
    let swiped = Room { menu: false, ..room(10) };
    let menu = full.menu(Button::Theme, swiped, ALL).unwrap();
    assert_eq!((fits(&menu), menu.two_free), (vec![false, false, false, true, true], false));
    let hidden = full.moved(Button::More, Place::Hidden, None, room(10), ALL).unwrap().config;
    let hidden = hidden.moved(Button::Theme, Place::Left, None, room(10), ALL).unwrap().config;
    assert!(!hidden.menu(Button::More, room(10), ALL).unwrap().two_free, "⋯ takes the arrow's place itself");
}

// @Uat("PR-05")
#[test]
fn a_passwords_digits_are_on_a_full_bar_wherever_a_slot_is_free_else_in_the_panel() {
    // 10 slots: nine pinned, 语音 not in a password field
    let nine = "undo,|,emoji,handwriting,voice,hide,theme,|,redo,clipboard,floating,habits";
    let on = |raw: &str, voice: bool, reserved: i32| {
        let c = ToolbarConfig::parse(raw);
        c.layout(&Situation { number_row: true, voice, ..Situation::everything(true) }).slots(1000, 100, reserved)
    };
    let s = on(&format!("{nine},+"), false, 0);
    assert!(s.digits && s.menu && s.more_only, "straight on the bar, ⋯ first");
    assert_eq!((keys(&s.toolbar), keys(&s.overflow)), (vec!["more"], vec!["undo", "globe"]));
    let s = on(&format!("{nine},+"), true, 0);
    assert!(!s.digits && s.more_only && s.panel.contains(&Button::NumberRow), "no slot: in ⋯'s panel");
    let hidden = nine.replace("undo,|", "undo,-more,|") + ",quick_input";
    let s = on(&format!("{hidden},+,!more"), false, 0);
    assert!(s.digits && !s.menu && s.more_only && s.toolbar.is_empty(), "ten pinned and ⋯ hidden");
    let c = ToolbarConfig::parse("undo,|,emoji,hide,theme,|,redo,clipboard,floating,habits,globe,quick_input,+");
    let s = c.layout(&Situation { number_row: true, ..Situation::everything(false) }).slots(1000, 100, 0);
    assert!(
        !s.digits && !s.more_only && keys(&s.toolbar) == ["more"],
        "the arrow taken off, the slot is the open bar's"
    );
    let s = on("undo,redo,|,emoji,hide,+", false, 0);
    assert!(!s.digits && keys(&s.toolbar)[0] == "number_row", "room to open: the opened toolbar's first");
    assert!(!on(nine, false, 0).digits, "never arranged: always two to open");
}

// @Uat("PR-05")
#[test]
fn a_passwords_digits_take_one_of_the_toolbars_slots_and_make_none_narrower() {
    let c = ToolbarConfig::parse("undo,redo,cursor_move,|,emoji,handwriting,voice,hide,+");
    let password = Room { digits: true, ..room(9) };
    assert_eq!(c.page(password, ALL).slots.count, c.page(room(9), ALL).slots.count);
    // 9 slots: the arrow, four, 数字行, two and ⋯
    let m = c.moved(Button::Theme, Place::Toolbar, None, password, ALL).unwrap();
    assert_eq!(keys(&m.displaced), ["redo"]);
    let steps = |b: Button| c.menu(b, password, ALL).unwrap().steps;
    assert_eq!((steps(Button::Undo), steps(Button::Redo)), ([false, true], [true, true]), "not past 数字行");
    let full = "undo,|,emoji,handwriting,hide,theme,|,redo,clipboard,floating,habits,globe,+";
    let full = ToolbarConfig::parse(full);
    assert_eq!(full.moved(Button::Undo, Place::Toolbar, None, Room { digits: true, ..room(10) }, ALL), None);
}

// @Uat("TB-392", "TB-395")
#[test]
fn on_a_bar_of_any_width_no_pinned_button_goes_and_none_is_there_twice() {
    let lists = [
        "undo,redo,cursor_move,clipboard,|,emoji,handwriting,voice,hide",
        "undo,redo,|,emoji,handwriting,voice,hide,|,globe,theme,clipboard,habits,cursor_move",
        "undo,-more,|,emoji,handwriting,voice,hide,|,globe,theme,clipboard,habits,cursor_move,redo,+,!more",
        "undo,redo,|,emoji,more,hide,|,globe",
        "-more,|,|,+,!more",
    ];
    for (stored, slots, reserved, menu) in lists
        .iter()
        .flat_map(|l| (5..=18).map(move |n| (l, n)))
        .flat_map(|(l, n)| (0..3).flat_map(move |r| [true, false].map(|menu| (*l, n, r, menu))))
    {
        let c = ToolbarConfig::parse(stored);
        let row = Room { menu, reserved, ..room(slots) };
        let p = c.page(row, ALL);
        let said = format!("{stored} on {slots}, {reserved} a pet's, menu {menu}");
        let mut all =
            [&p.layout.left, &p.slots.toolbar, &p.layout.pinned, &p.slots.overflow, &p.layout.panel, &p.hidden]
                .map(|l| l.clone())
                .concat();
        let n = all.len();
        all.sort_by_key(|b| b.key());
        all.dedup();
        assert_eq!((n, n), (all.len(), Button::settable().count()), "{said}");
        // ⋯ as the menu key shares its slot
        let toolbar = if p.slots.menu && p.slots.more_only { 0 } else { p.slots.toolbar.len() };
        let used = p.layout.left.len() + p.layout.pinned.len() + toolbar + usize::from(p.slots.menu);
        // never arranged, the bar of 0.7.3: ⋯ stays where a pet takes its slot too
        let over = i32::from(!p.layout.arranged && menu && p.slots.toolbar == [Button::More]);
        assert!(used as i32 + reserved <= p.slots.count + over, "{said}: {used} of {}", p.slots.count);
        let sides = p.layout.left.len() + p.layout.pinned.len();
        let two = if p.layout.arranged { 0 } else { sides + usize::from(menu) + 2 };
        assert!(
            p.slots.count <= slots.max(7).max(two as i32).max(used as i32 + reserved),
            "{said}: narrower only for need"
        );
        assert_eq!(c.place(Button::More) == Place::Toolbar, p.slots.toolbar.contains(&Button::More), "{said}");
        assert!(p.slots.menu || !menu || p.slots.toolbar.is_empty(), "{said}: no way to open");
    }
}

// @Uat("TB-393")
#[test]
fn the_menu_ticks_where_it_is_and_steps_to_the_ends() {
    let c = ToolbarConfig::parse("");
    let menu = |b| c.menu(b, room(10), ALL).unwrap();
    assert_eq!((menu(Button::Clipboard).here, menu(Button::Clipboard).steps), (Some(Place::Toolbar), [true, true]));
    assert_eq!((menu(Button::Undo).here, menu(Button::Undo).steps), (Some(Place::Toolbar), [false, true]));
    assert_eq!((menu(Button::Theme).here, menu(Button::Theme).steps), (Some(Place::Panel), [false, false]));
    assert_eq!(menu(Button::Vibration).here, Some(Place::Hidden));
    assert_eq!((menu(Button::Globe).here, menu(Button::Globe).steps), (None, [false, false]), "no slot here");
    assert_eq!(menu(Button::Emoji).here, Some(Place::Right));
    assert_eq!(c.menu(Button::NumberRow, room(10), ALL), None);
    let left = c.stepped(Button::Clipboard, false, room(10), ALL).unwrap();
    assert_eq!(open(&left.config, 10), ["undo", "redo", "clipboard", "cursor_move", "more"]);
    assert!(left.displaced.is_empty());
    let right = c.stepped(Button::Emoji, true, room(10), ALL).unwrap().config;
    assert_eq!(keys(&right.page(room(10), ALL).layout.pinned), ["handwriting", "emoji", "voice", "hide"]);
}

// @Uat("TB-393")
#[test]
fn hidden_and_back_again() {
    let away = put("", Button::Theme, Place::Hidden, None, 10).config;
    let page = away.page(room(10), ALL);
    assert!(page.hidden.contains(&Button::Theme) && !page.layout.panel.contains(&Button::Theme));
    let back = away.moved(Button::Theme, Place::Panel, None, room(10), ALL).unwrap().config;
    assert_eq!(back.page(room(10), ALL).layout.panel[0], Button::Theme, "the panel's own in its old place");
    let shown = away.moved(Button::Theme, Place::Right, None, room(10), ALL).unwrap().config;
    assert!(!shown.serialize().contains("!theme"));
}

// @Uat("TB-393")
#[test]
fn one_a_platform_has_in_its_panel_is_there_only_on_it() {
    const OWN: &Own = &Own { buttons: &[Button::QuickPhrase, Button::Theme], repeated: &[], first: 0 };
    let theirs = ToolbarConfig::parse_for("undo,-quick_input,|,hide", OWN);
    assert_eq!(keys(&theirs.page(room(10), ALL).layout.panel), ["quick_input", "theme"]);
    assert_eq!(ToolbarConfig::parse(&theirs.serialize()).place(Button::QuickPhrase), Place::Hidden);
    let away = theirs.moved(Button::QuickPhrase, Place::Hidden, None, room(10), ALL).unwrap().config;
    let chosen = away.moved(Button::QuickPhrase, Place::Panel, None, room(10), ALL).unwrap().config;
    assert_eq!(ToolbarConfig::parse(&chosen.serialize()).place(Button::QuickPhrase), Place::Panel, "chosen: anywhere");
    // one this keyboard has not: on no line of its page, its place kept in the list
    let has = |b: Button| b != Button::Undo;
    assert!(!open(&ToolbarConfig::parse("undo,redo,|,hide").only(has), 10).contains(&"undo"));
    let m = ToolbarConfig::parse("undo,redo,|,hide").moved(Button::Theme, Place::Toolbar, Some(0), room(10), has);
    assert!(m.unwrap().config.serialize().starts_with("undo,theme,redo,"));
}

// @Uat("TB-390")
#[test]
fn a_held_button_goes_to_the_slot_under_the_finger_or_to_the_nearer_side() {
    let at = |raw: &str, button, open, slot: f32| {
        ToolbarConfig::parse(raw).held_over(button, open, false, slot / 10.0, room(10), ALL)
    };
    for (slot, to) in [(0.2, 0), (1.5, 0), (3.5, 2), (5.5, 4), (9.9, 5)] {
        assert_eq!(at("", Button::Theme, true, slot), (Place::Toolbar, to), "{slot}");
    }
    assert_eq!(at("", Button::Undo, true, 1.5), (Place::Toolbar, 0), "its own slot");
    let pins = [(1.2, Place::Left, 0), (3.4, Place::Left, 0), (3.6, Place::Right, 0), (6.4, Place::Right, 0)];
    for (slot, place, to) in pins.into_iter().chain([(6.6, Place::Right, 1), (9.9, Place::Right, 4)]) {
        assert_eq!(at("", Button::Theme, false, slot), (place, to), "{slot}");
    }
    let left = "undo,|,hide,|,globe,theme";
    assert_eq!(at(left, Button::Undo, false, 1.4), (Place::Left, 0));
    assert_eq!(at(left, Button::Undo, false, 1.6), (Place::Left, 1));
    assert_eq!(at(left, Button::Undo, false, 4.0), (Place::Left, 2));
}

// @Uat("TB-390")
#[test]
fn let_go_on_its_own_slot_nothing_changes() {
    for (raw, button, place, at) in [
        ("", Button::Redo, Place::Toolbar, 1),
        ("", Button::Emoji, Place::Right, 0),
        ("undo,-redo,-theme,clipboard,|,hide,|,globe", Button::Clipboard, Place::Toolbar, 1),
    ] {
        let m = put(raw, button, place, Some(at), 10);
        assert_eq!((m.config == ToolbarConfig::parse(raw), m.stored(raw).as_str()), (true, raw));
        assert!(m.displaced.is_empty());
        assert_ne!(put(raw, button, Place::Left, None, 10).stored(raw), raw);
    }
    let m = put("", Button::Theme, Place::Panel, None, 10);
    assert_eq!(m.stored(""), "", "in the panel already: no first change");
}

const TOOLBAR_OF_FIVE: [&str; 5] = ["undo", "redo", "cursor_move", "clipboard", "more"];

// @Uat("TB-394")
#[test]
fn more_goes_to_either_side_or_away_and_leaves_its_slot() {
    let c = ToolbarConfig::parse("");
    let menu = c.menu(Button::More, room(12), ALL).unwrap();
    assert_eq!(menu.here, Some(Place::Toolbar));
    let places: Vec<Place> = menu.places.iter().map(|(p, _)| *p).collect();
    assert_eq!(places, [Place::Left, Place::Right, Place::Toolbar, Place::Hidden], "not its own panel");
    assert_eq!(put("", Button::More, Place::Panel, None, 10).stored(""), "");
    for (to, seen) in [(Place::Left, "left"), (Place::Right, "right"), (Place::Hidden, "hidden")] {
        let m = put("", Button::More, to, None, 10);
        assert!(m.displaced.is_empty(), "{seen}");
        let page = m.config.page(room(10), ALL);
        let at = [&page.layout.left, &page.layout.pinned, &page.hidden].map(|l| l.contains(&Button::More));
        assert_eq!(at, [to == Place::Left, to == Place::Right, to == Place::Hidden], "{seen}");
        let one_more = if to == Place::Hidden {
            vec!["undo", "redo", "cursor_move", "clipboard", "globe"]
        } else {
            TOOLBAR_OF_FIVE[..4].to_vec()
        };
        assert_eq!(keys(&page.slots.toolbar), one_more, "{seen}");
        assert!(!page.layout.panel.contains(&Button::More) && !page.slots.panel.contains(&Button::More), "{seen}");
        let stored = m.stored("");
        assert_eq!(ToolbarConfig::parse(&stored), m.config, "{stored}");
        assert_eq!(ToolbarConfig::parse(&stored).menu(Button::More, room(12), ALL).unwrap().here, Some(to), "{seen}");
        let back = m.config.moved(Button::More, Place::Toolbar, None, room(10), ALL).unwrap();
        assert_eq!(open(&back.config, 10), TOOLBAR_OF_FIVE, "{seen}: the last slot");
    }
}

// @Uat("TB-394")
#[test]
fn more_steps_and_is_dropped_among_the_others() {
    let c = ToolbarConfig::parse("undo,redo,-cursor_move,-clipboard,-globe,|,hide");
    assert_eq!(open(&c, 10), ["undo", "redo", "more"]);
    let menu = |c: &ToolbarConfig, b| c.menu(b, room(10), ALL).unwrap().steps;
    assert_eq!((menu(&c, Button::More), menu(&c, Button::Redo)), ([true, false], [true, true]));
    let left = c.stepped(Button::More, false, room(10), ALL).unwrap().config;
    assert_eq!(open(&left, 10), ["undo", "more", "redo"]);
    let past = c.stepped(Button::Redo, true, room(10), ALL).unwrap().config;
    assert_eq!(open(&past, 10), ["undo", "more", "redo"], "another steps past it");
    // slots: the arrow, undo, redo, ⋯, five free, ⌄
    let over = |b, x: f32| c.held_over(b, true, false, x / 10.0, room(10), ALL);
    let drop = |b, x: f32| {
        let (place, at) = over(b, x);
        open(&c.moved(b, place, Some(at), room(10), ALL).unwrap().config, 10)
    };
    assert_eq!(drop(Button::Theme, 3.5), ["undo", "redo", "theme", "more"], "over it: before it");
    assert_eq!(drop(Button::Theme, 6.5), ["undo", "redo", "more", "theme"], "past it");
    assert_eq!(drop(Button::More, 1.5), ["more", "undo", "redo"]);
    assert_eq!(
        left.held_over(Button::More, true, false, 0.95, room(10), ALL),
        (Place::Toolbar, 2),
        "itself not counted"
    );
    let same = put("undo,redo,-cursor_move,-clipboard,-globe,|,hide", Button::More, Place::Toolbar, Some(2), 10);
    assert_eq!(same.stored("as it was"), same.config.serialize());
    assert_eq!(same.config, c, "let go where it was");
}

// @Uat("TB-394")
#[test]
fn more_past_the_last_slot_takes_it() {
    assert_eq!(open(&ToolbarConfig::parse(""), 10), TOOLBAR_OF_FIVE, "as before, 🌐 without");
    let theme = |raw: &str, at, slots| open(&put(raw, Button::Theme, Place::Toolbar, at, slots).config, slots);
    assert_eq!(theme("", None, 10), ["undo", "redo", "cursor_move", "theme", "more"]);
    assert_eq!(theme("", Some(5), 10), ["undo", "redo", "cursor_move", "theme", "more"], "past it there is no slot");
    let five = "undo,redo,cursor_move,clipboard,more,-globe,|,emoji,handwriting,voice,hide";
    assert_eq!(theme(five, None, 10), ["undo", "redo", "cursor_move", "theme", "more"]);
    assert_eq!(put(five, Button::Theme, Place::Toolbar, None, 10).displaced, [Button::Clipboard], "never ⋯");
    let last = "undo,redo,cursor_move,clipboard,globe,theme,more,|,emoji,handwriting,voice,hide";
    let page = ToolbarConfig::parse(last).page(room(10), ALL);
    assert_eq!(keys(&page.slots.toolbar), TOOLBAR_OF_FIVE);
    assert_eq!(keys(&page.slots.overflow), ["globe", "theme"]);
    assert_eq!(open(&ToolbarConfig::parse(last), 12).last(), Some(&"more"), "a wider bar has them all");
    // the last that shows steps past ⋯, shown before its place in the list
    let past = ToolbarConfig::parse(last).stepped(Button::CursorMove, true, room(9), ALL).unwrap().config;
    assert_eq!(open(&past, 9), ["undo", "redo", "more", "cursor_move"]);
    let left = ToolbarConfig::parse(last).stepped(Button::More, false, room(10), ALL).unwrap().config;
    assert_eq!(open(&left, 10), ["undo", "redo", "cursor_move", "more", "clipboard"]);
}

// @Uat("TB-394")
#[test]
fn placed_on_a_wide_bar_more_is_on_every_narrower_one() {
    let mut raws = vec![];
    for to in [Place::Left, Place::Right] {
        raws.push(put("", Button::More, to, None, 18).stored(""));
    }
    let end = put("", Button::Theme, Place::Toolbar, Some(usize::MAX), 18).stored("");
    assert!(end.starts_with("undo,redo,cursor_move,clipboard,globe,more,theme,"), "{end}");
    raws.push(end.clone());
    for at in 0..=6 {
        raws.push(put(&end, Button::More, Place::Toolbar, Some(at), 18).stored(&end));
    }
    let away = put("", Button::More, Place::Hidden, None, 18).stored("");
    raws.push(put(&away, Button::More, Place::Toolbar, None, 18).stored(&away));
    for raw in raws {
        let c = ToolbarConfig::parse(&raw);
        for slots in [18, 10, 8, 7] {
            for reserved in 0..=2 {
                let page = c.page(Room { reserved, ..room(slots) }, ALL);
                let on = [&page.layout.left[..], &page.slots.toolbar, &page.layout.pinned].concat();
                let at = format!("{slots} slots, {reserved} a pet's: {raw}");
                assert_eq!(on.iter().filter(|b| **b == Button::More).count(), 1, "{at}");
                assert!(!page.hidden.contains(&Button::More) && !page.slots.panel.contains(&Button::More), "{at}");
                let gone = c.toolbar.iter().filter(|i| i.shown && !on.contains(&i.button));
                for i in gone {
                    assert!(page.slots.panel.contains(&i.button), "{at}: {:?} in the panel", i.button);
                }
            }
        }
        let password = c.layout(&Situation { number_row: true, ..Situation::everything(true) });
        let slots = password.slots(1000, 100, 0);
        assert!([&password.left[..], &slots.toolbar, &password.pinned].concat().contains(&Button::More), "{raw}");
    }
}

// @Uat("TB-394")
#[test]
fn nothing_on_the_toolbar_leaves_nothing_to_open() {
    let raw = "-undo,-redo,-cursor_move,-clipboard,-globe,|,emoji,hide,|,more";
    let c = ToolbarConfig::parse(raw);
    let layout = c.layout(&Situation::everything(true));
    assert!(layout.slots(1000, 100, 0).more_only && !layout.menu && layout.toolbar.is_empty(), "no arrow");
    assert_eq!(layout.left, [Button::More]);
    let slots = layout.slots(1000, 100, 0);
    assert_eq!((slots.count, slots.toolbar.len()), (10, 0));
    assert!(
        c.layout(&Situation::everything(false)).slots(1000, 100, 0).more_only,
        "nor by a swipe where the arrow is taken off"
    );
    let password = c.layout(&Situation { number_row: true, ..Situation::everything(true) });
    assert!(!password.slots(1000, 100, 0).more_only && password.menu, "a password's 数字行 is there to open");
    assert_eq!(c.held_over(Button::Undo, true, false, 0.3, room(10), ALL), (Place::Toolbar, 0));
    assert_eq!(c.held_over(Button::Undo, false, false, 0.0, room(10), ALL), (Place::Left, 0));
    let one = c.moved(Button::Undo, Place::Toolbar, None, room(10), ALL).unwrap().config;
    let layout = one.layout(&Situation::everything(true));
    assert!(layout.menu && !layout.slots(1000, 100, 0).more_only, "a button there brings the arrow");
    assert_eq!(open(&one, 10), ["undo"]);
    let alone = ToolbarConfig::parse("-undo,-redo,-cursor_move,-clipboard,-globe,more,|,emoji,hide");
    let layout = alone.layout(&Situation::everything(true));
    assert!(layout.menu && layout.slots(1000, 100, 0).more_only, "⋯ alone is the arrow");
}

// @Uat("TB-394")
#[test]
fn a_pet_in_the_bar_leaves_the_open_toolbar_a_slot() {
    let slots = |raw: &str, reserved| {
        let layout = ToolbarConfig::parse(raw).layout(&Situation::everything(true));
        keys(&layout.slots(700, 100, reserved).toolbar).join(" ")
    };
    let arranged = "undo,redo,cursor_move,clipboard,globe,|,emoji,handwriting,voice,hide,+";
    assert_eq!([0, 1, 2].map(|r| slots(arranged, r)), ["undo more"; 3]);
    let hidden = "undo,redo,-globe,-more,|,emoji,handwriting,voice,hide";
    assert_eq!([0, 1, 2].map(|r| slots(hidden, r)), ["undo redo", "undo", "undo"]);
}

// @Uat("TB-394")
#[test]
fn a_list_without_more_has_it_last_and_0_7_3_reads_the_rest_of_one_with_it() {
    for old in ["", ARRANGED_073, "undo,|,hide,+,!theme", "undo,|,hide,+,+more", "undo,|,hide,+,!more"] {
        let c = ToolbarConfig::parse(old);
        assert_eq!(open(&c, 14).last(), Some(&"more"), "{old}");
        assert!(!c.serialize().contains("more"), "{old}");
    }
    for to in [Place::Left, Place::Right, Place::Toolbar, Place::Hidden] {
        let stored = put(ARRANGED_073, Button::More, to, Some(0), 14).stored(ARRANGED_073);
        assert!(stored.contains("more"), "{stored}");
        assert_eq!(read_073(&stored), read_073(ARRANGED_073), "{stored}");
    }
}

fn at(left: usize, right: usize, pet: [f32; 2]) -> Vec<f32> {
    spread(400.0, 40.0, left, right, pet).iter().map(|s| s.at).collect()
}

// @Uat("TB-396")
#[test]
fn spread_out_the_first_and_last_keep_the_ends_and_the_gaps_are_equal() {
    assert_eq!(at(1, 2, [0.0; 2]), [0.0, 180.0, 360.0]);
    assert_eq!(at(0, 4, [0.0; 2]), [0.0, 120.0, 240.0, 360.0]);
    assert_eq!(at(3, 4, [0.0; 2]), [0.0, 60.0, 120.0, 180.0, 240.0, 300.0, 360.0], "no whole slots");
    assert_eq!(at(5, 5, [0.0; 2]), (0..10).map(|i| i as f32 * 40.0).collect::<Vec<_>>(), "a full bar is as it was");
    assert_eq!((at(1, 0, [0.0; 2]), at(0, 1, [0.0; 2])), (vec![0.0], vec![360.0]), "alone, on its own side");
    assert!(at(0, 0, [0.0; 2]).is_empty());
}

// @Uat("TB-396")
#[test]
fn spread_out_no_spot_between_two_is_dead() {
    let spots = spread(393.0, 43.0, 2, 3, [0.0; 2]);
    assert_eq!((spots[0].from, spots[4].to), (0.0, 393.0));
    for w in spots.windows(2) {
        assert_eq!(w[0].to, w[1].from);
        assert!((w[0].to - (w[0].at + 43.0) - (w[1].at - w[1].from)).abs() < 0.01, "halved");
    }
    let alone = spread(393.0, 43.0, 0, 1, [0.0; 2])[0];
    assert_eq!((alone.from, alone.to), (350.0, 393.0));
}

// @Uat("TB-396")
#[test]
fn spread_out_none_lies_under_a_pet() {
    assert_eq!(at(2, 2, [100.0, 0.0]), [0.0, 160.0, 260.0, 360.0], "beside the first, which stays");
    assert_eq!(at(2, 2, [0.0, 100.0]), [0.0, 100.0, 200.0, 360.0]);
    assert_eq!(at(0, 2, [0.0, 100.0]), [0.0, 360.0]);
    // narrower slots than its own reach: never past the last
    for (left, right) in [(3, 4), (0, 10), (9, 0)] {
        let spots = spread(400.0, 30.0, left, right, [70.0, 0.0]);
        assert!(spots.windows(2).all(|w| w[0].at + 30.0 <= w[1].at + 0.01), "{spots:?}");
        assert!(spots[1].at >= 70.0);
    }
}

// @Uat("TB-396")
#[test]
fn spread_out_a_crowded_bar_never_arranged_has_room_for_a_pet() {
    for (sides, stored) in [(9, "undo,|,emoji,handwriting,voice,hide,theme,floating,habits,clipboard,globe"), (4, "")] {
        for (row, reserved) in [(1000, 2), (1000, 3), (500, 5)] {
            let c = ToolbarConfig::parse(stored);
            let s = c.layout(&Situation::everything(false)).slots(row, 100, reserved);
            let cell = s.cell_px as f32;
            let spots = spread(row as f32, cell, 0, sides, [cell * (1 + reserved) as f32, 0.0]);
            let apart = spots.windows(2).all(|w| w[0].at + cell <= w[1].at + 0.01);
            assert!(apart, "{sides} on {row}, {reserved} a pet's: {cell} {spots:?}");
        }
    }
}

// @Uat("TB-396")
#[test]
fn held_over_the_evenly_spaced_bar_it_goes_among_all_in_order() {
    let c = ToolbarConfig::parse("undo,|,emoji,hide,|,clipboard,voice");
    let over = |x: f32| c.held_over(Button::Undo, false, true, x, Room { menu: false, ..room(10) }, ALL);
    // five spots with it: 0, .225, .45, .675, .9 of the way
    assert_eq!(over(0.0), (Place::Left, 0));
    assert_eq!(over(0.27), (Place::Left, 1));
    assert_eq!(over(0.49), (Place::Left, 2), "between the sides: the left's in the left half");
    assert_eq!(over(0.51), (Place::Right, 0));
    assert_eq!(over(0.72), (Place::Right, 1));
    assert_eq!(over(1.0), (Place::Right, 2));
    let c = ToolbarConfig::parse("undo,|,hide");
    let over = |x: f32| c.held_over(Button::Hide, false, true, x, Room { menu: false, ..room(10) }, ALL);
    assert_eq!((over(0.2), over(0.8)), ((Place::Left, 0), (Place::Right, 0)), "alone, the side it is over");
}

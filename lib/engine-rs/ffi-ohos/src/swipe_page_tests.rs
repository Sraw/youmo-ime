use super::*;
use youmo_board::notice_place::Frame;
use youmo_board::popup_layout::PopupKeysSize;

fn stored() -> SwipeStored {
    SwipeStored {
        swipes: String::new(),
        lists: None,
        up: true,
        down: true,
        up_at: "TopRight".into(),
        down_at: "TopLeft".into(),
        scroll: String::new(),
        pet: String::new(),
        left: None,
        right: None,
        left_at: None,
        right_at: None,
    }
}

fn read(name: &str) -> String {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src/commonMain/layouts");
    std::fs::read_to_string(dir.join(format!("{name}.xml"))).unwrap()
}

fn board(name: &str) -> LayoutText {
    LayoutText::new(read(name), [("grouped-bottom".to_string(), read("grouped-bottom"))].into())
}

fn layouts() -> HashMap<String, LayoutText> {
    ["qwerty", "nine", "k14"].iter().map(|b| (b.to_string(), board(b))).collect()
}

fn text(t: &str) -> SwipeSlotData {
    SwipeSlotData { kind: "text".into(), text: t.into(), ..Default::default() }
}

fn kind(k: &str) -> SwipeSlotData {
    SwipeSlotData { kind: k.into(), ..Default::default() }
}

fn key<'a>(tabs: &'a [SwipeTab], form: &str, slot_key: &str) -> &'a SwipeKey {
    tabs.iter().find(|t| t.form == form).unwrap().rows.iter().flatten().find(|k| k.slot_key == slot_key).unwrap()
}

#[test]
fn a_position_not_read_is_the_default_and_flip_all_swaps_the_ways_and_their_places() {
    let mut s = stored();
    s.up_at = "Sideways".into();
    s.up = false;
    let mut door = SwipeDoor::open(&s, None, HashMap::new(), Vec::new());
    assert_eq!(door.stored().up_at, "TopRight", "read as AppPrefs' default");
    assert!(door.flip_all());
    let now = door.stored();
    assert_eq!((now.up, now.down), (true, false));
    assert_eq!((now.up_at.as_str(), now.down_at.as_str()), ("TopLeft", "TopRight"));
    assert!(!now.swipes.is_empty());
}

#[test]
fn the_undo_step_outlives_the_page_unless_the_settings_changed_since() {
    let mut door = SwipeDoor::open(&stored(), None, HashMap::new(), Vec::new());
    assert!(!door.can_undo());
    assert!(door.apply_preset(false));
    assert!(!door.too_long(), "a preset is far below what a backup restores");
    let (after, step) = (door.stored(), door.step());
    let mut again = SwipeDoor::open(&after, step.clone(), HashMap::new(), Vec::new());
    assert!(again.can_undo());
    assert!(again.undo());
    assert_eq!(again.stored(), stored());
    let mut elsewhere = after;
    elsewhere.up = false;
    assert!(
        !SwipeDoor::open(&elsewhere, step, HashMap::new(), Vec::new()).can_undo(),
        "changed on the settings page since"
    );
}

#[test]
fn a_key_dialog_saves_its_slots_and_leaves_the_lists_unstored_while_its_long_press_is_untouched() {
    let mut door = SwipeDoor::open(&stored(), None, layouts(), Vec::new());
    let opened = door.open_key("full/q", "full/q", "qwerty");
    assert_eq!(opened.list, "edit");
    assert_eq!(opened.up.kind, "first");
    assert!(!opened.can_reset);
    assert!(door.save_key("full/q", &text("uat"), &kind("empty"), None, None));
    assert_eq!(door.stored().lists, None);
    let tabs = door.tabs();
    let q = key(&tabs, "full", "full/q");
    assert!(q.marked);
    assert_eq!((q.label.as_str(), q.up.text.as_str(), q.down.kind.as_str()), ("q", "uat", "empty"));
    assert_eq!(tabs.iter().find(|t| t.form == "full").unwrap().edited, 1);
    assert!(door.open_key("full/q", "full/q", "qwerty").can_reset);
    assert!(!door.save_key("full/q", &text(""), &kind("empty"), None, None), "an empty text is no slot");
}

// 360 vp at 2 px each: the room that keeps the 1 in the middle, its keys sized by what they show
#[test]
fn the_nine_keys_one_is_sized_and_drawn_as_it_is_edited() {
    let boards = [("nine".to_string(), board("nine"))].into();
    let mut door = SwipeDoor::open(&stored(), None, boards, Vec::new());
    let (outer, trigger) =
        (Frame { left: 0, top: -400, right: 720, bottom: 400 }, Frame { left: 120, top: 0, right: 268, bottom: 100 });
    let on = MenuKey { outer, trigger, size: PopupKeysSize { key_height: 80, lift: 12 } };
    let chinese: HashMap<String, String> = [("^".to_string(), "……".to_string())].into();
    door.open_key("t9/2", "t9/2", "nine");
    assert_eq!(door.menu_room(&on), Some(720));
    door.open_key("t9/1", "t9/1", "nine");
    assert_eq!((door.menu_columns(&on), door.menu_room(&on)), (5, Some(385)));
    assert!(door.menu_shown(chinese.clone()).contains(&"……".to_string()));
    let face = |door: &SwipeDoor| {
        let marks = door.marks_editing("nine", 20261227120000, chinese.clone()).unwrap();
        marks.split("\"nineOne\": ").nth(1).unwrap().to_string()
    };
    assert_eq!(face(&door), "[\":\", \";\", \"~\", \"……\"]}");
    door.menu_place(on, 77);
    let colon = door.editor_state().unwrap().items.iter().position(|i| i.text == ":").unwrap();
    door.editor_tap(colon as u32);
    door.editor_delete();
    door.menu_place(on, 77);
    assert_eq!(face(&door), "[\";\", \"~\", \"……\", \".\"]}");
}

#[test]
fn the_long_press_editor_adds_refuses_key_codes_and_is_saved_with_the_key() {
    let mut door = SwipeDoor::open(&stored(), None, layouts(), Vec::new());
    door.open_key("full/q", "full/q", "qwerty");
    let before = door.editor_state().unwrap();
    assert!(!before.items.is_empty());
    assert_eq!(before.selected, before.under, "the first, as it opens");
    assert_eq!(door.editor_add("a \u{F8C1}", "").code, "U+F8C1", "a key code: nothing added");
    assert_eq!(door.editor_state().unwrap().items.len(), before.items.len());
    assert_eq!(door.editor_add("a zhangsan1990@gmail.com", "").long, "zhangsan1990@gmail.com", "nothing added");
    assert_eq!(door.editor_add("★ ☆ ✓", "").code, "");
    assert_eq!(door.editor_state().unwrap().selected, before.items.len() as i32 + 2, "the last added");
    door.editor_delete();
    let state = door.editor_state().unwrap();
    assert_eq!(state.items.len(), before.items.len() + 2);
    assert_eq!(state.selected, state.under, "the first after a deletion");
    let at = |door: &SwipeDoor, text: &str| {
        door.editor_state().unwrap().items.iter().position(|i| i.text == text).unwrap() as u32
    };
    let star = at(&door, "☆");
    door.editor_tap(star);
    assert!(door.editor_state().unwrap().can_make_first);
    let (outer, trigger) =
        (Frame { left: 0, top: 0, right: 1080, bottom: 900 }, Frame { left: 0, top: 500, right: 100, bottom: 650 });
    let on = MenuKey { outer, trigger, size: PopupKeysSize { key_height: 100, lift: 10 } };
    let columns = door.menu_columns(&on);
    let grid = door.menu_place(on, 90).unwrap();
    assert!(grid.rows.iter().all(|r| r.len() == columns as usize));
    let place = |g: &SwipeMenuGrid, item: usize| (g.item_rows[item], g.item_places[item]);
    let (was_first, was) = (state.items[state.first as usize].clone(), place(&grid, star as usize));
    door.editor_make_first();
    let grid = door.menu_place(on, 90).unwrap();
    let moved = door.editor_state().unwrap();
    assert_eq!(moved.items[moved.first as usize].text, "☆");
    let old = moved.items.iter().position(|i| *i == was_first).unwrap();
    assert_eq!(place(&grid, old), was, "the two changed places");
    let next = at(&door, "★");
    let toward = ["left", "right", "up", "down"].into_iter().find(|t| door.editor_can_step(next, t)).unwrap();
    let was = place(&grid, next as usize);
    assert!(door.editor_step(next, toward));
    let grid = door.menu_place(on, 90).unwrap();
    assert_ne!(place(&grid, at(&door, "★") as usize), was);
    assert!(!door.editor_drop(next, next) && !door.editor_step(next, "in"));
    assert!(door.save_key("full/q", &kind("first"), &kind("first"), None, None));
    assert!(door.stored().lists.unwrap().contains('☆'));
    let tabs = door.tabs();
    let q = key(&tabs, "full", "full/q");
    assert!(q.marked);
    assert_eq!(q.hint, "☆");
    door.open_key("full/q", "full/q", "qwerty");
    assert!(door.editor_state().unwrap().items.iter().any(|i| i.text == "★"));
    assert!(door.reset_key("full/q", "full/q"));
    assert!(!key(&door.tabs(), "full", "full/q").marked);
}

#[test]
fn a_later_versions_swipes_are_told_and_kept() {
    let later = SwipeStored { swipes: "@2\nnew".into(), ..stored() };
    for (stored, newer) in [(stored(), false), (later, true)] {
        assert_eq!(SwipeDoor::open(&stored, None, layouts(), Vec::new()).swipes_newer(), newer);
    }
}

#[test]
fn a_key_refused_as_too_long_keeps_its_long_press_edits_for_the_next_ok() {
    let mut door = SwipeDoor::open(&stored(), None, layouts(), Vec::new());
    let long = text(&"长".repeat(youmo_board::shortcut::MAX_TEXT));
    let mut keys = ["full", "luan17", "own"].into_iter().flat_map(|b| ('a'..='z').map(move |c| format!("{b}/{c}")));
    let refused = keys.find(|k| {
        door.open_key(k, k, "qwerty");
        door.editor_add("★", "");
        !door.save_key(k, &long, &long, Some(&long), Some(&long))
    });
    let k = refused.expect("key_swipes reached what a backup restores");
    assert!(door.too_long());
    assert!(door.editor_state().unwrap().items.iter().any(|i| i.text == "★"), "the dialog's edits are still there");
    assert!(door.save_key(&k, &kind("first"), &kind("first"), None, None));
    door.open_key(&k, &k, "qwerty");
    assert!(door.editor_state().unwrap().items.iter().any(|i| i.text == "★"), "saved with its long press");
}

#[test]
fn a_full_editor_says_so_and_variables_are_one_item() {
    let mut door = SwipeDoor::open(&stored(), None, layouts(), Vec::new());
    door.open_key("fn/comma", "fn/comma", "qwerty");
    let many: Vec<String> = (0..40).map(|i| format!("x{i}")).collect();
    assert!(door.editor_add(&many.join(" "), "").full);
    assert_eq!(door.editor_state().unwrap().items.len(), key_lists::MAX_ITEMS);
    door.open_key("full/w", "full/w", "qwerty");
    let n = door.editor_state().unwrap().items.len();
    door.editor_add("$month 月", "v");
    let state = door.editor_state().unwrap();
    assert_eq!(state.items.len(), n + 1);
    let at = state.items.iter().position(|i| i.text == "$month 月").unwrap();
    assert_eq!((state.selected, state.items[at].mark.as_str()), (at as i32, "v"), "added, it is selected");
    door.editor_toggle("v");
    assert_eq!(door.editor_state().unwrap().items[at].mark, "");
    door.close_editor();
    assert!(door.editor_state().is_none());
}

#[test]
fn function_keys_comma_has_a_long_press_and_space_none() {
    let door = SwipeDoor::open(&stored(), None, layouts(), Vec::new());
    let tabs = door.tabs();
    assert_eq!(tabs.last().unwrap().form, FUNCTION);
    assert_eq!(key(&tabs, FUNCTION, "fn/comma").long_press, "fn/comma");
    assert_eq!(key(&tabs, FUNCTION, "fn/space").long_press, "");
    let zy9 = tabs.iter().find(|t| t.form == "zy9").unwrap();
    assert!(zy9.rows.iter().flatten().any(|k| k.elsewhere && k.long_press.is_empty()));
}

#[test]
fn multi_select_sets_both_ways_empty_and_resets() {
    let mut door = SwipeDoor::open(&stored(), None, HashMap::new(), Vec::new());
    let keys = vec!["full/a".to_string(), "full/s".to_string()];
    assert!(door.set_all(&keys, -1, false));
    let tabs = door.tabs();
    assert_eq!(key(&tabs, "full", "full/s").up.kind, "empty");
    assert_eq!(key(&tabs, "full", "full/s").down.kind, "empty");
    assert!(!door.flip(&keys), "both empty: nothing to flip");
    assert!(door.set_all(&keys, 1, true));
    assert!(door.flip(&keys));
    assert_eq!(key(&door.tabs(), "full", "full/a").down.kind, "first");
    assert!(door.reset_keys(&keys));
    assert!(!key(&door.tabs(), "full", "full/a").marked);
}

#[test]
fn a_scroll_list_is_edited_without_an_undo_step_and_reset_all_takes_it_back_in_one() {
    let mut door = SwipeDoor::open(&stored(), None, HashMap::new(), Vec::new());
    assert!(!door.can_reset_all());
    assert!(!door.scroll_newer() && !door.lists_newer());
    assert!(door.open_scroll("number"));
    assert!(door.editor_add_command("copy"));
    door.editor_add("§", "");
    assert!(door.save_scroll());
    assert!(!door.can_undo());
    let row = door.scroll_rows().into_iter().find(|r| r.id == "number").unwrap();
    assert!(row.set);
    assert!(row.items.iter().any(|i| i.command == "copy"));
    assert!(row.items.iter().any(|i| i.text == "§"));
    assert!(door.can_reset_all());
    assert_eq!(door.reset_all_says(), "all");
    assert!(door.reset_all());
    assert!(!door.scroll_rows().iter().any(|r| r.set));
    assert!(door.undo());
    assert!(door.scroll_rows().iter().any(|r| r.set));
    assert!(door.reset_scroll("number"));
    assert!(SwipeDoor::scroll_commands().contains(&"copy".to_string()));
    assert!(!SwipeDoor::scroll_commands().contains(&"stroke_h".to_string()));
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v
    };
    let flat = |g: Vec<SwipeCommandGroup>| sorted(g.into_iter().flat_map(|g| g.commands).collect());
    let groups = SwipeDoor::command_groups(false, None);
    let names: Vec<&str> = groups.iter().map(|g| g.group.as_str()).collect();
    assert_eq!(names, ["edit", "cursor", "panel", "keyboard", "switch", "stroke"]);
    assert_eq!(groups[1].commands[0], "select_all");
    // what is offered here, grouped: IME Kit undoes nothing
    let offered = flat(groups);
    assert_eq!(offered, sorted(SwipeDoor::swipe_commands(None)));
    assert!(!offered.contains(&"undo".to_string()) && !offered.contains(&"redo".to_string()));
    // a way's own stays offered
    assert!(flat(SwipeDoor::command_groups(false, Some("undo"))).contains(&"undo".to_string()));
    let scroll = flat(SwipeDoor::command_groups(true, None));
    assert_eq!(scroll, sorted(SwipeDoor::scroll_commands()));
    assert!(!scroll.contains(&"stroke_h".to_string()) && !scroll.contains(&"undo".to_string()));
}

#[test]
fn a_scroll_list_saved_leaves_what_the_keyboard_changed_of_the_others_meanwhile() {
    let items = |d: &SwipeDoor, id: &str| d.scroll_rows().into_iter().find(|r| r.id == id).unwrap().items;
    let mut door = SwipeDoor::open(&stored(), None, HashMap::new(), Vec::new());
    let mut keyboard = SwipeDoor::open(&stored(), None, HashMap::new(), Vec::new());
    keyboard.open_scroll("nine");
    keyboard.editor_drop(0, 2);
    assert!(keyboard.save_scroll());
    door.open_scroll("number");
    door.editor_add("§", "");
    door.take_scroll(&keyboard.stored().scroll);
    assert!(door.save_scroll());
    assert_eq!(items(&door, "nine"), items(&keyboard, "nine"));
    assert!(items(&door, "number").iter().any(|i| i.text == "§"));
}

#[test]
fn the_nine_keys_scroll_list_keeps_marks_as_is_and_the_number_pads_does_not() {
    let mut door = SwipeDoor::open(&stored(), None, HashMap::new(), Vec::new());
    door.open_scroll("nine");
    door.editor_add(",", "");
    let n = door.editor_state().unwrap().items.iter().position(|i| i.text == ",").unwrap();
    door.editor_tap(n as u32);
    let state = door.editor_state().unwrap();
    assert!(state.can_as_is && !state.can_variables && !state.can_make_first);
    door.open_scroll("number");
    door.editor_tap(0);
    assert!(!door.editor_state().unwrap().can_as_is);
}

#[test]
fn variables_say_what_they_type_now_and_what_is_not_filled_in() {
    let v = variables_now("$year年$yaer 5$", 20261209103000, false);
    assert_eq!(v.now, "2026年 5$");
    assert_eq!(
        v.problems,
        vec![
            SwipeVariableProblem { written: "$yaer".into(), dropped: true },
            SwipeVariableProblem { written: "$".into(), dropped: false }
        ]
    );
    // an item is stored on one line, trimmed
    assert_eq!(variables_now(" $month\n月 ", 20261209103000, true).now, "12 月");
}

#[test]
fn an_item_dragged_is_put_where_it_is_let_go() {
    let mut door = SwipeDoor::open(&stored(), None, HashMap::new(), Vec::new());
    door.open_scroll("number");
    let before = door.editor_state().unwrap().items;
    door.editor_drop(0, 2);
    let after = door.editor_state().unwrap().items;
    assert_eq!(after[2], before[0]);
    assert_eq!(after[0], before[1]);
    door.editor_drop(0, 99);
    assert_eq!(door.editor_state().unwrap().items, after);
}

#[test]
fn layout_tabs_come_before_the_function_keys_and_a_key_an_app_tab_has_is_the_app_tabs() {
    let tabs = [("luan17", "乱序17"), ("stroke", "笔画"), ("qwerty", "我的")]
        .map(|(id, name)| (id.to_string(), name.to_string(), board(id)))
        .into();
    let mut door = SwipeDoor::open(&stored(), None, layouts(), tabs);
    let tabs = door.tabs();
    let forms: Vec<&str> = tabs.iter().map(|t| t.form.as_str()).collect();
    assert_eq!(forms[forms.len() - 4..], ["layout:luan17", "layout:stroke", "layout:qwerty", "fn"]);
    let stroke = tabs.iter().find(|t| t.form == "layout:stroke").unwrap();
    assert_eq!(stroke.title, "笔画");
    assert!(tabs.iter().find(|t| t.form == "full").unwrap().title.is_empty());
    // the user's layout of the app's names edits the app's keys
    let q = key(&tabs, "layout:qwerty", "full/q");
    assert_eq!((q.shared.as_str(), q.board.as_str()), ("full", "qwerty"));
    let own = tabs.iter().find(|t| t.form == "layout:luan17").unwrap().rows[0][0].clone();
    assert!(own.shared.is_empty());
    assert_eq!(own.board, "layout:luan17");
    assert_eq!(door.open_key(&own.slot_key, &own.long_press, &own.board).list, "edit");
}

#[test]
fn a_boards_marks_are_the_users_lists_and_swipes_as_the_scene_reads_them() {
    let mut door = SwipeDoor::open(&stored(), None, layouts(), Vec::new());
    let q = key(&door.tabs(), "full", "full/q").clone();
    door.open_key(&q.slot_key, &q.long_press, &q.board);
    door.editor_add("★", "");
    door.editor_make_first();
    let year = SwipeSlotData { variables: true, ..text("$year") };
    assert!(door.save_key(&q.slot_key, &year, &kind("first"), None, None));
    let marks = door.marks("qwerty", 20261209103000, HashMap::new()).unwrap();
    for drawn in [
        r#""full/q:down": {"symbol": "★"}"#,
        r#""full/q:up": {"text": "2026", "shorter": "20…", "shortest": "2…""#,
        r#""user": ["full/q:up""#,
    ] {
        assert!(marks.contains(drawn), "{drawn} in {marks}");
    }
    let env = format!("{{\"width\": 100, \"height\": 100, \"density\": 1, \"marks\": {marks}}}");
    let read = youmo_scene::json::env_json::read(&env);
    assert!(matches!(&read, youmo_scene::parsed::Parsed::Ok { warnings, .. } if warnings.is_empty()), "{env}");
    assert!(door.marks("nowhere", 0, HashMap::new()).is_none());
}

// @Uat("TBL-69")
#[test]
fn a_board_drawn_shows_the_marks_its_input_method_types() {
    let door = SwipeDoor::open(&stored(), None, layouts(), Vec::new());
    let chinese = HashMap::from([(":", "："), (";", "；")].map(|(k, v)| (k.to_string(), v.to_string())));
    let one = |marks: HashMap<String, String>| {
        let marks = door.marks("nine", 0, marks).unwrap();
        marks[marks.find("\"nineOne\"").unwrap()..].to_string()
    };
    assert!(one(chinese).contains(r#""：", "；""#));
    assert!(one(HashMap::new()).contains(r#"":", ";""#));
}

#[test]
fn the_marks_tried_are_the_dialogs_ways_before_they_are_saved() {
    // PopupOverridesFragment.notes: the dialog's text drawn as typed, the stored slots left as they were
    let door = SwipeDoor::open(&stored(), None, layouts(), Vec::new());
    let tried =
        door.marks_trying("qwerty", 0, HashMap::new(), "full/j", &kind("first"), &text("现在怎么样了")).unwrap();
    for drawn in [
        r#""full/j:down": {"text": "现在怎么样了", "shorter": "现在…", "shortest": "现…""#,
        r#""user": ["full/j:down"]"#,
    ] {
        assert!(tried.contains(drawn), "{drawn} in {tried}");
    }
    assert!(!door.marks("qwerty", 0, HashMap::new()).unwrap().contains("现在"));
    assert!(door.marks_trying("qwerty", 0, HashMap::new(), "full/j", &kind("first"), &kind("nonsense")).is_none());
    // told of how it is drawn: a way of the user's alone
    assert_eq!(door.would_set("full/j", &kind("first"), &text("现在怎么样了")), [false, true]);
    assert_eq!(door.would_set("full/j", &kind("first"), &kind("nonsense")), [false, false]);
    assert!(!door.is_set("full/j", false), "not saved");
}

#[test]
fn the_places_page_greys_the_ones_another_way_on_has() {
    let positions: Vec<String> = ["TopRight", "TopLeft", "TopRight", "Right"].map(String::from).into();
    let places = crate::swipe_page::mark_places(&[true, true, true, true], &positions);
    let way = |p: &str| places.iter().find(|m| m.position == p).unwrap().way;
    assert_eq!((way("TopRight"), way("TopLeft"), way("Right"), way("Left")), (0, 1, 3, -1));
}

#[test]
fn a_character_keys_sides_are_saved_and_marked_a_function_key_has_none() {
    let mut door = SwipeDoor::open(&stored(), None, HashMap::new(), Vec::new());
    let open = door.open_key("full/q", "full/q", "qwerty");
    assert!(open.sideways && open.left.kind == "empty");
    assert!(!door.open_key("fn/space", "", "qwerty").sideways);
    let left = text("左");
    assert!(door.save_key("full/q", &open.up, &open.down, Some(&left), None));
    assert!(door.stored().swipes.contains("full/q.left"));
    assert!(door.open_key("full/q", "full/q", "qwerty").can_reset);
    assert!(!door.save_key("full/q", &open.up, &open.down, Some(&text("")), None), "an empty text is no slot");
    assert!(door.set_all(&["full/q".to_string()], -1, false));
    assert_eq!(door.open_key("full/q", "full/q", "qwerty").left.kind, "empty");
}

#[test]
fn a_saved_side_is_taken_back_and_a_right_alone_is_counted_and_reset() {
    let mut door = SwipeDoor::open(&stored(), None, HashMap::new(), Vec::new());
    let open = door.open_key("full/q", "full/q", "qwerty");
    let edited = |door: &SwipeDoor| door.tabs().iter().find(|t| t.form == "full").unwrap().edited;
    assert!(door.save_key("full/q", &open.up, &open.down, Some(&text("左")), None));
    assert!(door.undo());
    assert_eq!(door.open_key("full/q", "full/q", "qwerty").left.kind, "empty", "撤销 takes the left back");
    assert!(door.save_key("full/q", &open.up, &open.down, None, Some(&text("右"))));
    assert_eq!(edited(&door), 1);
    assert!(door.open_key("full/q", "full/q", "qwerty").can_reset);
    assert!(door.reset_key("full/q", "full/q"));
    let q = door.open_key("full/q", "full/q", "qwerty");
    assert_eq!((q.right.kind.as_str(), q.can_reset, edited(&door)), ("empty", false, 0));
}

// the keycaps the page draws, as the keyboard's: left and right with their places, as Android's KeyCaps
#[test]
fn the_keys_drawn_have_their_left_and_right_marks() {
    let mut s = stored();
    s.swipes = "@1\tfirst-up\nfull/i.right\ttext:右".into();
    let off = SwipeDoor::open(&s, None, layouts(), Vec::new()).marks("qwerty", 20261214120000, HashMap::new()).unwrap();
    assert!(off.contains("\"rightOn\": false"), "{off}");
    (s.right, s.right_at) = (Some(true), Some("TopLeft".into()));
    let door = SwipeDoor::open(&s, None, layouts(), Vec::new());
    let on = door.marks("qwerty", 20261214120000, HashMap::new()).unwrap();
    assert!(
        on.contains("\"rightOn\": true") && on.contains("\"rightAt\": \"top-left\"") && on.contains("\"text\": \"右\""),
        "{on}"
    );
    // handed back as given: nothing to write
    assert_eq!(door.stored(), s);
}

#[test]
fn a_way_and_an_item_set_to_press_a_key_are_kept() {
    let mut door = SwipeDoor::open(&stored(), None, layouts(), Vec::new());
    let x = key(&door.tabs(), "full", "full/x").clone();
    let press = SwipeSlotData { key: "z".into(), ..kind("press") };
    assert!(door.save_key(&x.slot_key, &press, &kind("first"), None, None));
    assert_eq!(key(&door.tabs(), "full", "full/x").up, press);
    let none = SwipeSlotData { key: "Z".into(), ..kind("press") };
    assert!(!door.save_key(&x.slot_key, &none, &kind("first"), None, None));
    door.open_key(&x.slot_key, &x.long_press, &x.board);
    door.editor_add("z", "k");
    let state = door.editor_state().unwrap();
    assert!(state.can_press && state.items.iter().any(|i| i.text == "z" && i.mark == "k"), "{:?}", state.items);
}

#[test]
fn a_key_edited_from_the_keyboard_is_found_in_the_tabs() {
    let door = SwipeDoor::open(&stored(), None, HashMap::new(), Vec::new());
    let at = door.place_of("full/q", None).unwrap();
    assert_eq!(at.len(), 3);
    assert_ne!(door.place_of("full/w", None).unwrap(), at);
    assert_eq!(door.place_of("no such key", None), None);
}

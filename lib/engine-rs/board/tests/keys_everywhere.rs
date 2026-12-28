// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! One key the same on every keyboard: ，'s long press, its edit and its first, the nine keys' 1 and 5, and what a key
//! shows is what it types.

#[path = "../../scene/tests/common/mod.rs"]
mod common;

use common::forms;
use std::sync::Arc;
use youmo_board::key_lists::{First, ItemMark, KeyLists, MAX_ITEMS, UserList};
use youmo_board::key_resolver::{BesideOne, KeyPopup, KeyResolver, KeyState, ResolvedKey};
use youmo_board::menu_editor::{MenuEditor, MenuKey};
use youmo_board::notice_place::Frame;
use youmo_board::popup_layout::PopupKeysSize;
use youmo_board::popup_open::{KeysLayout, Listed};
use youmo_board::swipe_slots::{SwipeSlot, SwipeSlots};
use youmo_engine::phrase::Now;
use youmo_scene::built_in;
use youmo_scene::engine::env::Env;
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::popups::PopupBuilder;
use youmo_scene::keys::{Form, KeyId, KeyboardVariant, default_marks};
use youmo_scene::kt::OMap;
use youmo_scene::layout::reader;
use youmo_scene::parsed::Parsed;
use youmo_scene::theme::cascade::Cascade;

const FULL: (&str, Form) = ("qwerty", Form::Full);
const NINE: (&str, Form) = ("nine", Form::Nine);
const K14: (&str, Form) = ("k14", Form::Grouped14);
const COMMAS: [(&str, Form); 5] =
    [FULL, K14, ("k18", Form::Grouped18), ("zhuyin", Form::ZhuyinFull), ("zhuyin-nine", Form::ZhuyinNine)];

/// ，'s, as stored.
const COMMA: [&str; 11] = [".", "?", "!", ":", ";", "\"", "'", "(", ")", "~", "…"];

fn ok<T>(parsed: Parsed<T>) -> T {
    match parsed {
        Parsed::Ok { value, .. } => value,
        _ => panic!("a layout not read"),
    }
}

/// The user's settings: long presses by key, and the ways set to 长按首选.
#[derive(Clone, Default)]
struct Settings {
    lists: Vec<(KeyId, UserList)>,
    firsts: Vec<&'static str>,
}

impl Settings {
    fn list(mut self, key: &str, items: &[&str], first: First) -> Self {
        self.lists.push((KeyId::of(key), UserList::set(items.iter().map(|i| i.to_string()).collect(), first)));
        self
    }

    fn first_up(mut self, key: &'static str) -> Self {
        self.firsts.push(key);
        self
    }

    fn on(&self, (board, form): (&str, Form)) -> KeyResolver {
        self.with(board, KeyboardVariant::new(form))
    }

    fn with(&self, board: &str, variant: KeyboardVariant) -> KeyResolver {
        let read = |name: &str| built_in::layout(name).expect("a built-in layout");
        let fragments = vec![("grouped-bottom".to_string(), ok(reader::fragment(read("grouped-bottom"))))];
        let nodes = default_marks::nodes(&ok(reader::layout(read(board))), &fragments);
        let mut slots = SwipeSlots::default();
        for key in &self.firsts {
            slots.set(key, true, SwipeSlot::First);
        }
        // 2026-11-14 23:16, a Saturday
        let clock = Box::new(|| Now::new(2026, 11, 14, 23, 16, 0));
        KeyResolver::new(variant, KeyLists::new(self.lists.clone()), slots, nodes, clock)
    }
}

fn state(chinese: bool) -> KeyState {
    let marks = [
        (",", "，"),
        (".", "。"),
        ("?", "？"),
        ("!", "！"),
        (":", "："),
        (";", "；"),
        ("\"", "“"),
        ("'", "‘"),
        ("(", "（"),
        (")", "）"),
        ("~", "～"),
        ("^", "……"),
        ("\\", "、"),
    ];
    let punctuation: OMap<String, String> =
        marks.iter().filter(|_| chinese).map(|(k, v)| (k.to_string(), v.to_string())).collect();
    KeyState { punctuation: Arc::new(punctuation), ..Default::default() }
}

fn key(on: &mut KeyResolver, key: &str, chinese: bool) -> Arc<ResolvedKey> {
    on.resolve(&KeyId::of(key), &state(chinese))
}

/// What the long press shows, and the one of it under the finger.
fn held(key: &ResolvedKey) -> (Vec<&str>, &str) {
    match &key.popup {
        Some(KeyPopup::Items { labels, focus, .. }) => {
            (labels.iter().map(String::as_str).collect(), labels[*focus].as_str())
        }
        _ => (Vec::new(), ""),
    }
}

fn symbol(s: &str) -> MarkContent {
    MarkContent::Symbol(s.into())
}

// @Uat("KB-73")
#[test]
fn the_commas_long_press_is_the_same_on_every_keyboard() {
    for board in COMMAS {
        let mut on = Settings::default().on(board);
        let chinese = ["。", "？", "！", "：", "；", "“", "‘", "（", "）", "～"];
        assert_eq!((chinese.to_vec(), "。"), held(&key(&mut on, "fn/comma", true)), "{}", board.0);
        assert_eq!((COMMA[..10].to_vec(), "."), held(&key(&mut on, "fn/comma", false)), "{}", board.0);
    }
}

// @Uat("KB-74")
#[test]
fn the_comma_edited_once_is_so_on_every_keyboard() {
    let edited: Vec<&str> = COMMA.into_iter().filter(|i| *i != "~").collect();
    let settings = Settings::default().list("fn/comma", &edited, First::Default);
    for board in COMMAS {
        let k = key(&mut settings.on(board), "fn/comma", true);
        assert_eq!(vec!["。", "？", "！", "：", "；", "“", "‘", "（", "）", "…"], held(&k).0, "{}", board.0);
    }
}

// @Uat("KB-75")
#[test]
fn the_commas_first_is_its_corner_and_its_swipe_up_on_every_keyboard() {
    let settings = Settings::default().first_up("fn/comma");
    for board in COMMAS {
        let mut on = settings.on(board);
        for (chinese, shown) in [(true, "。"), (false, ".")] {
            let k = key(&mut on, "fn/comma", chinese);
            assert_eq!((&SwipeSlot::First, symbol(shown)), (&k.swipe.up, k.up_mark.clone()), "{}", board.0);
            assert_eq!(Some("."), k.first.as_ref().map(|f| &f.text[..]), "typed as a key, the engine's to turn");
        }
    }
}

// @Uat("KB-75")
#[test]
fn a_long_press_opens_on_the_first_wherever_it_is_in_the_list() {
    let five = ["J", "K", "L", "5", "j", "k", "l", "#", "/"];
    for (board, name, items, first) in
        [(FULL, "fn/comma", &COMMA[..10], "!"), (NINE, "t9/5", &five, "/"), (FULL, "full/q", &["1", "Q"], "Q")]
    {
        let settings = Settings::default().list(name, items, First::Literal(first.into()));
        assert_eq!(first, held(&key(&mut settings.on(board), name, false)).1, "{name}");
    }
}

// @Uat("KB-76")
#[test]
fn the_nine_keys_one_is_one_list_as_the_punctuation_maps_it() {
    let mut on = Settings::default().on(NINE);
    let sorted = |k: &ResolvedKey| {
        let mut items: Vec<String> = held(k).0.iter().map(|i| i.to_string()).collect();
        items.sort();
        items
    };
    let list = |items: [&str; 10]| {
        let mut items = items.map(String::from).to_vec();
        items.sort();
        items
    };
    let chinese = list(["1", "……", "：", "；", "～", "。", "-", "@", "、", "“"]);
    assert_eq!(chinese, sorted(&key(&mut on, "t9/1", true)));
    assert_eq!(list(["1", "^", ":", ";", "~", ".", "-", "@", "\\", "\""]), sorted(&key(&mut on, "t9/1", false)));
    // edited, for pinyin and English alike: one key, one list
    let mut on = Settings::default().list("t9/1", &["1", ".", "@"], First::Default).on(NINE);
    assert_eq!(vec!["1", ".", "@"], held(&key(&mut on, "t9/1", false)).0);
}

/// What 1 shows and types with nothing typed, beside the column of `lists` in `field`.
fn one(settings: Settings, chinese: bool, lists: &str, field: Option<&str>) -> Vec<String> {
    let beside_one = BesideOne { lists: lists.into(), english: !chinese, field: field.map(String::from) };
    settings.on(NINE).nine_one(&KeyState { beside_one, ..state(chinese) })
}

#[test]
fn one_shows_the_first_of_its_long_press_where_the_column_has_the_four() {
    let user = |items: &[&str]| Settings::default().list("t9/1", items, First::Default);
    assert_eq!(one(Settings::default(), true, "", None), ["：", "；", "～"]);
    assert_eq!(one(Settings::default(), false, "", None), [":", ";", "~", "^"]);
    assert_eq!(one(user(&["~", "@", "\\"]), true, "", None), ["、", "～", "@"], "as it pops up round the first");
    assert_eq!(one(user(&[".", "?", ",", "!"]), true, "", None), ["，", "。", "？", "！"], "the old key back");
    let day = UserList {
        marks: [("$day".to_string(), ItemMark::Variables)].into(),
        ..UserList::set(vec!["$day".into(), "~".into()], First::Default)
    };
    let filled = Settings { lists: vec![(KeyId::of("t9/1"), day)], ..Settings::default() };
    assert_eq!(one(filled, true, "", None), ["～"], "a variable is no mark");
    // as 1 : ; ~ ^ is round the 1, not as the list is stored
    assert_eq!(one(user(&["1", "^", ":", ";", "~"]), true, "", None), ["～", "：", "……"]);
    // no column of the four: an address's, one the user took a mark from, a board without the key
    let none: Vec<String> = Vec::new();
    for field in ["url", "email"] {
        assert_eq!(one(Settings::default(), true, "", Some(field)), none, "{field}");
    }
    assert_eq!(one(Settings::default(), true, "", Some("password")), ["：", "；", "～"]);
    assert_eq!(one(Settings::default(), true, "@1\nnine\tt|,\tt|.\tt|!", None), none);
    assert_eq!(one(Settings::default(), true, "@1\nnine\tt|？\tt|,\tt|.\tt|!", None), ["：", "；", "～"]);
    let mut full = Settings::default().on(FULL);
    assert_eq!(full.nine_one(&state(true)), none);
    let marks = Settings::default().on(NINE).marks(&state(true));
    assert_eq!(marks.nine_one, ["：", "；", "～"]);
}

/// The 1's popup as `env` has room for it, `above` over its key: each row's items as shown, from the bottom, and the one
/// under the finger.
fn ones_popup(env: &Env, on: &mut KeyResolver, chinese: bool, above: f64) -> (Vec<Vec<String>>, String) {
    let theme = common::material_light();
    let s = forms::scene("nine", env);
    let one = s.keys.iter().find(|k| k.shortcut.as_deref() == Some("t9/1")).expect("1").shape.bounds();
    let px = |dp: f64| (dp * env.density).floor() as i32;
    let outer = Frame { left: 0, top: -px(above), right: env.width as i32, bottom: env.height as i32 };
    let side = |v: f64| v.round() as i32;
    let trigger = Frame { left: side(one.left), top: side(one.top), right: side(one.right), bottom: side(one.bottom) };
    let key = key(on, "t9/1", chinese);
    let Some(KeyPopup::Items { labels, in_row, focus, centred, .. }) = &key.popup else { panic!("no long press") };
    let list = Listed { count: labels.len(), row: (*in_row).max(0) as usize, first: *focus as i32, focus: *focus };
    let size = PopupKeysSize { key_height: px(40.0), lift: px(6.0) };
    let layout = KeysLayout::new(list, size, outer, trigger).centred(*centred);
    let cascade = Cascade::new(theme.clone(), &env.scenes().into_iter().collect());
    let builder = PopupBuilder { theme: &theme, env, measurer: &FixedMeasurer, icons: &Material, cascade: &cascade };
    let (columns, room) = (layout.columns() as i32, layout.room().map(f64::from));
    let width = builder.popup_keys(labels, columns, room, px(34.0).into(), px(40.0).into()).width as i32;
    let popup = layout.open(width, trigger);
    // the page that edits it draws the same
    let id = KeyId::of("t9/1");
    let mut menu = MenuEditor::new(&on.edit(&id), on.default_of(&id, false).as_ref(), MAX_ITEMS).centred(true);
    let at = MenuKey { outer, trigger, size };
    let sizing = (menu.shown(&state(chinese).punctuation), menu.columns(&at) as i32, menu.room(&at).map(f64::from));
    assert_eq!(sizing, (labels.clone(), columns, room));
    let grid = menu.place(at, width);
    assert_eq!((grid.left, grid.top, grid.rows.as_slice()), (popup.left, popup.top, popup.rows()));
    assert!(popup.left >= 0 && popup.left + columns * width <= outer.right, "off the screen");
    let middle = popup.rows()[0].iter().position(|i| *i == *focus as i32).expect("in the lowest row") as i32;
    let from = popup.left + middle * width;
    let center = (trigger.left + trigger.right) / 2;
    assert!((from + width / 2 - center).abs() <= 1, "{center} not in the middle of {from} and {width}");
    let shown = |i: &i32| usize::try_from(*i).ok().map(|i| labels[i].clone());
    let rows = popup.rows().iter().map(|r| r.iter().filter_map(shown).collect()).collect();
    (rows, labels[*focus].clone())
}

// @Uat("KB-497")
#[test]
fn one_shows_its_popup_left_to_right_on_every_screen() {
    let user = |items: &[&str], first: First| Settings::default().list("t9/1", items, first);
    let lists = [
        Settings::default(),
        user(&["1", "——", "^", "……", "~", ":", ";"], First::Default),
        user(&["~", "@", "\\"], First::Default),
        user(&[":", ";", "~", "^", "@"], First::Default),
        user(&["1", ":", ";", "~", "^", "@", ".", ","], First::Literal("~".into())),
        user(&["1", ":", ";", "~", "^", "@", ".", ",", "?", "!", "-", "+"], First::Default),
    ];
    let mut screens: Vec<(String, Env)> = [320.0, 360.0, 375.0, 393.0, 411.0, 430.0]
        .map(|dp| {
            let mut env = forms::block();
            env.width = dp * env.density;
            (format!("{dp}"), env)
        })
        .into();
    screens.extend(forms::all().into_iter().map(|(name, env)| (name.to_string(), env)));
    for (name, env) in &screens {
        // the iPhone's keyboard has its bar alone above the 1, for one row
        for above in [300.0, 48.0] {
            for (list, chinese) in lists.iter().flat_map(|l| [(l, true), (l, false)]) {
                let (rows, under) = ones_popup(&forms::env("nine", env), &mut list.on(NINE), chinese, above);
                let face = one(list.clone(), chinese, "", None);
                let seen: Vec<String> = rows.concat().into_iter().filter(|i| i != "1").collect();
                assert!(!face.is_empty());
                assert_eq!(face, seen[..face.len()], "{name}, {above} above: {rows:?} round {under}");
            }
        }
    }
    let mut env = forms::block();
    env.width = 360.0 * env.density;
    let (rows, _) = ones_popup(&forms::env("nine", &env), &mut Settings::default().on(NINE), true, 300.0);
    assert_eq!(rows[0], ["：", "；", "1", "～", "……"]);
    let (rows, _) = ones_popup(&forms::env("nine", &env), &mut Settings::default().on(NINE), true, 48.0);
    assert_eq!(
        rows.concat(),
        ["：", "；", "1", "～", "……", "。", "@", "、", "“", "-"],
        "one row of all, as two are read"
    );
}

// @Uat("KB-83")
#[test]
fn a_key_shows_what_it_types_as_the_punctuation_is_turned_with_no_reopening() {
    for board in COMMAS.into_iter().chain([NINE]) {
        let mut on = Settings::default().first_up("fn/comma").on(board);
        // there and back on the keyboard as it stands
        for (chinese, shown) in [(true, "。"), (false, "."), (true, "。")] {
            let k = key(&mut on, "fn/comma", chinese);
            let (items, focused) = held(&k);
            assert_eq!([shown; 3], [items[0], focused, k.first_shown.as_deref().unwrap()], "{}", board.0);
            assert_eq!(symbol(shown), k.up_mark, "{}", board.0);
        }
    }
}

// @Uat("KB-77")
#[test]
fn the_nine_keys_five_types_its_letters_and_the_symbol_added() {
    let settings =
        Settings::default().list("t9/5", &["J", "K", "L", "5", "j", "k", "l", "#", "(", ")", "%"], First::Default);
    let pinyin = key(&mut settings.on(NINE), "t9/5", false);
    let items = held(&pinyin).0;
    assert!(["J", "K", "L", "5", "j", "k", "l", "%"].iter().all(|i| items.contains(i)), "{items:?}");
}

// @Uat("KB-79")
#[test]
fn a_fourteen_keys_first_is_its_corner_and_the_full_keyboards_is_not_its() {
    let settings = Settings::default().list("g14/qw", &["!"], First::Literal("!".into())).first_up("g14/qw");
    let qw = key(&mut settings.on(K14), "g14/qw", true);
    assert_eq!((Some("！"), symbol("！")), (qw.first_shown.as_deref(), qw.up_mark.clone()));
    let as_built_in = key(&mut Settings::default().on(K14), "g14/qw", true);
    let settings = Settings::default().list("full/q", &["?"], First::Literal("?".into()));
    assert_eq!(as_built_in, key(&mut settings.on(K14), "g14/qw", true));
}

// @Uat("KB-03")
#[test]
fn a_letter_swiped_up_types_the_digit_in_its_corner() {
    let mut on = Settings::default().on(FULL);
    for chinese in [true, false] {
        let w = key(&mut on, "full/w", chinese);
        assert_eq!((&SwipeSlot::First, Some("2")), (&w.swipe.up, w.first_shown.as_deref()));
        assert_eq!(Some("2"), w.corner.as_deref());
    }
}

// @Uat("KB-04", "KB-06")
#[test]
fn a_letters_corner_is_what_its_long_press_types_let_go() {
    let mut on = Settings::default().on(FULL);
    assert_eq!("3", held(&key(&mut on, "full/e", true)).1);
    for (name, chinese, english) in [("full/m", "、", "\\"), ("full/v", "？", "?")] {
        assert_eq!(Some(chinese), key(&mut on, name, true).corner.as_deref());
        assert_eq!(Some(english), key(&mut on, name, false).corner.as_deref());
    }
}

/// q's long press, one item of it with its mark, and what it types.
fn marked(items: &[&str], item: &str, mark: ItemMark, first: First) -> Settings {
    let mut list = UserList::set(items.iter().map(|i| i.to_string()).collect(), first);
    list.marks.push((item.into(), mark));
    Settings { lists: vec![(KeyId::of("full/q"), list)], ..Default::default() }
}

fn typed(on: &KeyResolver, key: &ResolvedKey, at: usize) -> String {
    let Some(KeyPopup::Items { items, templates, .. }) = &key.popup else { panic!("no long press") };
    on.output(&items[at], templates.get(at).and_then(|t| t.as_deref()))
}

// @Uat("KB-93")
#[test]
fn an_item_of_variables_shows_and_types_todays() {
    let day = "${weekday_cn}";
    let mut on = marked(&["1", day], day, ItemMark::Variables, First::Default).on(FULL);
    let q = key(&mut on, "full/q", true);
    assert_eq!(vec!["1", "六"], held(&q).0);
    assert_eq!("六", typed(&on, &q, 1));
}

// @Uat("KB-95")
#[test]
fn variables_not_marked_are_typed_as_written_and_filled_in_ones_as_they_are() {
    let mut on = marked(&["$year", "x$month.$day"], "x$month.$day", ItemMark::Variables, First::Default).on(FULL);
    let q = key(&mut on, "full/q", true);
    assert_eq!(vec!["$year", "x11.14"], held(&q).0, "its . no 。");
    assert_eq!(("$year", "x11.14"), (&typed(&on, &q, 0)[..], &typed(&on, &q, 1)[..]));
    let q = on.resolve(&KeyId::of("full/q"), &KeyState { caps: true, ..state(true) });
    assert_eq!(vec!["$YEAR", "x11.14"], held(&q).0);
}

// @Uat("KB-97")
#[test]
fn a_first_of_variables_is_swiped_as_todays() {
    let date = "$month月$day日";
    let mut on = marked(&["1", date], date, ItemMark::Variables, First::Literal(date.into())).on(FULL);
    let q = key(&mut on, "full/q", true);
    let first = q.first.as_ref().expect("a first");
    assert_eq!("11月14日", on.output(first, q.first_template.as_deref()));
}

// @Uat("KB-98", "KB-100")
#[test]
fn a_mark_kept_as_it_is_shows_and_types_so_the_others_as_ever() {
    let mut on = marked(&[".", "?"], ".", ItemMark::AsIs, First::Default).on(FULL);
    let q = key(&mut on, "full/q", true);
    assert_eq!(vec![".", "？"], held(&q).0);
    use youmo_board::key_output::KeyOutput;
    let Some(KeyPopup::Items { items, .. }) = &q.popup else { panic!("no long press") };
    // as text, past the engine's punctuation; the other a key, which it turns
    assert_eq!(
        [Some(KeyOutput::Text(".".into())), Some(KeyOutput::Press("?".into()))],
        [KeyOutput::of(&items[0]), KeyOutput::of(&items[1])]
    );
}

// @Uat("KB-94")
#[test]
fn a_swipes_text_of_variables_shows_the_time_now_and_as_written_without_the_mark() {
    for (ticked, shown) in [(true, "23:16"), (false, "${fullhour}:${minute}")] {
        let slot = SwipeSlot::text("${fullhour}:${minute}".into(), ticked, None);
        let mut slots = SwipeSlots::default();
        slots.set("full/w", false, slot.clone());
        let nodes = vec![("full/w".to_string(), Default::default())];
        let clock = Box::new(|| Now::new(2026, 11, 14, 23, 16, 0));
        let mut on = KeyResolver::new(KeyboardVariant::new(Form::Full), KeyLists::default(), slots, nodes, clock);
        let w = key(&mut on, "full/w", true);
        assert_eq!(slot, w.swipe.down);
        let MarkContent::Text { text, .. } = &w.down_mark else { panic!("{:?}", w.down_mark) };
        assert_eq!(shown, text);
    }
}

// @Uat("T9-29")
#[test]
fn the_nine_keys_five_with_its_symbols_deleted_keeps_its_letters_and_reset_has_them_back() {
    let sorted = |settings: Settings| {
        let k = key(&mut settings.on(NINE), "t9/5", true);
        let mut items: Vec<String> = held(&k).0.iter().map(|i| i.to_string()).collect();
        items.sort();
        items
    };
    let letters = ["5", "J", "K", "L", "j", "k", "l"];
    let deleted = Settings::default().list("t9/5", &["J", "K", "L", "5", "j", "k", "l"], First::Default);
    assert_eq!(letters.map(String::from).to_vec(), sorted(deleted));
    let built_in = sorted(Settings::default());
    assert!(["#", "（", "）"].iter().all(|s| built_in.contains(&s.to_string())), "{built_in:?}");
}

// @Uat("PY-84")
#[test]
fn the_fourteen_keys_and_their_corners() {
    let read = |name: &str| built_in::layout(name).expect("a built-in layout");
    let fragments = vec![("grouped-bottom".to_string(), ok(reader::fragment(read("grouped-bottom"))))];
    let names: Vec<String> =
        default_marks::nodes(&ok(reader::layout(read("k14"))), &fragments).into_iter().map(|(name, _)| name).collect();
    let rows = [
        "g14/qw",
        "g14/er",
        "g14/ty",
        "g14/ui",
        "g14/op",
        "g14/as",
        "g14/df",
        "g14/gh",
        "g14/jk",
        "g14/l",
        "fn/separator",
        "g14/zx",
        "g14/cv",
        "g14/bn",
        "g14/m",
        "fn/backspace",
        "fn/symbols",
        "fn/numbers",
        "fn/comma",
    ];
    assert_eq!(rows, names[..rows.len()]);
    assert!(!names.iter().any(|n| n == "fn/shift"));
    let mut on = Settings::default().on(K14);
    let corners: Vec<String> = rows
        .into_iter()
        .filter(|n| n.starts_with("g14/"))
        .map(|n| key(&mut on, n, true).corner.clone().expect("a corner"))
        .collect();
    assert_eq!("1234567890～！@？", corners.concat());
}

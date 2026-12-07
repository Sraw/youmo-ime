//! Kotlin layout/KeyDataTest: what a theme's layout writes of a key held or swiped gives way to the app's key of its
//! name; a user's layout keeps it.
mod common;
use common::forms::{self, fragments};
use common::{ok, portrait, test_data};
use std::collections::HashMap;
use youmo_scene::engine::env::Input;
use youmo_scene::engine::expand::{self, Item};
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::keys::{Form, KeyId, default_marks, key_defaults};
use youmo_scene::kt::{OMap, oget};
use youmo_scene::layout::key_data::{self, Board, Held, Ignored, KeyDataResult, Mode};
use youmo_scene::layout::model::{Fragment, Key, KeyAttrs, Layout, Part, Popup, Text};
use youmo_scene::layout::{reader, writer};

fn read(text: &str) -> Layout {
    ok(reader::layout(text))
}

fn keys(l: &Layout, frags: &OMap<String, Fragment>) -> HashMap<String, Key> {
    let rows = l.parts.iter().filter_map(|p| match p {
        Part::Row(r) => Some(r),
        Part::Include(_) => None,
    });
    rows.chain(frags.iter().flat_map(|(_, f)| f.rows.iter()))
        .flat_map(|r| r.cells.iter())
        .filter_map(|c| match c {
            youmo_scene::layout::model::Cell::Key(k) => Some((k.id.clone(), k.clone())),
            _ => None,
        })
        .collect()
}

fn keys_of(r: &KeyDataResult) -> HashMap<String, Key> {
    keys(&r.layout, &Vec::new())
}

fn act(a: &KeyAttrs, name: &str) -> Option<String> {
    oget(&a.actions, name).cloned()
}

fn of(id: &str, l: &Layout, frags: &OMap<String, Fragment>, mode: Mode) -> KeyDataResult {
    key_data::of(id, l, frags, mode, l.based_on.as_deref(), None)
}

fn pack_with(id: &str, text: &str, frags: &OMap<String, Fragment>) -> KeyDataResult {
    of(id, &read(text), frags, Mode::Pack)
}

fn pack(id: &str, text: &str) -> KeyDataResult {
    pack_with(id, text, &Vec::new())
}

fn whats(r: &KeyDataResult) -> Vec<&str> {
    r.ignored.iter().map(|i| i.what.as_str()).collect()
}

fn k17() -> String {
    test_data("mint-k17/layouts/k18.xml")
}

fn nodes(r: &KeyDataResult) -> OMap<String, key_defaults::NodeFacts> {
    default_marks::nodes(&r.layout, &r.fragments)
}

fn shortcuts(l: &Layout, frags: &OMap<String, Fragment>, based_on: Option<&str>) -> OMap<String, MarkContent> {
    default_marks::shortcuts(
        &default_marks::variant_of(l, based_on),
        &Vec::new(),
        true,
        &default_marks::nodes(l, frags),
    )
}

fn row_texts(l: &Option<youmo_scene::keys::DefaultList>) -> Vec<String> {
    l.as_ref().unwrap().row.iter().map(|i| i.text.clone()).collect()
}

fn strs(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_key_of_the_apps_name_takes_the_apps_whatever_the_theme_writes() {
    let q = keys(&forms::layout("qwerty"), &Vec::new());
    let text = test_data("qwerty.xml").replace(
        "send=\"e\"",
        "send=\"e\" alt=\"9\" swipe-up=\"commit:ee\" swipe-down=\"x\" long-press=\"y\" double-tap=\"z\"",
    );
    let r = pack("qwerty", &text);
    let e = &keys_of(&r)["e"];
    assert_eq!(None, e.attrs.alt);
    assert_eq!(vec![("send".to_string(), "e".to_string())], e.attrs.actions);
    assert_eq!(vec!["alt", "long-press", "swipe-up", "swipe-down", "double-tap"], whats(&r));
    assert!(r.ignored.iter().all(|i| i.file == "qwerty" && i.line == q["e"].line));
    let no_lock = pack("qwerty", &text.replace("double-tap=\"caps:lock\"", ""));
    assert_eq!(Some("caps:lock".into()), act(&keys_of(&no_lock)["shift"].attrs, "double-tap"));
    assert!(!no_lock.ignored.iter().any(|i| i.what == "double-tap" && i.line == q["shift"].line));
}

#[test]
fn what_is_written_as_the_app_has_it_is_no_notice_and_the_tap_and_look_stay() {
    let r = pack("qwerty", &test_data("qwerty.xml"));
    assert_eq!(Vec::<Ignored>::new(), r.ignored);
    let q = keys(&forms::layout("qwerty"), &Vec::new());
    for (id, k) in keys_of(&r) {
        assert_eq!(q[&id].attrs.actions, k.attrs.actions, "{id}");
        assert_eq!(q[&id].popup, k.popup, "{id}");
    }
}

#[test]
fn repeat_and_swipe_axis_are_the_layouts() {
    let text = test_data("zhuyin.xml")
        .replace("repeat=\"true\"", "repeat=\"false\"")
        .replace("swipe-axis=\"both\"", "swipe-axis=\"vertical\"");
    let bs = &keys_of(&pack("zhuyin", &text))["backspace"];
    assert_eq!(Some("false".into()), act(&bs.attrs, "repeat"));
    assert_eq!(Some("vertical".into()), act(&bs.attrs, "swipe-axis"));
}

#[test]
fn defaults_written_reach_no_key() {
    let text = test_data("zhuyin.xml")
        .replace("<defaults kind=\"letter\"", "<defaults kind=\"letter\" swipe-up=\"commit:zz\" alt=\"Z\"");
    let r = pack("zhuyin", &text);
    assert_eq!(None, r.layout.defaults.alt);
    assert!(r.layout.defaults.actions.is_empty());
    let k = &keys_of(&r)["1"];
    assert_eq!(None, k.attrs.over(&r.layout.defaults).alt);
    assert_eq!(None, act(&k.attrs.over(&r.layout.defaults), "swipe-up"));
    assert!(r.ignored.iter().any(|i| i.what == "swipe-up"));
}

#[test]
fn a_themes_zhuyin_keys_are_held_as_the_apps_what_it_writes() {
    let text = test_data("zhuyin.xml")
        .replace("shortcut=\"zyfull/1\"", "shortcut=\"zyfull/1\" swipe-up=\"commit:ㄅㄅ\" alt=\"!\"")
        .replace("shortcut=\"zyfull/2\"", "shortcut=\"mine/2\" swipe-up=\"commit:ㄉㄉ\"");
    let r = pack("zhuyin", &text);
    let k = keys_of(&r);
    let app = keys(&forms::layout("zhuyin"), &Vec::new());
    assert_eq!(app["1"].attrs.actions, k["1"].attrs.actions);
    assert_eq!(None, act(&k["2"].attrs, "swipe-up"));
    assert_eq!(None, k["1"].attrs.alt);
    let facts = nodes(&r);
    let app_facts = default_marks::nodes(&forms::layout("zhuyin"), &Vec::new());
    let v = default_marks::variant_of(&r.layout, None);
    let id = KeyId("zyfull/1".into());
    assert_eq!(
        key_defaults::of(Some(&id), &v, oget(&app_facts, "zyfull/1").unwrap(), false),
        key_defaults::of(Some(&id), &v, oget(&facts, "zyfull/1").unwrap(), false)
    );
    assert_eq!(None, oget(&facts, "zyfull/1").unwrap().layout_first);
    assert_eq!(3, r.ignored.len());
}

#[test]
fn a_listed_boards_own_name_keeps_what_it_writes_the_apps_take_the_apps() {
    let text = test_data("qwerty.xml")
        .replace("shortcut=\"full/e\"", "shortcut=\"mine/e\" swipe-up=\"commit:ee\" alt=\"E\"")
        .replace("send=\"r\"", "send=\"r\" swipe-up=\"commit:rr\"");
    let r = pack("qwerty", &text);
    let k = keys_of(&r);
    assert_eq!(Some("commit:ee".into()), act(&k["e"].attrs, "swipe-up"));
    assert_eq!(Some(Text::Literal("E".into())), k["e"].attrs.alt);
    assert_eq!(None, act(&k["r"].attrs, "swipe-up"));
    assert_eq!(vec!["swipe-up"], whats(&r));
}

#[test]
fn a_key_of_no_name_takes_the_apps_of_its_id_on_its_board() {
    let text = test_data("qwerty.xml").replace("<item text=\".com\"/>", "<item text=\".io\"/>");
    assert_ne!(test_data("qwerty.xml"), text);
    let r = pack("qwerty", &text);
    assert_eq!(keys(&forms::layout("qwerty"), &Vec::new())["domain"].popup, keys_of(&r)["domain"].popup);
    assert_eq!(vec!["popup"], whats(&r));
    let extra = test_data("zhuyin.xml")
        .replace("<key id=\"1\"", "<key id=\"mine\" label=\"x\" send=\"x\" swipe-up=\"commit:xx\"/><key id=\"1\"");
    assert_eq!(None, act(&keys_of(&pack("zhuyin", &extra))["mine"].attrs, "swipe-up"));
    let own = of("zhuyin", &read(&extra), &Vec::new(), Mode::Own);
    assert_eq!(Some("commit:xx".into()), act(&keys_of(&own)["mine"].attrs, "swipe-up"));
    assert!(own.ignored.is_empty());
}

#[test]
fn a_062_number_boards_sign_keys_still_take_nothing_written_held_or_swiped() {
    let text = test_data("layout-check/number-062.xml")
        .replace("<key id=\"+\"", "<key id=\"+\" swipe-up=\"commit:x\"")
        .replace("<key id=\"#\"", "<key id=\"#\" long-press=\"commit:y\"");
    let r = pack("number", &text);
    assert_eq!(None, act(&keys_of(&r)["+"].attrs, "swipe-up"));
    assert_eq!(None, act(&keys_of(&r)["#"].attrs, "long-press"));
    assert_eq!(vec!["swipe-up", "long-press"], whats(&r));
    let own = of(
        "my-number",
        &read(&text.replacen("id=\"number\"", "id=\"my-number\" based-on=\"number\"", 1)),
        &Vec::new(),
        Mode::Own,
    );
    assert_eq!(None, act(&keys_of(&own)["+"].attrs, "swipe-up"));
}

fn held(s: &str) -> Held {
    Held { actions: vec![("swipe-up".into(), s.into())], ..Default::default() }
}

fn board(popups: bool, named: &[(&str, &str)], unnamed: &[(&str, &str)]) -> Board {
    Board {
        popups,
        named: named.iter().map(|(k, v)| (k.to_string(), held(v))).collect(),
        unnamed: unnamed.iter().map(|(k, v)| (k.to_string(), held(v))).collect(),
        places: Vec::new(),
    }
}

/// Kotlin's `replace(Regex("<start[^>]*>end"), with)`, once.
fn replace_tag(text: &str, start: &str, end: &str, with: &str) -> String {
    let i = text.find(start).unwrap();
    let close = i + start.len() + text[i + start.len()..].find('>').unwrap() + 1;
    assert!(text[close..].starts_with(end));
    format!("{}{with}{}", &text[..i], &text[close + end.len()..])
}

#[test]
fn the_lookup_order_on_a_board_that_reads() {
    // by id, in id order, as the app's are
    let app = vec![
        ("a".to_string(), board(true, &[("n/1", "a")], &[])),
        ("b".to_string(), board(false, &[("n/1", "b"), ("n/2", "b")], &[("kk", "b-k")])),
        ("qwerty".to_string(), board(true, &[("n/1", "q"), ("n/2", "q"), ("n/3", "q")], &[])),
        ("zhuyin".to_string(), board(true, &[("n/3", "z"), ("n/4", "z")], &[])),
    ];
    let text = replace_tag(
        &test_data("emoji-search.xml"),
        "<key id=\"q\"",
        "<popup from=\"none\"/></key>",
        "<key id=\"k1\" label=\"1\" shortcut=\"n/1\"/><key id=\"k2\" label=\"2\" shortcut=\"n/2\"/><key id=\"k3\" label=\"3\" shortcut=\"n/3\"/><key id=\"k4\" label=\"4\" shortcut=\"n/4\"/><key id=\"kk\" label=\"k\" swipe-up=\"commit:mine\"/><key id=\"k5\" label=\"5\" shortcut=\"n/5\" swipe-up=\"commit:own\"/>",
    );
    let l = read(&text);
    let on =
        |id: &str, mode: Mode, based_on: Option<&str>| key_data::of_in(id, &l, &Vec::new(), mode, based_on, None, &app);
    let own = keys_of(&on("x", Mode::Own, Some("b")));
    let ids = ["k1", "k2", "k3", "k4", "kk", "k5"];
    assert_eq!(
        vec![Some("b"), Some("b"), Some("q"), Some("z"), Some("b-k"), Some("commit:own")]
            .into_iter()
            .map(|s| s.map(String::from))
            .collect::<Vec<_>>(),
        ids.iter().map(|i| act(&own[*i].attrs, "swipe-up")).collect::<Vec<_>>()
    );
    let on_a = keys_of(&on("a", Mode::Own, Some("b")));
    assert_eq!(Some("a".into()), act(&on_a["k1"].attrs, "swipe-up"));
    assert!(!on("x", Mode::Own, Some("b")).layout.popups);
    assert_eq!(None, act(&keys_of(&on("x", Mode::Pack, None))["k5"].attrs, "swipe-up"));
}

#[test]
fn a_variant_of_a_name_of_its_own_looks_that_name_up_any_other_follows_its_key() {
    let text = test_data("nine.xml").replace(
        "<variant when=\"composing\" label=\"分词\"/>",
        "<variant when=\"composing\" label=\"分词\" swipe-up=\"commit:v\"/>",
    );
    let r = pack("nine", &text);
    let v: Vec<_> = keys_of(&r).into_values().flat_map(|k| k.variants).collect();
    assert!(!v.is_empty());
    assert!(v.iter().all(|v| act(&v.attrs, "swipe-up").is_none()));
    assert!(r.ignored.iter().any(|i| i.what == "swipe-up"));
}

#[test]
fn a_nine_key_named_by_the_reader_takes_the_apps_of_that_name() {
    // named t9/2 as it is read, before the app's is put in
    let text = test_data("nine.xml").replace(" shortcut=\"t9/2\"", "");
    let r = pack("nine", &text);
    let two = &keys_of(&r)["2"];
    assert_eq!(Some("t9/2".into()), two.attrs.shortcut);
    assert_eq!(Some(Popup { from: "nine".into(), preset: None, items: Vec::new(), options: Vec::new() }), two.popup);
}

#[test]
fn the_zhuyin_nine_groups_long_press_follows_the_label_the_layout_shows() {
    let text = test_data("zhuyin-nine.xml").replace("label=\"ㄅㄉㄚ\"", "label=\"ㄆㄊㄛ\"");
    let r = pack("zhuyin-nine", &text);
    let n = nodes(&r);
    let facts = oget(&n, "zy9/1").unwrap();
    let list =
        key_defaults::of(Some(&KeyId("zy9/1".into())), &default_marks::variant_of(&r.layout, None), facts, false);
    assert_eq!(strs(&["ㄆ", "ㄊ", "ㄛ"]), row_texts(&list));
}

#[test]
fn a_group_keys_corner_is_the_apps_key_of_its_names_not_of_its_place() {
    // JK merged into H, so every key after it is one place earlier; the corners stay each name's
    let r = pack_with("k18", &k17(), &fragments());
    let got = shortcuts(&r.layout, &r.fragments, None);
    let app = shortcuts(&forms::layout("k18"), &fragments(), None);
    for n in ["g18/h", "g18/l", "g18/z", "g18/xc", "g18/v", "g18/bn", "g18/m"] {
        let up = format!("{n}:up");
        assert_eq!(oget(&app, up.as_str()), oget(&got, up.as_str()), "{n}");
    }
    assert_eq!(Some(&MarkContent::Symbol("-".into())), oget(&got, "g18/l:up"));
    assert_eq!(Vec::<Ignored>::new(), r.ignored);
    let other = pack_with("k18", &k17().replace("alt=\"{punct:-}\"", "alt=\"{punct:(}\""), &fragments());
    assert_eq!(vec!["alt"], whats(&other));
    let n = nodes(&r);
    let list = key_defaults::of(
        Some(&KeyId("g18/h".into())),
        &default_marks::variant_of(&r.layout, None),
        oget(&n, "g18/h").unwrap(),
        false,
    );
    assert_eq!(strs(&["H", "J", "K", "(", "h", "j", "k"]), row_texts(&list));
}

// a grouped layout based on qwerty has the 18 keys' shape, its own family's, not its based-on's
#[test]
fn a_group_keys_corner_is_judged_by_its_own_familys_shape_not_its_based_ons() {
    let l = read(&k17().replace("id=\"k18\"", "id=\"my-k17\" based-on=\"qwerty\""));
    let frags = fragments();
    let shaped = key_data::of("my-k17", &l, &frags, Mode::Own, l.based_on.as_deref(), Some("k18"));
    assert_eq!(Vec::<Ignored>::new(), shaped.ignored);
    assert!(
        of("my-k17", &l, &frags, Mode::Own).ignored.iter().any(|i| i.what == "alt"),
        "by qwerty's shape: the 14 keys' corners"
    );
}

#[test]
fn a_group_key_of_a_name_of_its_own_has_no_corner_of_the_apps() {
    let text = k17().replace("shortcut=\"g18/h\"", "shortcut=\"k17/hjk\"");
    let own = key_data::of("x", &read(&text), &fragments(), Mode::Own, Some("k18"), None);
    let marks = shortcuts(&own.layout, &own.fragments, Some("k18"));
    assert_eq!(Some(&MarkContent::Symbol("(".into())), oget(&marks, "k17/hjk:up"));
    let bare_text = text.replace("alt=\"{punct:(}\" letters=\"hjk\" swipe-up=\"(\"", "letters=\"hjk\"");
    assert_ne!(text, bare_text);
    let bare = key_data::of("x", &read(&bare_text), &fragments(), Mode::Own, Some("k18"), None);
    assert_eq!(Some(-1), keys_of(&bare)["r2c4"].place);
    assert_eq!(Some(&MarkContent::Empty), oget(&shortcuts(&bare.layout, &bare.fragments, Some("k18")), "k17/hjk:up"));
}

#[test]
fn the_18_keys_are_told_by_the_board_a_layout_is_of() {
    let l = read(&k17().replace("id=\"k18\"", "id=\"t1a2b3c4d-k18\""));
    assert_eq!(Form::Grouped14, default_marks::variant_of(&l, None).form);
    assert_eq!(Form::Grouped18, default_marks::variant_of(&l, Some("k18")).form);
    assert_eq!(Form::Grouped14, default_marks::variant_of(&l, Some("qwerty")).form);
    assert_eq!(Form::Grouped18, default_marks::variant_of(&forms::layout("k18"), None).form);
}

#[test]
fn a_keyboards_popups_is_the_apps() {
    let text = test_data("zhuyin.xml").replace("family=\"zhuyin\"", "family=\"zhuyin\" popups=\"off\"");
    assert_ne!(test_data("zhuyin.xml"), text);
    let r = pack("zhuyin", &text);
    assert!(r.layout.popups);
    assert_eq!(vec![Ignored { file: "zhuyin".into(), line: 0, what: "popups".into(), key: String::new() }], r.ignored);
    assert!(!pack("emoticon", &test_data("emoticon.xml").replace("popups=\"off\"", "")).layout.popups);
}

#[test]
fn a_key_of_its_own_name_keeps_what_its_defaults_give_it() {
    // the defaults are cleared, so what they give a key keeping its own is put on the key
    let text = test_data("qwerty.xml")
        .replace("<defaults kind=\"letter\"", "<defaults kind=\"letter\" swipe-up=\"commit:zz\" alt=\"Z\"")
        .replace("shortcut=\"full/e\"", "shortcut=\"mine/e\"");
    assert_ne!(test_data("qwerty.xml"), text.replace("shortcut=\"mine/e\"", "shortcut=\"full/e\""));
    let r = pack("qwerty", &text);
    let e = keys_of(&r)["e"].attrs.over(&r.layout.defaults);
    assert_eq!(Some("commit:zz".into()), act(&e, "swipe-up"));
    assert_eq!(Some(Text::Literal("Z".into())), e.alt);
    assert_eq!(None, act(&keys_of(&r)["r"].attrs.over(&r.layout.defaults), "swipe-up"));
}

#[test]
fn a_users_new_names_defaults_are_what_its_layout_writes() {
    let text = test_data("qwerty.xml").replacen("id=\"qwerty\"", "id=\"mine\" based-on=\"qwerty\"", 1).replace(
        "</keyboard>",
        concat!(
            "<row><key id=\"ha\" label=\"哈\" send=\"commit:哈\" shortcut=\"mine/ha\" swipe-up=\"commit:哈哈\" swipe-down=\"commit:呵\">",
            "<popup from=\"list\"><item text=\"嘿\"/><item text=\"嗨\"/></popup></key>",
            "<key id=\"lit\" label=\"L\" send=\"commit:l\" shortcut=\"mine/lit\" alt=\"$year\"/>",
            "<key id=\"xy\" label=\"{group:xy}\" letters=\"xy\" shortcut=\"mine/xy\"/></row>\n</keyboard>"
        ),
    );
    let r = key_data::of("mine", &read(&text), &Vec::new(), Mode::Own, Some("qwerty"), None);
    assert_eq!(Vec::<Ignored>::new(), r.ignored, "a new name's own: nothing told");
    let variant = default_marks::variant_of(&r.layout, Some("qwerty"));
    let n = nodes(&r);
    let list =
        |name: &str| key_defaults::of(Some(&KeyId(name.into())), &variant, oget(&n, name).unwrap(), false).unwrap();
    let ha = list("mine/ha");
    assert_eq!(Some("哈哈".to_string()), ha.first.as_ref().map(|i| i.text.clone()));
    assert_eq!(
        strs(&["哈哈", "嘿", "嗨"]),
        ha.symbols.iter().map(|i| i.text.clone()).collect::<Vec<_>>(),
        "the first, then the <popup>'s"
    );
    assert_eq!(Some("commit:呵".into()), act(&keys_of(&r)["ha"].attrs.over(&r.layout.defaults), "swipe-down"));
    assert_eq!(Some("$year".to_string()), list("mine/lit").first.map(|i| i.text));
    let xy = list("mine/xy");
    assert_eq!(strs(&["X", "Y", "x", "y"]), xy.row.iter().map(|i| i.text.clone()).collect::<Vec<_>>());
    assert_eq!(None, xy.first);
    assert_eq!(Some("1".to_string()), list("full/q").first.map(|i| i.text));
}

#[test]
fn a_variant_of_the_apps_name_on_a_key_of_its_own_is_the_apps() {
    let text = test_data("qwerty.xml").replace(
        "<key id=\"q\" label=\"{case:q}\" send=\"q\" shortcut=\"full/q\"><variant when=\"roots\" label=\"{root:q}\"/></key>",
        concat!(
            "<key id=\"q\" label=\"{case:q}\" send=\"q\" shortcut=\"mine/q\"><variant when=\"roots\" label=\"{root:q}\" shortcut=\"full/w\" swipe-up=\"commit:w\"/>",
            "<variant when=\"ime=english\" label=\"Q\" shortcut=\"mine/qq\" swipe-up=\"commit:qq\"/><variant when=\"composing\" label=\"q\" swipe-up=\"commit:u\"/></key>"
        ),
    );
    assert_ne!(test_data("qwerty.xml"), text);
    let r = pack("qwerty", &text);
    let v: Vec<Option<String>> = keys_of(&r)["q"].variants.iter().map(|v| act(&v.attrs, "swipe-up")).collect();
    assert_eq!(vec![None, Some("commit:qq".into()), Some("commit:u".into())], v);
    assert_eq!(vec!["swipe-up"], whats(&r));
}

fn laid(l: &Layout, frags: &OMap<String, Fragment>) -> OMap<String, (Key, KeyAttrs)> {
    let mut rows = Vec::new();
    for p in &l.parts {
        match p {
            Part::Row(r) => rows.push((r.clone(), l.defaults.clone())),
            Part::Include(i) => {
                let f = oget(frags, i.src.as_str()).unwrap();
                rows.extend(f.rows.iter().map(|r| (r.clone(), f.defaults.over(&l.defaults))));
            }
        }
    }
    let mut out: OMap<String, (Key, KeyAttrs)> = Vec::new();
    for (row, under) in rows {
        for c in &row.cells {
            if let youmo_scene::layout::model::Cell::Key(k) = c {
                youmo_scene::kt::oput(&mut out, k.id.clone(), (k.clone(), k.attrs.over(&row.defaults.over(&under))));
            }
        }
    }
    out
}

// a name written twice on a board with two data fails here
#[test]
fn every_board_of_the_apps_read_as_a_themes_is_the_same() {
    let all = fragments();
    for (b, _) in key_data::built_in_boards() {
        let l = read(&test_data(&format!("{b}.xml")));
        let frags: OMap<String, Fragment> = l
            .parts
            .iter()
            .filter_map(|p| match p {
                Part::Include(i) => Some((i.src.clone(), oget(&all, i.src.as_str()).unwrap().clone())),
                Part::Row(_) => None,
            })
            .collect();
        let r = of(b, &l, &frags, Mode::Pack);
        assert_eq!(Vec::<Ignored>::new(), r.ignored, "{b}");
        assert_eq!(l.popups, r.layout.popups, "{b}");
        let before = laid(&l, &frags);
        let after = laid(&r.layout, &r.fragments);
        let mut bk: Vec<&String> = before.iter().map(|(k, _)| k).collect();
        let mut ak: Vec<&String> = after.iter().map(|(k, _)| k).collect();
        bk.sort();
        ak.sort();
        assert_eq!(bk, ak, "{b}");
        for (id, (bkey, battrs)) in &before {
            let (k, attrs) = oget(&after, id.as_str()).unwrap();
            assert_eq!(battrs, attrs, "{b} {id}");
            assert_eq!(bkey.popup, k.popup, "{b} {id}");
            assert_eq!(bkey.menu, k.menu, "{b} {id}");
            let va = |k: &Key| k.variants.iter().map(|v| v.attrs.clone()).collect::<Vec<_>>();
            assert_eq!(va(bkey), va(k), "{b} {id}");
        }
    }
}

#[test]
fn a_layout_made_again_keeps_all_but_what_it_is_made_with() {
    let l = read(&test_data("number.xml"));
    let again = l.with(KeyAttrs::default(), Vec::new(), true);
    assert_eq!(
        (&l.id, &l.name, &l.family, l.columns, l.on_split, l.preview),
        (&again.id, &again.name, &again.family, again.columns, again.on_split, again.preview)
    );
    assert!(again.parts.is_empty() && again.popups);
    assert_eq!(l.preview, pack("number", &test_data("number.xml")).layout.preview);
}

#[test]
fn a_layout_of_its_own_keeps_what_it_is_based_on_its_meta_and_pads_through_key_data() {
    let text = test_data("number.xml").replacen("<keyboard ", "<keyboard based-on=\"number\" pads=\"full\" ", 1);
    let end = text.find("<keyboard ").unwrap();
    let end = end + text[end..].find('>').unwrap() + 1;
    let text = format!("{}<meta author=\"me\" version=\"2\" min-app=\"0.6.1\"/>{}", &text[..end], &text[end..]);
    let l = read(&text);
    assert_eq!(Some("number"), l.based_on.as_deref());
    assert_eq!(Some("me"), l.meta.as_ref().and_then(|m| m.author.as_deref()));
    assert_eq!(Some("0.6.1"), l.meta.as_ref().and_then(|m| m.min_app.as_deref()));
    let r = of("t1-number", &l, &Vec::new(), Mode::Own);
    assert_eq!((&l.based_on, &l.meta, &l.pads), (&r.layout.based_on, &r.layout.meta, &r.layout.pads));
    assert_eq!(Some(strs(&["full"])), r.layout.pads);
}

#[test]
fn a_grouped_layout_of_its_own_is_told_by_what_it_is_based_on() {
    let l = read(&test_data("k18.xml").replacen("<keyboard ", "<keyboard based-on=\"k18\" ", 1).replacen(
        "id=\"k18\"",
        "id=\"t1-k18\"",
        1,
    ));
    assert_eq!("t1-k18", l.id);
    assert_eq!(Form::Grouped18, default_marks::variant_of(&l, None).form);
}

#[test]
fn a_key_of_its_own_name_keeps_what_an_included_fragments_defaults_give_it() {
    let source = test_data("grouped-bottom.xml");
    let at = source.find("<fragment ").unwrap();
    let at = at + source[at..].find('>').unwrap() + 1;
    let bottom = format!("{}<defaults swipe-up=\"commit:zz\"/>{}", &source[..at], &source[at..])
        .replace("shortcut=\"symbols\"", "shortcut=\"mine/sym\"");
    let f = ok(reader::fragment(&bottom));
    assert_eq!(Some("commit:zz".into()), act(&f.defaults, "swipe-up"));
    let r = pack_with("k18", &test_data("k18.xml"), &vec![("grouped-bottom".into(), f)]);
    let g = oget(&r.fragments, "grouped-bottom").unwrap();
    let laid = keys(&Layout { parts: Vec::new(), ..r.layout.clone() }, &vec![("grouped-bottom".into(), g.clone())]);
    let under = |id: &str| laid[id].attrs.over(&g.defaults).over(&r.layout.defaults);
    assert_eq!(Some("commit:zz".into()), act(&under("symbols"), "swipe-up"));
    assert_eq!(None, act(&under("numbers"), "swipe-up"));
}

#[test]
fn a_group_keys_corner_written_only_as_the_corner_is_not_told() {
    let r = pack_with("k18", &k17().replace("swipe-up=\"keypad:1\"", "swipe-up=\"sym:1\""), &fragments());
    assert_eq!(vec!["swipe-up"], whats(&r));
}

fn shown(l: &Layout, input: Input) -> Vec<String> {
    let mut env = portrait();
    env.input = input;
    ok(expand::rows(l, &Vec::new(), &env, None))
        .into_iter()
        .flat_map(|r| r.items)
        .filter_map(|i| match i {
            Item::Key(k) => Some(k.key.id.clone()),
            _ => None,
        })
        .filter(|id| ["shift", "apostrophe", "lookup", "lookup-on"].contains(&id.as_str()))
        .collect()
}

// a pack written without `table-lookup` puts 拼 on every table: 五笔 must keep ⇧, not get a 拼 that does nothing
#[test]
fn an_older_packs_look_up_key_shows_where_the_apps_does() {
    let text = writer::write(&forms::layout("qwerty"))
        .replace("!table !composing, table !table-lookup", "!table !composing")
        .replace("table table-lookup ", "table ");
    assert!(!text.contains("table-lookup"));
    let l = pack("qwerty", &text).layout;
    let table = |t: &str| Input { ime: Some("table".into()), table: Some(t.into()), ..Input::default() };
    let rows = [
        ("五笔: z looks up, ⇧ stays", table("wbx"), "shift"),
        ("五笔 typing: still ⇧", Input { composing: true, ..table("wbx") }, "shift"),
        ("仓颉: 拼 in ⇧'s place", Input { table_look_up: true, ..table("cj") }, "lookup"),
        ("仓颉 looking up: 拼 on", Input { table_look_up: true, looking_up: true, ..table("cj") }, "lookup-on"),
        ("pinyin: ⇧", Input::default(), "shift"),
        ("pinyin typing: 分词", Input { composing: true, ..Input::default() }, "apostrophe"),
    ];
    for (why, input, key) in rows {
        assert_eq!(strs(&[key]), shown(&l, input), "{why}");
    }
}

// a pack's 拼 may come from an include whose own defaults name it: its Shift still gives way on the tables with one
#[test]
fn a_look_up_key_named_by_its_fragments_defaults_is_found() {
    let text = writer::write(&forms::layout("qwerty"))
        .replace("!table !composing, table !table-lookup", "!table !composing")
        .split('\n')
        .filter(|l| !l.contains("U+F0104") && !l.contains("id=\"lookup"))
        .collect::<Vec<_>>()
        .join("\n");
    let fragment = ok(reader::fragment(concat!(
        "<fragment xmlns=\"https://youmo-ime/layout/1\" id=\"mine\"><defaults role=\"lookup\"/>",
        "<row><key id=\"pin\" label=\"拼\" when=\"table\"/></row></fragment>"
    )));
    let r = pack_with("qwerty", &text, &vec![("mine".into(), fragment)]);
    let shift = &keys_of(&r)["shift"];
    assert_eq!(
        Some("!table !composing, table !table-lookup".to_string()),
        shift.condition.as_ref().map(|c| c.to_string())
    );
}

//! Kotlin keys/DefaultMarksTest: each board's default marks as the theme maker gets them, one file a board.
mod common;
use common::forms::{fragments, layout};
use common::{ok, test_data};
use std::cell::RefCell;
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::icons::SHORT_TEXT;
use youmo_scene::json::env_json;
use youmo_scene::keys::{KeyId, default_marks, key_defaults};
use youmo_scene::kt::{OMap, oget};
use youmo_scene::layout::model::Layout;
use youmo_scene::layout::reader;
use youmo_scene::parsed::Parsed;

const BOARDS: [&str; 7] = ["qwerty", "nine", "k14", "k18", "zhuyin", "zhuyin-nine", "number"];

fn shortcuts(l: &Layout, punctuation: &OMap<String, String>) -> OMap<String, MarkContent> {
    default_marks::shortcuts(
        &default_marks::variant_of(l, None),
        punctuation,
        true,
        &default_marks::nodes(l, &fragments()),
    )
}

fn marks(board: &str) -> OMap<String, MarkContent> {
    shortcuts(&layout(board), &Vec::new())
}

fn at(m: &OMap<String, MarkContent>, k: &str) -> MarkContent {
    oget(m, k).cloned().unwrap_or_else(|| panic!("no {k}"))
}

fn sym(s: &str) -> MarkContent {
    MarkContent::Symbol(s.into())
}

fn icon(s: &str) -> MarkContent {
    MarkContent::Icon(s.into())
}

// contract: data/default-marks/*.json, which the theme maker reads for its preview and export check
#[test]
fn every_boards_marks_are_as_recorded() {
    let failed: Vec<String> = BOARDS
        .iter()
        .filter(|b| default_marks::json(&marks(b)) != test_data(&format!("default-marks/{b}.json")))
        .map(|b| format!("default-marks/{b}.json differs"))
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn the_marks_are_as_the_app_drew_them() {
    let qwerty = marks("qwerty");
    assert_eq!(sym("1"), at(&qwerty, "full/q:up"));
    assert_eq!(icon("content-copy"), at(&qwerty, "full/c:down"));
    assert_eq!(MarkContent::Empty, at(&qwerty, "full/q:down"));
    assert_eq!(icon("cursor-move"), at(&qwerty, "fn/space:up"));
    assert_eq!(icon("delete-sweep"), at(&qwerty, "fn/backspace:up"));
    let nine = marks("nine");
    assert_eq!(sym("2"), at(&nine, "t9/2:up"));
    assert_eq!(sym("1"), at(&nine, "t9/1:up"));
    assert_eq!(icon("content-copy"), at(&nine, "t9/2:down"));
    let k14 = marks("k14");
    assert_eq!(sym("6"), at(&k14, "g14/as:up"));
    assert_eq!(sym("~"), at(&k14, "g14/zx:up"));
}

#[test]
fn a_mark_typed_as_a_key_is_shown_as_the_punctuation_maps_it() {
    let mapped = shortcuts(&layout("qwerty"), &vec![("@".into(), "＠".into())]);
    assert_eq!(sym("＠"), at(&mapped, "full/a:up"));
    // a keypad's digit is no punctuation's
    let nine = shortcuts(&layout("nine"), &vec![("2".into(), "x".into())]);
    assert_eq!(sym("2"), at(&nine, "t9/2:up"));
}

fn env_marks(marks_json: &str) -> Parsed<OMap<String, MarkContent>> {
    match env_json::read(&format!(r#"{{"width": 1080, "height": 700, "density": 2.625, "marks": {marks_json}}}"#)) {
        Parsed::Ok { value, warnings } => Parsed::Ok { value: value.marks.shortcuts, warnings },
        Parsed::Failed(p) => Parsed::Failed(p),
    }
}

#[test]
fn the_json_is_what_env_json_reads() {
    let marks = marks("k18");
    assert_eq!(marks, ok(env_marks(&default_marks::json(&marks))));
    let named: OMap<String, MarkContent> = vec![
        ("full/c:down".into(), MarkContent::text("复制", None, Some("content-copy".into()))),
        ("full/q:down".into(), MarkContent::text("现在…", None, None)),
        // a text slot's alias: a name though it has the plain sign
        (
            "full/w:down".into(),
            MarkContent::Text {
                text: "我的邮箱".into(),
                shorter: Some("邮箱".into()),
                shortest: None,
                sign: SHORT_TEXT.into(),
                named: true,
            },
        ),
        (
            "full/e:up".into(),
            MarkContent::Text {
                text: "回复".into(),
                shorter: None,
                shortest: None,
                sign: "reply".into(),
                named: false,
            },
        ),
    ];
    assert_eq!(
        named,
        ok(env_marks(&default_marks::json(&named))),
        "a command's name keeps its icon, an alias its shorter text and that it is a name"
    );
}

// what only a text's mark has, given with no text: the file's mistake, said, not dropped
#[test]
fn a_texts_parts_with_no_text_are_refused() {
    for mark in [
        r#"{"shorter": "x"}"#,
        r#"{"sign": "reply"}"#,
        r#"{"named": true}"#,
        r#"{"named": false}"#,
        r#"{"icon": "x", "named": false}"#,
    ] {
        let read = env_marks(&format!(r#"{{"shortcuts": {{"full/q:down": {mark}}}}}"#));
        assert!(matches!(read, Parsed::Failed(_)), "{mark}");
    }
}

#[test]
fn a_function_keys_bare_name_is_read_as_its_one_name() {
    let read = ok(env_marks(r#"{"shortcuts": {"space:up": {"icon": "x"}, "full/q:down": {}}}"#));
    assert_eq!(vec![("fn/space:up".to_string(), icon("x")), ("full/q:down".to_string(), MarkContent::Empty)], read);
}

// a user's layout's key of the app's name is the app's key: its long press and corner the app's board's node's,
// whatever letters it writes; a name of its own, what it writes
#[test]
fn a_users_key_of_the_apps_name_is_the_apps_key() {
    let mine = test_data("k18.xml")
        .replacen("id=\"k18\"", "id=\"my-k18\" based-on=\"k18\"", 1)
        .replace("letters=\"h\" shortcut=\"g18/h\"", "letters=\"hjk\" shortcut=\"g18/h\"")
        .replace("letters=\"we\" shortcut=\"g18/we\"", "letters=\"wex\" shortcut=\"my-k18/wex\"")
        .replace("</keyboard>", "<row><key id=\"h2\" label=\"H\" send=\"h\" shortcut=\"g18/h\"/></row>\n</keyboard>");
    let mine = ok(reader::layout(&mine));
    let frags = fragments();
    let app = default_marks::nodes(&layout("k18"), &frags);
    let written = default_marks::nodes(&mine, &frags);
    assert_eq!(Some("hjk".to_string()), oget(&written, "g18/h").unwrap().letters);
    let asked = RefCell::new(Vec::<String>::new());
    let board = |id: &str| {
        asked.borrow_mut().push(id.to_string());
        Some((layout(id), fragments()))
    };
    let nodes = default_marks::own_nodes(&mine, &frags, mine.based_on.as_deref(), &board);
    assert_eq!(oget(&app, "g18/h"), oget(&nodes, "g18/h"));
    assert_eq!(oget(&written, "my-k18/wex"), oget(&nodes, "my-k18/wex"));
    assert_eq!(vec!["k18".to_string()], *asked.borrow(), "each board read once");
    // its corner and long press the app's H's, never what the letters HJK would give
    let ms = default_marks::shortcuts(&default_marks::variant_of(&mine, None), &Vec::new(), true, &nodes);
    assert_eq!(at(&marks("k18"), "g18/h:up"), at(&ms, "g18/h:up"));
    let variant = default_marks::variant_of(&layout("k18"), None);
    let h = KeyId("g18/h".into());
    assert_eq!(
        key_defaults::of(Some(&h), &variant, oget(&app, "g18/h").unwrap(), false),
        key_defaults::of(Some(&h), &variant, oget(&nodes, "g18/h").unwrap(), false)
    );
    // a name looked up as KeyData looks: its base's first, another board's where its base has none
    assert_eq!(Some("k18".to_string()), default_marks::app_board("g18/h", Some("qwerty")));
    assert_eq!(Some("qwerty".to_string()), default_marks::app_board("full/q", Some("k18")));
    assert_eq!(None, default_marks::app_board("my-k18/wex", Some("k18")));
}

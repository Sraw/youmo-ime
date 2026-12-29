use super::*;
use std::path::PathBuf;
use youmo_scene::built_in;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::json::env_json;
use youmo_scene::scene::{KeyNode, Scene};
use youmo_scene::theme::reader::theme_plain;

struct Theme(PathBuf);

impl Theme {
    fn new(name: &str, layouts: &[(&str, String)]) -> Theme {
        let dir = std::env::temp_dir().join(format!("youmo-theme-boards-{}-{name}", std::process::id()));
        _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("layouts")).unwrap();
        for (id, text) in layouts {
            fs::write(dir.join("layouts").join(format!("{id}.xml")), text).unwrap();
        }
        Theme(dir)
    }

    fn boards(&self) -> ThemeBoards {
        ThemeBoards::of(&self.0)
    }
}

impl Drop for Theme {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

fn app_text(id: &str, from: &str, to: &str) -> String {
    let text = built_in::layout(id).unwrap();
    assert!(text.contains(from), "{id}: {from}");
    text.replace(from, to)
}

fn scene(read: &Read, input: &str) -> Scene {
    let theme = theme_plain(built_in::theme("pixel").unwrap()).or_null().unwrap();
    let env = env_json::read(&format!(r#"{{"width":1000.0,"height":800.0,"density":3.0,"input":{input}}}"#));
    let env = env.or_null().unwrap();
    SceneBuilder::new(std::rc::Rc::new(theme.variant(false)), &env, &FixedMeasurer, &Material, None)
        .build(&read.0, &read.1)
        .or_null()
        .unwrap()
}

fn key<'a>(s: &'a Scene, id: &str) -> &'a KeyNode {
    s.keys.iter().find(|k| k.id == id).expect(id)
}

fn ids(s: &Scene) -> Vec<&str> {
    s.keys.iter().map(|k| k.id.as_str()).collect()
}

// @Uat("ST-682")
#[test]
fn a_themes_board_is_drawn_in_place_of_the_apps() {
    let stroke = app_text("stroke", "label=\"一\"", "label=\"横\"");
    let theme = Theme::new("place", &[("stroke", format!("\u{feff}{stroke}")), ("zhuyin", "<keyboard".into())]);
    let boards = theme.boards();
    let read = boards.read("Stroke").expect("the theme's");
    assert!(scene(&read, "{}").keys.iter().any(|k| k.label.as_deref() == Some("横")));
    assert!(boards.read("ZhuyinFull").is_none(), "one that does not read is the app's");
    assert!(boards.read("Luan17").is_none() && boards.read("Emoji").is_none(), "none of its own");
}

// 主题只管外观
#[test]
fn what_its_keys_do_held_or_swiped_is_the_apps() {
    let app_zhuyin = built_in::layout("zhuyin").unwrap();
    let at = app_zhuyin.find("<key ").unwrap() + "<key ".len();
    let text = format!("{}long-press=\"commit:no\" {}", &app_zhuyin[..at], &app_zhuyin[at..]);
    let theme = Theme::new("held", &[("zhuyin", text)]);
    let own = theme.boards().read("ZhuyinFull").expect("the theme's");
    let app = app("zhuyin").unwrap();
    let held = |r: &Read| scene(r, "{}").keys[0].actions.iter().find(|(k, _)| k == "long-press").cloned();
    assert_eq!(held(&own), held(&app));
}

#[test]
fn a_board_lacking_a_key_the_apps_has_and_one_the_user_lists_are_the_apps() {
    let theme = Theme::new(
        "lacks",
        &[
            ("stroke", app_text("stroke", "role=\"backspace\"", "role=\"reset\"")),
            ("qwerty", built_in::layout("qwerty").unwrap().into()),
        ],
    );
    assert!(theme.boards().read("Stroke").is_none());
    assert!(theme.boards().read("qwerty").is_none() && theme.boards().read("Text").is_none());
}

#[test]
fn the_panels_place_is_over_the_themes_keys() {
    let emoji = app_text("emoji", "<row>", "<row height=\"2\">");
    let theme = Theme::new("emoji", &[("emoji", emoji)]);
    for read in [theme.boards().read("Emoji").unwrap(), app_panel("Emoji").unwrap()] {
        let s = scene(&read, "{}");
        let place = &s.slots.iter().find(|s| s.kind == "symbol-grid").unwrap().bounds;
        assert!((place.height() - 600.0).abs() < 2.0, "three quarters, as Android's: {place:?}");
        assert!(s.keys.iter().all(|k| k.bounds.top >= place.bottom - 1.0));
        assert_eq!(s.keys.len(), 7);
    }
}

#[test]
fn the_apps_panels_leave_androids_room() {
    for (name, keys, share) in [("Emoji", 7, 0.75), ("Emoticon", 7, 0.75), ("EmojiSearch", 28, 0.25)] {
        let s = scene(&app_panel(name).unwrap(), "{}");
        let place = &s.slots.iter().find(|s| s.kind == "symbol-grid").unwrap().bounds;
        assert_eq!(s.keys.len(), keys, "{name}");
        assert!((place.height() / 800.0 - share).abs() < 0.01 && place.width() > 990.0, "{name} {place:?}");
    }
    assert!(panel("Stroke").is_none());
}

#[test]
fn the_expanded_pages_keys_are_right_of_the_list_backspace_first_or_not() {
    for (name, first) in [("ExpandedPlain", "page-up"), ("ExpandedTopPlain", "backspace")] {
        let s = scene(&app_panel(name).unwrap(), "{}");
        let place = &s.slots.iter().find(|s| s.kind == "symbol-grid").unwrap().bounds;
        assert!(place.height() > 780.0 && (place.width() - 850.0).abs() < 5.0, "{place:?}");
        assert!(s.keys.iter().all(|k| k.bounds.left >= place.right - 1.0));
        assert_eq!((s.keys.len(), ids(&s)[0]), (4, first));
    }
}

// @Uat("PY-145")
#[test]
fn the_expanded_page_has_the_bar_under_the_list_and_its_keys() {
    let read = app_panel("Expanded").unwrap();
    let tones = scene(&read, r#"{"composing":true,"filterKinds":true,"filterStrokes":true,"filterTones":true}"#);
    assert_eq!(ids(&tones)[4..], ["singles", "kind", "tone-1", "tone-2", "tone-3", "tone-4", "clear"]);
    let place = tones.slots.iter().find(|s| s.kind == "symbol-grid").unwrap().bounds;
    let (singles, clear) = (key(&tones, "singles").bounds, key(&tones, "clear").bounds);
    assert!(singles.top >= place.bottom - 1.0 && singles.left < 1.0 && clear.right > 999.0, "{singles:?} {clear:?}");
    let low = singles.height() / place.height() * 4.0;
    assert!((low - 0.8).abs() < 0.05, "{low}");
    // 笔画's own strokes filter: no 调/笔, the others where they are beside it
    let stroke = scene(&read, r#"{"composing":true,"filterStrokes":true,"filterTones":true}"#);
    assert_eq!(ids(&stroke)[4..], ["singles", "tone-1", "tone-2", "tone-3", "tone-4", "clear"]);
    assert_eq!(key(&stroke, "tone-1").bounds.left, key(&tones, "tone-1").bounds.left);
    let table = scene(&read, r#"{"composing":true,"filterKinds":true,"filterStrokes":true,"filterSingles":true}"#);
    assert_eq!(ids(&table)[5..], ["kind", "stroke-h", "stroke-s", "stroke-p", "stroke-n", "stroke-z", "clear"]);
    for s in [&table, &stroke] {
        assert!(key(s, "singles").bounds.left < 1.0 && key(s, "clear").bounds.right > 999.0);
    }
    assert_eq!(scene(&read, "{}").keys.len(), 4, "predicting: no key to filter by");
}

// Android's list is a view beside the keys: there whichever of their rows show
#[test]
fn the_list_has_its_place_whichever_of_the_sides_rows_show() {
    let side = built_in::layout("expanded-side").unwrap();
    let row = "<row><key id=\"page-up\"";
    let near = side.split_whitespace().collect::<Vec<_>>().join(" ").replace("> <", "><");
    assert!(near.contains(row), "{near}");
    let upright = near.replace(row, &row.replace("<row>", "<row when=\"landscape\">"));
    let theme = Theme::new("turned", &[("expanded-side", upright)]);
    for (name, input) in [("ExpandedPlain", "{}"), ("ExpandedTopPlain", "{}"), ("Expanded", r#"{"composing":true}"#)] {
        let read = theme.boards().read(name).expect(name);
        for (more, keys) in [("", 3), (r#","landscape":true"#, 4)] {
            let s = scene(&read, &format!("{input}{more}"));
            let place = s.slots.iter().find(|s| s.kind == "symbol-grid").expect(name).bounds;
            let side = s.keys.iter().filter(|k| k.bounds.left >= place.right - 1.0).count();
            let low = if name == "Expanded" { 600.0 } else { 780.0 };
            assert!(side == keys && place.height() > low && (place.width() - 850.0).abs() < 5.0, "{name} {place:?}");
        }
    }

    let asks = ["landscape", "compact", "one-handed"].map(|a| format!("<row when=\"{a}\"><gap width=\"1\"/></row>"));
    let much = near.replace("</keyboard>", &format!("{}</keyboard>", asks.concat()));
    let bar = app_text("expanded-bottom", "label=\"全\"", "label=\"都\"");
    let theme = Theme::new("asks", &[("expanded-side", much.clone())]);
    assert!(theme.boards().read("Expanded").is_none(), "the app's");
    let theme = Theme::new("asks-bar", &[("expanded-side", much), ("expanded-bottom", bar)]);
    let s = scene(&theme.boards().read("Expanded").unwrap(), r#"{"composing":true}"#);
    assert_eq!((key(&s, "singles").label.as_deref(), ids(&s).len()), (Some("都"), 6), "its bar under the app's side");
}

// the files a theme of 0.8.0 left, never asked at an import what they cost
#[test]
fn a_board_there_already_that_costs_too_much_is_not_read() {
    let asks = |n: usize| (0..n).map(|i| format!("ime=a{i}")).collect::<Vec<_>>().join(", ");
    let included = format!("<include src=\"grouped-bottom\" when=\"{}\"/></keyboard>", asks(1500));
    let theme = Theme::new(
        "costs",
        &[
            ("emoji", app_text("emoji", "</keyboard>", &included)),
            ("grouped-bottom", app_text("grouped-bottom", "<row", &format!("<row when=\"{}\"", asks(1500)))),
            ("stroke", app_text("stroke", "label=\"一\"", "label=\"横\"")),
        ],
    );
    assert!(theme.boards().read("Emoji").is_none());
    assert!(theme.boards().read("Stroke").is_some(), "alone");

    // a fragment too large is not the app's instead, as the import says
    let long = app_text("grouped-bottom", "</fragment>", &format!("<!--{}--></fragment>", "字".repeat(30_000)));
    let zhuyin = built_in::layout("zhuyin").unwrap().to_string();
    let theme = Theme::new("long", &[("zhuyin", zhuyin.clone()), ("grouped-bottom", long)]);
    assert!(theme.boards().read("ZhuyinFull").is_none());
    assert!(Theme::new("short", &[("zhuyin", zhuyin)]).boards().read("ZhuyinFull").is_some());
}

#[test]
fn the_themes_side_keys_or_bar_alone_go_with_the_apps_other() {
    let side = app_text("expanded-side", "columns=\"1\"", "columns=\"2\"").replace("width=\"1\"", "width=\"2\"");
    let bar = app_text("expanded-bottom", "label=\"全\"", "label=\"都\"");
    let theme = Theme::new("side", &[("expanded-side", side)]);
    let boards = theme.boards();
    let s = scene(&boards.read("Expanded").unwrap(), r#"{"composing":true}"#);
    assert!((key(&s, "page-up").bounds.width() - 150.0).abs() < 2.0, "as wide in columns of its own");
    assert_eq!(key(&s, "singles").label.as_deref(), Some("全"));
    assert!(boards.read("ExpandedPlain").is_some());

    let theme = Theme::new("bar", &[("expanded-bottom", bar)]);
    let boards = theme.boards();
    let s = scene(&boards.read("ExpandedTop").unwrap(), r#"{"composing":true}"#);
    assert_eq!((key(&s, "singles").label.as_deref(), ids(&s)[0]), (Some("都"), "backspace"));
    assert!(boards.read("ExpandedPlain").is_none(), "no bar there to be the theme's");
    assert!(boards.read(BAR).is_some(), "drawn alone where the shell does so");
}

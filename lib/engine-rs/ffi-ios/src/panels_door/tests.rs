use super::*;
use youmo_scene::built_in;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::json::env_json;
use youmo_scene::layout::reader;
use youmo_scene::theme::reader::theme_plain;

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
    let words = keys_speech(vec![
        said("q", None, Some("q"), "", &[]),
        said("shift", Some("shift"), None, "a11y_key_shift", &[locked]),
        said("lock", Some("lock"), None, "a11y_key_panel_lock", &[]),
        said("lock", Some("lock"), None, "a11y_key_panel_lock", &[locked]),
        said("enter", Some("enter"), None, "发送", &[]),
    ]);
    let told: Vec<_> = words.iter().map(|w| (w.label.as_str(), w.value.as_deref())).collect();
    assert_eq!(told, [("q", None), ("大小写", Some("大写锁定")), ("锁定", None), ("解锁", None), ("发送", None)]);
}

#[test]
fn every_name_the_built_in_layouts_say_has_words() {
    let names = ["qwerty", "symbols", "number", "nine", "stroke", "luan17", "grouped-bottom", "emoji", "emoticon"];
    for name in names.into_iter().chain(["emoji-search", "expanded-side"]) {
        let text = built_in::layout(name).unwrap_or_else(|| panic!("{name}"));
        for (i, _) in text.match_indices("a11y=\"a11y_") {
            let word = text[i + 6..].split('"').next().unwrap();
            let asked = if word == "a11y_key_panel_lock" { "a11y_key_panel_lock_on" } else { word };
            assert!(WORDS.iter().any(|w| w.0 == asked), "{name}: {word}");
        }
    }
}

#[test]
fn a_panels_layout_has_its_place_beside_all_its_keys() {
    let pixel = theme_plain(built_in::theme("pixel").unwrap()).or_null().unwrap();
    let theme = std::rc::Rc::new(pixel.variant(false));
    let env = env_json::read(r#"{"width":1170.0,"height":780.0,"density":3.0}"#).or_null().unwrap();
    let boards = [("Emoji", "emoji", 7), ("Emoticon", "emoticon", 7), ("EmojiSearch", "emoji-search", 28)];
    for (board, file, keys) in boards.into_iter().chain([("Expanded", "expanded-side", 4)]) {
        for top in [false, true] {
            let text = panel_layout(board.into(), built_in::layout(file).unwrap().into(), top);
            let layout = reader::layout(&text).or_null().expect(board);
            let scene =
                SceneBuilder::new(theme.clone(), &env, &FixedMeasurer, &Material, None).build(&layout, &Vec::new());
            let scene = scene.or_null().expect(board);
            assert_eq!(scene.keys.len(), keys, "{board}");
            let place = &scene.slots.iter().find(|s| s.kind == "symbol-grid").expect(board).bounds;
            let share = (place.width() * place.height()) / (1170.0 * 780.0);
            let wanted = if board == "EmojiSearch" {
                0.25
            } else if board == "Expanded" {
                0.85
            } else {
                0.75
            };
            assert!((share - wanted).abs() < 0.1, "{board} {share}");
            if board == "Expanded" {
                assert!(place.height() > 700.0 && scene.keys.iter().all(|k| k.bounds.left >= place.right - 1.0));
                assert_eq!(scene.keys[0].id, if top { "backspace" } else { "page-up" });
            }
        }
    }
}

#[test]
fn the_bar_shows_what_works_in_androids_order() {
    let works = |w: &[&str]| w.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    let keys = |b: &[BarButton]| b.iter().map(|b| b.key.clone()).collect::<Vec<_>>();
    let s = bar_slots(String::new(), works(&["hide", "emoji"]), 393, 44);
    assert!(s.more_only);
    assert_eq!(keys(&s.pinned), ["emoji", "hide"]);
    let s = bar_slots(String::new(), works(&["hide", "emoji", "clipboard"]), 393, 44);
    assert_eq!((s.more_only, keys(&s.toolbar)), (false, works(&["clipboard", "more"])));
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

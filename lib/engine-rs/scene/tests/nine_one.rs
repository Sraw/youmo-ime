//! The nine keys' 1 beside a column of ，。？！: the first of its long press, else the four.
mod common;
use common::forms;
use common::theme;
use youmo_scene::engine::env::Env;
use youmo_scene::engine::measure::{FixedMeasurer, Material, TextMeasurer, TextMetrics};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::json::env_json;
use youmo_scene::keys::scroll_defaults::{self, ScrollItem};
use youmo_scene::keys::{Commit, Item, nine_one};
use youmo_scene::kt::OMap;
use youmo_scene::scene::{Op, Scene};
use youmo_scene::shape::Rect;

fn chinese() -> OMap<String, String> {
    [("~", "～"), (":", "："), (";", "；"), ("^", "……"), ("\\", "、"), (",", "，"), (".", "。")]
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .to_vec()
}

fn users(items: &[&str]) -> Vec<String> {
    let items: Vec<Item> = items.iter().map(|i| Item::new(*i)).collect();
    nine_one::face(items.iter(), &chinese())
}

#[test]
fn a_users_list_is_shown_from_its_start_as_much_as_fits() {
    assert_eq!(users(&["~", "@", "\\"]), ["～", "@", "、"]);
    assert_eq!(users(&["1", ",", ".", "?", "!", "~"]), ["，", "。", "?", "!"], "a mark put there is shown");
    assert_eq!(users(&["^", "~", ":", ";"]), ["……", "～", "："], "…… takes two marks' room");
    assert_eq!(users(&["~", ":", ";", "^", "@"]), ["～", "：", "；"], "in order: none jumps one that does not fit");
    assert_eq!(users(&["@", "-", "+", "*", "/"]), ["@", "-", "+", "*"], "four at most");
    assert_eq!(users(&["www.", "哈哈哈", "👨‍👩‍👧", "~"]), ["👨‍👩‍👧", "～"], "a text too long left out, an emoji one mark");
    assert!(users(&["1", " ", "谢谢你"]).is_empty());
    let command = Item { text: "全选".into(), commit: Commit::Action("shortcut:select_all".into()) };
    assert!(nine_one::face([command].iter(), &chinese()).is_empty());
}

#[test]
fn a_column_without_one_of_the_four_leaves_them_to_the_key() {
    let nine = scroll_defaults::of(scroll_defaults::NINE).unwrap();
    assert!(nine_one::beside(&nine));
    assert!(nine_one::beside(&scroll_defaults::of(scroll_defaults::NINE_ENGLISH).unwrap()));
    let less =
        nine.into_iter().filter(|i| !matches!(i, ScrollItem::Text { text, .. } if text == "?")).collect::<Vec<_>>();
    assert!(!nine_one::beside(&less));
}

fn env() -> Env {
    let mut env = forms::env("nine", &forms::block());
    env.marks.nine_one = ["～", "@", "、"].map(String::from).to_vec();
    env
}

fn one(s: &Scene) -> (String, String) {
    let k = s.keys.iter().find(|k| k.shortcut.as_deref() == Some(nine_one::NAME)).expect("1");
    (k.label.clone().unwrap_or_default(), k.a11y.clone())
}

#[test]
fn the_key_is_drawn_and_read_with_them_only_beside_its_column() {
    let (label, said) = one(&forms::scene("nine", &env()));
    assert_eq!(label, "～@、");
    assert!(said.contains("～@、"), "{said}");
    let mut typing = env();
    typing.input.composing = true;
    assert_eq!(one(&forms::scene("nine", &typing)).0, "分词");
    let mut url = env();
    url.input.field = Some("url".into());
    assert_eq!(one(&forms::scene("nine", &url)).0, "，。？！", "its column is the address's");
    let mut none = env();
    none.marks.nine_one.clear();
    assert_eq!(one(&forms::scene("nine", &none)).0, "，。？！");
    // a layout of the user's with no column, and one with the key's own label
    let source = common::test_data("nine.xml");
    let start = source.find("<slot id=\"side\"").expect("the column");
    let end = start + source[start..].find("/>").unwrap() + 2;
    let on = |text: &str| one(&common::scene_of(&env(), &common::layout(text), &common::material_light())).0;
    let without = format!("{}<key id=\"x\" send=\"x\" label=\"x\" width=\"16\"/>{}", &source[..start], &source[end..]);
    assert_eq!(on(&without), "，。？！");
    let own = source.replacen("{punct:,.?!}", "标点", 1);
    assert_eq!(on(&own), "标点");
}

#[test]
fn a_theme_hiding_the_label_keeps_what_its_picture_shows() {
    let pictured = theme(&[r#"<style select="nine/1 label" hidden="true"/>"#]);
    assert_eq!(one(&forms::scene_in("nine", &env(), &pictured)).0, "，。？！");
    let other = theme(&[r#"<style select="nine/2 label" hidden="true"/>"#]);
    assert_eq!(one(&forms::scene_in("nine", &env(), &other)).0, "～@、");
}

#[test]
fn a_previews_marks_have_the_defaults() {
    let json = nine_one::in_preview("{\"shortcuts\": {}}\n".into(), &chinese());
    let env = env_json::read(&format!("{{\"width\": 10, \"height\": 10, \"density\": 1, \"marks\": {json}}}"));
    assert_eq!(common::ok(env).marks.nine_one, ["：", "；", "～"]);
    assert!(nine_one::in_preview("{\"shortcuts\": {}}\n".into(), &Vec::new()).contains("[\":\", \";\", \"~\", \"^\"]"));
}

/// A font's marks: ： and ； left in their full width, ～ all across it, the half-width ones in the middle.
struct Marks;

fn ink(mark: &str, size: f64) -> (f64, f64, f64) {
    let (from, to, wide) = match mark {
        "：" | "；" => (0.1, 0.25, 1.0),
        "～" => (0.1, 0.9, 1.0),
        "、" => (0.05, 0.3, 1.0),
        "@" => (0.05, 0.95, 1.0),
        _ => (0.1, 0.5, 0.6),
    };
    (from * size, to * size, wide * size)
}

impl TextMeasurer for Marks {
    fn measure(&self, text: &str, font: &str, weight: i32, size: f64) -> TextMetrics {
        let m = FixedMeasurer.measure(text, font, weight, size);
        let (from, to, advance) = ink(text, size);
        TextMetrics { advance, ink: Rect::new(from, m.ink.top, to, m.ink.bottom), ..m }
    }
}

#[test]
fn its_marks_stand_evenly_by_their_ink_in_the_middle_of_the_key() {
    for marks in [vec!["：", "；", "～"], vec![":", ";", "~", "^"], vec!["～", "@", "、"], vec!["；"]] {
        let mut env = env();
        env.marks.nine_one = marks.iter().map(|m| m.to_string()).collect();
        let layout = common::layout(&common::test_data("nine.xml"));
        let s = SceneBuilder::new(common::material_light(), &env, &Marks, &Material, None).build(&layout, &Vec::new());
        let s = common::ok(s);
        let key = s.keys.iter().find(|k| k.shortcut.as_deref() == Some(nine_one::NAME)).unwrap();
        let mut size = 0.0;
        let inks: Vec<(f64, f64)> = key
            .ops(false)
            .iter()
            .filter_map(|op| match op {
                Op::Text(t) if marks.contains(&t.text.as_str()) => {
                    let (from, to, _) = ink(&t.text, t.size);
                    size = t.size;
                    Some((t.x + from, t.x + to))
                }
                _ => None,
            })
            .collect();
        assert_eq!(inks.len(), marks.len(), "{marks:?}");
        let gaps: Vec<f64> = inks.windows(2).map(|w| w[1].0 - w[0].1).collect();
        assert!(gaps.iter().all(|g| *g > 0.0 && (g - gaps[0]).abs() < 0.2), "{marks:?}: {gaps:?}");
        assert!(gaps.iter().all(|g| *g > 0.29 * size), "{marks:?}: {gaps:?} of {size}");
        let (left, right) = (inks[0].0, inks[inks.len() - 1].1);
        let middle = (key.bounds.left + key.bounds.right) / 2.0;
        assert!(((left + right) / 2.0 - middle).abs() < 1.5, "{marks:?}: {left} to {right}, not round {middle}");
    }
}

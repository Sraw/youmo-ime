//! A theme using what 0.6.3 added is told to say so in `min-app`, never refused for it.
mod common;
use common::{material_light_source, problems, warnings, with_style};
use youmo_scene::theme::features;
use youmo_scene::theme::model::SystemColors;
use youmo_scene::theme::reader::{self, MAX_STYLES};

const STICKER: &str = r#"<style select="qwerty/q" sticker="q.png"/>"#;
const TOLD: &str =
    "the theme uses what 0.6.3 added, which an older app refuses or draws wrong: write min-app=\"0.6.3\"";
const TOLD070: &str =
    "the theme uses what 0.7.0 added, which an older app refuses or draws wrong: write min-app=\"0.7.0\"";
const TOLD071: &str =
    "the theme uses what 0.7.1 added, which an older app refuses or draws wrong: write min-app=\"0.7.1\"";
const AFTER: &str = r##"<style select="picker categories:selected" fill="#404040"/>"##;

fn with(meta: Option<&str>, styles: &[&str]) -> String {
    let s = with_style(styles);
    match meta {
        Some(m) => s.replacen("<colors", &format!("{m}\n<colors"), 1),
        None => s,
    }
}

fn told(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| s.to_string()).collect()
}

#[test]
fn used_without_min_app_or_under_it_is_a_warning() {
    assert_eq!(told(&[TOLD]), warnings(&with(None, &[STICKER])));
    assert_eq!(told(&[TOLD]), warnings(&with(Some(r#"<meta min-app="0.6.0"/>"#), &[STICKER])));
    assert_eq!(told(&[TOLD]), warnings(&with(Some(r#"<meta min-app="0.6.2"/>"#), &[STICKER])));
}

#[test]
fn said_or_unused_is_nothing() {
    assert_eq!(told(&[]), warnings(&with(Some(r#"<meta min-app="0.6.3"/>"#), &[STICKER])));
    assert_eq!(told(&[]), warnings(&with(Some(r#"<meta min-app="0.7.0"/>"#), &[STICKER])));
    assert_eq!(told(&[]), warnings(&with(Some(r#"<meta min-app="0.6.0"/>"#), &[])));
}

#[test]
fn an_older_app_refuses_it() {
    let source = with(Some(&format!(r#"<meta min-app="{}"/>"#, features::MIN_APP_063)), &[STICKER]);
    let read = reader::theme(&source, &SystemColors::default(), Some("0.6.2"), MAX_STYLES);
    let p = read.problems();
    assert_eq!(1, p.len(), "{p:?}");
    assert!(p[0].message.contains("needs the app 0.6.3"));
    assert!(problems(&source).is_empty());
}

#[test]
fn a_pet_standing_on_the_keyboard_needs_the_newest() {
    let pet = r#"<pet place="above"><state name="idle" sheet="i.png"/></pet>"#;
    let source = material_light_source().replace("</theme>", &format!("{pet}\n</theme>"));
    assert_eq!(told(&[TOLD070]), warnings(&source));
    assert_eq!(told(&[TOLD070]), warnings(&source.replacen("<colors", "<meta min-app=\"0.6.3\"/>\n<colors", 1)));
    assert_eq!(told(&[]), warnings(&source.replacen("<colors", "<meta min-app=\"0.7.0\"/>\n<colors", 1)));
    let corner =
        material_light_source().replace("</theme>", &format!("{}\n</theme>", pet.replace("above", "keyboard")));
    assert_eq!(told(&[TOLD]), warnings(&corner));
}

// 0.7.0 refuses the whole theme for it, though it reads as the state before the part does
// @Uat("ST-265")
#[test]
fn a_state_after_the_part_needs_the_newest() {
    let rows = [
        ("no min-app", with(None, &[AFTER]), told(&[TOLD071])),
        (
            "min-app 0.7.0, with 0.6.3's sticker too: told once, the newest",
            with(Some(r#"<meta min-app="0.7.0"/>"#), &[AFTER, STICKER]),
            told(&[TOLD071]),
        ),
        ("min-app 0.7.1 says it", with(Some(r#"<meta min-app="0.7.1"/>"#), &[AFTER]), told(&[])),
        (
            "the state before the part is 0.7.0's",
            with(None, &[r##"<style select="picker:selected categories" fill="#404040"/>"##]),
            told(&[]),
        ),
    ];
    for (why, source, want) in rows {
        assert_eq!(want, warnings(&source), "{why}");
    }
}

// @Uat("ST-265")
#[test]
fn a_state_after_the_part_is_found_in_any_listed_selector() {
    let rows = [
        ("a mode's @word is not the part", "@dark key label:pressed", true),
        ("the second of a list", "key, picker categories:selected", true),
        ("the state on the part, before its sub-part", "@dark key:pressed label", false),
        ("the key `,` with its label's state: an escaped comma splits nothing", "zhuyin/\\, label:pressed", true),
        ("the key `,` with its own state", "zhuyin/\\,:pressed label", false),
    ];
    for (why, select, after) in rows {
        assert_eq!(after, features::state_after_part(select), "{select}: {why}");
    }
}

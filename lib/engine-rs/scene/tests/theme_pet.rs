//! Kotlin pet/ThemePetTest: a pet is what 0.6.3 added: the theme says min-app 0.6.3, and an older app refuses it rather
//! than drop it unsaid.
mod common;
use common::{material_light, material_light_source, ok, warnings};
use youmo_scene::theme::features;
use youmo_scene::theme::model::SystemColors;
use youmo_scene::theme::reader::{self, MAX_STYLES, theme_plain};

const PET: &str = r#"<pet><state name="idle" sheet="pet-idle.png"/></pet>"#;
const TOLD: &str =
    "the theme uses what 0.6.3 added, which an older app refuses or draws wrong: write min-app=\"0.6.3\"";

fn with(meta: Option<&str>, pet: &str) -> String {
    let s = material_light_source().replace("</theme>", &format!("{pet}\n</theme>"));
    match meta {
        Some(m) => s.replacen("<colors", &format!("{m}\n<colors"), 1),
        None => s,
    }
}

#[test]
fn a_pet_is_what_063_added() {
    assert!(features::since063(&ok(theme_plain(&with(None, PET)))));
    assert!(!features::since063(&material_light()));
    assert_eq!(vec![TOLD.to_string()], warnings(&with(None, PET)));
    assert_eq!(Vec::<String>::new(), warnings(&with(Some(r#"<meta min-app="0.6.3"/>"#), PET)));
}

#[test]
fn an_older_app_refuses_it() {
    let source = with(Some(r#"<meta min-app="0.6.3"/>"#), PET);
    let read = reader::theme(&source, &SystemColors::default(), Some("0.6.2"), MAX_STYLES);
    assert!(read.problems().iter().any(|p| p.message.contains("needs the app 0.6.3")));
}

#[test]
fn a_pet_left_out_asks_no_min_app() {
    let broken = r#"<pet><state name="typing" sheet="t.png"/></pet>"#;
    assert!(!warnings(&with(None, broken)).contains(&TOLD.to_string()));
}

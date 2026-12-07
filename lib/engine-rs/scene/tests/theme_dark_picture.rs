//! Kotlin theme/ThemeDarkPictureTest: `<picture variant="dark">`, the dark version's own picture.
mod common;
use common::{material_light_source, ok, problems, warnings};
use std::rc::Rc;
use youmo_scene::engine::bar_look::{BarLook, Base};
use youmo_scene::theme::cascade::Cascades;
use youmo_scene::theme::features;
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::selector::Set;
use youmo_scene::theme::values::{self, Fill, Value};
use youmo_scene::theme::writer;

const LIGHT: &str = r#"<picture src="bg.png"><cut orientation="portrait" file="bg-p.png"/></picture>"#;
const DARK: &str =
    r#"<picture variant="dark" src="bg-dark.png"><cut orientation="portrait" file="bg-dark-p.png"/></picture>"#;

fn with_variants(pictures: &[&str], variants: &str) -> String {
    material_light_source().replace("dark=\"false\"", &format!("variants=\"{variants}\"")).replacen(
        "</colors>",
        &format!("</colors>\n{}", pictures.join("\n")),
        1,
    )
}

fn with(pictures: &[&str]) -> String {
    with_variants(pictures, "light dark")
}

fn src(p: Option<&youmo_scene::theme::model::Picture>) -> Option<&str> {
    p.map(|p| p.src.as_str())
}

#[test]
fn both_are_read_by_their_variant_not_their_order() {
    for order in [[LIGHT, DARK], [DARK, LIGHT]] {
        let t = ok(theme_plain(&with(&order)));
        assert_eq!(Some("bg.png"), src(t.picture.as_ref()));
        assert_eq!(Some("bg-dark.png"), src(t.dark_picture.as_ref()));
        assert_eq!(
            Some(vec![("portrait".to_string(), "bg-dark-p.png".to_string())]),
            t.dark_picture.as_ref().map(|p| p.cuts.clone())
        );
    }
}

#[test]
fn each_version_draws_its_own() {
    let t = ok(theme_plain(&with(&[LIGHT, DARK])));
    assert_eq!(Some("bg.png"), src(t.variant(false).shown_picture()));
    assert_eq!(Some("bg-dark.png"), src(t.variant(true).shown_picture()));
    let one = ok(theme_plain(&with(&[LIGHT])));
    assert!(one.dark_picture.is_none());
    assert_eq!(Some("bg.png"), src(one.variant(true).shown_picture()));
}

#[test]
fn the_bars_picture_is_the_versions_own() {
    let t = ok(theme_plain(
        &with(&[
            &LIGHT.replace("<picture ", "<picture brightness=\"100%\" "),
            &DARK.replace("<picture ", "<picture brightness=\"60%\" "),
        ])
        .replace("</theme>", "<style select=\"bar\" fill=\"picture\"/>\n</theme>"),
    ));
    let brightness = |dark: bool| match BarLook::of(&Cascades::new(Rc::new(t.variant(dark))), &Set::new(), false).base {
        Some(Base::Picture { brightness, .. }) => brightness,
        b => panic!("{b:?}"),
    };
    assert_eq!((100.0, 60.0), (brightness(false), brightness(true)));
}

#[test]
fn every_file_it_draws_is_at_its_path() {
    let t = ok(theme_plain(&with(&[LIGHT, DARK]).replace(
        "</theme>",
        r#"<style select="qwerty/q" sticker="q.png" fill="image(k.png, 1 1 1 1)" effect="ripple-image(r.webp, 80%, 300ms)"/>
                <style select="qwerty/w" sticker="none"/>
                <icon name="shift" src="s.png" tint="true"/>
                </theme>"#,
    )));
    let at = t.with_paths(&|p| format!("/p/{p}"));
    assert_eq!(
        (Some("/p/bg.png"), Some("/p/bg-dark-p.png")),
        (
            src(at.picture.as_ref()),
            at.dark_picture.as_ref().and_then(|p| p
                .cuts
                .iter()
                .find(|(k, _)| k == "portrait")
                .map(|(_, v)| v.as_str()))
        )
    );
    assert_eq!(Some("/p/s.png"), at.icons.iter().find(|(k, _)| k == "shift").map(|(_, v)| v.as_str()));
    assert_eq!(vec!["shift".to_string()], at.tinted_icons);
    let sticker = |s: &youmo_scene::theme::model::Style, w: &str| {
        s.values.iter().any(|(k, v)| k == "sticker" && *v == Value::Word(w.into()))
    };
    let q: Vec<_> = at.styles.iter().filter(|s| sticker(s, "/p/q.png")).collect();
    assert_eq!(1, q.len());
    let get = |k: &str| q[0].values.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    match get("fill") {
        Some(Value::OfFill(Fill::Image { file, .. })) => assert_eq!("/p/k.png", file),
        f => panic!("{f:?}"),
    }
    match get("effect") {
        Some(Value::OfEffect(Some(e))) => assert_eq!("/p/r.webp", e.file()),
        e => panic!("{e:?}"),
    }
    assert!(at.styles.iter().any(|s| sticker(s, values::NONE)));
    assert_eq!(t.variants, at.variants);
}

#[test]
fn a_dark_one_alone_or_three_are_refused() {
    assert_eq!(
        vec!["<picture variant=\"dark\"> needs a <picture> without variant=".to_string()],
        problems(&with(&[DARK]))
    );
    assert_eq!(vec!["<picture variant=\"dark\"> given twice".to_string()], problems(&with(&[LIGHT, DARK, DARK])));
    assert_eq!(vec!["<picture> given twice".to_string()], problems(&with(&[LIGHT, LIGHT, DARK])));
    let p = problems(&with(&[&LIGHT.replace("<picture ", "<picture variant=\"light\" ")]));
    assert!(p.len() == 1 && p[0].contains("variant="), "{p:?}");
    assert_eq!(
        vec!["<picture variant=\"dark\"> in a theme with no dark version is not drawn".to_string()],
        warnings(&with_variants(&[LIGHT, DARK], "light"))
            .into_iter()
            .filter(|w| !w.contains("min-app"))
            .collect::<Vec<_>>()
    );
}

#[test]
fn written_light_first_then_dark() {
    let t = ok(theme_plain(&with(&[DARK, LIGHT])));
    let xml = writer::write(&t).unwrap();
    let light = xml.find("<picture src=\"bg.png\"").expect("light written");
    let dark = xml.find("<picture variant=\"dark\" src=\"bg-dark.png\"").expect("dark written");
    assert!(light < dark, "{xml}");
    let again = ok(theme_plain(&xml));
    assert_eq!(src(t.dark_picture.as_ref()), src(again.dark_picture.as_ref()));
    assert_eq!(t.dark_picture.as_ref().map(|p| &p.cuts), again.dark_picture.as_ref().map(|p| &p.cuts));
    assert!(features::since063(&t));
}

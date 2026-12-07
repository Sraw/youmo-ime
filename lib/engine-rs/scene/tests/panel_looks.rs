//! Kotlin PanelLooksTest: the panels' looks, read from a theme.
use std::rc::Rc;
use youmo_scene::engine::panel_looks::{self, Categories, Clipboard, Editing, PanelLooks};
use youmo_scene::theme::cascade::Cascades;
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::selector::Set;

fn source() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../keyboard-scene/src/commonTest/data/material-light.xml"
    ))
    .expect("material-light")
}

fn looks_of(s: &str) -> PanelLooks {
    PanelLooks::new(Cascades::new(Rc::new(youmo_scene::theme::reader::theme_plain(s).or_null().expect("reads"))))
}

fn looks(styles: &[&str]) -> PanelLooks {
    looks_of(&source().replace("</theme>", &format!("{}\n</theme>", styles.join("\n"))))
}

fn set(s: &[&str]) -> Set {
    s.iter().map(|x| x.to_string()).collect()
}

fn argb(v: u32) -> Argb {
    Argb(v as i32)
}

const KEY_TEXT: u32 = 0xff37474f;

#[test]
fn the_clipboard_not_set_is_the_apps_of_before() {
    let want = Clipboard { fill: argb(0xfffbfbfc), radius_dp: 2.0, round: false, color: argb(KEY_TEXT) };
    assert_eq!(want, looks(&[]).clipboard(&set(&[])));
    assert_eq!(want, looks(&[]).clipboard(&set(&["flat", "dark", "landscape"])));
    assert_eq!(0.0, looks(&[r#"<style select="key" radius="0"/>"#]).clipboard(&set(&[])).radius_dp);
    assert_eq!(6.0, looks(&[r#"<style select="key" radius="12dp"/>"#]).clipboard(&set(&[])).radius_dp);
    assert!(looks(&[r#"<style select="key" radius="50%"/>"#]).clipboard(&set(&[])).round);
    let gradient = looks(&[r#"<style select="clipboard" fill="linear(90deg, @key 0%, @altKey 100%)"/>"#]);
    assert_eq!(argb(0xfffbfbfc), gradient.clipboard(&set(&[])).fill);
}

#[test]
fn the_picker_not_set_is_the_apps_of_before() {
    let side = looks(&[]).picker(&set(&[]), true);
    assert_eq!(None, side.fill);
    assert_eq!(Categories { fill: Some(argb(0xffe4e7e9)), color: argb(0x9937474f) }, side.categories);
    assert_eq!(Categories { fill: Some(argb(0xffeceff1)), color: argb(KEY_TEXT) }, side.selected);
    let tabs = looks(&[]).picker(&set(&["dark"]), false);
    assert_eq!(Categories { fill: None, color: argb(0x8037474f) }, tabs.categories);
    assert_eq!(Categories { fill: None, color: argb(KEY_TEXT) }, tabs.selected);
    let plain =
        looks(&[r##"<style select="picker categories" fill="#303030" color="#202020"/>"##]).picker(&set(&[]), true);
    assert_eq!(Categories { fill: Some(argb(0xff303030)), color: argb(0xff202020) }, plain.selected);
}

#[test]
fn the_category_shown_is_the_keys_text_opaque() {
    let t = source()
        .replace(r##"<color name="keyText" value="#37474f"/>"##, r##"<color name="keyText" value="#80212121"/>"##);
    for side in [true, false] {
        let p = looks_of(&t).picker(&set(&[]), side);
        assert_eq!(argb(0xff212121), p.selected.color);
        assert_eq!(
            if side { panel_looks::SIDE_FADE } else { panel_looks::TAB_FADE },
            (p.categories.color.0 as u32 >> 24) as i32
        );
    }
}

#[test]
fn the_editing_panel_and_voice_not_set() {
    assert_eq!(
        Editing { fill: None, radius_dp: None, round: false, key_radius_dp: 4.0 },
        looks(&[]).editing(&set(&[]))
    );
    assert_eq!(4.0, looks(&[]).editing(&set(&["flat"])).key_radius_dp, "the keys' radius as set, flat or not");
    let v = looks(&[]).voice(&set(&[]));
    assert_eq!(panel_looks::mask(argb(0xffeceff1)), v.fill);
    assert_eq!(argb(0x295cb5ab), v.mic_fill);
    assert_eq!(argb(0xff5cb5ab), v.mic_color);
    assert_eq!(None, looks(&[]).pad(&set(&[])).color);
}

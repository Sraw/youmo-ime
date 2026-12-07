//! Kotlin SoundKeyTest, SpokenTest, ScriptsTest, ScreenShapeTest, CascadeSourcesTest.
mod common;
use common::*;
use std::rc::Rc;
use youmo_scene::engine::env::Texts;
use youmo_scene::engine::expand;
use youmo_scene::engine::scripts::{self, Script};
use youmo_scene::kt::oget;
use youmo_scene::layout::model::KeyAttrs;
use youmo_scene::rules::screen_shape;
use youmo_scene::theme::cascade::Cascade;
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::selector::{Set, Target};
use youmo_scene::theme::sound_key::SoundKey;

#[test]
fn sound_keys() {
    assert_eq!(SoundKey::Space, SoundKey::of_key("space", "function"));
    assert_eq!(SoundKey::Backspace, SoundKey::of_key("delete", "function"));
    assert_eq!(SoundKey::Enter, SoundKey::of_key("return", "letter"));
    assert_eq!(SoundKey::Enter, SoundKey::of_key("standard", "enter"));
    assert_eq!(SoundKey::Space, SoundKey::of_key("standard", "space"));
    assert_eq!(SoundKey::Function, SoundKey::of_key("standard", "function"));
    assert_eq!(SoundKey::Letter, SoundKey::of_key("standard", "letter"));
    assert_eq!(SoundKey::Letter, SoundKey::of_key("standard", "anything"));
    assert_eq!(Some(SoundKey::Backspace), SoundKey::of("backspace"));
    assert_eq!(None, SoundKey::of("future"));
}

#[test]
fn a_label_holding_a_placeholder_is_read_as_written() {
    let said = expand::spoken(&KeyAttrs::default(), false, Some("%2$s"), Some("1"), &Texts::default());
    assert_eq!("%2$s, 1", said);
}

#[test]
fn the_label_and_alt_are_read_together() {
    assert_eq!("Fn, 1", expand::spoken(&KeyAttrs::default(), false, Some("Fn"), Some("1"), &Texts::default()));
}

fn runs(text: &str) -> Vec<(String, String)> {
    scripts::runs(text, "key", Some("han"), Some("latin"))
}

fn run(t: &str, f: &str) -> (String, String) {
    (t.into(), f.into())
}

#[test]
fn a_mark_stays_with_the_character_it_changes() {
    assert_eq!(vec![run("1️⃣", "latin")], runs("1️⃣"));
    assert_eq!(vec![run("é", "latin")], runs("é"));
    assert_eq!(vec![run("葛󠄀", "han")], runs("葛󠄀"));
    assert_eq!(vec![run("á", "latin"), run("拼", "han")], runs("á拼"));
}

#[test]
fn the_full_width_blocks_half_width_kana_and_hangul_are_not_han() {
    assert_eq!(Script::Han, scripts::of(0xFF01));
    assert_eq!(Script::Han, scripts::of(0xFF21));
    assert_eq!(Script::Han, scripts::of(0xFF62));
    assert_eq!(Script::Han, scripts::of(0xFFE5));
    assert_eq!(Script::Other, scripts::of(0xFF76));
    assert_eq!(Script::Other, scripts::of(0xFFA1));
}

#[test]
fn a_screen_is_landscape_turned_or_six_hundred_dp_wide() {
    let rows = [
        ("upright, 1 dp short of WIDE_DP", false, 599, false),
        ("upright, WIDE_DP itself", false, 600, true),
        ("a foldable's inner screen", false, 673, true),
        ("a tablet upright", false, 800, true),
        ("a small phone on its side, narrower than WIDE_DP", true, 568, true),
        ("a phone on its side, 1 dp short of WIDE_DP", true, 599, true),
        ("a tablet on its side, wide", true, 1280, true),
        ("a foldable's outer screen", false, 344, false),
        ("a phone upright", false, 412, false),
    ];
    for (why, turned, width_dp, landscape) in rows {
        assert_eq!(landscape, screen_shape::landscape(turned, width_dp), "{why}");
    }
}

fn set(s: &[&str]) -> Set {
    s.iter().map(|x| x.to_string()).collect()
}

fn target(key: &str, role: Option<&str>, class: &str) -> Target {
    Target {
        widget: "key".into(),
        board: Some("qwerty".into()),
        key: Some(key.into()),
        role: role.map(Into::into),
        classes: set(&[class]),
        ..Default::default()
    }
}

#[test]
fn sources_name_the_style_each_value_of_comes_from() {
    let t = material_light();
    let q = target("q", None, "letter");
    let enter = target("enter", Some("enter"), "enter");
    for scene in [set(&[]), set(&["flat"]), set(&["landscape", "dark"])] {
        let c = Cascade::new(t.clone(), &scene);
        for base in [&q, &enter] {
            let targets = [
                base.clone(),
                Target { states: set(&["pressed"]), ..base.clone() },
                Target { part: Some("label".into()), ..base.clone() },
                Target { part: Some("hint".into()), ..base.clone() },
            ];
            for target in targets {
                let of = c.of(&target);
                let sources = c.sources(&target);
                let ok: Vec<&String> = of.iter().map(|x| &x.0).collect();
                let sk: Vec<&String> = sources.iter().map(|x| &x.0).collect();
                let (mut ok, mut sk) = (ok, sk);
                ok.sort();
                sk.sort();
                assert_eq!(ok, sk, "{target:?} in {scene:?}");
                for (p, v) in of.iter() {
                    let s = *oget(&sources, p).unwrap();
                    assert_eq!(Some(v), oget(&t.styles[s].values, p), "{p} of {target:?} in {scene:?}");
                }
            }
        }
    }
    let source = material_light_source().replace("</theme>", "<style select=\"*/enter\" fill=\"#ff0000\"/>\n</theme>");
    let own = Rc::new(ok(theme_plain(&source)));
    let fill = *oget(&Cascade::new(own.clone(), &set(&[])).sources(&enter), "fill").unwrap();
    assert_eq!(own.styles.len() - 1, fill);
}

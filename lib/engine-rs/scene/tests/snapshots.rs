//! The scenes' snapshots (keyboard-scene/src/commonTest/data/snapshots), byte for byte.
mod common;
use common::shots::{self, styled};
use common::{forms, hold_data, ok, test_data};
use std::rc::Rc;
use youmo_scene::engine::env::Env;
use youmo_scene::engine::measure::FixedMeasurer;
use youmo_scene::scene_text;
use youmo_scene::theme::Theme;

fn text_of(board: &str, env: &Env, theme: &Rc<Theme>) -> String {
    scene_text::of(&ok(forms::build(board, env, theme)))
}

fn hold(shots: Vec<(String, String)>) {
    hold_data(&shots.into_iter().map(|(name, text)| (format!("snapshots/{name}.txt"), text)).collect::<Vec<_>>());
}

#[test]
fn every_shot() {
    let shots = shots::all();
    assert_eq!(shots.len(), 83, "shots");
    hold(shots.into_iter().map(|(name, board, env, t)| (name, text_of(board, &env, &t.read()))).collect());
}

#[test]
fn every_popup() {
    let shots = shots::popups();
    assert_eq!(shots.len(), 19, "shots");
    hold(
        shots
            .into_iter()
            .map(|(name, ask, env, t)| (name, scene_text::of(&shots::popup(ask, &env, &t.read()))))
            .collect(),
    );
}

#[test]
fn every_bar() {
    use youmo_scene::engine::bar_look::BarLook;
    use youmo_scene::engine::bar_sample::{self, Metrics};
    use youmo_scene::theme::cascade::Cascades;
    let m = Metrics {
        width: 1080.0,
        height: 110.0,
        density: 2.75,
        text_size: 55.0,
        padding_dp: 9.0,
        min_width_dp: 32.0,
        divider_dp: 1.0,
        divider_inset_dp: 8.0,
    };
    let bars: [(&str, &[&str]); 4] = [
        ("default", &[]),
        (
            "capsule",
            &[
                r##"<style select="bar" fill="#ffeceff1"/>"##,
                r##"<style select="candidate" fill="#ffffffff" radius="50%" inset="6dp 2dp" gap="4dp" label-style="number"/>"##,
                r##"<style select="candidate:first" fill="@accentKey" color="#ffffffff"/>"##,
                r##"<style select="candidate comment" color="#ff1565c0"/>"##,
                r##"<style select="candidates-divider" fill="transparent"/>"##,
            ],
        ),
        (
            "dot-padded",
            &[
                r##"<style select="candidate" padding="0 16dp" label-style="dot" weight="700"/>"##,
                r##"<style select="candidate label" color="#ffe53935"/>"##,
                r##"<style select="candidates-divider" fill="#ff90a4ae"/>"##,
            ],
        ),
        (
            "dark",
            &[
                r##"<style select="@dark candidate" fill="#ff263238" color="#ffeceff1"/>"##,
                r##"<style select="@dark bar" fill="#ff000000"/>"##,
            ],
        ),
    ];
    let mut made = Vec::new();
    for (name, styles) in bars {
        let scenes: youmo_scene::theme::selector::Set =
            if name == "dark" { ["dark".to_string()].into_iter().collect() } else { Default::default() };
        let look = BarLook::of(&Cascades::new(styled(styles, "").read()), &scenes, false);
        let bar = bar_sample::scene(&look, &m, &FixedMeasurer, &bar_sample::SAMPLES, None, None);
        made.push((format!("bar-{name}"), scene_text::of(&bar)));
    }
    hold(made);
}

/// The library's shots.json: each environment, read by env_json, draws the same scene.
#[test]
fn the_facade_shots_read_and_draw_the_same() {
    use youmo_scene::json::{JsonValue, env_json, parse};
    let text = test_data("facade/shots.json");
    let youmo_scene::parsed::Parsed::Ok { value: JsonValue::Object(root, _), .. } = parse(&text) else {
        panic!("shots.json reads")
    };
    let Some((_, JsonValue::Array(shots, _))) = root.iter().find(|(k, _)| k == "shots") else { panic!("shots") };
    let field = |o: &[(String, JsonValue)], k: &str| o.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    let mut failed = Vec::new();
    for shot in shots {
        let JsonValue::Object(s, _) = shot else { panic!("a shot") };
        let Some(JsonValue::Str(name, _)) = field(s, "name") else { panic!("a name") };
        let Some(JsonValue::Str(board, _)) = field(s, "board") else { panic!("a board") };
        let Some(JsonValue::Object(t, _)) = field(s, "theme") else { panic!("a theme") };
        let Some(JsonValue::Str(file, _)) = field(&t, "file") else { panic!("a file") };
        let styles: Vec<String> = match field(&t, "styles") {
            Some(JsonValue::Array(a, _)) => {
                a.iter().map(|x| if let JsonValue::Str(s, _) = x { s.clone() } else { panic!("a style") }).collect()
            }
            _ => Vec::new(),
        };
        let fonts = match field(&t, "fonts") {
            Some(JsonValue::Str(f, _)) => f,
            _ => String::new(),
        };
        let source = test_data(&file)
            .replace("</colors>", &format!("</colors>{fonts}"))
            .replace("</theme>", &format!("{}\n</theme>", styles.join("\n")));
        let theme = Rc::new(youmo_scene::theme::reader::theme_plain(&source).or_null().expect("reads"));
        let env = match env_json::read_value(&field(s, "env").expect("an env")) {
            youmo_scene::parsed::Parsed::Ok { value, .. } => value,
            youmo_scene::parsed::Parsed::Failed(p) => panic!("{name}: {p:?}"),
        };
        let want = test_data(&format!("snapshots/{name}.txt"));
        if text_of(&board, &env, &theme) != want {
            failed.push(name);
        }
    }
    assert_eq!(83, shots.len());
    assert!(failed.is_empty(), "{failed:?}");
}

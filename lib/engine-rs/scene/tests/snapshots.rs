//! The Kotlin engine's SceneText snapshots (keyboard-scene/src/commonTest/data/snapshots), made by this engine byte for
//! byte: SnapshotTest's shots, their environments as Forms.kt and Fixtures.kt make them.
mod common;
use common::shots::{self, styled, theme};
use common::{forms, src, test_data};
use std::rc::Rc;
use youmo_scene::engine::env::Env;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::theme::Theme;

fn scene_text(board: &str, env: &Env, theme: &Rc<Theme>) -> Result<String, String> {
    match forms::build(board, env, theme) {
        youmo_scene::parsed::Parsed::Ok { value, .. } => Ok(youmo_scene::scene_text::of(&value)),
        youmo_scene::parsed::Parsed::Failed(p) => Err(format!("{p:?}")),
    }
}

const BOARDS: [&str; 13] = [
    "qwerty",
    "nine",
    "k14",
    "k18",
    "zhuyin",
    "zhuyin-nine",
    "number",
    "symbols",
    "emoji",
    "emoticon",
    "emoji-search",
    "expanded-side",
    "number-row",
];

#[test]
fn every_board_in_its_forms() {
    let light = theme("material-light.xml");
    let mut failed = Vec::new();
    let mut n = 0;
    for board in BOARDS {
        for (form, env) in forms::all() {
            if board != "qwerty" && !["block", "split", "landscape"].contains(&form) {
                continue;
            }
            n += 1;
            let name = format!("{board}-{form}");
            let want = std::fs::read_to_string(src().join(format!("commonTest/data/snapshots/{name}.txt")))
                .expect("a snapshot");
            match scene_text(board, &forms::env(board, &env), &light) {
                Err(e) => failed.push(format!("{name}: {e}")),
                Ok(got) if got != want => {
                    let (a, b): (Vec<&str>, Vec<&str>) = (want.lines().collect(), got.lines().collect());
                    let i = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
                    failed.push(format!("{name}: line {}\n  kt:   {:?}\n  rust: {:?}", i + 1, a.get(i), b.get(i)));
                }
                Ok(_) => {}
            }
        }
    }
    assert_eq!(n, 47, "shots");
    assert!(failed.is_empty(), "{} of {n} differ:\n{}", failed.len(), failed.join("\n"));
}

fn check(shots: Vec<(&str, &str, Env, Rc<Theme>)>) {
    let n = shots.len();
    let mut failed = Vec::new();
    for (name, board, env, theme) in shots {
        let want =
            std::fs::read_to_string(src().join(format!("commonTest/data/snapshots/{name}.txt"))).expect("a snapshot");
        match scene_text(board, &env, &theme) {
            Err(e) => failed.push(format!("{name}: {e}")),
            Ok(got) if got != want => {
                let (a, b): (Vec<&str>, Vec<&str>) = (want.lines().collect(), got.lines().collect());
                let i = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
                failed.push(format!("{name}: line {}\n  kt:   {:?}\n  rust: {:?}", i + 1, a.get(i), b.get(i)));
            }
            Ok(_) => {}
        }
    }
    assert!(failed.is_empty(), "{} of {n} differ:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn the_states_that_change_a_board() {
    check(shots::states());
}

#[test]
fn the_text_on_a_key() {
    check(shots::looks());
}

#[test]
fn the_shape_of_a_key() {
    check(shots::shapes());
}

fn popup_text(name: &str, env: &Env, theme: &Rc<Theme>) -> String {
    use youmo_scene::engine::popups::{self, MenuCell};
    let b = SceneBuilder::new(theme.clone(), env, &FixedMeasurer, &Material, None);
    let p = b.popups();
    let d = env.density;
    let letters: Vec<String> = ["a", "b", "c", "d", "e", "f", "g"].iter().map(|s| s.to_string()).collect();
    let edit: Vec<MenuCell> = ["select-all", "cut", "copy", "paste", "undo"]
        .iter()
        .map(|s| MenuCell { label: s.to_string(), icon: Some(s.to_string()) })
        .collect();
    let reading: Vec<MenuCell> =
        ["关", "拼音", "注音符号"].iter().map(|s| MenuCell { label: s.to_string(), icon: None }).collect();
    let scene = match name {
        "preview-symbol" => p.preview("g", 36.0 * d, None),
        "preview-words" => p.preview("快速输入", 36.0 * d, Some(p.words_size().0)),
        "keys" => {
            let keys = p.popup_keys(
                &letters,
                4,
                Some(env.width),
                popups::px(popups::KEY_MIN_WIDTH_DP, d),
                popups::px(popups::KEY_HEIGHT_DP, d),
            );
            p.popup(&letters, &[vec![2, 0, 1, 3], vec![6, 4, 5, -1]], keys, 0)
        }
        "menu-icons" => p.menu(&edit, &[0, 1, 2, 3, 4], 2, &[4]),
        "menu-words" => p.menu(&reading, &[1, 0, 2], 0, &[]),
        _ => panic!("no ask {name}"),
    };
    youmo_scene::scene_text::of(&scene)
}

#[test]
fn every_popup() {
    let light = theme("material-light.xml");
    let all = forms::all();
    let mut failed = Vec::new();
    let mut n = 0;
    let mut shots: Vec<(String, &str, Env, Rc<Theme>)> = Vec::new();
    for form in ["block", "flat", "floating"] {
        let env = all.iter().find(|f| f.0 == form).expect("a form").1.clone();
        for ask in ["preview-symbol", "preview-words", "keys", "menu-icons", "menu-words"] {
            shots.push((format!("popup-{ask}-{form}"), ask, env.clone(), light.clone()));
        }
    }
    for (name, style) in [
        ("preview-bubble", r#"<style select="preview" shape="bubble"/>"#),
        ("preview-bubble-large-up", r#"<style select="preview" shape="bubble" size="130%" offset="-6dp"/>"#),
        (
            "preview-path",
            r#"<style select="preview" shape="path(M0 0 H1 V.6 L.6 .6 L.5 .75 L.4 .6 L0 .6 Z)" inner-shadow="0 2dp 2dp #30000000"/>"#,
        ),
        ("keys-selected-border", r##"<style select="popup:selected" radius="8dp" border="1dp #ff1565c0"/>"##),
    ] {
        let ask = if name.starts_with("keys") { "keys" } else { "preview-symbol" };
        shots.push((format!("popup-{name}-block"), ask, all[0].1.clone(), styled(&[style], "")));
    }
    for (name, ask, env, theme) in shots {
        n += 1;
        let want =
            std::fs::read_to_string(src().join(format!("commonTest/data/snapshots/{name}.txt"))).expect("a snapshot");
        let got = popup_text(ask, &env, &theme);
        if got != want {
            let (a, b): (Vec<&str>, Vec<&str>) = (want.lines().collect(), got.lines().collect());
            let i = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
            failed.push(format!("{name}: line {}\n  kt:   {:?}\n  rust: {:?}", i + 1, a.get(i), b.get(i)));
        }
    }
    assert_eq!(n, 19, "shots");
    assert!(failed.is_empty(), "{} of {n} differ:\n{}", failed.len(), failed.join("\n"));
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
    let mut failed = Vec::new();
    for (name, styles) in bars {
        let scenes: youmo_scene::theme::selector::Set =
            if name == "dark" { ["dark".to_string()].into_iter().collect() } else { Default::default() };
        let look = BarLook::of(&Cascades::new(styled(styles, "")), &scenes, false);
        let got = youmo_scene::scene_text::of(&bar_sample::scene(
            &look,
            &m,
            &FixedMeasurer,
            &bar_sample::SAMPLES,
            None,
            None,
        ));
        let want = std::fs::read_to_string(src().join(format!("commonTest/data/snapshots/bar-{name}.txt")))
            .expect("a snapshot");
        if got != want {
            let (a, b): (Vec<&str>, Vec<&str>) = (want.lines().collect(), got.lines().collect());
            let i = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
            failed.push(format!("bar-{name}: line {}\n  kt:   {:?}\n  rust: {:?}", i + 1, a.get(i), b.get(i)));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// The library's shots.json (FacadeShots): each environment, read by this engine's EnvJson, draws the same scene.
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
        match scene_text(&board, &env, &theme) {
            Ok(got) if got == want => {}
            Ok(_) => failed.push(name),
            Err(e) => failed.push(format!("{name}: {e}")),
        }
    }
    assert_eq!(84, shots.len());
    assert!(failed.is_empty(), "{failed:?}");
}

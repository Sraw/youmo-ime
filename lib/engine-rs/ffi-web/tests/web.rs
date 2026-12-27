//! The page's questions answered on the host; the snapshots through the module itself are web/theme-maker's
//! engine.test.mjs.
use youmo_engine_web::skins::SkinPage;
use youmo_engine_web::web::Web;
use youmo_scene::built_in;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::json::env_json;
use youmo_scene::layout::reader;
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::{scene_text, wire};

const ENV: &str = r#"{"width":1080,"height":720,"density":2.625}"#;

fn text(s: &str) -> Vec<u8> {
    [&(s.len() as i32).to_le_bytes()[..], s.as_bytes()].concat()
}

struct NoSkins;

impl SkinPage for NoSkins {
    fn legacy_text(&self, _bytes: &[u8]) -> String {
        unreachable!()
    }
    fn late(&self) -> bool {
        unreachable!()
    }
}

/// Its JSON and what follows it.
fn ask(web: &mut Web, name: &str, rest: &[u8]) -> (String, Vec<u8>) {
    let a = web.answer(&[&text(name)[..], rest].concat(), &FixedMeasurer, &NoSkins);
    let n = i32::from_le_bytes(a[..4].try_into().unwrap()) as usize;
    (String::from_utf8(a[4..4 + n].to_vec()).unwrap(), a[4 + n..].to_vec())
}

// no system colours, no app version
fn theme(xml: &str) -> Vec<u8> {
    [text(xml), vec![0; 9]].concat()
}

/// A board's scene, in the fixed sizes.
fn board(id: &str) -> Vec<u8> {
    [vec![0, 1, 0], text(id), theme(built_in::theme("pixel").unwrap()), text(ENV)].concat()
}

#[test]
fn a_boards_scene_is_the_builders_as_wire_writes_it() {
    let env = env_json::read(ENV).or_null().unwrap();
    let pixel = theme_plain(built_in::theme("pixel").unwrap()).or_null().unwrap();
    let layout = reader::layout(built_in::layout("qwerty").unwrap()).or_null().unwrap();
    let theme = std::rc::Rc::new(pixel.variant(false));
    let built = SceneBuilder::new(theme, &env, &FixedMeasurer, &Material, None).build(&layout, &Vec::new());
    let scene = built.or_null().unwrap();
    let mut web = Web::default();
    let (json, bytes) = ask(&mut web, "scene", &board("qwerty"));
    assert!(json.starts_with(r#"{"ok":true,"problems":[],"warnings":[],"slots":["#), "{json}");
    assert_eq!(bytes, wire::scene_bytes(&scene));
    let said = scene_text::of(&scene).replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\u000a");
    assert_eq!(ask(&mut web, "text", &board("qwerty")).0, format!("\"{said}\""));
    let at = [&50f64.to_le_bytes()[..], &80f64.to_le_bytes(), &board("qwerty")].concat();
    let first = scene.keys.iter().position(|k| k.id == "q").unwrap();
    assert_eq!(ask(&mut web, "keyAt", &at).0, first.to_string());
}

#[test]
fn what_cannot_be_drawn_is_its_problems() {
    let (json, bytes) = ask(&mut Web::default(), "scene", &board("grouped-bottom"));
    assert_eq!(
        json,
        r#"{"ok":false,"problems":[{"line":0,"message":"no built-in layout \"grouped-bottom\""}],"warnings":[]}"#
    );
    assert!(bytes.is_empty());
    let (json, _) = ask(&mut Web::default(), "readTheme", &theme("<theme"));
    assert!(json.starts_with(r#"{"ok":false,"problems":[{"line":1,"#), "{json}");
}

#[test]
fn every_built_in_layout_is_given_packed_and_reads_as_the_file() {
    for (id, file) in built_in::LAYOUTS {
        let (json, _) = ask(&mut Web::default(), "layoutSource", &text(id));
        assert!(!json.contains("<!--") && !json.contains("\\u000a ") && !json.contains('\t'), "{id}");
        assert_eq!(json.matches("\\u000a").count(), file.matches('\n').count(), "{id}: its lines kept");
    }
}

// the page's sizes, counted
#[derive(Default)]
struct Counted(std::cell::Cell<usize>);

impl youmo_scene::engine::measure::TextMeasurer for Counted {
    fn measure(&self, text: &str, font: &str, weight: i32, size: f64) -> youmo_scene::engine::measure::TextMetrics {
        self.0.set(self.0.get() + 1);
        FixedMeasurer.measure(text, font, weight, size)
    }
}

#[test]
fn a_previews_scenes_are_each_kept_for_their_text_and_keys() {
    // the page's measurer, not the fixed one: each build measures again
    let page = |id: &str| [vec![0, 0, 0], text(id), theme(built_in::theme("pixel").unwrap()), text(ENV)].concat();
    let (mut web, sizes) = (Web::default(), Counted::default());
    let mut asked = |name: &str, rest: &[u8]| web.answer(&[&text(name)[..], rest].concat(), &sizes, &NoSkins);
    asked("scene", &page("qwerty"));
    asked("scene", &page("k18"));
    let built = sizes.0.get();
    assert!(built > 0);
    asked("text", &page("qwerty"));
    let at = [&50f64.to_le_bytes()[..], &80f64.to_le_bytes(), &page("k18")].concat();
    asked("keyAt", &at);
    assert_eq!(sizes.0.get(), built, "neither scene built again");
}

#[test]
fn the_scene_asked_least_lately_is_the_one_built_again() {
    let page = |id: &str| [vec![0, 0, 0], text(id), theme(built_in::theme("pixel").unwrap()), text(ENV)].concat();
    let (mut web, sizes) = (Web::default(), Counted::default());
    let mut asked = |name: &str, id: &str| {
        web.answer(&[&text(name)[..], &page(id)].concat(), &sizes, &NoSkins);
        sizes.0.get()
    };
    for id in ["qwerty", "k18", "k14", "nine"] {
        asked("scene", id);
    }
    // qwerty asked again, then a fifth built: k18 is the one dropped
    let before = asked("text", "qwerty");
    let built = asked("scene", "luan17");
    assert!(built > before);
    assert_eq!(asked("text", "qwerty"), built, "kept");
    assert!(asked("text", "k18") > built, "built again");
}

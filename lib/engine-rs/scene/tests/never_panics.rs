//! Imported files are hostile: the built-in and test themes and layouts, cut short and with their attributes deleted
//! or set to extremes, read and build to a value or to problems, never to a caught panic.
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Once;
use youmo_scene::engine::env::Env;
use youmo_scene::engine::measure::{FixedMeasurer, Material, TextMeasurer, TextMetrics};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::kt::OMap;
use youmo_scene::layout::model::{Fragment, Layout};
use youmo_scene::layout::reader;
use youmo_scene::parsed::{Parsed, Problem};
use youmo_scene::theme::Theme;
use youmo_scene::theme::reader::theme_plain;

fn src() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src")
}

fn read(dir: &str, name: &str) -> String {
    std::fs::read_to_string(src().join(dir).join(name)).unwrap()
}

fn files(dir: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(src().join(dir))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "xml"))
        .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&p).unwrap()))
        .collect();
    v.sort();
    v
}

const EXTREMES: [&str; 12] = ["", "0", "-1", "-0", "1e9", "-1e9", "1e308", "NaN", "Infinity", "0.0000001", "#", "%%"];

/// Every attribute value's span in `text`.
fn values(text: &str) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < b.len() {
        if b[i] == b'=' && b[i + 1] == b'"' {
            let start = i + 2;
            if let Some(len) = text[start..].find('"') {
                out.push((start, start + len));
                i = start + len;
            }
        }
        i += 1;
    }
    out
}

/// The text's variants: each attribute value set to two extremes in turn (all of them over a file's values), now and
/// then to a long string, and deleted.
fn mutants(text: &str) -> Vec<String> {
    let long = "9".repeat(5000);
    let mut out = Vec::new();
    for (i, (s, e)) in values(text).into_iter().enumerate() {
        let mut set = vec![EXTREMES[i % EXTREMES.len()], EXTREMES[(i + EXTREMES.len() / 2) % EXTREMES.len()]];
        if i % 7 == 0 {
            set.push(&long);
        }
        for x in set {
            out.push(format!("{}{x}{}", &text[..s], &text[e..]));
        }
        let name_start = text[..s - 2].rfind(|c: char| c.is_whitespace()).map_or(0, |i| i + 1);
        out.push(format!("{}{}", &text[..name_start], &text[e + 1..]));
    }
    for cut in (1..text.len()).step_by(text.len() / 40 + 1) {
        if text.is_char_boundary(cut) {
            out.push(text[..cut].to_string());
        }
    }
    out
}

fn caught(problems: &[Problem]) -> Option<&Problem> {
    problems.iter().find(|p| p.message.contains("could not be"))
}

fn env() -> Env {
    Env::new(1080.0, 702.0, 2.625)
}

fn build(theme: &Rc<Theme>, layout: &Layout, fragments: &OMap<String, Fragment>) -> Parsed<youmo_scene::scene::Scene> {
    let e = env();
    SceneBuilder::new(theme.clone(), &e, &FixedMeasurer, &Material, None).build(layout, fragments)
}

fn fragments() -> OMap<String, Fragment> {
    vec![(
        "grouped-bottom".into(),
        reader::fragment(&read("commonMain/layouts", "grouped-bottom.xml")).or_null().unwrap(),
    )]
}

thread_local!(static QUIET: Cell<bool> = const { Cell::new(false) });

// One hook for the whole binary, silent only on a thread inside `quiet`: the tests run in parallel, and each
// swapping the global hook could put another's silent one back as "the original".
fn quiet<T>(f: impl FnOnce() -> T) -> T {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let loud = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !QUIET.get() {
                loud(info)
            }
        }));
    });
    QUIET.set(true);
    let r = f();
    QUIET.set(false);
    r
}

#[test]
fn hostile_themes_read_and_build_without_a_panic() {
    let qwerty = reader::layout(&read("commonMain/layouts", "qwerty.xml")).or_null().unwrap();
    let f = fragments();
    let mut themes = files("commonMain/themes");
    for t in ["material-light.xml", "transparent.xml", "reserved.xml", "writer-every.xml"] {
        themes.push((t.into(), read("commonTest/data", t)));
    }
    let with_pet = read("commonTest/data", "material-light.xml").replace("</theme>", &format!("{PET}\n</theme>"));
    assert!(theme_plain(&with_pet).or_null().unwrap().pet.is_some());
    themes.push(("with a pet".into(), with_pet));
    let mut panics = Vec::new();
    let mut n = 0;
    let mut built = 0;
    quiet(|| {
        for (name, text) in &themes {
            for m in mutants(text) {
                n += 1;
                let r = theme_plain(&m);
                if let Some(p) = caught(r.problems()) {
                    panics.push(format!("{name} read: {p}"));
                    continue;
                }
                if let Some(t) = r.or_null() {
                    built += 1;
                    let s = build(&Rc::new(t), &qwerty, &f);
                    if let Some(p) = caught(s.problems()) {
                        panics.push(format!("{name} build: {p}"));
                    }
                }
            }
        }
    });
    assert!(n > 5000 && built > 300, "{n} themes, {built} built");
    assert!(panics.is_empty(), "{} of {n}:\n{}", panics.len(), panics.join("\n"));
}

#[test]
fn hostile_layouts_read_and_build_without_a_panic() {
    let theme = Rc::new(theme_plain(&read("commonTest/data", "material-light.xml")).or_null().unwrap());
    let f = fragments();
    let mut layouts = files("commonMain/layouts");
    for t in ["layout-every.xml", "k17.xml", "qwerty-060.xml"] {
        layouts.push((t.into(), read("commonTest/data", t)));
    }
    let mut panics = Vec::new();
    let mut n = 0;
    let mut built = 0;
    quiet(|| {
        for (name, text) in &layouts {
            for m in mutants(text) {
                n += 1;
                let Parsed::Ok { value: root, .. } = youmo_scene::xml::parse(&m, false) else { continue };
                if root.name == "fragment" {
                    if let Some(p) = caught(reader::fragment_of(&root).problems()) {
                        panics.push(format!("{name} read: {p}"));
                    }
                    continue;
                }
                let r = reader::layout_of(&root);
                if let Some(p) = caught(r.problems()) {
                    panics.push(format!("{name} read: {p}"));
                    continue;
                }
                if let Some(l) = r.or_null() {
                    built += 1;
                    let s = build(&theme, &l, &f);
                    if let Some(p) = caught(s.problems()) {
                        panics.push(format!("{name} build: {p}"));
                    }
                }
            }
        }
    });
    assert!(n > 5000 && built > 3000, "{n} layouts, {built} built");
    assert!(panics.is_empty(), "{} of {n}:\n{}", panics.len(), panics.join("\n"));
}

const PET: &str = r#"<pet place="keyboard" align="top-end" size="48dp" offset-x="-4dp" offset-y="2dp">
  <state name="idle" sheet="pet-idle.png" frames="4" columns="4" fps="4"/>
  <state name="typing" sheet="pet-peck.png" frames="6" columns="6" fps="12"/>
  <state name="sleep" sheet="pet-sleep.png" frames="4" fps="2" loop="true"/>
</pet>"#;

#[test]
fn hostile_icons_read_without_a_panic() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24px" height="24" fill="#123">
  <g fill-rule="evenodd" opacity="0.5"><path d="M12 2a10 10 0 1 0 0.01 0zM4 4h16v2H4z" fill-opacity="0.5" fill="#11223344"/></g>
  <path d="M2 20l3-3 c1 1 2 2 3 0 s 1-2 2-2 q1 1 2 0 t2 0 A2 2 0 0 1 20 20 H2 V22 Z" fill="currentColor"/>
</svg>"##;
    let mut n = 0;
    quiet(|| {
        for m in mutants(svg) {
            n += 1;
            let r = youmo_scene::theme::svg_subset::read(&m);
            assert!(caught(r.problems()).is_none(), "{m}: {:?}", r.problems());
        }
    });
    assert!(n > 60, "{n}");
}

struct Panicking;

impl TextMeasurer for Panicking {
    fn measure(&self, _: &str, _: &str, _: i32, _: f64) -> TextMetrics {
        panic!("a measurer's fault")
    }
}

#[test]
fn a_panic_in_the_build_comes_back_as_a_problem() {
    let theme = Rc::new(theme_plain(&read("commonTest/data", "material-light.xml")).or_null().unwrap());
    let qwerty = reader::layout(&read("commonMain/layouts", "qwerty.xml")).or_null().unwrap();
    let e = env();
    let b = SceneBuilder::new(theme, &e, &Panicking, &Material, None);
    quiet(|| {
        let r = b.build(&qwerty, &fragments());
        assert_eq!(r.problems(), &[Problem::new(0, "the scene could not be built: a measurer's fault")]);
        let p = b.preview("g", 90.0, None);
        assert_eq!(p.problems(), &[Problem::new(0, "the preview could not be built: a measurer's fault")]);
        let k = b.popup_keys(&["a".into()], 1, None, 10.0, 10.0);
        assert_eq!(k.problems(), &[Problem::new(0, "the popup keys could not be built: a measurer's fault")]);
    });
}

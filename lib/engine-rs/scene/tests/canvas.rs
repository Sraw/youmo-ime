//! The app's canvas/ decisions (SceneCellFallBackTest, PackLayoutRefusedTest, SceneLayouts): which theme and layout
//! a board draws in, what is remembered of a refusal, a cell's key and its label faded.
use std::path::PathBuf;
use std::rc::Rc;
use youmo_scene::canvas::{self, Fallbacks, KEPT_REFUSED, RefusedIn};
use youmo_scene::engine::env::Env;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::layout::model::{KeyAttrs, Text};
use youmo_scene::scene::Op;

fn src(path: &str) -> String {
    std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src").join(path))
        .unwrap()
}

fn app(id: &str) -> Option<String> {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../keyboard-scene/src/commonMain/layouts/{id}.xml")),
    )
    .ok()
}

fn env(w: f64) -> Env {
    Env::new(w, 700.0, 2.625)
}

#[test]
fn a_refused_layout_draws_the_apps_own_and_is_not_made_again_as_the_keys_change() {
    let mut f = Fallbacks::<&str>::default();
    let asked = std::cell::Cell::new(0);
    let draw = |f: &mut Fallbacks<&str>, e: &Env| {
        f.scene_of(
            || RefusedIn::new("pack/qwerty", 1, e),
            || {
                asked.set(asked.get() + 1);
                None::<&str>
            },
            Some(|| Some("app's")),
        )
    };
    assert_eq!((Some("app's"), true), draw(&mut f, &env(1080.0)));
    let mut states = env(1080.0);
    states.states = vec![("shift".into(), Default::default())];
    states.texts.alts = Some(Default::default());
    // what the keys show changed: the refusal holds, not logged again
    assert_eq!((Some("app's"), false), draw(&mut f, &states));
    assert_eq!(1, asked.get());
    // another size: asked again
    assert_eq!((Some("app's"), true), draw(&mut f, &env(720.0)));
    assert_eq!(2, asked.get());
    // the same size in another state (PackLayoutRefusedTest's globe key off): asked again
    let mut no_globe = env(1080.0);
    no_globe.input.lang_key = !no_globe.input.lang_key;
    assert_eq!((Some("app's"), true), draw(&mut f, &no_globe));
    assert_eq!(3, asked.get());
}

#[test]
fn a_layout_read_anew_or_forgotten_is_tried_again() {
    let mut f = Fallbacks::<&str>::default();
    let asked = std::cell::Cell::new(0);
    let draw = |f: &mut Fallbacks<&str>, read: u64| {
        f.scene_of(
            || RefusedIn::new("pack/qwerty", read, &env(1080.0)),
            || {
                asked.set(asked.get() + 1);
                None::<&str>
            },
            Some(|| Some("app's")),
        )
    };
    draw(&mut f, 1);
    draw(&mut f, 1);
    assert_eq!(1, asked.get());
    // the pack fixed and read again: tried, though the id is the same
    draw(&mut f, 2);
    assert_eq!(2, asked.get());
    f.forget_scenes();
    assert!(f.refusals().is_empty());
    draw(&mut f, 2);
    assert_eq!(3, asked.get());
}

#[test]
fn forgetting_the_looks_forgets_the_keys_refused_but_not_the_warning() {
    let mut f = Fallbacks::<&str>::default();
    f.refused_here(RefusedIn::new("pack/qwerty", 1, &env(1080.0)));
    let d = f.drawn("mint", &"light", "qwerty", "pixel#light", false, |_, built_in| built_in.then_some(()));
    assert!(d.warn);
    assert_eq!((true, false), f.drawn_theme("mint", &"light", None, true, "pixel#light"));
    f.forget_looks();
    assert!(f.refusals().is_empty());
    // the keys may draw in the theme again: popups and cells follow; the fall back is not warned of twice
    assert_eq!((false, false), f.drawn_theme("mint", &"light", None, true, "pixel#light"));
    let d = f.drawn("mint", &"light", "qwerty", "pixel#light", false, |_, built_in| built_in.then_some(()));
    assert!(!d.warn);
}

#[test]
fn a_refusal_in_use_is_kept_through_many_others_and_logged_once() {
    let mut f = Fallbacks::<&str>::default();
    let used = RefusedIn::new("pack/qwerty", 1, &env(1080.0));
    let mut logs = 0;
    for i in 0..3 * KEPT_REFUSED {
        let (_, new) = f.scene_of(|| used.clone(), || None::<()>, Some(|| Some(())));
        logs += usize::from(new);
        f.refused_here(RefusedIn::new(&format!("pack/k{i}"), 1, &env(1080.0)));
    }
    assert_eq!(1, logs);
    assert_eq!(KEPT_REFUSED, f.refusals().len());
    assert!(f.refusals().contains(&used));
    // without the app's own of its id (the layout is the app's): nothing, nothing kept
    let mut g = Fallbacks::<&str>::default();
    assert_eq!((None, false), g.scene_of(|| used, || None::<()>, None::<fn() -> Option<()>>));
    assert!(g.refusals().is_empty());
}

#[test]
fn a_keyboards_keys_refused_the_popups_and_cells_follow_the_one_shown() {
    let mut f = Fallbacks::<&str>::default();
    let built_in = canvas::built_in_for(false);
    assert_eq!("pixel#dark", canvas::built_in_for(true));
    let draw = |f: &mut Fallbacks<&str>, board: &str, refused: bool, in_activity: bool| {
        f.drawn("t", &"light", board, built_in, in_activity, |_, b| (b || !refused).then_some(b)).scene
    };
    assert_eq!(Some(false), draw(&mut f, "k18", false, false));
    assert_eq!((false, false), f.drawn_theme("t", &"light", None, true, built_in));
    // a settings page's refused keyboard is not the input method's
    assert_eq!(Some(true), draw(&mut f, "qwerty", true, true));
    assert_eq!((false, false), f.drawn_theme("t", &"light", None, true, built_in));
    assert_eq!((false, false), f.drawn_theme("t", &"light", Some("qwerty"), true, built_in));
    assert_eq!(Some(true), draw(&mut f, "qwerty", true, false));
    assert!(f.drawn_theme("t", &"light", None, true, built_in).0);
    // the page's drawing it does not undo the keyboard's fall-back
    assert_eq!(Some(false), draw(&mut f, "qwerty", false, true));
    assert!(f.drawn_theme("t", &"light", Some("qwerty"), true, built_in).0);
    assert_eq!(Some(false), draw(&mut f, "k18", false, false));
    assert!(!f.drawn_theme("t", &"light", None, true, built_in).0);
    draw(&mut f, "qwerty", true, false);
    assert_eq!(Some(false), draw(&mut f, "qwerty", false, false));
    assert!(!f.drawn_theme("t", &"light", None, true, built_in).0);
    // another look is another fall-back
    assert!(!f.drawn_theme("t", &"dark", Some("qwerty"), true, built_in).0);
}

#[test]
fn a_theme_not_converted_falls_back_warned_once_and_the_built_in_never() {
    let mut f = Fallbacks::<&str>::default();
    let b = canvas::built_in_for(false);
    assert_eq!((true, true), f.drawn_theme("t", &"light", None, false, b));
    assert_eq!((true, false), f.drawn_theme("t", &"light", None, false, b));
    assert_eq!((false, false), f.drawn_theme(b, &"light", None, false, b));
    // the built-in refused too: nothing
    let d = f.drawn(b, &"light", "qwerty", b, false, |_, _| None::<()>);
    assert!(d.scene.is_none() && !d.warn);
    let d = f.drawn("u", &"light", "qwerty", b, false, |_, built| built.then_some(()));
    assert!(d.scene.is_some() && d.warn);
}

#[test]
fn a_layouts_fragments_are_its_sources_else_the_apps() {
    let k18 = app("k18").unwrap();
    assert!(k18.contains("<include src=\"grouped-bottom\""));
    let pack = |id: &str| (id == "k18").then(|| k18.clone());
    assert!(canvas::read("k18", &pack, None).unwrap_err().contains("no fragment grouped-bottom"));
    let (layout, fragments) = canvas::read("k18", &pack, Some(&app)).unwrap();
    assert_eq!("k18", layout.id);
    assert_eq!(vec!["grouped-bottom"], fragments.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>());
    // the source's own first
    let own = app("grouped-bottom").unwrap().replace("<row", "<row id=\"own\"");
    let with_own = |id: &str| if id == "grouped-bottom" { Some(own.clone()) } else { pack(id) };
    let (_, fragments) = canvas::read("k18", &with_own, Some(&app)).unwrap();
    assert!(format!("{:?}", fragments[0].1).contains("\"own\""));
    assert!(canvas::read("none", &app, None).unwrap_err().contains("unread"));
    let broken = |_: &str| Some("<keyboard".to_string());
    assert!(canvas::read("x", &broken, None).is_err());
}

#[test]
fn a_cells_key_is_drawn_and_its_label_faded_with_its_outline_and_shadow() {
    let styles = r##"<style select="key, key label, key mark" color="#ffffffff" stroke="1.5dp #ffff0000" text-shadow="2dp 3dp 3dp #ff0000ff"/>"##;
    let theme = src("commonTest/data/material-light.xml").replace("</theme>", &format!("{styles}</theme>"));
    let theme = Rc::new(youmo_scene::theme::reader::theme_plain(&theme).or_null().expect("reads"));
    let attrs =
        KeyAttrs { label: Some(Text::Literal("a".into())), alt: Some(Text::Literal("a".into())), ..Default::default() };
    let e = Env::new(160.0, 160.0, 2.625);
    let b = SceneBuilder::new(theme, &e, &FixedMeasurer, &Material, None);
    let scene = b.build(&canvas::cell_layout(attrs), &Vec::new()).or_null().expect("a cell's scene");
    assert_eq!(vec![canvas::KEY], scene.keys.iter().map(|k| k.id.as_str()).collect::<Vec<_>>());
    let full = scene.keys[0].ops(false).to_vec();
    let faded: Vec<Op> = full.iter().map(|o| canvas::label_faded(o, 0.4)).collect();
    let labels: Vec<_> = full
        .iter()
        .filter_map(|o| if let Op::Text(t) = o { (t.part.as_deref() == Some("label")).then_some(t) } else { None })
        .collect();
    assert!(!labels.is_empty() && labels.iter().all(|t| t.stroke.is_some() && t.shadow.is_some()), "{full:?}");
    let a = |alpha: i32| (f64::from(alpha) * 0.4).round() as i32;
    for (was, now) in full.iter().zip(&faded) {
        match (was, now) {
            (Op::Text(w), Op::Text(n)) if w.part.as_deref() == Some("label") => {
                assert_eq!(a(w.color.alpha()), n.color.alpha());
                assert_eq!(a(w.stroke.unwrap().color.alpha()), n.stroke.unwrap().color.alpha());
                assert_eq!(a(w.shadow.unwrap().color.alpha()), n.shadow.unwrap().color.alpha());
                let mut back = n.clone();
                back.color = w.color;
                back.stroke = w.stroke;
                back.shadow = w.shadow;
                assert_eq!(*w, back);
            }
            _ => assert_eq!(was, now),
        }
    }
}

#[test]
fn a_sticker_and_what_stands_in_for_it_fade_as_the_label() {
    let label = |part: &str| {
        Op::Text(youmo_scene::scene::TextOp {
            text: "a".into(),
            x: 0.0,
            baseline: 0.0,
            font: "sans".into(),
            weight: 400,
            size: 10.0,
            color: youmo_scene::theme::colors::Argb(0xff00_0000_u32 as i32),
            scale_x: 1.0,
            rotation: 0.0,
            letter_spacing: 0.0,
            stroke: None,
            shadow: None,
            part: Some(part.into()),
        })
    };
    let bx = youmo_scene::shape::Rect::new(0.0, 0.0, 1.0, 1.0);
    let s = Op::Sticker { file: "s.png".into(), bx, alpha: 0.5, stand_in: vec![label("label"), label("mark")] };
    let Op::Sticker { alpha, stand_in, .. } = canvas::label_faded(&s, 0.4) else { panic!() };
    assert!((alpha - 0.2).abs() < 1e-12);
    let alphas: Vec<i32> = stand_in.iter().map(|o| if let Op::Text(t) = o { t.color.alpha() } else { -1 }).collect();
    assert_eq!(vec![102, 255], alphas);
}

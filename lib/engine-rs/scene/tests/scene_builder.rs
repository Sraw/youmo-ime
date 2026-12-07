//! Kotlin SceneBuilderTest: what SceneBuilder works out beyond the steps' own tests: defaults the app may leave out,
//! the side a board docks to, never a panic. Its profiler phases (`Phases`) are not ported: the Rust engine has none.
mod common;
use common::*;
use youmo_scene::engine::env::{Env, Input, Texts};
use youmo_scene::engine::measure::{FixedMeasurer, Material, TextMeasurer, TextMetrics};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::kt::{OMap, oget};
use youmo_scene::layout::model::Layout;
use youmo_scene::layout::reader::NAMESPACE;
use youmo_scene::parsed::Parsed;
use youmo_scene::rules::key_names::{RESOURCES, ROLES};
use youmo_scene::rules::split_keyboard::Dock;
use youmo_scene::scene::KeyNode;
use youmo_scene::scene_text;
use youmo_scene::theme::cascade::{Cascade, Cascades};
use youmo_scene::theme::selector::{Set, Target};

fn board(family: &str, rows: &str) -> Layout {
    layout(&format!(
        "<keyboard xmlns=\"{NAMESPACE}\" id=\"t\" name=\"t\" family=\"{family}\" columns=\"10\">\n{rows}\n</keyboard>"
    ))
}

fn builder(env: &Env) -> SceneBuilder<'_> {
    SceneBuilder::new(material_light(), env, &FixedMeasurer, &Material, None)
}

fn set(s: &[&str]) -> Set {
    s.iter().map(|x| x.to_string()).collect()
}

// the maker's cascade check: a key's every property from the style the scene's cascade takes it from
#[test]
fn sources_are_the_keys_cascade() {
    let env = portrait();
    let b = builder(&env);
    let c = Cascade::new(material_light(), &env.scenes().into_iter().collect());
    let q = Target {
        widget: "key".into(),
        board: Some("qwerty".into()),
        key: Some("q".into()),
        classes: set(&["letter"]),
        ..Default::default()
    };
    let none: OMap<String, _> = Vec::new();
    assert_eq!(c.sources(&q), b.sources(&qwerty(), &none, "q", None, &set(&[])));
    assert_eq!(
        c.sources(&Target { states: set(&["pressed"]), part: Some("label".into()), ..q.clone() }),
        b.sources(&qwerty(), &none, "q", Some("label"), &set(&["pressed"]))
    );
    let pressed = b.sources(&qwerty(), &none, "q", None, &set(&["pressed"]));
    let mut of: Vec<String> = c.of(&Target { states: set(&["pressed"]), ..q }).iter().map(|x| x.0.clone()).collect();
    let mut ps: Vec<String> = pressed.iter().map(|x| x.0.clone()).collect();
    of.sort();
    ps.sort();
    assert_eq!(of, ps);
    assert!(b.sources(&qwerty(), &none, "none", None, &set(&[])).is_empty());
}

fn classes(pairs: &[(&str, &[&str])]) -> OMap<String, Vec<String>> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.iter().map(|x| x.to_string()).collect())).collect()
}

// the maker's 一组键: the classes a layout writes on its keys, by key, a kind not among them
#[test]
fn key_classes_are_the_layouts_own() {
    let env = portrait();
    let b = builder(&env);
    let none = Vec::new();
    assert_eq!(classes(&[("lang", &["alt-text"])]), b.key_classes(&qwerty(), &none));
    let grouped = test_data("qwerty.xml")
        .replace("send=\"q\" shortcut=\"full/q\"", "send=\"q\" shortcut=\"full/q\" class=\"initial\"")
        .replace("send=\"w\" shortcut=\"full/w\"", "send=\"w\" shortcut=\"full/w\" class=\"initial tone\"");
    let mut got = b.key_classes(&layout(&grouped), &none);
    got.sort();
    let mut want = classes(&[("q", &["initial"]), ("w", &["initial", "tone"]), ("lang", &["alt-text"])]);
    want.sort();
    assert_eq!(want, got);
}

// a theme's cascades kept from scene to scene (TextKeyboard's) make each scene as a fresh one does:
// every snapshot's scene, in turn, through one theme's cascades, the same text as made alone
#[test]
fn kept_cascades_make_the_same_scenes() {
    let dark = common::shots::theme("material-dark.xml");
    for theme in [material_light(), dark.clone()] {
        let kept = Cascades::new(theme.clone());
        for (name, board, env, _) in common::shots::drawn() {
            let l = forms::layout(board);
            let fresh =
                ok(SceneBuilder::new(theme.clone(), &env, &FixedMeasurer, &Material, None)
                    .build(&l, &forms::fragments()));
            let again = ok(SceneBuilder::new(theme.clone(), &env, &FixedMeasurer, &Material, Some(&kept))
                .build(&l, &forms::fragments()));
            assert_eq!(scene_text::of(&fresh), scene_text::of(&again), "{} {name}", theme.name);
        }
    }
    let other = Cascades::new(material_light());
    let env = portrait();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        SceneBuilder::new(dark.clone(), &env, &FixedMeasurer, &Material, Some(&other));
    }));
    assert!(r.is_err(), "the cascades of another theme");
}

fn ids(env: &Env, l: &Layout) -> Vec<String> {
    scene_of(env, l, &material_light()).keys.into_iter().map(|k| k.id).collect()
}

// the app always says which pad; a board read without it is the full one, said so
#[test]
fn a_number_pad_with_no_pad_is_the_full_one() {
    let pads = board(
        "number",
        "<row><key id=\"=\" label=\"=\" send=\"commit:=\" when=\"pad=full\"/><key id=\"-\" label=\"-\" send=\"commit:-\" when=\"!pad=full\"/></row>",
    );
    let s = scene_of(&portrait(), &pads, &material_light());
    assert_eq!(vec!["="], s.keys.iter().map(|k| k.id.as_str()).collect::<Vec<_>>());
    assert_eq!(1, s.warnings.len(), "{:?}", s.warnings);
    assert!(s.warnings[0].message.contains("no pad="), "{:?}", s.warnings);
    let p = portrait();
    let full =
        scene_of(&Env { input: Input { pad: Some("full".into()), ..p.input.clone() }, ..p }, &pads, &material_light());
    assert_eq!(vec!["="], full.keys.iter().map(|k| k.id.as_str()).collect::<Vec<_>>());
    assert!(full.warnings.is_empty());
}

// split-side is the side a board docks to while the letters split, nothing otherwise
#[test]
fn split_side_is_where_the_board_docks() {
    let sided = board(
        "symbols",
        "<row><key id=\"l\" label=\"l\" send=\"commit:l\" when=\"split-side=left\"/><key id=\"r\" label=\"r\" send=\"commit:r\" when=\"split-side=right\"/><key id=\"x\" label=\"x\" send=\"commit:x\"/></row>",
    );
    assert_eq!(vec!["r", "x"], ids(&landscape(), &sided));
    assert_eq!(vec!["l", "x"], ids(&Env { dock: Dock::Left, ..landscape() }, &sided));
    assert_eq!(vec!["x"], ids(&portrait(), &sided));
    assert_eq!(vec!["x"], ids(&Env { one_handed: Dock::Left, ..portrait() }, &sided), "one-handed is not split");
}

struct Broken;
impl TextMeasurer for Broken {
    fn measure(&self, _: &str, _: &str, _: i32, _: f64) -> TextMetrics {
        panic!("no fonts")
    }
}

// whatever goes wrong building, a Failed, not a crash in the keyboard
#[test]
fn building_never_panics() {
    let env = portrait();
    let built = SceneBuilder::new(material_light(), &env, &Broken, &Material, None).build(&qwerty(), &Vec::new());
    let Parsed::Failed(p) = built else { panic!("built") };
    assert_eq!(1, p.len(), "{p:?}");
    assert!(p[0].message.contains("no fonts"), "{p:?}");
}

fn keys(board: &str, env: &Env) -> Vec<KeyNode> {
    forms::scene(board, env).keys
}

fn get<'a>(k: &'a [KeyNode], id: &str) -> &'a KeyNode {
    k.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("no {id}"))
}

// round 3: read as theme 3.0 read them, the space with the input method's name, a label spelt only on a group key
#[test]
fn keys_are_read_as_they_were() {
    let block = forms::block();
    let rime = Env { texts: Texts { ime_name: "Rime".into(), ..forms::texts() }, ..block.clone() };
    for b in ["qwerty", "nine", "k14", "zhuyin"] {
        let e = forms::env(b, &block);
        assert_eq!(format!("空格，{}", e.texts.ime_name), get(&keys(b, &e), "space").a11y, "{b}");
        let mut named = forms::env(b, &rime);
        named.texts.ime_name = "Rime".into();
        assert_eq!("空格，Rime", get(&keys(b, &named), "space").a11y, "{b}: a Latin name is not spelt");
    }
    let on = |b: &str| keys(b, &forms::env(b, &block));
    assert_eq!("ABC，2", get(&on("nine"), "2").a11y);
    assert_eq!("返回", get(&on("number"), "back").a11y, "the way back read as it says");
    assert_eq!("a，@", get(&on("qwerty"), "a").a11y);
    // the app's strings as given: the default ones English's
    let english = Env { texts: Texts { ime_name: "English".into(), ..Texts::default() }, ..block.clone() };
    assert_eq!("Space, English", get(&keys("qwerty", &english), "space").a11y);
    assert_eq!("Q W, 1", get(&keys("k14", &forms::env("k14", &english)), "r1c1").a11y);
    // what is no group key reads as written, letters or not
    let plain = board(
        "symbols",
        "<row><key id=\"fn\" label=\"Fn\" send=\"commit:x\"/><key id=\"tab\" label=\"Tab\" alt=\"⇥\" send=\"sym:Tab\"/><key id=\"g\" label=\"go\" letters=\"go\"/></row>",
    );
    let read: Vec<(String, String)> =
        scene_of(&portrait(), &plain, &material_light()).keys.into_iter().map(|k| (k.id, k.a11y)).collect();
    let want: Vec<(String, String)> =
        [("fn", "Fn"), ("tab", "Tab, ⇥"), ("g", "G O")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    assert_eq!(want, read);
}

// the reading made where none is written, and what the app works a key by
#[test]
fn a_key_carries_its_reading_and_what_it_does() {
    let block = forms::block();
    let k14 = keys("k14", &forms::env("k14", &block));
    let qw = get(&k14, "r1c1");
    assert_eq!("Q W，1", qw.a11y, "GroupedKeyboard's a11y_key_grouped, in Chinese");
    assert_eq!(Some("QW"), qw.label.as_deref());
    assert_eq!(Some("1"), qw.alt.as_deref());
    // its letters, the long press the app makes of them (no popup written)
    assert_eq!(Some("qw".to_string()), qw.letters.as_ref().map(|l| l.group()));
    assert!(qw.lean, "the 14 keys' two letters lean");
    assert!(qw.popup.is_none());
    assert_eq!(Some("g14/qw"), qw.shortcut.as_deref());
    let zx = get(&k14, "r3c1");
    assert_eq!("Z X，～", zx.a11y, "the corner as shown, Chinese punctuation's");
    assert_eq!(Some("～"), zx.alt.as_deref());
    assert_eq!(None, zx.alt_raw, "no corner written: its name's first, as KeyDefaults has it");
    // by its name, as the app reads them (Texts.alts): a named key's not there none, whatever its layout writes; a
    // character key of mark="false" as told too; a function key's its own
    let p = portrait();
    let alts = vec![
        ("full/a".to_string(), "@".to_string()),
        ("full/b".into(), "!".into()),
        ("full/c".into(), "#".into()),
        ("fn/x".into(), "⇥".into()),
    ];
    let told = Env { texts: Texts { alts: Some(alts), ..p.texts.clone() }, ..p };
    let named = board(
        "symbols",
        "<row><key id=\"a\" label=\"a\" shortcut=\"full/a\"/><key id=\"b\" label=\"b\" mark=\"false\" shortcut=\"full/b\"/><key id=\"d\" label=\"d\" alt=\"$\" shortcut=\"full/d\"/><key id=\"x\" kind=\"function\" label=\"x\" mark=\"false\" shortcut=\"x\"/></row>",
    );
    let got: Vec<(String, Option<String>)> =
        scene_of(&told, &named, &material_light()).keys.into_iter().map(|k| (k.id, k.alt)).collect();
    let want: Vec<(String, Option<String>)> = vec![
        ("a".into(), Some("@".into())),
        ("b".into(), Some("!".into())),
        ("d".into(), None),
        ("x".into(), Some("⇥".into())),
    ];
    assert_eq!(want, got);
    let mut semicolon = forms::env("k18", &block);
    semicolon.input =
        Input { ime: Some("shuangpin".into()), scheme_types: vec!["semicolon".into()], ..semicolon.input };
    let l: Vec<KeyNode> = keys("k18", &semicolon).into_iter().filter(|k| k.label.as_deref() == Some("L;")).collect();
    assert_eq!(1, l.len());
    assert_eq!("L ;，-", l[0].a11y);
    let sym = keys("symbols", &forms::env("symbols", &block));
    let spaces: Vec<&KeyNode> = sym.iter().filter(|k| k.role.as_deref() == Some("space")).collect();
    assert_eq!(1, spaces.len());
    let space = spaces[0];
    assert_eq!("a11y_key_space", space.a11y, "the panel's, as written");
    // its long press by its name, as every keyboard's space (KeyDefaults.FUNCTION_ACTIONS): none written
    assert_eq!(None, oget(&space.actions, "long-press"));
    assert_eq!(Some("fn/space"), space.shortcut.as_deref());
    assert_eq!("space", space.sound);
    assert!(space.label.as_deref().is_none_or(|l| l.trim().is_empty()), "no input method's name on the panel's space");
}

// what a screen reader's node gives as a key's id: the old views' names, a role each, every role the 26 keys' had one for
#[test]
fn the_old_views_names_by_role() {
    assert!(RESOURCES.iter().all(|(r, _)| ROLES.contains(r)));
    let mut names: Vec<&str> = RESOURCES.iter().map(|x| x.1).collect();
    names.sort();
    names.dedup();
    assert_eq!(RESOURCES.len(), names.len(), "a name a role");
    assert!(
        RESOURCES.iter().all(|(_, n)| n
            .strip_prefix("button_")
            .is_some_and(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_lowercase() || c == '_'))),
        "button_[a-z_]+"
    );
    let res = |r: &str| RESOURCES.iter().find(|x| x.0 == r).map(|x| x.1);
    assert_eq!(Some("button_caps"), res("shift"));
    assert_eq!(Some("button_return"), res("enter"));
    assert_eq!(None, res("symbols"), "符 and 123 had none");
}

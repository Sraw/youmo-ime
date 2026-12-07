//! Kotlin ThemeTest's selector and cascade cases: specificity, escapes, slots, the cascade's order and the parts'
//! inheritance.
mod common;
use common::{material_light, ok, with_style};
use std::rc::Rc;
use youmo_scene::theme::Theme;
use youmo_scene::theme::cascade::{Cascade, KeyLook, TextLook};
use youmo_scene::theme::colors::{Argb, ColorExpr};
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::selector::{Selector, Set, Target};
use youmo_scene::theme::values::{Fill, Inset};

fn s(t: &str) -> Selector {
    Selector::parse(t).unwrap_or_else(|| panic!("{t}"))
}

fn set(s: &[&str]) -> Set {
    s.iter().map(|s| s.to_string()).collect()
}

fn target(board: &str, key: &str, role: Option<&str>, classes: &[&str]) -> Target {
    Target {
        widget: "key".into(),
        board: Some(board.into()),
        key: Some(key.into()),
        role: role.map(String::from),
        classes: set(classes),
        ..Default::default()
    }
}

#[test]
fn selectors_and_specificity_rule_b4() {
    let by_name = s("qwerty/q");
    let by_role = s("*/enter");
    let by_kind = s("key.enter");
    let board = s("qwerty/*");
    let plain = s("key");
    // KeyStyleResolver's order
    let order: Vec<i32> = [&by_name, &by_role, &by_kind, &board, &plain].iter().map(|x| x.specificity()).collect();
    let mut desc = order.clone();
    desc.sort_by(|a, b| b.cmp(a));
    assert_eq!(desc, order);
    assert!(by_role.specificity() > by_kind.specificity());
    assert!(s("key mark").specificity() > plain.specificity(), "a part counts like an element");
    assert!(s("@flat key").specificity() > plain.specificity());
    assert_eq!(Some("."), s("zhuyin/.").key.as_deref(), "a key name's first character is its own");
    assert_eq!(set(&["pressed"]), s("key.enter:pressed").states);
    assert_eq!(set(&["lang"]), s("key[role=lang]").roles);
    assert_eq!(None, Selector::parse("key mark extra"));
    assert_eq!(None, Selector::parse("bar mark"));
    assert_eq!(None, Selector::parse("key:hovered"));
    assert_eq!(None, Selector::parse("gizmo"));
    assert_eq!(None, Selector::parse("*/Enter"));
    assert_eq!(Some(2), Selector::parse_list("preview, popup").map(|l| l.len()));
    let t = target("qwerty", "q", None, &["letter"]);
    let none = Set::new();
    assert!(by_name.matches(&t, &none));
    assert!(board.matches(&t, &none));
    assert!(!s("@flat key").matches(&t, &none));
    assert!(!by_role.matches(&t, &none));
    let role = |r: &str| Target { role: Some(r.into()), ..t.clone() };
    assert!(s("*/enter").matches(&role("enter"), &none));
    assert!(!s("key[role=enter][role=lang]").matches(&role("enter"), &none), "one key is not two roles");
    let classes = |c: &[&str]| Target { classes: set(c), ..t.clone() };
    assert!(s("key.function.alt-text").matches(&classes(&["function", "alt-text"]), &none));
    assert!(!s("key.function.alt-text").matches(&classes(&["function"]), &none));
    let states = |c: &[&str]| Target { states: set(c), ..t.clone() };
    assert!(s("key:on:pressed").matches(&states(&["on", "pressed"]), &none));
    assert!(!s("key:on:pressed").matches(&states(&["pressed"]), &none));
    let list = Selector::parse_list("*/enter, */lang").unwrap();
    assert!(list.iter().any(|x| x.matches(&role("lang"), &none)));
}

#[test]
fn key_names_escape_as_in_css() {
    let comma = Selector::parse_list("zhuyin/\\,, key.enter").unwrap();
    assert_eq!(2, comma.len());
    assert_eq!(Some(","), comma[0].key.as_deref());
    assert_eq!(Some(","), s("zhuyin/\\,:pressed").key.as_deref());
    assert_eq!(set(&["pressed"]), s("zhuyin/\\,:pressed").states);
    let star = s("number/\\*");
    assert_eq!(Some("*"), star.key.as_deref());
    let every = s("number/*");
    assert_eq!(None, every.key);
    let star_key = target("number", "*", None, &["function"]);
    let plus_key = Target { key: Some("+".into()), ..star_key.clone() };
    let none = Set::new();
    assert!(star.matches(&star_key, &none));
    assert!(!star.matches(&plus_key, &none));
    assert!(every.matches(&plus_key, &none));
    assert_eq!(Some("\\"), s("number/\\\\").key.as_deref());
    assert_eq!(Some("a.b"), s("x/a\\.b").key.as_deref(), "an escaped dot is no class");
    assert_eq!(Some("/"), s("zhuyin//").key.as_deref());
    assert_eq!(Some(":"), s("number/:").key.as_deref(), "a name's first character is its own, escaped or not");
    assert_eq!(None, Selector::parse_list("number/\\"));
    assert_eq!(None, Selector::parse("ke\\y"));
    assert_eq!(None, Selector::parse("number/a.b\\c"));
    assert_eq!(None, Selector::parse("\\*/enter"));
}

#[test]
fn a_slot_is_none_of_its_boards_every_key() {
    let pad = Target { slot: true, ..target("handwriting", "pad", None, &["letter"]) };
    let none = Set::new();
    assert!(!s("handwriting/*").matches(&pad, &none));
    assert!(s("handwriting/pad").matches(&pad, &none));
    assert!(s("key.letter").matches(&pad, &none));
}

fn look<R>(c: &Cascade, t: &Target, theme: &Theme, f: impl Fn(&KeyLook) -> R) -> R {
    let v = c.of(t);
    f(&KeyLook { v: &v, theme })
}

#[test]
fn cascade_kind_role_name_and_scenes_rule_b4() {
    let t = Rc::new(ok(theme_plain(&with_style(&[
        "<style select=\"*/enter\" fill=\"#ff0000\"/>\n<style select=\"qwerty/enter\" radius=\"9dp\"/>",
    ]))));
    let c = Cascade::new(t.clone(), &Set::new());
    let enter = target("qwerty", "enter", Some("enter"), &["enter"]);
    assert_eq!(
        Some(Fill::Solid(ColorExpr::Literal(Argb(0xFFFF0000u32 as i32)))),
        look(&c, &enter, &t, |l| l.fill().cloned()),
        "*/enter over key.enter"
    );
    assert_eq!(9.0, look(&c, &enter, &t, |l| l.radius().corners[0]), "a name given only a radius keeps the rest");
    assert_eq!("tint", look(&c, &enter, &t, |l| l.press().to_string()));
    let pressed = Target { states: set(&["pressed"]), ..enter.clone() };
    assert_eq!(Some(Argb(0x1F000000)), look(&c, &pressed, &t, |l| l.overlay()));
    let flat = Cascade::new(t.clone(), &set(&["flat"]));
    assert_eq!("circle", look(&flat, &enter, &t, |l| l.shape().to_string()));
    let landscape = Cascade::new(t.clone(), &set(&["landscape"]));
    assert_eq!(Inset { top: 4.0, right: 3.0, bottom: 4.0, left: 3.0 }, look(&landscape, &enter, &t, |l| l.inset()));
}

#[test]
fn parts_inherit_the_keys_text_look() {
    let t = material_light();
    let c = Cascade::new(t.clone(), &Set::new());
    let text = |target: Target, part: &str| {
        let v = c.of(&Target { part: Some(part.into()), ..target });
        let l = TextLook::new(&v, &t);
        (l.color(), l.weight(), l.scale(), l.hidden())
    };
    let enter = target("qwerty", "enter", Some("enter"), &["enter"]);
    let white = Argb(0xFFFFFFFFu32 as i32);
    assert_eq!(white, text(enter.clone(), "label").0, "key.enter's colour, inherited");
    assert_eq!(white, text(enter, "mark").0, "key.enter mark");
    let q = target("qwerty", "q", None, &["letter"]);
    let color = |n: &str| *t.colors.iter().find(|(k, _)| k == n).map(|(_, v)| v).unwrap();
    assert_eq!(color("keyHint"), text(q.clone(), "mark").0, "key mark over the inherited");
    assert_eq!((color("keyText"), 400, 1.0, false), text(q, "label"));
}

// Cascade.of caches a key no selector names as any key: what it gives must be what a cascade caching nothing would
#[test]
fn kept_looks_are_each_keys_own() {
    let t = Rc::new(ok(theme_plain(&with_style(&[
        "<style select=\"qwerty/q\" fill=\"#00ff00\"/>\n<style select=\"@flat qwerty/w\" radius=\"7dp\"/>\n<style select=\"qwerty/e label\" color=\"#123456\"/>",
    ]))));
    let key = |name: &str, part: Option<&str>| Target {
        part: part.map(String::from),
        ..target("qwerty", name, None, &["letter"])
    };
    let asked = [
        key("a", None),
        key("q", None),
        key("w", None),
        key("e", None),
        key("a", Some("label")),
        key("e", Some("label")),
        key("q", Some("label")),
        key("w", Some("mark")),
    ];
    for scene in [Set::new(), set(&["flat"])] {
        let c = Cascade::new(t.clone(), &scene);
        let one: Vec<_> = asked.iter().map(|k| (*c.of(k)).clone()).collect();
        let o = Cascade::new(t.clone(), &scene);
        let mut other: Vec<_> = asked.iter().rev().map(|k| (*o.of(k)).clone()).collect();
        other.reverse();
        for (i, k) in asked.iter().enumerate() {
            let fresh = (*Cascade::new(t.clone(), &scene).of(k)).clone();
            assert_eq!(fresh, one[i], "{k:?} in {scene:?}");
            assert_eq!(fresh, other[i], "{k:?} in {scene:?}, the other order");
        }
        let fill = |n: &str| look(&c, &key(n, None), &t, |l| l.fill().cloned());
        assert_eq!(Some(Fill::Solid(ColorExpr::Literal(Argb(0xFF00FF00u32 as i32)))), fill("q"));
        assert_eq!(fill("a"), fill("r"));
        let radius = |n: &str| look(&c, &key(n, None), &t, |l| l.radius());
        if scene.contains("flat") {
            assert_eq!(7.0, radius("w").corners[0]);
        } else {
            assert_eq!(radius("a"), radius("w"));
        }
        let color = |n: &str| {
            let v = c.of(&key(n, Some("label")));
            TextLook::new(&v, &t).color()
        };
        assert_eq!(Argb(0xFF123456u32 as i32), color("e"));
        assert_eq!(color("a"), color("q"));
        assert_ne!(Argb(0xFF123456u32 as i32), color("a"));
    }
}

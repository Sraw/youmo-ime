//! Skins and themes made to take the memory, the stack or minutes of whoever imports them: refused, or read as far as a
//! real one goes.

use std::rc::Rc;
use youmo_scene::layout::check::Sources;
use youmo_scene::parsed::Parsed;
use youmo_scene::skin::files::{Entries, SkinFiles, SkinPlatform};
use youmo_scene::skin::look::SkinFill;
use youmo_scene::skin::pixels::{Pixels, PixelsImage, SkinImage};
use youmo_scene::skin::rime_compose::{MAX_LEVELS, RimeCompose};
use youmo_scene::skin::yaml::{self, Y};
use youmo_scene::skin::{Reason, baidu_names, converter, limits};
use youmo_scene::theme::reader::{self, MAX_SELECTORS};
use youmo_scene::xml::{self, MAX_ATTRIBUTES};

/// A picture is its width and height in its bytes, all one colour.
struct Sized;

impl SkinPlatform for Sized {
    fn image(&self, b: &[u8]) -> Option<Rc<dyn SkinImage>> {
        let (w, h) = std::str::from_utf8(b).ok()?.strip_prefix("PIC ")?.split_once('x')?;
        Some(Rc::new(PixelsImage(Pixels::new(w.parse().ok()?, h.parse().ok()?))))
    }
    fn legacy_text(&self, _: &[u8]) -> String {
        String::new()
    }
    fn layout_sources(&self) -> Option<&Sources> {
        None
    }
}

// a Trime theme of six pictures [w]×[w]
fn pictures(w: i32) -> Entries {
    let of = ["back", "text_back", "key_back", "hilited_key_back", "off_key_back", "hilited_off_key_back"];
    let colors: String = of.iter().map(|c| format!("    {c}_color: {c}.png\n")).collect();
    let keys: String = "qwertyuiopasdfghjklzxcvbnm".chars().map(|c| format!("      - {{click: {c}}}\n")).collect();
    let yaml = format!(
        "config_version: \"1\"\nname: p\nstyle:\n  color_scheme: a\npreset_color_schemes:\n  a:\n    name: a\n{colors}\
         preset_keyboards:\n  default:\n    width: 10\n    keys:\n{keys}"
    );
    let mut files = Entries::new();
    files.put("p.trime.yaml".into(), yaml.into_bytes());
    for c in of {
        files.put(format!("backgrounds/{c}.png"), format!("PIC {w}x{w}").into_bytes());
    }
    files
}

// @Uat("ST-101")
#[test]
fn pictures_past_what_a_look_may_hold_are_refused_as_too_big() {
    let w = (limits::MAX_IMAGE_PIXELS as f64).sqrt() as i32;
    let c = converter::convert(&pictures(w), &Sized, "p.trime.yaml");
    let e = c.map(|c| c.theme_xml).expect_err("refused");
    assert_eq!(e.reason, Reason::UnpackedTooBig, "{e:?}");
    assert!(converter::convert(&pictures(600), &Sized, "p.trime.yaml").is_ok(), "real ones are no larger");
}

#[test]
fn a_nine_patch_many_keys_share_is_cut_and_counted_once() {
    let w = (limits::MAX_IMAGE_PIXELS as f64).sqrt() as i32;
    let entries: Entries =
        ["a", "b", "c"].iter().map(|n| (format!("{n}.9.png"), format!("PIC {w}x{w}").into_bytes())).collect();
    let files = SkinFiles::new(&entries, &Sized);
    let pixels = |n: &str| match files.nine(Some(n)) {
        Some(SkinFill::Image(i)) => Some(i.pixels.clone()),
        _ => None,
    };
    let a = pixels("a.9.png").unwrap();
    assert_eq!(a.width, w - 2);
    assert!((0..20).all(|_| Rc::ptr_eq(&a, &pixels("a.9.png").unwrap())));
    assert!(pixels("b.9.png").is_some() && !files.too_big());
    assert!(pixels("c.9.png").is_none() && files.too_big(), "a third is past what a look may hold");
}

fn levels(v: &Y) -> usize {
    let under = match v.as_ref().map(|v| v.as_ref()) {
        Some(yaml::Node::List(l)) => l.iter().map(levels).max(),
        Some(yaml::Node::Map(m)) => m.iter().map(|(_, v)| levels(v)).max(),
        _ => return 0,
    };
    1 + under.unwrap_or(0)
}

// @Uat("ST-101")
#[test]
fn aliases_built_on_each_other_go_no_deeper_than_what_is_written_out() {
    let open = "[".repeat(60);
    let shut = "]".repeat(60);
    for (why, line, n) in [
        ("a level a line", "k: &a [*a]\n".to_string(), 90_000),
        ("sixty a line", format!("k: &a {open}*a{shut}\n"), 7_000),
        ("on lines of their own", "k: &a\n  - *a\n".to_string(), 45_000),
        ("merged", "k: &a\n  <<: *a\n  m: *a\n".to_string(), 30_000),
    ] {
        let v = yaml::parse(&line.repeat(n));
        assert!(levels(&v) <= yaml::MAX_DEPTH + 1, "{why}");
    }
    // an alias of a value that fits there is that value
    let v = yaml::parse("a: &a [[1]]\nb:\n  c: *a\n");
    assert_eq!(levels(&v), 4);
}

// @Uat("ST-101")
#[test]
fn references_put_together_past_what_yaml_reads_are_refused() {
    // each composed one at the bottom of the next: fifty-five levels a reference
    let deep = |inner: &str| format!("{}{inner}{}", "{a: ".repeat(55), "}".repeat(55));
    let text = |n: usize| {
        let mut t = format!("k0: {}\n", deep("1"));
        for i in 1..=n {
            t += &format!("k{i}: {}\n", deep(&format!("{{__include: '/k{}'}}", i - 1)));
        }
        t
    };
    let compose = |n| {
        let tree = yaml::parse(&text(n));
        RimeCompose::new(&mut |_: &str| Ok(None)).compose(tree, "main").map(|c| levels(&c.root))
    };
    assert!(compose(1).unwrap() > yaml::MAX_DEPTH);
    let e = compose(25).unwrap_err();
    assert_eq!((e.reason, e.detail), (Reason::Broken, format!("past {MAX_LEVELS} levels")));
}

#[test]
fn a_keys_name_longer_than_any_real_one_is_no_keys() {
    assert!(baidu_names::key("KEY_a_S1_wide").is_some());
    assert!(baidu_names::key(&format!("KEY_a_S1_{}", "w".repeat(100))).is_some());
    for name in [format!("KEY_a_S1_{}", "w".repeat(200)), format!("KEY_{}", "_".repeat(500_000))] {
        assert!(baidu_names::key(&name).is_none(), "{} long", name.len());
    }
}

// @Uat("ST-54")
#[test]
fn an_element_of_more_attributes_than_any_has_is_refused() {
    let of = |n: usize| format!("<a{}/>", (0..n).map(|i| format!(" xmlns:a{i}=\"u\"")).collect::<String>());
    assert!(matches!(xml::parse(&of(MAX_ATTRIBUTES), false), Parsed::Ok { .. }));
    let Parsed::Failed(p) = xml::parse(&of(50_000), false) else { panic!("read") };
    assert!(p[0].message.contains(&format!("over {MAX_ATTRIBUTES} attributes")), "{:.200}", p[0].message);
}

// @Uat("ST-54")
#[test]
fn a_theme_of_more_selectors_than_any_has_is_refused() {
    let of = |n: usize| {
        let all = (0..n).map(|i| format!("q/k{i}")).collect::<Vec<_>>().join(",");
        let style = format!("<style select=\"{all}\" weight=\"400\"/>\n</theme>");
        let theme = youmo_scene::built_in::theme("pixel").unwrap().replace("</theme>", &style);
        match reader::theme_plain(&theme) {
            Parsed::Ok { .. } => None,
            Parsed::Failed(p) => Some(p[0].message.clone()),
        }
    };
    assert_eq!(of(MAX_SELECTORS - 1000), None);
    assert_eq!(of(MAX_SELECTORS + 1), Some(format!("over {MAX_SELECTORS} selectors")));
}

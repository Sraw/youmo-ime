//! Kotlin ThemeTest's versions, colours, metadata and reserved names.
mod common;
use common::{material_light, material_light_source, ok, problems, warnings, with_style};
use youmo_scene::kt::{OMap, oget};
use youmo_scene::parsed::Parsed;
use youmo_scene::theme::Theme;
use youmo_scene::theme::colors::{Argb, ColorExpr, system_names};
use youmo_scene::theme::model::{Meta, SystemColors};
use youmo_scene::theme::reader::{self, MAX_STYLES, theme_plain};
use youmo_scene::theme::values;

const ROOT: &str = "dark=\"false\"";

fn read(s: &str) -> Theme {
    ok(theme_plain(s))
}

fn col(m: &OMap<String, Argb>, n: &str) -> Option<Argb> {
    oget(m, n).copied()
}

fn sorted(m: &OMap<String, Argb>) -> OMap<String, Argb> {
    let mut v = m.clone();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

fn argb(v: u32) -> Option<Argb> {
    Some(Argb(v as i32))
}

#[test]
fn light_and_dark_in_one_theme() {
    let source = material_light_source();
    let both = source.replace(ROOT, "variants=\"light dark\"").replace(
        "</colors>",
        "</colors>\n  <colors variant=\"dark\">\n    <color name=\"key\" value=\"#101010\"/>\n  </colors>",
    );
    let t = read(&both);
    assert_eq!((true, true), t.variants);
    assert!(!t.dark);
    let light = material_light();
    assert_eq!(sorted(&light.colors), sorted(&t.colors), "the light version is drawn until one is picked");
    let dark = t.variant(true);
    assert!(dark.dark);
    assert_eq!(argb(0xFF101010), col(&dark.colors, "key"));
    assert_eq!(col(&light.colors, "keyText"), col(&dark.colors, "keyText"), "not given: the light one's");
    assert_eq!(sorted(&t.colors), sorted(&dark.variant(false).colors));
    let only_dark = read(&source.replace(ROOT, "dark=\"true\""));
    assert_eq!((false, true), only_dark.variants);
    // Kotlin: the very theme; here one alike
    let same = only_dark.variant(false);
    assert!(same.dark && sorted(&same.colors) == sorted(&only_dark.colors));
    assert_eq!((false, true), read(&source.replace(ROOT, "variants=\"dark\"")).variants);
}

#[test]
fn dark_colours_inherit_but_are_checked() {
    let source = material_light_source();
    let with_dark = |colors: &str, variants: &str| {
        source
            .replace(ROOT, variants)
            .replace("</colors>", &format!("</colors>\n<colors variant=\"dark\">{colors}</colors>"))
    };
    let both = "variants=\"light dark\"";
    let t = read(&with_dark("<color name=\"keyShadow\" value=\"#123456\"/>", both)).variant(true);
    assert_eq!(argb(0xFF123456), col(&t.colors, "keyBorder"));
    assert!(
        problems(&with_dark("<color name=\"newOne\" value=\"#123456\"/>", both))
            .iter()
            .any(|p| p.contains("not in the light"))
    );
    assert!(
        problems(&with_dark("<color name=\"key\" value=\"@nothing\"/>", both))
            .iter()
            .any(|p| p == "@nothing is no colour in the dark colours")
    );
    assert!(problems(&with_dark("", "variants=\"light\"")).iter().any(|p| p.contains("no dark variant")));
    assert!(problems(&source.replace(ROOT, "")).iter().any(|p| p.contains("variants= is required")));
    assert!(problems(&source.replace(ROOT, "dark=\"false\" variants=\"light\"")).iter().any(|p| p.contains("both")));
    assert!(!problems(&source.replace(ROOT, "variants=\"dusk\"")).is_empty());
}

#[test]
fn system_colours() {
    let e = ColorExpr::parse("system(primary, #ff0000)").unwrap();
    assert_eq!(argb(0xFFFF0000), e.resolve(&|_| None, &|_| None), "none given: the fallback");
    assert_eq!(argb(0xFF00FF00), e.resolve(&|_| None, &|n| (n == "primary").then_some(Argb(0xFF00FF00u32 as i32))));
    assert!(ColorExpr::parse("system(accent1-0, @key)").is_some());
    assert!(ColorExpr::parse("system(neutral2-1000, darker(@key, 10%))").is_some());
    assert!(ColorExpr::parse("darker(system(on-surface, #000000), 10%)").is_some());
    let names = system_names();
    assert_eq!(5 * 13 + 9, names.len());
    for n in [
        "primary",
        "on-primary",
        "secondary-container",
        "surface-container",
        "surface-container-high",
        "surface-container-highest",
        "surface-bright",
        "on-surface",
        "on-surface-variant",
        "accent1-0",
        "accent2-10",
        "accent3-50",
        "neutral1-500",
        "neutral2-1000",
    ] {
        assert!(names.iter().any(|x| x == n), "{n}");
    }
    for n in ["accent1-25", "accent4-0", "neutral3-100", "secondary", "on-secondary"] {
        assert!(!names.iter().any(|x| x == n), "{n}");
    }
    assert_eq!(None, ColorExpr::parse("system(accent1-25, #000000)"), "no such tone");
    assert_eq!(None, ColorExpr::parse("system(primary)"), "a fallback is required");
    assert_eq!(None, ColorExpr::parse("system(primary, system(on-primary, #000000))"));
    assert_eq!(None, ColorExpr::parse("system(primary, darker(system(on-primary, #000000), 10%))"), "nested anywhere");
    let source = material_light_source();
    let s = source.replace(
        "<color name=\"key\" value=\"#fbfbfc\"/>",
        "<color name=\"key\" value=\"system(surface-bright, #fbfbfc)\"/>",
    );
    assert_eq!(argb(0xFFFBFBFC), col(&read(&s).colors, "key"));
    let system = SystemColors { light: vec![("surface-bright".into(), Argb(0xFF0000FFu32 as i32))], dark: Vec::new() };
    let given = ok(reader::theme(&s, &system, None, MAX_STYLES));
    assert_eq!(argb(0xFF0000FF), col(&given.colors, "key"));
    assert!(
        problems(&source.replace("value=\"#fbfbfc\"", "value=\"system(primary, @nothing)\""))
            .iter()
            .any(|p| p == "@nothing is no colour")
    );
    assert!(!problems(&source.replace("value=\"#fbfbfc\"", "value=\"system(primary-ish, #000000)\"")).is_empty());
}

#[test]
fn metadata_and_min_app() {
    let head = format!("<theme xmlns=\"https://youmo-ime/theme/4\" name=\"MaterialLight\" {ROOT} version=\"4.0\">");
    let meta = format!(
        "{head}\n  <meta author=\"Ann\" version=\"1.2\" license=\"CC-BY-4.0\" min-app=\"0.6.0\" preview=\"preview.png\"/>"
    );
    let s = material_light_source().replace(&head, &meta);
    let t = read(&s);
    let some = |v: &str| Some(v.to_string());
    assert_eq!(
        Some(Meta {
            author: some("Ann"),
            version: some("1.2"),
            license: some("CC-BY-4.0"),
            min_app: some("0.6.0"),
            preview: some("preview.png")
        }),
        t.meta
    );
    let at = |v: &str| reader::theme(&s, &SystemColors::default(), Some(v), MAX_STYLES);
    assert!(matches!(at("0.6.0"), Parsed::Ok { .. }));
    assert!(matches!(at("0.6.1-beta2"), Parsed::Ok { .. }));
    let old = at("0.5.2");
    let p = old.problems();
    assert!(p.len() == 1 && p[0].message.contains("needs the app 0.6.0"), "{p:?}");
    assert!(!problems(&s.replace("preview.png", "preview.jpg")).is_empty());
    assert!(!problems(&s.replace("Ann", &"A".repeat(65))).is_empty());
    assert!(!problems(&s.replace("0.6.0", "six")).is_empty());
    assert!(problems(&s.replace("author=", "authr=")).iter().any(|p| p.contains("unknown attribute")));
    assert!(problems(&s.replace("</colors>", "</colors>\n<meta/>")).iter().any(|p| p.contains("given twice")));
}

#[test]
fn reserved_names_warn_not_fail() {
    let reserved = [
        "side-padding=\"2% 5%\"",
        "bottom-padding=\"1%\"",
        "height=\"38% 52%\"",
        "width=\"24dp\"",
        "side-padding=\"8dp 48dp\"",
        "bottom-padding=\"0 0\"",
    ];
    let mut names: Vec<&str> = reserved.iter().map(|a| a.split('=').next().unwrap()).collect();
    names.sort();
    names.dedup();
    assert_eq!(values::RESERVED_NAMES.len(), names.len(), "every one tried");
    for attr in reserved {
        let w = warnings(&with_style(&[&format!("<style select=\"key\" {attr}/>")]));
        let name = attr.split('=').next().unwrap();
        assert!(w.len() == 1 && w[0].contains(&format!("{name}= is not supported")), "{attr}: {w:?}");
    }
    let t = read(&with_style(&["<style select=\"key\" fill=\"#123456\" width=\"24dp\"/>"]));
    let last = t.styles.last().unwrap();
    assert_eq!(vec!["fill"], last.values.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>());
    let p = problems(&with_style(&["<style select=\"key\" color=\"#000000\" align=\"middle\"/>"]));
    assert!(p.len() == 1 && p[0].contains("align"), "{p:?}");
    assert!(!problems(&with_style(&["<style select=\"key\" transition=\"fast\"/>"])).is_empty());
    assert!(
        problems(&with_style(&["<style select=\"key\" alignn=\"center\"/>"]))
            .iter()
            .any(|p| p.contains("unknown attribute alignn="))
    );
    assert!(!problems(&with_style(&["<style select=\"key\" shape=\"blob\"/>"])).is_empty());
    assert!(!problems(&with_style(&["<style select=\"key\" effect=\"ripple-image(a.png, 50%)\"/>"])).is_empty());
    assert_eq!(
        vec!["<style>: @keyShadw is no colour".to_string()],
        problems(&with_style(&["<style select=\"preedit\" cursor-color=\"@keyShadw\"/>"]))
    );
    let p = problems(&material_light_source().replace("</theme>", "<noises/>\n</theme>"));
    assert!(p.len() == 1 && p[0].contains("<noises> is not allowed"), "{p:?}");
}

fn sel(t: &str) -> youmo_scene::theme::selector::Selector {
    youmo_scene::theme::selector::Selector::parse(t).unwrap_or_else(|| panic!("{t}"))
}

fn no_sel(t: &str) -> bool {
    youmo_scene::theme::selector::Selector::parse(t).is_none()
}

// Kotlin's RESERVED_WIDGETS is empty in this version, so its loop is not ported
#[test]
fn scenes_parts_and_widgets_of_later_stages() {
    use youmo_scene::theme::selector::{self as selector, Target};
    let set = |s: &[&str]| s.iter().map(|s| s.to_string()).collect::<youmo_scene::theme::selector::Set>();
    assert_eq!(set(&["im=wubi", "field=password"]), sel("@im=wubi @field=password key").scenes);
    assert_eq!(None, sel("@keyboard=nine key.letter").reserved());
    assert!(no_sel("@field=phone key"));
    assert!(no_sel("@im=Wubi key"));
    assert!(no_sel("@colour=red key"));
    for w in selector::WINDOW_WIDGETS.iter().chain(&selector::PANEL_WIDGETS).chain(&selector::BAR_WIDGETS) {
        assert_eq!(None, sel(w).reserved(), "{w}");
    }
    assert_eq!(Some("categories"), sel("picker:selected categories").part.as_deref());
    // the state after the part, as the format documents it, is the same selector
    assert_eq!(sel("picker:selected categories"), sel("picker categories:selected"));
    assert_eq!(sel("@dark key.letter:pressed label"), sel("@dark key.letter label:pressed"));
    assert!(no_sel("picker categories.big"), "a class after the part");
    assert!(no_sel("picker categories:bogus"));
    assert!(no_sel("picker :selected"), "a state with no part");
    assert!(no_sel("picker categories:first"), ":first is a candidate's");
    assert_eq!(Some("mic"), sel("@dark voice mic").part.as_deref());
    assert!(no_sel("picker mic"), "a voice mask's part");
    assert!(no_sel("clipboard label"), "a key's part");
    assert!(no_sel("frame categories"));
    assert_eq!(None, sel("candidate comment").reserved());
    assert_eq!(None, sel("candidate:first label").reserved());
    assert!(no_sel("candidate mark"));
    assert!(no_sel("toolbar label"));
    assert!(no_sel("key:first"), ":first is a candidate's");
    assert_eq!(None, sel("key:pressed").reserved());
    assert_eq!(None, sel("@dark key").reserved());
    let src = with_style(&["<style select=\"toolbar, preedit\" fill=\"#123456\"/>"]);
    let w = warnings(&src);
    assert!(w.len() == 1 && w[0].contains("fill= on preedit does nothing"), "{w:?}");
    let t = read(&src);
    assert!(t.styles.last().unwrap().selectors.iter().any(|s| s.matches(&Target::widget("toolbar"), &set(&["dark"]))));
}

fn values_of(t: &Theme, i: usize) -> &OMap<String, youmo_scene::theme::values::Value> {
    &t.styles[i].values
}

fn fill_of(v: &OMap<String, youmo_scene::theme::values::Value>) -> youmo_scene::theme::values::Fill {
    match oget(v, "fill") {
        Some(youmo_scene::theme::values::Value::OfFill(f)) => f.clone(),
        f => panic!("{f:?}"),
    }
}

fn solid(f: youmo_scene::theme::values::Fill) -> ColorExpr {
    match f {
        youmo_scene::theme::values::Fill::Solid(c) => c,
        f => panic!("{f:?}"),
    }
}

fn sys(light: &[(&str, u32)], dark: &[(&str, u32)]) -> SystemColors {
    let m = |s: &[(&str, u32)]| s.iter().map(|(k, v)| (k.to_string(), Argb(*v as i32))).collect();
    SystemColors { light: m(light), dark: m(dark) }
}

fn read_with(s: &str, system: &SystemColors) -> Theme {
    ok(reader::theme(s, system, None, MAX_STYLES))
}

#[test]
fn system_colours_in_styles_and_per_variant() {
    use youmo_scene::theme::values::{Fill, Value};
    let system = sys(
        &[("primary", 0xFF0000AA), ("accent1-500", 0xFF00AA00)],
        &[("primary", 0xFF0000DD), ("accent1-500", 0xFF00AA00)],
    );
    let styled = with_style(&[
        "<style select=\"key\" fill=\"system(primary, #111111)\" shadow=\"0 1dp 0 system(accent1-500, #222222)\"/>\n<style select=\"popup\" fill=\"linear(90deg, system(primary, #333333) 0%, #000000 100%)\"/>",
    ]);
    let t = read_with(&styled, &system);
    let key = values_of(&t, t.styles.len() - 2);
    assert_eq!(Argb(0xFF0000AAu32 as i32), t.color(&solid(fill_of(key))));
    let shadow = match oget(key, "shadow") {
        Some(Value::OfShadow(s)) => s.color.clone().unwrap(),
        s => panic!("{s:?}"),
    };
    assert_eq!(Argb(0xFF00AA00u32 as i32), t.color(&shadow));
    let stop = match fill_of(values_of(&t, t.styles.len() - 1)) {
        Fill::Linear { stops, .. } => stops[0].0.clone(),
        f => panic!("{f:?}"),
    };
    assert_eq!(Argb(0xFF0000AAu32 as i32), t.color(&stop));
    let none = read(&styled);
    assert_eq!(Argb(0xFF333333u32 as i32), none.color(&stop), "no system colours: the fallback");
    let both = material_light_source()
        .replace(ROOT, "variants=\"light dark\"")
        .replace("<color name=\"key\" value=\"#fbfbfc\"/>", "<color name=\"key\" value=\"system(primary, #fbfbfc)\"/>")
        .replace(
            "</colors>",
            "</colors>\n<colors variant=\"dark\"><color name=\"bar\" value=\"system(primary, #000000)\"/></colors>",
        )
        .replace("</theme>", "<style select=\"menu\" fill=\"system(primary, #444444)\"/>\n</theme>");
    let v = read_with(&both, &system);
    assert_eq!(argb(0xFF0000AA), col(&v.colors, "key"));
    let d = v.variant(true);
    assert_eq!(
        argb(0xFF0000DD),
        col(&d.colors, "key"),
        "a light colour the dark set does not give: again, with the dark roles"
    );
    assert_eq!(argb(0xFF0000DD), col(&d.colors, "bar"));
    let menu = solid(fill_of(values_of(&v, v.styles.len() - 1)));
    assert_eq!(Argb(0xFF0000AAu32 as i32), v.color(&menu));
    assert_eq!(Argb(0xFF0000DDu32 as i32), d.color(&menu));
    let only_dark = read_with(
        &material_light_source().replace(ROOT, "variants=\"dark\"").replace(
            "<color name=\"key\" value=\"#fbfbfc\"/>",
            "<color name=\"key\" value=\"system(primary, #fbfbfc)\"/>",
        ),
        &system,
    );
    assert_eq!(argb(0xFF0000DD), col(&only_dark.colors, "key"));
}

#[test]
fn dark_cycles_and_problems_once() {
    let source = material_light_source();
    let with_dark = |colors: &str| {
        source
            .replace(ROOT, "variants=\"light dark\"")
            .replace("</colors>", &format!("</colors>\n<colors variant=\"dark\">{colors}</colors>"))
    };
    let cyc = source
        .replace("<color name=\"keyText\" value=\"#37474f\"/>", "<color name=\"keyText\" value=\"@key\"/>")
        .replace(ROOT, "variants=\"light dark\"")
        .replace("</colors>", "</colors>\n<colors variant=\"dark\"><color name=\"key\" value=\"@keyText\"/></colors>");
    let p = problems(&cyc);
    assert!(!p.is_empty() && p.iter().all(|x| x.ends_with("is defined by itself in the dark colours")), "{p:?}");
    let broken = with_dark("<color name=\"bar\" value=\"#000000\"/>")
        .replace("<color name=\"key\" value=\"#fbfbfc\"/>", "<color name=\"key\" value=\"@nothing\"/>");
    let p = problems(&broken);
    assert_eq!(1, p.iter().filter(|x| x.starts_with("@nothing is no colour")).count(), "{p:?}");
    let two = source
        .replace("<color name=\"key\" value=\"#fbfbfc\"/>", "<color name=\"key\" value=\"@nothing\"/>")
        .replace("<color name=\"keyText\" value=\"#37474f\"/>", "<color name=\"keyText\" value=\"@nothing\"/>");
    assert_eq!(2, problems(&two).iter().filter(|x| *x == "@nothing is no colour").count());
}

#[test]
fn app_versions_compared() {
    assert!(reader::newer("0.6.0", "0.5.2"));
    assert!(reader::newer("0.6.1", "v0.6.0-12-gabcdef"));
    assert!(!reader::newer("0.6.0", "0.6.0-12-gabcdef"));
    assert!(!reader::newer("0.6.0", "0.6"), "no patch: cannot tell");
    assert!(!reader::newer("0.6.0", "dev"), "garbage: cannot tell");
    assert!(!reader::newer("0.6.0", ""));
    assert!(!reader::newer("1.0.0", "0.6.0.1"));
    assert!(reader::newer("0.10.0", "0.9.9"), "numbers, not text");
    assert!(!reader::newer("0.6.0", "0.6.0-beta1"), "a beta of the version is not older");
}

#[test]
fn a_later_builds_file_is_told_whether_or_not_it_reads() {
    let head = format!("<theme xmlns=\"{}\" name=\"x\"", reader::NAMESPACE);
    let later = |rest: &str, app: Option<&str>| reader::later_builds(&format!("{head}{rest}"), app);
    assert!(later(" version=\"5.0\"><colors/></theme>", Some("0.6.0")), "a later format");
    assert!(later(" version=\"5\"><colors/></theme>", Some("0.6.0")), "a later format, its major alone");
    assert!(
        later(" version=\"4.0\"><meta min-app=\"0.7.0\"/><whatever/></theme>", Some("0.6.0")),
        "a later app's, not read here"
    );
    assert!(!later(" version=\"4.3\"><meta min-app=\"0.6.0\"/></theme>", Some("0.6.0")));
    assert!(!later(" version=\"4.0\"><colors/>", Some("0.6.0")), "no XML: cannot tell");
    assert!(!reader::later_builds("<layout version=\"9.0\"/>", Some("0.6.0")), "no theme");
    assert!(!later(" version=\"x\"/>", Some("0.6.0")));
    assert!(later(" version=\"5.0\"><colors/></theme>", None), "a later format, in a dev build");
    assert!(!later(" version=\"4.0\"><meta min-app=\"9.0.0\"/></theme>", None), "a dev build reads any app's");
}

#[test]
fn a_dark_version_without_dark_colours_takes_the_dark_roles() {
    let system = sys(&[("primary", 0xFF0000AA)], &[("primary", 0xFF0000DD)]);
    let source = material_light_source();
    let s = source
        .replace(ROOT, "variants=\"light dark\"")
        .replace("<color name=\"key\" value=\"#fbfbfc\"/>", "<color name=\"key\" value=\"system(primary, #fbfbfc)\"/>");
    let t = read_with(&s, &system);
    assert_eq!(argb(0xFF0000AA), col(&t.colors, "key"));
    assert_eq!(argb(0xFF0000DD), col(&t.variant(true).colors, "key"));
    assert_eq!(argb(0xFF0000AA), col(&t.variant(true).variant(false).colors, "key"));
    assert!(read(&source).dark_colors.is_none());
}

#[test]
fn pictures_and_previews_are_strict() {
    let source = material_light_source();
    let picture = "<picture src=\"bg.png\" animated=\"1\"><cut orientation=\"portrait\" file=\"p.png\"/></picture>";
    let p = problems(&source.replace("</colors>", &format!("</colors>\n{picture}")));
    assert!(p.len() == 1 && p[0].contains("animated=\"1\""), "{p:?}");
    // a no-break space first: a white space on JS's \s, not the JVM's; refused on both
    let nbsp = "\u{a0}bg.png";
    let plain = picture.replace("animated=\"1\" ", "").replace("bg.png", nbsp);
    assert!(!problems(&source.replace("</colors>", &format!("</colors>\n{plain}"))).is_empty());
    let meta = format!("<meta preview=\"{nbsp}\"/>").replace("bg.png", "p.png");
    let p = problems(&source.replace("  <colors>", &format!("{meta}\n  <colors>")));
    assert!(p.len() == 1 && p[0].contains("preview="), "{p:?}");
}

#[test]
fn problems_are_keyed_by_colour_and_table() {
    let one_line = material_light_source().replace(
        "<color name=\"key\" value=\"#fbfbfc\"/>",
        "<color name=\"key\" value=\"@nothing\"/><color name=\"x1\" value=\"@nothing\"/>",
    );
    let p = problems(&one_line);
    assert_eq!(2, p.iter().filter(|x| *x == "@nothing is no colour").count(), "{p:?}");
    let both = one_line
        .replace(ROOT, "variants=\"light dark\"")
        .replace("</colors>", "</colors>\n<colors variant=\"dark\"><color name=\"key\" value=\"@nothing\"/></colors>");
    assert_eq!(
        vec!["@nothing is no colour", "@nothing is no colour", "@nothing is no colour in the dark colours"],
        problems(&both).into_iter().filter(|x| x.contains("@nothing")).collect::<Vec<_>>()
    );
}

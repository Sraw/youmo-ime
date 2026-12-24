//! Kotlin `ThemeReader`: a theme file read and checked, theme-4.xsd's rules plus what an import checks beyond them.
use super::colors::{Argb, ColorExpr};
use super::features;
use super::model::{KeySound, Meta, Picture, Style, SystemColors, Theme};
use super::selector::{self, Selector, Set};
use super::sound_key::{SINGLE, SoundKey};
use super::values::{self, Fill, Shown, Value};
use crate::icons;
use crate::kt::{OMap, len16, oget, oput, trim};
use crate::parsed::{Parsed, Problems};
use crate::pat;
use crate::xml::{self, Attributes, XmlElement};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

pub const NAMESPACE: &str = "https://youmo-ime/theme/4";
pub const MAX_STYLES: usize = 1000;
/// A pack's, Kotlin's `LookTheme.MAX_STYLES`: an App theme's single keys each with a face of their own, written as 4.0.
pub const PACK_MAX_STYLES: usize = 4100;
/// A theme's selectors over all of its styles, Kotlin's `ThemeReader.MAX_SELECTORS`: each is asked of every key drawn.
pub const MAX_SELECTORS: usize = 20_000;
const MAX_FONTS: usize = 4;
const MAX_ICONS: usize = 200;
const MAX_COLORS: usize = 200;
pub const MAX_NAME: usize = 64;
const MAX_META: usize = 64;
const MAX_BLUR: f64 = 25.0;
pub const MAX_SOUNDS: usize = 16;
pub const MAX_KEY_SOUNDS: usize = 256;
pub const MAX_SOUND_SELECTORS: usize = 1000;

pub const REQUIRED_COLORS: [&str; 24] = [
    "background",
    "bar",
    "keyboard",
    "key",
    "keyText",
    "candidateText",
    "candidateLabel",
    "candidateComment",
    "altKey",
    "altKeyText",
    "accentKey",
    "accentKeyText",
    "keyPressHighlight",
    "keyShadow",
    "popupBackground",
    "popupText",
    "spaceBar",
    "divider",
    "clipboardEntry",
    "genericActiveBackground",
    "genericActiveForeground",
    "keyBorder",
    "keyHint",
    "toolbarIcon",
];

fn version_ok(s: &str) -> bool {
    s.strip_prefix("4.").is_some_and(|d| pat::digits(d, 1, usize::MAX))
}

fn var_name(s: &str) -> bool {
    pat::font(s)
}

fn sound_key_ok(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|c| c.is_ascii_lowercase())
        && s.len() <= 32
        && c.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `[0-9]{1,4}\.[0-9]{1,4}\.[0-9]{1,4}`.
fn app_version(s: &str) -> bool {
    let p: Vec<&str> = s.split('.').collect();
    p.len() == 3 && p.iter().all(|x| pat::digits(x, 1, 4))
}

/// PREVIEW: `[^/\\:*?"<>| \t\n\r\f\x0B ][^/\\:*?"<>|]{0,122}\.(png|webp)`.
fn preview_ok(s: &str) -> bool {
    let stem = s.strip_suffix(".png").or_else(|| s.strip_suffix(".webp"));
    let Some(stem) = stem else { return false };
    let bad = |c: char| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
    let mut it = stem.chars();
    let Some(f) = it.next() else { return false };
    !bad(f)
        && !matches!(f, ' ' | '\t' | '\n' | '\r' | '\u{0C}' | '\u{0B}' | '\u{A0}')
        && stem.chars().count() <= 123
        && it.all(|c| !bad(c))
}

/// Kotlin `ThemeReader.theme(source, …)`.
pub fn theme(source: &str, system: &SystemColors, app_version: Option<&str>, max_styles: usize) -> Parsed<Theme> {
    match xml::parse(source, false) {
        Parsed::Failed(p) => Parsed::Failed(p),
        Parsed::Ok { value, .. } => theme_of(&value, system, app_version, max_styles),
    }
}

pub fn theme_plain(source: &str) -> Parsed<Theme> {
    theme(source, &SystemColors::default(), None, MAX_STYLES)
}

fn ignored(what: &str) -> String {
    format!("{what} is not supported by this version, ignored")
}

pub(super) fn distinct<T: Clone + Eq + Hash>(v: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut seen = HashSet::new();
    v.into_iter().filter(|x| seen.insert(x.clone())).collect()
}

/// Kotlin `ThemeReader.theme(root, …)`: a theme comes from anywhere, so whatever goes wrong reading it is a problem.
pub fn theme_of(
    root: &XmlElement,
    system: &SystemColors,
    app_version: Option<&str>,
    max_styles: usize,
) -> Parsed<Theme> {
    crate::parsed::safely("the theme could not be read", root.line, || read(root, system, app_version, max_styles))
}

fn read(root: &XmlElement, system: &SystemColors, app_version: Option<&str>, max_styles: usize) -> Parsed<Theme> {
    if root.name != "theme" {
        return Parsed::failed(root.line, format!("the root is <{}>, not <theme>", root.name));
    }
    let mut p = Problems::new();
    let (name, variants, version) = {
        let mut a = Attributes::new(root, &mut p);
        if a.string("xmlns").as_deref() != Some(NAMESPACE) {
            a.problem(format!("xmlns= must be {NAMESPACE}"));
        }
        let name = a.required("name");
        if let Some(n) = &name
            && (trim(n).is_empty() || len16(n) > MAX_NAME)
        {
            a.problem(format!("name= must be 1–{MAX_NAME} characters"));
        }
        let variants = variants(&mut a);
        let version = a.matching("version", version_ok, "4.x").or_else(|| a.required("version"));
        a.done();
        (name, variants, version)
    };
    const ORDER: [&str; 8] = ["meta", "colors", "picture", "font", "style", "icon", "sounds", "pet"];
    let idx = |n: &str| ORDER.iter().position(|o| *o == n).unwrap_or(0);
    let ordered: Vec<&XmlElement> = root.children.iter().filter(|c| ORDER.contains(&c.name.as_str())).collect();
    if let Some(w) = ordered.windows(2).find(|w| idx(&w[0].name) > idx(&w[1].name)) {
        p.add(
            w[1].line,
            format!("<{}> is out of order (meta, colors, picture, font, style, icon, sounds, pet)", w[1].name),
        );
    }
    for c in root.children.iter().filter(|c| !ORDER.contains(&c.name.as_str())) {
        p.add(c.line, format!("<{}> is not allowed in <theme>", c.name));
    }
    let metas: Vec<&XmlElement> = root.all("meta").collect();
    if metas.len() > 1 {
        p.add(metas[1].line, "<meta> given twice");
    }
    let meta = metas.first().map(|m| meta(m, &mut p, app_version));
    let (colors, dark_colors) = color_tables(root, variants, &mut p, system);
    let dark = variants == (false, true);
    let (picture_, dark_picture) = features::pictures(root, variants, &mut p, &picture);
    let font_els: Vec<&XmlElement> = root.all("font").collect();
    let fonts = named_all(&at_most(&font_els, MAX_FONTS, &mut p, "fonts"), &mut p, "font");
    let icon_els: Vec<&XmlElement> = root.all("icon").collect();
    let icons_ = named_all(&at_most(&icon_els, MAX_ICONS, &mut p, "icons"), &mut p, "icon");
    let tinted: Vec<String> = distinct(
        icon_els
            .iter()
            .filter(|e| e.get("tint") == Some("true"))
            .filter_map(|e| e.get("name"))
            .filter(|n| oget(&icons_, *n).is_some())
            .map(str::to_string),
    );
    let style_els: Vec<&XmlElement> = root.all("style").collect();
    if style_els.len() > max_styles {
        p.add(style_els[max_styles].line, format!("over {max_styles} styles"));
    }
    let color_names: HashSet<&str> = colors.iter().map(|(k, _)| k.as_str()).collect();
    let font_names: HashSet<&str> = fonts.iter().map(|(k, _)| k.as_str()).collect();
    let icon_names: HashSet<&str> = icons_.iter().map(|(k, _)| k.as_str()).collect();
    let mut styles = Vec::new();
    for (i, el) in style_els.iter().take(max_styles).enumerate() {
        if let Some(s) = style(el, i as i32, &mut p, &color_names, &font_names, &icon_names) {
            styles.push(s);
        }
    }
    if styles.iter().map(|s| s.selectors.len()).sum::<usize>() > MAX_SELECTORS {
        p.add(root.line, format!("over {MAX_SELECTORS} selectors"));
    }
    undrawn_icons(&icon_els, &icons_, &styles, &mut p);
    features::stickers(&styles, &mut p);
    let sounds_els: Vec<&XmlElement> = root.all("sounds").collect();
    if sounds_els.len() > 1 {
        p.add(sounds_els[1].line, "<sounds> given twice");
    }
    let (sound_files, key_sounds) = sounds_els.first().map(|e| sounds(e, &mut p)).unwrap_or_default();
    if let Some(pic) = [&picture_, &dark_picture].into_iter().flatten().find(|x| x.animated) {
        see_through_warnings(&styles, pic.brightness, &mut p);
    }
    let pet_els: Vec<&XmlElement> = root.all("pet").collect();
    let pet = crate::pet::reader::read(&pet_els, &mut p);
    if !p.is_empty() {
        return Parsed::Failed(p.all().to_vec());
    }
    let drawn = if dark { dark_colors.clone().unwrap_or_else(|| colors.clone()) } else { colors.clone() };
    let t = Theme {
        name: name.unwrap_or_default(),
        dark,
        version: version.unwrap_or_default(),
        colors: drawn,
        styles: Rc::new(styles),
        fonts,
        icons: icons_,
        picture: picture_,
        variants,
        base_colors: colors,
        dark_colors,
        meta: meta.clone(),
        system_colors: system.clone(),
        sound_files,
        key_sounds: Rc::new(key_sounds),
        dark_picture,
        tinted_icons: tinted,
        pet,
    };
    features::min_app(&t, meta.as_ref(), root, &mut p);
    Parsed::Ok { value: t, warnings: p.warned().to_vec() }
}

fn variants(a: &mut Attributes<'_>) -> (bool, bool) {
    let given = a.string("variants").is_some() || a.string("dark").is_some();
    let dark = a.boolean("dark");
    let v = a.one_of("variants", &["light", "dark", "light dark"]);
    if a.string("dark").is_some() && a.string("variants").is_some() {
        a.problem("dark= and variants= both given");
    }
    if !given {
        a.problem("variants= is required");
    }
    match v.as_deref() {
        Some("light") => (true, false),
        Some("dark") => (false, true),
        Some("light dark") => (true, true),
        _ => {
            if dark.unwrap_or(false) {
                (false, true)
            } else {
                (true, false)
            }
        }
    }
}

fn meta(el: &XmlElement, p: &mut Problems, app_version: Option<&str>) -> Meta {
    let m = {
        let mut a = Attributes::new(el, p);
        let what = format!("1–{MAX_META} characters");
        let text = |a: &mut Attributes<'_>, n: &str| {
            a.value(n, &what, |v| (!trim(v).is_empty() && len16(v) <= MAX_META).then(|| v.to_string()))
        };
        let m = Meta {
            author: text(&mut a, "author"),
            version: text(&mut a, "version"),
            license: text(&mut a, "license"),
            min_app: a.matching("min-app", app_version_ok, "a version like 0.6.0"),
            preview: a.matching("preview", preview_ok, "a .png or .webp file name"),
        };
        a.done();
        m
    };
    for c in &el.children {
        p.add(c.line, format!("<{}> is not allowed in <meta>", c.name));
    }
    if let (Some(min), Some(app)) = (m.min_app.as_deref(), app_version)
        && newer(min, app)
    {
        p.add(el.line, format!("the theme needs the app {min} or newer, this is {app}"));
    }
    m
}

fn app_version_ok(s: &str) -> bool {
    app_version(s)
}

/// Whether [source] is a later build's theme: `version=` past 4.x, or `<meta min-app>` newer than [app].
pub fn later_builds(source: &str, app: Option<&str>) -> bool {
    let Parsed::Ok { value: root, .. } = xml::parse(source, false) else { return false };
    if root.name != "theme" {
        return false;
    }
    let format = root.get("version").and_then(|v| {
        let (m, rest) = v.split_once('.').map_or((v, None), |(a, b)| (a, Some(b)));
        let ok = pat::digits(m, 1, 4) && rest.is_none_or(|r| pat::digits(r, 1, 4));
        if ok { m.parse::<i32>().ok() } else { None }
    });
    if format.is_some_and(|f| f > 4) {
        return true;
    }
    app.is_some_and(|app| root.all("meta").any(|m| m.get("min-app").is_some_and(|v| newer(v, app))))
}

/// Either not three numbers: false, it cannot tell.
pub fn newer(version: &str, app: &str) -> bool {
    fn numbers(v: &str) -> Option<Vec<i32>> {
        let v = v.strip_prefix('v').unwrap_or(v);
        let v = v.split('-').next().unwrap_or(v);
        app_version(v).then(|| v.split('.').map(|x| x.parse().unwrap_or(0)).collect())
    }
    let (Some(x), Some(y)) = (numbers(version), numbers(app)) else { return false };
    (0..3).find(|&i| x[i] != y[i]).is_some_and(|i| x[i] > y[i])
}

type Raw = OMap<String, (ColorExpr, i32)>;

fn color_tables(
    root: &XmlElement,
    variants: (bool, bool),
    p: &mut Problems,
    system: &SystemColors,
) -> (OMap<String, Argb>, Option<OMap<String, Argb>>) {
    let (dark_els, base_els): (Vec<&XmlElement>, Vec<&XmlElement>) =
        root.all("colors").partition(|e| e.get("variant") == Some("dark"));
    if base_els.len() != 1 {
        p.add(root.line, "<theme> needs one <colors>");
    }
    if dark_els.len() > 1 {
        p.add(dark_els[1].line, "<colors variant=\"dark\"> given twice");
    }
    if !dark_els.is_empty() && !variants.1 {
        p.add(dark_els[0].line, "<colors variant=\"dark\"> in a theme with no dark variant");
    }
    let base_raw = base_els.first().map(|e| raw_colors(e, p, true)).unwrap_or_default();
    let mut reported: HashSet<(bool, String, String)> = HashSet::new();
    let colors = resolved(&base_raw, p, system.of(variants == (false, true)), &mut reported, None);
    // whenever there is a dark version its system() colours are the dark roles, with or without <colors variant="dark">
    let dark_colors = if !variants.1 {
        None
    } else {
        let over = dark_els.first().map(|e| raw_colors(e, p, false)).unwrap_or_default();
        for (k, v) in &over {
            if oget(&base_raw, k.as_str()).is_none() {
                p.add(v.1, format!("the colour {k} is not in the light <colors>"));
            }
        }
        let mut all = base_raw.clone();
        for (k, v) in &over {
            oput(&mut all, k.clone(), v.clone());
        }
        let keys: Vec<String> = over.iter().map(|(k, _)| k.clone()).collect();
        Some(resolved(&all, p, &system.dark, &mut reported, Some(&keys)))
    };
    (colors, dark_colors)
}

fn raw_colors(el: &XmlElement, p: &mut Problems, required: bool) -> Raw {
    {
        let mut a = Attributes::new(el, p);
        a.one_of("variant", &["dark"]);
        a.done();
    }
    let mut raw: Raw = Vec::new();
    if el.children.len() > MAX_COLORS {
        p.add(el.line, format!("over {MAX_COLORS} colours"));
    }
    for c in el.children.iter().take(MAX_COLORS) {
        let Some((name, value)) = color(c, p) else { continue };
        if oget(&raw, name.as_str()).is_some() {
            p.add(c.line, format!("the colour {name} is given twice"));
        }
        oput(&mut raw, name, (value, c.line));
    }
    if required {
        let missing: Vec<&str> = REQUIRED_COLORS.iter().copied().filter(|r| oget(&raw, *r).is_none()).collect();
        if !missing.is_empty() {
            p.add(el.line, format!("colours missing: {}", missing.join(" ")));
        }
    }
    raw
}

fn color(c: &XmlElement, p: &mut Problems) -> Option<(String, ColorExpr)> {
    if c.name != "color" {
        p.add(c.line, format!("<{}> is not allowed in <colors>", c.name));
        return None;
    }
    let mut a = Attributes::new(c, p);
    let name = a.matching("name", var_name, "a colour name").or_else(|| a.required("name"));
    let value = a.value("value", "a colour", ColorExpr::parse).or_else(|| {
        a.required("value");
        None
    });
    a.done();
    Some((name?, value?))
}

// those naming something missing or themselves are left out and reported once per table, colour and message
fn resolved(
    raw: &Raw,
    p: &mut Problems,
    system: &OMap<String, Argb>,
    reported: &mut HashSet<(bool, String, String)>,
    dark: Option<&[String]>,
) -> OMap<String, Argb> {
    struct W<'a> {
        raw: &'a Raw,
        system: &'a OMap<String, Argb>,
        done: HashMap<String, Argb>,
        seen: HashSet<String>,
        found: Vec<(String, i32, String)>,
    }
    fn resolve(w: &mut W<'_>, name: &str) -> Option<Argb> {
        if let Some(v) = w.done.get(name) {
            return Some(*v);
        }
        let (expr, line) = oget(w.raw, name)?.clone();
        if !w.seen.insert(name.to_string()) {
            w.found.push((name.to_string(), line, format!("the colour {name} is defined by itself")));
            return None;
        }
        // the closure cannot borrow w mutably twice: resolve the references first, as Kotlin's walk would, in order
        let v = resolve_expr(w, &expr);
        w.seen.remove(name);
        if v.is_none() {
            for r in expr.refs() {
                if oget(w.raw, r.as_str()).is_none() {
                    w.found.push((name.to_string(), line, format!("@{r} is no colour")));
                }
            }
        }
        if let Some(v) = v {
            w.done.insert(name.to_string(), v);
        }
        v
    }
    // ColorExpr::resolve with the walk as its variables
    fn resolve_expr(w: &mut W<'_>, e: &ColorExpr) -> Option<Argb> {
        match e {
            ColorExpr::Literal(a) => Some(*a),
            ColorExpr::Ref(n) => resolve(w, n),
            ColorExpr::Fn { .. } => {
                // resolve every argument first (Kotlin stops at the first null)
                let ColorExpr::Fn { name, args, percent } = e else { unreachable!() };
                let mut lits = Vec::new();
                for a in args {
                    lits.push(ColorExpr::Literal(resolve_expr(w, a)?));
                }
                ColorExpr::Fn { name: name.clone(), args: lits, percent: *percent }.resolve(&|_| None, &|_| None)
            }
            ColorExpr::System { name, fallback } => {
                let f = resolve_expr(w, fallback)?;
                Some(oget(w.system, name.as_str()).copied().unwrap_or(f))
            }
        }
    }
    let mut w = W { raw, system, done: HashMap::new(), seen: HashSet::new(), found: Vec::new() };
    let where_ = if dark.is_some() { " in the dark colours" } else { "" };
    for (k, _) in raw {
        resolve(&mut w, k);
        for (colour, line, message) in std::mem::take(&mut w.found) {
            let in_dark = dark.is_some_and(|d| d.contains(&colour));
            if reported.insert((in_dark, colour, message.clone())) {
                p.add(line, format!("{message}{where_}"));
            }
        }
    }
    raw.iter().filter_map(|(k, _)| w.done.get(k).map(|v| (k.clone(), *v))).collect()
}

// over an animated picture a view is only darkened, never lighter than the board, so text meant for a lighter one may not read
fn see_through_warnings(styles: &[Style], board: f64, p: &mut Problems) {
    for s in styles {
        for (name, v) in &s.values {
            let Value::OfFill(Fill::Picture { blur_dp, brightness, .. }) = v else { continue };
            if blur_dp.unwrap_or(0.0) > 0.0 {
                p.warn(s.line, format!("{name}=\"picture(…)\"'s blur over an animated <picture> is not drawn"));
            }
            if brightness.unwrap_or(board) > board {
                p.warn(s.line, format!("{name}=\"picture(…)\" over an animated <picture> is no lighter than its brightness: check the text reads"));
            }
        }
    }
}

fn picture(el: &XmlElement, p: &mut Problems) -> Option<Picture> {
    let (src, brightness, blur, animated) = {
        let mut a = Attributes::new(el, p);
        a.one_of("variant", &["dark"]);
        let src = a.matching("src", pat::theme_file, "a file name").or_else(|| a.required("src"));
        let brightness =
            a.value("brightness", "0%–100%", |v| values::percent(v).filter(|x| *x <= 100.0)).unwrap_or(100.0);
        let blur = a.value("blur", "0dp–25dp", |v| values::dp(v, MAX_BLUR, false)).unwrap_or(0.0);
        let animated = a.one_of("animated", &["true", "false"]).as_deref() == Some("true");
        a.done();
        (src, brightness, blur, animated)
    };
    // a per-frame blur costs too much battery
    if animated && blur > 0.0 {
        p.warn(el.line, "blur= on an animated <picture> is not drawn: its frames are not blurred");
    }
    let mut cuts: OMap<String, String> = Vec::new();
    for cut in &el.children {
        if cut.name != "cut" {
            p.add(cut.line, format!("<{}> is not allowed in <picture>", cut.name));
            continue;
        }
        let mut ca = Attributes::new(cut, p);
        let orientation = ca.one_of("orientation", &["portrait", "landscape"]).or_else(|| ca.required("orientation"));
        let file = ca.matching("file", pat::theme_file, "a file name").or_else(|| ca.required("file"));
        ca.string("rect");
        ca.one_of("rotation", &["0", "90", "180", "270"]);
        ca.done();
        if let (Some(o), Some(f)) = (orientation, file) {
            oput(&mut cuts, o, f);
        }
    }
    if cuts.is_empty() {
        p.add(el.line, "<picture> needs a <cut>");
    }
    src.map(|src| Picture { src, brightness, blur_dp: blur, cuts, animated })
}

fn at_most<'a>(els: &[&'a XmlElement], max: usize, p: &mut Problems, what: &str) -> Vec<&'a XmlElement> {
    if els.len() > max {
        p.add(els[max].line, format!("over {max} {what}"));
    }
    els.iter().take(max).copied().collect()
}

fn named_all(els: &[&XmlElement], p: &mut Problems, what: &str) -> OMap<String, String> {
    let mut out: OMap<String, String> = Vec::new();
    for el in els {
        let Some((name, src)) = named(el, p, "src") else { continue };
        if oget(&out, name.as_str()).is_some() {
            p.add(el.line, format!("the {what} {name} is given twice"));
        }
        oput(&mut out, name, src);
    }
    out
}

fn named(el: &XmlElement, p: &mut Problems, file: &str) -> Option<(String, String)> {
    let mut a = Attributes::new(el, p);
    let name = if el.name == "icon" {
        a.matching("name", pat::kebab, "an icon name")
    } else {
        a.matching("name", var_name, "a font name")
    };
    let src = a.matching(file, pat::theme_file, "a file name");
    if name.is_none() {
        a.required("name");
    }
    if src.is_none() {
        a.required(file);
    }
    if el.name == "icon" {
        features::icon(&mut a, src.as_deref());
    }
    a.done();
    Some((name?, src?))
}

fn namespace(name: &str) -> bool {
    name == "xmlns" || name.starts_with("xmlns:") || name.starts_with("xsi:")
}

fn sounds(el: &XmlElement, p: &mut Problems) -> (Vec<(String, String)>, Vec<KeySound>) {
    for (k, _) in el.attributes.iter().filter(|(k, _)| !namespace(k)) {
        p.warn(el.line, ignored(&format!("<sounds {k}=>")));
    }
    let mut out: Vec<(String, String)> = Vec::new();
    let mut keys = Vec::new();
    let children: Vec<&XmlElement> = el.children.iter().collect();
    for s in at_most(&children, MAX_SOUNDS, p, "sounds") {
        let Some((key, src)) = sound(s, p) else { continue };
        if out.iter().any(|(k, _)| *k == key) {
            p.add(s.line, format!("the sound {key} is given twice"));
        }
        if key == SINGLE {
            keys = key_sounds(s, p);
        } else {
            if SoundKey::of(&key).is_none() {
                p.warn(s.line, ignored(&format!("<sound key=\"{key}\">")));
            }
            for c in &s.children {
                p.warn(c.line, ignored(&format!("<{}> in <sound>", c.name)));
            }
        }
        out.push((key, src));
    }
    (out, keys)
}

fn key_sounds(el: &XmlElement, p: &mut Problems) -> Vec<KeySound> {
    for c in el.children.iter().filter(|c| c.name != "key") {
        p.warn(c.line, ignored(&format!("<{}> in <sound>", c.name)));
    }
    let keys: Vec<&XmlElement> = el.all("key").collect();
    let out: Vec<KeySound> =
        at_most(&keys, MAX_KEY_SOUNDS, p, "single keys' sounds").into_iter().filter_map(|k| key_sound(k, p)).collect();
    if out.iter().map(|k| k.selectors.len()).sum::<usize>() > MAX_SOUND_SELECTORS {
        p.add(el.line, format!("over {MAX_SOUND_SELECTORS} selectors in <sounds>"));
    }
    out
}

fn key_sound(el: &XmlElement, p: &mut Problems) -> Option<KeySound> {
    for (k, _) in el.attributes.iter().filter(|(k, _)| k != "select" && k != "src" && !namespace(k)) {
        p.warn(el.line, ignored(&format!("<key {k}=>")));
    }
    let mut a = Attributes::new(el, p);
    let select = a.required("select");
    let file = a.matching("src", pat::theme_file, "a file name").or_else(|| a.required("src"));
    let select = select?;
    let selectors = Selector::parse_list(&select);
    match &selectors {
        None => p.add(el.line, format!("select=\"{select}\" is no selector")),
        Some(l)
            if l.iter()
                .any(|s| s.widget != "key" || !s.scenes.is_empty() || !s.states.is_empty() || s.part.is_some()) =>
        {
            p.add(
                el.line,
                format!("select=\"{select}\": a key's sound is chosen by the key alone, no scene, state or part"),
            )
        }
        _ => {}
    }
    Some(KeySound { selectors: selectors?, file: file? })
}

fn sound(s: &XmlElement, p: &mut Problems) -> Option<(String, String)> {
    if s.name != "sound" {
        p.add(s.line, format!("<{}> is not allowed in <sounds>", s.name));
        return None;
    }
    let (key, src) = {
        let mut a = Attributes::new(s, p);
        let key = a.matching("key", sound_key_ok, "a sound's class").or_else(|| a.required("key"));
        let src = a.matching("src", pat::theme_file, "a file name").or_else(|| a.required("src"));
        (key, src)
    };
    for (k, _) in s.attributes.iter().filter(|(k, _)| k != "key" && k != "src" && !namespace(k)) {
        p.warn(s.line, ignored(&format!("<sound {k}=>")));
    }
    Some((key?, src?))
}

// drawn nowhere, though a theme's own layout may use it
fn undrawn_icons(els: &[&XmlElement], icons_: &OMap<String, String>, styles: &[Style], p: &mut Problems) {
    let used: HashSet<&str> = styles
        .iter()
        .flat_map(|s| s.values.iter())
        .filter_map(|(_, v)| match v {
            Value::OfShown(Shown::Icon(n)) => Some(n.as_str()),
            _ => None,
        })
        .collect();
    for (name, _) in icons_ {
        if icons::is_icon(name) || used.contains(name.as_str()) {
            continue;
        }
        let line = els.iter().find(|e| e.get("name") == Some(name.as_str())).map_or(0, |e| e.line);
        p.warn(line, format!("<icon name=\"{name}\"> is no icon of the app's and no icon() names it: it is not drawn"));
    }
}

const NAVBAR: &str = "navbar";
const HANDLE: &str = "handle";
const PAD_BOARD: &str = "handwriting";
const PAD_KEY: &str = "pad";

fn style(
    el: &XmlElement,
    order: i32,
    p: &mut Problems,
    colors: &HashSet<&str>,
    fonts: &HashSet<&str>,
    icons_: &HashSet<&str>,
) -> Option<Style> {
    let mut a = Attributes::new(el, p);
    let select = a.required("select");
    let selectors = select.as_ref().and_then(|s| {
        let l = Selector::parse_list(s);
        if l.is_none() {
            a.problem(format!("select=\"{s}\" is no selector"));
        }
        l
    });
    let sels: &[Selector] = selectors.as_deref().unwrap_or(&[]);
    let mut values: OMap<String, Value> = Vec::new();
    let mut reserved = 0;
    for prop in values::properties() {
        if el.get(&prop).is_none() {
            continue;
        }
        let v = a
            .value(&prop, &format!("a value of {prop}"), |raw| values::read(&prop, raw).or_else(|| follow(&prop, raw)));
        let is_follow = v == Some(Value::Word(values::FOLLOW.into()));
        if is_follow && sels.iter().any(|s| s.widget != NAVBAR) {
            a.problems.warn(el.line, "color=\"follow\" is the navigation bar's alone: ignored");
            reserved += 1;
        } else if let Some(v) = v {
            oput(&mut values, prop, v);
        }
    }
    reserved += sizes_and_reserved(el, &mut a, colors, sels, &mut values);
    reserved += features::old_sticker(&mut values, el.line, a.problems);
    a.done();
    if selectors.is_some() {
        selector_warnings(el, a.problems, sels);
        frame(sels, &values, el.line, a.problems);
    }
    named_values(&values, &mut a, colors, fonts, icons_);
    let line = el.line;
    let p = a.problems;
    if selectors.is_some() {
        let props: Vec<&str> = values.iter().map(|(k, _)| k.as_str()).collect();
        read_elsewhere(sels, &props, line, p);
        features::key_only(sels, &props, line, p);
        reserved += shapes(sels, &mut values, line, p);
        unread(sels, &values, line, p);
    }
    if values.is_empty() && reserved == 0 {
        p.add(line, "<style>: a style that sets nothing");
    }
    selectors.map(|selectors| Style { selectors, values, order, line })
}

// a keyboard's size only on a bare keyboard style; elsewhere read but warned of and ignored
fn sizes_and_reserved(
    el: &XmlElement,
    a: &mut Attributes<'_>,
    colors: &HashSet<&str>,
    sels: &[Selector],
    values: &mut OMap<String, Value>,
) -> i32 {
    let keyboard = sels.iter().any(|s| s.widget == "keyboard");
    let sized = if keyboard { sizes(el, a, sels, values) } else { 0 };
    let keyboards = keyboard && sels.iter().all(|s| s.widget == "keyboard");
    let handles = !sels.is_empty() && sels.iter().all(|s| s.widget == HANDLE);
    if handles {
        grip(el, a, values);
    }
    let bars = !sels.is_empty() && sels.iter().all(|s| s.widget == "bar");
    if bars && el.get("height").is_some() {
        let what = format!("{}%–{}%", values::MIN_BAR_HEIGHT as i32, values::MAX_BAR_HEIGHT as i32);
        if let Some(h) = a.value("height", &what, values::bar_height) {
            oput(values, "height".into(), Value::Percent(h));
        }
    }
    let mut ignored = 0;
    let tools = !sels.is_empty() && sels.iter().all(|s| s.widget == "toolbar" || s.tool().is_some());
    if tools && el.get("height").is_some() {
        // up to 0.8.0 any height= here was taken with a warning: a theme written then still imports
        match a.string("height").as_deref().and_then(values::tool_icon) {
            Some(h) => oput(values, "height".into(), Value::Percent(h)),
            None => {
                let (least, most) = (values::MIN_TOOL_ICON as i32, values::MAX_TOOL_ICON as i32);
                a.warn(format!("height= on the toolbar is {least}%–{most}%, ignored"));
                ignored = 1;
            }
        }
    }
    let skip: &[&str] = if keyboards {
        &values::KEYBOARD_SIZES
    } else if handles {
        &values::HANDLE_SIZES
    } else if bars || tools {
        &["height"]
    } else {
        &[]
    };
    sized + ignored + reserved_props(el, a, colors, skip)
}

fn grip(el: &XmlElement, a: &mut Attributes<'_>, values: &mut OMap<String, Value>) {
    for prop in values::HANDLE_SIZES.iter().filter(|p| el.get(p).is_some()) {
        let max = if *prop == "width" { values::MAX_GRIP_WIDTH_DP } else { values::MAX_GRIP_HEIGHT_DP };
        if let Some(v) = a.value(prop, &format!("0–{}dp", max as i32), |raw| values::grip_size(prop, raw)) {
            oput(values, (*prop).into(), Value::Number(v));
        }
    }
}

fn follow(prop: &str, raw: &str) -> Option<Value> {
    (prop == "color" && raw == values::FOLLOW).then(|| Value::Word(values::FOLLOW.into()))
}

// the frame is the system's outline: one radius and an elevation's shadow (no offset of its own)
fn frame(sels: &[Selector], values: &OMap<String, Value>, line: i32, p: &mut Problems) {
    if !sels.iter().any(|s| s.widget == "frame") {
        return;
    }
    if let Some(Value::OfShadow(s)) = oget(values, "shadow")
        && (s.dx != 0.0 || s.dy != 0.0)
    {
        p.warn(
            line,
            "shadow= of the frame has no offset (the system's, of its blur's height): its x and y are ignored",
        );
    }
    if let Some(Value::OfRadius(r)) = oget(values, "radius")
        && distinct(r.corners.iter().map(|c| c.to_bits())).len() > 1
    {
        p.warn(line, "radius= of the frame is one radius: its first is taken");
    }
}

// a later version's, or an input method the app lacks (misspelt, a missing table)
fn selector_warnings(el: &XmlElement, p: &mut Problems, sels: &[Selector]) {
    for r in distinct(sels.iter().filter_map(Selector::reserved)) {
        p.warn(el.line, ignored(&r));
    }
    let ims = distinct(
        sels.iter()
            .flat_map(|s| s.scenes.iter())
            .filter(|s| s.strip_prefix("im=").is_some_and(|i| !selector::IMS.contains(&i))),
    );
    for it in ims {
        if *it == format!("im={PAD_BOARD}") {
            p.warn(el.line, format!("@{it} selects nothing: handwriting is no input method now, it is written over the letters of the one in use"));
        } else {
            p.warn(el.line, format!("@{it} is no input method of this app: it selects nothing"));
        }
    }
}

fn colors_of(v: &Value) -> Vec<&ColorExpr> {
    match v {
        Value::OfColor(c) => vec![c],
        Value::OfShadow(s) => s.color.iter().collect(),
        Value::OfBorder(b) => b.color.iter().collect(),
        Value::OfFill(f) => match f {
            Fill::Solid(c) => vec![c],
            Fill::Linear { stops, .. } => stops.iter().map(|(c, _)| c).collect(),
            Fill::Picture { over, .. } => over.iter().collect(),
            Fill::Image { fallback, .. } => fallback.iter().collect(),
        },
        _ => Vec::new(),
    }
}

fn named_values(
    values: &OMap<String, Value>,
    a: &mut Attributes<'_>,
    colors: &HashSet<&str>,
    fonts: &HashSet<&str>,
    icons_: &HashSet<&str>,
) {
    for (_, v) in values {
        for r in colors_of(v).into_iter().flat_map(ColorExpr::refs) {
            if !colors.contains(r.as_str()) {
                a.problem(format!("@{r} is no colour"));
            }
        }
    }
    for font in ["font", "font-han", "font-latin"] {
        if let Some(Value::Word(w)) = oget(values, font)
            && w != "system"
            && !fonts.contains(w.as_str())
        {
            a.problem(format!("{font}=\"{w}\" is no <font>"));
        }
    }
    for (prop, v) in values {
        if let Value::OfShown(Shown::Icon(n)) = v
            && !icons::is_icon(n)
            && !icons_.contains(n.as_str())
        {
            a.problem(format!("{prop}=\"icon({n})\" is no icon of the app's nor an <icon> of the theme's"));
        }
    }
}

// a key's properties read from one part only: set on another part they do nothing, which a warning says
fn read_elsewhere(sels: &[Selector], props: &[&str], line: i32, p: &mut Problems) {
    for prop in props {
        let from = if prop.starts_with(values::RETURN_ICON) || *prop == "content" {
            "icon"
        } else if ["align", "space-content"].contains(prop) {
            "label"
        } else {
            continue;
        };
        for it in distinct(sels.iter().filter_map(|s| s.part.as_deref()).filter(|x| *x != from)) {
            p.warn(line, format!("{prop}= on a key's {it} does nothing: it is read from its {from}"));
        }
    }
}

fn window_reads(widget: &str) -> Option<&'static [&'static str]> {
    match widget {
        "frame" => Some(&["radius", "border", "shadow"]),
        HANDLE => Some(&["fill", "color", "icon-color", "width", "height"]),
        "side-button" => Some(&["fill", "icon-color", "shape", "radius", "overlay"]),
        "split-gap" => Some(&["fill", "radius"]),
        NAVBAR => Some(&["color"]),
        _ => None,
    }
}

fn states_text(states: &Set) -> String {
    states.iter().map(|s| format!(":{s}")).collect()
}

// warned of, as one may think it does something
fn unread_by_window(sels: &[Selector], props: &[&str], line: i32, p: &mut Problems) {
    for (w, states) in distinct(
        sels.iter().filter(|s| window_reads(&s.widget).is_some()).map(|s| (s.widget.clone(), s.states.clone())),
    ) {
        let on = format!("{w}{}", states_text(&states));
        let reads: &[&str] = if states.is_empty() {
            window_reads(&w).unwrap_or(&[])
        } else if w == "side-button" && states.len() == 1 && states.contains("pressed") {
            &["overlay"]
        } else {
            &[]
        };
        let said = if reads.is_empty() {
            "it reads nothing in that state".to_string()
        } else {
            format!("it reads {}", reads.join(" "))
        };
        for prop in props.iter().filter(|x| !reads.contains(x)) {
            p.warn(line, format!("{prop}= on {on} does nothing: {said}"));
        }
    }
}

// each told once, by its own table's check
pub fn read_by_table(widget: &str) -> bool {
    window_reads(widget).is_some()
        || selector::PANEL_WIDGETS.contains(&widget)
        || selector::BAR_WIDGETS.contains(&widget)
}

fn unread(sels: &[Selector], values: &OMap<String, Value>, line: i32, p: &mut Problems) {
    let props: Vec<&str> = values.iter().map(|(k, _)| k.as_str()).collect();
    unread_by_window(sels, &props, line, p);
    unread_by_panel(sels, &props, line, p);
    unread_by_bar(sels, values, line, p);
    unread_by_tools(sels, &props, line, p);
    // a panel's native view takes a colour; a picture or image fill is the scene's alone (PanelLooks.fill)
    if let Some(Value::OfFill(f)) = oget(values, "fill")
        && !matches!(f, Fill::Solid(_))
    {
        for w in distinct(sels.iter().map(|s| s.widget.as_str()).filter(|w| selector::PANEL_WIDGETS.contains(w))) {
            p.warn(line, format!("fill= on {w} is no colour: a panel's fill is a colour alone, ignored"));
        }
    }
    unread_pad(sels, &props, line, p);
    unread_motion(sels, &props, line, p);
}

pub fn popup_motion(widget: &str) -> Option<&'static [&'static str]> {
    match widget {
        "popup" | "preview" => Some(&["transition", "appear"]),
        "menu" => Some(&["appear"]),
        _ => None,
    }
}

const MOTION: [&str; 5] = ["transition", "press-scale", "press-sink", "effect", "appear"];

fn unread_motion(sels: &[Selector], props: &[&str], line: i32, p: &mut Problems) {
    let moving: Vec<&str> = MOTION.iter().copied().filter(|m| props.contains(m)).collect();
    if moving.is_empty() {
        return;
    }
    let others: Vec<&Selector> = sels.iter().filter(|s| !read_by_table(&s.widget)).collect();
    for w in distinct(others.iter().map(|s| s.widget.as_str()).filter(|w| *w != "key")) {
        for it in moving.iter().filter(|m| !popup_motion(w).unwrap_or(&[]).contains(m)) {
            let msg = if *it == "appear" {
                format!("appear= on {w} does nothing: only a popup, a preview or a menu comes up")
            } else if *it == "transition" && w == "menu" {
                "transition= on menu does nothing: a menu goes at once".to_string()
            } else {
                format!("{it}= on {w} does nothing: only a key moves")
            };
            p.warn(line, msg);
        }
    }
    for part in distinct(others.iter().filter(|s| s.widget == "key").filter_map(|s| s.part.as_deref())) {
        for it in moving.iter().filter(|m| **m != "appear") {
            p.warn(line, format!("{it}= on a key's {part} does nothing: the key moves as a whole"));
        }
    }
    // a popup comes and goes as a whole: its look in a state or a part's is not asked
    for s in others.iter().filter(|s| popup_motion(&s.widget).is_some() && (!s.states.is_empty() || s.part.is_some())) {
        let pm = popup_motion(&s.widget).unwrap_or(&[]);
        for it in moving.iter().filter(|m| pm.contains(m)) {
            p.warn(
                line,
                format!("{it}= on {w} in a state or a part does nothing: a {w} moves as a whole", w = s.widget),
            );
        }
    }
    if moving.contains(&"appear") && others.iter().any(|s| s.widget == "key") {
        p.warn(line, "appear= on key does nothing: only a popup, a preview or a menu comes up");
    }
}

fn panel_reads(widget: &str, states: &Set, part: Option<&str>) -> Vec<&'static str> {
    let selected = widget == "picker" && states.len() == 1 && states.contains("selected");
    if selected && part.is_none() {
        return vec!["color"];
    }
    if states.is_empty() || selected {
        let key = match part {
            Some(x) => format!("{widget} {x}"),
            None => widget.to_string(),
        };
        return match key.as_str() {
            "clipboard" => vec!["fill", "radius", "color"],
            "picker" | "picker categories" => vec!["fill", "color"],
            "editing" => vec!["fill", "radius"],
            "voice" => vec!["fill", "blur", "icon-color"],
            "voice mic" => vec!["fill", "icon-color"],
            _ => panic!("no panel reads for {key}"),
        };
    }
    Vec::new()
}

const PAD_PROPERTIES: [&str; 4] = ["ink-color", "ink-width", "grid-color", "grid"];
const INK_PROPERTIES: [&str; 2] = ["ink-color", "ink-width"];

fn unread_by_panel(sels: &[Selector], props: &[&str], line: i32, p: &mut Problems) {
    let targets = distinct(
        sels.iter()
            .filter(|s| selector::PANEL_WIDGETS.contains(&s.widget.as_str()))
            .map(|s| (s.widget.clone(), s.states.clone(), s.part.clone())),
    );
    for (w, states, part) in targets {
        let reads = panel_reads(&w, &states, part.as_deref());
        let at = format!("{w}{}{}", states_text(&states), part.as_ref().map(|x| format!(" {x}")).unwrap_or_default());
        let said = if reads.is_empty() {
            "it reads nothing in that state".to_string()
        } else {
            format!("it reads {}", reads.join(" "))
        };
        for prop in props.iter().filter(|x| !reads.contains(x)) {
            p.warn(line, format!("{prop}= on {at} does nothing: {said}"));
        }
    }
    for prop in props {
        let (widget, whose) = if *prop == "blur" {
            ("voice", "the voice mask's")
        } else if PAD_PROPERTIES.contains(prop) {
            ("key", "the handwriting ink's (handwriting/pad)")
        } else {
            continue;
        };
        for it in distinct(sels.iter().map(|s| s.widget.as_str()).filter(|w| *w != widget && !read_by_table(w))) {
            p.warn(line, format!("{prop}= on {it} does nothing: it is {whose}"));
        }
    }
}

// the handwriting keyboard is gone, so its rules select nothing but the pad's ink; its grid is not drawn
fn unread_pad(sels: &[Selector], props: &[&str], line: i32, p: &mut Problems) {
    let pad_scene = format!("keyboard={PAD_BOARD}");
    for s in sels.iter().filter(|s| s.board.as_deref() == Some(PAD_BOARD) || s.scenes.contains(&pad_scene)) {
        let ink = s.board.as_deref() == Some(PAD_BOARD)
            && s.key.as_deref() == Some(PAD_KEY)
            && s.widget == "key"
            && !s.scenes.contains(&pad_scene);
        for it in props.iter().filter(|x| !ink || !INK_PROPERTIES.contains(x)) {
            p.warn(
                line,
                format!("{it}= on the handwriting keyboard does nothing: handwriting is written over the letters, only its pad's ink-color= and ink-width= are read"),
            );
        }
    }
    let pad: Vec<&str> = props.iter().copied().filter(|x| PAD_PROPERTIES.contains(x)).collect();
    if pad.is_empty() {
        return;
    }
    let named = distinct(
        sels.iter()
            .filter(|s| {
                s.widget == "key"
                    && s.board.as_deref() != Some(PAD_BOARD)
                    && (s.board.is_some() || s.star_role.is_some())
            })
            .map(|s| match &s.board {
                Some(b) => format!("{b}/{}", s.key.as_deref().unwrap_or("*")),
                None => format!("*/{}", s.star_role.as_deref().unwrap_or("")),
            }),
    );
    for at in named {
        for it in &pad {
            p.warn(line, format!("{it}= on {at} does nothing: it is the handwriting ink's (handwriting/pad)"));
        }
    }
}

fn bar_reads(widget: &str, states: &Set, part: Option<&str>) -> Vec<&'static str> {
    let only = |s: &str| states.len() == 1 && states.contains(s);
    if widget == "toolbar" && only("pressed") {
        vec!["overlay"]
    } else if widget == "toolbar" && only("selected") {
        vec!["fill", "icon-color"]
    } else if widget != "candidate" {
        if states.is_empty() { bar_reads_of(widget) } else { Vec::new() }
    } else if part.is_some() {
        if states.contains("pressed") { Vec::new() } else { vec!["color"] }
    } else if states.is_empty() {
        bar_reads_of(widget)
    } else if states.contains("pressed") && states.iter().all(|s| s == "pressed" || s == "first") {
        // nothing presses a selected candidate (the window's, by keys)
        vec!["overlay"]
    } else if !states.contains("pressed") {
        vec!["fill", "color", "font", "weight"]
    } else {
        Vec::new()
    }
}

fn bar_reads_of(widget: &str) -> Vec<&'static str> {
    match widget {
        "bar" => vec!["fill", "height"],
        "candidate" => vec!["fill", "radius", "inset", "padding", "gap", "color", "font", "weight", "label-style"],
        "candidates-divider" | "candidates-panel" => vec!["fill"],
        "preedit" => vec!["color", "underline", "cursor-color"],
        "toolbar" => vec!["fill", "radius", "icon-color", "height"],
        _ => panic!("no bar reads for {widget}"),
    }
}

// also a gradient or image bar base, which the bar's view does not draw (only a colour or the picture)
fn unread_by_bar(sels: &[Selector], values: &OMap<String, Value>, line: i32, p: &mut Problems) {
    let others =
        distinct(sels.iter().map(|s| s.widget.as_str())).into_iter().filter(|w| !read_by_table(w)).collect::<Vec<_>>();
    for w in &others {
        for it in ["gap", "label-style"].iter().filter(|x| oget(values, **x).is_some()) {
            p.warn(line, format!("{it}= on {w} does nothing: only a candidate has it"));
        }
    }
    for w in &others {
        for it in ["underline", "cursor-color"].iter().filter(|x| oget(values, **x).is_some()) {
            p.warn(line, format!("{it}= on {w} does nothing: only the code being typed (preedit) has it"));
        }
    }
    // the bar is one over every window form (never floating, split or one-handed): such a selector never matches
    let on_bar = |s: &&Selector| selector::BAR_WIDGETS.contains(&s.widget.as_str()) || s.tool().is_some();
    let bars_in = |never: &dyn Fn(&str) -> bool| {
        distinct(sels.iter().filter(on_bar).flat_map(|s| {
            let on = s.tool().map_or_else(|| s.widget.clone(), |b| format!("toolbar/{b}"));
            let mut scenes: Vec<&String> = s.scenes.iter().filter(|x| never(x)).collect();
            scenes.sort();
            scenes.into_iter().map(|x| format!("@{x} {on}")).collect::<Vec<_>>()
        }))
    };
    for it in bars_in(&|x| ["floating", "split", "one-handed"].contains(&x)) {
        p.warn(line, format!("{it} never matches: the bar is the same over a floating, split or one-handed keyboard"));
    }
    for it in bars_in(&|x| x.contains('=')) {
        p.warn(line, format!("{it} never matches: the bar is the same for every input method, field and layout"));
    }
    let mut seen: Vec<(String, Set, Option<String>)> = Vec::new();
    for s in sels.iter().filter(|s| selector::BAR_WIDGETS.contains(&s.widget.as_str())) {
        let k = (s.widget.clone(), s.states.clone(), s.part.clone());
        if seen.contains(&k) {
            continue;
        }
        seen.push(k);
        let on = format!(
            "{}{}{}",
            s.widget,
            states_text(&s.states),
            s.part.as_ref().map(|x| format!(" {x}")).unwrap_or_default()
        );
        let reads = bar_reads(&s.widget, &s.states, s.part.as_deref());
        let said = if reads.is_empty() {
            format!("it reads nothing {}in that state", if s.part.is_some() { "of that part " } else { "" })
        } else {
            format!("it reads {}", reads.join(" "))
        };
        for (k, _) in values.iter().filter(|(k, _)| !reads.contains(&k.as_str())) {
            p.warn(line, format!("{k}= on {on} does nothing: {said}"));
        }
        let fill = match oget(values, "fill") {
            Some(Value::OfFill(f)) => Some(f),
            _ => None,
        };
        let Some(fill) = fill.filter(|f| reads.contains(&"fill") && !matches!(f, Fill::Solid(_))) else { continue };
        if s.widget != "bar" {
            p.warn(
                line,
                format!(
                    "fill= on {on} is a colour: a gradient, an image or the picture is not drawn there, none drawn"
                ),
            );
        } else if !matches!(fill, Fill::Picture { .. }) {
            p.warn(
                line,
                "fill= on bar is a colour or picture(…): a gradient or an image is not drawn there, none drawn",
            );
        }
    }
}

// one button of the bar: its icon's size alone, the same lit, pressed and at rest
fn unread_by_tools(sels: &[Selector], props: &[&str], line: i32, p: &mut Problems) {
    let tools = sels.iter().filter_map(|s| Some((s.tool()?, s)));
    let (known, unknown): (Vec<_>, Vec<_>) = tools.partition(|(name, _)| icons::BAR.contains(name));
    for (name, _) in unknown {
        p.warn(line, format!("toolbar/{name} is no button of the toolbar: it does nothing"));
    }
    for (name, s) in known {
        let bare = s.states.is_empty() && s.part.is_none() && s.classes.is_empty() && s.roles.is_empty();
        let said = if bare { "it reads height" } else { "it reads nothing but as toolbar/<button>, in no state" };
        for prop in props.iter().filter(|x| !bare || **x != "height") {
            p.warn(line, format!("{prop}= on toolbar/{name}{} does nothing: {said}", states_text(&s.states)));
        }
    }
}

const FACED: [&str; 4] = ["key", "popup", "preview", "menu"];

// a % size kept off the bubble would stand in for the sp size the widget would inherit
fn shapes(sels: &[Selector], values: &mut OMap<String, Value>, line: i32, p: &mut Problems) -> i32 {
    let mut bubbly = Vec::new();
    if matches!(oget(values, "shape"), Some(Value::Word(w)) if w == values::BUBBLE) {
        bubbly.push("shape=\"bubble\"");
    }
    if oget(values, "tail").is_some() {
        bubbly.push("tail=");
    }
    if oget(values, "offset").is_some() {
        bubbly.push("offset=");
    }
    let widgets = distinct(sels.iter().map(|s| s.widget.as_str()));
    for w in widgets.iter().filter(|w| **w != "preview") {
        for it in &bubbly {
            p.warn(line, format!("{it} on {w} does nothing: only the preview (the key's bubble) has it"));
        }
    }
    let capped: Vec<&str> = ["depth", "depth-color"].into_iter().filter(|x| oget(values, *x).is_some()).collect();
    for w in widgets.iter().filter(|w| **w != "key") {
        for it in &capped {
            p.warn(line, format!("{it}= on {w} does nothing: only a key has a cap"));
        }
    }
    let path = matches!(oget(values, "shape"), Some(Value::OfPath(_)));
    let mut faced = Vec::new();
    if path {
        faced.push("shape=\"path(…)\"");
    }
    if oget(values, "inner-shadow").is_some() {
        faced.push("inner-shadow=");
    }
    for w in widgets.iter().filter(|w| !FACED.contains(w)) {
        for it in &faced {
            p.warn(
                line,
                format!("{it} on {w} does nothing: only a key, a popup, the preview and a menu have a face drawn"),
            );
        }
    }
    if path && oget(values, "radius").is_some() {
        p.warn(line, "radius= does nothing beside a path(…): the path is the outline");
    }
    let shape = oget(values, "shape");
    if oget(values, "tail").is_some()
        && shape.is_some()
        && !matches!(shape, Some(Value::Word(w)) if w == values::BUBBLE)
    {
        p.warn(line, "tail= does nothing beside a shape that is no bubble: only a bubble has a tail");
    }
    if !matches!(oget(values, "size"), Some(Value::Percent(_)))
        || sels.iter().all(|s| s.widget == "preview" && s.part.is_none())
    {
        return 0;
    }
    values.retain(|(k, _)| k != "size");
    p.warn(line, "size= in % is ignored but in a style of the preview alone (the key's bubble): elsewhere a size is a text's, in sp");
    1
}

// a theme's keyboard has one size: its scenes and states cannot change it
fn sizes(el: &XmlElement, a: &mut Attributes<'_>, sels: &[Selector], values: &mut OMap<String, Value>) -> i32 {
    let mut ignored_n = 0;
    let keyboards: Vec<&Selector> = sels.iter().filter(|s| s.widget == "keyboard").collect();
    let why = if keyboards.len() < sels.len() {
        Some("in a list of other widgets is ignored: a style of the keyboard alone sets its size")
    } else if keyboards.iter().any(|s| !s.scenes.is_empty()) {
        Some("under a scene is ignored: a theme's keyboard has one size")
    } else if keyboards.iter().any(|s| !s.states.is_empty()) {
        Some("in a state is ignored: a theme's keyboard has one size")
    } else {
        None
    };
    for prop in values::KEYBOARD_SIZES.iter().filter(|x| el.get(x).is_some()) {
        let what = match *prop {
            "height" => "20%–90%, portrait then landscape",
            "side-padding" => "0–300dp, portrait then landscape",
            _ => "0–100dp, portrait then landscape",
        };
        let Some(v) = a.value(prop, what, |raw| values::keyboard_size(prop, raw)) else { continue };
        match why {
            None => oput(values, (*prop).into(), Value::OfTwin(v)),
            Some(w) => {
                a.problems.warn(el.line, format!("{prop}= of a keyboard {w}"));
                ignored_n += 1;
            }
        }
    }
    ignored_n
}

fn reserved_props(el: &XmlElement, a: &mut Attributes<'_>, colors: &HashSet<&str>, skip: &[&str]) -> i32 {
    let given: Vec<&str> =
        values::RESERVED_NAMES.iter().copied().filter(|x| el.get(x).is_some() && !skip.contains(x)).collect();
    for prop in &given {
        let Some(list) = a.value(prop, &format!("a value of {prop}"), |raw| values::reserved(prop, raw).flatten())
        else {
            continue;
        };
        for r in list.iter().flat_map(ColorExpr::refs) {
            if !colors.contains(r.as_str()) {
                a.problem(format!("@{r} is no colour"));
            }
        }
        a.problems.warn(el.line, ignored(&format!("{prop}=")));
    }
    given.len() as i32
}

#[cfg(test)]
mod tests {
    use super::distinct;
    use std::cell::Cell;
    use std::hash::{Hash, Hasher};

    #[derive(Clone)]
    struct Counted<'a>(u32, &'a Cell<u32>);

    impl PartialEq for Counted<'_> {
        fn eq(&self, o: &Self) -> bool {
            self.1.set(self.1.get() + 1);
            self.0 == o.0
        }
    }
    impl Eq for Counted<'_> {}
    impl Hash for Counted<'_> {
        fn hash<H: Hasher>(&self, h: &mut H) {
            self.0.hash(h);
        }
    }

    #[test]
    fn telling_thousands_apart_compares_each_a_few_times_and_keeps_their_order() {
        let compared = Cell::new(0);
        let all = distinct((0..20_000).chain(0..20_000).map(|i| Counted(i, &compared)));
        assert!(all.iter().map(|x| x.0).eq(0..20_000));
        assert!(compared.get() < 100_000, "{}", compared.get());
    }
}

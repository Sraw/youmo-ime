//! `FlorisSkin.kt`: a FlorisBoard theme extension (`.flex`, a ZIP): `extension.json` lists its themes,
//! `stylesheets/<id>.json` is each one's Snygg v2 stylesheet (selector → properties, CSS values, `@defines` variables).
//! The first light theme and the first dark one are the two versions; a theme is dark where it says `isNight`, or where
//! its window's background is dark; where that leaves none light, one that says it is not the night's is the light one. Written from the stylesheet schema (Apache-2.0), none of FlorisBoard's code.

use super::baidu_names::ROW_DP;
use super::files::SkinFiles;
use super::json::{self, Json};
use super::look::{Reason, SkinError, SkinFill, SkinKey, SkinLook, SkinNote, SkinSource, Variant, limits};
use super::patch;
use super::text::to_double;
use crate::kt::{OMap, oget, round_int, trim};
use std::collections::HashSet;
use std::rc::Rc;

const EXTENSION: &str = "extension.json";
// delete, shift, the switches to other boards and the like
const ROLE_CODES: [(&str, &str); 3] =
    [("-7", "key[role=backspace]"), ("-11", "key[role=shift]"), ("-202", "key[role=symbols]")];
const FUNCTION_CODES: [&str; 12] =
    ["-7", "-11", "-201", "-202", "-203", "-204", "-205", "-206", "-212", "-213", "-221", "-301"];
// the list's themes looked at; a real extension lists under twenty
const MAX_THEMES: usize = 64;
const MAX_HOPS: usize = 8;
const MAX_INSET: i32 = 24;
const PERCENT: f64 = 100.0;
const DEFAULT_MARGIN: i32 = 2;
const DARK: f64 = 0.2;
const ASSUMED_WIDTH: i32 = 1080;

/// Whether [names] are a FlorisBoard extension's (its `extension.json` says which kind in itself: checked as it is read).
pub fn accepts(names: &[&str]) -> bool {
    names.contains(&EXTENSION) && names.iter().any(|n| n.starts_with("stylesheets/"))
}

pub struct FlorisSkin<'f> {
    f: &'f SkinFiles<'f>,
    roots: OMap<Variant, Rc<Json>>,
    more: bool,
    name: String,
    author: String,
}

impl<'f> FlorisSkin<'f> {
    pub fn new(f: &'f SkinFiles<'f>) -> Result<FlorisSkin<'f>, SkinError> {
        let ext = json::parse(&f.text(Some(EXTENSION)))
            .filter(|j| j.obj().is_some())
            .ok_or_else(|| SkinError::with(Reason::Broken, EXTENSION))?;
        // a sheet is a megabyte that reads as twenty: no more of them held than the versions choose from
        let (mut day, mut dark, mut said_day, mut said_night) = (None, None, None, None);
        let mut seen = HashSet::new();
        let all = ext.get("themes").and_then(Json::arr).into_iter().flatten();
        let listed: Vec<(&Json, &str)> =
            all.filter_map(|t| Some((t, t.get("id")?.str()?))).filter(|(_, id)| seen.insert(*id)).collect();
        let mut read = 0;
        for &(t, id) in listed.iter().take(MAX_THEMES) {
            let sheet = json::parse(&f.text(Some(&format!("stylesheets/{id}.json")))).filter(|s| s.obj().is_some());
            let Some(sheet) = sheet else { continue };
            read += 1;
            let says = t.get("isNight");
            let deep = deep(&sheet);
            let theme = (t, Rc::new(sheet));
            if says == Some(&Json::Bool(true)) {
                said_night.get_or_insert(theme.clone());
                dark.get_or_insert(theme);
            } else if deep {
                if says == Some(&Json::Bool(false)) {
                    said_day.get_or_insert(theme.clone());
                }
                dark.get_or_insert(theme);
            } else {
                day.get_or_insert(theme);
            }
            // the notes ask only whether there are more
            if day.is_some() && dark.is_some() && read > 2 {
                break;
            }
        }
        // a day theme as deep as a night one, beside one that says it is the night's
        if let (None, Some(d), Some(n)) = (&day, said_day, said_night) {
            (day, dark) = (Some(d), Some(n));
        }
        let Some(main) = day.as_ref().or(dark.as_ref()).map(|t| t.0) else {
            return Err(SkinError::with(Reason::NoKeyboard, EXTENSION));
        };
        let mut roots = Vec::new();
        if let Some(d) = &day {
            roots.push((Variant::Light, d.1.clone()));
        }
        if let Some(d) = &dark {
            roots.push((Variant::Dark, d.1.clone()));
        }
        let more = read > roots.len() || listed.len() > MAX_THEMES;
        let empty = Json::Obj(Vec::new());
        let meta = ext.get("meta").filter(|m| m.obj().is_some()).unwrap_or(&empty);
        let name = main
            .get("label")
            .and_then(Json::str)
            .filter(|l| !trim(l).is_empty())
            .or_else(|| meta.get("title").and_then(Json::str))
            .unwrap_or_default()
            .to_string();
        let authors = main.get("authors").and_then(Json::arr).or_else(|| meta.get("maintainers").and_then(Json::arr));
        let author = authors.into_iter().flatten().filter_map(Json::str).collect::<Vec<_>>().join(", ");
        Ok(FlorisSkin { f, roots, more, name, author })
    }
}

// whether a sheet's window is dark
fn deep(sheet: &Json) -> bool {
    let sheet = Sheet::new(sheet);
    let bg = sheet.color("window", "background").or_else(|| sheet.color("keyboard", "background"));
    bg.is_some_and(|bg| super::theme::lum(bg) < DARK)
}

impl SkinSource for FlorisSkin<'_> {
    fn name(&self) -> String {
        self.name.clone()
    }
    fn author(&self) -> String {
        self.author.clone()
    }
    fn preview(&self) -> Option<Vec<u8>> {
        None
    }
    fn variants(&self) -> Vec<Variant> {
        self.roots.iter().map(|(v, _)| *v).collect()
    }
    fn look(&self, variant: Variant) -> Result<SkinLook, SkinError> {
        let sheet = oget(&self.roots, &variant).expect("a variant read");
        Ok(Look { f: self.f, s: Sheet::new(sheet), look: SkinLook::new(ASSUMED_WIDTH), more: self.more }.look())
    }
}

// a stylesheet's values, its variables put in
struct Sheet<'j> {
    sheet: &'j Json,
    defines: Option<&'j Json>,
}

impl<'j> Sheet<'j> {
    fn new(sheet: &'j Json) -> Sheet<'j> {
        Sheet { sheet, defines: sheet.get("@defines").filter(|d| d.obj().is_some()) }
    }

    fn rules(&self) -> &'j OMap<String, Json> {
        self.sheet.obj().expect("a stylesheet is an object")
    }

    fn value(&self, rule: &str, prop: &str) -> Option<&'j str> {
        let mut v = self.sheet.get(rule).and_then(|r| r.get(prop)).and_then(Json::str);
        for _ in 0..MAX_HOPS {
            let Some(name) = var(trim(v?)) else { return v };
            v = self.defines.and_then(|d| d.get(name)).and_then(Json::str);
        }
        v
    }

    fn color(&self, rule: &str, prop: &str) -> Option<i32> {
        patch::css_color(self.value(rule, prop))
    }
}

// Regex("var\\((--[\\w-]+)\\)") matched whole
fn var(s: &str) -> Option<&str> {
    let name = s.strip_prefix("var(")?.strip_suffix(')')?;
    (name.starts_with("--")
        && name.len() > 2
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'))
    .then_some(name)
}

// Regex("uri\\(`flex:/([^`]+)`\\)") found
fn flex_uri(s: &str) -> Option<&str> {
    const HEAD: &str = "uri(`flex:/";
    let mut from = 0;
    while let Some(i) = s[from..].find(HEAD) {
        let rest = &s[from + i + HEAD.len()..];
        if let Some(j) = rest.find('`') {
            if j > 0 && rest[j..].starts_with("`)") {
                return Some(&rest[..j]);
            }
        }
        from += i + 1;
    }
    None
}

// Regex("\\s") of Java: ASCII white space
fn regex_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

fn decimal_digits(s: &str) -> usize {
    s.bytes().take_while(|c| c.is_ascii_digit() || *c == b'.').count()
}

// Regex("rounded-corner\\(\\s*([\\d.]+)dp") found
fn corner(s: &str) -> Option<(&str, bool)> {
    const HEAD: &str = "rounded-corner(";
    let mut from = 0;
    while let Some(i) = s[from..].find(HEAD) {
        let rest = s[from + i + HEAD.len()..].trim_start_matches(regex_space);
        let n = decimal_digits(rest);
        let percent = rest[n..].starts_with('%');
        if n > 0 && (percent || rest[n..].starts_with("dp")) {
            return Some((&rest[..n], percent));
        }
        from += i + 1;
    }
    None
}

// Regex("([\\d.]+)dp") matched whole
fn dp(s: &str) -> Option<&str> {
    let n = s.strip_suffix("dp")?;
    (!n.is_empty() && decimal_digits(n) == n.len()).then_some(n)
}

// Regex("key\\[code=([-\\d,\\s]+)\\](:pressed)?") matched whole: the codes, whether pressed
fn code_rule(s: &str) -> Option<(&str, bool)> {
    let rest = s.strip_prefix("key[code=")?;
    let n = rest.find(|c: char| !(c == '-' || c == ',' || c.is_ascii_digit() || regex_space(c))).unwrap_or(rest.len());
    if n == 0 {
        return None;
    }
    match &rest[n..] {
        "]" => Some((&rest[..n], false)),
        "]:pressed" => Some((&rest[..n], true)),
        _ => None,
    }
}

fn kind_of(codes: &[&str]) -> Option<&'static str> {
    if codes.iter().all(|c| *c == "10") {
        Some("key.enter")
    } else if codes.iter().all(|c| *c == "32") {
        Some("key.space")
    } else if let [one] = codes
        && let Some((_, sel)) = ROLE_CODES.iter().find(|(c, _)| c == one)
    {
        Some(sel)
    } else if codes.iter().all(|c| FUNCTION_CODES.contains(c)) {
        Some("key.function")
    } else {
        None
    }
}

struct Look<'a> {
    f: &'a SkinFiles<'a>,
    s: Sheet<'a>,
    look: SkinLook,
    more: bool,
}

impl Look<'_> {
    fn picture(&mut self, rule: &str) -> Option<SkinFill> {
        let path = flex_uri(self.s.value(rule, "background-image").unwrap_or_default())?;
        let px = self.f.face(Some(path));
        if px.is_none() {
            self.look.notes.add(SkinNote::Images);
        }
        px.map(|p| SkinFill::image(p, None))
    }

    fn look(mut self) -> SkinLook {
        let bg = self.picture("window").or_else(|| self.picture("keyboard")).or_else(|| {
            self.s.color("window", "background").or_else(|| self.s.color("keyboard", "background")).map(SkinFill::Color)
        });
        let bar = self.s.color("smartbar", "background").map(SkinFill::Color);
        patch::board(&mut self.look, bg.as_ref(), bar.as_ref());
        self.keys();
        if let Some((n, percent)) = self.s.value("key", "shape").and_then(corner)
            && let Some(r) = to_double(n)
        {
            self.look.corner(if percent { r / PERCENT * ROW_DP } else { r });
        }
        self.look.inset = Some(margin(self.s.value("key", "margin")).unwrap_or((DEFAULT_MARGIN, DEFAULT_MARGIN)));
        let s = &self.s;
        self.look.candidate = s
            .color("candidates-row-item", "foreground")
            .or_else(|| s.color("smartbar", "foreground"))
            .or_else(|| s.color("window", "foreground"));
        self.look.preedit = self.look.candidate;
        self.look.hint_fill = s.color("key-popup-box", "background").map(SkinFill::Color);
        self.look.hint_text = s.color("key-popup-box", "foreground");
        self.font();
        self.look.notes.add(SkinNote::Layout);
        self.look.notes.add(SkinNote::Panels);
        if self.more {
            self.look.notes.add(SkinNote::MoreThemes);
        }
        self.look
    }

    fn keys(&mut self) {
        let s = &self.s;
        let base = SkinKey::new(
            s.color("key", "background").map(SkinFill::Color),
            s.color("key:pressed", "background").map(SkinFill::Color),
            s.color("key", "foreground"),
            s.color("key:pressed", "foreground"),
            false,
        );
        self.look.put_key("key", base.clone());
        let letters = base;
        // a key's own colours after the function keys', which it takes what it leaves out from
        let mut kinds = self.by_code();
        kinds.sort_by_key(|(kind, _)| kind.starts_with("key["));
        for (kind, k) in kinds {
            let function = self.look.key("key.function").filter(|_| kind.starts_with("key["));
            let base = function.unwrap_or(&letters).clone();
            if k.iter().any(Option::is_some) {
                let key = SkinKey::new(
                    k[0].map(SkinFill::Color).or_else(|| base.fill.clone()),
                    k[1].map(SkinFill::Color).or_else(|| base.pressed.clone()),
                    k[2].or(base.color),
                    k[3].or(base.pressed_color),
                    true,
                );
                self.look.put_key(kind, key);
            }
        }
    }

    // by key code, the selectors that are only codes: a kind's background, pressed background, text, pressed text
    fn by_code(&self) -> OMap<&'static str, [Option<i32>; 4]> {
        let mut found: OMap<&'static str, [Option<i32>; 4]> = Vec::new();
        for (sel, _) in self.s.rules() {
            let Some((codes, pressed)) = code_rule(sel) else { continue };
            let mut set: Vec<&str> = Vec::new();
            for c in codes.split(',').map(trim) {
                if !set.contains(&c) {
                    set.push(c);
                }
            }
            let Some(kind) = kind_of(&set) else { continue };
            let i = match found.iter().position(|(k, _)| *k == kind) {
                Some(i) => i,
                None => {
                    found.push((kind, [None; 4]));
                    found.len() - 1
                }
            };
            if let Some(c) = self.s.color(sel, "background") {
                found[i].1[if pressed { 1 } else { 0 }] = Some(c);
            }
            if let Some(c) = self.s.color(sel, "foreground") {
                found[i].1[if pressed { 3 } else { 2 }] = Some(c);
            }
        }
        found
    }

    fn font(&mut self) {
        let Some(family) = self.s.value("key", "font-family").or_else(|| self.s.value("window", "font-family")) else {
            return;
        };
        // Regex("`([^`]+)`") matched whole
        let t = trim(family);
        let Some(name) =
            t.strip_prefix('`').and_then(|r| r.strip_suffix('`')).filter(|n| !n.is_empty() && !n.contains('`'))
        else {
            return;
        };
        let rule = self.s.sheet.get(&format!("@font `{name}`")).and_then(Json::arr).and_then(|l| l.first());
        let src = rule.and_then(|m| m.get("src")).and_then(Json::str);
        let file = src.and_then(flex_uri).and_then(|path| Some((path, self.f.bytes(path)?)));
        match file.filter(|(_, b)| b.len() <= limits::MAX_FONT_BYTES) {
            Some((path, bytes)) => {
                self.look.font = Some((path.rsplit('/').next().unwrap_or(path).to_lowercase(), bytes.to_vec()));
            }
            None => self.look.notes.add(SkinNote::Font),
        }
    }
}

// `4dp` or `4dp 2dp` (CSS order: up and down, then across)
fn margin(v: Option<&str>) -> Option<(i32, i32)> {
    let t = trim(v?);
    let mut parts = Vec::new();
    for p in split_space(t) {
        parts.push(dp(p)?.parse::<f64>().ok()?);
    }
    if parts.is_empty() {
        return None;
    }
    let vertical = round_int(parts[0]).clamp(0, MAX_INSET);
    let horizontal = round_int(*parts.get(1).unwrap_or(&parts[0])).clamp(0, MAX_INSET);
    Some((vertical, horizontal))
}

/// Kotlin's `split(Regex("\\s+"))`: a leading run gives an empty first part, a trailing one an empty last.
pub fn split_space(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_run = false;
    for (i, c) in s.char_indices() {
        if regex_space(c) {
            if !in_run {
                out.push(&s[start..i]);
                in_run = true;
            }
        } else if in_run {
            start = i;
            in_run = false;
        }
    }
    out.push(if in_run { "" } else { &s[start..] });
    out
}

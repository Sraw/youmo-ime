//! `TrimeSkin.kt`: a Trime (同文) theme: a `*.trime.yaml`, alone or in a ZIP with its `backgrounds/`, `fonts/` and the
//! files it `__include`s or `__patch`es ([RimeCompose] puts them together first). Read: `name`, `author`, `style`, one
//! scheme of `preset_color_schemes` with its `dark_scheme` (or, a dark one, its `light_scheme`) and the first letter
//! keyboard `style/keyboards` lists. Written from the format's documentation, none of Trime's code.

use super::files::SkinFiles;
use super::look::{
    Reason, SkinAction, SkinBoard, SkinError, SkinFill, SkinKey, SkinKeyBox, SkinLook, SkinNote, SkinSource, Variant,
    limits,
};
use super::rime_compose::{Composed, DIRECTIVES, RimeCompose};
use super::text::to_double;
use super::yaml::{self, Node, Y};
use super::{patch, text};
use crate::kt::{OMap, oget, round_int, trim};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

type R<T> = Result<T, SkinError>;

/// The colours Trime falls back to where a scheme leaves one out (trime.yaml's `fallback_colors`): name → name.
pub const FALLBACK: [(&str, &str); 21] = [
    ("candidate_text_color", "text_color"),
    ("comment_text_color", "candidate_text_color"),
    ("border_color", "back_color"),
    ("hilited_text_color", "text_color"),
    ("hilited_back_color", "back_color"),
    ("hilited_candidate_text_color", "hilited_text_color"),
    ("hilited_candidate_back_color", "hilited_back_color"),
    ("hilited_key_back_color", "hilited_candidate_back_color"),
    ("hilited_key_text_color", "hilited_candidate_text_color"),
    ("hilited_off_key_back_color", "hilited_key_back_color"),
    ("hilited_off_key_text_color", "hilited_key_text_color"),
    ("key_back_color", "back_color"),
    ("key_text_color", "candidate_text_color"),
    ("key_symbol_color", "comment_text_color"),
    ("off_key_back_color", "key_back_color"),
    ("off_key_text_color", "key_text_color"),
    ("preview_back_color", "key_back_color"),
    ("preview_text_color", "key_text_color"),
    ("root_background", "back_color"),
    ("candidate_background", "back_color"),
    ("keyboard_back_color", "border_color"),
];

// Trime's sizes are dp; its pictures taken as drawn for 3x screens
const ASSUMED_WIDTH: i32 = 1080;
const MAX_HOPS: i32 = 12;
const MAX_INSET: i32 = 24;
const FULL: f64 = 100.0;
const ROUNDING: f64 = 0.01;
const DEFAULT_KEY_WIDTH: f64 = 10.0;
const MAX_KEYBOARDS: usize = 64;
const MAX_CANDIDATES: usize = 16;
const MAX_KEYS: usize = 256;
const MAX_KEY_SIZE: f64 = 1000.0;

/// The YAML one theme file is put together from, in all: a real one with all its bases is some hundred KB.
pub const MAX_COMPOSED_BYTES: i64 = 4 * 1024 * 1024;

const ROLES: [(&str, &str); 14] = [
    ("BackSpace", "backspace"),
    ("Shift_L", "shift"),
    ("Shift_R", "shift"),
    ("Caps_Lock", "shift"),
    ("Return", "enter"),
    ("KP_Enter", "enter"),
    ("space", "space"),
    ("Mode_switch", "lang"),
    ("comma", "comma"),
    (",", "comma"),
    ("，", "comma"),
    ("period", "period"),
    (".", "period"),
    ("。", "period"),
];

// Trime's own key names, and a keyboard switched to by what it is for
fn role(name: &str) -> Option<String> {
    if let Some((_, r)) = ROLES.iter().find(|(n, _)| *n == name) {
        return Some(r.to_string());
    }
    let k = name.starts_with("Keyboard_").then(|| name.to_lowercase())?;
    if k.contains("num") {
        Some("numbers".into())
    } else if k.contains("sym") {
        Some("symbols".into())
    } else if k.contains("emoji") {
        Some("emoji".into())
    } else {
        None
    }
}

fn size(v: Option<&Y>) -> Option<f64> {
    yaml::string(v?).and_then(to_double).filter(|d| *d >= 0.0).map(|d| d.min(MAX_KEY_SIZE))
}

fn truthy(v: Option<&Y>) -> bool {
    matches!(v.and_then(yaml::string), Some("1" | "true"))
}

// Regex("\\.ya?ml$", IGNORE_CASE)
fn is_yaml(n: &str) -> bool {
    let l = n.to_ascii_lowercase();
    l.ends_with(".yaml") || l.ends_with(".yml")
}

fn id_of(name: &str) -> String {
    let leaf = name.rsplit('/').next().unwrap_or(name);
    let l = leaf.to_ascii_lowercase();
    let cut = if l.ends_with(".yaml") {
        5
    } else if l.ends_with(".yml") {
        4
    } else {
        0
    };
    leaf[..leaf.len() - cut].to_string()
}

// Regex("\\.(png|jpe?g|webp)$", IGNORE_CASE)
fn is_image(v: &str) -> bool {
    let l = v.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".webp"].iter().any(|e| l.ends_with(e))
}

fn trime_files<'n>(names: &[&'n str]) -> Vec<&'n str> {
    names
        .iter()
        .copied()
        .filter(|n| {
            !n.contains('/')
                && (n.to_ascii_lowercase().ends_with(".trime.yaml") || n.eq_ignore_ascii_case("trime.yaml"))
        })
        .collect()
}

/// The theme's files, at the top: the `*.trime.yaml` and `trime.yaml`, or the one YAML there is.
fn candidates<'n>(names: &[&'n str]) -> Vec<&'n str> {
    let t = trime_files(names);
    if !t.is_empty() {
        return t;
    }
    let yamls: Vec<&str> = names.iter().copied().filter(|n| !n.contains('/') && is_yaml(n)).collect();
    if yamls.len() == 1 { yamls } else { Vec::new() }
}

/// Whether [names] have a Trime theme's own file at the top (not the one YAML another format's may be taken for).
pub fn is_theme(names: &[&str]) -> bool {
    !trime_files(names).is_empty()
}

pub fn accepts(names: &[&str]) -> bool {
    !candidates(names).is_empty()
}

fn get<'y>(m: &'y Y, k: &str) -> Option<&'y Y> {
    yaml::get(m, k)
}

fn get_str<'y>(m: &'y Y, k: &str) -> Option<&'y str> {
    get(m, k).and_then(yaml::string)
}

fn is_map(y: Option<&Y>) -> bool {
    y.is_some_and(|y| yaml::map(y).is_some())
}

pub struct TrimeSkin<'f> {
    f: &'f SkinFiles<'f>,
    style: Y,
    roots: OMap<Variant, Y>,
    folder: String,
    skipped: usize,
    more: bool,
    board: Option<SkinBoard>,
    name: String,
    author: String,
}

// what reading includes keeps: the YAML read for the file being tried (held to MAX_COMPOSED_BYTES), each parsed once
struct Includes<'f> {
    f: &'f SkinFiles<'f>,
    composed_bytes: Cell<i64>,
    parsed: RefCell<HashMap<String, Y>>,
    // the shallowest file of each name
    by_file_name: HashMap<String, String>,
}

impl Includes<'_> {
    // a file another refers to by its id: `base` is the shallowest `base.yaml` there
    fn included(&self, id: &str) -> R<Y> {
        let Some(name) = self.file_of(id) else { return Ok(None) };
        let size = self.f.bytes(&name).map_or(0, <[u8]>::len) as i64;
        self.composed_bytes.set(self.composed_bytes.get() + size);
        if size > limits::MAX_TEXT_BYTES as i64 || self.composed_bytes.get() > MAX_COMPOSED_BYTES {
            return Err(SkinError::with(Reason::Broken, name));
        }
        // an empty or unreadable file is kept too: none read again at each include of it
        if let Some(t) = self.parsed.borrow().get(&name) {
            return Ok(t.clone());
        }
        let t = yaml::parse(&self.f.text(Some(&name)));
        self.parsed.borrow_mut().insert(name, t.clone());
        Ok(t)
    }

    fn file_of(&self, id: &str) -> Option<String> {
        let want = if is_yaml(id) { id.to_string() } else { format!("{id}.yaml") };
        if !want.contains('/') {
            return self.by_file_name.get(&want).cloned();
        }
        let tail = format!("/{want}");
        crate::kt::first_min_by(self.f.names().filter(|n| *n == want || n.ends_with(&tail)), |n| n.matches('/').count())
            .map(str::to_string)
    }
}

impl<'f> TrimeSkin<'f> {
    pub fn new(f: &'f SkinFiles<'f>) -> R<TrimeSkin<'f>> {
        let mut by_file_name: HashMap<String, String> = HashMap::new();
        for n in f.names() {
            let leaf = n.rsplit('/').next().unwrap_or(n).to_string();
            let slashes = n.matches('/').count();
            match by_file_name.get(&leaf) {
                Some(have) if have.matches('/').count() <= slashes => {}
                _ => {
                    by_file_name.insert(leaf, n.to_string());
                }
            }
        }
        let inc = Includes { f, composed_bytes: Cell::new(0), parsed: RefCell::default(), by_file_name };
        let (main, composed) = chosen(f, &inc)?;
        let yaml = composed.root;
        let skipped = composed.skipped.len();
        let schemes = get(&yaml, "preset_color_schemes").cloned().flatten();
        let style = get(&yaml, "style")
            .filter(|s| yaml::map(s).is_some())
            .cloned()
            .unwrap_or_else(|| Some(Rc::new(Node::Map(Vec::new()))));
        let scheme_map = yaml::map(&schemes).expect("checked as chosen");
        let scheme = |n: &str| oget(scheme_map, n).filter(|s| yaml::map(s).is_some());
        let chosen = get_str(&style, "color_scheme")
            .filter(|c| scheme(c).is_some())
            .or_else(|| scheme("default").map(|_| "default"))
            .or_else(|| scheme_map.iter().find(|(_, v)| yaml::map(v).is_some()).map(|(k, _)| k.as_str()))
            .ok_or_else(|| SkinError::with(Reason::NoKeyboard, main.clone()))?
            .to_string();
        let first = scheme(&chosen).expect("a scheme").clone();
        let other = |k: &str| get_str(&first, k).filter(|n| *n != chosen).and_then(scheme).cloned();
        let (dark, light) = (other("dark_scheme"), other("light_scheme"));
        let roots = match (dark, light) {
            (Some(d), _) => vec![(Variant::Light, first.clone()), (Variant::Dark, d)],
            (None, Some(l)) => vec![(Variant::Light, l), (Variant::Dark, first.clone())],
            _ => vec![(Variant::Light, first.clone())],
        };
        let blank = |s: &&str| !trim(s).is_empty();
        let own =
            get_str(&yaml, "name").filter(blank).or_else(|| get_str(&first, "name")).unwrap_or_default().to_string();
        let scheme_name = get_str(&first, "name").filter(blank).unwrap_or(&chosen).to_string();
        // a file of many schemes (a theme's repository): the one taken named
        let more = scheme_map.iter().filter(|(_, v)| yaml::map(v).is_some()).count() > roots.len();
        let name = if more && scheme_name != own && !own.is_empty() {
            format!("{own} · {scheme_name}")
        } else if own.is_empty() {
            scheme_name
        } else {
            own
        };
        let author = get_str(&yaml, "author").unwrap_or_default().to_string();
        let folder = get_str(&style, "background_folder").unwrap_or_default().to_string();
        let board = keyboard(&yaml);
        Ok(TrimeSkin { f, style, roots, folder, skipped, more, board, name, author })
    }
}

fn text_of(f: &SkinFiles, name: &str) -> R<String> {
    if f.bytes(name).map_or(0, <[u8]>::len) > limits::MAX_TEXT_BYTES {
        return Err(SkinError::with(Reason::UnpackedTooBig, name));
    }
    Ok(f.text(Some(name)))
}

// the largest theme file there that, put together, has colour schemes; one after it where its letters' board has no ⌫ or
// ⏎ (a repository's variants for other devices) and that one's has
fn chosen(f: &SkinFiles, inc: &Includes) -> R<(String, Composed)> {
    let names: Vec<&str> = f.names().collect();
    let mut tops = candidates(&names);
    // a `trime.yaml` beside themes is Trime's own settings copied along
    tops.sort_by_key(|n| (n.eq_ignore_ascii_case("trime.yaml"), std::cmp::Reverse(f.bytes(n).map_or(0, <[u8]>::len))));
    tops.truncate(MAX_CANDIDATES);
    let Some(&main) = tops.first() else { return Err(SkinError::new(Reason::NoKeyboard)) };
    let mut broken = false;
    let mut main_error: Option<SkinError> = None;
    let mut lacking: Option<(String, Composed)> = None;
    for &name in &tops {
        let text = text_of(f, name)?;
        let tree = yaml::parse(&text);
        if yaml::map(&tree).is_none() {
            broken = broken || name == main;
            continue;
        }
        let id = id_of(name);
        let composed = if DIRECTIVES.iter().any(|d| text.contains(d)) || inc.file_of(&format!("{id}.custom")).is_some()
        {
            // each its own limits: a larger file without colours tried first leaves the theme after it all of them
            inc.composed_bytes.set(f.bytes(name).map_or(0, <[u8]>::len) as i64);
            let mut files = |id: &str| inc.included(id);
            RimeCompose::new(&mut files).compose(tree, &id)
        } else {
            Ok(Composed { root: tree, skipped: Vec::new() })
        };
        match composed {
            Ok(c) => {
                if is_map(get(&c.root, "preset_color_schemes")) {
                    let letters = letter_boards(&c.root);
                    if letters.iter().any(|b| whole(b)) || lacking.is_none() && letters.is_empty() {
                        return Ok((name.to_string(), c));
                    }
                    lacking.get_or_insert((name.to_string(), c));
                }
            }
            Err(e) => {
                if name == main {
                    main_error = Some(e);
                }
            }
        }
    }
    if let Some(l) = lacking {
        return Ok(l);
    }
    Err(main_error.unwrap_or_else(|| SkinError::with(if broken { Reason::Broken } else { Reason::NoKeyboard }, main)))
}

// the first letter keyboard `style/keyboards` lists, a Chinese one before an English one: as the app's 26 keys; none
// without ⌫ and ⏎, which its own app has elsewhere
fn keyboard(yaml: &Y) -> Option<SkinBoard> {
    let keys = letter_boards(yaml).into_iter().find(|b| whole(b))?;
    Some(SkinBoard { id: "qwerty".into(), rows: vec![keys], width: FULL })
}

// the keyboards of all the letters `style/keyboards` lists, Chinese ones first
fn letter_boards(yaml: &Y) -> Vec<Vec<SkinKeyBox>> {
    let is_map = |y: &&Y| yaml::map(y).is_some();
    let Some(presets) = get(yaml, "preset_keyboards").filter(is_map) else { return Vec::new() };
    let empty: Y = None;
    let style = get(yaml, "style").filter(is_map).unwrap_or(&empty);
    let listed: Vec<&str> = match get(style, "keyboards").and_then(yaml::list) {
        Some(l) => l.iter().filter_map(yaml::string).collect(),
        None => vec![".default"],
    };
    let mut boards: Vec<(bool, Vec<SkinKeyBox>)> = Vec::new();
    for n in listed.iter().take(MAX_KEYBOARDS) {
        let Some(kb) = get(presets, n.strip_prefix('.').unwrap_or(n)).filter(is_map) else { continue };
        let keys = boxes(yaml, style, kb, presets);
        if ('a'..='z').all(|c| keys.iter().any(|k| k.action == SkinAction::Letter(c))) {
            boards.push((truthy(get(kb, "ascii_mode")), keys));
        }
    }
    boards.sort_by_key(|(ascii, _)| *ascii);
    boards.into_iter().map(|(_, keys)| keys).collect()
}

fn whole(keys: &[SkinKeyBox]) -> bool {
    ["backspace", "enter"].iter().all(|r| keys.iter().any(|k| matches!(&k.action, SkinAction::Role(x) if x == r)))
}

// a keyboard's keys placed as Trime does: left to right in percents of its width, a new row where one would not fit
fn boxes(yaml: &Y, style: &Y, kb: &Y, presets: &Y) -> Vec<SkinKeyBox> {
    let imported = get_str(kb, "import_preset").and_then(|i| get(presets, i)).filter(|m| yaml::map(m).is_some());
    let Some(keys) =
        get(kb, "keys").and_then(yaml::list).or_else(|| imported.and_then(|i| get(i, "keys")).and_then(yaml::list))
    else {
        return Vec::new();
    };
    let empty: Y = None;
    let actions = get(yaml, "preset_keys").filter(|m| yaml::map(m).is_some()).unwrap_or(&empty);
    let across =
        size(get(kb, "width")).or_else(|| size(imported.and_then(|i| get(i, "width")))).unwrap_or(DEFAULT_KEY_WIDTH);
    let high = size(get(kb, "height"))
        .or_else(|| size(imported.and_then(|i| get(i, "height"))))
        .or_else(|| size(get(style, "key_height")))
        .unwrap_or(1.0);
    let mut out = Vec::new();
    let (mut x, mut y, mut row) = (0.0, 0.0, 0.0f64);
    for k in keys.iter().take(MAX_KEYS) {
        if yaml::map(k).is_none() {
            continue;
        }
        let action = action(k, actions);
        let w = size(get(k, "width")).unwrap_or(across);
        let w = (if w == 0.0 && action != SkinAction::None { across } else { w }).min(FULL);
        let h = size(get(k, "height")).unwrap_or(high);
        if x + w > FULL + ROUNDING && x > 0.0 {
            x = 0.0;
            y += row;
            row = 0.0;
        }
        out.push(SkinKeyBox { x, y, w, h, action });
        x += w;
        row = row.max(h);
    }
    out
}

// a key's `click`: a letter, a key Trime names (or `preset_keys` sends or switches to) the app has, or another key
fn action(key: &Y, actions: &Y) -> SkinAction {
    let Some(click) = get_str(key, "click").map(trim).filter(|c| !c.is_empty()) else { return SkinAction::None };
    let mut cs = click.chars();
    if let (Some(c), None) = (cs.next(), cs.next()) {
        let l = super::look::lowercase_char(c);
        if c.len_utf16() == 1 && l.is_ascii_lowercase() {
            return SkinAction::Letter(l);
        }
    }
    let preset = get(actions, click).filter(|p| yaml::map(p).is_some());
    let names: Vec<String> = std::iter::once(click.to_string())
        .chain(preset.and_then(|p| get_str(p, "send")).map(str::to_string))
        .chain(preset.and_then(|p| get_str(p, "select")).map(|s| format!("Keyboard_{s}")))
        .collect();
    SkinAction::Role(names.iter().find_map(|n| role(n)).unwrap_or_else(|| click.to_string()))
}

impl SkinSource for TrimeSkin<'_> {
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
    fn look(&self, variant: Variant) -> R<SkinLook> {
        let sc = oget(&self.roots, &variant).expect("a variant read");
        Ok(Look { t: self, sc, look: SkinLook::new(ASSUMED_WIDTH) }.look())
    }
}

struct Look<'a, 'f> {
    t: &'a TrimeSkin<'f>,
    sc: &'a Y,
    look: SkinLook,
}

impl Look<'_, '_> {
    fn has(&self, name: &str) -> bool {
        yaml::map(self.sc).is_some_and(|m| oget(m, name).is_some())
    }

    // a name's value: the scheme's, else what it falls back to; a value naming another colour followed
    fn raw(&self, name: &str, depth: i32) -> Option<String> {
        if depth > MAX_HOPS {
            return None;
        }
        match get_str(self.sc, name) {
            None => FALLBACK.iter().find(|(n, _)| *n == name).and_then(|(_, to)| self.raw(to, depth + 1)),
            Some(v) if !is_image(v) && get_str(self.sc, v).is_some() => self.raw(v, depth + 1),
            Some(v) => Some(v.to_string()),
        }
    }

    fn color(&self, name: &str) -> Option<i32> {
        text::color(self.raw(name, 0).as_deref())
    }

    fn fill(&mut self, name: &str) -> Option<SkinFill> {
        let v = self.raw(name, 0)?;
        if !is_image(&v) {
            return text::color(Some(&v)).map(SkinFill::Color);
        }
        let folder = &self.t.folder;
        let (a, b) = (format!("backgrounds/{folder}/{v}"), format!("backgrounds/{v}"));
        let at = self.t.f.first(&[&a, &b, &v]).map(str::to_string);
        let fill = if at.as_ref().is_some_and(|n| n.to_lowercase().ends_with(".9.png")) {
            self.t.f.nine(at.as_deref())
        } else {
            self.t.f.face(at.as_deref()).map(|px| SkinFill::image(px, None))
        };
        if fill.is_none() {
            self.look.notes.add(SkinNote::Images);
        }
        fill
    }

    fn look(mut self) -> SkinLook {
        let board = self.fill("keyboard_back_color");
        let bar = self.fill(if self.has("candidate_background") { "candidate_background" } else { "back_color" });
        patch::board(&mut self.look, board.as_ref(), bar.as_ref());
        self.keys();
        self.look.candidate = self.color("candidate_text_color");
        self.look.first = self.color("hilited_candidate_text_color");
        let ground = self.color("candidate_back_color");
        self.look.first_fill = self
            .color("hilited_candidate_back_color")
            .filter(|c| super::pixels::alpha(*c) != 0 && Some(*c) != self.look.bar_color && Some(*c) != ground);
        self.look.preedit = self.color("text_color");
        self.look.hint_fill = self.fill("preview_back_color");
        self.look.hint_text = self.color("preview_text_color");
        let style = &self.t.style;
        let h = get_str(style, "horizontal_gap").and_then(to_double);
        let v = get_str(style, "vertical_gap").and_then(to_double);
        if let (Some(h), Some(v)) = (h, v) {
            self.look.inset = Some((round_int(v / 2.0).clamp(0, MAX_INSET), round_int(h / 2.0).clamp(0, MAX_INSET)));
        }
        if let Some(r) = get_str(style, "round_corner").and_then(to_double) {
            self.look.corner(r);
        }
        // one font, or several, each standing in for what the one before has not: the first there is
        let named = match get(style, "key_font") {
            Some(v) if yaml::list(v).is_some() => {
                yaml::list(v).into_iter().flatten().filter_map(yaml::string).collect()
            }
            v => v.and_then(yaml::string).into_iter().collect::<Vec<_>>(),
        };
        let fonts: Vec<&str> = named.into_iter().filter(|f| !trim(f).is_empty()).collect();
        if !fonts.is_empty() {
            self.look.font = fonts.iter().find_map(|font| {
                let at = self.t.f.first(&[&format!("fonts/{font}")])?;
                let b = self.t.f.bytes(at).filter(|b| b.len() <= limits::MAX_FONT_BYTES)?;
                Some((font.rsplit('/').next().unwrap_or(font).to_lowercase(), b.to_vec()))
            });
            if self.look.font.is_none() {
                self.look.notes.add(SkinNote::Font);
            }
        }
        if let Some(b) = &self.t.board {
            self.look.layouts.push(b.clone());
        }
        self.look.notes.add(SkinNote::Layout);
        self.look.notes.add(SkinNote::TextSize);
        if self.t.skipped > 0 {
            self.look.notes.set(SkinNote::Includes, vec![self.t.skipped.to_string()]);
        }
        if self.t.more {
            self.look.notes.add(SkinNote::MoreThemes);
        }
        if self.t.f.image_failed() {
            self.look.notes.add(SkinNote::Images);
        }
        self.look
    }

    fn keys(&mut self) {
        let (kf, kp) = (self.fill("key_back_color"), self.fill("hilited_key_back_color"));
        let key = SkinKey::new(kf, kp, self.color("key_text_color"), self.color("hilited_key_text_color"), false);
        let (ff, fp) = (self.fill("off_key_back_color"), self.fill("hilited_off_key_back_color"));
        let fun =
            SkinKey::new(ff, fp, self.color("off_key_text_color"), self.color("hilited_off_key_text_color"), true);
        // a theme's own names for a kind of key (Trime lets its keyboards name any): the ones popular themes use
        let main = self.own("main", &key);
        self.look.put_key("key", main.clone());
        if !same(&fun, &main) {
            self.look.put_key("key.function", fun.clone());
        }
        if self.has("space_back_color") {
            let k = self.own("space", &main);
            self.look.put_key("key.space", k);
        }
        if self.has("enter_back_color") {
            let k = self.own("enter", &fun);
            self.look.put_key("key.enter", k);
        }
    }

    fn own(&mut self, prefix: &str, base: &SkinKey) -> SkinKey {
        if !self.has(&format!("{prefix}_back_color")) {
            return base.clone();
        }
        let fill = self.fill(&format!("{prefix}_back_color")).or_else(|| base.fill.clone());
        let pressed = self.fill(&format!("hilited_{prefix}_back_color")).or_else(|| base.pressed.clone());
        let color = self.color(&format!("{prefix}_text_color")).or(base.color);
        let pressed_color = self.color(&format!("hilited_{prefix}_text_color")).or(base.pressed_color);
        SkinKey::new(fill, pressed, color, pressed_color, base.icons)
    }
}

fn same(a: &SkinKey, b: &SkinKey) -> bool {
    patch::same(a.fill.as_ref(), b.fill.as_ref())
        && patch::same(a.pressed.as_ref(), b.pressed.as_ref())
        && a.color == b.color
        && a.pressed_color == b.pressed_color
}

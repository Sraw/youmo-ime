//! `BaiduSkin.kt`: a Baidu skin of the classic engine: `.bds` for Android, `.bdi` for iOS. A ZIP of one version at its
//! top, or `light/` and `dark/` (`.bdi`: `light/skin/`, `dark/skin/`), each with `port/gen.ini` (the panel, the
//! candidate bar), the boards' INI files (`port/py_26.ini`: a key a `[KEYn]` of styles, rectangles and actions),
//! `port/res/default.css` (styles: an image of an atlas, colours, a sound) and the atlases (`res/<name>.png` cut by
//! `<name>.til`: a source rectangle and a stretchable inner one, a nine-patch).
//!
//! The 26-key pinyin board says how each kind of key looks: the style most of its letters have, and the function keys',
//! space's, enter's, backspace's and shift's by their action codes ([baidu_names]). Keys without an action are
//! decoration, not taken. The pinyin boards' key positions are the look's layouts, which the theme fits the app's on.

use super::baidu_names::{self as names, Kind};
use super::files::SkinFiles;
use super::look::{
    ImageFill, Reason, SkinBoard, SkinError, SkinFill, SkinIcon, SkinKey, SkinKeyBox, SkinLook, SkinNote, SkinSource,
    Variant, limits,
};
use super::pixels::{Pixels, PxBox};
use super::text::{self, Ini, sec, to_int, val};
use super::{icons, sound, theme};
use crate::kt::{OMap, first_max_by, first_min_by, len16, oget, round_int, trim};
use crate::scene_text::cmp16;
use crate::theme::sound_key::SoundKey;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

type R<T> = Result<T, SkinError>;
type Sec = OMap<String, String>;

const GEN: &str = "port/gen.ini";
const RECT: usize = 4;
const KEY: &str = "key";
const LETTER: &str = "key.letter";
const LETTERS: usize = 26;
const PERCENT: i32 = 100;
const MAX_STEPS: usize = 16;
const EXPAND: &str = "F9";
const EXPAND_ICON: &str = "candidates-expand";
// a press animation's time at most, ms: a longer one would lag behind typing
const MAX_PRESS_MS: i32 = 80;
const MAX_INSET_DP: i32 = 24;
const OVERLAP: f64 = 1.05;
const DEFAULT_WIDTH: i32 = 1080;
const MIN_WIDTH: i32 = 100;
const MAX_SIDE: i32 = 4096;
const PANEL_RATIO: f64 = 0.56;
// a key's side at most, for a picture laid on it; a panel's with one laid over it; how much of the panel that covers
const MAX_KEY: i32 = 1024;
const MAX_BACKDROP: i32 = 2048;
const BACKDROP: f64 = 0.9;
const BAR_RATIO: f64 = 0.11;
const GREY: i32 = 0xFF808080u32 as i32;
const BOARDS: [&str; 4] = ["py_26.ini", "py_9.ini", "py_18.ini", "py_14.ini"];
const ANIM_KEYS: [&str; 3] = ["ANIM_STYLE", "BACK_ANIM_STYLE", "FORE_ANIM_STYLE"];

/// Whether [names] are a Baidu classic skin's.
pub fn accepts(names: &[&str]) -> bool {
    names.iter().any(|n| n.ends_with(GEN))
}

fn leaf(n: &str) -> &str {
    n.rsplit('/').next().unwrap_or(n)
}

fn dot(c: char) -> bool {
    !matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

// Regex("toolbarMenuItem_(.+)_(Normal|Select)(_.*)?\\.png") matched whole: its name and state
fn toolbar(n: &str) -> Option<(String, &'static str)> {
    if !n.chars().all(dot) {
        return None;
    }
    let m = n.strip_prefix("toolbarMenuItem_")?.strip_suffix(".png")?;
    // (.+) is greedy: the last place the rest matches
    (1..m.len()).rev().filter(|i| m.is_char_boundary(*i)).find_map(|i| {
        let rest = &m[i..];
        let state = ["Normal", "Select"].into_iter().find(|s| {
            rest.strip_prefix('_').and_then(|r| r.strip_prefix(s)).is_some_and(|t| t.is_empty() || t.starts_with('_'))
        })?;
        Some((m[..i].to_string(), state))
    })
}

// Regex("S(\\d{1,4})_(\\d{1,4})") matched whole: `S<state>_<tip>`, the key in a state looks as its board's [TIP<tip>]
fn state(s: &str) -> Option<(&str, &str)> {
    let (a, b) = s.strip_prefix('S')?.split_once('_')?;
    let digits = |d: &str| (1..=4).contains(&d.len()) && d.bytes().all(|c| c.is_ascii_digit());
    (digits(a) && digits(b)).then_some((a, b))
}

fn shift_state(n: Option<i32>) -> Option<&'static str> {
    match n {
        Some(1) => Some("shift-once"),
        Some(2) => Some("shift-locked"),
        _ => None,
    }
}

fn styles(list: Option<&str>) -> Vec<&str> {
    list.map(|l| l.split(',').map(trim).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}

fn rect(v: Option<&str>) -> Option<Vec<i32>> {
    text::ints(v, RECT).filter(|r| r[2] > 0 && r[3] > 0)
}

// a picture where the skin draws it on its key: at its own size, from the key's middle [offset]. Alone the theme's sticker
// of it would fill the key
fn on_key(p: Pixels, key: &Sec, offset: Option<&str>) -> Pixels {
    let Some(view) = rect(val(key, "VIEW_RECT")) else { return p };
    let at = text::ints(offset, 2).unwrap_or_else(|| vec![0, 0]);
    let (dx, dy) = (at[0].clamp(-MAX_KEY, MAX_KEY), at[1].clamp(-MAX_KEY, MAX_KEY));
    let (w, h) = (view[2].max(p.width + 2 * dx.abs()), view[3].max(p.height + 2 * dy.abs()));
    if w > MAX_KEY || h > MAX_KEY {
        return p;
    }
    let mut out = Pixels::filled(w, h, 0);
    out.paste(&p, (w - p.width) / 2 + dx, (h - p.height) / 2 + dy);
    out
}

pub struct BaiduSkin<'f> {
    f: &'f SkinFiles<'f>,
    roots: OMap<Variant, String>,
    name: String,
    author: String,
    preview: Option<Vec<u8>>,
}

impl<'f> BaiduSkin<'f> {
    pub fn new(f: &'f SkinFiles<'f>) -> R<BaiduSkin<'f>> {
        let mut found: Vec<&str> = f.names().filter_map(|n| n.strip_suffix(GEN)).collect();
        found.sort_by_key(|r| len16(r));
        if found.is_empty() {
            return Err(SkinError::new(Reason::Unknown));
        }
        let mut roots: OMap<Variant, String> = Vec::new();
        for r in &found {
            let v = if r.split('/').any(|p| p == "dark") { Variant::Dark } else { Variant::Light };
            if oget(&roots, &v).is_none() {
                roots.push((v, r.to_string()));
            }
        }
        let at = format!("{}Info.txt", found[0]);
        let info = f.first(&["Info.txt", &at]).map(str::to_string);
        let txt = f.text(info.as_deref());
        // Info.txt is key=value lines, under a section or none
        let mut meta = crate::kt::OBuild::new();
        for line in text::lines(&txt) {
            if let Some(eq) = line.find('=').filter(|e| *e > 0) {
                meta.put_new(trim(&line[..eq]).to_string(), trim(&line[eq + 1..]).to_string());
            }
        }
        let name: String = meta.get("Name").cloned().unwrap_or_default();
        let author: String = meta.get("Author").cloned().unwrap_or_default();
        let (d1, d2) = (format!("{}demo.png", found[0]), format!("{}port/demo.png", found[0]));
        let preview = f.first(&["demo.png", &d1, &d2]).and_then(|n| f.bytes(n)).map(<[u8]>::to_vec);
        Ok(BaiduSkin { f, roots, name, author, preview })
    }

    fn reader(&self, r: &str, primary: bool) -> Reader<'_, 'f> {
        let f = self.f;
        let (c1, c2) = (format!("{r}port/res/default.css"), format!("{r}res/default.css"));
        let (a1, a2) = (format!("{r}port/res/anim.ini"), format!("{r}res/anim.ini"));
        Reader {
            s: self,
            r: r.to_string(),
            primary,
            css: f.ini(f.first(&[&c1, &c2])),
            anims: f.ini(f.first(&[&a1, &a2])),
            tiles: RefCell::new(Vec::new()),
            letter_images: Cell::new(false),
            text_size: Cell::new(false),
            press_used: RefCell::new(HashSet::new()),
            backdrop: RefCell::new(None),
        }
    }
}

impl SkinSource for BaiduSkin<'_> {
    fn name(&self) -> String {
        self.name.clone()
    }
    fn author(&self) -> String {
        self.author.clone()
    }
    fn preview(&self) -> Option<Vec<u8>> {
        self.preview.clone()
    }
    fn variants(&self) -> Vec<Variant> {
        self.roots.iter().map(|(v, _)| *v).collect()
    }

    // icons and letters' pictures only the first version's are written
    fn look(&self, variant: Variant) -> R<SkinLook> {
        let r = oget(&self.roots, &variant).expect("a variant read");
        let first = first_min_by(self.roots.iter(), |(v, _)| *v as i32).map(|(v, _)| *v);
        self.reader(r, Some(variant) == first).look()
    }
}

struct Keyed<'i> {
    back: String,
    fore: &'i str,
    key: &'i Sec,
    action: String,
    kind: Kind,
}

struct Press {
    scale: Option<i32>,
    ms: Option<i32>,
    sink: Option<f64>,
}

#[derive(Clone, Copy, PartialEq)]
enum Tween {
    None,
    Other,
    Scale(i32, Option<i32>),
    Sink(f64, Option<i32>),
}

struct Reader<'a, 'f> {
    s: &'a BaiduSkin<'f>,
    r: String,
    primary: bool,
    css: Ini,
    anims: Ini,
    tiles: RefCell<Vec<(String, Option<Rc<ImageFill>>)>>,
    letter_images: Cell<bool>,
    text_size: Cell<bool>,
    // the press animations carried over as a key's press-scale or press-sink
    press_used: RefCell<HashSet<String>>,
    // the section of the key [Reader::backdrop] took
    backdrop: RefCell<Option<String>>,
}

impl Reader<'_, '_> {
    fn f(&self) -> &SkinFiles<'_> {
        self.s.f
    }

    fn style(&self, id: Option<&str>) -> Option<&Sec> {
        let id = trim(id?);
        if id.is_empty() {
            return None;
        }
        sec(&self.css, &format!("STYLE{id}"))
    }

    fn sv(&self, id: Option<&str>, key: &str) -> Option<&str> {
        self.style(id).and_then(|s| val(s, key))
    }

    fn has(&self, id: Option<&str>, key: &str) -> bool {
        self.sv(id, key).is_some()
    }

    // 'atlas,n': the n-th image of res/atlas.png as its .til cuts it
    fn tile(&self, reference: Option<&str>) -> Option<Rc<ImageFill>> {
        let parts: Vec<&str> = reference?.split(',').map(trim).collect();
        if parts.len() < 2 || parts[0].is_empty() {
            return None;
        }
        let key = format!("{},{}", parts[0], parts[1]);
        if let Some(t) = oget(&self.tiles.borrow(), &key) {
            return t.clone();
        }
        let r = &self.r;
        let f = self.f();
        let (p1, p2) = (format!("{r}res/{}.png", parts[0]), format!("{r}port/res/{}.png", parts[0]));
        let file = f.first(&[&p1, &p2]);
        if file.is_none() {
            f.missing();
        }
        let atlas = f.image(file);
        let (t1, t2) = (format!("{r}res/{}.til", parts[0]), format!("{r}port/res/{}.til", parts[0]));
        let til = f.ini(f.first(&[&t1, &t2]));
        let til = sec(&til, &format!("IMG{}", parts[1]));
        let get = |k: &str| til.and_then(|t| val(t, k));
        let src = text::ints(get("SOURCE_RECT"), RECT).filter(|s| s[2] > 0 && s[3] > 0);
        let out = match (atlas, src) {
            (Some(atlas), Some(src)) => {
                let x = src[0].clamp(0, atlas.width() - 1);
                let y = src[1].clamp(0, atlas.height() - 1);
                let w = src[2].min(atlas.width() - x);
                let h = src[3].min(atlas.height() - y);
                let insets = text::ints(get("INNER_RECT"), RECT).map(|i| PxBox {
                    left: 0.max(i[0].wrapping_sub(x)),
                    top: 0.max(i[1].wrapping_sub(y)),
                    right: 0.max(x.wrapping_add(w).wrapping_sub(i[0]).wrapping_sub(i[2])),
                    bottom: 0.max(y.wrapping_add(h).wrapping_sub(i[1]).wrapping_sub(i[3])),
                });
                f.hold(w, h).then(|| Rc::new(ImageFill { pixels: Rc::new(atlas.pixels(x, y, w, h)), insets }))
            }
            _ => None,
        };
        self.tiles.borrow_mut().push((key, out.clone()));
        out
    }

    fn fill(&self, id: Option<&str>, img: &str, color: &str) -> Option<SkinFill> {
        self.tile(self.sv(id, img))
            .map(SkinFill::Image)
            .or_else(|| text::color(self.sv(id, color)).map(SkinFill::Color))
    }

    // a back style: its face and pressed face, an image or a colour
    fn face(&self, id: Option<&str>) -> (Option<SkinFill>, Option<SkinFill>) {
        let nm = self.fill(id, "NM_IMG", "NM_COLOR");
        (nm, self.fill(id, "HL_IMG", "HL_COLOR"))
    }

    // a fore style list's first: the label's colour and pressed colour (of the glyph where it is a picture)
    fn label(&self, fore: Option<&str>) -> (Option<i32>, Option<i32>) {
        let id = fore.and_then(|f| f.split(',').next());
        if self.has(id, "NM_COLOR") && !self.has(id, "NM_IMG") {
            return (text::color(self.sv(id, "NM_COLOR")), text::color(self.sv(id, "HL_COLOR")));
        }
        let nm = self.tile(self.sv(id, "NM_IMG")).and_then(|t| t.pixels.glyph_color());
        (nm, self.tile(self.sv(id, "HL_IMG")).and_then(|t| t.pixels.glyph_color()))
    }

    // a fore style list's second, where it is a colour: the mark's, at rest and pressed
    fn mark(&self, fore: Option<&str>) -> (Option<i32>, Option<i32>) {
        let id = styles(fore).get(1).copied();
        if !self.has(id, "NM_COLOR") || self.has(id, "NM_IMG") {
            return (None, None);
        }
        (text::color(self.sv(id, "NM_COLOR")), text::color(self.sv(id, "HL_COLOR")))
    }

    // a fore style list's first at rest, where it is a picture
    fn resting(&self, fore: Option<&str>) -> Option<Rc<ImageFill>> {
        self.tile(self.sv(styles(fore).first().copied(), "NM_IMG"))
    }

    // [resting] and pressed
    fn picture(&self, fore: Option<&str>) -> Option<SkinIcon> {
        let id = styles(fore).first().copied();
        let nm = self.resting(fore)?;
        Some(SkinIcon {
            normal: (*nm.pixels).clone(),
            pressed: self.tile(self.sv(id, "HL_IMG")).map(|t| (*t.pixels).clone()),
        })
    }

    fn look(&self) -> R<SkinLook> {
        let f = self.f();
        let r = &self.r;
        let gen_ini = f.ini(Some(&format!("{r}{GEN}")));
        let g = |s: &str, k: &str| text::get(&gen_ini, s, k);
        let size = text::ints(g("PANEL", "SIZE"), 2);
        let pw = size.as_ref().map(|s| s[0]).filter(|w| (MIN_WIDTH..=MAX_SIDE).contains(w)).unwrap_or(DEFAULT_WIDTH);
        let ph = size
            .as_ref()
            .map(|s| s[1])
            .filter(|h| (1..=MAX_SIDE).contains(h))
            .unwrap_or_else(|| round_int(pw as f64 * PANEL_RATIO));
        let mut look = SkinLook::new(pw);
        let cand = f.ini(Some(&format!("{r}port/{}.cnd", g("CAND", "LAYOUT_NAME").unwrap_or("cand1"))));
        let c = |k: &str| text::get(&cand, "CAND", k);
        let ch = text::ints(g("CAND", "VIEW_RECT"), RECT)
            .map(|v| v[3])
            .filter(|h| (1..=MAX_SIDE / 2).contains(h))
            .unwrap_or_else(|| round_int(pw as f64 * BAR_RATIO));
        let panel = self.face(g("PANEL", "BACK_STYLE").and_then(|b| b.split(',').next())).0;
        let bar = self.face(c("BACK_STYLE")).0;
        let panel = self.backdrop(panel.as_ref(), pw, ph).or(panel);
        lay(&mut look, panel.as_ref(), bar.as_ref(), pw, ph, ch);
        look.candidate = self.label(c("FORE_STYLE")).0;
        look.first = self.label(c("FIRST_FORE")).0.or(look.candidate);
        look.preedit = self.label(g("INPUT", "FORE_STYLE")).0;
        self.keys(&mut look, pw)?;
        if self.primary {
            for name in BOARDS {
                if let Some(b) = self.board(name, pw) {
                    look.layouts.push(b);
                }
            }
            self.bar_icons(&mut look, &cand);
        }
        let hint = f.ini(Some(&format!("{r}port/{}.pop", g("HINT", "LAYOUT_NAME").unwrap_or("hint1"))));
        let icon = sec(&hint, &format!("ICON{}", text::get(&hint, "HINT", "BACK_ICON").unwrap_or("1")));
        let iv = |k: &str| icon.and_then(|i| val(i, k));
        look.hint_fill = self.face(iv("BACK_STYLE")).0;
        look.hint_text = self.label(iv("FORE_STYLE")).0;
        self.sound(&mut look, &gen_ini);
        // the theme takes it back where it fits the boards on the app's
        look.notes.add(SkinNote::Layout);
        self.animations(&mut look);
        if self.text_size.get() {
            look.notes.add(SkinNote::TextSize);
        }
        if self.letter_images.get() {
            look.notes.add(SkinNote::LetterImages);
        }
        if f.image_failed() {
            look.notes.add(SkinNote::Images);
        }
        Ok(look)
    }

    fn keys(&self, look: &mut SkinLook, pw: i32) -> R<()> {
        let ini = self.f().ini(Some(self.board_file().ok_or_else(|| SkinError::new(Reason::NoKeyboard))?));
        let keys: Vec<Keyed> = ini.iter().filter_map(|(section, key)| self.keyed(look, section, key)).collect();
        if self.primary {
            for k in &keys {
                if let Some(name) = names::icon(&k.action) {
                    self.icon(look, name, k, &ini);
                }
            }
        }
        let letters: Vec<&Keyed> = keys.iter().filter(|k| k.kind == Kind::Letter).collect();
        let mut pictures: Vec<(char, &Keyed)> = Vec::new();
        for k in &letters {
            if let Some(c) = names::letter(&k.action) {
                if !pictures.iter().any(|(p, _)| *p == c) {
                    pictures.push((c, k));
                }
            }
        }
        self.letter_pictures(look, &pictures);
        self.style_kinds(look, &keys, pw);
        let base = look.key(KEY).cloned().ok_or_else(|| SkinError::new(Reason::NoKeyboard))?;
        if look.key(LETTER).is_some() {
            look.put_key(KEY, without(&base));
        }
        let rects: Vec<Vec<i32>> = letters.iter().filter_map(|k| text::ints(val(k.key, "VIEW_RECT"), RECT)).collect();
        look.inset = inset(&rects, base.fill.as_ref(), pw);
        Ok(())
    }

    // a board's key of a kind styled; none for another (one with no action drawn over the board: a sticker, a shadow)
    fn keyed<'i>(&self, look: &mut SkinLook, section: &str, key: &'i Sec) -> Option<Keyed<'i>> {
        if !section.starts_with("KEY") {
            return None;
        }
        let back = val(key, "BACK_STYLE").and_then(|b| b.split(',').next()).map(trim).filter(|b| !b.is_empty())?;
        let action = val(key, "CENTER").map(trim).unwrap_or_default();
        let under = self.backdrop.borrow().as_deref() == Some(section);
        if action.is_empty() && !under && self.has(Some(back), "NM_IMG") {
            look.notes.add(SkinNote::Decoration);
        }
        let kind = names::kind(action)?;
        Some(Keyed {
            back: back.to_string(),
            fore: val(key, "FORE_STYLE").unwrap_or_default(),
            key,
            action: action.to_string(),
            kind,
        })
    }

    // each kind's most common face as its style
    fn style_kinds(&self, look: &mut SkinLook, keys: &[Keyed], pw: i32) {
        let mut function: Option<(String, SkinKey)> = None;
        for kind in Kind::ALL {
            let list: Vec<&Keyed> = keys.iter().filter(|k| k.kind == kind).collect();
            if list.is_empty() {
                continue;
            }
            let mut counts: OMap<&str, usize> = Vec::new();
            for k in &list {
                match counts.iter_mut().find(|(b, _)| *b == k.back) {
                    Some((_, n)) => *n += 1,
                    None => counts.push((&k.back, 1)),
                }
            }
            let back = first_max_by(counts.iter(), |(_, n)| *n).expect("a key").0;
            let k = list.iter().find(|k| k.back == back).expect("a key");
            let sized: Vec<&Keyed> = if kind == Kind::Letter { list.clone() } else { vec![k] };
            let key = self.key(k, kind, &sized, pw);
            if kind == Kind::Function {
                function = Some((back.to_string(), key.clone()));
            }
            if as_function(kind, back, &key, function.as_ref()) {
                continue;
            }
            look.put_key(kind.selector(), key.clone());
            // the letters' size and weight on letters alone, not on the function keys under `key`
            if kind == Kind::Letter && (key.scale.is_some() || key.weight.is_some()) {
                look.put_key(LETTER, key);
            }
        }
    }

    fn key(&self, k: &Keyed, kind: Kind, sized: &[&Keyed], pw: i32) -> SkinKey {
        let (nm, hl) = self.face(Some(&k.back));
        let (color, pressed_color) = self.label(Some(k.fore));
        let (mark, pressed_mark) = self.mark(Some(k.fore));
        let ratios: Vec<f64> = sized.iter().filter_map(|s| self.ratio(s)).collect();
        let scale = names::scale(&ratios);
        if scale.is_some_and(|s| s.noted) {
            self.text_size.set(true);
        }
        let press = self.press(k.key, pw as f64 / theme::DP_ACROSS);
        let first = styles(Some(k.fore)).first().copied();
        let weight = names::weight(self.sv(first, "FONT_WEIGHT").and_then(|w| to_int(trim(w))));
        let mut key = SkinKey::new(nm, hl, color, pressed_color, kind != Kind::Letter);
        key.mark_color = mark;
        key.pressed_mark_color = pressed_mark;
        key.scale = scale.and_then(|s| s.percent);
        key.weight = weight;
        key.press_scale = press.scale;
        key.transition_ms = press.ms;
        key.press_sink = press.sink;
        key
    }

    // a letter's text size over its key's height
    fn ratio(&self, k: &Keyed) -> Option<f64> {
        let first = styles(Some(k.fore)).first().copied();
        let size = self.sv(first, "FONT_SIZE").and_then(|s| to_int(trim(s))).filter(|s| (1..=MAX_SIDE).contains(s))?;
        let h = text::ints(val(k.key, "VIEW_RECT"), RECT).map(|v| v[3]).filter(|h| *h > 0)?;
        Some(size as f64 / h as f64)
    }

    // a function code's picture as the app's icon of it, the first key's that has one; shift's states by STAT_STYLE
    fn icon(&self, look: &mut SkinLook, name: &str, k: &Keyed, ini: &Ini) {
        if oget(&look.icons, name).is_none() {
            if let Some(p) = self.picture(Some(k.fore)) {
                look.icon(name, &p.normal, p.pressed.as_ref());
            }
        }
        if name != "shift" {
            return;
        }
        for (st, tip) in val(k.key, "STAT_STYLE").unwrap_or_default().split('|').filter_map(|s| state(trim(s))) {
            let Some(st) = shift_state(to_int(st)).filter(|s| oget(&look.icons, *s).is_none()) else { continue };
            if let Some(p) = self.picture(text::get(ini, &format!("TIP{tip}"), "FORE_STYLE")) {
                look.icon(st, &p.normal, p.pressed.as_ref());
            }
        }
    }

    // 26 letters each its own picture: stickers; a picture letters share is a glyph's (its colour taken), not a letter's
    fn letter_pictures(&self, look: &mut SkinLook, letters: &[(char, &Keyed)]) {
        let pictures: Vec<(char, Option<&str>)> =
            letters.iter().map(|(c, k)| (*c, styles(Some(k.fore)).first().copied())).collect();
        let refs: Vec<Option<&str>> = pictures.iter().map(|(_, id)| self.sv(*id, "NM_IMG")).collect();
        if refs.iter().all(Option::is_none) {
            return;
        }
        let distinct: HashSet<&Option<&str>> = refs.iter().collect();
        let own = pictures.len() == LETTERS && refs.iter().all(Option::is_some) && distinct.len() == refs.len();
        if !own {
            self.letter_images.set(true);
            return;
        }
        if !self.primary {
            return;
        }
        let mine: Vec<(char, Option<Rc<ImageFill>>)> = pictures.iter().map(|(c, id)| (*c, self.resting(*id))).collect();
        // stickers are one for all versions: another's letters in pictures of their own (light on dark) would be lost under them
        if self.s.roots.iter().any(|(_, o)| *o != self.r && !self.s.reader(o, false).draws_letters(&mine)) {
            self.letter_images.set(true);
            return;
        }
        let offsets = self.f().ini(Some(&format!("{}{GEN}", self.r)));
        for ((c, id), (_, k)) in pictures.iter().zip(letters) {
            let at =
                styles(val(k.key, "POS_TYPE")).first().and_then(|t| text::get(&offsets, &format!("OFFSET{t}"), "POS"));
            if let Some(p) = self.picture(*id) {
                let pressed = p.pressed.map(|p| on_key(p, k.key, at));
                look.letter_image(*c, &on_key(p.normal, k.key, at), pressed.as_ref());
            }
        }
    }

    // the panel with the picture some skins lay over it whole, as a key of no action before the others; none where there is none
    fn backdrop(&self, panel: Option<&SkinFill>, pw: i32, ph: i32) -> Option<SkinFill> {
        let ini = self.f().ini(self.board_file());
        let (section, key) = ini.iter().find(|(s, _)| s.starts_with("KEY"))?;
        if !val(key, "CENTER").map(trim).unwrap_or_default().is_empty() {
            return None;
        }
        let at = rect(val(key, "VIEW_RECT"))?;
        let across = pw.min(at[0] + at[2].min(MAX_SIDE)) - 0.max(at[0]);
        let down = ph.min(at[1] + at[3].min(MAX_SIDE)) - 0.max(at[1]);
        if across <= 0 || down <= 0 || across as f64 * (down as f64) < pw as f64 * ph as f64 * BACKDROP {
            return None;
        }
        let Some(SkinFill::Image(over)) = self.face(val(key, "BACK_STYLE").and_then(|b| b.split(',').next())).0 else {
            return None;
        };
        *self.backdrop.borrow_mut() = Some(section.clone());
        let s = 1f64.min(MAX_BACKDROP as f64 / pw.max(ph) as f64);
        let scaled = |v: i32| round_int(v as f64 * s);
        let (w, h) = (1.max(scaled(pw)), 1.max(scaled(ph)));
        let mut out = match panel {
            Some(SkinFill::Image(i)) => i.pixels.nine(i.insets, w, h),
            Some(SkinFill::Color(c)) => Pixels::filled(w, h, *c),
            None => Pixels::filled(w, h, 0),
        };
        let (ow, oh) = (1.max(scaled(at[2].min(MAX_SIDE))), 1.max(scaled(at[3].min(MAX_SIDE))));
        out.over(&over.pixels.nine(over.insets, ow, oh), scaled(at[0]), scaled(at[1]));
        Some(SkinFill::image(Rc::new(out), None))
    }

    fn board_file(&self) -> Option<&str> {
        let r = &self.r;
        let c = [format!("{r}port/py_26.ini"), format!("{r}port/def_26.ini"), format!("{r}port/en_26.ini")];
        self.f()
            .names()
            .find(|n| *n == c[0])
            .or_else(|| self.f().names().find(|n| *n == c[1]))
            .or_else(|| self.f().names().find(|n| *n == c[2]))
    }

    // whether this version's letters are [pictures], pixel for pixel
    fn draws_letters(&self, pictures: &[(char, Option<Rc<ImageFill>>)]) -> bool {
        let ini = self.f().ini(self.board_file());
        let mut mine: Vec<(char, Option<&str>)> = Vec::new();
        for (_, k) in ini.iter().filter(|(s, _)| s.starts_with("KEY")) {
            if let Some(c) = names::letter(val(k, "CENTER").map(trim).unwrap_or_default()) {
                if !mine.iter().any(|(m, _)| *m == c) {
                    mine.push((c, val(k, "FORE_STYLE")));
                }
            }
        }
        mine.len() == pictures.len()
            && mine.iter().all(|(c, fore)| {
                let a = self.resting(*fore);
                let b = pictures.iter().find(|(p, _)| p == c).and_then(|(_, b)| b.as_ref());
                let same = |a: &Pixels, b: &Pixels| a.width == b.width && a.height == b.height && a.argb == b.argb;
                matches!((a, b), (Some(a), Some(b)) if same(&a.pixels, &b.pixels))
            })
    }

    // a key's press animation as far as a theme has one: a scale, a sink (dp, [px] skin pixels each)
    fn press(&self, key: &Sec, px: f64) -> Press {
        let (mut scale, mut sink, mut ms) = (None, None, None);
        let mut ids: Vec<&str> = Vec::new();
        for id in ANIM_KEYS.iter().flat_map(|k| styles(val(key, k))) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        for id in ids {
            let Some(anim) = self.sv(Some(id), "PRESS_ANIM").map(trim) else { continue };
            match self.tween(anim, px) {
                Tween::Scale(p, t) if scale.is_none() => {
                    scale = Some(p);
                    ms = t.or(ms);
                    self.press_used.borrow_mut().insert(anim.to_string());
                }
                Tween::Sink(d, t) if sink.is_none() => {
                    sink = Some(d);
                    ms = ms.or(t);
                    self.press_used.borrow_mut().insert(anim.to_string());
                }
                _ => {}
            }
        }
        Press { scale, ms: ms.map(|m: i32| m.min(MAX_PRESS_MS)), sink }
    }

    // an animation by its fields (its TYPE numbers differ from skin to skin): a BUILD_LIST's steps, one that moves
    fn tween(&self, id: &str, px: f64) -> Tween {
        let Some(a) = sec(&self.anims, &format!("ANIM{id}")) else { return Tween::Other };
        let steps: Vec<&Sec> = match val(a, "BUILD_LIST") {
            Some(list) => {
                let mut s = Vec::new();
                for step in styles(Some(list)).into_iter().take(MAX_STEPS) {
                    match sec(&self.anims, &format!("ANIM{step}")) {
                        Some(x) => s.push(x),
                        None => return Tween::Other,
                    }
                }
                s
            }
            None => vec![a],
        };
        let moving: Vec<Tween> = steps.iter().map(|s| step(s, px)).filter(|t| *t != Tween::None).collect();
        match moving.len() {
            0 => Tween::None,
            1 => moving[0],
            _ => Tween::Other,
        }
    }

    // what moves and is not a key's press-scale or press-sink: the keyboard's showing, the rest of a press
    fn animations(&self, look: &mut SkinLook) {
        let px = look.width as f64 / theme::DP_ACROSS;
        for (_, s) in &self.css {
            if let Some(a) = val(s, "SHOW_ANIM").map(trim) {
                if self.tween(a, px) != Tween::None {
                    look.notes.add(SkinNote::KeyboardAnimation);
                }
            }
            if let Some(a) = val(s, "PRESS_ANIM").map(trim) {
                if !self.press_used.borrow().contains(a) && self.tween(a, px) != Tween::None {
                    look.notes.add(SkinNote::Animation);
                }
            }
        }
    }

    // a pinyin board's keys where they are, panel pixels ([pw] across), by the app's layout of its letters; none where it is no such board
    fn board(&self, name: &str, pw: i32) -> Option<SkinBoard> {
        let file = format!("{}port/{name}", self.r);
        if !self.f().contains(&file) {
            return None;
        }
        let ini = self.f().ini(Some(&file));
        let keys: Vec<&Sec> = ini.iter().filter(|(s, _)| s.starts_with("KEY")).map(|(_, k)| k).collect();
        let actions: Vec<&str> = keys.iter().map(|k| val(k, "CENTER").map(trim).unwrap_or_default()).collect();
        let letters: HashSet<char> = actions.iter().filter_map(|a| names::letter(a)).collect();
        let id = names::board_id(letters.len(), name.contains("_9"))?;
        // a nine or grouped board's letters drawn as pictures: not a sticker's one letter
        if id != "qwerty"
            && keys.iter().any(|k| {
                names::letter(val(k, "CENTER").map(trim).unwrap_or_default()).is_some()
                    && self.has(styles(val(k, "FORE_STYLE")).first().copied(), "NM_IMG")
            })
        {
            self.letter_images.set(true);
        }
        let boxes: Vec<SkinKeyBox> = keys
            .iter()
            .zip(&actions)
            .filter_map(|(k, action)| {
                let at = rect(val(k, "TOUCH_RECT")).or_else(|| rect(val(k, "VIEW_RECT")))?;
                Some(SkinKeyBox {
                    x: at[0] as f64,
                    y: at[1] as f64,
                    w: at[2] as f64,
                    h: at[3] as f64,
                    action: names::action(action, id == "nine"),
                })
            })
            .collect();
        if boxes.is_empty() {
            return None;
        }
        let mut rows: Vec<(f64, Vec<SkinKeyBox>)> = Vec::new();
        for b in boxes {
            match rows.iter_mut().find(|(y, _)| *y == b.y) {
                Some((_, r)) => r.push(b),
                None => rows.push((b.y, vec![b])),
            }
        }
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        Some(SkinBoard { id: id.to_string(), rows: rows.into_iter().map(|(_, r)| r).collect(), width: pw as f64 })
    }

    // the toolbar's pictures (`.bdi`: res/logo/<version>/toolbarMenuItem_<name>_Normal…) and the candidate bar's expand
    // button as the app's icons; how many there are of neither said
    fn bar_icons(&self, look: &mut SkinLook, cand: &Ini) {
        let logo = format!("{}res/logo/", self.r);
        let mut all: Vec<&str> = self.f().names().filter(|n| n.starts_with(&logo)).collect();
        all.sort_by(|a, b| cmp16(a, b));
        let named: Vec<((String, &str), &str)> =
            all.into_iter().filter_map(|n| toolbar(leaf(n)).map(|g| (g, n))).collect();
        let (pressed, normal): (Vec<_>, Vec<_>) = named.into_iter().partition(|((_, s), _)| *s == "Select");
        let mut names: Vec<(String, &str)> = Vec::new();
        for ((g, _), n) in normal {
            if !names.iter().any(|(x, _)| *x == g) {
                names.push((g, n));
            }
        }
        // the shortest name of an icon's: Emoji, not EmojiTranslation
        let mut found: OMap<&str, Vec<(&str, &str)>> = Vec::new();
        for (g, n) in &names {
            if let Some(icon) = icons::by_toolbar_name(g) {
                match found.iter_mut().find(|(i, _)| *i == icon) {
                    Some((_, v)) => v.push((g, n)),
                    None => found.push((icon, vec![(g, n)])),
                }
            }
        }
        for (icon, v) in found {
            let at = first_min_by(v.iter(), |(g, _)| len16(g)).expect("one").1;
            if oget(&look.icons, icon).is_none() {
                if let Some(p) = self.f().pixels(Some(at)) {
                    look.icon(icon, &p, None);
                }
            }
        }
        let missed =
            names.iter().filter(|(g, _)| icons::by_toolbar_name(g).is_none()).count() + self.cand_icons(look, cand);
        // a toolbar button's pressed picture: the toolbar has no pressed icon of its own
        let select = pressed.iter().any(|((g, _), _)| icons::by_toolbar_name(g).is_some());
        if missed > 0 {
            look.notes.set(SkinNote::ToolbarIcons, vec![missed.to_string()]);
        } else if select {
            look.notes.add(SkinNote::ToolbarIcons);
        }
    }

    // the candidate bar's buttons: the expand one's picture the app's icon of it; how many others there are
    fn cand_icons(&self, look: &mut SkinLook, cand: &Ini) -> usize {
        let mut others = 0;
        for (_, s) in cand.iter().filter(|(n, _)| n.starts_with("ICON")) {
            let Some(p) = self.picture(val(s, "FORE_STYLE")) else { continue };
            if val(s, "KEY").map(trim) != Some(EXPAND) {
                others += 1;
            } else if oget(&look.icons, EXPAND_ICON).is_none() {
                look.icon(EXPAND_ICON, &p.normal, p.pressed.as_ref());
            }
        }
        others
    }

    fn sound(&self, look: &mut SkinLook, gen_ini: &Ini) {
        let id = text::get(gen_ini, "PANEL", "SOUND_STYLE");
        let Some(path) = self.sv(id, "PRESS_SOUND_PATH").map(trim).filter(|p| !p.is_empty()) else { return };
        let r = &self.r;
        let (a, b) = (format!("{r}res/{path}"), format!("{r}{path}"));
        let at = self.f().first(&[&a, &b, path]);
        match at.and_then(|a| self.f().bytes(a)).and_then(|b| sound::convert(path, b)) {
            Some(got) => look.put_sound(SoundKey::Letter, got),
            None => look.notes.add(SkinNote::Sound),
        }
    }
}

fn step(a: &Sec, px: f64) -> Tween {
    if val(a, "CATEGORY").is_some() {
        return Tween::Other;
    }
    let ms = val(a, "DURATION").and_then(|d| to_int(trim(d))).filter(|d| *d >= 0);
    if let Some(from) = text::ints(val(a, "FROM_PX"), 2) {
        let Some(to) = text::ints(val(a, "TO_PX"), 2) else { return Tween::Other };
        let dx = to[0].wrapping_sub(from[0]);
        let dy = to[1].wrapping_sub(from[1]);
        return if dx == 0 && dy == 0 {
            Tween::None
        } else if dx == 0 && dy > 0 && dy as f64 / px <= crate::theme::values::MAX_PRESS_SINK_DP {
            Tween::Sink(dy as f64 / px, ms)
        } else {
            Tween::Other
        };
    }
    let from = text::ints(val(a, "FROM"), 2);
    let to = text::ints(val(a, "TO"), 2);
    if let (Some(from), Some(to)) = (from, to) {
        return if from == to {
            Tween::None
        } else if from[0] == PERCENT && from[1] == PERCENT && to[0] == to[1] {
            Tween::Scale(to[0], ms)
        } else {
            Tween::Other
        };
    }
    // one number each: its alpha, not a theme's
    let one = val(a, "FROM").map(trim);
    if one.is_some() && one == val(a, "TO").map(trim) { Tween::None } else { Tween::Other }
}

// the gap around a letter, dp: the row's pitch less the key's drawn body. A view rect wider than the pitch (iOS .bdi:
// they overlap, the image drawn at its own size, not stretched) shows the image's opaque part; a narrower one
// stretches the image to it, its transparent margins (in the corners) kept
fn inset(rects: &[Vec<i32>], fill: Option<&SkinFill>, pw: i32) -> Option<(i32, i32)> {
    if rects.len() < 3 {
        return None;
    }
    fn median(mut xs: Vec<i32>) -> Option<i32> {
        xs.sort_unstable();
        xs.get(xs.len() / 2).copied()
    }
    let mut rows: Vec<(i32, Vec<&Vec<i32>>)> = Vec::new();
    for r in rects {
        match rows.iter_mut().find(|(y, _)| *y == r[1]) {
            Some((_, v)) => v.push(r),
            None => rows.push((r[1], vec![r])),
        }
    }
    let mut steps = Vec::new();
    for (_, row) in &rows {
        let mut row = row.clone();
        row.sort_by_key(|r| r[0]);
        steps.extend(row.windows(2).map(|w| w[1][0].wrapping_sub(w[0][0])));
    }
    let pitch_x = median(steps);
    let mut ys: Vec<i32> = rows.iter().map(|(y, _)| *y).collect();
    ys.sort_unstable();
    let pitch_y = median(ys.windows(2).map(|w| w[1].wrapping_sub(w[0])).collect());
    let vw = median(rects.iter().map(|r| r[2]).collect()).expect("rects");
    let vh = median(rects.iter().map(|r| r[3]).collect()).expect("rects");
    let img = match fill {
        Some(SkinFill::Image(i)) => Some(&i.pixels),
        _ => None,
    };
    let bx = img.and_then(|i| i.opaque_bounds()).unwrap_or(PxBox {
        left: 0,
        top: 0,
        right: img.map_or(vw, |i| i.width),
        bottom: img.map_or(vh, |i| i.height),
    });
    let iw = img.map_or(vw, |i| i.width);
    let ih = img.map_or(vh, |i| i.height);
    let gap = |pitch: Option<i32>, view: i32, size: i32, body: i32| -> f64 {
        let Some(pitch) = pitch.filter(|p| *p > 0) else { return 0.0 };
        let drawn =
            if view as f64 > pitch as f64 * OVERLAP { body } else { view.wrapping_sub(size.wrapping_sub(body)) };
        pitch.wrapping_sub(drawn) as f64 / 2.0
    };
    let px = pw as f64 / theme::DP_ACROSS;
    let dp = |v: f64| round_int(v / px).clamp(0, MAX_INSET_DP);
    Some((dp(gap(pitch_y, vh, ih, bx.height())), dp(gap(pitch_x, vw, iw, bx.width()))))
}

// backspace and shift as the other function keys: one style for them all
pub fn as_function(kind: Kind, back: &str, key: &SkinKey, function: Option<&(String, SkinKey)>) -> bool {
    kind.function() && function.is_some_and(|(b, k)| b == back && same(k, key))
}

/// A kind's style that is the function keys' but for what only it says.
pub fn same(a: &SkinKey, b: &SkinKey) -> bool {
    a.color == b.color
        && a.mark_color == b.mark_color
        && a.pressed_mark_color == b.pressed_mark_color
        && a.scale == b.scale
        && a.weight == b.weight
        && a.press_scale == b.press_scale
        && a.transition_ms == b.transition_ms
        && a.press_sink == b.press_sink
}

fn without(k: &SkinKey) -> SkinKey {
    SkinKey { scale: None, weight: None, ..k.clone() }
}

/// The bar's background ([ch] high, none at 0) over the keyboard's, one picture; translucent (iOS blur skins) laid on its own mean.
pub fn lay(look: &mut SkinLook, panel: Option<&SkinFill>, bar: Option<&SkinFill>, pw: i32, ph: i32, ch: i32) {
    let is_img = |f: Option<&SkinFill>| matches!(f, Some(SkinFill::Image(_)));
    if !is_img(panel) && !is_img(bar) {
        let color = |f: Option<&SkinFill>| match f {
            Some(SkinFill::Color(c)) => Some(*c),
            _ => None,
        };
        look.board_color = color(panel);
        look.bar_color = color(bar).or(look.board_color);
        return;
    }
    // the picture made within MAX_PICTURE_SIDE and MAX_IMAGE_PIXELS (gen.ini's sizes are the skin's word, a few bytes
    // for 4096×6144): never put together larger than the theme keeps it
    let total = ch as i64 + ph as i64;
    let side = theme::MAX_PICTURE_SIDE as f64;
    let s = 1.0_f64
        .min(side / pw as f64)
        .min(side / total as f64)
        .min((limits::MAX_IMAGE_PIXELS as f64 / (pw as i64).wrapping_mul(total) as f64).sqrt());
    if s < 1.0 {
        let ch = if ch > 0 { 1.max(round_int(ch as f64 * s)) } else { 0 };
        draw_board(look, panel, bar, 1.max(round_int(pw as f64 * s)), 1.max(round_int(ph as f64 * s)), ch);
    } else {
        draw_board(look, panel, bar, pw, ph, ch);
    }
}

fn draw_board(look: &mut SkinLook, panel: Option<&SkinFill>, bar: Option<&SkinFill>, pw: i32, ph: i32, ch: i32) {
    let mut board = Pixels::new(pw, ch + ph);
    match panel {
        Some(SkinFill::Image(p)) => {
            board.paste(&p.pixels.nine(p.insets, pw, ph), 0, ch);
            look.board_color = p.pixels.average(false);
        }
        Some(SkinFill::Color(c)) => {
            board.paste(&Pixels::filled(pw, ph, *c), 0, ch);
            look.board_color = Some(*c);
        }
        None => {}
    }
    match bar.filter(|_| ch > 0) {
        Some(SkinFill::Image(b)) => {
            let strip = b.pixels.nine(b.insets, pw, ch);
            board.over(&strip, 0, 0);
            look.bar_color = strip.average(false);
        }
        Some(SkinFill::Color(c)) => {
            board.paste(&Pixels::filled(pw, ch, *c), 0, 0);
            look.bar_color = Some(*c);
        }
        // no bar background: the keyboard's shows through it in Baidu too
        None => {
            if ch > 0 {
                let Some(SkinFill::Image(p)) = panel else { panic!("a panel picture") };
                board.paste(&p.pixels.nine(p.insets, pw, ch), 0, 0);
            }
            look.bar_color = look.board_color;
        }
    }
    if board.translucent() {
        // laid on its own mean, in place: no second picture of its size
        let mean = board.average(false).unwrap_or(GREY);
        for y in 0..board.height {
            let mut laid = Pixels::filled(pw, 1, mean);
            laid.over(&board.crop(0, y, pw, 1).expect("a row"), 0, 0);
            board.paste(&laid, 0, y);
        }
    }
    look.board = Some(board);
}

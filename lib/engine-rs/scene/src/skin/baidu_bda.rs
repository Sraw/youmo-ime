//! `BaiduBdaSkin.kt`: a Baidu `.bda` skin, the newer engine's: a ZIP of `Info.txt`, pictures `res/<id>.png` and
//! `port/appearanceConfig`, a protobuf ([proto_wire]) of image, text and colour styles by number and panels of keys by
//! name (`KEY_Q`, `KEY_F39_S21`, [baidu_names]) pointing at them. One version, no key positions: the 26-key pinyin
//! panel's styles are read as [baidu] reads a classic board's. Frame animations (GIF, APNG, video) are said, never decoded.

use super::baidu::{lay, same};
use super::baidu_names::{self as names, Kind};
use super::files::SkinFiles;
use super::look::{Reason, SkinError, SkinFill, SkinIcon, SkinKey, SkinLook, SkinNote, SkinSource, Variant};
use super::pixels::PxBox;
use super::proto_wire::{Message, ProtoWire};
use super::{text, theme};
use crate::kt::{OBuild, first_max_by, first_min_by, len16, oget, round_int, trim};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

type R<T> = Result<T, SkinError>;
type M<'w, 'a> = Rc<Message<'w, 'a>>;

const CONFIG: &str = "port/appearanceConfig";
pub const MAX_CONFIG_BYTES: usize = 1024 * 1024;

// AppearanceConfig's fields
const IMAGE_STYLES: i32 = 1;
const TEXT_STYLES: i32 = 2;
const COLOR_STYLES: i32 = 3;
const PANELS: i32 = 4;
const PALETTE: i32 = 5;
const DESIGN_WIDTH: i32 = 6;

// Panel's, Cand's, Key's
const KEYS: i32 = 3;
const CAND: i32 = 4;
const BACK: i32 = 7;
const WHOLE_BACK: i32 = 10;
const CAND_BAR: i32 = 1;
const CELL_FORE: i32 = 4;
const FIRST_CELL_FORE: i32 = 5;
const CAND_KEYS: i32 = 10;
const KEY_BACK: i32 = 1;
const KEY_FORES: i32 = 2;

// ImageAtom's, TextStyle's, ColorPalette's
const INNER_RECT: i32 = 2;
const FONT_NAME: i32 = 2;
const TEXT_SIZE: i32 = 3;
const TEXT_NORMAL: i32 = 4;
const TEXT_HIGHLIGHT: i32 = 5;
const LABEL: i32 = 1;
const BRAND: i32 = 5;
const BACKGROUND: i32 = 6;

// SkinStyle's types; Resource's
const IMAGE: i32 = 0;
const COLOR: i32 = 1;
const TEXT: i32 = 2;
const STATIC: i32 = 0;
const FONT: i32 = 6;
const WEBP: i32 = 8;
const FRAMES: [i32; 4] = [1, 2, 3, 9];

const PINYIN: &str = "py_26";
const EXPAND: &str = "CAND_F9";
const KEY: &str = "key";
const LETTER: &str = "key.letter";
const MIN_ICON: i32 = 4;
const MAX_ID: usize = 128;
const DEFAULT_WIDTH: i32 = 1080;
const MIN_WIDTH: i32 = 100;
const MAX_SIDE: i32 = 4096;
const PANEL_RATIO: f64 = 0.56;
const BAR_RATIO: f64 = 0.11;

/// Whether [names] are a `.bda` skin's.
pub fn accepts(names: &[&str]) -> bool {
    names.iter().any(|n| n.ends_with(CONFIG))
}

fn frame(t: Option<i32>) -> bool {
    t.is_some_and(|t| FRAMES.contains(&t))
}

fn msg<'w, 'a>(m: Option<&M<'w, 'a>>, n: i32) -> R<Option<M<'w, 'a>>> {
    match m {
        Some(m) => m.message(n),
        None => Ok(None),
    }
}

fn int(m: Option<&M>, n: i32) -> R<Option<i32>> {
    match m {
        Some(m) => m.int(n),
        None => Ok(None),
    }
}

pub struct BaiduBdaSkin<'f> {
    f: &'f SkinFiles<'f>,
    root: String,
    name: String,
    author: String,
    preview: Option<Vec<u8>>,
}

impl<'f> BaiduBdaSkin<'f> {
    pub fn new(f: &'f SkinFiles<'f>) -> R<BaiduBdaSkin<'f>> {
        let config = first_min_by(f.names().filter(|n| n.ends_with(CONFIG)), |n| len16(n))
            .ok_or_else(|| SkinError::new(Reason::Unknown))?;
        let root = config.strip_suffix(CONFIG).expect("its end").to_string();
        // key=value lines, under a section or none
        let info = format!("{root}Info.txt");
        let txt = f.text(f.first(&[&info]));
        let mut meta = OBuild::new();
        for line in text::lines(&txt) {
            if let Some(eq) = line.find('=').filter(|e| *e > 0) {
                meta.put_new(trim(&line[..eq]).to_string(), trim(&line[eq + 1..]).to_string());
            }
        }
        let name: String = meta.get("Name").cloned().unwrap_or_default();
        let author: String = meta.get("Author").cloned().unwrap_or_default();
        let (d, p) = (format!("{root}demo.png"), format!("{root}preview.png"));
        let preview = f.first(&[&d, &p]).and_then(|n| f.bytes(n)).map(<[u8]>::to_vec);
        Ok(BaiduBdaSkin { f, root, name, author, preview })
    }
}

impl SkinSource for BaiduBdaSkin<'_> {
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
        vec![Variant::Light]
    }

    fn look(&self, _variant: Variant) -> R<SkinLook> {
        let bytes =
            self.f.bytes(&format!("{}{CONFIG}", self.root)).ok_or_else(|| SkinError::new(Reason::NoKeyboard))?;
        if bytes.len() > MAX_CONFIG_BYTES {
            return Err(SkinError::with(Reason::TooBig, CONFIG));
        }
        let wire = ProtoWire::new(bytes);
        let root = wire.root();
        Reader::new(self, &root)?.look()
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Ref {
    kind: i32,
    key: i32,
}

struct Keyed {
    back: Ref,
    fores: Vec<Ref>,
    action: String,
    kind: Kind,
}

struct Reader<'s, 'f, 'w, 'a> {
    s: &'s BaiduBdaSkin<'f>,
    images: OBuild<i32, M<'w, 'a>>,
    texts: OBuild<i32, M<'w, 'a>>,
    colors: OBuild<i32, M<'w, 'a>>,
    panels: OBuild<String, M<'w, 'a>>,
    palette: Option<M<'w, 'a>>,
    width: i32,
    // a text's size over the app's standard key height, in the skin's pixels
    row_px: f64,
    frames: Cell<bool>,
    text_size: Cell<bool>,
    // whether a picture draws something, by its file: keys sharing one are not scanned each
    drawn: RefCell<OBuild<String, bool>>,
}

fn entries<'w, 'a>(m: &M<'w, 'a>, n: i32) -> R<OBuild<i32, M<'w, 'a>>> {
    let mut out = OBuild::new();
    for f in m.all(n)? {
        let Some(e) = m.message_of(&f)? else { continue };
        let Some(k) = e.int(1)? else { continue };
        if let Some(v) = e.message(2)? {
            out.put(k, v);
        }
    }
    Ok(out)
}

fn reference(m: Option<&M>) -> R<Option<Ref>> {
    let Some(s) = m else { return Ok(None) };
    let Some(key) = s.int(2)? else { return Ok(None) };
    Ok(Some(Ref { kind: s.int(1)?.unwrap_or(IMAGE), key }))
}

fn refs(m: &M, n: i32) -> R<Vec<Ref>> {
    let mut out = Vec::new();
    for x in m.messages(n)? {
        if let Some(r) = reference(Some(&x))? {
            out.push(r);
        }
    }
    Ok(out)
}

impl<'s, 'f, 'w, 'a> Reader<'s, 'f, 'w, 'a> {
    fn new(s: &'s BaiduBdaSkin<'f>, config: &M<'w, 'a>) -> R<Self> {
        let images = entries(config, IMAGE_STYLES)?;
        let texts = entries(config, TEXT_STYLES)?;
        let colors = entries(config, COLOR_STYLES)?;
        let mut panels = OBuild::new();
        for f in config.all(PANELS)? {
            let Some(e) = config.message_of(&f)? else { continue };
            let Some(k) = e.string(1)? else { continue };
            if let Some(v) = e.message(2)? {
                panels.put(k, v);
            }
        }
        let palette = config.message(PALETTE)?;
        let width = config.int(DESIGN_WIDTH)?.filter(|w| (MIN_WIDTH..=MAX_SIDE).contains(w)).unwrap_or(DEFAULT_WIDTH);
        Ok(Reader {
            s,
            images,
            texts,
            colors,
            panels,
            palette,
            width,
            row_px: names::ROW_DP * width as f64 / theme::DP_ACROSS,
            frames: Cell::new(false),
            text_size: Cell::new(false),
            drawn: RefCell::new(OBuild::new()),
        })
    }

    fn f(&self) -> &SkinFiles<'_> {
        self.s.f
    }

    fn look(&self) -> R<SkinLook> {
        let panel = self
            .panels
            .get(PINYIN)
            .or_else(|| self.panels.entries().iter().find(|(k, _)| k.ends_with("_26")).map(|(_, v)| v))
            .ok_or_else(|| SkinError::new(Reason::NoKeyboard))?;
        let mut look = SkinLook::new(self.width);
        let cand = panel.message(CAND)?;
        self.board(&mut look, panel, cand.as_ref())?;
        self.keys(&mut look, panel)?;
        look.candidate = self.text_colors(reference(msg(cand.as_ref(), CELL_FORE)?.as_ref())?)?.0;
        look.first = self.text_colors(reference(msg(cand.as_ref(), FIRST_CELL_FORE)?.as_ref())?)?.0.or(look.candidate);
        if let Some(c) = &cand {
            let mut expand = None;
            for k in c.messages(CAND_KEYS)? {
                if k.string(1)?.as_deref() == Some(EXPAND) {
                    expand = Some(k);
                    break;
                }
            }
            if let Some(k) = msg(expand.as_ref(), 2)? {
                if let Some(i) = self.icon(&refs(&k, KEY_FORES)?)? {
                    look.icon("candidates-expand", &i.normal, i.pressed.as_ref());
                }
            }
        }
        self.palette(&mut look)?;
        self.notes(&mut look)?;
        Ok(look)
    }

    // the keyboard's background, over the bar's too where it is the whole panel's; the bar's at its own height
    fn board(&self, look: &mut SkinLook, panel: &M, cand: Option<&M>) -> R<()> {
        let w = self.width;
        let ph = round_int(w as f64 * PANEL_RATIO);
        let whole = self.face(reference(panel.message(WHOLE_BACK)?.as_ref())?)?.0;
        let bar = self.face(reference(msg(cand, CAND_BAR)?.as_ref())?)?.0;
        let ch = match &bar {
            Some(SkinFill::Image(i)) => round_int(i.pixels.height as f64 * w as f64 / i.pixels.width as f64),
            _ => round_int(w as f64 * BAR_RATIO),
        }
        .clamp(1, MAX_SIDE / 2);
        if matches!(whole, Some(SkinFill::Image(_))) {
            lay(look, whole.as_ref(), None, w, ph + ch, 0);
        } else {
            let back = self.face(reference(panel.message(BACK)?.as_ref())?)?.0.or(whole);
            lay(look, back.as_ref(), bar.as_ref(), w, ph, ch);
        }
        Ok(())
    }

    fn keys(&self, look: &mut SkinLook, panel: &M) -> R<()> {
        // one key an action, as a classic board's section is: the rest the same key again
        let mut keys: Vec<Keyed> = Vec::new();
        for e in panel.messages(KEYS)? {
            if let Some(k) = self.keyed(&e)? {
                if !keys.iter().any(|x| x.action == k.action) {
                    keys.push(k);
                }
            }
        }
        for k in &keys {
            if let Some(name) = names::icon(&k.action) {
                if oget(&look.icons, name).is_none() {
                    if let Some(i) = self.icon(&k.fores)? {
                        look.icon(name, &i.normal, i.pressed.as_ref());
                    }
                }
            }
        }
        for k in keys.iter().filter(|k| k.kind == Kind::Letter) {
            if k.fores.iter().all(|r| r.kind != TEXT) && self.icon(&k.fores)?.is_some() {
                look.notes.add(SkinNote::LetterImages);
                break;
            }
        }
        let mut function: Option<(Ref, SkinKey)> = None;
        for kind in Kind::ALL {
            let list: Vec<&Keyed> = keys.iter().filter(|k| k.kind == kind).collect();
            if list.is_empty() {
                continue;
            }
            let mut counts: Vec<(Ref, usize)> = Vec::new();
            for k in &list {
                match counts.iter_mut().find(|(b, _)| *b == k.back) {
                    Some((_, n)) => *n += 1,
                    None => counts.push((k.back, 1)),
                }
            }
            let back = first_max_by(counts.iter(), |(_, n)| *n).expect("a key").0;
            let k = *list.iter().find(|k| k.back == back).expect("a key");
            let sized: Vec<&Keyed> = if kind == Kind::Letter { list.clone() } else { vec![k] };
            let key = self.key(k, kind, &sized)?;
            if kind == Kind::Function {
                function = Some((back, key.clone()));
            }
            // backspace, shift and the marks as the function keys: one style for them all
            if kind.function() && function.as_ref().is_some_and(|(b, f)| *b == back && same(f, &key)) {
                continue;
            }
            look.put_key(kind.selector(), key.clone());
            if kind == Kind::Letter && key.scale.is_some() {
                look.put_key(LETTER, key);
            }
        }
        let base = look.key(KEY).cloned().ok_or_else(|| SkinError::new(Reason::NoKeyboard))?;
        if look.key(LETTER).is_some() {
            let mut k = SkinKey::new(base.fill, base.pressed, base.color, base.pressed_color, false);
            k.mark_color = base.mark_color;
            k.pressed_mark_color = base.pressed_mark_color;
            look.put_key(KEY, k);
        }
        Ok(())
    }

    // a panel's key of a kind styled; none for a state's or a variant's look, not the theme's
    fn keyed(&self, e: &M) -> R<Option<Keyed>> {
        let Some(name) =
            names::key(&e.string(1)?.unwrap_or_default()).filter(|k| k.state.is_none() && k.variant.is_none())
        else {
            return Ok(None);
        };
        let Some(key) = e.message(2)? else { return Ok(None) };
        let Some(kind) = names::kind(&name.action) else { return Ok(None) };
        let Some(back) = reference(key.message(KEY_BACK)?.as_ref())? else { return Ok(None) };
        Ok(Some(Keyed { back, fores: refs(&key, KEY_FORES)?, action: name.action, kind }))
    }

    fn key(&self, k: &Keyed, kind: Kind, sized: &[&Keyed]) -> R<SkinKey> {
        let (nm, hl) = self.face(Some(k.back))?;
        let txt: Vec<Ref> = k.fores.iter().copied().filter(|r| r.kind == TEXT).collect();
        let (color, pressed_color) = self.text_colors(txt.first().copied())?;
        let (mark, pressed_mark) = self.text_colors(txt.get(1).copied())?;
        let mut ratios = Vec::new();
        for s in sized {
            if let Some(r) = s.fores.iter().find(|r| r.kind == TEXT) {
                if let Some(v) = self.size(*r)? {
                    ratios.push(v);
                }
            }
        }
        let scale = names::scale(&ratios);
        if scale.is_some_and(|s| s.noted) {
            self.text_size.set(true);
        }
        let color = match color {
            Some(c) => Some(c),
            None => int(self.palette.as_ref(), LABEL)?.filter(|_| kind == Kind::Letter),
        };
        let mut key = SkinKey::new(nm, hl, color, pressed_color, kind != Kind::Letter);
        key.mark_color = mark;
        key.pressed_mark_color = pressed_mark;
        key.scale = scale.and_then(|s| s.percent);
        Ok(key)
    }

    fn size(&self, r: Ref) -> R<Option<f64>> {
        Ok(int(self.texts.get(&r.key), TEXT_SIZE)?
            .filter(|s| (1..=MAX_SIDE).contains(s))
            .map(|s| s as f64 / self.row_px))
    }

    // a back style's face and pressed face: a picture (its inner rect stretched) or a colour
    fn face(&self, r: Option<Ref>) -> R<(Option<SkinFill>, Option<SkinFill>)> {
        match r.map(|r| r.kind) {
            Some(IMAGE) => {
                let s = self.images.get(&r.expect("a ref").key);
                let nm = self.atom(msg(s, 1)?.as_ref())?;
                Ok((nm, self.atom(msg(s, 2)?.as_ref())?))
            }
            Some(COLOR) => {
                let s = self.colors.get(&r.expect("a ref").key);
                let nm = int(s, 1)?.map(SkinFill::Color);
                Ok((nm, int(s, 2)?.map(SkinFill::Color)))
            }
            _ => Ok((None, None)),
        }
    }

    fn text_colors(&self, r: Option<Ref>) -> R<(Option<i32>, Option<i32>)> {
        let Some(t) = r.filter(|r| r.kind == TEXT).and_then(|r| self.texts.get(&r.key)) else {
            return Ok((None, None));
        };
        Ok((t.int(TEXT_NORMAL)?, t.int(TEXT_HIGHLIGHT)?))
    }

    // an image atom's picture, a still one only (an animated one said, not decoded)
    fn atom(&self, a: Option<&M>) -> R<Option<SkinFill>> {
        let Some(p) = self.f().face(self.file(a)?.as_deref()) else { return Ok(None) };
        let insets = match msg(a, INNER_RECT)? {
            Some(r) => inner(&r, p.width, p.height)?,
            None => None,
        };
        Ok(Some(SkinFill::image(p, insets)))
    }

    // an image atom's file, a still one's only
    fn file(&self, a: Option<&M>) -> R<Option<String>> {
        let Some(res) = msg(a, 1)? else { return Ok(None) };
        let t = res.int(1)?.unwrap_or(STATIC);
        if frame(Some(t)) {
            self.frames.set(true);
        }
        if t != STATIC && t != WEBP {
            return Ok(None);
        }
        let Some(id) = res.string(2)?.filter(|i| !i.is_empty() && len16(i) <= MAX_ID) else { return Ok(None) };
        let r = &self.s.root;
        let c = [format!("{r}res/{id}.png"), format!("{r}res/{id}.webp"), format!("{r}res/{id}")];
        let at = self.f().first(&[&c[0], &c[1], &c[2]]).map(str::to_string);
        if at.is_none() {
            self.f().missing();
        }
        Ok(at)
    }

    // the first image fore that draws something (a 1×1 or empty one holds a place), at rest and pressed
    fn icon(&self, fores: &[Ref]) -> R<Option<SkinIcon>> {
        for r in fores.iter().filter(|r| r.kind == IMAGE) {
            let s = self.images.get(&r.key);
            let Some(name) = self.file(msg(s, 1)?.as_ref())? else { continue };
            let known = self.drawn.borrow().get(&name).copied();
            let drawn = known.unwrap_or_else(|| {
                let d = self
                    .f()
                    .pixels(Some(&name))
                    .is_some_and(|p| p.width.max(p.height) >= MIN_ICON && p.opaque_bounds().is_some());
                self.drawn.borrow_mut().put_new(name.clone(), d);
                d
            });
            if !drawn {
                continue;
            }
            let Some(p) = self.f().pixels(Some(&name)) else { continue };
            let pressed = match self.atom(msg(s, 2)?.as_ref())? {
                Some(SkinFill::Image(i)) => Some((*i.pixels).clone()),
                _ => None,
            };
            return Ok(Some(SkinIcon { normal: (*p).clone(), pressed }));
        }
        Ok(None)
    }

    // the system palette's colours first where the skin has them
    fn palette(&self, look: &mut SkinLook) -> R<()> {
        let Some(p) = &self.palette else { return Ok(()) };
        if let Some(c) = p.int(LABEL)? {
            look.candidate = Some(c);
        }
        if let Some(c) = p.int(BRAND)? {
            look.first = Some(c);
        }
        if look.board.is_none() {
            if let Some(c) = p.int(BACKGROUND)? {
                look.board_color = Some(c);
            }
        }
        Ok(())
    }

    fn notes(&self, look: &mut SkinLook) -> R<()> {
        for (_, t) in self.texts.entries() {
            if !t.string(FONT_NAME)?.unwrap_or_default().is_empty() || int(t.message(1)?.as_ref(), 1)? == Some(FONT) {
                look.notes.add(SkinNote::Font);
            }
            if frame(int(t.message(1)?.as_ref(), 1)?) {
                self.frames.set(true);
            }
        }
        for (_, s) in self.images.entries() {
            for n in 1..=2 {
                if frame(int(msg(s.message(n)?.as_ref(), 1)?.as_ref(), 1)?) {
                    self.frames.set(true);
                }
            }
        }
        if self.frames.get() {
            look.notes.add(SkinNote::FrameAnimation);
        }
        if self.f().bytes(&format!("{}port/animationConfig", self.s.root)).is_some_and(|b| !b.is_empty()) {
            look.notes.add(SkinNote::Animation);
        }
        if self.text_size.get() {
            look.notes.add(SkinNote::TextSize);
        }
        look.notes.add(SkinNote::Panels);
        look.notes.add(SkinNote::NoDark);
        if self.f().image_failed() {
            look.notes.add(SkinNote::Images);
        }
        Ok(())
    }
}

// a stretch area as the insets around it
fn inner(rect: &M, w: i32, h: i32) -> R<Option<PxBox>> {
    let Some(size) = rect.message(2)? else { return Ok(None) };
    let at = rect.message(1)?;
    let x = int(at.as_ref(), 1)?.unwrap_or(0).clamp(0, w);
    let y = int(at.as_ref(), 2)?.unwrap_or(0).clamp(0, h);
    let Some(rw) = size.int(1)?.map(|v| v.clamp(0, w)) else { return Ok(None) };
    let Some(rh) = size.int(2)?.map(|v| v.clamp(0, h)) else { return Ok(None) };
    Ok(Some(PxBox { left: x, top: y, right: 0.max(w - x - rw), bottom: 0.max(h - y - rh) }))
}

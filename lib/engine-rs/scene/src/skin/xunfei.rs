//! `XunfeiSkin.kt`: an iFlytek (讯飞) shop skin (`.it`, a plain ZIP), as five real ones from the shop show it:
//! `theme_info.ini` (name, author, `PREVIEW`), at the top or in the one folder all is in, and per screen size a folder
//! named by its short side holding `layout/style.ini` (styles by name: an image section's name, `TEXT_COLOR`,
//! `BG_COLOR`), `layout/image.ini` (`[Image_*]`: a file of `res/` and its stretchable band, `X_DIVS`, `Y_DIVS`) and
//! `res/`. Read: the one folder of the largest size not past 1080 (else the smallest) that has both files, since a
//! skin's other sizes override only some images and lean on it for the rest. One version; keys' places and icons
//! (`layout/layout_*`, templates of percentages) are not read, only noted. The app's own skins (`info.ini`, numbered
//! styles) are another format, not taken.

use super::files::SkinFiles;
use super::look::{ImageFill, Reason, SkinError, SkinFill, SkinKey, SkinLook, SkinNote, SkinSource, Variant};
use super::pixels::PxBox;
use super::text::{self, Ini, sec, val};
use super::{patch, theme};
use crate::kt::{OMap, oget, round_int, trim};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

type R<T> = Result<T, SkinError>;

const INFO: &str = "theme_info.ini";
const STYLE: &str = "layout/style.ini";
const IMAGE: &str = "layout/image.ini";
const MAX_SIZE: i32 = 1080;
const MIN_WIDTH: i32 = 240;
const MAX_WIDTH: i32 = 4096;
const MAX_SECTIONS: usize = 5000;
// the shop's whole backgrounds are about 0.78 as high as wide
const BOARD_RATIO: f64 = 0.78;
// the bar is drawn at most 0.115 as high as a board at most 4096 wide
const MAX_BAR_HEIGHT: i32 = 480;
const MIN_CONTRAST: f64 = 3.0;
const ANIMATIONS: [SkinNote; 3] = [SkinNote::FrameAnimation, SkinNote::KeyboardAnimation, SkinNote::Animation];
const LUM_OFFSET: f64 = 0.05;

fn contrast(a: i32, b: i32) -> f64 {
    let (la, lb) = (theme::lum(a), theme::lum(b));
    (la.max(lb) + LUM_OFFSET) / (la.min(lb) + LUM_OFFSET)
}

fn capped(mut ini: Ini) -> Ini {
    ini.truncate(MAX_SECTIONS);
    ini
}

// "" or "<folder>/": where theme_info.ini is, at the top or in the one folder all is in
fn root_of(names: &HashSet<&str>) -> Option<String> {
    if names.contains(INFO) {
        return Some(String::new());
    }
    let tops: HashSet<&str> = names.iter().map(|n| n.split_once('/').map_or("", |(t, _)| t)).collect();
    let top = if tops.len() == 1 { tops.into_iter().next().filter(|t| !t.is_empty())? } else { return None };
    names.contains(format!("{top}/{INFO}").as_str()).then(|| format!("{top}/"))
}

// Regex("([1-9]\\d{0,4})/layout/style\\.ini") matched whole: the size
fn size_of(rest: &str) -> Option<&str> {
    let d = rest.strip_suffix("/layout/style.ini")?;
    let ok = (1..=5).contains(&d.len()) && d.bytes().all(|c| c.is_ascii_digit()) && !d.starts_with('0');
    ok.then_some(d)
}

// the size folders beside theme_info.ini with both a style.ini and an image.ini
fn sizes_of(names: &HashSet<&str>, all: &[&str], root: &str) -> Vec<i32> {
    all.iter()
        .filter_map(|n| n.strip_prefix(root))
        .filter_map(size_of)
        .filter(|d| names.contains(format!("{root}{d}/{IMAGE}").as_str()))
        .map(|d| d.parse().expect("digits"))
        .collect()
}

/// Whether [names] are an iFlytek shop skin's.
pub fn accepts(names: &[&str]) -> bool {
    let set: HashSet<&str> = names.iter().copied().collect();
    root_of(&set).is_some_and(|r| !sizes_of(&set, names, &r).is_empty())
}

pub struct XunfeiSkin<'f> {
    f: &'f SkinFiles<'f>,
    root: String,
    dir: String,
    width: i32,
    style: Ini,
    image: Ini,
    pictures: RefCell<OMap<String, Option<Rc<ImageFill>>>>,
    missing: Cell<bool>,
    name: String,
    author: String,
    preview: Option<Vec<u8>>,
}

impl<'f> XunfeiSkin<'f> {
    pub fn new(f: &'f SkinFiles<'f>) -> R<XunfeiSkin<'f>> {
        let all: Vec<&str> = f.names().collect();
        let set: HashSet<&str> = all.iter().copied().collect();
        let root = root_of(&set).ok_or_else(|| SkinError::new(Reason::NoKeyboard))?;
        let sizes = sizes_of(&set, &all, &root);
        let size = sizes
            .iter()
            .copied()
            .filter(|s| *s <= MAX_SIZE)
            .max()
            .or_else(|| sizes.iter().copied().min())
            .ok_or_else(|| SkinError::new(Reason::NoKeyboard))?;
        let dir = format!("{root}{size}/");
        let style = capped(f.ini(Some(&format!("{dir}{STYLE}"))));
        let image = capped(f.ini(Some(&format!("{dir}{IMAGE}"))));
        let info_ini = f.ini(Some(&format!("{root}{INFO}")));
        let info = |k: &str| text::get(&info_ini, "THEME_INFO", k);
        let mut skin = XunfeiSkin {
            f,
            root: root.clone(),
            dir,
            width: size.clamp(MIN_WIDTH, MAX_WIDTH),
            style,
            image,
            pictures: RefCell::new(Vec::new()),
            missing: Cell::new(false),
            name: info("NAME").unwrap_or_default().to_string(),
            author: info("AUTHOR").unwrap_or_default().to_string(),
            preview: None,
        };
        let src = info("PREVIEW").and_then(|p| text::get(&skin.image, trim(p), "SRC")).map(str::to_string);
        skin.preview = skin.file(src.as_deref()).and_then(|n| f.bytes(&n)).map(<[u8]>::to_vec);
        Ok(skin)
    }

    fn file(&self, src: Option<&str>) -> Option<String> {
        let s = trim(src?);
        if s.is_empty() {
            return None;
        }
        let n = format!("{}res/{s}", self.dir);
        self.f.contains(&n).then_some(n)
    }

    // an image section, once however many styles name it (one file written for them all)
    fn picture(&self, section: &str) -> Option<Rc<ImageFill>> {
        if let Some(p) = oget(&self.pictures.borrow(), section) {
            return p.clone();
        }
        let got = sec(&self.image, section).and_then(|s| {
            let Some(px) = self.f.pixels(self.file(val(s, "SRC")).as_deref()) else {
                self.missing.set(true);
                return None;
            };
            let x = band(val(s, "X_DIVS"), px.width);
            let y = band(val(s, "Y_DIVS"), px.height);
            let insets = (x.is_some() || y.is_some()).then(|| PxBox {
                left: x.map_or(0, |b| b.0),
                top: y.map_or(0, |b| b.0),
                right: x.map_or(0, |b| b.1),
                bottom: y.map_or(0, |b| b.1),
            });
            Some(Rc::new(ImageFill { pixels: px, insets }))
        });
        self.pictures.borrow_mut().push((section.to_string(), got.clone()));
        got
    }

    // a style's image where it reads, else its colour
    fn fill(&self, name: &str) -> Option<SkinFill> {
        let s = sec(&self.style, name)?;
        if let Some(p) =
            val(s, "IMAGE").map(|i| trim(i.split(',').next().unwrap_or_default())).and_then(|i| self.picture(i))
        {
            return Some(SkinFill::Image(p));
        }
        text::color(val(s, "BG_COLOR")).map(SkinFill::Color)
    }

    fn text(&self, name: &str) -> Option<i32> {
        text::color(text::get(&self.style, name, "TEXT_COLOR"))
    }

    // the keyboard's picture, one under the skin's width stretched to it: a strip as the skin stretches it, else in proportion
    fn board(&self) -> Option<SkinFill> {
        let fill = self.fill("Style_Py_9").or_else(|| self.picture("Image_Layout_Bg").map(SkinFill::Image));
        let w = self.width.min(MAX_SIZE);
        let Some(SkinFill::Image(img)) = &fill else { return fill };
        let px = &img.pixels;
        if px.width >= w {
            return fill;
        }
        let strip = px.width * 2 < w || px.height > px.width;
        let h = if strip {
            round_int(w as f64 * BOARD_RATIO)
        } else {
            round_int(px.height as f64 * w as f64 / px.width as f64)
        };
        let short = shortened(img, h);
        Some(SkinFill::image(Rc::new(short.pixels.nine(short.insets, w, h)), None))
    }

    // the keyboards' animation.ini: frames, the keyboard's coming in, or other key animation
    fn animations(&self, look: &mut SkinLook) {
        let layout = format!("{}layout/", self.root);
        for n in self.f.names() {
            if !n.starts_with(&layout) || !n.ends_with("/animation.ini") {
                continue;
            }
            if ANIMATIONS.iter().all(|a| look.notes.has(*a)) {
                return;
            }
            for (section, keys) in &self.f.ini(Some(n)) {
                look.notes.add(if val(keys, "ANIM_IMAGE").is_some() {
                    SkinNote::FrameAnimation
                } else if section.starts_with("Anim_Keyboard") {
                    SkinNote::KeyboardAnimation
                } else {
                    SkinNote::Animation
                });
            }
        }
    }
}

// 'a,b', the stretchable pixels of [size]: as insets before and after it
fn band(value: Option<&str>, size: i32) -> Option<(i32, i32)> {
    text::ints(value, 2).filter(|b| 0 <= b[0] && b[0] < b[1] && b[1] <= size).map(|b| (b[0], size - b[1]))
}

// made [max_h] high first where taller: a stretch across makes a row of the new width for every row of the old
fn shortened(img: &Rc<ImageFill>, max_h: i32) -> Rc<ImageFill> {
    let px = &img.pixels;
    if px.height <= max_h {
        return img.clone();
    }
    let k = max_h as f64 / px.height as f64;
    let insets = img.insets.map(|i| PxBox {
        left: i.left,
        top: round_int(i.top as f64 * k),
        right: i.right,
        bottom: round_int(i.bottom as f64 * k),
    });
    Rc::new(ImageFill { pixels: Rc::new(px.resized(px.width, max_h)), insets })
}

impl SkinSource for XunfeiSkin<'_> {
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
        let mut look = SkinLook::new(self.width);
        let bar = self.fill("Style_Cand_Default");
        let bar = match &bar {
            Some(SkinFill::Image(i)) => Some(SkinFill::Image(shortened(i, MAX_BAR_HEIGHT))),
            _ => bar,
        };
        let board = self.board();
        patch::board(&mut look, board.as_ref(), bar.as_ref());
        let letter = SkinKey::new(
            self.fill("Style_Keyboard_Key_2"),
            self.fill("Style_Keyboard_Key_2_Press"),
            self.text("Style_Keyboard_Key_Fore_2"),
            self.text("Style_Keyboard_Key_Fore_2_Press"),
            false,
        );
        look.put_key("key", letter.clone());
        let function = SkinKey::new(
            self.fill("Style_Keyboard_Key_1").or_else(|| letter.fill.clone()),
            self.fill("Style_Keyboard_Key_1_Press").or_else(|| letter.pressed.clone()),
            self.text("Style_Keyboard_Key_Fore_1").or(letter.color),
            self.text("Style_Keyboard_Key_Fore_1_Press").or(letter.pressed_color),
            true,
        );
        let same = patch::same(function.fill.as_ref(), letter.fill.as_ref())
            && patch::same(function.pressed.as_ref(), letter.pressed.as_ref())
            && function.color == letter.color
            && function.pressed_color == letter.pressed_color;
        if !same {
            look.put_key("key.function", function);
        }
        look.candidate = self.text("Style_Cand_Word_1");
        look.first = self.text("Style_Cand_Word_1_Focused");
        // its own background is not carried over: on the bar's instead, only where it still reads
        let bar_color = look.bar_color;
        look.preedit = self
            .text("Style_Composing_Key_Fixed")
            .filter(|c| bar_color.is_none_or(|b| contrast(*c, b) >= MIN_CONTRAST));
        look.hint_fill = self.fill("Style_Balloon_Amplify");
        look.hint_text = self.text("Style_Balloon_Amplify");
        look.notes.add(SkinNote::Layout);
        look.notes.add(SkinNote::KeyIcons);
        self.animations(&mut look);
        look.notes.add(SkinNote::NoDark);
        if self.missing.get() || self.f.image_failed() {
            look.notes.add(SkinNote::Images);
        }
        Ok(look)
    }
}

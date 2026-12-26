//! `SogouSkin.kt`: a Sogou phone skin (`.ssf`, a plain ZIP): `phoneTheme.ini` (name, author), `time.ini` (periods of the
//! day, each a folder), `<width>/[<period>/]phoneSkin.ini` (the background under bar and keys, the bar's, key faces by
//! class, single keys `Key_<X>`, text colours `TextStyle_*`), an image section's `NORMAL=file.png,left,right,top,bottom`
//! and `default/` (sounds, fonts). Where the keys are is `<width>/port/26.ini` and `9.ini` ([boards]). The day's period
//! (the one holding noon) is the light version, the night's (midnight) the dark.

use super::files::SkinFiles;
use super::look::{
    Reason, SkinAction, SkinBoard, SkinError, SkinFill, SkinIcon, SkinKey, SkinKeyBox, SkinLook, SkinNote, SkinSource,
    Variant, lowercase_char,
};
use super::pixels::{Pixels, PxBox};
use super::text::{self, Ini, sec, to_double, to_int, val};
use super::theme::contrast;
use super::{patch, sogou_diy, sound};
use crate::kt::{OMap, first_max_by, round_int, trim};
use crate::scene_text::cmp16;
use crate::theme::sound_key::SoundKey;
use std::collections::HashSet;
use std::rc::Rc;

type R<T> = Result<T, SkinError>;

const ICONS: [(&str, &[&str]); 5] = [
    ("backspace", &["Key_Backspace_Qwerty", "Key_Backspace"]),
    ("enter", &["Key_Enter_Qwerty", "Key_Enter"]),
    ("language", &["Key_SwitchToEN_Qwerty", "Key_SwitchToEN"]),
    ("number-pad", &["Key_Symbols_Qwerty", "Key_Digits"]),
    ("emoji", &["Key_Emotion"]),
];
const SHIFT_OWNERS: [&str; 2] = ["Key_Shift_Qwerty", "Key_Shift"];
const SHIFT_ICONS: [&str; 3] = ["shift", "shift-once", "shift-locked"];
const FONT_FOLDERS: [&str; 3] = ["res_typeface", "fonts", "default"];
const SYSTEM_FONTS: [&str; 4] = ["roboto", "droidsans", "notosans", "arial"];
// half of the limits' MAX_FONT_BYTES: a keyboard's font, not the CJK fallback some Sogou skins copy in
const SOGOU_FONT_BYTES: usize = 8 * 1024 * 1024;
const BAND: usize = 4;
const BAND_MODES: usize = 6;
const CLEAR: SkinFill = SkinFill::Color(0);
const NOON: i32 = 12;
// a period's spans read: more than a day has hours says nothing new
const HOURS: usize = 24;
const BAR_RATIO: f64 = 0.115;
const GREY: i32 = 0xFFD1D4DBu32 as i32;
const MIN_WIDTH: i32 = 240;
const MAX_WIDTH: i32 = 4096;
const DEFAULT_WIDTH: i32 = 1080;
const MAX_INSET_DP: i32 = 24;
const SOUND_EXTENSIONS: [&str; 5] = ["", ".wav", ".ogg", ".mp3", ".aiff"];
const SOUNDS: [(SoundKey, &[&str]); 4] = [
    (SoundKey::Letter, &["Key"]),
    (SoundKey::Space, &["Key_Space"]),
    (SoundKey::Enter, &["Key_Enter_Qwerty", "Key_Enter"]),
    (SoundKey::Backspace, &["Key_Backspace_Qwerty", "Key_Backspace"]),
];

// the nine keys with a face of their own, by the app's id: they may differ from the 26 keys' of the same role
const NINE_KEYS: [(&str, &str); 16] = [
    ("nine/backspace", "Key_Backspace"),
    ("nine/enter", "Key_Enter"),
    ("nine/lang", "Key_SwitchToEN"),
    ("nine/symbols", "Key_SymbolTable"),
    ("nine/numbers", "Key_Digits"),
    ("nine/reset", "Key_Clear_Input"),
    ("nine/0", "Key_Edits"),
    ("nine/1", "Key_PunctPY"),
    ("nine/2", "Key_ABC"),
    ("nine/3", "Key_DEF"),
    ("nine/4", "Key_GHI"),
    ("nine/5", "Key_JKL"),
    ("nine/6", "Key_MNO"),
    ("nine/7", "Key_PQRS"),
    ("nine/8", "Key_TUV"),
    ("nine/9", "Key_WXYZ"),
];
// a wallpaper's keys, none drawn, but a shade on the one pressed: light under dark letters
const PALE: i32 = 0xFFFFFF;
const DARK: i32 = 0;
const PRESSED_ALPHA: i32 = 0x59;

/// Whether [names] are a Sogou phone skin's, or QQ 输入法's (`.qisx`): the same without `phoneTheme.ini`.
pub fn accepts(names: &[&str]) -> bool {
    (names.contains(&"phoneTheme.ini") || names.iter().any(|n| skin_at(n).is_some())) && !sogou_diy::accepts(names)
}

/// The keyboard's preview the skin's settings (`phoneTheme.ini`) name, else a picture named one.
pub fn preview(f: &SkinFiles, theme: &Ini) -> Option<Vec<u8>> {
    let square = text::get(theme, "General", "preview_square").map(trim).filter(|s| !s.is_empty() && f.contains(s));
    let mut names: Vec<&str> = f.names().collect();
    names.sort_by(|a, b| cmp16(a, b));
    square.or_else(|| names.into_iter().find(|n| preview_name(n))).and_then(|n| f.bytes(n)).map(<[u8]>::to_vec)
}

/// The width a folder's name says, where it may be one.
pub fn width(folder: &str) -> i32 {
    to_int(folder).filter(|w| (MIN_WIDTH..=MAX_WIDTH).contains(w)).unwrap_or(DEFAULT_WIDTH)
}

/// The gap round [key]'s face, in dp: Sogou's keys fill their cell, the gap between them the face's transparent margin,
/// cut off as it is written, so half of it on each side.
pub fn inset(look: &SkinLook, key: &SkinKey) -> Option<(i32, i32)> {
    let Some(SkinFill::Image(i)) = &key.fill else { return None };
    let b = i.pixels.opaque_bounds()?;
    let scale = look.width as f64 / super::theme::DP_ACROSS;
    let dp = |v: i32| round_int(v as f64 / 2.0 / scale).clamp(0, MAX_INSET_DP);
    Some((dp(b.top + i.pixels.height - b.bottom), dp(b.left + i.pixels.width - b.right)))
}

fn pixels_of(fill: &SkinFill) -> &Rc<Pixels> {
    match fill {
        SkinFill::Image(i) => &i.pixels,
        SkinFill::Color(_) => unreachable!("an image read"),
    }
}

fn nine_of(fill: &SkinFill, w: i32, h: i32) -> Pixels {
    match fill {
        SkinFill::Image(i) => i.pixels.nine(i.insets, w, h),
        SkinFill::Color(_) => unreachable!("an image read"),
    }
}

// the bar's height to the keyboard's width: its picture's to the skin's, never past the width itself
fn bar_ratio(bar: Option<&SkinFill>, look: &SkinLook) -> f64 {
    bar.map_or(BAR_RATIO, |b| (pixels_of(b).height as f64 / look.width as f64).min(1.0))
}

fn bar_height(bar: Option<&SkinFill>, width: i32, look: &SkinLook) -> i32 {
    1.max(round_int(width as f64 * bar_ratio(bar, look)))
}

/// [picture] under the bar and the keys, the [bar]'s own laid over its top; both images.
pub fn under(look: &mut SkinLook, picture: &SkinFill, bar: Option<&SkinFill>) {
    let mut board = (**pixels_of(picture)).clone();
    look.board_color = board.average(false);
    let h = bar_height(bar, board.width, look).min(board.height);
    if let Some(b) = bar {
        board.over(&nine_of(b, board.width, h), 0, 0);
        look.bar_color = board.crop(0, 0, board.width, h).and_then(|c| c.average(false));
    }
    look.board = Some(board);
}

fn leaf(n: &str) -> &str {
    n.rsplit('/').next().unwrap_or(n)
}

// `.` of a regex: no line terminator
fn dot(c: char) -> bool {
    !matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

// Regex("(\\d+)/(?:[^/]+/)?phoneSkin\\.ini") matched whole: the width
fn skin_at(n: &str) -> Option<&str> {
    let rest = n.strip_suffix("phoneSkin.ini")?;
    let (w, mid) = rest.split_once('/')?;
    let ok_mid = mid.is_empty() || (mid.ends_with('/') && mid.len() > 1 && !mid[..mid.len() - 1].contains('/'));
    (!w.is_empty() && w.bytes().all(|c| c.is_ascii_digit()) && ok_mid).then_some(w)
}

// Regex("([^/]+)/phoneSkin\\.ini") matched whole
fn period(n: &str) -> Option<&str> {
    let p = n.strip_suffix("/phoneSkin.ini")?;
    (!p.is_empty() && !p.contains('/')).then_some(p)
}

// Regex("preview[^/]*\\.(png|jpe?g)$", IGNORE_CASE) found
fn preview_name(n: &str) -> bool {
    let l = n.to_ascii_lowercase();
    let ext = [".png", ".jpg", ".jpeg"].iter().find(|e| l.ends_with(*e)).map(|e| e.len());
    let Some(ext) = ext else { return false };
    let stem_end = l.len() - ext;
    l.match_indices("preview").any(|(i, _)| i + 7 <= stem_end && !l[i + 7..stem_end].contains('/'))
}

// Regex(".+\\.(png|webp|jpe?g)", IGNORE_CASE) matched whole
fn image_name(n: &str) -> bool {
    if !n.chars().all(dot) {
        return false;
    }
    let l = n.to_ascii_lowercase();
    [".png", ".webp", ".jpg", ".jpeg"].iter().any(|e| l.len() > e.len() && l.ends_with(e))
}

// `Key_` and one capital letter, then [tail] (the rest); the letter
fn key_letter(s: &str, tail: impl Fn(&str) -> bool) -> Option<char> {
    let rest = s.strip_prefix("Key_")?;
    let c = rest.chars().next().filter(char::is_ascii_uppercase)?;
    tail(&rest[1..]).then_some(c)
}

// Regex("Key_([A-Z])(?:_PY)?")
fn single(s: &str) -> Option<char> {
    key_letter(s, |t| t.is_empty() || t == "_PY")
}

// `(_.+)?`
fn suffix(t: &str) -> bool {
    t.is_empty() || t.strip_prefix('_').is_some_and(|r| !r.is_empty() && r.chars().all(dot))
}

// Regex("Key_([A-Z])(_.+)?"): Key_G, and as real skins name them, Key_G_L, Key_G_Land_Left
fn letter(s: &str) -> Option<char> {
    key_letter(s, suffix)
}

// Regex("Key_(ABC|DEF|GHI|JKL|MNO|PQRS|TUV|WXYZ)(_.+)?")
fn nine_letters(s: &str) -> bool {
    s.strip_prefix("Key_").is_some_and(|r| {
        ["ABC", "DEF", "GHI", "JKL", "MNO", "PQRS", "TUV", "WXYZ"].iter().any(|g| r.strip_prefix(g).is_some_and(suffix))
    })
}

fn is_font(name: &str) -> bool {
    let l = name.to_lowercase();
    l.ends_with(".ttf") || l.ends_with(".otf")
}

// a font the phone has anyway, which a skin names or carries a copy of
fn system_font(name: &str) -> bool {
    let n = leaf(name).to_lowercase();
    SYSTEM_FONTS.iter().any(|s| n.starts_with(s))
}

fn transparent(name: &str) -> bool {
    name.eq_ignore_ascii_case("transparent.png")
}

fn split_trim(v: Option<&str>, by: &[char]) -> Vec<String> {
    v.unwrap_or_default().split(by).map(|s| trim(s).to_string()).collect()
}

// a kind of key: its selector, the face sections that style it, the keys that name theirs, its text colours
type KeyKind<'a> = (&'a str, &'a [&'a str], &'a [&'a str], (Option<i32>, Option<i32>));

pub struct SogouSkin<'f> {
    f: &'f SkinFiles<'f>,
    res: String,
    roots: OMap<Variant, String>,
    periods: usize,
    name: String,
    author: String,
    preview: Option<Vec<u8>>,
}

impl<'f> SogouSkin<'f> {
    pub fn new(f: &'f SkinFiles<'f>) -> R<SogouSkin<'f>> {
        let mut sizes: Vec<&str> = Vec::new();
        for s in f.names().filter_map(skin_at) {
            if !sizes.contains(&s) {
                sizes.push(s);
            }
        }
        if sizes.is_empty() {
            return Err(SkinError::new(Reason::NoKeyboard));
        }
        let time = f.ini(Some("time.ini"));
        let supported: Vec<String> = split_trim(text::get(&time, "General", "SUPPORT_SCREEN"), &[',', ';', ' '])
            .into_iter()
            .filter(|s| sizes.contains(&s.as_str()))
            .collect();
        let pool: Vec<String> =
            if supported.is_empty() { sizes.iter().map(|s| s.to_string()).collect() } else { supported };
        let res = first_max_by(pool.iter(), |s| to_int(s).unwrap_or(0)).expect("a width").clone();
        let prefix = format!("{res}/");
        let mut folders: Vec<&str> = Vec::new();
        for p in f.names().filter_map(|n| n.strip_prefix(&prefix)).filter_map(period) {
            if !folders.contains(&p) {
                folders.push(p);
            }
        }
        folders.sort_by(|a, b| cmp16(a, b));
        let mut roots = Vec::new();
        let mut periods = 0;
        if folders.is_empty() {
            roots.push((Variant::Light, prefix.clone()));
        } else {
            let mut unlisted: HashSet<&str> = folders.iter().copied().collect();
            let listed: Vec<String> = split_trim(text::get(&time, &res, "STATUS_LIST"), &[','])
                .into_iter()
                .filter(|s| unlisted.remove(s.as_str()))
                .collect();
            let order: Vec<String> =
                if listed.is_empty() { folders.iter().map(|s| s.to_string()).collect() } else { listed };
            periods = order.len();
            let hours = |key: &str, period: &str| -> Vec<i32> {
                let all = text::get(&time, period, key).unwrap_or_default().split(',');
                all.filter_map(|s| to_int(trim(s))).take(HOURS).collect()
            };
            let spans: Vec<_> = order.iter().map(|p| (p, hours("START", p), hours("END", p))).collect();
            let holds = |period: &str, hour: i32| {
                let (_, starts, ends) = spans.iter().find(|(p, ..)| *p == period).expect("a period listed");
                starts.iter().enumerate().any(|(i, &start)| {
                    ends.get(i).is_some_and(|&end| {
                        // 19 to 5: over midnight
                        if start <= end { (start..=end).contains(&hour) } else { hour >= start || hour <= end }
                    })
                })
            };
            let day = order.iter().find(|p| holds(p, NOON)).unwrap_or(&order[0]).clone();
            roots.push((Variant::Light, format!("{res}/{day}/")));
            if let Some(d) =
                order.iter().find(|p| **p != day && holds(p, 0)).or_else(|| order.iter().find(|p| **p != day))
            {
                roots.push((Variant::Dark, format!("{res}/{d}/")));
            }
        }
        let theme = f.ini(Some("phoneTheme.ini"));
        let general = |k: &str| text::get(&theme, "General", k);
        let name = general("skin_name").unwrap_or_default().to_string();
        let author = general("skin_author").unwrap_or_default().to_string();
        let preview = preview(f, &theme);
        Ok(SogouSkin { f, res, roots, periods, name, author, preview })
    }
}

impl SkinSource for SogouSkin<'_> {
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

    // icons, letter pictures and places are the first version's only: the converter reads no other's
    fn look(&self, variant: Variant) -> R<SkinLook> {
        let r = crate::kt::oget(&self.roots, &variant).expect("a variant read");
        let reader = Reader { s: self, r, skin: self.f.ini(Some(&format!("{r}phoneSkin.ini"))) };
        let mut look = reader.look(variant == Variant::Light)?;
        if self.periods > 2 {
            look.notes.add(SkinNote::MorePeriods);
        }
        if variant == Variant::Light {
            look.layouts.extend(boards::read(self.f));
        }
        Ok(look)
    }
}

struct Reader<'a, 'f> {
    s: &'a SogouSkin<'f>,
    r: &'a str,
    skin: Ini,
}

impl Reader<'_, '_> {
    fn f(&self) -> &SkinFiles<'_> {
        self.s.f
    }

    fn get(&self, section: &str, key: &str) -> Option<&str> {
        text::get(&self.skin, section, key)
    }

    fn has_section(&self, section: &str) -> bool {
        sec(&self.skin, section).is_some()
    }

    fn file(&self, name: Option<&str>) -> Option<String> {
        let n = trim(name?.split(',').next()?);
        if n.is_empty() {
            return None;
        }
        let (r, res) = (self.r, &self.s.res);
        let c = [
            format!("{r}{n}"),
            format!("{res}/{n}"),
            format!("default/{n}"),
            format!("default/res/{n}"),
            n.to_string(),
        ];
        self.f().first(&[&c[0], &c[1], &c[2], &c[3], &c[4]]).map(str::to_string)
    }

    // [file] of a picture: one not there is said
    fn drawn(&self, name: &str) -> Option<String> {
        let at = self.file(Some(name));
        if at.is_none() {
            self.f().missing();
        }
        at
    }

    // 'file.png,left,right,top,bottom' (the stretchable band as pixel ranges), or six numbers: the image and its insets
    fn image(&self, value: Option<&str>) -> Option<SkinFill> {
        let parts: Vec<&str> = value?.split(',').map(trim).collect();
        if !image_name(parts[0]) || transparent(parts[0]) {
            return None;
        }
        let px = self.f().face(self.drawn(parts[0]).as_deref())?;
        let nums = &parts[1..];
        let band = match nums.len() {
            BAND => text::ints(Some(&nums.join(",")), BAND),
            BAND_MODES => text::ints(Some(&[nums[0], nums[1], nums[3], nums[4]].join(",")), BAND),
            _ => None,
        };
        // a band before the picture's edge is none there, as Baidu's: else the middle drawn wider than the keyboard
        let insets = band.filter(|b| b[0] < b[1] && b[2] < b[3]).map(|b| PxBox {
            left: 0.max(b[0]),
            top: 0.max(b[2]),
            right: 0.max(px.width - b[1]),
            bottom: 0.max(px.height - b[3]),
        });
        Some(SkinFill::image(px, insets))
    }

    // a key face: an image, or none drawn (transparent.png, or an image all transparent: the picture under it shows)
    fn face(&self, value: Option<&str>) -> Option<SkinFill> {
        let name = value.and_then(|v| v.split(',').next()).map(trim).unwrap_or_default();
        if transparent(name) {
            return Some(CLEAR);
        }
        let img = self.image(value)?;
        Some(if pixels_of(&img).opaque_bounds().is_none() { CLEAR } else { img })
    }

    // a key whose symbol is in its face: its ICON transparent.png
    fn baked(&self, sections: &[&str]) -> bool {
        sections.iter().any(|s| self.get(s, "ICON").map(trim).is_some_and(transparent))
    }

    fn bg_of(&self, section: &str) -> Option<String> {
        self.get(section, "BG_IMAGES")
            .and_then(|v| v.split(',').next())
            .map(trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    }

    fn pair(&self, section: Option<&str>) -> (Option<SkinFill>, Option<SkinFill>) {
        let Some(section) = section else { return (None, None) };
        let nm = self.face(self.get(section, "NORMAL"));
        (nm, self.face(self.get(section, "PRESSED")))
    }

    fn text_style(&self, names: &[&str]) -> (Option<i32>, Option<i32>) {
        let Some(s) = names.iter().find_map(|n| sec(&self.skin, n).filter(|s| val(s, "TEXT_COLOR").is_some())) else {
            return (None, None);
        };
        (text::color(val(s, "TEXT_COLOR")), text::color(val(s, "TEXT_COLOR_PRESSED")))
    }

    fn look(&self, main: bool) -> R<SkinLook> {
        let mut look = SkinLook::new(width(&self.s.res));
        self.board(&mut look);
        self.keys(&mut look)?;
        look.candidate = self.text_style(&["TextStyle_Candidate"]).0;
        look.first = self.text_style(&["TextStyle_Candidate_Highlight"]).0;
        look.preedit = self.text_style(&["TextStyle_Composing"]).0;
        look.hint_text = self.text_style(&["TextStyle_Popup_Qwerty", "TextStyle_Popup"]).0;
        self.font(&mut look);
        if main {
            self.icons(&mut look);
            self.letters(&mut look);
        }
        self.sounds(&mut look);
        if self.f().names().any(|n| n.ends_with("anim.ini") || n.to_lowercase().ends_with(".webp")) {
            look.notes.add(SkinNote::Animation);
        }
        if self.skin.iter().any(|(_, s)| val(s, "TEXT_SIZE").is_some()) {
            look.notes.add(SkinNote::TextSize);
        }
        if self.f().image_failed() {
            look.notes.add(SkinNote::Images);
        }
        Ok(look)
    }

    // a BG_IMAGE: a file's name, or a section's whose NORMAL names it
    fn reference(&self, value: Option<&str>) -> Option<SkinFill> {
        let v = value.map(trim).unwrap_or_default();
        if self.has_section(v) { self.image(self.get(v, "NORMAL")) } else { self.image(Some(v)) }
    }

    // one picture under the bar and the keys (RootView), the bar's own image laid over its top; or the keyboard's own
    // picture ([Keyboard], under the keys only) with the bar's above it
    fn board(&self, look: &mut SkinLook) {
        let picture = if self.get("RootView", "BG_STYLE").map(trim) == Some("2") {
            None
        } else {
            ["RootView", "WALLPAPER"].iter().find_map(|s| self.reference(self.get(s, "BG_IMAGE")))
        };
        let keyboard = if picture.is_none() { self.reference(self.get("Keyboard", "BG_IMAGE")) } else { None };
        if picture.is_none() {
            look.board_color =
                text::color(self.get("RootView", "BG_COLOR")).or_else(|| text::color(self.get("Keyboard", "BG_COLOR")));
        }
        let bar = self.reference(self.get("CandidateView", "BG_IMAGE"));
        if let Some(p) = &picture {
            under(look, p, bar.as_ref());
        } else if let Some(k) = &keyboard {
            self.below(look, k, bar.as_ref());
        } else if let Some(b) = &bar {
            look.bar_color = pixels_of(b).average(false);
        }
        look.bar_color = look.bar_color.or(look.board_color);
    }

    fn below(&self, look: &mut SkinLook, keyboard: &SkinFill, bar: Option<&SkinFill>) {
        let px = pixels_of(keyboard);
        let kb = patch::fitted(&nine_of(keyboard, px.width, px.height), bar_ratio(bar, look));
        let colour = kb.average(false).unwrap_or(GREY);
        let h = bar_height(bar, kb.width, look);
        let mut board = Pixels::filled(kb.width, h + kb.height, colour);
        board.over(&kb, 0, h);
        if let Some(b) = bar {
            board.over(&nine_of(b, kb.width, h), 0, 0);
        }
        look.board_color = Some(colour);
        look.bar_color = board.crop(0, 0, kb.width, h).and_then(|c| c.average(false));
        look.board = Some(board);
    }

    fn keys(&self, look: &mut SkinLook) -> R<()> {
        let letters = self.text_style(&["TextStyle_Qwerty", "TextStyle"]);
        let function = self.text_style(&["TextStyle_FuncKey_26char", "TextStyle"]);
        let space = self.text_style(&["TextStyle_Space_Label", "TextStyle"]);
        let mut kinds: Vec<KeyKind> = vec![
            ("key", &["KeyBg_Default_Latin", "KeyBg_Default"], &[], letters),
            ("key.function", &["KeyBg_Function_Qwerty", "KeyBg_Function"], &[], function),
            ("key.space", &["KeyBg_Space_Qwerty", "KeyBg_Space"], &["Key_Space"], space),
            ("key.enter", &[], &["Key_Enter_Qwerty", "Key_Enter"], function),
            ("key[role=backspace]", &[], &["Key_Backspace_Qwerty", "Key_Backspace"], function),
            ("key[role=shift]", &[], &["Key_Shift_Qwerty", "Key_Shift"], function),
            // the app's 中/英 key is a letter key's to it, Sogou's a function key
            (
                "key[role=lang]",
                &["KeyBg_Function_Qwerty", "KeyBg_Function"],
                &["Key_SwitchToEN_Qwerty", "Key_SwitchToEN"],
                function,
            ),
            ("key[role=symbols]", &[], &["Key_SymbolTable_Qwerty", "Key_SymbolTable"], function),
            ("key[role=numbers]", &[], &["Key_Symbols_Qwerty", "Key_Digits"], function),
            ("key[role=comma]", &[], &["Key_UDSymbol1_Qwerty"], function),
            ("key[role=period]", &[], &["Key_UDSymbol2_Qwerty"], function),
        ];
        kinds.extend(NINE_KEYS.iter().map(|(sel, owner)| -> KeyKind {
            (
                sel,
                &[],
                std::slice::from_ref(owner),
                if sel.ends_with(|c| ('2'..='9').contains(&c)) { letters } else { function },
            )
        }));
        for (selector, defaults, owners, colors) in kinds {
            let section = owners
                .iter()
                .find_map(|o| self.bg_of(o))
                .or_else(|| defaults.iter().find(|d| self.has_section(d)).map(|d| d.to_string()));
            let (nm, hl) = self.pair(section.as_deref());
            let Some(nm) = nm else { continue };
            let icon = owners.iter().find_map(|o| self.image(self.get(o, "ICON")));
            let color = colors.0.or_else(|| icon.as_ref().and_then(|i| pixels_of(i).glyph_color()));
            let mut key = SkinKey::new(
                Some(nm),
                hl,
                color,
                colors.1,
                selector != "key" && !selector.ends_with(|c: char| c.is_ascii_digit()),
            );
            key.drawn = self.baked(owners);
            look.put_key(selector, key);
        }
        // one letter styled on its own (Key_Q, Key_H_PY): by its name on the 26 keys
        for (section, _) in &self.skin {
            let Some(c) = single(section) else { continue };
            let bg = self.bg_of(section);
            if let (Some(nm), hl) = self.pair(bg.as_deref()) {
                look.put_key(
                    format!("qwerty/{}", c.to_ascii_lowercase()),
                    SkinKey::new(Some(nm), hl, None, None, false),
                );
            }
        }
        if look.key("key").is_none() && look.board.is_some() && !self.skin.iter().any(|(s, _)| s.starts_with("KeyBg_"))
        {
            self.plain(look, letters.0);
            return Ok(());
        }
        let mut key = look.key("key").cloned().ok_or_else(|| SkinError::new(Reason::NoKeyboard))?;
        // letters drawn as pictures (keys.ini FG_IMAGES): their colour for the keys' text where none is given
        if key.color.is_none() {
            let keys = self.f().ini(Some(&format!("{}keys.ini", self.r)));
            let glyph =
                keys.iter().find(|(s, d)| letter(s).is_some() && val(d, "FG_IMAGES").is_some()).and_then(|(_, d)| {
                    let fg = trim(val(d, "FG_IMAGES").expect("found").split(',').next().unwrap_or_default());
                    self.image(text::get(&keys, fg, "NORMAL"))
                });
            if let Some(g) = glyph {
                let mut k = SkinKey::new(
                    key.fill.clone(),
                    key.pressed.clone(),
                    pixels_of(&g).glyph_color(),
                    key.pressed_color,
                    key.icons,
                );
                k.drawn = key.drawn;
                key = k;
                look.put_key("key", key.clone());
            }
        }
        look.inset = inset(look, &key);
        Ok(())
    }

    fn plain(&self, look: &mut SkinLook, letter: Option<i32>) {
        let color = letter.or_else(|| self.text_style(&["TextStyle_Candidate", "TextStyle_Popup_Qwerty"]).0);
        let light = color.is_none_or(|c| contrast(c, PALE) > contrast(c, DARK));
        let rgb = if light { PALE } else { DARK };
        let pressed = SkinFill::Color((PRESSED_ALPHA << 24) | rgb);
        let key = |icons: bool| SkinKey::new(Some(CLEAR), Some(pressed.clone()), color, None, icons);
        look.put_key("key", key(false));
        look.put_key("key.function", key(true));
    }

    // the keys' font: the one the letters' style names (the phone's own: none), else one another style names or the
    // skin's own by name; one at most
    fn font(&self, look: &mut SkinLook) {
        let letters = ["TextStyle_Qwerty", "TextStyle"]
            .iter()
            .find_map(|s| self.get(s, "TYPEFACE").map(trim).filter(|t| !t.is_empty()));
        if letters.is_some_and(|l| !is_font(l) || system_font(l)) {
            return;
        }
        let named = letters.or_else(|| {
            self.skin.iter().find_map(|(_, s)| val(s, "TYPEFACE").map(trim).filter(|t| is_font(t) && !system_font(t)))
        });
        let mut own: Vec<&str> = self
            .f()
            .names()
            .filter(|n| {
                let folder = n.rfind('/').map_or("", |i| &n[..i]);
                is_font(n) && !system_font(n) && FONT_FOLDERS.contains(&leaf(folder).to_lowercase().as_str())
            })
            .collect();
        own.sort_by(|a, b| cmp16(a, b));
        let find = |n: &str| {
            self.file(Some(n))
                .or_else(|| own.iter().find(|o| leaf(o).to_lowercase() == n.to_lowercase()).map(|s| s.to_string()))
        };
        let at = match letters {
            Some(l) => find(l),
            None => named.and_then(find).or_else(|| own.first().map(|s| s.to_string())),
        };
        let bytes = at.as_deref().and_then(|a| self.f().bytes(a));
        match (at, bytes) {
            (Some(at), Some(b)) => {
                if b.len() > SOGOU_FONT_BYTES {
                    look.notes.add(SkinNote::Font);
                } else {
                    look.font = Some((leaf(&at).to_lowercase(), b.to_vec()));
                }
            }
            _ => {
                if named.is_some() {
                    look.notes.add(SkinNote::Font);
                }
            }
        }
    }

    // an ICON= picture, not transparent.png (the symbol in the face); a name not read is said
    fn icon(&self, value: Option<&str>, look: &mut SkinLook) -> Option<Rc<Pixels>> {
        let name = value.map(trim).filter(|n| !n.is_empty() && !transparent(n))?;
        let px = self.f().pixels(self.drawn(name).as_deref());
        if px.is_none() {
            look.notes.add(SkinNote::KeyIcons);
        }
        px
    }

    fn list(&self, section: &str, key: &str) -> Vec<String> {
        split_trim(self.get(section, key), &[','])
    }

    // the function keys' ICON and ICON_PRESSED by the app's icon name; Shift's ICONS at rest, once, locked
    fn icons(&self, look: &mut SkinLook) {
        for (name, owners) in ICONS {
            let Some(s) = owners.iter().find(|o| self.get(o, "ICON").is_some()) else { continue };
            if let Some(n) = self.icon(Some(&self.list(s, "ICON")[0]), look) {
                let p = self.icon(Some(&self.list(s, "ICON_PRESSED")[0]), look);
                look.icon(name, &n, p.as_deref());
            }
        }
        let Some(shift) = SHIFT_OWNERS.iter().find(|o| self.get(o, "ICON").is_some() || self.get(o, "ICONS").is_some())
        else {
            return;
        };
        let icons = self.list(shift, "ICONS");
        let states = if icons.iter().any(|s| !s.is_empty()) { icons } else { self.list(shift, "ICON") };
        let pressed = self.list(shift, "ICON_PRESSED");
        for (i, name) in SHIFT_ICONS.iter().enumerate() {
            let Some(normal) = self.icon(states.get(i).map(String::as_str), look) else { continue };
            let p = self.icon(pressed.get(i).map(String::as_str), look);
            look.icon(name, &normal, p.as_deref());
        }
    }

    // a picture's file named in a value ('file.png,band…'), not transparent.png
    fn picture(&self, value: Option<&str>) -> Option<Rc<Pixels>> {
        let n = trim(value?.split(',').next()?);
        if !image_name(n) || transparent(n) {
            return None;
        }
        self.f().pixels(self.file(Some(n)).as_deref())
    }

    // a letter's picture on the 26 keys (keys.ini FG_IMAGES, or its own ICON=) as a sticker; any other said
    fn letters(&self, look: &mut SkinLook) {
        let keys = self.f().ini(Some(&format!("{}keys.ini", self.r)));
        let fg = |section: &str, state: &str| -> Option<String> {
            let first = trim(text::get(&keys, section, "FG_IMAGES")?.split(',').next()?);
            text::get(&keys, first, state).map(str::to_string)
        };
        for c in 'A'..='Z' {
            let names = [format!("Key_{c}"), format!("Key_{c}_PY"), format!("Key_{c}_EN")];
            let drawn = names.iter().find(|n| text::get(&keys, n, "FG_IMAGES").is_some());
            let got = match drawn {
                Some(d) => self.picture(fg(d, "NORMAL").as_deref()).map(|p| SkinIcon {
                    normal: (*p).clone(),
                    pressed: self.picture(fg(d, "PRESSED").as_deref()).map(|x| (*x).clone()),
                }),
                None => names.iter().find_map(|n| {
                    self.picture(self.get(n, "ICON")).map(|p| SkinIcon {
                        normal: (*p).clone(),
                        pressed: self.picture(self.get(n, "ICON_PRESSED")).map(|x| (*x).clone()),
                    })
                }),
            };
            if let Some(g) = got {
                look.letter_image(c, &g.normal, g.pressed.as_ref());
            }
        }
        let drawn: Vec<&str> =
            keys.iter().filter(|(_, d)| val(d, "FG_IMAGES").is_some()).map(|(s, _)| s.as_str()).collect();
        let left = drawn
            .iter()
            .any(|s| letter(s).is_some_and(|c| !look.letter_images.iter().any(|(l, _)| *l == lowercase_char(c))));
        if left || drawn.iter().any(|s| nine_letters(s)) {
            look.notes.add(SkinNote::LetterImages);
        }
    }

    fn sounds(&self, look: &mut SkinLook) {
        let ini = self.f().ini(Some("default/sound_android.ini"));
        for (key, sections) in SOUNDS {
            let Some(name) =
                sections.iter().find_map(|s| text::get(&ini, s, "sound").map(trim).filter(|n| !n.is_empty()))
            else {
                continue;
            };
            let at = SOUND_EXTENSIONS.iter().find_map(|ext| {
                self.file(Some(&format!("{name}{ext}"))).or_else(|| {
                    let d = format!("default/{name}{ext}");
                    self.f().contains(&d).then_some(d)
                })
            });
            let Some(at) = at else { continue };
            match sound::convert(&at, self.f().bytes(&at).expect("a file there")) {
                Some(got) => look.put_sound(key, got),
                None => look.notes.add(SkinNote::Sound),
            }
        }
    }
}

/// `SogouBoards`: where a Sogou skin's keys are: `[Keyboard] W,H` (to the screen's width), `ROWS`, `H_GAP_QWERTY`,
/// `PADDINGS`; a row's `V_OFFSET` (to the keyboard's height; none: below the row before), `H_OFFSET` (to its width) and
/// `KEYS`, placed one after another unless a key has its own `X`; a key's `W` and `H` in its section or `[Key]`, one of
/// them 0 a hole. Boards in the keyboard's width; a file not holding together is left out.
pub mod boards {
    use super::*;

    const FILES: [(&str, &str); 2] = [("26.ini", "qwerty"), ("9.ini", "nine")];
    const NINE: [&str; 9] =
        ["Key_PunctPY", "Key_ABC", "Key_DEF", "Key_GHI", "Key_JKL", "Key_MNO", "Key_PQRS", "Key_TUV", "Key_WXYZ"];
    const ROLES: [(&str, &str); 12] = [
        ("Key_Apostrophe_Shift", "shift"),
        ("Key_Shift", "shift"),
        ("Key_Backspace", "backspace"),
        ("Key_SymbolTable", "symbols"),
        ("Key_Symbols_Qwerty", "numbers"),
        ("Key_Digits", "numbers"),
        ("Key_UDSymbol1", "comma"),
        ("Key_UDSymbol2", "period"),
        ("Key_Space", "space"),
        ("Key_SwitchToEN", "lang"),
        ("Key_Enter", "enter"),
        ("Key_ClearInput", "reset"),
    ];
    const MAX_ROWS: usize = 8;
    const MAX_KEYS: usize = 20;
    const MAX_SIZE: f64 = 2.0;
    const PADDINGS: usize = 4;
    const PREFERRED: i32 = 1080;

    /// Each board from the first width's folder (1080, then the widest) whose `port/` file reads.
    pub fn read(f: &SkinFiles) -> Vec<SkinBoard> {
        let mut out = Vec::new();
        for (file, id) in FILES {
            let tail = format!("/port/{file}");
            let mut widths: Vec<i32> = f.names().filter_map(|n| n.strip_suffix(&tail)).filter_map(to_int).collect();
            widths.sort_by_key(|w| (*w != PREFERRED, std::cmp::Reverse(*w)));
            if let Some(b) = widths.iter().find_map(|w| board(&f.ini(Some(&format!("{w}{tail}"))), id)) {
                out.push(b);
            }
        }
        out
    }

    // the skin's name for a key as the app's: a letter, a nine key's digit, a role or id; else its own name (not matched)
    pub fn action(section: &str) -> SkinAction {
        // Regex("Key_([A-Z])(?:_PY|_EN)?")
        if let Some(c) = key_letter(section, |t| t.is_empty() || t == "_PY" || t == "_EN") {
            return SkinAction::Letter(c.to_ascii_lowercase());
        }
        if let Some(i) = NINE.iter().position(|n| *n == section) {
            return SkinAction::Letter((b'1' + i as u8) as char);
        }
        if section == "Key_Edits" {
            return SkinAction::Letter('0');
        }
        SkinAction::Role(ROLES.iter().find(|(p, _)| section.starts_with(p)).map_or(section, |(_, r)| r).to_string())
    }

    fn names(v: Option<&str>) -> Vec<&str> {
        v.unwrap_or_default().split(',').map(trim).filter(|s| !s.is_empty()).collect()
    }

    fn size(v: Option<&str>) -> Option<f64> {
        to_double(trim(v?)).filter(|d| *d >= 0.0 && *d <= MAX_SIZE)
    }

    // the shop's skins have no padding, so how it adds to the offsets is a guess: an offset given stands for it
    fn board(ini: &Ini, id: &str) -> Option<SkinBoard> {
        let kb = sec(ini, "Keyboard")?;
        let w = size(val(kb, "W")).filter(|w| *w > 0.0)?;
        let tall = size(val(kb, "H"))? / w;
        let gap = size(val(kb, "H_GAP_QWERTY").or_else(|| val(kb, "H_GAP"))).unwrap_or(0.0);
        let pad = match val(kb, "PADDINGS") {
            Some(p) => {
                let parts: Vec<f64> = p.split(',').map(|s| size(Some(s))).collect::<Option<_>>()?;
                if parts.len() == PADDINGS { parts } else { vec![0.0; PADDINGS] }
            }
            None => vec![0.0; PADDINGS],
        };
        let rows = names(val(kb, "ROWS"));
        if !(1..=MAX_ROWS).contains(&rows.len()) {
            return None;
        }
        let mut below = pad[1] * tall;
        let mut out = Vec::new();
        for name in rows {
            let r = row(ini, name, pad[0], below, tall, gap)?;
            below = r
                .iter()
                .map(|k| k.y + k.h)
                .fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| m.max(v))))
                .unwrap_or(below);
            out.push(r);
        }
        Some(SkinBoard { id: id.to_string(), rows: out, width: 1.0 })
    }

    // a row's keys one after another from its offset, heights as fractions of the width; a V_OFFSET not given (or
    // negative, Sogou's own "none") puts it at [below]
    fn row(ini: &Ini, name: &str, left: f64, below: f64, tall: f64, gap: f64) -> Option<Vec<SkinKeyBox>> {
        let row = sec(ini, name)?;
        let keys = names(val(row, "KEYS"));
        if !(1..=MAX_KEYS).contains(&keys.len()) {
            return None;
        }
        let v = val(row, "V_OFFSET").and_then(|v| to_double(trim(v))).filter(|v| *v >= 0.0);
        let y = match v {
            None => below,
            Some(v) => v.is_finite().then_some(v).filter(|v| *v <= MAX_SIZE)? * tall,
        };
        let mut x = size(val(row, "H_OFFSET")).unwrap_or(left);
        let mut out = Vec::new();
        for key in keys {
            let own = |k: &str| text::get(ini, key, k).or_else(|| text::get(ini, "Key", k));
            let kw = size(own("W"))?;
            let kh = size(own("H"))?;
            if let Some(xv) = text::get(ini, key, "X") {
                x = size(Some(xv))?;
            }
            if kw > 0.0 && kh > 0.0 {
                out.push(SkinKeyBox { x, y, w: kw, h: kh * tall, action: action(key) });
            }
            x += kw + gap;
        }
        (!out.is_empty()).then_some(out)
    }
}

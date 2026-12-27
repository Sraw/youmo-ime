//! Kotlin `look/`: a theme 3.0 (the json before theme.xml), read ([reader]), written ([writer]), made a theme 4.0
//! ([theme]), and the versions before it brought to it ([older]).
pub mod older;
pub mod reader;
pub mod theme;
pub mod writer;

use crate::kt::OMap;
use std::collections::HashSet;

/// A Kotlin string: half a surrogate pair is kept in it and tells two names apart, so it becomes a `String`
/// ([crate::kt::encoded]) only as it is written.
pub type Units = Vec<u16>;

/// Kotlin `ThemeLookFile`.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeLookFile {
    pub name: Units,
    pub dark: bool,
    pub look: ThemeLook,
}

/// Kotlin `ThemeLook`: made by its `new`, as each part with a range is, whose Err is Kotlin's `require` message.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeLook {
    pub palette: Palette,
    pub picture: Option<Picture>,
    pub base: BoardBase,
    pub bar: BarBase,
    pub keys: Keys,
    pub text: Text,
}

impl ThemeLook {
    pub fn new(
        palette: Palette,
        picture: Option<Picture>,
        base: BoardBase,
        bar: BarBase,
        keys: Keys,
        text: Text,
    ) -> Result<Self, String> {
        let shown = base == BoardBase::Picture || matches!(bar, BarBase::Picture { .. }) || keys.shows_picture();
        if picture.is_none() && shown {
            return Err("the picture is shown but there is none".into());
        }
        Ok(Self { palette, picture, base, bar, keys, text })
    }

    /// Every file it names, each once, in Kotlin's order.
    pub fn files(&self) -> Vec<&Units> {
        let mut all: Vec<&Units> = Vec::new();
        if let Some(p) = &self.picture {
            all.extend([&p.src, &p.portrait.file]);
            all.extend(p.landscape.iter().map(|l| &l.file));
        }
        for k in self.keys.kinds() {
            all.extend(k.fill.file().into_iter().chain(k.pressed.file()));
        }
        for (_, o) in &self.keys.overrides {
            all.extend(o.fill.iter().filter_map(KeyFill::file).chain(o.pressed.iter().filter_map(KeyPressed::file)));
        }
        all.extend(self.text.key_font.iter().chain(&self.text.candidate_font));
        let mut seen = HashSet::new();
        all.retain(|f| seen.insert(*f));
        all
    }
}

/// Kotlin `Palette`, argb in the order of [COLORS].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette(pub [i32; COLORS.len()]);

/// Each colour's field in the json and its name in a theme 4.0. The last three came with 3.0.
pub const COLORS: [(&str, &str); 24] = [
    ("backgroundColor", "background"),
    ("barColor", "bar"),
    ("keyboardColor", "keyboard"),
    ("keyBackgroundColor", "key"),
    ("keyTextColor", "keyText"),
    ("candidateTextColor", "candidateText"),
    ("candidateLabelColor", "candidateLabel"),
    ("candidateCommentColor", "candidateComment"),
    ("altKeyBackgroundColor", "altKey"),
    ("altKeyTextColor", "altKeyText"),
    ("accentKeyBackgroundColor", "accentKey"),
    ("accentKeyTextColor", "accentKeyText"),
    ("keyPressHighlightColor", "keyPressHighlight"),
    ("keyShadowColor", "keyShadow"),
    ("popupBackgroundColor", "popupBackground"),
    ("popupTextColor", "popupText"),
    ("spaceBarColor", "spaceBar"),
    ("dividerColor", "divider"),
    ("clipboardEntryColor", "clipboardEntry"),
    ("genericActiveBackgroundColor", "genericActiveBackground"),
    ("genericActiveForegroundColor", "genericActiveForeground"),
    ("keyBorderColor", "keyBorder"),
    ("keyHintColor", "keyHint"),
    ("toolbarIconColor", "toolbarIcon"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Box4 {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Crop {
    pub file: Units,
    pub crop_rect: Option<Box4>,
    pub rotation: i32,
}

impl Crop {
    pub fn new(file: Units, crop_rect: Option<Box4>, rotation: i32) -> Result<Self, String> {
        if ![0, 90, 180, 270].contains(&rotation) {
            return Err(format!("rotation {rotation} is not a quarter turn"));
        }
        Ok(Self { file, crop_rect, rotation })
    }
}

/// Kotlin `Picture`, without its `animated`, which no 3.0 file says.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub src: Units,
    pub portrait: Crop,
    pub landscape: Option<Crop>,
    pub brightness: i32,
    pub blur_dp: i32,
}

impl Picture {
    pub fn new(
        src: Units,
        portrait: Crop,
        landscape: Option<Crop>,
        brightness: i32,
        blur_dp: i32,
    ) -> Result<Self, String> {
        in_brightness(brightness)?;
        in_blur(blur_dp)?;
        Ok(Self { src, portrait, landscape, brightness, blur_dp })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardBase {
    Color,
    Picture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarBase {
    Transparent,
    Color,
    Picture { blur_dp: i32, brightness: i32 },
}

impl BarBase {
    pub fn picture(blur_dp: i32, brightness: i32) -> Result<Self, String> {
        in_blur(blur_dp)?;
        in_brightness(brightness)?;
        Ok(BarBase::Picture { blur_dp, brightness })
    }
}

/// `insets`: left, top, right, bottom.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NineSlice {
    pub file: Units,
    pub insets: [i32; 4],
    pub px_per_dp: i32,
}

const MAX_PX_PER_DP: i32 = 8;

impl NineSlice {
    pub const MAX_SIDE: i32 = 1024;
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum KeyFill {
    Color,
    Image(NineSlice),
    Picture { blur_dp: i32, brightness: i32 },
}

impl KeyFill {
    pub fn picture(blur_dp: i32, brightness: i32) -> Result<Self, String> {
        in_blur(blur_dp)?;
        in_brightness(brightness)?;
        Ok(KeyFill::Picture { blur_dp, brightness })
    }

    fn file(&self) -> Option<&Units> {
        if let KeyFill::Image(s) = self { Some(&s.file) } else { None }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum KeyPressed {
    Darken,
    Color(i32),
    Image(NineSlice),
}

impl KeyPressed {
    fn file(&self) -> Option<&Units> {
        if let KeyPressed::Image(s) = self { Some(&s.file) } else { None }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct KindStyle {
    pub fill: KeyFill,
    pub pressed: KeyPressed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressEffect {
    Tint,
    Ripple,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyLabel {
    Show,
    Hide,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyOverride {
    pub fill: Option<KeyFill>,
    pub pressed: Option<KeyPressed>,
    pub label: KeyLabel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gap {
    pub h: i32,
    pub v: i32,
    pub h_land: i32,
    pub v_land: i32,
}

const MAX_GAP_DP: i32 = 24;

impl Gap {
    pub fn new(h: i32, v: i32, h_land: i32, v_land: i32) -> Result<Self, String> {
        if ![h, v, h_land, v_land].iter().all(|g| (0..=MAX_GAP_DP).contains(g)) {
            return Err(format!("gap out of 0..{MAX_GAP_DP}"));
        }
        Ok(Self { h, v, h_land, v_land })
    }

    /// Kotlin `Gap.compact`: 40 % of it, rounded, 1 at least of any gap there is.
    pub fn compact(dp: i32) -> i32 {
        if dp <= 0 { 0 } else { ((dp * 40 + 50) / 100).max(1) }
    }
}

/// Kotlin `Keys`; a single key's name is as written, one of an unknown board or key kept, not used.
#[derive(Clone, Debug, PartialEq)]
pub struct Keys {
    pub blocks: bool,
    pub radius_dp: i32,
    pub border_dp: i32,
    pub shadow_dp: i32,
    pub gap: Gap,
    pub press: PressEffect,
    pub letter: KindStyle,
    pub function: KindStyle,
    pub space: KindStyle,
    pub enter: KindStyle,
    pub overrides: OMap<Units, KeyOverride>,
}

const MAX_BORDER_DP: i32 = 3;
const MAX_SHADOW_DP: i32 = 3;

impl Keys {
    pub const MAX_RADIUS_DP: i32 = 24;
    pub const MAX_OVERRIDES: usize = 400;

    pub fn checked(self) -> Result<Self, String> {
        let held = [
            ("radiusDp", self.radius_dp, Self::MAX_RADIUS_DP),
            ("borderDp", self.border_dp, MAX_BORDER_DP),
            ("shadowDp", self.shadow_dp, MAX_SHADOW_DP),
        ];
        for (name, v, max) in held {
            if !(0..=max).contains(&v) {
                return Err(format!("{name} {v} out of 0..{max}"));
            }
        }
        for (name, _) in &self.overrides {
            crate::rules::key_names::split(&crate::kt::encoded(name))?;
        }
        Ok(self)
    }

    fn kinds(&self) -> [&KindStyle; 4] {
        [&self.letter, &self.function, &self.space, &self.enter]
    }

    fn shows_picture(&self) -> bool {
        let picture = |f: &KeyFill| matches!(f, KeyFill::Picture { .. });
        self.kinds().iter().any(|k| picture(&k.fill))
            || self.overrides.iter().any(|(_, o)| o.fill.as_ref().is_some_and(picture))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub key_font: Option<Units>,
    pub candidate_font: Option<Units>,
    pub key_weight: i32,
    pub candidate_weight: i32,
    pub key_scale: i32,
}

/// Kotlin `LookDefaults.TEXT`'s.
const CANDIDATE_WEIGHT: i32 = 400;

impl Text {
    pub fn checked(self) -> Result<Self, String> {
        if [self.key_weight, self.candidate_weight].iter().any(|w| ![300, 400, 700].contains(w)) {
            return Err("a weight not in [300, 400, 700]".into());
        }
        if !(85..=130).contains(&self.key_scale) {
            return Err(format!("keyScale {} out of 85..130", self.key_scale));
        }
        Ok(self)
    }
}

const MAX_BLUR_DP: i32 = 25;

fn in_blur(v: i32) -> Result<(), String> {
    if (0..=MAX_BLUR_DP).contains(&v) { Ok(()) } else { Err(format!("blurDp {v} out of 0..{MAX_BLUR_DP}")) }
}

fn in_brightness(v: i32) -> Result<(), String> {
    if (0..=100).contains(&v) { Ok(()) } else { Err(format!("brightness {v} out of 0..100")) }
}

/// Kotlin `LookDefaults.look`: [palette] and the picture under the keyboard if there is one, the rest as the key style
/// settings before 3.0 drew by default.
pub fn default_look(palette: Palette, picture: Option<Picture>) -> ThemeLook {
    let plain = KindStyle { fill: KeyFill::Color, pressed: KeyPressed::Darken };
    ThemeLook {
        palette,
        base: if picture.is_some() { BoardBase::Picture } else { BoardBase::Color },
        picture,
        bar: BarBase::Transparent,
        keys: Keys {
            blocks: true,
            radius_dp: 4,
            border_dp: 0,
            shadow_dp: 1,
            gap: Gap { h: 3, v: 7, h_land: 3, v_land: 4 },
            press: PressEffect::Tint,
            letter: plain.clone(),
            function: plain.clone(),
            space: plain.clone(),
            enter: plain,
            overrides: Vec::new(),
        },
        text: Text {
            key_font: None,
            candidate_font: None,
            key_weight: 400,
            candidate_weight: CANDIDATE_WEIGHT,
            key_scale: 100,
        },
    }
}

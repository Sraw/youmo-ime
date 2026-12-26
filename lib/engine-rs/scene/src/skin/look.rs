//! `SkinLook.kt`: what a reader makes of a skin ([SkinLook] per variant), the notes told the user, the errors.

use super::icons;
use super::pixels::{Pixels, PxBox};
use crate::kt::OMap;
use crate::theme::sound_key::SoundKey;
use std::rc::Rc;

/// A skin format the converter reads; a new format is one more of these and a line in [super::converter::READERS].
pub trait SkinSource {
    fn name(&self) -> String;
    fn author(&self) -> String;
    fn preview(&self) -> Option<Vec<u8>>;
    fn variants(&self) -> Vec<Variant>;
    fn look(&self, variant: Variant) -> Result<SkinLook, SkinError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Variant {
    Light,
    Dark,
}

impl Variant {
    pub fn word(self) -> &'static str {
        match self {
            Variant::Light => "light",
            Variant::Dark => "dark",
        }
    }
}

/// An image fill is one object (Kotlin's class, no `equals`): a clone of the fill is the same one, written once.
#[derive(Clone, Debug)]
pub enum SkinFill {
    Color(i32),
    Image(Rc<ImageFill>),
}

#[derive(Debug)]
pub struct ImageFill {
    pub pixels: Rc<Pixels>,
    pub insets: Option<PxBox>,
}

impl SkinFill {
    pub fn image(pixels: Rc<Pixels>, insets: Option<PxBox>) -> SkinFill {
        SkinFill::Image(Rc::new(ImageFill { pixels, insets }))
    }
}

/// Kotlin's `==`: colours by value, images by identity.
impl PartialEq for SkinFill {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (SkinFill::Color(a), SkinFill::Color(b)) => a == b,
            (SkinFill::Image(a), SkinFill::Image(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// [drawn]: its face draws its own label or symbol. [scale] is a text size in percent, [weight] 300 or 700,
/// [press_scale] a percent, [transition_ms] its time, [press_sink] in dp: the theme writer clamps each to what a theme
/// takes, and leaves out a weight other than those or a sink that is not a number.
#[derive(Clone, Debug, Default)]
pub struct SkinKey {
    pub fill: Option<SkinFill>,
    pub pressed: Option<SkinFill>,
    pub color: Option<i32>,
    pub pressed_color: Option<i32>,
    pub icons: bool,
    pub drawn: bool,
    pub pressed_icon_color: Option<i32>,
    pub mark_color: Option<i32>,
    pub pressed_mark_color: Option<i32>,
    pub scale: Option<i32>,
    pub weight: Option<i32>,
    pub press_scale: Option<i32>,
    pub transition_ms: Option<i32>,
    pub press_sink: Option<f64>,
}

impl SkinKey {
    pub fn new(
        fill: Option<SkinFill>,
        pressed: Option<SkinFill>,
        color: Option<i32>,
        pressed_color: Option<i32>,
        icons: bool,
    ) -> SkinKey {
        SkinKey { fill, pressed, color, pressed_color, icons, ..SkinKey::default() }
    }
}

/// An icon as the skin draws it, at rest and [pressed] (none: the same).
#[derive(Clone, Debug)]
pub struct SkinIcon {
    pub normal: Pixels,
    pub pressed: Option<Pixels>,
}

/// A keyboard's keys as the skin places them, in [width] across (the units of [SkinKeyBox]).
#[derive(Clone, Debug)]
pub struct SkinBoard {
    pub id: String,
    pub rows: Vec<Vec<SkinKeyBox>>,
    pub width: f64,
}

/// A key's touch rectangle; a board with one not finite is not written (only its layout is left out).
#[derive(Clone, Debug)]
pub struct SkinKeyBox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub action: SkinAction,
}

/// What a key does, matched against the app's layout. A letter key, a digit key of `nine` (`Letter('1')`) and a
/// grouped key of `k18`/`k14` (any one of its group's letters) are a [SkinAction::Letter].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SkinAction {
    Letter(char),
    /// A layout's `role=` or a key's id (`emoji`, `comma`, `period`, …, as in the app's own `layouts/`).
    Role(String),
    /// Drawn only (a decoration).
    None,
}

/// [width] is the skin's pixels across the keyboard, which make its dp (360 dp across).
#[derive(Clone, Debug, Default)]
pub struct SkinLook {
    pub width: i32,
    pub board: Option<Pixels>,
    pub board_color: Option<i32>,
    pub bar_color: Option<i32>,
    pub keys: OMap<String, SkinKey>,
    pub inset: Option<(i32, i32)>,
    pub candidate: Option<i32>,
    pub first: Option<i32>,
    /// The first candidate's own ground, where it has one.
    pub first_fill: Option<i32>,
    pub preedit: Option<i32>,
    pub hint_fill: Option<SkinFill>,
    pub hint_text: Option<i32>,
    pub sounds: OMap<SoundKey, (String, Vec<u8>)>,
    pub font: Option<(String, Vec<u8>)>,
    /// The keys' corners in dp, at most a theme's; [capsule]: a theme's `50%`, whatever [radius] is. Set by [corner].
    pub radius: Option<f64>,
    pub capsule: bool,
    /// By the app's icon names, through [SkinLook::icon]; only the first version's are read.
    pub icons: OMap<String, SkinIcon>,
    /// Drawn as stickers on 26 keys' letters, through [SkinLook::letter_image]; only the first version's are read.
    pub letter_images: OMap<char, SkinIcon>,
    /// The first version's own dark board, for a skin of two versions; only the first version's is read.
    pub dark_picture: Option<Pixels>,
    /// Only the first version's are read.
    pub layouts: Vec<SkinBoard>,
    /// In the order seen; a note's arguments, or none.
    pub notes: Notes,
}

impl SkinLook {
    pub fn new(width: i32) -> SkinLook {
        SkinLook { width, ..SkinLook::default() }
    }

    /// Corners of [dp] on the app's key: past half its height they are the ends of a capsule.
    pub fn corner(&mut self, dp: f64) {
        self.capsule = dp >= super::baidu_names::ROW_DP / 2.0;
        self.radius = Some(dp.clamp(0.0, crate::theme::values::MAX_LENGTH_DP));
    }

    pub fn key(&self, name: &str) -> Option<&SkinKey> {
        crate::kt::oget(&self.keys, name)
    }

    pub fn put_key(&mut self, name: impl Into<String>, key: SkinKey) {
        crate::kt::oput(&mut self.keys, name.into(), key);
    }

    pub fn put_sound(&mut self, key: SoundKey, sound: (String, Vec<u8>)) {
        crate::kt::oput(&mut self.sounds, key, sound);
    }

    /// Kept made small ([icons::fit]) where [name] is one of the app's; another only told of ([SkinNote::KeyIcons]).
    pub fn icon(&mut self, name: &str, normal: &Pixels, pressed: Option<&Pixels>) {
        if icons::is_name(name) {
            let side = crate::kt::round_int(icons::BOX_DP as f64 * self.width as f64 / super::theme::DP_ACROSS);
            let own = icons::close(normal, pressed, side);
            let icon = SkinIcon {
                normal: icons::fit(&own.normal, icons::ICON_SIDE),
                pressed: own.pressed.map(|p| icons::fit(&p, icons::ICON_SIDE)),
            };
            crate::kt::oput(&mut self.icons, name.to_string(), icon);
        } else {
            self.notes.add(SkinNote::KeyIcons);
        }
    }

    /// Kept made small, for a letter of a to z (either case, the first given); another left out.
    pub fn letter_image(&mut self, c: char, normal: &Pixels, pressed: Option<&Pixels>) {
        let l = lowercase_char(c);
        if !l.is_ascii_lowercase() || self.letter_images.iter().any(|(k, _)| *k == l) {
            return;
        }
        let side = super::theme::MAX_STICKER_SIDE;
        self.letter_images
            .push((l, SkinIcon { normal: icons::fit(normal, side), pressed: pressed.map(|p| icons::fit(p, side)) }));
    }
}

/// Kotlin's `Char.lowercaseChar()`: one char, itself where its lower case is more than one.
pub fn lowercase_char(c: char) -> char {
    let mut l = c.to_lowercase();
    match (l.next(), l.next()) {
        (Some(x), None) => x,
        _ => c,
    }
}

/// Notes in the order seen, each with the arguments first given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notes(pub OMap<SkinNote, Vec<String>>);

impl Notes {
    /// A note with no arguments, or its arguments kept as first given.
    pub fn add(&mut self, note: SkinNote) {
        if !self.has(note) {
            self.0.push((note, Vec::new()));
        }
    }

    /// `notes[note] = args`: replacing in place.
    pub fn set(&mut self, note: SkinNote, args: Vec<String>) {
        crate::kt::oput(&mut self.0, note, args);
    }

    pub fn has(&self, note: SkinNote) -> bool {
        self.0.iter().any(|(n, _)| *n == note)
    }

    pub fn get(&self, note: SkinNote) -> Option<&Vec<String>> {
        crate::kt::oget(&self.0, &note)
    }

    pub fn remove(&mut self, note: SkinNote) -> Option<Vec<String>> {
        let i = self.0.iter().position(|(n, _)| *n == note)?;
        Some(self.0.remove(i).1)
    }
}

/// Told the user as the import asks ([super::theme::SkinConversion::notes]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SkinNote {
    /// No keyboard's keys carried over.
    Layout,
    /// Some did not: the arguments are their ids.
    LayoutSome,
    /// Keys the app does not have left out of keyboards written: the arguments are their ids.
    LayoutExtra,
    /// What a keyboard written lacks of the app's: each argument a board's id and a `lacks` finding's arguments, tab-separated.
    LayoutLacks,
    Decoration,
    Animation,
    KeyboardAnimation,
    FrameAnimation,
    TextSize,
    Font,
    /// The argument is how many did not match.
    ToolbarIcons,
    KeyIcons,
    LetterImages,
    Sound,
    /// The dark version's picture did not fit or read.
    DarkPicture,
    /// The skin has one version: the dark one is made of its colours.
    NoDark,
    MorePeriods,
    Images,
    /// The argument is how many.
    Includes,
    MoreThemes,
    Panels,
}

impl SkinNote {
    /// Kotlin's enum name.
    pub fn name(self) -> &'static str {
        use SkinNote::*;
        match self {
            Layout => "LAYOUT",
            LayoutSome => "LAYOUT_SOME",
            LayoutExtra => "LAYOUT_EXTRA",
            LayoutLacks => "LAYOUT_LACKS",
            Decoration => "DECORATION",
            Animation => "ANIMATION",
            KeyboardAnimation => "KEYBOARD_ANIMATION",
            FrameAnimation => "FRAME_ANIMATION",
            TextSize => "TEXT_SIZE",
            Font => "FONT",
            ToolbarIcons => "TOOLBAR_ICONS",
            KeyIcons => "KEY_ICONS",
            LetterImages => "LETTER_IMAGES",
            Sound => "SOUND",
            DarkPicture => "DARK_PICTURE",
            NoDark => "NO_DARK",
            MorePeriods => "MORE_PERIODS",
            Images => "IMAGES",
            Includes => "INCLUDES",
            MoreThemes => "MORE_THEMES",
            Panels => "PANELS",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    NotZip,
    Unknown,
    TooBig,
    TooManyFiles,
    UnpackedTooBig,
    Encrypted,
    UnsafeName,
    SogouEncrypted,
    SogouPc,
    NoKeyboard,
    /// The theme it became is none this build takes: the detail says why, for the log.
    Unusable,
    Broken,
    /// A format told apart and not converted: the detail is one of [format]'s ids.
    Unsupported,
}

impl Reason {
    /// Kotlin's enum name.
    pub fn name(self) -> &'static str {
        use Reason::*;
        match self {
            NotZip => "NOT_ZIP",
            Unknown => "UNKNOWN",
            TooBig => "TOO_BIG",
            TooManyFiles => "TOO_MANY_FILES",
            UnpackedTooBig => "UNPACKED_TOO_BIG",
            Encrypted => "ENCRYPTED",
            UnsafeName => "UNSAFE_NAME",
            SogouEncrypted => "SOGOU_ENCRYPTED",
            SogouPc => "SOGOU_PC",
            NoKeyboard => "NO_KEYBOARD",
            Unusable => "UNUSABLE",
            Broken => "BROKEN",
            Unsupported => "UNSUPPORTED",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkinError {
    pub reason: Reason,
    pub detail: String,
}

impl SkinError {
    pub fn new(reason: Reason) -> SkinError {
        SkinError { reason, detail: String::new() }
    }

    pub fn with(reason: Reason, detail: impl Into<String>) -> SkinError {
        SkinError { reason, detail: detail.into() }
    }
}

impl std::fmt::Display for SkinError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", format!("{} {}", self.reason.name(), self.detail).trim())
    }
}

impl std::error::Error for SkinError {}

/// [Reason::Unsupported]'s formats, by an id the app and the web page each put in their own words.
pub mod format {
    /// 手心输入法's skin.
    pub const SHOUXIN: &str = "shouxin";
    /// Gboard's theme.
    pub const GBOARD: &str = "gboard";
    /// 仓输入法's skin.
    pub const CANG: &str = "cang";
    /// A theme inside an APK.
    pub const APK: &str = "apk";
    /// Sogou's own-made skin: pictures and colours by key kind, no keys' places.
    pub const ALL: [&str; 4] = [SHOUXIN, GBOARD, CANG, APK];
}

/// All of it is in memory at once, in the input method's process.
pub mod limits {
    pub const MAX_ARCHIVE_BYTES: i64 = 64 * 1024 * 1024;
    pub const MAX_ENTRIES: i32 = 5000;
    pub const MAX_ENTRY_BYTES: i64 = 32 * 1024 * 1024;
    pub const MAX_TOTAL_BYTES: i64 = 128 * 1024 * 1024;
    pub const MAX_RATIO: i32 = 200;
    pub const RATIO_FROM: i64 = 1024 * 1024;
    pub const MAX_IMAGE_PIXELS: i64 = 12 * 1024 * 1024;
    pub const MAX_KEPT_PIXELS: i64 = MAX_IMAGE_PIXELS;
    /// All of the pictures a skin's keys are drawn with, over its versions; the most of a real skin is a sixth of one picture's.
    pub const MAX_HELD_PIXELS: i64 = 2 * MAX_IMAGE_PIXELS;
    pub const MAX_TEXT_BYTES: usize = 1024 * 1024;
    /// A CJK font is often 10–30 MB; half a pack's 32 MB a file leaves room for the pictures.
    pub const MAX_FONT_BYTES: usize = 16 * 1024 * 1024;
}

//! 主题 for ArkTS: youmo-themes with the system's images and fonts called back on the caller's thread (a
//! taskpool's: N-API calls a function on no other). Failures are thrown in the user's words.

use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::{FnArgs, FromNapiValue, Function, JsValuesTupleIntoVec, Uint8Array};
use napi_ohos::{Env, Error, Result, Status};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use youmo_scene::skin::pixels::Pixels;
use youmo_themes as t;
use youmo_themes::guard::{self, Guard};
use youmo_typist::typist::{Level, to_sink};

const SHOWS: t::said::Shows = t::said::Shows {
    keyboard: "这一版",
    picture: true,
    sounds: true,
    pet: true,
    effects: true,
    no_boards: &["number-row"],
};

fn thrown(said: String) -> Error {
    Error::new(Status::GenericFailure, said)
}

fn io(e: std::io::Error) -> Error {
    thrown(t::said::io(&e))
}

#[napi(object)]
pub struct ThemePack {
    /// its directory's name, a setting's `user:<id>`
    pub id: String,
    pub name: String,
    pub light: bool,
    pub dark: bool,
    /// its theme.xml's time in ms: a reimport is another
    pub stamp: f64,
    pub info: String,
    pub preview: Option<String>,
}

/// `unread`: the directories of those that do not read or lack a file, left as they are.
#[napi(object)]
pub struct ThemePacks {
    pub packs: Vec<ThemePack>,
    pub unread: Vec<String>,
}

/// A theme checked in `dir`, to be placed (`placeTheme`) or given up (`giveUpTheme`).
#[napi(object)]
pub struct ThemeOpened {
    pub dir: String,
    pub name: String,
    pub said: String,
    pub preview: Option<String>,
    pub from_skin: bool,
    /// boards that may become the user's layouts (一起导入)
    pub layouts: bool,
    /// how many of them; fewer made by `placeTheme` is to be told
    pub boards: u32,
}

/// A board of a theme made a user's layout; `hash` to be kept for the next import's `ThemeLayouts.made`.
#[napi(object)]
pub struct ThemeLayoutMade {
    pub id: String,
    pub name: String,
    pub text: String,
    pub hash: String,
}

/// The user's layouts there: their texts by id, and the hashes of those made of themes before.
#[napi(object)]
pub struct ThemeLayouts {
    pub texts: BTreeMap<String, String>,
    pub made: BTreeMap<String, String>,
}

#[napi(object)]
pub struct ThemeFileNames {
    pub images: Vec<String>,
    pub fonts: Vec<String>,
}

#[napi(object)]
pub struct ThemeImageSize {
    pub width: u32,
    pub height: u32,
}

/// `pixels`: BGRA, rows without padding.
#[napi(object)]
pub struct ThemePixels {
    pub width: i32,
    pub height: i32,
    pub premultiplied: bool,
    pub pixels: Uint8Array,
}

/// The system's part of an import, each null or false where it does not read.
#[napi(object, object_to_js = false)]
pub struct ThemeCodec<'a> {
    pub image_size: Function<'a, String, Option<ThemeImageSize>>,
    pub font_reads: Function<'a, String, bool>,
    /// The image's bytes, and the most pixels it may have.
    pub pixels: Function<'a, FnArgs<(Uint8Array, f64)>, Option<ThemePixels>>,
    /// Whether the user has left the import: a skin's conversion ends, and leaves nothing.
    pub let_go: Function<'a, (), bool>,
}

struct Codec<'a> {
    env: Env,
    of: ThemeCodec<'a>,
}

impl Codec<'_> {
    /// [f] asked, and [read] what it answered while its handles last: they are let go of as this returns, however it
    /// does, not when the whole import ends, which would hold every picture's bytes and pixels till then.
    fn asked<A: JsValuesTupleIntoVec, R: FromNapiValue, T>(
        &self,
        f: &Function<'_, A, R>,
        args: A,
        read: impl FnOnce(R) -> Option<T>,
    ) -> Option<T> {
        self.env.run_in_scope(|| Ok(f.call(args).ok().and_then(read))).ok()?
    }
}

impl t::Codec for Codec<'_> {
    fn image_size(&self, file: &Path) -> Option<(u32, u32)> {
        self.asked(&self.of.image_size, file.to_string_lossy().into_owned(), |s| s.map(|s| (s.width, s.height)))
    }

    fn font_reads(&self, file: &Path) -> bool {
        self.asked(&self.of.font_reads, file.to_string_lossy().into_owned(), Some).unwrap_or(false)
    }

    fn let_go(&self) -> bool {
        self.asked(&self.of.let_go, (), Some).unwrap_or(false)
    }

    fn image(&self, bytes: &[u8], most: u64) -> Option<Pixels> {
        self.asked(&self.of.pixels, (Uint8Array::from(bytes.to_vec()), most as f64).into(), |p| p.map(copied))
    }
}

fn copied(p: ThemePixels) -> Pixels {
    let argb = p.pixels.as_ref().as_chunks::<4>().0.iter().map(|&[b, g, r, a]| {
        let plain = |c: u8| match a {
            0 => 0,
            255 => c,
            a if p.premultiplied => ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8,
            _ => c,
        };
        i32::from_be_bytes([a, plain(r), plain(g), plain(b)])
    });
    Pixels { width: p.width, height: p.height, argb: argb.collect() }
}

fn layouts(l: ThemeLayouts) -> t::Layouts {
    t::Layouts { texts: l.texts, made: l.made }
}

/// The file at `path` the user calls `name`, unpacked into a new directory under `themes` and checked. `builtIn`: one
/// of the app's own packs, which has a built-in's name. `userLayouts`: the boards may become the user's layouts.
#[napi(catch_unwind)]
pub fn open_theme(
    env: Env,
    path: String,
    name: String,
    themes: String,
    built_in: bool,
    user_layouts: ThemeLayouts,
    codec: ThemeCodec<'_>,
) -> Result<ThemeOpened> {
    let l = layouts(user_layouts);
    let how = t::Import { layouts: Some(&l), built_in };
    let o = t::open_here(Path::new(&path), &name, Path::new(&themes), how, &Codec { env, of: codec }).map_err(|r| {
        if let Some((why, detail)) = r.logged() {
            to_sink(Level::Warn, &format!("a skin refused: {why}"), detail);
        }
        thrown(t::said::refused_with_page(&r, &name))
    })?;
    Ok(ThemeOpened {
        said: t::said::confirm(&o, &SHOWS),
        dir: o.dir.to_string_lossy().into_owned(),
        name: o.name,
        preview: o.preview,
        from_skin: o.notes.is_some(),
        layouts: !o.made.is_empty(),
        boards: o.made.len() as u32,
    })
}

/// The theme opened in `dir` put in place, as `id` or else its name's; with `list`, its boards for the app to save as
/// the user's layouts. One at a time with `sweepThemes` and `deleteTheme`.
#[napi(catch_unwind)]
pub fn place_theme(
    dir: String,
    themes: String,
    id: Option<String>,
    list: bool,
    user_layouts: ThemeLayouts,
) -> Result<Vec<ThemeLayoutMade>> {
    let l = layouts(user_layouts);
    let (_, made) = t::place(Path::new(&themes), Path::new(&dir), id.as_deref(), list.then_some(&l)).map_err(io)?;
    Ok(made.into_iter().map(|m| ThemeLayoutMade { id: m.id, name: m.name, text: m.text, hash: m.hash }).collect())
}

/// What `openTheme` left in `dir`, not taken.
#[napi(catch_unwind)]
pub fn give_up_theme(themes: String, dir: String) {
    t::give_up(Path::new(&themes), Path::new(&dir));
}

/// What a killed import or unpacking left put right: once a process, before it opens, places or deletes any.
#[napi(catch_unwind)]
pub fn sweep_themes(themes: String) -> Result<()> {
    t::sweep(Path::new(&themes)).map_err(io)
}

#[napi(catch_unwind)]
pub fn list_themes(themes: String) -> Result<ThemePacks> {
    let all = t::list(Path::new(&themes)).map_err(io)?;
    let (packs, unread): (Vec<_>, Vec<_>) = all.into_iter().partition(|l| l.readable);
    let pack = |p: t::Listed| ThemePack {
        id: p.id,
        name: p.name,
        light: p.light,
        dark: p.dark,
        stamp: p.stamp as f64,
        info: p.info,
        preview: p.preview,
    };
    Ok(ThemePacks { packs: packs.into_iter().map(pack).collect(), unread: unread.into_iter().map(|l| l.id).collect() })
}

#[napi(catch_unwind)]
pub fn delete_theme(themes: String, id: String) -> Result<()> {
    t::delete(Path::new(&themes), &id).map_err(io)
}

/// The theme in `dir` as a `.theme` at `out`; on failure `out` is gone.
#[napi(catch_unwind)]
pub fn export_theme(dir: String, out: String) -> Result<()> {
    t::export(Path::new(&dir), Path::new(&out)).map_err(io)
}

/// What the system must open before the theme staged in `dir` is restored; null where it does not read.
#[napi(catch_unwind)]
pub fn theme_file_names(dir: String) -> Option<ThemeFileNames> {
    t::file_names(Path::new(&dir)).map(|f| ThemeFileNames { images: f.images, fonts: f.fonts })
}

#[napi(object)]
pub struct ThemeVersions {
    pub name: String,
    pub light: bool,
    pub dark: bool,
}

/// The name and versions of the theme.xml `text`; null where it does not read.
#[napi(catch_unwind)]
pub fn theme_versions(text: String) -> Option<ThemeVersions> {
    t::versions(&text).map(|(name, light, dark)| ThemeVersions { name, light, dark })
}

/// One drawing of a theme in the app before it is taken (`themeTrials`).
#[napi(object)]
pub struct ThemeTrial {
    pub board: String,
    pub env: String,
    pub pressed: bool,
    /// the board's long-press lists too
    pub lists: bool,
}

/// All the keyboard draws of a theme's version, in vp upright and turned: `youmo_themes::trial`.
#[napi(catch_unwind)]
pub fn theme_trials(
    width: f64,
    height: f64,
    turned_width: f64,
    turned_height: f64,
    density: f64,
    dark: bool,
) -> Vec<ThemeTrial> {
    let room = |width, height| t::trial::Room { width, height };
    let all = t::trial::trials(room(width, height), room(turned_width, turned_height), density, dark);
    all.into_iter()
        .map(|x| ThemeTrial { board: x.board.into(), env: x.env, pressed: x.pressed, lists: x.lists })
        .collect()
}

/// The texts of a pressed key's bubble the app tries.
#[napi(catch_unwind)]
pub fn theme_trial_bubbles() -> Vec<String> {
    t::trial::BUBBLES.iter().map(|b| b.to_string()).collect()
}

/// The settings follow_system_dark_mode, light_mode_theme, dark_mode_theme and normal_mode_theme, and the three's
/// `_kept`; none: not set.
#[napi(object)]
pub struct ThemeSlots {
    pub follow: Option<bool>,
    pub light: Option<String>,
    pub dark: Option<String>,
    pub normal: Option<String>,
    pub light_kept: Option<bool>,
    pub dark_kept: Option<bool>,
    pub normal_kept: Option<bool>,
}

/// The theme the keyboard draws: `name` as the setting names it without its version (`user:<id>`, a built-in's id),
/// `dir` its pack's ('' for one the engine has), `key` that pack as it is now ('' for none).
#[napi(object)]
pub struct ThemeShown {
    pub name: String,
    pub dark: bool,
    pub dir: String,
    pub key: String,
}

/// The theme the settings show in the system's light or dark, in the data directory `home`: not one that is not
/// there, does not read, or ended the keyboard twice (`stoppedThemes`).
#[napi(catch_unwind)]
pub fn theme_shown(home: String, slots: ThemeSlots, system_dark: bool) -> ThemeShown {
    let slots = t::Slots {
        follow: slots.follow,
        light: slots.light,
        dark: slots.dark,
        normal: slots.normal,
        light_kept: slots.light_kept.unwrap_or(false),
        dark_kept: slots.dark_kept.unwrap_or(false),
        normal_kept: slots.normal_kept.unwrap_or(false),
    };
    let s = crate::theme_shown::shown(Path::new(&home), &slots, system_dark);
    ThemeShown { name: s.name, dark: s.dark, dir: s.dir, key: s.key }
}

/// The keys of the themes the keyboard ended drawing, twice in a row each: not shown until `settleThemes`.
#[napi(catch_unwind)]
pub fn stopped_themes(home: String) -> Vec<String> {
    guard::stopped(Path::new(&home), guard::KEYBOARD)
}

/// The user was told of `keys`.
#[napi(catch_unwind)]
pub fn settle_themes(home: String, keys: Vec<String>) -> Result<()> {
    guard::settle(Path::new(&home), guard::KEYBOARD, &keys).map_err(io)
}

/// The theme a key is of, as a setting names it.
#[napi(catch_unwind)]
pub fn theme_key_name(key: String) -> String {
    guard::name_of(&key).to_string()
}

/// The keyboard's alone, made once its data directory `home` is found: a mark it finds there is of a keyboard that
/// ended drawing (in the app it would be of one drawing now). `picture`: of the themes' moving pictures.
#[napi]
pub struct ThemeGuard {
    guard: Mutex<Guard>,
    home: String,
    name: &'static str,
}

#[napi]
impl ThemeGuard {
    #[napi(constructor, catch_unwind)]
    pub fn new(home: String, picture: bool) -> Self {
        let (name, most) =
            if picture { (guard::PICTURE, guard::PICTURE_MOST) } else { (guard::KEYBOARD, guard::KEYBOARD_MOST) };
        ThemeGuard { guard: Mutex::new(Guard::new(Path::new(&home), name, most)), home, name }
    }

    /// Whether `key` ended the keyboard too often to be begun again.
    #[napi(catch_unwind)]
    pub fn stopped(&self, key: String) -> bool {
        guard::stopped(Path::new(&self.home), self.name).contains(&key)
    }

    fn held<T>(&self, f: impl FnOnce(&mut Guard) -> T) -> T {
        f(&mut self.guard.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Before any file of the pack `key` is read, the screen turned or not; whether its first frame is to be waited
    /// for, then `drew`.
    #[napi(catch_unwind)]
    pub fn begin(&self, key: String, landscape: bool) -> bool {
        self.held(|g| g.begin(&key, landscape))
    }

    /// What was begun is on the screen.
    #[napi(catch_unwind)]
    pub fn drew(&self) {
        self.held(Guard::drew);
    }

    /// Hidden, or another shown, before that; whether one was begun.
    #[napi(catch_unwind)]
    pub fn hidden(&self) -> bool {
        self.held(Guard::hidden)
    }
}

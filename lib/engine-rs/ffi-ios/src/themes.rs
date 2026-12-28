//! Themes for Swift: `youmo-themes` through UniFFI, its sentences those of an iPhone's keyboard.

use crate::panics::calm;
use crate::{TypingError, failed};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use youmo_scene::built_in;
use youmo_scene::skin::pixels::Pixels;
use youmo_themes as t;
use youmo_themes::guard::{self, Guard};
use youmo_typist::typist::{Level, to_sink};

const SHOWS: t::said::Shows =
    t::said::Shows {
        keyboard: "iPhone 键盘", picture: false, sounds: true, pet: true, effects: true, no_boards: &[]
    };

/// An image's pixels, RGBA, not premultiplied, row by row.
#[derive(uniffi::Record)]
pub struct ThemePixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// What an import asks of Swift, called on a thread of Rust's.
#[uniffi::export(with_foreign)]
pub trait ThemeCodec: Send + Sync {
    /// Whether the system opens the file at [path].
    fn image_opens(&self, path: String) -> bool;

    fn font_reads(&self, path: String) -> bool;

    /// nil: no image, or one past [most] pixels (by its header, before decoding).
    fn image(&self, bytes: Vec<u8>, most: u64) -> Option<ThemePixels>;

    /// Whether the user has left the import: a skin's conversion ends, and leaves nothing.
    fn let_go(&self) -> bool;
}

struct Codec(Arc<dyn ThemeCodec>);

impl t::Codec for Codec {
    fn image_size(&self, file: &Path) -> Option<(u32, u32)> {
        // its size is checked by its header already
        self.0.image_opens(file.to_string_lossy().into_owned()).then_some((1, 1))
    }

    fn font_reads(&self, file: &Path) -> bool {
        self.0.font_reads(file.to_string_lossy().into_owned())
    }

    fn let_go(&self) -> bool {
        self.0.let_go()
    }

    fn image(&self, bytes: &[u8], most: u64) -> Option<Pixels> {
        let p = self.0.image(bytes.to_vec(), most)?;
        // the pixels Swift decoded are those it says, or none: a short list would be read past its size
        let (width, height) = (i32::try_from(p.width).ok()?, i32::try_from(p.height).ok()?);
        if p.rgba.len() as u64 != u64::from(p.width) * u64::from(p.height) * 4 {
            return None;
        }
        let argb = p.rgba.as_chunks::<4>().0.iter().map(|c| i32::from_be_bytes([c[3], c[0], c[1], c[2]])).collect();
        Some(Pixels { width, height, argb })
    }
}

/// A theme read and checked, not yet one of the user's ([Themes::place]); [said] what the import asks with.
#[derive(uniffi::Record)]
pub struct ThemeOpened {
    pub id: String,
    pub name: String,
    /// where it waits: to be placed, or given up
    pub dir: String,
    pub said: String,
    /// its boards may become the user's layouts, as [said] tells
    pub layouts: bool,
    /// How many of them; fewer written ([Themes::place]) is to be told.
    pub boards: u32,
    /// Another input method's skin: its boards are taken only where the user ticks 一起导入.
    pub skin: bool,
}

#[derive(uniffi::Record)]
pub struct UserTheme {
    pub id: String,
    pub name: String,
    pub light: bool,
    pub dark: bool,
    pub readable: bool,
    /// the keyboard may draw it: [Themes::ready] was said of it
    pub drawn: bool,
    /// this copy of it, as [Themes::ended] names one: another once imported anew
    pub key: String,
    /// 信息: author, version, licence, format, a line each; empty where it does not read
    pub info: String,
}

/// What the keyboard draws of a theme, by their names in it.
#[derive(uniffi::Record)]
pub struct ThemeToDraw {
    pub light: bool,
    pub dark: bool,
    pub images: Vec<String>,
    /// of [images], each version's
    pub light_images: Vec<String>,
    pub dark_images: Vec<String>,
    pub stickers: Vec<String>,
    pub icons: Vec<String>,
    pub effects: Vec<String>,
    pub fonts: Vec<String>,
}

/// The copy of an image the keyboard draws, by the image's name and its own size; the copy's path by its place in the
/// list ([theme_copy_name]).
#[derive(uniffi::Record)]
pub struct ThemeCopy {
    pub file: String,
    pub width: u32,
    pub height: u32,
}

/// The theme the keyboard draws; [copies] by the image's name.
#[derive(uniffi::Record)]
pub struct ThemeShown {
    pub id: String,
    pub user: bool,
    /// of a user's: the theme as it is now, for [ThemeGuard]
    pub key: String,
    pub dark: bool,
    pub copies: HashMap<String, ThemeDrawn>,
}

#[derive(uniffi::Record)]
pub struct ThemeDrawn {
    /// in the theme's directory
    pub path: String,
    pub width: u32,
    pub height: u32,
}

/// The settings follow_system_dark_mode, light_mode_theme, dark_mode_theme and normal_mode_theme, and the three's
/// `_kept`; nil: not set.
#[derive(uniffi::Record)]
pub struct ThemeSlots {
    pub follow: Option<bool>,
    pub light: Option<String>,
    pub dark: Option<String>,
    pub normal: Option<String>,
    #[uniffi(default = false)]
    pub light_kept: bool,
    #[uniffi(default = false)]
    pub dark_kept: bool,
    #[uniffi(default = false)]
    pub normal_kept: bool,
}

/// A theme picked, as each of the two settings names it.
#[derive(uniffi::Record)]
pub struct ThemePick {
    pub light: String,
    pub dark: String,
}

#[derive(uniffi::Record)]
pub struct BuiltInTheme {
    pub id: String,
    pub name: String,
    pub light: bool,
    pub dark: bool,
}

/// The user's themes in [home]'s `themes/`. [open], [place], [delete] and [sweep] one at a time, off the main thread.
#[derive(uniffi::Object)]
pub struct Themes {
    home: PathBuf,
    // the keyboard's ([Themes::keyboard])
    own: Option<PathBuf>,
    themes: PathBuf,
}

fn io(e: std::io::Error) -> TypingError {
    failed(t::said::io(&e))
}

#[uniffi::export]
impl Themes {
    #[uniffi::constructor]
    pub fn new(home: String) -> Arc<Self> {
        let home = PathBuf::from(home);
        Arc::new(Themes { themes: home.join("themes"), home, own: None })
    }

    /// The keyboard's, with its [own] directory (ThemeGuard::keyboard's).
    #[uniffi::constructor]
    pub fn keyboard(home: String, own: String) -> Arc<Self> {
        let home = PathBuf::from(home);
        Arc::new(Themes { themes: home.join("themes"), home, own: Some(own.into()) })
    }

    /// The theme or skin at [path], named [name] by who gave it.
    pub fn open(&self, path: String, name: String, codec: Arc<dyn ThemeCodec>) -> Result<ThemeOpened, TypingError> {
        let l = crate::layouts_door::theme_layouts(&self.home).map_err(io)?;
        let how = t::Import { layouts: Some(&l), built_in: false };
        let o = t::open(Path::new(&path), &name, &self.themes, how, &Codec(codec)).map_err(|r| {
            if let Some((why, detail)) = r.logged() {
                to_sink(Level::Warn, &format!("a skin refused: {why}"), detail);
            }
            failed(t::said::refused(&r, &name))
        })?;
        Ok(ThemeOpened {
            // 布局 is a settings row of its own on iOS, not under 外观
            said: t::said::confirm(&o, &SHOWS).replace("外观 → 布局", "设置 → 布局"),
            layouts: !o.made.is_empty(),
            boards: o.made.len() as u32,
            skin: o.notes.is_some(),
            id: o.id,
            name: o.name,
            dir: o.dir.to_string_lossy().into_owned(),
        })
    }

    /// What [open] left in [dir] made one of the user's, in the place of one of its name; with [layouts], its boards
    /// made the user's layouts too (the ids written; those past the list's room left out).
    pub fn place(&self, dir: String, layouts: bool) -> Result<Vec<String>, TypingError> {
        let l = layouts.then(|| crate::layouts_door::theme_layouts(&self.home)).transpose().map_err(io)?;
        let (_, made) = t::place(&self.themes, Path::new(&dir), None, l.as_ref()).map_err(io)?;
        match l {
            Some(l) => crate::layouts_door::keep_theme_layouts(&self.home, l, made).map_err(io),
            None => Ok(vec![]),
        }
    }

    pub fn give_up(&self, dir: String) {
        t::give_up(&self.themes, Path::new(&dir));
    }

    /// At the app's start: what was left of an import.
    pub fn sweep(&self) -> Result<(), TypingError> {
        t::sweep(&self.themes).map_err(io)
    }

    pub fn list(&self) -> Result<Vec<UserTheme>, TypingError> {
        let one = |l: t::Listed| UserTheme {
            key: guard::key(&format!("user:{}", l.id), &self.themes.join(&l.id)),
            id: l.id,
            name: l.name,
            light: l.light,
            dark: l.dark,
            readable: l.readable,
            drawn: l.drawn,
            info: l.info,
        };
        Ok(t::list(&self.themes).map_err(io)?.into_iter().map(one).collect())
    }

    pub fn delete(&self, id: String) -> Result<(), TypingError> {
        t::delete(&self.themes, &id).map_err(io)
    }

    pub fn export(&self, id: String, out: String) -> Result<(), TypingError> {
        t::export(&self.dir(&id)?, Path::new(&out)).map_err(io)
    }

    /// The theme the settings show in the system's light or dark; not one that ended the keyboard ([ended]).
    pub fn shown(&self, slots: ThemeSlots, system_dark: bool) -> ThemeShown {
        calm(
            || ThemeShown {
                id: "pixel".into(),
                user: false,
                key: String::new(),
                dark: system_dark,
                copies: HashMap::new(),
            },
            || {
                let stopped = match &self.own {
                    Some(own) => guard::stopped_here(&self.home, own, guard::KEYBOARD, |name| {
                        let chosen =
                            |s: &Option<String>| s.as_deref().is_some_and(|s| t::named(s).0 == t::named(name).0);
                        [&slots.light, &slots.dark, &slots.normal].into_iter().any(chosen)
                    }),
                    None => guard::stopped(&self.home, guard::KEYBOARD),
                };
                let key = |id: &str| guard::key(&format!("user:{id}"), &self.themes.join(id));
                let drawn = |id: &str| {
                    (youmo_backup::valid_id(id) && (stopped.is_empty() || !stopped.contains(&key(id))))
                        .then(|| t::drawn(&self.themes.join(id)))
                        .flatten()
                };
                let slots = t::Slots {
                    follow: slots.follow,
                    light: slots.light,
                    dark: slots.dark,
                    normal: slots.normal,
                    light_kept: slots.light_kept,
                    dark_kept: slots.dark_kept,
                    normal_kept: slots.normal_kept,
                };
                // the built-in packs are in the keyboard's bundle, and not guarded
                let s = t::shown(&slots, system_dark, |id, user| {
                    if user { drawn(id).map(|d| (d.light, d.dark)) } else { t::built_in(id) }
                });
                let copies = s.user.then(|| drawn(&s.id)).flatten().map(|d| d.copies).unwrap_or_default();
                let copy = |(i, c): (usize, t::Copy)| {
                    (c.file, ThemeDrawn { path: t::copy_name(i), width: c.width, height: c.height })
                };
                ThemeShown {
                    key: if s.user { key(&s.id) } else { String::new() },
                    id: s.id,
                    user: s.user,
                    dark: s.dark,
                    copies: copies.into_iter().enumerate().map(copy).collect(),
                }
            },
        )
    }

    /// The keys of the themes the keyboard ended drawing, twice in a row each: not shown until [settle].
    pub fn ended(&self) -> Vec<String> {
        guard::stopped(&self.home, guard::KEYBOARD)
    }

    /// The user was told of [keys].
    pub fn settle(&self, keys: Vec<String>) -> Result<(), TypingError> {
        guard::settle(&self.home, guard::KEYBOARD, &keys).map_err(io)
    }

    /// Whether the keyboard's copies of a theme not imported here may be made: no, once that ended the app twice. Then
    /// [tried], made or not.
    pub fn may_try(&self, id: String) -> Result<bool, TypingError> {
        t::may_try(&self.dir(&id)?).map_err(io)
    }

    pub fn tried(&self, id: String) {
        if let Ok(dir) = self.dir(&id) {
            _ = t::tried(&dir);
        }
    }

    /// The copies of [id] cannot be made, for [why]: not tried again, said instead ([refusal]), until another rule.
    pub fn refuse(&self, id: String, why: String) {
        if let Ok(dir) = self.dir(&id) {
            _ = t::refuse(&dir, &why);
        }
    }

    /// Why the copies of [id] could not be made, where [refuse] said so under this rule.
    pub fn refusal(&self, id: String) -> Option<String> {
        t::refusal(&self.dir(&id).ok()?)
    }
}

impl Themes {
    // ids come from Swift and from restored settings: never a path out of `themes`
    fn dir(&self, id: &str) -> Result<PathBuf, TypingError> {
        if !youmo_backup::valid_id(id) {
            return Err(failed("没有这个主题".into()));
        }
        Ok(self.themes.join(id))
    }
}

/// A process that ended drawing a theme does not go on ending: `youmo_themes::guard`, made as the process starts.
#[derive(uniffi::Object)]
pub struct ThemeGuard {
    home: PathBuf,
    name: String,
    guard: Mutex<Guard>,
}

impl ThemeGuard {
    fn of(home: String, name: &str, most: u32) -> Arc<Self> {
        let home = PathBuf::from(home);
        let guard = Mutex::new(Guard::new(&home, name, most));
        Arc::new(ThemeGuard { home, name: name.into(), guard })
    }

    fn held<T>(&self, f: impl FnOnce(&mut Guard) -> T) -> T {
        f(&mut self.guard.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

#[uniffi::export]
impl ThemeGuard {
    /// The keyboard's, in the App Group [home], or in its [own] directory while it may not write there.
    #[uniffi::constructor]
    pub fn keyboard(home: String, own: String) -> Arc<Self> {
        let at = guard::marks(Path::new(&home), Path::new(&own), guard::KEYBOARD);
        Self::of(at.to_string_lossy().into_owned(), guard::KEYBOARD, guard::KEYBOARD_MOST)
    }

    /// The theme page's, in a directory of the app's: each card is drawn at once, so one end is the theme's.
    #[uniffi::constructor]
    pub fn cards(home: String) -> Arc<Self> {
        Self::of(home, "theme-card", 1)
    }

    /// Before any file of the theme [key] is read, the screen turned or not; whether its first frame is to be waited
    /// for, then [drew].
    pub fn begin(&self, key: String, landscape: bool) -> bool {
        calm(|| false, || self.held(|g| g.begin(&key, landscape)))
    }

    /// What was begun is on the screen.
    pub fn drew(&self) {
        calm(
            || {},
            || {
                self.held(Guard::drew);
            },
        )
    }

    /// Hidden, or another shown, before that; whether one was begun, to be begun again when shown.
    pub fn hidden(&self) -> bool {
        calm(|| false, || self.held(Guard::hidden))
    }

    pub fn stopped(&self, key: String) -> bool {
        guard::stopped(&self.home, &self.name).contains(&key)
    }
}

/// The id of the theme [key] is of.
#[uniffi::export]
pub fn theme_key_id(key: String) -> String {
    t::named(guard::name_of(&key)).0.to_string()
}

/// One drawing of a theme in the app before it is taken ([theme_trials]).
#[derive(uniffi::Record)]
pub struct ThemeTrial {
    pub board: String,
    pub env: String,
    pub pressed: bool,
    /// the board's long-press lists too
    pub lists: bool,
}

/// All the keyboard draws of a theme's version, in points upright and turned: `youmo_themes::trial`.
#[uniffi::export]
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
#[uniffi::export]
pub fn theme_trial_bubbles() -> Vec<String> {
    t::trial::BUBBLES.iter().map(|b| b.to_string()).collect()
}

/// nil for a theme that does not read. [dir]: a theme's, the user's or not yet.
#[uniffi::export]
pub fn theme_to_draw(dir: String) -> Option<ThemeToDraw> {
    let d = t::to_draw(Path::new(&dir)).ok()??;
    Some(ThemeToDraw {
        light: d.light,
        dark: d.dark,
        images: d.images,
        light_images: d.light_images,
        dark_images: d.dark_images,
        stickers: d.stickers,
        icons: d.icons,
        effects: d.effects,
        fonts: d.fonts,
    })
}

#[uniffi::export]
pub fn theme_copy_name(i: u32) -> String {
    t::copy_name(i as usize)
}

/// The copies of [dir]'s images are made: the keyboard may draw the theme.
#[uniffi::export]
pub fn theme_ready(dir: String, light: bool, dark: bool, copies: Vec<ThemeCopy>) -> Result<(), TypingError> {
    let copies = copies.into_iter().map(|c| t::Copy { file: c.file, width: c.width, height: c.height }).collect();
    t::ready(Path::new(&dir), &t::Drawn { light, dark, copies }).map_err(io)
}

#[uniffi::export]
pub fn theme_picked(id: String, user: bool, light: bool, dark: bool) -> ThemePick {
    let (light, dark) = t::picked(&id, user, (light, dark));
    ThemePick { light, dark }
}

/// What `<the setting>_kept` is written with a setting's choice.
#[uniffi::export]
pub fn theme_kept(slot: String) -> bool {
    t::kept(&slot)
}

/// The id of the user's theme a setting names; nil for a built-in or none.
#[uniffi::export]
pub fn theme_user_id(slot: String) -> Option<String> {
    calm(
        || None,
        || {
            let (id, user, _) = t::named(&slot);
            user.then(|| id.to_string())
        },
    )
}

#[uniffi::export]
pub fn built_in_themes() -> Vec<BuiltInTheme> {
    let one =
        |b: &t::BuiltIn| BuiltInTheme { id: b.id.to_string(), name: b.name.to_string(), light: b.light, dark: b.dark };
    t::BUILT_IN.iter().map(one).collect()
}

/// A built-in theme's or layout's file where the engine has it (not a pack's).
#[uniffi::export]
pub fn built_in_theme_text(id: String) -> Option<String> {
    calm(|| None, || built_in::theme(&id).map(String::from))
}

#[uniffi::export]
pub fn built_in_layout_text(id: String) -> Option<String> {
    built_in::layout(&id).map(String::from)
}

/// The Android version whose themes, layouts and settings this build reads, as a backup's `app_version` wants it.
#[uniffi::export]
pub fn reads_app_version() -> String {
    t::APP_VERSION.to_string()
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    use std::fs;

    struct Plain;

    impl ThemeCodec for Plain {
        fn image_opens(&self, _: String) -> bool {
            false
        }
        fn let_go(&self) -> bool {
            false
        }
        fn font_reads(&self, _: String) -> bool {
            false
        }
        fn image(&self, _: Vec<u8>, _: u64) -> Option<ThemePixels> {
            None
        }
    }

    // @Uat("ST-205")
    #[test]
    fn a_skins_keys_are_said_to_be_left_out() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("my.trime.yaml");
        let row = |r: &str| r.chars().map(|c| format!("      - {{click: {c}}}\n")).collect::<String>();
        let key = |k: &str, w: u32| format!("      - {{click: {k}, width: {w}}}\n");
        let rows = [
            row("qwertyuiop"),
            "      - {width: 5}\n".into(),
            row("asdfghjkl"),
            "      - {width: 5}\n".into(),
            key("Shift_L", 15),
            row("zxcvbnm"),
            key("BackSpace", 15),
            key("space", 70),
            key("Return", 30),
        ];
        let yaml = format!(
            "config_version: \"1\"\nname: 我的同文\nstyle:\n  color_scheme: day\npreset_color_schemes:\n  day:\n    \
             back_color: 0xEEEEEE\n    key_back_color: 0xFFFFFF\n    key_text_color: 0x202020\npreset_keyboards:\n  \
             default:\n    width: 10\n    keys:\n{}",
            rows.concat()
        );
        fs::write(&file, yaml).unwrap();
        let themes = Themes::new(home.path().to_string_lossy().into_owned());
        let o = themes.open(file.to_string_lossy().into_owned(), "my.trime.yaml".into(), Arc::new(Plain)).unwrap();
        assert!(o.skin && o.layouts && o.said.contains("勾上「一起导入」"), "{}", o.said);
        assert_eq!(themes.place(o.dir, false).unwrap(), Vec::<String>::new(), "left where not ticked");
        assert!(!home.path().join("layouts").exists());
        let o = themes.open(file.to_string_lossy().into_owned(), "my.trime.yaml".into(), Arc::new(Plain)).unwrap();
        let ids = themes.place(o.dir, true).unwrap();
        assert_eq!(ids.len(), 1);
        assert!(home.path().join(format!("layouts/{}.xml", ids[0])).is_file());
    }

    #[test]
    fn a_themes_boards_become_the_users_layouts_and_its_own_are_replaced_on_the_next_import() {
        let home = tempfile::tempdir().unwrap();
        let src = home.path().join("src");
        fs::create_dir_all(src.join("layouts")).unwrap();
        let theme = built_in::theme("pixel").unwrap().replacen("name=\"pixel\"", "name=\"boards\"", 1);
        fs::write(src.join("theme.xml"), theme).unwrap();
        fs::write(src.join("layouts/qwerty.xml"), built_in::layout("qwerty").unwrap()).unwrap();
        let file = home.path().join("boards.theme");
        t::export(&src, &file).unwrap();
        let themes = Themes::new(home.path().to_string_lossy().into_owned());
        let import = || {
            let o = themes.open(file.to_string_lossy().into_owned(), "boards.theme".into(), Arc::new(Plain)).unwrap();
            assert!(o.layouts && o.said.contains("这个主题带 1 个布局"), "{}", o.said);
            themes.place(o.dir, o.layouts).unwrap()
        };
        let ids = import();
        assert_eq!(ids.len(), 1);
        assert!(home.path().join(format!("layouts/{}.xml", ids[0])).is_file());
        assert_eq!(import(), ids, "its own replaced, no second");
        let o = themes.open(file.to_string_lossy().into_owned(), "boards.theme".into(), Arc::new(Plain)).unwrap();
        assert_eq!(themes.place(o.dir, false).unwrap(), Vec::<String>::new(), "not asked for");
    }

    struct Short;

    impl ThemeCodec for Short {
        fn image_opens(&self, _: String) -> bool {
            true
        }
        fn let_go(&self) -> bool {
            false
        }
        fn font_reads(&self, _: String) -> bool {
            false
        }
        fn image(&self, _: Vec<u8>, _: u64) -> Option<ThemePixels> {
            Some(ThemePixels { width: 2, height: 2, rgba: vec![0; 4] })
        }
    }

    #[test]
    fn pixels_fewer_than_swift_said_are_no_image() {
        use t::Codec as _;
        assert!(Codec(Arc::new(Short)).image(&[], 16).is_none());
    }

    #[test]
    fn an_id_that_is_a_path_reaches_nothing_out_of_themes() {
        let home = tempfile::tempdir().unwrap();
        let out = home.path().join("x");
        fs::create_dir_all(&out).unwrap();
        // what the door would read, remove or write over were the id taken as a path
        t::refuse(&out, "before").unwrap();
        let before = || fs::read_dir(&out).unwrap().map(|f| fs::read(f.unwrap().path()).unwrap()).collect::<Vec<_>>();
        let was = before();
        // `..` resolves only through a directory that is there
        fs::create_dir_all(home.path().join("app/themes")).unwrap();
        let themes = Themes::new(home.path().join("app").to_string_lossy().into_owned());
        let id = || "../../x".to_string();
        assert!(themes.may_try(id()).is_err());
        assert!(themes.export(id(), home.path().join("x.theme").to_string_lossy().into_owned()).is_err());
        themes.tried(id());
        themes.refuse(id(), "why".into());
        assert_eq!(themes.refusal(id()), None);
        assert_eq!(before(), was, "nothing written beside the themes");
        assert!(!home.path().join("x.theme").exists());
    }
}

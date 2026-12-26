//! The Scene as bytes for a platform's painter (engine-binding's `SceneBytes`, HarmonyOS's reader): a theme and a
//! layout given once as their files' text and read on the thread that builds, the text sizes a build lacks asked back
//! and told in batches. Each binding (uniffi, N-API) wraps these, so the bytes are one encoding.
use crate::canvas::cell_layout;
use crate::engine::bar_look::{BarLook, Base, over};
use crate::engine::env::{Env, KeyStyleOver};
use crate::engine::measure::{Material, TextMeasurer, TextMetrics};
use crate::engine::popups::{FitWords, MenuCell, PopupKeys, PopupMotion};
use crate::engine::scene_builder::SceneBuilder;
use crate::json::env_json;
use crate::kt::{OMap, oget};
use crate::layout::model::{Fragment, KeyAttrs, Layout};
use crate::layout::{reader, user};
use crate::parsed::{Parsed, Problem};
use crate::scene::{KeyEffect, KeyNode, KeyState, MarkFate, Op, Scene, SlotNode};
use crate::shape::{PathOp, Rect, Shape};
use crate::theme::cascade::Cascades;
use crate::theme::model::{Style, SystemColors};
use crate::theme::pack_check::legible;
use crate::theme::reader::theme as read_theme;
use crate::theme::{Argb, Theme, Transition};
use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// The bytes' first: SceneBytes refuses any other, so the two sides changed apart fail loudly.
pub const FORMAT: u8 = 2;

// a theme's or layout's read kept per thread (Rc inside, so not Send): the last few, as the app keeps its own
const KEPT_THEMES: usize = 4;
const KEPT_LAYOUTS: usize = 16;
// a measurer's sizes kept across scenes (Shift's rebuild measures the same labels); emptied whole past this once a
// scene is made, never between the builds of one (they would ask again for what was told)
pub const KEPT_SIZES: usize = 4096;

/// A theme as its file's text (ThemeWriter's), the version drawn and the system's colours its `system()` takes;
/// [files_in] a pack's directory, its files named by their paths there (a path is not a name a theme file may give).
pub struct ThemeText {
    id: u64,
    text: String,
    dark: bool,
    system: SystemColors,
    files_in: Option<String>,
}

impl ThemeText {
    pub fn new(text: String, dark: bool, system: SystemColors, files_in: Option<String>) -> Self {
        ThemeText { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), text, dark, system, files_in }
    }
}

/// A layout and the fragments it includes, each as its file's text (LayoutWriter's), or a key cell's one key.
pub struct LayoutText {
    id: u64,
    source: LayoutSource,
}

enum LayoutSource {
    Text { layout: String, fragments: HashMap<String, String> },
    // a file of the user's, drawn as `layout::user` holds it
    User(String),
    // read already: a theme's board with the app's key data on it, or a panel's rows put together
    Read(Box<LayoutRead>),
    // made, not read: no file could say a literal `{` or a size of many decimals, which a grid's cell may have
    Cell(Box<Result<KeyAttrs, Vec<Problem>>>),
}

impl LayoutText {
    pub fn new(layout: String, fragments: HashMap<String, String>) -> Self {
        LayoutText { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), source: LayoutSource::Text { layout, fragments } }
    }

    /// A layout of the user's, its file's text.
    pub fn user(text: String) -> Self {
        LayoutText { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), source: LayoutSource::User(text) }
    }

    /// One read already, with the fragments it includes.
    pub fn read(layout: Layout, fragments: OMap<String, Fragment>) -> Self {
        let source = LayoutSource::Read(Box::new((layout, fragments)));
        LayoutText { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), source }
    }

    /// Kotlin `SceneKeyCell.build`'s layout of [attrs].
    pub fn cell(attrs: Result<KeyAttrs, Vec<Problem>>) -> Self {
        LayoutText { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), source: LayoutSource::Cell(Box::new(attrs)) }
    }
}

/// A text a build asks to be measured: its text, font, weight, size and letter spacing (0: none), the sizes'
/// bits for the floats.
pub type SizeKey = (String, String, i32, u64, u64);

/// The platform's text sizes, told in batches (a build answers what it lacks) rather than asked one by one: a
/// callback each would cross the binding per text.
#[derive(Default)]
pub struct Sizes {
    known: Mutex<HashMap<SizeKey, TextMetrics>>,
    // the most kept after a scene: a keyboard that needs more than the cap by itself (300 keys) would else measure
    // every text again each build. 0: emptied, the next scene made says what it needs
    room: AtomicUsize,
}

impl Sizes {
    /// Kotlin `TextMeasurer.measure`'s answers: (text, font, weight, size, letter spacing) and what it measured.
    pub fn tell(&self, sizes: impl IntoIterator<Item = ((String, String, i32, f64, f64), TextMetrics)>) {
        let mut known = self.known.lock().unwrap_or_else(|e| e.into_inner());
        for ((text, font, weight, size, spacing), m) in sizes {
            known.insert((text, font, weight, size.to_bits(), spacing.to_bits()), m);
        }
    }
}

/// One build's measurer: what is not known yet is noted and measured as nothing, the build then thrown away.
struct Asking<'a> {
    known: &'a Sizes,
    lacking: RefCell<Vec<SizeKey>>,
}

impl Asking<'_> {
    fn sized(&self, text: &str, font: &str, weight: i32, size: f64, spacing: f64) -> TextMetrics {
        let key = (text.to_owned(), font.to_owned(), weight, size.to_bits(), spacing.to_bits());
        if let Some(m) = self.known.known.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
            return *m;
        }
        let mut lacking = self.lacking.borrow_mut();
        if !lacking.contains(&key) {
            lacking.push(key);
        }
        TextMetrics { advance: 0.0, ink: Rect::new(0.0, 0.0, 0.0, 0.0), top: 0.0, bottom: 0.0 }
    }
}

impl TextMeasurer for Asking<'_> {
    fn measure(&self, text: &str, font: &str, weight: i32, size: f64) -> TextMetrics {
        self.sized(text, font, weight, size, 0.0)
    }

    fn measure_spaced(&self, text: &str, font: &str, weight: i32, size: f64, letter_spacing: f64) -> TextMetrics {
        self.sized(text, font, weight, size, letter_spacing)
    }
}

struct ThemeRead {
    theme: Rc<Theme>,
    cascades: Cascades,
}

type LayoutRead = (Layout, OMap<String, Fragment>);
type Kept<T> = RefCell<Vec<(u64, Rc<Result<T, Vec<Problem>>>)>>;

thread_local! {
    static THEMES: Kept<ThemeRead> = const { RefCell::new(Vec::new()) };
    static LAYOUTS: Kept<LayoutRead> = const { RefCell::new(Vec::new()) };
    // the environment last asked of, as text and whether a pack's theme is drawn: each key's bubble asks of its board's
    static LAST_ENV: RefCell<Option<(String, bool, Rc<Env>)>> = const { RefCell::new(None) };
    // the theme and environment last asked of, and its popups' motions in [POPUPS]' order
    static MOTIONS: RefCell<Option<(u64, Rc<Env>, PopupMotions)>> = const { RefCell::new(None) };
}

const POPUPS: [&str; 3] = ["preview", "popup", "menu"];

type PopupMotions = [Option<PopupMotion>; 3];

// a megabyte once its boards are drawn, which none asks for again. Let go of on the thread that drew by it; dropped on
// another, it goes as later ones push it out
impl Drop for ThemeText {
    fn drop(&mut self) {
        let_go(&THEMES, self.id);
    }
}

impl Drop for LayoutText {
    fn drop(&mut self) {
        let_go(&LAYOUTS, self.id);
    }
}

fn let_go<T>(of: &'static std::thread::LocalKey<Kept<T>>, id: u64) {
    // no table: the thread is ending
    let gone = of.try_with(|v| {
        let mut v = v.try_borrow_mut().ok()?;
        let i = v.iter().position(|(k, _)| *k == id)?;
        Some(v.remove(i))
    });
    drop(gone);
}

fn kept<T>(
    of: &'static std::thread::LocalKey<Kept<T>>,
    id: u64,
    max: usize,
    read: impl FnOnce() -> Result<T, Vec<Problem>>,
) -> Rc<Result<T, Vec<Problem>>> {
    if let Some(r) = of.with_borrow_mut(|v| {
        let i = v.iter().position(|(k, _)| *k == id)?;
        let e = v.remove(i);
        let r = e.1.clone();
        v.push(e);
        Some(r)
    }) {
        return r;
    }
    let r = Rc::new(read());
    of.with_borrow_mut(|v| {
        if v.len() >= max {
            v.remove(0);
        }
        v.push((id, r.clone()));
    });
    r
}

fn env_read(text: &str, pack: bool) -> Result<Rc<Env>, Vec<Problem>> {
    let last = |last: &Option<(String, bool, Rc<Env>)>| match last {
        Some((of, p, env)) if *p == pack && of == text => Some(env.clone()),
        _ => None,
    };
    if let Some(env) = LAST_ENV.with_borrow(last) {
        return Ok(env);
    }
    let mut env = problems(env_json::read(text))?;
    flat_by_choice(&mut env, pack);
    let env = Rc::new(env);
    LAST_ENV.set(Some((text.to_owned(), pack, env.clone())));
    Ok(env)
}

fn problems<T>(p: Parsed<T>) -> Result<T, Vec<Problem>> {
    match p {
        Parsed::Ok { value, .. } => Ok(value),
        Parsed::Failed(p) => Err(p),
    }
}

/// The theme itself, for the checks that ask one; none when it does not read.
pub fn theme_of(t: &ThemeText) -> Option<Rc<Theme>> {
    theme_read(t).as_ref().as_ref().ok().map(|read| read.theme.clone())
}

fn theme_read(t: &ThemeText) -> Rc<Result<ThemeRead, Vec<Problem>>> {
    kept(&THEMES, t.id, KEPT_THEMES, || {
        // checked as the app read it already: no limit of its own here
        let read = problems(read_theme(&t.text, &t.system, None, usize::MAX))?;
        let theme = Theme { system_colors: t.system.clone(), ..read.variant(t.dark) };
        // as Kotlin's File(dir, name).path
        let theme = Rc::new(match &t.files_in {
            Some(dir) => theme.with_paths(&|f| format!("{}/{f}", dir.trim_end_matches('/'))),
            None => theme,
        });
        Ok(ThemeRead { cascades: Cascades::new(theme.clone()), theme })
    })
}

/// The theme's fonts and icons, name to file (a path in its `files_in` when given): a text op names its font and an
/// icon op its icon, and a painter that is not Kotlin's reads no theme of its own to find the file. None when the
/// theme does not read.
pub fn theme_files(t: &ThemeText) -> (OMap<String, String>, OMap<String, String>) {
    match &*theme_read(t) {
        Ok(read) => (read.theme.fonts.clone(), read.theme.icons.clone()),
        Err(_) => (Vec::new(), Vec::new()),
    }
}

/// The theme's colours by name, for this light or dark (`Theme.colors`): what a host draws beside the scene takes them.
/// With them the accent as a notice's button (撤销) is written, toward its ground's text till it reads (Kotlin
/// `UndoChip.undoColour`): `noticeAction` on the popup's ground, `barAction` on the bar's, `pageAction` on the
/// background.
pub fn theme_colors(t: &ThemeText) -> OMap<String, Argb> {
    match &*theme_read(t) {
        Ok(read) => {
            let mut colors = read.theme.colors.clone();
            let accent = |ground: Option<Argb>, toward: &str| {
                Some(Argb(legible(oget(&colors, "accentKey")?.0, ground?.0, oget(&colors, toward)?.0)))
            };
            let background = oget(&colors, "background").copied();
            let bar = match BarLook::of(&read.cascades, &themed(&read.theme, &Default::default()), false).base {
                Some(Base::Solid(c)) => background.map(|b| over(c, b)),
                Some(Base::Picture { fallback, .. }) => background.map(|b| over(fallback, b)),
                None => background,
            };
            let own = [
                ("noticeAction", accent(oget(&colors, "popupBackground").copied(), "popupText")),
                ("barAction", accent(bar, "candidateText")),
                ("pageAction", accent(background, "keyText")),
            ];
            colors.retain(|(name, _)| own.iter().all(|(o, _)| o != name));
            colors.extend(own.into_iter().filter_map(|(name, c)| Some((name.to_string(), c?))));
            colors
        }
        Err(_) => Vec::new(),
    }
}

/// The window's scenes as Android's `SceneWindow.scenes`, for a bar that is one over every window form (no floating,
/// split or one-handed); [key_style] is `key_style_choice::json`'s. `dark` comes with the theme.
pub fn window_scenes(landscape: bool, compact: bool, key_style: Option<&str>) -> Vec<String> {
    let flat = key_style.is_some_and(|k| k.contains(r#""flat":true"#));
    let on = [(compact, "compact"), (landscape, "landscape"), (flat, "flat")];
    on.into_iter().filter(|(on, _)| *on).map(|(_, s)| s.to_string()).collect()
}

/// The bar's own ground (`BarLook.base`): none where the keyboard's shows through, as Android's bar over the board.
/// [scenes] are the window's as Android's `SceneWindow.scenes` (compact, landscape, floating, one-handed, split,
/// flat), not what is typed; `dark` is added when the theme is read dark, so `@dark bar` styles apply as on the board.
pub fn theme_bar_base(t: &ThemeText, scenes: &crate::theme::selector::Set) -> Option<crate::engine::bar_look::Base> {
    theme_bar(t, scenes)?.base
}

/// The whole of it, [scenes] as [theme_bar_base]'s; none when the theme does not read.
pub fn theme_bar(t: &ThemeText, scenes: &crate::theme::selector::Set) -> Option<crate::engine::bar_look::BarLook> {
    theme_bar_blocked(t, scenes, false)
}

/// [theme_bar] with 首选词加底色 ([block]): a first candidate the theme leaves unfilled is tinted.
pub fn theme_bar_blocked(
    t: &ThemeText,
    scenes: &crate::theme::selector::Set,
    block: bool,
) -> Option<crate::engine::bar_look::BarLook> {
    let read = theme_read(t);
    let read = read.as_ref().as_ref().ok()?;
    Some(crate::engine::bar_look::BarLook::of(&read.cascades, &themed(&read.theme, scenes), block))
}

/// [side]: the symbol panel's, its categories down its side; else the emoji's, in the bar.
pub fn theme_picker(
    t: &ThemeText,
    side: bool,
    scenes: &crate::theme::selector::Set,
) -> Option<crate::engine::panel_looks::Picker> {
    let read = theme_read(t);
    let read = read.as_ref().as_ref().ok()?;
    let looks = crate::engine::panel_looks::PanelLooks::new(Cascades::new(read.theme.clone()));
    Some(looks.picker(&themed(&read.theme, scenes), side))
}

/// The bar's and the panels' looks a platform drawing its own takes ([PanelLooks::shell]).
///
/// [PanelLooks::shell]: crate::engine::panel_looks::PanelLooks::shell
pub fn theme_shell(t: &ThemeText, scenes: &crate::theme::selector::Set) -> Option<crate::engine::panel_looks::Shell> {
    let read = theme_read(t);
    let read = read.as_ref().as_ref().ok()?;
    let looks = crate::engine::panel_looks::PanelLooks::new(Cascades::new(read.theme.clone()));
    Some(looks.shell(&themed(&read.theme, scenes)))
}

// dark as Kotlin's `theme.isDark`, the variant drawn: a theme with only a light one draws no `@dark` even when asked
fn themed(theme: &Theme, scenes: &crate::theme::selector::Set) -> crate::theme::selector::Set {
    let mut scenes = scenes.clone();
    if theme.dark {
        scenes.insert("dark".into());
    }
    scenes
}

/// Handwriting's ink on the keys as Android's `ScenePanels.ink`: its colour and its width in dp. [scenes] as
/// [theme_bar_base]'s.
pub fn theme_ink(t: &ThemeText, scenes: &crate::theme::selector::Set) -> Option<(Argb, f64)> {
    let read = theme_read(t);
    let read = read.as_ref().as_ref().ok()?;
    let scenes = themed(&read.theme, scenes);
    let pad = crate::engine::panel_looks::PanelLooks::new(Cascades::new(read.theme.clone())).pad(&scenes);
    let color = |name: &str| oget(&read.theme.colors, name).copied().unwrap_or(Argb::TRANSPARENT);
    let ink = crate::engine::written_keys::ink_color(pad.color, color("keyText"), color("key"));
    Some((ink, pad.width_dp.unwrap_or(crate::engine::pads::INK_DP)))
}

/// The picture shown for this light or dark (its cuts' files under `files_in`), which a host draws a picture op from.
pub fn theme_picture(t: &ThemeText) -> Option<crate::theme::model::Picture> {
    match &*theme_read(t) {
        Ok(read) => read.theme.shown_picture().cloned(),
        Err(_) => None,
    }
}

/// [f] of [l] read, with the fragments it includes (a 按键字符和快捷键 tab is made so); None where it does not read.
pub fn with_layout<T>(l: &LayoutText, f: impl FnOnce(&Layout, &OMap<String, Fragment>) -> T) -> Option<T> {
    let read = layout_read(l);
    let (layout, fragments) = read.as_ref().as_ref().ok()?;
    Some(f(layout, fragments))
}

/// What board's `KeyResolver` is made of [l]: its variant and its named keys.
pub fn layout_nodes(
    l: &LayoutText,
) -> Option<(crate::keys::KeyboardVariant, Vec<(String, crate::keys::key_defaults::NodeFacts)>)> {
    use crate::keys::default_marks;
    let read = layout_read(l);
    let (layout, fragments) = read.as_ref().as_ref().ok()?;
    Some((default_marks::variant_of(layout, None), default_marks::nodes(layout, fragments)))
}

/// Kotlin `KeyResolver`'s lists with no setting of the user's: each named key of [l] and its built-in list (none for
/// a key of none); [caps] as Shift has the letters.
pub fn key_lists(l: &LayoutText, caps: bool) -> Vec<(String, crate::keys::DefaultList)> {
    key_lists_of(l, caps, false, false)
}

/// As [key_lists]; [semicolon]: 双拼's scheme types `;` (微软), on the 18 keys' L; [split]: and the board is in halves.
pub fn key_lists_of(
    l: &LayoutText,
    caps: bool,
    semicolon: bool,
    split: bool,
) -> Vec<(String, crate::keys::DefaultList)> {
    use crate::keys::{KeyId, default_marks, key_defaults};
    let read = layout_read(l);
    let Ok((layout, fragments)) = read.as_ref() else { return Vec::new() };
    let variant = crate::keys::KeyboardVariant {
        semicolon,
        split_semicolon: semicolon && split,
        ..default_marks::variant_of(layout, None)
    };
    default_marks::nodes(layout, fragments)
        .into_iter()
        .filter_map(|(name, facts)| {
            let id = KeyId::of(&name);
            let caps = caps && id.form() == "full";
            key_defaults::of(Some(&id), &variant, &facts, caps).map(|list| (name, list))
        })
        .collect()
}

/// Kotlin `DefaultMarks` of [l] as EnvJson's `marks` member: its keys' corners with no setting of the user's,
/// [punctuation] mapping those typed as keys.
pub fn layout_marks(l: &LayoutText, punctuation: &OMap<String, String>) -> Option<String> {
    use crate::keys::default_marks;
    let read = layout_read(l);
    let (layout, fragments) = read.as_ref().as_ref().ok()?;
    let variant = default_marks::variant_of(layout, None);
    let nodes = default_marks::nodes(layout, fragments);
    Some(default_marks::json(&default_marks::shortcuts(&variant, punctuation, true, &nodes)))
}

/// Its keys' corners, each way of a key as [way] has it.
pub fn layout_marks_by(
    l: &LayoutText,
    punctuation: &OMap<String, String>,
    way: &dyn Fn(&crate::keys::KeyId, bool) -> crate::keys::default_marks::Way,
) -> Option<OMap<String, crate::engine::mark_content::MarkContent>> {
    use crate::keys::default_marks;
    let read = layout_read(l);
    let (layout, fragments) = read.as_ref().as_ref().ok()?;
    let variant = default_marks::variant_of(layout, None);
    Some(default_marks::shortcuts_by(&variant, punctuation, &default_marks::nodes(layout, fragments), way))
}

fn layout_read(l: &LayoutText) -> Rc<Result<LayoutRead, Vec<Problem>>> {
    match &l.source {
        // not kept: a grid's cells, each its own, would push the boards' out
        LayoutSource::Cell(attrs) => Rc::new(attrs.as_ref().clone().map(|a| (cell_layout(a), Vec::new()))),
        // nor these, read once already: a second of each board would stay after its first
        LayoutSource::Read(read) => Rc::new(Ok(read.as_ref().clone())),
        LayoutSource::User(text) => kept(&LAYOUTS, l.id, KEPT_LAYOUTS, || {
            let none = || vec![Problem { line: 0, message: "no layout of the user's".into() }];
            user::read(text).as_ref().and_then(user::held).ok_or_else(none)
        }),
        LayoutSource::Text { layout, fragments } => kept(&LAYOUTS, l.id, KEPT_LAYOUTS, || {
            let layout = problems(reader::layout(layout))?;
            let mut read: OMap<String, Fragment> = Vec::new();
            for (id, text) in fragments {
                read.push((id.clone(), problems(reader::fragment(text))?));
            }
            Ok((layout, read))
        }),
    }
}

/// What a panic caught in a build is called in its refusal; the binding counts and logs it its own way.
pub type Panicked<'a> = &'a dyn Fn(&(dyn Any + Send)) -> String;

/// Kotlin `SceneBuilder(theme, env, measurer, cascades = …).build(layout, fragments)`: [env] as EnvJson's; the
/// scene's bytes (SceneBytes), the problems that refused it, or the texts [sizes] is to be told first.
pub fn build(theme: &ThemeText, layout: &LayoutText, env: &str, sizes: &Sizes, panicked: Panicked<'_>) -> Vec<u8> {
    answered(theme, env, sizes, panicked, Bytes::scene, |t, env, asking| {
        let mut env = Env::clone(env);
        let l = layout_read(layout);
        let (built, fragments) = l.as_ref().as_ref().map_err(Clone::clone)?;
        // where the env names none: the layout's own name, and for a user's its based-on's too
        let based = built.based_on.clone().filter(|b| matches!(layout.source, LayoutSource::User(_)) && *b != built.id);
        env.board.get_or_insert_with(|| built.id.clone());
        env.base = env.base.take().or(based);
        problems(SceneBuilder::new(t.theme.clone(), &env, asking, &Material, Some(&t.cascades)).build(built, fragments))
    })
}

/// [scene] alone as [build] writes one: for the page, whose measurer answers at once.
pub fn scene_bytes(scene: &Scene) -> Vec<u8> {
    let mut out = Bytes(Vec::with_capacity(16 * 1024));
    out.scene(scene);
    out.0
}

/// What Kotlin `SceneBuilder`'s popup methods are asked, each answered as its own value (see [Bytes::popup]).
pub enum PopupAsk {
    Preview {
        text: String,
        key_width: f64,
        size: Option<f64>,
    },
    Motion {
        widget: String,
    },
    WordsSize,
    Padding,
    PreviewWidth {
        text: String,
        size: f64,
    },
    /// The bubble of words, made to fit it by [fit].
    Words {
        text: String,
        key_width: f64,
        fit: FitWords,
    },
    Keys {
        labels: Vec<String>,
        columns: i32,
        room: Option<f64>,
        min_width: f64,
        height: f64,
    },
    Popup {
        labels: Vec<String>,
        rows: Vec<Vec<i32>>,
        width: f64,
        height: f64,
        size: f64,
        selected: i32,
    },
    MenuKeys {
        cells: Vec<MenuCell>,
    },
    Menu {
        cells: Vec<MenuCell>,
        order: Vec<i32>,
        selected: i32,
        disabled: Vec<i32>,
    },
}

/// Kotlin `SceneBuilder(theme, env, measurer, cascades = …)`'s popup methods, as [build] answers.
pub fn popup(theme: &ThemeText, env: &str, sizes: &Sizes, ask: PopupAsk, panicked: Panicked<'_>) -> Vec<u8> {
    answered(theme, env, sizes, panicked, Bytes::popup, |t, env, asking| {
        let b = SceneBuilder::new(t.theme.clone(), env, asking, &Material, Some(&t.cascades));
        problems(match ask {
            PopupAsk::Preview { text, key_width, size } => b.preview(&text, key_width, size).map(PopupAnswer::Scene),
            PopupAsk::Motion { widget } => b.popup_motion(&widget).map(PopupAnswer::Motion),
            PopupAsk::WordsSize => b.preview_words_size().map(|(a, z)| PopupAnswer::Numbers(vec![a, z])),
            PopupAsk::Padding => b.preview_padding().map(|p| PopupAnswer::Numbers(vec![p])),
            PopupAsk::PreviewWidth { text, size } => {
                b.preview_width(&text, size).map(|w| PopupAnswer::Numbers(vec![w]))
            }
            PopupAsk::Words { text, key_width, fit } => {
                b.preview_words(&text, key_width, fit, &|| asking.lacking.borrow().len()).map(PopupAnswer::Scene)
            }
            PopupAsk::Keys { labels, columns, room, min_width, height } => b
                .popup_keys(&labels, columns, room, min_width, height)
                .map(|k| PopupAnswer::Numbers(vec![k.width, k.height, k.size])),
            PopupAsk::Popup { labels, rows, width, height, size, selected } => {
                b.popup(&labels, &rows, PopupKeys { width, height, size }, selected).map(PopupAnswer::Scene)
            }
            PopupAsk::MenuKeys { cells } => {
                b.menu_keys(&cells).map(|k| PopupAnswer::Numbers(vec![k.width, k.height, k.size]))
            }
            PopupAsk::Menu { cells, order, selected, disabled } => {
                b.menu(&cells, &order, selected, &disabled).map(PopupAnswer::Scene)
            }
        })
    })
}

/// How the theme moves [widget] (`preview`, `popup`, `menu`) coming and going, None where it does not: asked at every
/// bubble, so the environment is read only for a theme that moves its popups, and once for one that stays.
pub fn popup_motion(theme: &ThemeText, env: &str, widget: &str, panicked: Panicked<'_>) -> Option<PopupMotion> {
    let read = || {
        let t = theme_read(theme);
        let t = t.as_ref().as_ref().ok()?;
        let moves = |s: &Style| s.values.iter().any(|(k, _)| k == "appear" || k == "transition");
        let popup = |s: &Style| s.selectors.iter().any(|x| POPUPS.contains(&x.widget.as_str()));
        if !t.theme.styles.iter().any(|s| moves(s) && popup(s)) {
            return None;
        }
        let e = env_read(env, theme.files_in.is_some()).ok()?;
        if let Some(m) = MOTIONS.with_borrow(|kept| {
            let (id, of, motions) = kept.as_ref()?;
            (*id == theme.id && Rc::ptr_eq(of, &e)).then(|| motions.clone())
        }) {
            return Some(m);
        }
        let asking = Asking { known: &Sizes::default(), lacking: RefCell::new(Vec::new()) };
        let b = SceneBuilder::new(t.theme.clone(), &e, &asking, &Material, Some(&t.cascades));
        let motions = POPUPS.map(|w| b.popup_motion(w).or_null().flatten());
        drop(b);
        MOTIONS.set(Some((theme.id, e, motions.clone())));
        Some(motions)
    };
    let motions = catch_unwind(AssertUnwindSafe(read)).unwrap_or_else(|p| {
        panicked(&*p);
        None
    })?;
    POPUPS.iter().position(|w| *w == widget).and_then(|i| motions[i].clone())
}

/// 按键边框 无边框, where the host says it by `keyStyle` alone: the theme's `@flat` styles hold. An app's own theme says all
/// of its flat keys with them (Android's `LookTheme`: the space a strip, Return a circle); a pack's lose their faces too.
fn flat_by_choice(env: &mut Env, pack: bool) {
    if env.flat || !env.key_style.as_ref().is_some_and(|k| k.flat) {
        return;
    }
    env.flat = true;
    if !pack {
        env.key_style =
            env.key_style.take().map(|k| KeyStyleOver { flat: false, radius_dp: None, ..k }).filter(|k| !k.none());
    }
}

enum PopupAnswer {
    Scene(Scene),
    Motion(Option<PopupMotion>),
    Numbers(Vec<f64>),
}

/// One call's answer: tag 0 and the value, 1 and the problems that refused it, 2 and the texts to be told first (the
/// value then made on sizes of nothing, whatever it came to).
fn answered<T>(
    theme: &ThemeText,
    env: &str,
    measurer: &Sizes,
    panicked: Panicked<'_>,
    write: fn(&mut Bytes, &T),
    make: impl FnOnce(&ThemeRead, &Env, &Asking<'_>) -> Result<T, Vec<Problem>>,
) -> Vec<u8> {
    // the encoding too: a panic anywhere is a refusal, never one through the binding
    catch_unwind(AssertUnwindSafe(|| {
        let asking = Asking { known: measurer, lacking: RefCell::new(Vec::new()) };
        let built = catch_unwind(AssertUnwindSafe(|| -> Result<T, Vec<Problem>> {
            let t = theme_read(theme);
            let t = t.as_ref().as_ref().map_err(Clone::clone)?;
            make(t, &*env_read(env, theme.files_in.is_some())?, &asking)
        }))
        .unwrap_or_else(|p| Err(vec![Problem::new(0, format!("the scene could not be built: {}", panicked(&*p)))]));
        let mut out = Bytes(Vec::with_capacity(16 * 1024));
        out.u8(FORMAT);
        let lacking = asking.lacking.into_inner();
        if !lacking.is_empty() {
            out.u8(2);
            out.len(lacking.len());
            for (text, font, weight, size, spacing) in &lacking {
                out.str(text);
                out.str(font);
                out.i32(*weight);
                out.f64(f64::from_bits(*size));
                out.f64(f64::from_bits(*spacing));
            }
            return out.0;
        }
        let mut known = measurer.known.lock().unwrap_or_else(|e| e.into_inner());
        let room = measurer.room.load(Ordering::Relaxed);
        if room == 0 {
            measurer.room.store(KEPT_SIZES.max(2 * known.len()), Ordering::Relaxed);
        } else if known.len() > room {
            known.clear();
            measurer.room.store(0, Ordering::Relaxed);
        }
        drop(known);
        match built {
            Ok(v) => {
                out.u8(0);
                write(&mut out, &v);
            }
            Err(p) => {
                out.u8(1);
                out.problems(&p);
            }
        }
        out.0
    }))
    .unwrap_or_else(|p| {
        let mut out = Bytes(Vec::new());
        out.u8(FORMAT);
        out.u8(1);
        out.problems(&[Problem::new(0, format!("the scene could not be written: {}", panicked(&*p)))]);
        out.0
    })
}

/// The scene's encoding, read by engine-binding's SceneBytes in the same order: little-endian numbers, a string as
/// its UTF-8 length then bytes, a list as its count then items, an optional as 0 or 1 then the value.
struct Bytes(Vec<u8>);

impl Bytes {
    fn u8(&mut self, v: u8) {
        self.0.push(v)
    }

    fn bool(&mut self, v: bool) {
        self.u8(v as u8)
    }

    fn i32(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_le_bytes())
    }

    fn f64(&mut self, v: f64) {
        self.0.extend_from_slice(&v.to_le_bytes())
    }

    fn len(&mut self, n: usize) {
        self.i32(n as i32)
    }

    fn str(&mut self, s: &str) {
        self.len(s.len());
        self.0.extend_from_slice(s.as_bytes())
    }

    fn opt<T: ?Sized>(&mut self, v: Option<&T>, f: impl FnOnce(&mut Self, &T)) {
        match v {
            None => self.u8(0),
            Some(v) => {
                self.u8(1);
                f(self, v)
            }
        }
    }

    fn opt_str(&mut self, s: Option<&str>) {
        self.opt(s, |b, s| b.str(s))
    }

    fn argb(&mut self, c: Argb) {
        self.i32(c.0)
    }

    fn rect(&mut self, r: &Rect) {
        self.f64(r.left);
        self.f64(r.top);
        self.f64(r.right);
        self.f64(r.bottom);
    }

    fn shape(&mut self, s: &Shape) {
        match s {
            Shape::Rect(r, radii) => {
                self.u8(0);
                self.rect(r);
                radii.iter().for_each(|x| self.f64(*x));
            }
            Shape::Path(ops) => {
                self.u8(1);
                self.len(ops.len());
                for o in ops {
                    match *o {
                        PathOp::MoveTo(x, y) => {
                            self.u8(0);
                            self.f64(x);
                            self.f64(y)
                        }
                        PathOp::LineTo(x, y) => {
                            self.u8(1);
                            self.f64(x);
                            self.f64(y)
                        }
                        PathOp::Close => self.u8(2),
                    }
                }
            }
        }
    }

    fn ops(&mut self, ops: &[Op]) {
        self.len(ops.len());
        ops.iter().for_each(|o| self.op(o))
    }

    fn op(&mut self, o: &Op) {
        match o {
            Op::Fill { shape, color, less } => {
                self.u8(0);
                self.shape(shape);
                self.argb(*color);
                self.opt(less.as_ref(), |b, s| b.shape(s));
            }
            Op::Gradient { shape, angle, stops } => {
                self.u8(1);
                self.shape(shape);
                self.f64(*angle);
                self.len(stops.len());
                for (c, at) in stops {
                    self.argb(*c);
                    self.f64(*at);
                }
            }
            Op::NineSlice { shape, file, insets, px_per_dp, fallback } => {
                self.u8(2);
                self.shape(shape);
                self.str(file);
                self.len(insets.len());
                insets.iter().for_each(|i| self.i32(*i));
                self.i32(*px_per_dp);
                self.opt(fallback.as_ref(), |b, c| b.argb(*c));
            }
            Op::Picture { shape, blur_dp, brightness, over } => {
                self.u8(3);
                self.shape(shape);
                self.opt(blur_dp.as_ref(), |b, v| b.f64(*v));
                self.opt(brightness.as_ref(), |b, v| b.f64(*v));
                self.opt(over.as_ref(), |b, c| b.argb(*c));
            }
            Op::Shadow { shape, blur, color } => {
                self.u8(4);
                self.shape(shape);
                self.f64(*blur);
                self.argb(*color);
            }
            Op::InnerShadow { shape, hole, ring, blur, color } => {
                self.u8(5);
                self.shape(shape);
                self.shape(hole);
                self.rect(ring);
                self.f64(*blur);
                self.argb(*color);
            }
            Op::Stroke { shape, width, color } => {
                self.u8(6);
                self.shape(shape);
                self.f64(*width);
                self.argb(*color);
            }
            Op::Ripple { shape, color } => {
                self.u8(7);
                self.shape(shape);
                self.argb(*color);
            }
            Op::Text(t) => {
                self.u8(8);
                self.str(&t.text);
                self.f64(t.x);
                self.f64(t.baseline);
                self.str(&t.font);
                self.i32(t.weight);
                self.f64(t.size);
                self.argb(t.color);
                self.f64(t.scale_x);
                self.f64(t.rotation);
                self.f64(t.letter_spacing);
                self.opt(t.stroke.as_ref(), |b, s| {
                    b.f64(s.width);
                    b.argb(s.color)
                });
                self.opt(t.shadow.as_ref(), |b, s| {
                    b.f64(s.dx);
                    b.f64(s.dy);
                    b.f64(s.blur);
                    b.argb(s.color)
                });
                self.opt_str(t.part.as_deref());
            }
            Op::Icon { name, bx, tint, rotation, raster, tint_mask } => {
                self.u8(9);
                self.str(name);
                self.rect(bx);
                self.argb(*tint);
                self.f64(*rotation);
                self.bool(*raster);
                self.bool(*tint_mask);
            }
            Op::Sticker { file, bx, alpha, stand_in } => {
                self.u8(10);
                self.str(file);
                self.rect(bx);
                self.f64(*alpha);
                self.ops(stand_in);
            }
        }
    }

    fn states(&mut self, s: &std::collections::BTreeSet<KeyState>) {
        self.len(s.len());
        s.iter().for_each(|k| self.u8(KeyState::ALL.iter().position(|x| x == k).expect("a key state") as u8))
    }

    fn transition(&mut self, t: Option<&Transition>) {
        self.opt(t, |b, t| {
            b.i32(t.ms);
            b.str(&t.easing)
        })
    }

    fn key(&mut self, k: &KeyNode) {
        self.str(&k.id);
        self.i32(k.copy);
        self.str(&k.kind);
        self.opt_str(k.role.as_deref());
        self.shape(&k.shape);
        self.rect(&k.bounds);
        self.shape(&k.hit);
        self.f64(k.anchor.x);
        self.f64(k.anchor.y);
        self.f64(k.up.x);
        self.f64(k.up.y);
        self.states(&k.states);
        self.len(k.faces.len());
        for (s, ops) in &k.faces {
            self.states(s);
            self.ops(ops);
        }
        self.str(&k.a11y);
        self.len(k.actions.len());
        for (a, v) in &k.actions {
            self.str(a);
            self.str(v);
        }
        self.opt_str(k.label.as_deref());
        self.opt_str(k.alt.as_deref());
        self.opt_str(k.alt_raw.as_deref());
        self.opt(k.popup.as_ref(), |b, p| {
            b.str(&p.from);
            b.opt_str(p.preset.as_deref());
            b.len(p.items.len());
            for (t, v) in &p.items {
                b.str(t);
                b.opt_str(v.as_deref());
            }
            b.len(p.options.len());
            for (n, v) in &p.options {
                b.str(n);
                b.str(v);
            }
        });
        self.len(k.menu.len());
        for m in &k.menu {
            self.str(&m.label);
            self.opt_str(m.icon.as_deref());
            self.str(&m.action);
        }
        self.str(&k.sound);
        self.opt_str(k.own_sound.as_deref());
        self.opt_str(k.shortcut.as_deref());
        self.opt(k.letters.as_ref(), |b, l| {
            b.len(l.rows.len());
            l.rows.iter().for_each(|r| b.str(r))
        });
        self.bool(k.lean);
        self.u8(k.face as u8);
        self.bool(k.margin);
        self.opt(k.motion.as_ref(), |b, m| {
            b.transition(m.transition.as_ref());
            b.transition(m.press.as_ref());
            b.f64(m.press_scale);
            b.f64(m.press_sink);
            b.opt(m.effect.as_ref(), |b, e| match e {
                KeyEffect::Ripple { file, radius, ms } => {
                    b.u8(0);
                    b.str(file);
                    b.f64(*radius);
                    b.i32(*ms)
                }
                KeyEffect::Particles { file, count, spread, ms } => {
                    b.u8(1);
                    b.str(file);
                    b.i32(*count);
                    b.f64(*spread);
                    b.i32(*ms)
                }
            });
        });
        self.len(k.fates.len());
        for (up, f) in &k.fates {
            self.bool(*up);
            match f {
                MarkFate::AsSet => self.u8(0),
                MarkFate::Shortened(t) => {
                    self.u8(1);
                    self.str(t)
                }
                MarkFate::Sign => self.u8(2),
                MarkFate::Dropped => self.u8(3),
            }
        }
        self.rect(&k.head);
        self.rect(&k.content);
    }

    fn slot(&mut self, s: &SlotNode) {
        self.str(&s.kind);
        self.opt_str(s.id.as_deref());
        self.rect(&s.bounds);
        self.ops(&s.ops);
        self.opt(s.ink.as_ref(), |b, i| {
            b.argb(i.color);
            b.f64(i.width)
        });
        self.opt_str(s.list.as_deref());
        self.u8(s.direction as u8);
        self.i32(s.show);
    }

    fn problems(&mut self, p: &[Problem]) {
        self.len(p.len());
        for x in p {
            self.i32(x.line);
            self.str(&x.message);
        }
    }

    fn scene(&mut self, s: &Scene) {
        self.f64(s.width);
        self.f64(s.height);
        self.ops(&s.base);
        self.len(s.keys.len());
        s.keys.iter().for_each(|k| self.key(k));
        self.len(s.slots.len());
        s.slots.iter().for_each(|x| self.slot(x));
        self.rect(&s.board);
        self.bool(s.preview);
        self.bool(s.popups);
        self.problems(&s.warnings);
    }

    // 0 a scene, 1 a motion (its appear and its going, each optional), 2 numbers
    fn popup(&mut self, a: &PopupAnswer) {
        match a {
            PopupAnswer::Scene(s) => {
                self.u8(0);
                self.scene(s);
            }
            PopupAnswer::Motion(m) => {
                self.u8(1);
                self.opt(m.as_ref(), |b, m| {
                    b.opt(m.appear.as_ref(), |b, a| {
                        b.str(&a.kind);
                        b.i32(a.ms)
                    });
                    b.transition(m.going.as_ref())
                })
            }
            PopupAnswer::Numbers(n) => {
                self.u8(2);
                self.len(n.len());
                n.iter().for_each(|x| self.f64(*x));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::built_in;
    use crate::engine::measure::FixedMeasurer;

    fn tell_fixed(m: &Sizes, lacking: Vec<SizeKey>) {
        m.tell(lacking.into_iter().map(|(text, font, weight, size, ls)| {
            let (size, ls) = (f64::from_bits(size), f64::from_bits(ls));
            let x = FixedMeasurer.measure_spaced(&text, &font, weight, size, ls);
            ((text, font, weight, size, ls), x)
        }))
    }

    fn theme(text: &str) -> ThemeText {
        ThemeText::new(text.into(), false, SystemColors::default(), None)
    }

    fn qwerty() -> (ThemeText, LayoutText) {
        let t = theme(built_in::theme("pixel").unwrap());
        (t, LayoutText::new(built_in::layout("qwerty").unwrap().into(), HashMap::new()))
    }

    fn scene_build(t: &ThemeText, l: &LayoutText, env: &str, m: &Sizes) -> Vec<u8> {
        build(t, l, env, m, &|_| "panicked".into())
    }

    const ENV: &str = r#"{"width":1080.0,"height":720.0,"density":2.625}"#;

    #[test]
    fn a_popups_motion_is_the_themes_by_its_environment() {
        let motion =
            |t: &ThemeText, env: &str, w: &str| popup_motion(t, env, w, &|_| panic!("no motion could be read"));
        assert_eq!(None, motion(&qwerty().0, "not read", "popup"));
        let styles = r#"<style select="popup, preview" appear="rise 90ms" transition="70ms ease-in"/>
            <style select="@landscape preview" appear="fade 40ms"/></theme>"#;
        let t = theme(&built_in::theme("pixel").unwrap().replace("</theme>", styles));
        let appear = |env: &str, w: &str| motion(&t, env, w)?.appear.map(|a| (a.kind, a.ms));
        assert_eq!(Some(("rise".to_string(), 90)), appear(ENV, "preview"));
        assert_eq!(Some(("rise".to_string(), 90)), appear(ENV, "popup"));
        assert_eq!(Some(70), motion(&t, ENV, "popup").and_then(|m| m.going).map(|g| g.ms));
        assert_eq!(None, appear(ENV, "menu"));
        let wide = ENV.replace("}", r#","landscape":true}"#);
        assert_eq!(Some(("fade".to_string(), 40)), appear(&wide, "preview"));
    }

    #[test]
    fn a_boards_popups_read_its_environment_once_and_another_is_read_anew() {
        fn asked(t: &ThemeText, env: &str) -> Vec<u8> {
            let ask =
                PopupAsk::Keys { labels: vec!["q".into()], columns: 1, room: None, min_width: 40.0, height: 60.0 };
            popup(t, env, &Sizes::default(), ask, &|_| "panic".into())
        }
        let of = |files_in: Option<&str>| {
            let text = built_in::theme("pixel").unwrap().into();
            ThemeText::new(text, false, SystemColors::default(), files_in.map(String::from))
        };
        let with = |more: &str| ENV.replace('}', &format!(",{more}}}"));
        let flat = with(r#""keyStyle":{"flat":true}"#);
        let envs = [
            ENV.into(),
            with(r#""floating":0.8"#),
            with(r#""compact":true"#),
            ENV.replace("2.625", "3.0"),
            flat.clone(),
        ];
        let kept = || LAST_ENV.with_borrow(|e| e.as_ref().map(|(_, _, env)| env.clone()).unwrap());
        for files_in in [None, Some("/pack")] {
            let t = of(files_in);
            for env in envs.iter().chain(envs.iter().rev()) {
                let one = asked(&t, env);
                let read = kept();
                assert_eq!(asked(&t, env), one);
                assert!(Rc::ptr_eq(&read, &kept()), "read again: {env}");
                // nothing is kept yet on a thread of its own
                let anew = std::thread::scope(|s| s.spawn(|| asked(&of(files_in), env)).join().unwrap());
                assert_eq!(anew, one, "{env}");
            }
        }
        // 无边框 by the setting is the app's own themes' flat keys, and a pack's as its text says
        let styled = |pack| env_read(&flat, pack).unwrap().key_style.is_some();
        assert_eq!((styled(false), styled(true), styled(false)), (false, true, false));
        assert!(env_read("{", false).is_err() && env_read("{", false).is_err());
    }

    #[test]
    fn a_theme_and_a_layout_let_go_of_leave_their_readings() {
        let kept = || (THEMES.with_borrow(Vec::len), LAYOUTS.with_borrow(Vec::len));
        let (t, l) = qwerty();
        scene_build(&t, &l, ENV, &Sizes::default());
        let (other, _) = qwerty();
        scene_build(&other, &l, ENV, &Sizes::default());
        assert_eq!(kept(), (2, 1));
        drop(t);
        assert_eq!(kept(), (1, 1));
        assert_eq!(THEMES.with_borrow(|v| v[0].0), other.id);
        // on another thread this one's stay
        std::thread::spawn(move || drop(other)).join().unwrap();
        drop(l);
        assert_eq!(kept(), (1, 0));
    }

    #[test]
    fn a_build_asks_for_the_sizes_it_lacks_until_it_has_them() {
        let (t, l) = qwerty();
        let m = Sizes::default();
        let mut rounds = 0;
        loop {
            let asking = Asking { known: &m, lacking: RefCell::new(Vec::new()) };
            let tr = theme_read(&t);
            let tr = tr.as_ref().as_ref().unwrap();
            let lr = layout_read(&l);
            let (layout, fragments) = lr.as_ref().as_ref().unwrap();
            let env = env_json::read(ENV).or_null().unwrap();
            let _ = SceneBuilder::new(tr.theme.clone(), &env, &asking, &Material, Some(&tr.cascades))
                .build(layout, fragments);
            let lacking = asking.lacking.into_inner();
            if lacking.is_empty() {
                break;
            }
            assert_eq!(scene_build(&t, &l, ENV, &m)[..2], [FORMAT, 2]);
            tell_fixed(&m, lacking);
            rounds += 1;
            assert!(rounds < 8, "{rounds} rounds");
        }
        assert!(rounds >= 1);
        assert_eq!(scene_build(&t, &l, ENV, &m)[..2], [FORMAT, 0]);
    }

    // the bytes once every size asked for is told
    fn built(t: &ThemeText, l: &LayoutText, env: &str) -> Vec<u8> {
        let m = Sizes::default();
        for _ in 0..8 {
            let tr = theme_read(t);
            let tr = tr.as_ref().as_ref().unwrap();
            let lr = layout_read(l);
            let (layout, fragments) = lr.as_ref().as_ref().unwrap();
            let asking = Asking { known: &m, lacking: RefCell::new(Vec::new()) };
            let env = env_json::read(env).or_null().unwrap();
            let _ = SceneBuilder::new(tr.theme.clone(), &env, &asking, &Material, Some(&tr.cascades))
                .build(layout, fragments);
            tell_fixed(&m, asking.lacking.into_inner());
        }
        let out = scene_build(t, l, env, &m);
        assert_eq!(out[..2], [FORMAT, 0]);
        out
    }

    // Android's SceneBoard: `flat` in the env, and the key style over a pack alone
    #[test]
    fn no_border_told_by_the_key_style_alone_is_drawn_as_androids() {
        let over = |flat: bool, radius: &str| {
            format!(
                r#""keyStyle":{{"across":{{"portrait":2,"landscape":2}},"upDown":null,"radiusDp":{radius},"flat":{flat}}}"#
            )
        };
        let env = |more: &str| ENV.replacen('{', &format!("{{{more},"), 1);
        let pack = |pack: bool| {
            let dir = pack.then(|| "/pack".to_string());
            ThemeText::new(built_in::theme("material").unwrap().into(), false, SystemColors::default(), dir)
        };
        let l = qwerty().1;
        let told = env(&over(true, "10"));
        assert_eq!(
            built(&pack(false), &l, &told),
            built(&pack(false), &l, &env(&format!(r#""flat":true,{}"#, over(false, "null")))),
            "the app's own: the space a strip, Return a circle"
        );
        let whole = format!(r#""flat":true,{}"#, over(true, "10"));
        assert_eq!(built(&pack(true), &l, &told), built(&pack(true), &l, &env(&whole)), "a pack's: no face on any key");
        assert_ne!(built(&pack(true), &l, &told), built(&pack(false), &l, &told));
        let kept = env(&over(false, "10"));
        assert_ne!(
            built(&pack(false), &l, &kept),
            built(&pack(false), &l, ENV),
            "and with borders its corners are set"
        );
    }

    #[test]
    fn a_single_keys_sound_is_found_by_the_apps_own_key_names() {
        let keys = [("k14", "r1c1"), ("k18", "r2c3"), ("nine", "5"), ("luan17", "h")];
        let line = |(b, k): &(&str, &str)| format!(r#"<key select="{b}/{k}" src="{b}-own.wav"/>"#);
        let sounds = format!(
            r#"<sounds><sound key="keys" src="k14-own.wav">{}</sound></sounds></theme>"#,
            keys.iter().map(line).collect::<String>()
        );
        let theme = theme(&built_in::theme("pixel").unwrap().replace("</theme>", &sounds));
        for (board, _) in keys {
            let out = built(&theme, &LayoutText::user(built_in::layout(board).unwrap().into()), ENV);
            for (other, _) in keys {
                let file = format!("{other}-own.wav");
                let n = out.windows(file.len()).filter(|w| *w == file.as_bytes()).count();
                assert_eq!(usize::from(other == board), n, "{file} on {board}");
            }
        }
    }

    // its env names no base on HarmonyOS and iPhone: the layout says it
    #[test]
    fn a_users_own_layout_has_its_based_ons_styles_and_sounds() {
        let text = built_in::theme("pixel").unwrap().replace(
            "</theme>",
            r#"<style select="k18/r1c1" sticker="own-sticker.png"/><style select="@keyboard=k18 key.letter" sticker="own-scene.png"/><sounds><sound key="keys" src="own-sound.wav"><key select="k18/r2c1" src="own-sound.wav"/></sound></sounds></theme>"#,
        );
        let theme = theme(&text);
        let mine = built_in::layout("k18").unwrap().replacen(r#"id="k18""#, r#"id="mine""#, 1);
        let based =
            |on: &str| LayoutText::user(mine.replacen(r#"id="mine""#, &format!(r#"id="mine" based-on="{on}""#), 1));
        let has = |out: &[u8], s: &str| out.windows(s.len()).any(|w| w == s.as_bytes());
        for (l, env, theirs) in [
            (based("k18"), ENV.to_string(), true),
            (based("k14"), ENV.to_string(), false),
            (LayoutText::user(built_in::layout("k18").unwrap().into()), ENV.to_string(), true),
            (LayoutText::user(built_in::layout("k14").unwrap().into()), ENV.to_string(), false),
            // a caller that names one is taken at its word
            (based("k18"), ENV.replacen('{', r#"{"base":"k14","#, 1), false),
        ] {
            let out = built(&theme, &l, &env);
            assert_eq!(theirs, has(&out, "own-sound.wav"), "{env}");
            assert_eq!(theirs, has(&out, "own-sticker.png"), "{env}");
            assert_eq!(theirs, has(&out, "own-scene.png"), "{env}");
        }
    }

    // the sizes a build's answer asks for told, until it has them: how many were asked
    fn told(t: &ThemeText, l: &LayoutText, m: &Sizes) -> usize {
        let mut asked = 0;
        for _ in 0..32 {
            let out = scene_build(t, l, ENV, m);
            if out[1] != 2 {
                assert_eq!(out[..2], [FORMAT, 0]);
                return asked;
            }
            let mut b = &out[2..];
            let n = i32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
            b = &b[4..];
            let mut lacking = Vec::new();
            for _ in 0..n {
                let mut s = || {
                    let k = i32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
                    let v = String::from_utf8(b[4..4 + k].to_vec()).unwrap();
                    b = &b[4 + k..];
                    v
                };
                let (text, font) = (s(), s());
                let w = i32::from_le_bytes(b[..4].try_into().unwrap());
                let size = u64::from_le_bytes(b[4..12].try_into().unwrap());
                let ls = u64::from_le_bytes(b[12..20].try_into().unwrap());
                b = &b[20..];
                lacking.push((text, font, w, size, ls));
            }
            asked += lacking.len();
            tell_fixed(m, lacking);
        }
        panic!("asked for ever");
    }

    #[test]
    fn sizes_past_the_cap_are_dropped_only_once_a_scene_is_made() {
        let (t, l) = qwerty();
        let m = Sizes::default();
        let whole = told(&t, &l, &m);
        assert_eq!(0, told(&t, &l, &m), "kept across scenes");
        m.known.lock().unwrap().clear();
        let many = (0..=KEPT_SIZES).map(|i| (format!("x{i}"), String::new(), 400, 1f64.to_bits(), 0f64.to_bits()));
        tell_fixed(&m, many.collect());
        assert_eq!(whole, told(&t, &l, &m), "kept between the builds of one scene");
        assert!(m.known.lock().unwrap().is_empty(), "emptied once made");
    }

    #[test]
    fn a_keyboard_of_more_sizes_than_the_cap_is_measured_once() {
        let (t, _) = qwerty();
        let keys: String = (0..300u32)
            .map(|i| {
                let c = char::from_u32(0x4E00 + i).unwrap();
                let (open, close) = (if i % 30 == 0 { "<row>" } else { "" }, if i % 30 == 29 { "</row>" } else { "" });
                format!(r#"{open}<key id="m{i}" label="{c}" send="commit:{c}" width="fill"/>{close}"#)
            })
            .collect();
        let l = LayoutText::user(format!(
            r#"<keyboard xmlns="https://youmo-ime/layout/1" id="many" based-on="qwerty" name="many" family="letters" columns="10">{keys}</keyboard>"#
        ));
        let m = Sizes::default();
        assert!(told(&t, &l, &m) > KEPT_SIZES);
        assert_eq!(0, told(&t, &l, &m));
    }

    // asked dark, a theme with only a light variant draws it, so its `@dark` rules do not apply; one with both does
    #[test]
    fn dark_rules_apply_only_where_the_dark_variant_is_drawn() {
        let both = built_in::theme("pixel")
            .unwrap()
            .replace("</theme>", r#"<style select="@dark handwriting/pad" ink-width="6dp"/></theme>"#);
        // its dark colours dropped too
        let dark = both.find(r#"<colors variant="dark""#).unwrap();
        let end = dark + both[dark..].find("</colors>").unwrap() + "</colors>".len();
        let light =
            format!("{}{}", &both[..dark], &both[end..]).replace(r#"variants="light dark""#, r#"variants="light""#);
        let width = |text: &str| {
            let t = ThemeText::new(text.into(), true, SystemColors::default(), None);
            theme_ink(&t, &Default::default()).unwrap().1
        };
        assert_eq!((width(&both), width(&light)), (6.0, crate::engine::pads::INK_DP));
    }

    #[test]
    fn a_refused_layout_answers_its_problems() {
        let (t, _) = qwerty();
        let l = LayoutText::new("<keyboard/>".into(), HashMap::new());
        assert_eq!(scene_build(&t, &l, ENV, &Sizes::default())[..2], [FORMAT, 1]);
    }

    /// Per scene: the env read, the build and its bytes, sizes known (`ROUNDS=…` for longer, to profile).
    #[test]
    #[ignore]
    fn scene_timing() {
        let themes: Vec<_> = built_in::THEMES.iter().take(4).map(|(_, t)| theme(t)).collect();
        let layouts: Vec<_> = built_in::LAYOUTS
            .iter()
            .filter(|(_, t)| t.contains("<keyboard"))
            .map(|(_, t)| {
                let f = HashMap::from([(
                    "grouped-bottom".to_string(),
                    built_in::layout("grouped-bottom").unwrap().to_string(),
                )]);
                LayoutText::new(t.to_string(), f)
            })
            .collect();
        let m = Sizes::default();
        let rounds = std::env::var("ROUNDS").map(|r| r.parse().unwrap()).unwrap_or(6);
        for round in 0..rounds {
            let (mut build, mut enc, mut json, mut n) = (0u128, 0u128, 0u128, 0);
            for t in &themes {
                for l in &layouts {
                    let s = std::time::Instant::now();
                    let e = env_json::read(ENV).or_null().unwrap();
                    json += s.elapsed().as_nanos();
                    let tr = theme_read(t);
                    let tr = tr.as_ref().as_ref().unwrap();
                    let lr = layout_read(l);
                    let (lay, fr) = lr.as_ref().as_ref().unwrap();
                    let asking = Asking { known: &m, lacking: RefCell::new(Vec::new()) };
                    let s = std::time::Instant::now();
                    let sc = SceneBuilder::new(tr.theme.clone(), &e, &asking, &Material, Some(&tr.cascades))
                        .build(lay, fr)
                        .or_null();
                    build += s.elapsed().as_nanos();
                    tell_fixed(&m, asking.lacking.into_inner());
                    let s = std::time::Instant::now();
                    if let Some(sc) = sc {
                        let mut b = Bytes(Vec::new());
                        b.scene(&sc);
                        n += b.0.len();
                    }
                    enc += s.elapsed().as_nanos();
                }
            }
            let c = (themes.len() * layouts.len()) as u128;
            println!(
                "round {round}: json {} us, build {} us, encode {} us, bytes {}",
                json / c / 1000,
                build / c / 1000,
                enc / c / 1000,
                n as u128 / c
            );
        }
    }
}

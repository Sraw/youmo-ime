//! What the theme maker's page asks of the engine: one request, one answer. A request is wire.rs's encoding (little-endian
//! numbers, a string as its UTF-8 length then bytes, a list as its count then items, an optional as 0 or 1 then the
//! value): the question's name, then what it takes. An answer is a JSON text, then, for a scene, its wire bytes.
//! The page holds a theme or a layout as its file's text and sends it each time, so there is nothing to free and a new
//! instance answers as the last did; the last few read are kept by their text.
use crate::json;
use crate::skins::{self, SkinPage};
use std::cell::OnceCell;
use std::rc::Rc;
use std::sync::OnceLock;
use youmo_scene::built_in;
use youmo_scene::engine::bar_look::{BarLook, Base};
use youmo_scene::engine::bar_sample;
use youmo_scene::engine::env::Env;
use youmo_scene::engine::measure::{FixedMeasurer, Material, TextMeasurer};
use youmo_scene::engine::paint;
use youmo_scene::engine::panel_looks::PanelLooks;
use youmo_scene::engine::popups::{self, MenuCell};
use youmo_scene::engine::scene_builder::{SceneBuilder, scroll_category, scroll_list};
use youmo_scene::engine::window_looks::WindowLooks;
use youmo_scene::json::env_json;
use youmo_scene::keys::scroll_defaults::{self, ScrollItem};
use youmo_scene::keys::scroll_lists;
use youmo_scene::keys::{default_marks, nine_one};
use youmo_scene::kt::{OMap, oget, oput};
use youmo_scene::layout::check::{self, Finding, Sources};
use youmo_scene::layout::key_data::{self, Ignored, Mode};
use youmo_scene::layout::model::{Fragment, Layout, Part};
use youmo_scene::layout::pack_layouts::{self, Converted};
use youmo_scene::layout::{reader, writer};
use youmo_scene::parsed::{Parsed, Problem};
use youmo_scene::pet;
use youmo_scene::rules::screen_shape;
use youmo_scene::scene::Scene;
use youmo_scene::scene_text;
use youmo_scene::shape::Rect;
use youmo_scene::theme::cascade::Cascades;
use youmo_scene::theme::colors::ColorExpr;
use youmo_scene::theme::model::{Meta, SystemColors};
use youmo_scene::theme::pack_check;
use youmo_scene::theme::reader as theme_reader;
use youmo_scene::theme::selector::Set;
use youmo_scene::theme::writer as theme_writer;
use youmo_scene::theme::{Argb, Theme, blank_keys, features, icon_path, sound_file, svg_subset, values};
use youmo_scene::wire;

const KEPT_THEMES: usize = 8;
const KEPT_LAYOUTS: usize = 32;
// a preview's keyboard, bar and popups, each built in turn and each then asked for its text or a key under a finger
const KEPT_SCENES: usize = 4;

// the app's default 候选字号 (SceneBar): 40dp high, 18sp text, 9dp each side, 32dp at least
const BAR_DP: f64 = 40.0;
const BAR_TEXT_SP: f64 = 18.0;
const BAR_PADDING_DP: f64 = 9.0;
const BAR_MIN_DP: f64 = 32.0;

/// A request being read; the page's own code writes them, so one that does not read is a bug, not a user's file.
pub(crate) struct Ask<'a>(&'a [u8]);

impl<'a> Ask<'a> {
    pub(crate) fn bytes(&mut self) -> &'a [u8] {
        let n = self.i32() as usize;
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        a
    }

    pub(crate) fn u8(&mut self) -> u8 {
        let v = self.0[0];
        self.0 = &self.0[1..];
        v
    }

    pub(crate) fn bool(&mut self) -> bool {
        self.u8() != 0
    }

    pub(crate) fn i32(&mut self) -> i32 {
        let (a, b) = self.0.split_at(4);
        self.0 = b;
        i32::from_le_bytes(a.try_into().expect("four bytes"))
    }

    fn f64(&mut self) -> f64 {
        let (a, b) = self.0.split_at(8);
        self.0 = b;
        f64::from_le_bytes(a.try_into().expect("eight bytes"))
    }

    pub(crate) fn text(&mut self) -> String {
        String::from_utf8_lossy(self.bytes()).into_owned()
    }

    fn opt<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> Option<T> {
        self.bool().then(|| read(self))
    }

    pub(crate) fn list<T>(&mut self, mut read: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.i32()).map(|_| read(self)).collect()
    }

    fn map(&mut self) -> OMap<String, String> {
        self.list(|a| (a.text(), a.text()))
    }

    fn theme(&mut self) -> ThemeAsk {
        ThemeAsk { text: self.text(), light: self.map(), dark: self.map(), app: self.opt(Self::text) }
    }

    fn layout(&mut self) -> LayoutAsk {
        match self.u8() {
            0 => LayoutAsk::BuiltIn(self.text()),
            1 => LayoutAsk::Pages { text: self.text(), fragments: self.map(), board: self.opt(Self::text) },
            _ => LayoutAsk::Own(self.text()),
        }
    }

    fn cell(&mut self) -> MenuCell {
        MenuCell { label: self.text(), icon: self.opt(Self::text) }
    }
}

/// `light`, `dark`: what `system()` takes, by name.
#[derive(PartialEq)]
struct ThemeAsk {
    text: String,
    light: OMap<String, String>,
    dark: OMap<String, String>,
    app: Option<String>,
}

struct ThemeRead {
    theme: Rc<Theme>,
    warnings: Vec<Problem>,
    // by dark
    cascades: [OnceCell<Cascades>; 2],
    looks: [OnceCell<(WindowLooks, PanelLooks)>; 2],
}

impl ThemeRead {
    fn cascades(&self, dark: bool) -> &Cascades {
        self.cascades[dark as usize].get_or_init(|| Cascades::new(Rc::new(self.theme.variant(dark))))
    }

    // each takes its own cascades, so they are kept with the theme as those are
    fn looks(&self, dark: bool) -> &(WindowLooks, PanelLooks) {
        self.looks[dark as usize].get_or_init(|| {
            let theme = &self.cascades(dark).theme;
            (WindowLooks::new(Cascades::new(theme.clone())), PanelLooks::new(Cascades::new(theme.clone())))
        })
    }
}

#[derive(PartialEq)]
enum LayoutAsk {
    BuiltIn(String),
    /// With a `board`, read as a pack's file for that board of the app's: its keys' held and swiped actions are the app's.
    Pages {
        text: String,
        fragments: OMap<String, String>,
        board: Option<String>,
    },
    /// As the app reads a user's own `.layout`, by `based-on=`.
    Own(String),
}

struct LayoutRead {
    layout: Layout,
    fragments: OMap<String, Fragment>,
    // before KeyData laid the app keys' data on it, so a saved file holds none of the app's long presses and swipes
    written: Layout,
    // whose styles and shortcuts it has: a pack's file by its own id, a user's own layout by its `based-on=`
    variant_of: String,
    // its own family's board (check::base_id)
    shape_of: String,
    own: bool,
    ignored: Vec<Ignored>,
    warnings: Vec<Problem>,
}

type Read<T> = Rc<Result<T, Vec<Problem>>>;

/// The last `max` read, the least recently asked for dropped first.
fn kept<A: PartialEq, T>(
    of: &mut Vec<(A, Read<T>)>,
    max: usize,
    ask: A,
    read: impl FnOnce(&A) -> Result<T, Vec<Problem>>,
) -> Read<T> {
    let found = match of.iter().position(|(a, _)| *a == ask) {
        Some(i) => of.remove(i),
        None => {
            let r = Rc::new(read(&ask));
            (ask, r)
        }
    };
    let r = found.1.clone();
    of.push(found);
    if of.len() > max {
        of.remove(0);
    }
    r
}

/// What the page is answered: JSON, and the bytes after it, a scene's or a skin's files'.
pub(crate) struct Answer {
    pub(crate) json: String,
    pub(crate) bytes: Option<Vec<u8>>,
}

pub(crate) type Answered<T> = Result<T, Vec<Problem>>;

fn parsed<T>(p: Parsed<T>) -> Answered<T> {
    match p {
        Parsed::Ok { value, .. } => Ok(value),
        Parsed::Failed(p) => Err(p),
    }
}

pub(crate) fn problem(message: impl Into<String>) -> Vec<Problem> {
    vec![Problem::new(0, message)]
}

pub(crate) fn failed(problems: &[Problem]) -> String {
    json::obj([("ok", "false".into()), ("problems", json::problems(problems)), ("warnings", json::list([]))])
}

pub(crate) fn ok<const N: usize>(warnings: &[Problem], members: [(&str, String); N]) -> String {
    let said = [("ok", "true".into()), ("problems", json::list([])), ("warnings", json::problems(warnings))];
    json::obj(said.into_iter().chain(members))
}

/// A layout without its comments and indents, its lines kept so a problem's line is the file's: what the layout maker
/// starts a layout from.
fn packed(xml: &str) -> String {
    let mut bare = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some((before, after)) = rest.split_once("<!--") {
        bare.push_str(before);
        let (comment, after) = after.split_once("-->").expect("a comment's end");
        bare.extend(comment.chars().filter(|c| *c == '\n'));
        rest = after;
    }
    bare.push_str(rest);
    bare.split('\n').map(|l| l.trim_matches([' ', '\t'])).collect::<Vec<_>>().join("\n")
}

/// The app's boards and fragments, sorted by id.
fn sources() -> &'static Sources {
    static S: OnceLock<Sources> = OnceLock::new();
    S.get_or_init(|| {
        let (mut layouts, mut fragments): (OMap<String, String>, OMap<String, String>) = (Vec::new(), Vec::new());
        for (id, t) in built_in::LAYOUTS {
            let to = if pack_layouts::FRAGMENTS.contains(&id) { &mut fragments } else { &mut layouts };
            to.push((id.into(), packed(t)));
        }
        layouts.sort();
        fragments.sort();
        Sources::new(layouts, fragments)
    })
}

fn source(id: &str) -> Option<&'static String> {
    oget(&sources().layouts, id).or_else(|| oget(&sources().fragments, id))
}

/// The fragments `layout` includes, `own` first, then the app's; a problem for one neither has: a board drawn without
/// its bottom row is not the board.
fn includes(layout: &Layout, own: &OMap<String, Fragment>) -> Answered<OMap<String, Fragment>> {
    let mut found: OMap<String, Fragment> = Vec::new();
    let mut missing = Vec::new();
    for p in &layout.parts {
        let Part::Include(i) = p else { continue };
        match oget(own, i.src.as_str()).or_else(|| sources().fragment(&i.src)) {
            Some(f) => oput(&mut found, i.src.clone(), f.clone()),
            None => missing.push(Problem::new(i.line, format!("no fragment \"{}\" to include", i.src))),
        }
    }
    if missing.is_empty() { Ok(found) } else { Err(missing) }
}

/// The app's board `id` as it is; none for a fragment's id.
fn app_board(id: &str) -> Option<(Layout, OMap<String, Fragment>)> {
    let layout = sources().layout(id)?.clone();
    let fragments = includes(&layout, &Vec::new()).ok()?;
    Some((layout, fragments))
}

fn plain(layout: Layout, fragments: OMap<String, Fragment>) -> LayoutRead {
    LayoutRead {
        written: layout.clone(),
        variant_of: layout.id.clone(),
        shape_of: layout.id.clone(),
        own: false,
        ignored: Vec::new(),
        warnings: Vec::new(),
        layout,
        fragments,
    }
}

fn read_layout(ask: &LayoutAsk) -> Answered<LayoutRead> {
    match ask {
        LayoutAsk::BuiltIn(id) => match app_board(id) {
            Some((layout, fragments)) => Ok(plain(layout, fragments)),
            None => Err(problem(format!("no built-in layout \"{id}\""))),
        },
        LayoutAsk::Pages { text, fragments, board } => {
            let mut own: OMap<String, Fragment> = Vec::new();
            let mut bad = Vec::new();
            for (id, text) in fragments {
                match reader::fragment(text) {
                    Parsed::Ok { value, .. } => own.push((id.clone(), value)),
                    Parsed::Failed(p) => {
                        bad.extend(p.iter().map(|p| Problem::new(p.line, format!("{id}: {}", p.message))))
                    }
                }
            }
            if !bad.is_empty() {
                return Err(bad);
            }
            let layout = parsed(reader::layout(text))?;
            let fragments = includes(&layout, &own)?;
            let Some(board) = board else { return Ok(plain(layout, fragments)) };
            let held = key_data::of(board, &layout, &fragments, Mode::Pack, None, None);
            Ok(LayoutRead { written: layout, ignored: held.ignored, ..plain(held.layout, held.fragments) })
        }
        LayoutAsk::Own(text) => {
            let (layout, warnings) = match reader::layout(text) {
                Parsed::Ok { value, warnings } => (value, warnings),
                Parsed::Failed(p) => return Err(p),
            };
            let fragments = includes(&layout, &Vec::new())?;
            let variant_of = layout.based_on.clone().unwrap_or_else(|| layout.id.clone());
            let shape_of = check::base_id(&layout, sources()).unwrap_or_else(|| variant_of.clone());
            let based_on = layout.based_on.as_deref();
            let held = key_data::of(&layout.id, &layout, &fragments, Mode::Own, based_on, Some(&shape_of));
            Ok(LayoutRead {
                layout: held.layout,
                fragments: held.fragments,
                written: layout,
                variant_of,
                shape_of,
                own: true,
                ignored: held.ignored,
                warnings,
            })
        }
    }
}

fn system_colors(ask: &ThemeAsk) -> Answered<SystemColors> {
    let side = |m: &OMap<String, String>| -> Answered<OMap<String, Argb>> {
        m.iter()
            .map(|(name, c)| match ColorExpr::parse(c) {
                Some(ColorExpr::Literal(argb)) => Ok((name.clone(), argb)),
                _ => Err(problem(format!("system colour {name}: \"{c}\" is not #rrggbb or #aarrggbb"))),
            })
            .collect()
    };
    Ok(SystemColors { light: side(&ask.light)?, dark: side(&ask.dark)? })
}

fn read_theme(ask: &ThemeAsk) -> Answered<ThemeRead> {
    let system = system_colors(ask)?;
    match theme_reader::theme(&ask.text, &system, ask.app.as_deref(), theme_reader::PACK_MAX_STYLES) {
        Parsed::Ok { value, warnings } => {
            Ok(ThemeRead { theme: Rc::new(value), warnings, cascades: Default::default(), looks: Default::default() })
        }
        Parsed::Failed(p) => Err(p),
    }
}

fn read_env(text: &str) -> Answered<Env> {
    parsed(env_json::read(text)).map_err(|problems| {
        problems.iter().map(|p| Problem::new(p.line, format!("environment: {}", p.message))).collect()
    })
}

enum Popup {
    Preview { text: String, key_width: f64, size: Option<f64>, words: bool },
    Keys { labels: Vec<String>, rows: Vec<Vec<i32>>, columns: i32, room: Option<f64>, selected: i32 },
    Menu { cells: Vec<MenuCell>, order: Vec<i32>, selected: i32, disabled: Vec<i32> },
}

impl Popup {
    fn read(a: &mut Ask<'_>) -> Popup {
        match a.u8() {
            0 => Popup::Preview { text: a.text(), key_width: a.f64(), size: a.opt(Ask::f64), words: a.bool() },
            1 => Popup::Keys {
                labels: a.list(Ask::text),
                rows: a.list(|a| a.list(Ask::i32)),
                columns: a.i32(),
                room: a.opt(Ask::f64),
                selected: a.i32(),
            },
            _ => Popup::Menu {
                cells: a.list(Ask::cell),
                order: a.list(Ask::i32),
                selected: a.i32(),
                disabled: a.list(Ask::i32),
            },
        }
    }

    fn build(self, b: &SceneBuilder<'_>, density: f64) -> Answered<Scene> {
        parsed(match self {
            Popup::Preview { text, key_width, size, words } => {
                let size = if words { b.preview_words_size().or_null().map(|(most, _)| most) } else { size };
                b.preview(&text, key_width, size)
            }
            Popup::Keys { labels, rows, columns, room, selected } => {
                let px = |dp| popups::px(dp, density);
                let (width, height) = (px(popups::KEY_MIN_WIDTH_DP), px(popups::KEY_HEIGHT_DP));
                let keys = parsed(b.popup_keys(&labels, columns, room, width, height))?;
                b.popup(&labels, &rows, keys, selected)
            }
            Popup::Menu { cells, order, selected, disabled } => b.menu(&cells, &order, selected, &disabled),
        })
    }
}

fn slots(scene: &Scene, env: &Env) -> String {
    json::list(scene.slots.iter().map(|s| {
        let shown = scroll_category(env, &s.kind, s.list.as_deref());
        let items = shown.as_deref().map(|id| {
            json::list(scroll_list(env, id).iter().map(|item| {
                let label = scroll_lists::label(id, item, env.input.ime.as_deref(), &env.texts.punctuation);
                let command = match item {
                    ScrollItem::Command(key) => Some(key.as_str()),
                    ScrollItem::Text { .. } | ScrollItem::Variables(_) => None,
                };
                json::obj([("label", json::opt(label.as_deref())), ("command", json::opt(command))])
            }))
        });
        json::obj([("shown", json::opt(shown.as_deref())), ("items", items.unwrap_or_else(json::null))])
    }))
}

fn findings(list: &[Finding]) -> String {
    json::list(list.iter().map(|f| {
        json::obj([("line", f.line.to_string()), ("key", json::text(&f.key)), ("args", json::texts(&f.args))])
    }))
}

fn theme_info(t: &ThemeRead, dark: bool) -> String {
    let v = &t.cascades(dark).theme;
    let picture = v.shown_picture().map(|p| {
        json::obj([
            ("src", json::text(&p.src)),
            ("brightness", json::num(Some(p.brightness))),
            ("blurDp", json::num(Some(p.blur_dp))),
            ("cuts", json::map(&p.cuts)),
            ("animated", p.animated.to_string()),
        ])
    });
    let meta = v.meta.as_ref().map(|m| {
        json::obj([
            ("author", json::opt(m.author.as_deref())),
            ("version", json::opt(m.version.as_deref())),
            ("license", json::opt(m.license.as_deref())),
            ("minApp", json::opt(m.min_app.as_deref())),
            ("preview", json::opt(m.preview.as_deref())),
        ])
    });
    // as written, a later version's class too: the maker keeps and saves them all
    let sounds = v.sound_files.iter().map(|(k, f)| json::obj([("key", json::text(k)), ("src", json::text(f))]));
    let key_sounds = v.key_sounds.iter().map(|k| {
        let select = json::texts(k.selectors.iter().map(theme_writer::selector));
        json::obj([("select", select), ("src", json::text(&k.file))])
    });
    json::obj([
        ("name", json::text(&v.name)),
        ("dark", v.dark.to_string()),
        ("variants", variants(&t.theme)),
        ("colors", json::obj(v.colors.iter().map(|(n, c)| (n, json::color(Some(*c)))))),
        ("fonts", json::map(&v.fonts)),
        ("icons", json::map(&v.icons)),
        ("sounds", json::list(sounds)),
        ("keySounds", json::list(key_sounds)),
        ("picture", picture.unwrap_or_else(json::null)),
        ("meta", meta.unwrap_or_else(json::null)),
        // the oldest app that reads and draws all of it, both versions alike (a pack's layouts are the page's to add)
        ("minApp", json::text(features::min_app_of(&t.theme).unwrap_or(check::BASE_VERSION))),
    ])
}

fn variants(t: &Theme) -> String {
    let (light, dark) = t.variants;
    json::texts([(light, "light"), (dark, "dark")].into_iter().filter(|(has, _)| *has).map(|(_, n)| n))
}

/// What the app's own views take of a theme.
fn looks(t: &ThemeRead, env: &Env) -> String {
    let c = t.cascades(env.dark);
    let s: Set = env.scene_set();
    let some = |c: Argb| json::color(Some(c));
    let line = |width: f64, color: Option<Argb>| {
        json::obj([("widthDp", json::num(Some(width))), ("color", json::color(color))])
    };
    let bar = BarLook::of(c, &s, false);
    let (w, p) = t.looks(env.dark);
    let (frame, handle, side) = (w.frame(&s), w.handle(&s, true), w.side_button(&s));
    let (clip, picker, editing, voice) = (p.clipboard(&s), p.picker(&s, false), p.editing(&s), p.voice(&s));
    let base = bar.base.as_ref().map(|b| match b {
        Base::Solid(c) => *c,
        Base::Picture { fallback, .. } => *fallback,
    });
    // the board's picture under the bar as the bar draws it: [bar] is what it averages to
    let picture = match &bar.base {
        Some(Base::Picture { blur_dp, brightness, over, .. }) => json::obj([
            ("blurDp", json::num(Some(*blur_dp))),
            ("brightness", json::num(Some(*brightness))),
            ("over", json::color(*over)),
        ]),
        _ => json::null(),
    };
    let underline = bar.preedit.underline.as_ref().map(|u| line(u.width_dp, u.color));
    let border = frame.border.as_ref().map(|b| line(b.width_dp, Some(b.color)));
    json::obj([
        ("bar", json::color(base)),
        ("barPicture", picture),
        (
            "preedit",
            json::obj([
                ("color", some(bar.preedit.color)),
                ("cursor", some(bar.preedit.cursor)),
                ("underline", underline.unwrap_or_else(json::null)),
            ]),
        ),
        (
            "toolbar",
            json::obj([
                ("fill", json::color(bar.toolbar.fill)),
                ("radiusDp", json::num(bar.toolbar.radius.as_ref().map(|r| r.corners[0]))),
                ("icon", some(bar.toolbar.icon)),
                ("onFill", json::color(bar.toolbar.on_fill)),
                ("onIcon", some(bar.toolbar.on_icon)),
                ("iconPercent", json::num(Some(bar.toolbar.sizes.all))),
                ("iconPercents", json::obj(bar.toolbar.sizes.own.iter().map(|(n, p)| (n, json::num(Some(*p)))))),
            ]),
        ),
        ("panel", json::color(bar.panel)),
        (
            "frame",
            json::obj([
                ("radiusDp", json::num(Some(frame.radius_dp))),
                ("border", border.unwrap_or_else(json::null)),
                ("elevationDp", json::num(Some(frame.elevation_dp))),
                ("shadow", json::color(frame.shadow_color)),
            ]),
        ),
        (
            "handle",
            json::obj([
                ("fill", json::color(handle.fill)),
                ("color", some(handle.color)),
                ("widthDp", json::num(Some(handle.width_dp))),
                ("heightDp", json::num(Some(handle.height_dp))),
            ]),
        ),
        (
            "sideButton",
            json::obj([
                ("fill", json::color(side.fill)),
                ("icon", some(side.icon_color)),
                ("circle", side.circle.to_string()),
                ("radiusDp", json::num(Some(side.radius_dp))),
            ]),
        ),
        ("navbar", json::color(w.navbar(&s))),
        (
            "clipboard",
            json::obj([
                ("fill", some(clip.fill)),
                ("radiusDp", json::num(Some(clip.radius_dp))),
                ("color", some(clip.color)),
            ]),
        ),
        (
            "picker",
            json::obj([
                ("fill", json::color(picker.fill)),
                ("categories", json::color(picker.categories.fill)),
                ("color", some(picker.categories.color)),
                ("selected", json::color(picker.selected.fill)),
                ("selectedColor", some(picker.selected.color)),
            ]),
        ),
        (
            "editing",
            json::obj([
                ("fill", json::color(editing.fill)),
                ("radiusDp", json::num(Some(editing.radius_dp.unwrap_or(editing.key_radius_dp)))),
            ]),
        ),
        (
            "voice",
            json::obj([
                ("fill", some(voice.fill)),
                ("blurDp", json::num(voice.blur_dp)),
                ("mic", some(voice.mic_fill)),
                ("micColor", some(voice.mic_color)),
            ]),
        ),
    ])
}

/// The app's own lists for the layout maker's page.
fn layout_format() -> String {
    let version =
        check::FEATURES.iter().fold(check::BASE_VERSION, |v, (_, f)| if theme_reader::newer(f, v) { f } else { v });
    let limits = [("bytes", pack_layouts::MAX_BYTES), ("id", check::MAX_ID), ("name", check::MAX_NAME)];
    let mut built_in: Vec<&str> = built_in::LAYOUTS.iter().map(|(id, _)| *id).collect();
    built_in.sort();
    json::obj([
        ("version", json::text(version)),
        ("families", json::texts(check::FAMILIES)),
        ("bases", json::texts(check::BASES)),
        // a theme's own made the user's: the 注音 ones stand in for the app's
        ("listed", json::texts(key_data::LISTED)),
        ("pads", json::texts(reader::PADS)),
        ("prefixes", json::texts(check::NAME_PREFIXES)),
        ("builtIn", json::texts(built_in)),
        ("limits", json::obj(limits.map(|(k, v)| (k, v.to_string())))),
        ("keys", json::texts(check::KEYS)),
        (
            "scroll",
            json::obj([
                ("lists", json::texts(scroll_defaults::IDS)),
                ("families", json::texts(reader::SCROLL_FAMILIES)),
                ("most", reader::MAX_SCROLLS.to_string()),
                ("maxShow", reader::MAX_SHOW.to_string()),
            ]),
        ),
    ])
}

/// The scroll lists' categories, in the settings' order, each its built-in items as an env's `scrollItems` takes them.
fn scroll_items() -> String {
    json::obj(scroll_defaults::IDS.map(|id| {
        let items = scroll_defaults::of(id).unwrap_or_default();
        (
            id,
            json::list(items.iter().map(|item| match item {
                ScrollItem::Text { text, as_is } => {
                    json::obj([("text", json::text(text)), ("asIs", as_is.to_string())])
                }
                // the defaults have none
                ScrollItem::Variables(text) => json::obj([("text", json::text(text))]),
                ScrollItem::Command(key) => json::obj([("command", json::text(key))]),
            })),
        )
    }))
}

/// The bounds a style's numbers are read in: what a form offers.
fn limits() -> String {
    let n = |v: f64| json::num(Some(v));
    json::obj([
        ("lengthDp", n(values::MAX_LENGTH_DP)),
        ("offsetDp", n(values::MAX_OFFSET_DP)),
        ("borderDp", n(values::MAX_BORDER_DP)),
        ("blurDp", n(values::MAX_BLUR_DP)),
        ("depthDp", n(values::MAX_DEPTH_DP)),
        ("scale", json::list([n(values::MIN_SCALE), n(values::MAX_SCALE)])),
        ("spacingEm", json::list([n(values::MIN_SPACING_EM), n(values::MAX_SPACING_EM)])),
        ("stops", json::list([values::MIN_STOPS.to_string(), values::MAX_STOPS.to_string()])),
    ])
}

fn read_sound(name: &str, bytes: &[u8]) -> String {
    match sound_file::read(name, bytes) {
        Parsed::Failed(p) => failed(&p),
        Parsed::Ok { value: i, warnings } => {
            let info = [
                ("format", json::text(&format!("{:?}", i.format).to_lowercase())),
                ("channels", i.channels.to_string()),
                ("rate", i.rate.to_string()),
                ("ms", i.ms.to_string()),
                ("decoded", i.decoded().to_string()),
            ];
            ok(&warnings, [("info", json::obj(info))])
        }
    }
}

/// An SVG as `paint`'s `icons` takes it.
fn read_icon(source: &str) -> String {
    match svg_subset::read(source) {
        Parsed::Failed(p) => failed(&p),
        Parsed::Ok { value: icon, warnings } => {
            let paths = icon.paths.iter().map(|p| {
                json::obj([
                    ("d", json::text(&icon_path::text(&p.segments))),
                    ("rule", json::text(if p.even_odd { "evenodd" } else { "nonzero" })),
                    ("alpha", json::num(Some(p.alpha))),
                    ("fill", p.color.map_or_else(json::null, |c| c.0.to_string())),
                ])
            });
            let icon = json::obj([
                ("vw", json::num(Some(icon.width))),
                ("vh", json::num(Some(icon.height))),
                ("vx", json::num(Some(icon.x))),
                ("vy", json::num(Some(icon.y))),
                ("paths", json::list(paths)),
            ]);
            ok(&warnings, [("icon", icon)])
        }
    }
}

/// Where a theme leaves Shift, Backspace, Space or Return blank: the first as text, none, or `*` for too many scenes.
fn blanks(theme: &Rc<Theme>, files: OMap<String, String>) -> String {
    let own = pack_layouts::readable(&files, pack_layouts::replaces);
    let app: Vec<blank_keys::Board> = sources()
        .layouts
        .iter()
        .filter_map(|(id, _)| {
            let (layout, fragments) = app_board(id)?;
            Some(blank_keys::Board { layout, fragments, id: id.clone(), base: None })
        })
        .collect();
    let drawn = pack_layouts::drawn(&app, &own, |id| source(id).cloned());
    let found = blank_keys::find(theme, &drawn, 1);
    json::texts(found.iter().map(|b| if *b == blank_keys::Blank::too_many() { "*".into() } else { b.to_string() }))
}

/// The marks a layout draws with no user setting, firsts shown as `punctuation` maps them: env_json's `marks`.
fn marks(l: &LayoutRead, punctuation: &OMap<String, String>) -> String {
    let nodes = if l.own {
        default_marks::own_nodes(&l.layout, &l.fragments, l.layout.based_on.as_deref(), &app_board)
    } else {
        default_marks::nodes(&l.layout, &l.fragments)
    };
    let variant = default_marks::variant_of(&l.layout, Some(&l.shape_of));
    let json = default_marks::json(&default_marks::shortcuts(&variant, punctuation, true, &nodes));
    if !nodes.iter().any(|(name, _)| name == nine_one::NAME) {
        return json;
    }
    nine_one::in_preview(json, punctuation)
}

fn check_layout(text: &str, app: &str, theme: Option<&Rc<Theme>>) -> String {
    let r = check::check(text, sources(), app, theme, true);
    json::obj([
        ("ok", r.ok().to_string()),
        ("errors", findings(&r.errors)),
        ("warnings", findings(&r.warnings)),
        ("family", json::opt(r.family.as_deref())),
        ("ims", json::texts(&r.ims)),
        ("tables", json::obj(r.tables.iter().map(|(im, lacks)| (*im, json::text(lacks))))),
        ("pads", json::texts(&r.pads)),
        ("commits", json::texts(&r.commits)),
        ("minApp", json::text(&r.min_app)),
    ])
}

/// A pet's state as the page has it written, its numbers what no reader refuses.
fn pet_state(a: &mut Ask<'_>) -> Option<(pet::Name, pet::PetState)> {
    let name = pet::Name::of(&a.text());
    // as many digits as the page reads
    let mut number = || a.i32().clamp(1, 999_999);
    let (frames, columns, fps) = (number(), number(), number());
    let looped = a.bool();
    name.map(|n| (n, pet::PetState { sheet: String::new(), frames, columns, fps, looped }))
}

/// What the keyboard shows some ms after one key that plays a state, none after it: the state, its frame, and when the
/// frame next changes (null: never).
fn pet_frame(a: &mut Ask<'_>) -> String {
    let states: Vec<_> = a.list(pet_state).into_iter().flatten().collect();
    let (name, at) = (pet::Name::of(&a.text()), a.f64() as i64);
    let pet = pet::Pet {
        place: pet::Place::Keyboard,
        align: pet::Align::TopEnd,
        size_dp: pet::DEFAULT_SIZE_DP,
        offset_x_dp: 0.0,
        offset_y_dp: 0.0,
        states,
    };
    let Some(mut machine) = pet::machine::PetMachine::new(&pet) else { return json::null() };
    machine.play(name.unwrap_or(pet::Name::Idle), 0);
    let frame = machine.frame(at);
    let next = machine.next_frame_at_ms(at);
    json::obj([
        ("state", json::text(machine.current().id())),
        ("frame", pet::machine::frame_of(frame).to_string()),
        ("next", if next == pet::machine::NONE { json::null() } else { next.to_string() }),
    ])
}

/// What is wrong with a state's sheet: its id and its numbers, or null.
fn pet_sheet(a: &mut Ask<'_>) -> String {
    let state = pet_state(a);
    let (w, h, bytes, animated) = (a.i32(), a.i32(), a.i32(), a.bool());
    let fault = state.and_then(|(_, s)| pet::fault(&s, w, h, bytes.into(), animated));
    fault.map_or_else(json::null, |f| {
        let args = json::list(f.args().iter().map(i64::to_string));
        json::obj([("id", json::text(f.id())), ("args", args)])
    })
}

fn convert_pack_layout(a: &mut Ask<'_>) -> String {
    let (theme, id, text, fragments, app) = (a.text(), a.text(), a.text(), a.map(), a.text());
    let meta = a.opt(|a| Meta {
        author: a.opt(Ask::text),
        version: None,
        license: a.opt(Ask::text),
        min_app: None,
        preview: None,
    });
    match pack_layouts::convert(&theme, meta.as_ref(), &id, &text, &fragments, sources(), &app, None) {
        Converted::Not(why) => json::obj([("ok", "false".into()), ("why", json::text(&why))]),
        Converted::Done { id, name, text, renames, problems, .. } => json::obj([
            ("ok", "true".into()),
            ("id", json::text(&id)),
            ("name", json::text(&name)),
            ("text", json::text(&text)),
            ("renames", json::map(&renames)),
            ("problems", findings(&problems)),
        ]),
    }
}

#[derive(Default)]
pub struct Web {
    themes: Vec<(ThemeAsk, Read<ThemeRead>)>,
    layouts: Vec<(LayoutAsk, Read<LayoutRead>)>,
    // the scenes built last, by what asked for them, the least recently built dropped first
    last: Vec<(Vec<u8>, Rc<Scene>)>,
}

impl Web {
    /// `page`: the page's text sizes, for a scene not asked in the fixed ones; `skins`: what a skin's conversion asks.
    pub fn answer(&mut self, request: &[u8], page: &dyn TextMeasurer, skins: &dyn SkinPage) -> Vec<u8> {
        let mut a = Ask(request);
        let name = a.text();
        let answer = self.asked(&name, &mut a, page, skins);
        let answer = answer.unwrap_or_else(|p| Answer { json: failed(&p), bytes: None });
        let after = answer.bytes.unwrap_or_default();
        let mut out = Vec::with_capacity(answer.json.len() + after.len() + 4);
        out.extend_from_slice(&(answer.json.len() as i32).to_le_bytes());
        out.extend_from_slice(answer.json.as_bytes());
        out.extend_from_slice(&after);
        out
    }

    fn theme(&mut self, a: &mut Ask<'_>) -> Read<ThemeRead> {
        kept(&mut self.themes, KEPT_THEMES, a.theme(), read_theme)
    }

    fn layout(&mut self, a: &mut Ask<'_>) -> Read<LayoutRead> {
        kept(&mut self.layouts, KEPT_LAYOUTS, a.layout(), read_layout)
    }

    fn asked(&mut self, name: &str, a: &mut Ask<'_>, page: &dyn TextMeasurer, skin: &dyn SkinPage) -> Answered<Answer> {
        let json = match name {
            "scene" => return self.scene(a, page),
            "text" => {
                let scene = self.shown(a.0, page)?;
                json::text(&scene_text::of(&scene))
            }
            "keyAt" => {
                let (x, y) = (a.f64(), a.f64());
                let scene = self.shown(a.0, page)?;
                let key = scene.key_at(x, y);
                key.and_then(|k| scene.keys.iter().position(|o| std::ptr::eq(o, k)))
                    .map_or_else(|| "-1".into(), |i| i.to_string())
            }
            "readTheme" => {
                let t = self.theme(a);
                let t = t.as_ref().as_ref().map_err(Clone::clone)?;
                ok(&t.warnings, [("name", json::text(&t.theme.name)), ("variants", variants(&t.theme))])
            }
            "themeInfo" => {
                let t = self.theme(a);
                theme_info(t.as_ref().as_ref().map_err(Clone::clone)?, a.bool())
            }
            "writeTheme" => {
                let t = self.theme(a);
                let t = t.as_ref().as_ref().map_err(Clone::clone)?;
                let xml = youmo_scene::theme::writer::write(&t.theme).map_err(problem)?;
                ok(&[], [("xml", json::text(&xml))])
            }
            "tintMask" => {
                let t = self.theme(a);
                let t = t.as_ref().as_ref().map_err(Clone::clone)?;
                let op = paint::icon(&t.theme, &a.text(), Rect::new(0.0, 0.0, 0.0, 0.0), Argb(0), 0.0);
                matches!(op, youmo_scene::scene::Op::Icon { tint_mask: true, .. }).to_string()
            }
            "blankKeys" => {
                let t = self.theme(a);
                let t = t.as_ref().as_ref().map_err(Clone::clone)?;
                blanks(&t.theme, a.map())
            }
            "looks" => {
                let t = self.theme(a);
                let env = read_env(&a.text())?;
                ok(&[], [("looks", looks(t.as_ref().as_ref().map_err(Clone::clone)?, &env))])
            }
            "readLayout" => {
                let l = self.layout(a);
                let l = l.as_ref().as_ref().map_err(Clone::clone)?;
                let ignored = l.ignored.iter().map(|i| {
                    json::obj([
                        ("file", json::text(&i.file)),
                        ("line", i.line.to_string()),
                        ("what", json::text(&i.what)),
                    ])
                });
                let of = [("id", &l.layout.id), ("name", &l.layout.name), ("family", &l.layout.family)];
                let layout = json::obj(of.map(|(k, v)| (k, json::text(v))));
                ok(&l.warnings, [("layout", layout), ("ignored", json::list(ignored))])
            }
            "writeLayout" => {
                let l = self.layout(a);
                json::text(&writer::write(&l.as_ref().as_ref().map_err(Clone::clone)?.written))
            }
            "defaultMarks" => {
                let l = self.layout(a);
                marks(l.as_ref().as_ref().map_err(Clone::clone)?, &a.map())
            }
            "refuses" => {
                let l = self.layout(a);
                let l = l.as_ref().as_ref().map_err(Clone::clone)?;
                let id = a.text();
                let (app, fragments) = app_board(&id).map_or((None, Vec::new()), |(l, f)| (Some(l), f));
                let why = pack_layouts::judge(&id, &l.layout, &l.fragments, app.as_ref(), &fragments, true);
                json::opt(why.as_deref())
            }
            "sources" | "keyClasses" => self.keys(name, a)?,
            "checkLayout" => {
                let (text, app) = (a.text(), a.text());
                let t = a.opt(|a| self.theme(a));
                let t = t.as_ref().and_then(|t| t.as_ref().as_ref().ok());
                check_layout(&text, &app, t.map(|t| &t.theme))
            }
            "convertPackLayout" => convert_pack_layout(a),
            "readSound" => read_sound(&a.text(), a.bytes()),
            "readIcon" => read_icon(&a.text()),
            "layoutFormat" => layout_format(),
            "scrollDefaults" => scroll_items(),
            "limits" => limits(),
            "iconTwin" => json::text(&youmo_scene::engine::bar_look::twin(&a.text())),
            "screenLandscape" => screen_shape::landscape(a.bool(), a.i32()).to_string(),
            "replaces" => pack_layouts::replaces(&a.text()).to_string(),
            "newer" => theme_reader::newer(&a.text(), &a.text()).to_string(),
            "layouts" => json::texts(sources().layouts.iter().map(|(id, _)| id)),
            "layoutSource" => json::opt(source(&a.text()).map(String::as_str)),
            "themes" => json::texts(built_in::THEMES.map(|(id, _)| id)),
            "themeSource" => json::opt(built_in::theme(&a.text())),
            "lowContrast" => {
                let t = self.theme(a);
                let t = t.as_ref().as_ref().map_err(Clone::clone)?;
                let versions =
                    |dark: Vec<bool>| json::texts(dark.into_iter().map(|d| if d { "dark" } else { "light" }));
                let bare = pack_check::low_contrast_bare(&t.theme);
                json::obj([("drawn", versions(pack_check::low_contrast(&t.theme))), ("bare", versions(bare))])
            }
            "petFrame" => pet_frame(a),
            "petSheet" => pet_sheet(a),
            "skinLimits" => skins::limits(),
            "skinUnsupported" => skins::unsupported(a),
            "skinUnpack" => return Ok(skins::unpack(a, skin)),
            "skinOpen" => return Ok(skins::open(a, skin)),
            "convertSkin" => return Ok(skins::convert(a, skin, sources())),
            "skinResized" => return skins::resized(a),
            "convert30" => skins::convert30(&a.text()),
            _ => panic!("no question {name:?}"),
        };
        Ok(Answer { json, bytes: None })
    }

    /// Each property's winning style, or each key's own `class=` names, where the env shows the layout.
    fn keys(&mut self, name: &str, a: &mut Ask<'_>) -> Answered<String> {
        let l = self.layout(a);
        let l = l.as_ref().as_ref().map_err(Clone::clone)?;
        let t = self.theme(a);
        let env = read_env(&a.text())?;
        let c = t.as_ref().as_ref().map_err(Clone::clone)?.cascades(env.dark);
        let b = SceneBuilder::new(c.theme.clone(), &env, &FixedMeasurer, &Material, Some(c));
        if name == "keyClasses" {
            let classes = b.key_classes(&l.layout, &l.fragments);
            return Ok(ok(&[], [("classes", json::obj(classes.iter().map(|(id, c)| (id, json::texts(c)))))]));
        }
        let (key, part, states) = (a.text(), a.opt(Ask::text), a.list(Ask::text).into_iter().collect());
        let mut found = b.sources(&l.layout, &l.fragments, &key, part.as_deref(), &states);
        found.sort();
        let rows = found.iter().map(|(p, s)| {
            let style = &c.theme.styles[*s];
            json::obj([
                ("property", json::text(p)),
                ("line", style.line.to_string()),
                ("order", style.order.to_string()),
            ])
        });
        Ok(ok(&[], [("sources", json::list(rows))]))
    }

    fn scene(&mut self, a: &mut Ask<'_>, page: &dyn TextMeasurer) -> Answered<Answer> {
        let (scene, warnings, env) = self.build(a.0, page)?;
        let json = ok(&warnings, [("slots", slots(&scene, &env)), ("density", json::num(Some(env.density)))]);
        Ok(Answer { json, bytes: Some(wire::scene_bytes(&scene)) })
    }

    fn shown(&mut self, ask: &[u8], page: &dyn TextMeasurer) -> Answered<Rc<Scene>> {
        match self.last.iter().position(|(of, _)| of == ask) {
            // the most lately asked kept last, as [kept]'s: the scene a pointer is over outlives four built after it
            Some(i) => {
                let hit = self.last.remove(i);
                let scene = hit.1.clone();
                self.last.push(hit);
                Ok(scene)
            }
            None => self.build(ask, page).map(|(scene, _, _)| scene),
        }
    }

    fn build(&mut self, ask: &[u8], page: &dyn TextMeasurer) -> Answered<(Rc<Scene>, Vec<Problem>, Env)> {
        let a = &mut Ask(ask);
        let kind = a.u8();
        let measurer = if a.bool() { &FixedMeasurer } else { page };
        // the board's own layout first: a name that is none is said before an environment's problems
        let layout = (kind == 0).then(|| self.layout(a));
        let layout = match &layout {
            Some(l) => Some(l.as_ref().as_ref().map_err(Clone::clone)?),
            None => None,
        };
        let t = self.theme(a);
        let mut env = read_env(&a.text())?;
        // a user's layout is styled by its based-on's name too, where the env names none
        if let Some(l) = layout.filter(|l| env.base.is_none() && l.variant_of != l.layout.id) {
            env.base = Some(l.variant_of.clone());
        }
        let c = t.as_ref().as_ref().map_err(Clone::clone)?.cascades(env.dark);
        let builder = || SceneBuilder::new(c.theme.clone(), &env, measurer, &Material, Some(c));
        let (scene, warnings) = match (layout, kind) {
            (Some(l), _) => match builder().build(&l.layout, &l.fragments) {
                Parsed::Ok { value, warnings } => (value, warnings),
                Parsed::Failed(p) => return Err(p),
            },
            (None, 1) => (bar(c, &env, measurer), Vec::new()),
            _ => (Popup::read(a).build(&builder(), env.density)?, Vec::new()),
        };
        let scene = Rc::new(scene);
        self.last.retain(|(of, _)| of != ask);
        self.last.push((ask.to_vec(), scene.clone()));
        if self.last.len() > KEPT_SCENES {
            self.last.remove(0);
        }
        Ok((scene, warnings, env))
    }
}

fn bar(c: &Cascades, env: &Env, measurer: &dyn TextMeasurer) -> Scene {
    let look = BarLook::of(c, &env.scene_set(), false);
    let metrics = bar_sample::Metrics {
        width: env.width,
        height: (BAR_DP * look.height_percent / 100.0 * env.density).trunc(),
        density: env.density,
        text_size: BAR_TEXT_SP * env.density,
        padding_dp: BAR_PADDING_DP,
        min_width_dp: BAR_MIN_DP,
        divider_dp: 1.0,
        divider_inset_dp: 8.0,
    };
    bar_sample::scene(&look, &metrics, measurer, &bar_sample::SAMPLES, None, None)
}

#[cfg(test)]
mod tests {
    use super::kept;
    use std::cell::Cell;

    #[test]
    fn the_least_recently_asked_is_dropped_and_one_asked_again_is_not_read_again() {
        let (mut of, reads) = (Vec::new(), Cell::new(0));
        let mut ask = |a: u8| {
            *kept(&mut of, 2, a, |a| Ok::<_, Vec<_>>((reads.set(reads.get() + 1), *a).1)).as_ref().as_ref().unwrap()
        };
        assert_eq!([ask(1), ask(2), ask(1)], [1, 2, 1]);
        assert_eq!(reads.get(), 2);
        ask(3);
        ask(1);
        assert_eq!(reads.get(), 3, "1 kept: 2 was asked for least lately");
        ask(2);
        assert_eq!(reads.get(), 4);
    }
}

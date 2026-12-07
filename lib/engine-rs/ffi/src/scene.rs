//! The keyboard's `Scene` (youmo-scene) for the app (dev/design/xplat.md §3, X3a): a theme and a layout given once as
//! their files' text and read on the thread that builds, the text sizes a build lacks asked back and told in batches,
//! the scene handed back as bytes engine-binding's `SceneBytes` reads into the Kotlin `Scene` the painter draws.
use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use youmo_scene::canvas::cell_layout;
use youmo_scene::engine::env::Env;
use youmo_scene::engine::measure::{Material, TextMeasurer, TextMetrics};
use youmo_scene::engine::popups::{MenuCell, PopupKeys, PopupMotion};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::json::env_json;
use youmo_scene::kt::OMap;
use youmo_scene::layout::model::{Face, Fragment, KeyAttrs, Layout, Text};
use youmo_scene::layout::reader;
use youmo_scene::parsed::{Parsed, Problem};
use youmo_scene::scene::{KeyEffect, KeyNode, KeyState, MarkFate, Op, Scene, SlotNode};
use youmo_scene::shape::{PathOp, Rect, Shape};
use youmo_scene::theme::cascade::Cascades;
use youmo_scene::theme::model::SystemColors;
use youmo_scene::theme::reader::theme as read_theme;
use youmo_scene::theme::{Argb, Theme, Transition};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static PANICS: AtomicU32 = AtomicU32::new(0);

/// The bytes' first: SceneBytes refuses any other, so the two sides changed apart fail loudly.
const FORMAT: u8 = 1;

/// The scene calls that panicked so far, caught and answered as refusals (the debug provider's `scenePanics`).
#[uniffi::export]
pub fn scene_panics() -> u32 {
    PANICS.load(Ordering::Relaxed)
}

fn panicked(payload: &(dyn std::any::Any + Send)) -> String {
    PANICS.fetch_add(1, Ordering::Relaxed);
    crate::error::caught(payload).0
}

// a theme's or layout's read kept per thread (Rc inside, so not Send): the last few, as the app keeps its own
const KEPT_THEMES: usize = 4;
const KEPT_LAYOUTS: usize = 16;
// a measurer's sizes kept across scenes (Shift's rebuild measures the same labels); emptied whole past this once a
// scene is made, never between the builds of one (they would ask again for what was told)
const KEPT_SIZES: usize = 4096;

/// A theme as its file's text (ThemeWriter's), the version drawn and the system's colours its `system()` takes; [files_in]
/// a pack's directory, its files named by their paths there (a path is not a name a theme file may give).
#[derive(uniffi::Object)]
pub struct SceneTheme {
    id: u64,
    text: String,
    dark: bool,
    system: SystemColors,
    files_in: Option<String>,
}

#[uniffi::export]
impl SceneTheme {
    #[uniffi::constructor]
    pub fn new(
        text: String,
        dark: bool,
        system_light: HashMap<String, i32>,
        system_dark: HashMap<String, i32>,
        files_in: Option<String>,
    ) -> Arc<Self> {
        let colors = |m: HashMap<String, i32>| m.into_iter().map(|(k, v)| (k, Argb(v))).collect();
        Arc::new(SceneTheme {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            text,
            dark,
            system: SystemColors { light: colors(system_light), dark: colors(system_dark) },
            files_in,
        })
    }
}

/// A layout and the fragments it includes, each as its file's text (LayoutWriter's), or a key cell's one key.
#[derive(uniffi::Object)]
pub struct SceneLayout {
    id: u64,
    source: LayoutSource,
}

enum LayoutSource {
    Text { layout: String, fragments: HashMap<String, String> },
    // made, not read: no file could say a literal `{` or a size of many decimals, which a grid's cell may have
    Cell(Box<Result<KeyAttrs, Vec<Problem>>>),
}

#[uniffi::export]
impl SceneLayout {
    #[uniffi::constructor]
    pub fn new(layout: String, fragments: HashMap<String, String>) -> Arc<Self> {
        Arc::new(SceneLayout {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            source: LayoutSource::Text { layout, fragments },
        })
    }

    /// Kotlin `SceneKeyCell.build`'s layout of [attrs].
    #[uniffi::constructor]
    pub fn cell(attrs: CellAttrs) -> Arc<Self> {
        Arc::new(SceneLayout {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            source: LayoutSource::Cell(Box::new(attrs.key_attrs())),
        })
    }
}

/// A text of a key: as it is, or a binding (`{name}`, `{name:arg}`) to be read.
#[derive(uniffi::Record)]
pub struct CellText {
    pub text: String,
    pub binding: bool,
}

/// Kotlin `KeyAttrs` but its width (a cell's is the cell's); [face] by its XML name.
#[derive(uniffi::Record)]
pub struct CellAttrs {
    pub rows: Option<i32>,
    pub label: Option<CellText>,
    pub alt: Option<CellText>,
    pub icon: Option<CellText>,
    pub kind: Option<String>,
    pub role: Option<String>,
    pub classes: Option<Vec<String>>,
    pub text_size: Option<f64>,
    pub compact_text_scale: Option<f64>,
    pub bold: Option<bool>,
    pub face: Option<String>,
    pub margin: Option<bool>,
    pub a11y: Option<CellText>,
    pub sound: Option<String>,
    pub badge: Option<CellText>,
    pub actions: Vec<CellAction>,
    pub shortcut: Option<String>,
    pub mark: Option<bool>,
    pub split_after: Option<bool>,
}

#[derive(uniffi::Record)]
pub struct CellAction {
    pub name: String,
    pub value: String,
}

impl CellAttrs {
    fn key_attrs(self) -> Result<KeyAttrs, Vec<Problem>> {
        let text = |t: Option<CellText>| -> Result<Option<Text>, Vec<Problem>> {
            match t {
                None => Ok(None),
                Some(CellText { text, binding: false }) => Ok(Some(Text::Literal(text))),
                Some(CellText { text, binding: true }) => match reader::text(&text) {
                    Some(b @ Text::Binding { .. }) => Ok(Some(b)),
                    _ => Err(vec![Problem::new(0, format!("{text} is no binding"))]),
                },
            }
        };
        let face = match self.face.as_deref() {
            None => None,
            Some(x) => Some(
                [Face::Default, Face::Keep, Face::None, Face::Special]
                    .into_iter()
                    .find(|f| f.xml() == x)
                    .ok_or_else(|| vec![Problem::new(0, format!("no face {x}"))])?,
            ),
        };
        Ok(KeyAttrs {
            width: None,
            rows: self.rows,
            label: text(self.label)?,
            alt: text(self.alt)?,
            icon: text(self.icon)?,
            kind: self.kind,
            role: self.role,
            classes: self.classes,
            text_size: self.text_size,
            compact_text_scale: self.compact_text_scale,
            bold: self.bold,
            face,
            margin: self.margin,
            a11y: text(self.a11y)?,
            sound: self.sound,
            badge: text(self.badge)?,
            actions: self.actions.into_iter().map(|a| (a.name, a.value)).collect(),
            shortcut: self.shortcut,
            mark: self.mark,
            split_after: self.split_after,
        })
    }
}

/// A text measured by the platform: Kotlin `TextMeasurer.measure` with its letter spacing (0: none) and the answer.
#[derive(uniffi::Record)]
pub struct SceneSize {
    pub text: String,
    pub font: String,
    pub weight: i32,
    pub size: f64,
    pub letter_spacing: f64,
    pub advance: f64,
    pub ink_left: f64,
    pub ink_top: f64,
    pub ink_right: f64,
    pub ink_bottom: f64,
    pub top: f64,
    pub bottom: f64,
}

type SizeKey = (String, String, i32, u64, u64);

/// The platform's text sizes, told in batches ([scene_build] answers what it lacks) rather than asked one by one: a
/// callback each would cross the binding per text, and through JNA its vtable is the last class loader's.
#[derive(uniffi::Object)]
pub struct SceneMeasurer {
    known: Mutex<HashMap<SizeKey, TextMetrics>>,
}

#[uniffi::export]
impl SceneMeasurer {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(SceneMeasurer { known: Mutex::new(HashMap::new()) })
    }

    pub fn tell(&self, sizes: Vec<SceneSize>) {
        let mut known = self.known.lock().unwrap_or_else(|e| e.into_inner());
        for s in sizes {
            let m = TextMetrics {
                advance: s.advance,
                ink: Rect::new(s.ink_left, s.ink_top, s.ink_right, s.ink_bottom),
                top: s.top,
                bottom: s.bottom,
            };
            known.insert((s.text, s.font, s.weight, s.size.to_bits(), s.letter_spacing.to_bits()), m);
        }
    }
}

/// One build's measurer: what is not known yet is noted and measured as nothing, the build then thrown away.
struct Asking<'a> {
    known: &'a SceneMeasurer,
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

fn problems<T>(p: Parsed<T>) -> Result<T, Vec<Problem>> {
    match p {
        Parsed::Ok { value, .. } => Ok(value),
        Parsed::Failed(p) => Err(p),
    }
}

fn theme_read(t: &SceneTheme) -> Rc<Result<ThemeRead, Vec<Problem>>> {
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

fn layout_read(l: &SceneLayout) -> Rc<Result<LayoutRead, Vec<Problem>>> {
    match &l.source {
        // not kept: a grid's cells, each its own, would push the boards' out
        LayoutSource::Cell(attrs) => Rc::new(attrs.as_ref().clone().map(|a| (cell_layout(a), Vec::new()))),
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

/// Kotlin `SceneBuilder(theme, env, measurer, cascades = …).build(layout, fragments)`: [env] as EnvJson's; the
/// scene's bytes (SceneBytes), the problems that refused it, or the texts [measurer] is to be told first.
#[uniffi::export]
pub fn scene_build(
    theme: Arc<SceneTheme>,
    layout: Arc<SceneLayout>,
    env: String,
    measurer: Arc<SceneMeasurer>,
) -> Vec<u8> {
    answered(&theme, &env, &measurer, Bytes::scene, |t, env, asking| {
        let l = layout_read(&layout);
        let (layout, fragments) = l.as_ref().as_ref().map_err(Clone::clone)?;
        problems(SceneBuilder::new(t.theme.clone(), env, asking, &Material, Some(&t.cascades)).build(layout, fragments))
    })
}

/// A menu's cell: Kotlin `MenuCell`.
#[derive(uniffi::Record)]
pub struct PopupCell {
    pub label: String,
    pub icon: Option<String>,
}

/// What Kotlin `SceneBuilder`'s popup methods are asked, each answered as its own value (see [Bytes::popup]).
#[derive(uniffi::Enum)]
pub enum PopupAsk {
    Preview { text: String, key_width: f64, size: Option<f64> },
    Motion { widget: String },
    WordsSize,
    Padding,
    PreviewWidth { text: String, size: f64 },
    Keys { labels: Vec<String>, columns: i32, room: Option<f64>, min_width: f64, height: f64 },
    Popup { labels: Vec<String>, rows: Vec<Vec<i32>>, width: f64, height: f64, size: f64, selected: i32 },
    MenuKeys { cells: Vec<PopupCell> },
    Menu { cells: Vec<PopupCell>, order: Vec<i32>, selected: i32, disabled: Vec<i32> },
}

enum PopupAnswer {
    Scene(Scene),
    Motion(Option<PopupMotion>),
    Numbers(Vec<f64>),
}

fn menu_cells(cells: &[PopupCell]) -> Vec<MenuCell> {
    cells.iter().map(|c| MenuCell { label: c.label.clone(), icon: c.icon.clone() }).collect()
}

/// Kotlin `SceneBuilder(theme, env, measurer, cascades = …)`'s popup methods, as [scene_build] answers.
#[uniffi::export]
pub fn scene_popup(theme: Arc<SceneTheme>, env: String, measurer: Arc<SceneMeasurer>, ask: PopupAsk) -> Vec<u8> {
    answered(&theme, &env, &measurer, Bytes::popup, |t, env, asking| {
        let b = SceneBuilder::new(t.theme.clone(), env, asking, &Material, Some(&t.cascades));
        problems(match ask {
            PopupAsk::Preview { text, key_width, size } => b.preview(&text, key_width, size).map(PopupAnswer::Scene),
            PopupAsk::Motion { widget } => b.popup_motion(&widget).map(PopupAnswer::Motion),
            PopupAsk::WordsSize => b.preview_words_size().map(|(a, z)| PopupAnswer::Numbers(vec![a, z])),
            PopupAsk::Padding => b.preview_padding().map(|p| PopupAnswer::Numbers(vec![p])),
            PopupAsk::PreviewWidth { text, size } => {
                b.preview_width(&text, size).map(|w| PopupAnswer::Numbers(vec![w]))
            }
            PopupAsk::Keys { labels, columns, room, min_width, height } => b
                .popup_keys(&labels, columns, room, min_width, height)
                .map(|k| PopupAnswer::Numbers(vec![k.width, k.height, k.size])),
            PopupAsk::Popup { labels, rows, width, height, size, selected } => {
                b.popup(&labels, &rows, PopupKeys { width, height, size }, selected).map(PopupAnswer::Scene)
            }
            PopupAsk::MenuKeys { cells } => {
                b.menu_keys(&menu_cells(&cells)).map(|k| PopupAnswer::Numbers(vec![k.width, k.height, k.size]))
            }
            PopupAsk::Menu { cells, order, selected, disabled } => {
                b.menu(&menu_cells(&cells), &order, selected, &disabled).map(PopupAnswer::Scene)
            }
        })
    })
}

/// One call's answer: tag 0 and the value, 1 and the problems that refused it, 2 and the texts to be told first (the
/// value then made on sizes of nothing, whatever it came to).
fn answered<T>(
    theme: &SceneTheme,
    env: &str,
    measurer: &SceneMeasurer,
    write: fn(&mut Bytes, &T),
    make: impl FnOnce(&ThemeRead, &Env, &Asking<'_>) -> Result<T, Vec<Problem>>,
) -> Vec<u8> {
    crate::error::hook_panics();
    // the encoding too: a panic anywhere is a refusal, never one through the binding
    let out = catch_unwind(AssertUnwindSafe(|| {
        let asking = Asking { known: measurer, lacking: RefCell::new(Vec::new()) };
        let built = catch_unwind(AssertUnwindSafe(|| -> Result<T, Vec<Problem>> {
            let t = theme_read(theme);
            let t = t.as_ref().as_ref().map_err(Clone::clone)?;
            let env: Env = problems(env_json::read(env))?;
            make(t, &env, &asking)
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
        if known.len() > KEPT_SIZES {
            known.clear();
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
    });
    // one the scene caught itself (a file's part refused) left its trace for the next door that catches on this thread
    if crate::error::forget_last() {
        PANICS.fetch_add(1, Ordering::Relaxed);
    }
    out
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
    use youmo_scene::built_in;
    use youmo_scene::engine::measure::FixedMeasurer;

    fn tell_fixed(m: &SceneMeasurer, lacking: Vec<SizeKey>) {
        m.tell(
            lacking
                .into_iter()
                .map(|(text, font, weight, size, ls)| {
                    let (size, ls) = (f64::from_bits(size), f64::from_bits(ls));
                    let x = FixedMeasurer.measure_spaced(&text, &font, weight, size, ls);
                    SceneSize {
                        text,
                        font,
                        weight,
                        size,
                        letter_spacing: ls,
                        advance: x.advance,
                        ink_left: x.ink.left,
                        ink_top: x.ink.top,
                        ink_right: x.ink.right,
                        ink_bottom: x.ink.bottom,
                        top: x.top,
                        bottom: x.bottom,
                    }
                })
                .collect(),
        )
    }

    fn qwerty() -> (Arc<SceneTheme>, Arc<SceneLayout>) {
        let t = SceneTheme::new(built_in::theme("pixel").unwrap().into(), false, HashMap::new(), HashMap::new(), None);
        (t, SceneLayout::new(built_in::layout("qwerty").unwrap().into(), HashMap::new()))
    }

    const ENV: &str = r#"{"width":1080.0,"height":720.0,"density":2.625}"#;

    #[test]
    fn a_build_asks_for_the_sizes_it_lacks_until_it_has_them() {
        let (t, l) = qwerty();
        let m = SceneMeasurer::new();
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
            assert_eq!(scene_build(t.clone(), l.clone(), ENV.into(), m.clone())[..2], [FORMAT, 2]);
            tell_fixed(&m, lacking);
            rounds += 1;
            assert!(rounds < 8, "{rounds} rounds");
        }
        assert!(rounds >= 1);
        assert_eq!(scene_build(t, l, ENV.into(), m)[..2], [FORMAT, 0]);
    }

    #[test]
    fn sizes_past_the_cap_are_dropped_only_once_a_scene_is_made() {
        let (t, l) = qwerty();
        let m = SceneMeasurer::new();
        let many = (0..=KEPT_SIZES).map(|i| (format!("x{i}"), String::new(), 400, 1f64.to_bits(), 0f64.to_bits()));
        tell_fixed(&m, many.collect());
        let mut rounds = 0;
        let mut out = scene_build(t.clone(), l.clone(), ENV.into(), m.clone());
        while out[1] == 2 {
            assert!(m.known.lock().unwrap().len() > KEPT_SIZES, "kept between the builds of one scene");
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
            tell_fixed(&m, lacking);
            out = scene_build(t.clone(), l.clone(), ENV.into(), m.clone());
            rounds += 1;
            assert!(rounds < 8);
        }
        assert_eq!(out[..2], [FORMAT, 0]);
        assert!(m.known.lock().unwrap().is_empty(), "emptied once made");
    }

    #[test]
    fn a_refused_layout_answers_its_problems() {
        let (t, _) = qwerty();
        let l = SceneLayout::new("<keyboard/>".into(), HashMap::new());
        assert_eq!(scene_build(t, l, ENV.into(), SceneMeasurer::new())[..2], [FORMAT, 1]);
    }

    /// Per scene: the env read, the build and its bytes, sizes known (`ROUNDS=…` for longer, to profile).
    #[test]
    #[ignore]
    fn scene_timing() {
        let themes: Vec<_> = built_in::THEMES
            .iter()
            .take(4)
            .map(|(_, t)| SceneTheme::new(t.to_string(), false, HashMap::new(), HashMap::new(), None))
            .collect();
        let layouts: Vec<_> = built_in::LAYOUTS
            .iter()
            .filter(|(_, t)| t.contains("<keyboard"))
            .map(|(_, t)| {
                let f = HashMap::from([(
                    "grouped-bottom".to_string(),
                    built_in::layout("grouped-bottom").unwrap().to_string(),
                )]);
                SceneLayout::new(t.to_string(), f)
            })
            .collect();
        let m = SceneMeasurer::new();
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

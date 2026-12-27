//! The keyboard's `Scene` (youmo-scene) for the app (dev/design/xplat.md §3, X3a): youmo-scene's `wire` behind
//! uniffi, the scene handed back as bytes engine-binding's `SceneBytes` reads into the Kotlin `Scene` the painter draws.
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use youmo_scene::engine::measure::TextMetrics;
use youmo_scene::engine::popups::MenuCell;
use youmo_scene::layout::model::{Face, KeyAttrs, Text};
use youmo_scene::layout::reader;
use youmo_scene::parsed::Problem;
use youmo_scene::shape::Rect;
use youmo_scene::theme::Argb;
use youmo_scene::theme::model::SystemColors;
use youmo_scene::wire::{self, LayoutText, Sizes, ThemeText};

static PANICS: AtomicU32 = AtomicU32::new(0);

/// The scene calls that panicked so far, caught and answered as refusals (the debug provider's `scenePanics`).
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn scene_panics() -> u32 {
    PANICS.load(Ordering::Relaxed)
}

/// A caught panic counted: its message, and with where and the backtrace.
pub(crate) fn panicked(payload: &(dyn std::any::Any + Send)) -> (String, String) {
    PANICS.fetch_add(1, Ordering::Relaxed);
    crate::error::caught(payload)
}

/// A theme as its file's text (ThemeWriter's), the version drawn and the system's colours its `system()` takes; [files_in]
/// a pack's directory, its files named by their paths there (a path is not a name a theme file may give).
#[cfg_attr(feature = "binding", derive(uniffi::Object))]
pub struct SceneTheme(ThemeText);

#[cfg_attr(feature = "binding", uniffi::export)]
impl SceneTheme {
    #[cfg_attr(feature = "binding", uniffi::constructor)]
    pub fn new(
        text: String,
        dark: bool,
        system_light: HashMap<String, i32>,
        system_dark: HashMap<String, i32>,
        files_in: Option<String>,
    ) -> Arc<Self> {
        let colors = |m: HashMap<String, i32>| m.into_iter().map(|(k, v)| (k, Argb(v))).collect();
        let system = SystemColors { light: colors(system_light), dark: colors(system_dark) };
        Arc::new(SceneTheme(ThemeText::new(text, dark, system, files_in)))
    }
}

/// A layout and the fragments it includes, each as its file's text (LayoutWriter's), or a key cell's one key.
#[cfg_attr(feature = "binding", derive(uniffi::Object))]
pub struct SceneLayout(LayoutText);

#[cfg_attr(feature = "binding", uniffi::export)]
impl SceneLayout {
    #[cfg_attr(feature = "binding", uniffi::constructor)]
    pub fn new(layout: String, fragments: HashMap<String, String>) -> Arc<Self> {
        Arc::new(SceneLayout(LayoutText::new(layout, fragments)))
    }

    /// Kotlin `SceneKeyCell.build`'s layout of [attrs].
    #[cfg_attr(feature = "binding", uniffi::constructor)]
    pub fn cell(attrs: CellAttrs) -> Arc<Self> {
        Arc::new(SceneLayout(LayoutText::cell(attrs.key_attrs())))
    }
}

/// A text of a key: as it is, or a binding (`{name}`, `{name:arg}`) to be read.
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct CellText {
    pub text: String,
    pub binding: bool,
}

/// Kotlin `KeyAttrs` but its width (a cell's is the cell's); [face] by its XML name.
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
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

#[cfg_attr(feature = "binding", derive(uniffi::Record))]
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
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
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

/// The platform's text sizes, told in batches ([scene_build] answers what it lacks) rather than asked one by one: a
/// callback each would cross the binding per text, and through JNA its vtable is the last class loader's.
#[cfg_attr(feature = "binding", derive(uniffi::Object))]
pub struct SceneMeasurer(Sizes);

#[cfg_attr(feature = "binding", uniffi::export)]
impl SceneMeasurer {
    #[cfg_attr(feature = "binding", uniffi::constructor)]
    pub fn new() -> Arc<Self> {
        Arc::new(SceneMeasurer(Sizes::default()))
    }

    pub fn tell(&self, sizes: Vec<SceneSize>) {
        self.0.tell(sizes.into_iter().map(|s| {
            let m = TextMetrics {
                advance: s.advance,
                ink: Rect::new(s.ink_left, s.ink_top, s.ink_right, s.ink_bottom),
                top: s.top,
                bottom: s.bottom,
            };
            ((s.text, s.font, s.weight, s.size, s.letter_spacing), m)
        }));
    }
}

/// One call through the binding: a panic in it is counted, as is one the scene caught itself (a file's part refused),
/// whose trace is left for the next door that catches on this thread.
fn door(call: impl FnOnce(wire::Panicked<'_>) -> Vec<u8>) -> Vec<u8> {
    crate::error::hook_panics();
    let out = call(&|p| panicked(p).0);
    if crate::error::forget_last() {
        PANICS.fetch_add(1, Ordering::Relaxed);
    }
    out
}

/// Kotlin `SceneBuilder(theme, env, measurer, cascades = …).build(layout, fragments)`: [env] as EnvJson's; the
/// scene's bytes (SceneBytes), the problems that refused it, or the texts [measurer] is to be told first.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn scene_build(
    theme: Arc<SceneTheme>,
    layout: Arc<SceneLayout>,
    env: String,
    measurer: Arc<SceneMeasurer>,
) -> Vec<u8> {
    door(|p| wire::build(&theme.0, &layout.0, &env, &measurer.0, p))
}

/// A menu's cell: Kotlin `MenuCell`.
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct PopupCell {
    pub label: String,
    pub icon: Option<String>,
}

/// What Kotlin `SceneBuilder`'s popup methods are asked, each answered as its own value (wire's `PopupAsk`).
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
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

fn menu_cells(cells: Vec<PopupCell>) -> Vec<MenuCell> {
    cells.into_iter().map(|c| MenuCell { label: c.label, icon: c.icon }).collect()
}

/// Kotlin `SceneBuilder(theme, env, measurer, cascades = …)`'s popup methods, as [scene_build] answers.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn scene_popup(theme: Arc<SceneTheme>, env: String, measurer: Arc<SceneMeasurer>, ask: PopupAsk) -> Vec<u8> {
    let ask = match ask {
        PopupAsk::Preview { text, key_width, size } => wire::PopupAsk::Preview { text, key_width, size },
        PopupAsk::Motion { widget } => wire::PopupAsk::Motion { widget },
        PopupAsk::WordsSize => wire::PopupAsk::WordsSize,
        PopupAsk::Padding => wire::PopupAsk::Padding,
        PopupAsk::PreviewWidth { text, size } => wire::PopupAsk::PreviewWidth { text, size },
        PopupAsk::Keys { labels, columns, room, min_width, height } => {
            wire::PopupAsk::Keys { labels, columns, room, min_width, height }
        }
        PopupAsk::Popup { labels, rows, width, height, size, selected } => {
            wire::PopupAsk::Popup { labels, rows, width, height, size, selected }
        }
        PopupAsk::MenuKeys { cells } => wire::PopupAsk::MenuKeys { cells: menu_cells(cells) },
        PopupAsk::Menu { cells, order, selected, disabled } => {
            wire::PopupAsk::Menu { cells: menu_cells(cells), order, selected, disabled }
        }
    };
    door(|p| wire::popup(&theme.0, &env, &measurer.0, ask, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_scene::built_in;

    #[test]
    fn a_refused_layout_answers_its_problems() {
        let t = SceneTheme::new(built_in::theme("pixel").unwrap().into(), false, HashMap::new(), HashMap::new(), None);
        let l = SceneLayout::new("<keyboard/>".into(), HashMap::new());
        let env = r#"{"width":1080.0,"height":720.0,"density":2.625}"#;
        assert_eq!(scene_build(t, l, env.into(), SceneMeasurer::new())[..2], [wire::FORMAT, 1]);
    }
}

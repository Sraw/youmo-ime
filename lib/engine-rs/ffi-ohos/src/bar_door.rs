//! [bar](crate::bar) through N-API.

use crate::bar::{self, BarRow, SceneBarLook};
use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::{FnArgs, Function, Utf16String};
use youmo_board::bar_layout::{Bar, WordWidths};
use youmo_board::bar_state::{BarState, Expand, ExpandButton, Face};
use youmo_board::expanded_layout::{self as expanded, Grid};

/// A text's width in px as ArkTS draws it, asked of the [word]th up to [end] with its label and comment (`line`; "…" after it
/// where it is cut) or alone; at -1, its label and comment alone, or "…".
type Ask<'a> = Function<'a, FnArgs<(u32, i32, bool)>, f64>;

struct Widths<'a> {
    units: &'a [&'a [u16]],
    ask: Ask<'a>,
}

impl Widths<'_> {
    fn of(&self, word: usize, end: Option<usize>, line: bool) -> f32 {
        self.ask.call((word as u32, end.map_or(-1, |e| e as i32), line).into()).unwrap_or(0.0) as f32
    }
}

impl WordWidths for Widths<'_> {
    fn line(&self, word: usize, cut: Option<usize>) -> f32 {
        self.of(word, Some(cut.unwrap_or(self.units[word].len())), true)
    }

    fn start(&self, word: usize, end: usize) -> f32 {
        self.of(word, Some(end), false)
    }

    fn aside(&self, word: usize) -> f32 {
        self.of(word, None, true)
    }

    fn ellipsis(&self) -> f32 {
        self.of(0, None, false)
    }
}

/// Lays out the bar in a theme's look, kept here: it is asked at every key.
#[napi]
pub struct BarLayout(SceneBarLook);

#[napi]
impl BarLayout {
    #[napi(constructor)]
    pub fn new(look: SceneBarLook) -> Self {
        BarLayout(look)
    }

    /// The list's first [words] on a bar [width] px wide, [total] and [lead] as the engine's reply has them;
    /// [handwriting]: with its button.
    #[napi(catch_unwind)]
    #[allow(clippy::too_many_arguments)]
    pub fn row(
        &self,
        width: i32,
        density: f64,
        predicting: bool,
        handwriting: bool,
        lead: i32,
        english: bool,
        words: Vec<Utf16String>,
        total: i32,
        ask: Ask,
    ) -> BarRow {
        let bar = bar::bar(width, density, &self.0, predicting, handwriting);
        let units: Vec<&[u16]> = words.iter().map(|w| &w[..]).collect();
        bar::row(&bar, &bar::list(&bar, &units, total, lead, english), &Widths { units: &units, ask })
    }
}

#[napi(object)]
pub struct GridPlace {
    pub left: i32,
    pub width: i32,
    pub row: u32,
    pub divided: bool,
}

/// The expanded page's cells, [ems] each word's width in its text size.
#[napi]
pub struct CandidateGrid(Grid);

#[napi]
impl CandidateGrid {
    #[napi(constructor, catch_unwind)]
    pub fn new(width: i32, landscape: bool, density: f64, look: SceneBarLook, ems: Vec<f64>) -> Self {
        let bar: Bar = bar::bar(width, density, &look, false, false);
        let ems: Vec<f32> = ems.into_iter().map(|e| e as f32).collect();
        CandidateGrid(Grid::of(&bar, width, expanded::columns(landscape), &ems))
    }

    /// From the [from]th cell on.
    #[napi]
    pub fn places(&self, from: u32) -> Vec<GridPlace> {
        let place = |c: &expanded::Cell| GridPlace {
            left: c.span.0,
            width: c.span.1 - c.span.0,
            row: c.row as u32,
            divided: c.divided,
        };
        self.0.cells.iter().skip(from as usize).map(place).collect()
    }

    /// Whether the page keys, up and down, do something in a view [height] px tall scrolled by [scrolled].
    #[napi]
    pub fn pages(&self, scrolled: i32, height: i32) -> Vec<bool> {
        let (up, down) = self.0.pages(scrolled, height);
        vec![up, down]
    }

    /// Where the page key scrolls to.
    #[napi]
    pub fn paged(&self, down: bool, scrolled: i32, height: i32) -> i32 {
        self.0.paged(down, scrolled, height)
    }
}

/// The expanded page's list in a page [page] px wide, its keys after it.
#[napi]
pub fn grid_width(page: i32) -> i32 {
    expanded::list_width(page)
}

/// Which face the bar has (`idle`, `candidate`, `title`) and what its ⌄ does (`opens`, `closes`, `hidden`).
#[napi]
#[derive(Default)]
pub struct BarFaces {
    bar: BarState,
    expand: ExpandButton,
}

#[napi]
impl BarFaces {
    #[napi(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    #[napi]
    pub fn typed(&mut self, preedit_empty: bool, candidates_empty: bool) {
        self.bar.preedit(preedit_empty);
        self.bar.candidates(candidates_empty);
    }

    /// A panel with a bar of its own opened, or it closed.
    #[napi]
    pub fn panel(&mut self, open: bool) {
        if open {
            self.bar.panel_opened();
        } else {
            self.bar.window_closed();
        }
    }

    #[napi]
    pub fn laid_out(&mut self, more: bool) {
        self.expand.updated(!more);
    }

    #[napi]
    pub fn expanded(&mut self, open: bool, more: bool) {
        if open {
            self.expand.attached();
        } else {
            self.expand.detached(!more);
        }
    }

    #[napi]
    pub fn face(&self) -> String {
        match self.bar.face() {
            Face::Idle => "idle",
            Face::Candidate => "candidate",
            Face::Title => "title",
        }
        .into()
    }

    #[napi]
    pub fn expand(&self) -> String {
        match self.expand.state() {
            Expand::Opens => "opens",
            Expand::Closes => "closes",
            Expand::Hidden => "hidden",
        }
        .into()
    }
}

/// Px: the keys' height, the bar's, the room over the keyboard.
#[napi(object)]
pub struct KeyboardRoom {
    pub keys: i32,
    pub bar: i32,
    pub above: i32,
}

#[napi(catch_unwind)]
pub fn keyboard_room(wide: i32, high: i32, below: i32, density: f64, look: Option<SceneBarLook>) -> KeyboardRoom {
    let (keys, bar, above) = bar::keyboard((wide, high), below, density, look.as_ref());
    KeyboardRoom { keys, bar, above }
}

#[napi]
pub fn notice_top(density: f64, above: i32, candidates: bool, code: bool) -> i32 {
    bar::notice_top(density, above, candidates, code)
}

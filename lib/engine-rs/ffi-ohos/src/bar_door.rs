//! [bar](crate::bar) through N-API.

use crate::bar::{self, BarRow, BarText, SceneBarLook};
use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::{FnArgs, Function, Utf16String};
use std::cell::RefCell;
use std::collections::HashMap;
use youmo_board::bar_layout::{Bar, WordWidths};
use youmo_board::bar_state::{BarState, Expand, ExpandButton, Face};
use youmo_board::expanded_layout::{self as expanded, Grid};

/// A text's width in px as ArkTS draws it, asked of the [word]th up to [end] with its label and comment (`line`; "…" after it
/// where it is cut) or alone; at -1, its label and comment alone, or "…".
type Ask<'a> = Function<'a, FnArgs<(u32, i32, bool)>, f64>;

struct Widths<'a> {
    units: &'a [&'a [u16]],
    ask: Ask<'a>,
    // each crossing into ArkTS measures anew, and the row's scale asks again for the lines its layout did
    asked: RefCell<HashMap<(u32, i32, bool), f32>>,
}

impl Widths<'_> {
    fn of(&self, word: usize, end: Option<usize>, line: bool) -> f32 {
        let key = (word as u32, end.map_or(-1, |e| e as i32), line);
        if let Some(&w) = self.asked.borrow().get(&key) {
            return w;
        }
        let w = self.ask.call(key.into()).unwrap_or(0.0) as f32;
        self.asked.borrow_mut().insert(key, w);
        w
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
pub struct BarLayout(SceneBarLook, BarText);

#[napi]
impl BarLayout {
    #[napi(constructor, catch_unwind)]
    pub fn new(look: SceneBarLook, text: Option<BarText>) -> Self {
        BarLayout(look, text.unwrap_or_default())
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
        pet_start: Option<i32>,
        pet_end: Option<i32>,
    ) -> BarRow {
        let mut bar = bar::bar(width, density, &self.0, &self.1, predicting, handwriting);
        // how far from its start and end a pet standing in it reaches (pet_door.rs)
        bar.pet = (pet_start.unwrap_or(0), pet_end.unwrap_or(0));
        let units: Vec<&[u16]> = words.iter().map(|w| &w[..]).collect();
        bar::row(
            &bar,
            &bar::list(&bar, &units, total, lead, english),
            &Widths { units: &units, ask, asked: RefCell::default() },
        )
    }
}

#[napi(object)]
pub struct GridPlace {
    pub left: i32,
    pub width: i32,
    pub row: u32,
    pub divided: bool,
}

/// The expanded page's cells.
#[napi]
pub struct CandidateGrid {
    bar: Bar,
    width: i32,
    columns: usize,
    grid: Grid,
}

#[napi]
impl CandidateGrid {
    #[napi(constructor, catch_unwind)]
    pub fn new(width: i32, landscape: bool, density: f64, look: SceneBarLook, text: Option<BarText>) -> Self {
        let bar: Bar = bar::bar(width, density, &look, &text.unwrap_or_default(), false, false);
        let columns = expanded::columns(landscape);
        let grid = Grid::of(&bar, width, columns, &[]);
        CandidateGrid { bar, width, columns, grid }
    }

    /// The words from the [from]th on, the first of a row, laid out and answered: [ems] each one's width in its text size.
    #[napi(catch_unwind)]
    pub fn go_on(&mut self, from: u32, ems: Vec<f64>) -> Vec<GridPlace> {
        let ems: Vec<f32> = ems.into_iter().map(|e| e as f32).collect();
        self.grid.go_on(from as usize, Grid::of(&self.bar, self.width, self.columns, &ems));
        let place = |c: &expanded::Cell| GridPlace {
            left: c.span.0,
            width: c.span.1 - c.span.0,
            row: c.row as u32,
            divided: c.divided,
        };
        self.grid.cells.iter().skip(from as usize).map(place).collect()
    }

    /// Whether the page keys, up and down, do something in a view [height] px tall scrolled by [scrolled].
    #[napi(catch_unwind)]
    pub fn pages(&self, scrolled: i32, height: i32) -> Vec<bool> {
        let (up, down) = self.grid.pages(scrolled, height);
        vec![up, down]
    }

    /// Where the page key scrolls to.
    #[napi(catch_unwind)]
    pub fn paged(&self, down: bool, scrolled: i32, height: i32) -> i32 {
        self.grid.paged(down, scrolled, height)
    }
}

/// The expanded page's list in a page [page] px wide, its keys after it.
#[napi(catch_unwind)]
pub fn grid_width(page: i32) -> i32 {
    expanded::list_width(page)
}

/// The px of a bar button's icon drawn [dp] vp at 100%: [percent] of it, no more than a slot [cell] px wide in a row [row]
/// px high holds.
#[napi(catch_unwind)]
pub fn bar_icon_side(dp: f64, percent: f64, cell: i32, row: i32, density: f64) -> i32 {
    youmo_scene::engine::bar_look::icon_side(dp, percent, cell, row, density)
}

/// The expanded page's bar under the list and keys, the list's rows [row] px high.
#[napi(catch_unwind)]
pub fn filter_bar_height(row: i32) -> i32 {
    expanded::filter_bar_height(row)
}

/// What that bar filters [im]'s candidates by: 0 none (no bar), 1 strokes, 2 tones and strokes, 3 lone characters alone.
#[napi(catch_unwind)]
pub fn filter_bar(im: String) -> i32 {
    expanded::FilterBar::of(&im).code()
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
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        Self::default()
    }

    #[napi(catch_unwind)]
    pub fn typed(&mut self, preedit_empty: bool, candidates_empty: bool) {
        self.bar.preedit(preedit_empty);
        self.bar.candidates(candidates_empty);
    }

    /// A panel with a bar of its own opened, or it closed.
    #[napi(catch_unwind)]
    pub fn panel(&mut self, open: bool) {
        if open {
            self.bar.panel_opened();
        } else {
            self.bar.window_closed();
        }
    }

    #[napi(catch_unwind)]
    pub fn laid_out(&mut self, more: bool) {
        self.expand.updated(!more);
    }

    #[napi(catch_unwind)]
    pub fn expanded(&mut self, open: bool, more: bool) {
        if open {
            self.expand.attached();
        } else {
            self.expand.detached(!more);
        }
    }

    #[napi(catch_unwind)]
    pub fn face(&self) -> String {
        match self.bar.face() {
            Face::Idle => "idle",
            Face::Candidate => "candidate",
            Face::Title => "title",
        }
        .into()
    }

    #[napi(catch_unwind)]
    pub fn expand(&self) -> String {
        match self.expand.state() {
            Expand::Opens => "opens",
            Expand::Closes => "closes",
            Expand::Hidden => "hidden",
        }
        .into()
    }
}

/// Px: the keys' height, the bar's, the room over the keyboard, each side's padding, the bottom's; [compact]: 紧凑.
#[napi(object)]
pub struct KeyboardRoom {
    pub keys: i32,
    pub bar: i32,
    pub above: i32,
    pub side: i32,
    pub bottom: i32,
    pub compact: bool,
    /// The code row's in the keyboard, px: the bottom of [above].
    pub code: i32,
}

/// [sizes]: 大小与样式's as read, none for their defaults; [handle]: the docked drag handle's px.
#[napi(catch_unwind)]
pub fn keyboard_room(
    wide: i32,
    high: i32,
    below: i32,
    density: f64,
    look: Option<SceneBarLook>,
    sizes: Option<bar::SizeSettings>,
    handle: Option<i32>,
) -> KeyboardRoom {
    let r = bar::sized((wide, high), below, density, look.as_ref(), &sizes.unwrap_or_default(), handle.unwrap_or(0));
    KeyboardRoom {
        keys: r.keys,
        bar: r.bar,
        above: r.above,
        side: r.side,
        bottom: r.bottom,
        compact: r.compact,
        code: r.code,
    }
}

/// The env's `keyStyle` (JSON) for 按键边框, 按键左右间距, 按键上下间距 and 按键圆角 as stored; none when all follow the theme.
#[napi(catch_unwind)]
pub fn key_style(border: String, across: String, up_down: String, radius: String) -> Option<String> {
    youmo_scene::engine::key_style_choice::over(&border, &across, &up_down, &radius)
        .map(|k| youmo_scene::engine::key_style_choice::json(&k))
}

/// `wire::window_scenes`, [key_style] as keyStyle gives it: what the bar's look is asked with.
#[napi(catch_unwind)]
pub fn window_scenes(landscape: bool, compact: bool, key_style: Option<String>) -> Vec<String> {
    youmo_scene::wire::window_scenes(landscape, compact, key_style.as_deref())
}

/// Px of the window: where a notice ends, how many lines its words may take, and its least height.
#[napi(object)]
pub struct NoticeRoom {
    pub bottom: i32,
    pub lines: i32,
    pub least: i32,
}

/// `line`: px of a line of the notice's words as drawn; `code_dp`: the code strip's height, 0 with none.
#[napi(catch_unwind)]
pub fn notice_room(density: f64, above: i32, code_dp: i32, line: f64) -> NoticeRoom {
    let r = bar::notice_room(density, above, code_dp, line);
    NoticeRoom { bottom: r.bottom, lines: r.lines, least: r.least }
}

/// `notice`: left, top, right, bottom; anything else, no label.
#[napi(catch_unwind)]
pub fn label_top(density: f64, above: i32, width: i32, notice: Vec<i32>) -> Option<i32> {
    let [left, top, right, bottom] = notice[..] else { return None };
    bar::label_top(density, above, width, &youmo_board::notice_place::Frame { left, top, right, bottom })
}

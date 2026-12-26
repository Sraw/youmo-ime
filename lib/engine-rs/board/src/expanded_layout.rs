// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The page of candidates behind ⌄: its cells, and where its two page keys go (the app's `SpanHelper`,
//! `ExpandedCandidateLayout` and `GridExpandedCandidateWindow`).

use crate::bar_layout::{Bar, Span};
use youmo_engine::runtime::im;

/// A column's, of the text's size: about three letters or one Chinese character.
const EMS_PER_COLUMN: f64 = 1.5;
/// The keys beside the list, of the page's width.
const KEYS_SHARE: f32 = 0.15;

/// More across where the window is 横屏.
pub fn columns(landscape: bool) -> usize {
    if landscape { 8 } else { 6 }
}

/// The list's width, the keys' column (`expanded-side`) after it.
pub fn list_width(page: i32) -> i32 {
    page - (page as f32 * KEYS_SHARE + 0.5) as i32
}

/// The bar under the list and the keys (`expanded-bottom`), of a row's height: lower, it is a row of small keys.
const FILTER_BAR_SHARE: f32 = 0.8;

/// The bar under the list and the keys, the list's rows [row] high: the list is the rest of the page.
pub fn filter_bar_height(row: i32) -> i32 {
    (row as f32 * FILTER_BAR_SHARE + 0.5) as i32
}

/// What the bar under the list filters the candidates by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterBar {
    /// No bar: English's words have neither strokes nor tones to filter by.
    None = 0,
    /// Lone characters, and strokes or tones, the key between them choosing.
    Kinds = 2,
    /// Lone characters and tones: 笔画, whose typed strokes already filter as the bar's would.
    Tones = 3,
}

impl FilterBar {
    pub fn of(im: &str) -> FilterBar {
        if im::filters_by_strokes(im) {
            FilterBar::Kinds
        } else if im::filters_candidates(im) {
            FilterBar::Tones
        } else {
            FilterBar::None
        }
    }

    /// As the platforms pass it: 0 none, 2 strokes or tones, 3 tones alone (1 was strokes alone).
    pub fn code(self) -> i32 {
        self as i32
    }

    /// [code] as the platforms pass it back.
    pub fn of_code(code: i32) -> FilterBar {
        match code {
            2 => FilterBar::Kinds,
            3 => FilterBar::Tones,
            _ => FilterBar::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub span: Span,
    pub row: usize,
    /// A line after it: not at its row's end.
    pub divided: bool,
}

/// The cells one after another, in columns; `at` and `row`: where the next goes.
#[derive(Clone, Copy, Debug)]
pub struct Spans {
    pub columns: usize,
    pub at: usize,
    pub row: usize,
}

impl Spans {
    /// How many columns the next word takes: to the row's end where the one `after` it does not fit beside it.
    pub fn next(&mut self, ems: f32, after: Option<f32>) -> usize {
        let least = |ems: f32| ((f64::from(ems) / EMS_PER_COLUMN).ceil() as usize).clamp(1, self.columns);
        let mut size = least(ems);
        if after.is_some_and(|a| self.at + size + least(a) > self.columns) {
            size = self.columns - self.at;
        }
        self.at += size;
        if self.at == self.columns {
            (self.at, self.row) = (0, self.row + 1);
        }
        size
    }
}

/// Every cell as tall as the bar.
#[derive(Clone, Debug)]
pub struct Grid {
    pub cells: Vec<Cell>,
    pub row_height: i32,
}

impl Grid {
    /// `width` the list's, `ems` each word's line of the candidates at their default size, in its em
    /// (`GridPagingCandidateViewAdapter.measureWidth`). A cell the next does not fit beside is widened to the row's end.
    pub fn of(bar: &Bar, width: i32, columns: usize, ems: &[f32]) -> Grid {
        let edges = edges(width, columns);
        let mut spans = Spans { columns, at: 0, row: 0 };
        let cells = (0..ems.len()).map(|i| {
            let (from, row) = (spans.at, spans.row);
            let end = from + spans.next(ems[i], ems.get(i + 1).copied());
            let divided = end < columns;
            let right = edges[end] - if divided { bar.divider() } else { 0 };
            Cell { span: (edges[from], right), row, divided }
        });
        Grid { cells: cells.collect(), row_height: bar.height() }
    }

    /// The words from the `from`th on laid out anew as `rest`, whose first begins a row: those before stay as they are.
    pub fn go_on(&mut self, from: usize, rest: Grid) {
        let row = self.cells.get(from).map_or(0, |c| c.row);
        self.cells.truncate(from);
        self.cells.extend(rest.cells.into_iter().map(|c| Cell { row: row + c.row, ..c }));
    }

    pub fn height(&self) -> i32 {
        self.cells.last().map_or(0, |c| (c.row as i32 + 1) * self.row_height)
    }

    /// The first and last cell whole in a view `height` tall scrolled down by `scrolled`.
    pub fn whole(&self, scrolled: i32, height: i32) -> Option<(usize, usize)> {
        let in_view = |c: &Cell| {
            let top = c.row as i32 * self.row_height - scrolled;
            top >= 0 && top + self.row_height <= height
        };
        Some((self.cells.iter().position(in_view)?, self.cells.iter().rposition(in_view)?))
    }

    /// Which page keys do something, up and down: with neither, faded and taking no touch.
    pub fn pages(&self, scrolled: i32, height: i32) -> (bool, bool) {
        self.whole(scrolled, height)
            .map_or((false, !self.cells.is_empty()), |(first, last)| (first > 0, last + 1 < self.cells.len()))
    }

    /// How far down the page key `down` (or up) scrolls: the row after the last whole one to the top, the one before the
    /// first to the bottom.
    pub fn paged(&self, down: bool, scrolled: i32, height: i32) -> i32 {
        let Some((first, last)) = self.whole(scrolled, height) else { return scrolled };
        let to = if down {
            self.cells[(last + 1).min(self.cells.len() - 1)].row as i32 * self.row_height
        } else {
            (self.cells[first.saturating_sub(1)].row as i32 + 1) * self.row_height - height
        };
        to.clamp(0, (self.height() - height).max(0))
    }
}

/// The columns' edges, the px left over spread among them (as `GridLayoutManager.calculateItemBorders`).
fn edges(width: i32, columns: usize) -> Vec<i32> {
    let n = columns as i32;
    let (each, over) = (width / n, width % n);
    let mut edges = vec![0];
    let (mut at, mut more) = (0, 0);
    for _ in 0..n {
        at += each;
        more += over;
        if more > 0 && n - more < over {
            at += 1;
            more -= n;
        }
        edges.push(at);
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_engine::reading::ReadingStyle;

    const BAR: Bar = Bar {
        width: 600,
        density: 1.0,
        text_sp: 20,
        reading: ReadingStyle::Off,
        height_percent: 100.0,
        padding: None,
        gap_dp: 0.0,
        predicting: false,
        handwriting: false,
        pet: (0, 0),
        most: 0,
    };

    #[test]
    fn words_added_from_the_last_row_on_lie_as_all_laid_out_at_once() {
        let ems: Vec<f32> = (0..200).map(|i| [1.0, 2.0, 4.5, 1.0, 7.0, 3.0, 1.0][i * i % 7]).collect();
        let mut grid = Grid::of(&BAR, 600, 6, &[]);
        let mut shown = 0;
        while shown < ems.len() {
            shown = (shown + 23).min(ems.len());
            let from = grid.cells.last().map_or(0, |l| grid.cells.iter().position(|c| c.row == l.row).unwrap());
            grid.go_on(from, Grid::of(&BAR, 600, 6, &ems[from..shown]));
            assert_eq!(grid.cells, Grid::of(&BAR, 600, 6, &ems[..shown]).cells);
        }
    }

    // 10 rows of 2 in a view 3.5 rows tall: a page is the rows whole in view
    #[test]
    fn a_page_key_goes_on_from_the_cells_whole_in_view() {
        let grid = Grid::of(&BAR, 600, 6, &[4.5; 20]);
        assert_eq!((grid.row_height, grid.height()), (40, 400));
        assert_eq!(grid.pages(0, 140), (false, true));
        let down = |at| grid.paged(true, at, 140);
        assert_eq!([down(0), down(120), down(240), down(260)], [120, 240, 260, 260]);
        assert_eq!(grid.pages(260, 140), (true, false));
        let up = |at| grid.paged(false, at, 140);
        // row 7 is the first whole at 260: row 6 to the bottom
        assert_eq!([up(260), up(140), up(20), up(0)], [140, 20, 0, 0]);
        let none = Grid::of(&BAR, 600, 6, &[]);
        assert_eq!((none.height(), none.pages(0, 140), none.paged(true, 0, 140)), (0, (false, false), 0));
    }

    #[test]
    fn the_bar_filters_by_tones_where_pinyin_is_typed_by_strokes_elsewhere_and_not_in_english() {
        assert_eq!(
            [im::PINYIN, im::T9, im::SHUANGPIN, im::WUBI, im::STROKE, im::ENGLISH, ""].map(FilterBar::of),
            [
                FilterBar::Kinds,
                FilterBar::Kinds,
                FilterBar::Kinds,
                FilterBar::Kinds,
                FilterBar::Tones,
                FilterBar::None,
                FilterBar::None
            ]
        );
        let all = [FilterBar::None, FilterBar::Kinds, FilterBar::Tones];
        assert_eq!(all.map(FilterBar::code), [0, 2, 3]);
        assert_eq!(filter_bar_height(45), 36);
    }
}

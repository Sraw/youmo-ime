// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A theme's own layouts in place of the app's (Kotlin `ThemePackLayouts`, `SceneLayouts.of`), for the shells that keep a
//! theme as a directory; and the boards a shell draws on one canvas with their panel, which Android lays out in views.
//! 主题只管外观: what a key does held or swiped is the app's.

use crate::expanded_layout::filter_bar_height;
use std::fs;
use std::path::Path;
use youmo_scene::kt::OMap;
use youmo_scene::layout::model::{
    Cell, Condition, DEFAULT_SHOW, Direction, Face, Fragment, Gap, KeyAttrs, Layout, Part, Row, RowSplit, Slot, Width,
};
use youmo_scene::layout::pack_layouts::{self, MAX_BYTES};
use youmo_scene::wire::LayoutText;

/// The shells' names of the boards a theme may bring, by the layout's id; any other name is the id itself.
const NAMED: [(&str, &str); 4] =
    [("Luan17", "luan17"), ("Stroke", "stroke"), ("ZhuyinNine", "zhuyin-nine"), ("ZhuyinFull", "zhuyin")];
const SIDE: &str = "expanded-side";
const BAR: &str = "expanded-bottom";

type Read = (Layout, OMap<String, Fragment>);

/// The layouts in a theme's directory that stand for the app's, by id.
#[derive(Default)]
pub struct ThemeBoards(OMap<String, String>);

impl ThemeBoards {
    /// Of the theme in [dir]; none where it brings none.
    pub fn of(dir: &Path) -> ThemeBoards {
        let mut own: OMap<String, String> = Vec::new();
        for f in fs::read_dir(dir.join("layouts")).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_suffix(".xml").filter(|id| pack_layouts::replaces(id)) else { continue };
            if f.metadata().is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES as u64)
                && let Ok(text) = fs::read_to_string(f.path())
            {
                own.push((id.to_string(), text));
            }
        }
        ThemeBoards(pack_layouts::readable(&own, |_| true))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn board(&self, id: &str) -> Option<Read> {
        pack_layouts::own_board(id, &self.0).map(|b| (b.layout, b.fragments))
    }

    /// What a shell draws as its board [name] in this theme; none where the app's own is drawn.
    pub fn layout(&self, name: &str) -> Option<LayoutText> {
        self.read(name).map(|(layout, fragments)| LayoutText::read(layout, fragments))
    }

    fn read(&self, name: &str) -> Option<Read> {
        if self.is_empty() {
            return None;
        }
        let (side, bar) = (|| self.board(SIDE), || self.board(BAR));
        Some(match Panel::of(name) {
            Some(Panel::Over { id, share }) => over(self.board(id)?, share),
            Some(Panel::Expanded { backspace_top, bar: false }) => expanded(side()?, None, backspace_top),
            Some(Panel::Expanded { backspace_top, bar: true }) => {
                let (own_side, own_bar) = (side(), bar());
                if own_side.is_none() && own_bar.is_none() {
                    return None;
                }
                expanded(own_side.or_else(|| app(SIDE))?, own_bar.or_else(|| app(BAR)), backspace_top)
            }
            None => self.board(NAMED.iter().find(|(n, _)| *n == name).map_or(name, |(_, id)| id))?,
        })
    }
}

/// The app's own board [name] with its panel's place; none for one with no panel.
pub fn panel(name: &str) -> Option<LayoutText> {
    app_panel(name).map(|(layout, fragments)| LayoutText::read(layout, fragments))
}

fn app_panel(name: &str) -> Option<Read> {
    Some(match Panel::of(name)? {
        Panel::Over { id, share } => over(app(id)?, share),
        Panel::Expanded { backspace_top, bar } => expanded(app(SIDE)?, bar.then(|| app(BAR)).flatten(), backspace_top),
    })
}

fn app(id: &str) -> Option<Read> {
    pack_layouts::app_board(id).map(|b| (b.layout, b.fragments))
}

#[derive(Clone, Copy)]
enum Panel {
    /// Over the board's own keys, [share] times as high as they are together.
    Over { id: &'static str, share: f64 },
    /// 展开候选's page: the candidates' place, the keys right of it, ⌫ first where the board under it has it so, and the
    /// filters' [bar] below.
    Expanded { backspace_top: bool, bar: bool },
}

impl Panel {
    fn of(name: &str) -> Option<Panel> {
        Some(match name {
            "Emoji" => Panel::Over { id: "emoji", share: 3.0 },
            "Emoticon" => Panel::Over { id: "emoticon", share: 3.0 },
            "EmojiSearch" => Panel::Over { id: "emoji-search", share: 1.0 / 3.0 },
            "Expanded" => Panel::Expanded { backspace_top: false, bar: true },
            "ExpandedTop" => Panel::Expanded { backspace_top: true, bar: true },
            "ExpandedPlain" => Panel::Expanded { backspace_top: false, bar: false },
            "ExpandedTopPlain" => Panel::Expanded { backspace_top: true, bar: false },
            _ => return None,
        })
    }
}

fn place(width: Width, rows: i32) -> Cell {
    Cell::Slot(Slot {
        id: Some("grid".into()),
        kind: "symbol-grid".into(),
        width,
        rows,
        face: Face::Default,
        look: None,
        classes: Vec::new(),
        condition: None,
        line: 0,
        list: None,
        direction: Direction::Vertical,
        show: DEFAULT_SHOW,
    })
}

fn row(height: f64, cells: Vec<Cell>) -> Row {
    Row {
        id: None,
        indent: 0.0,
        end_indent: 0.0,
        height,
        condition: None,
        split: RowSplit::Scale,
        defaults: KeyAttrs::default(),
        cells,
        line: 0,
    }
}

// its fragments' rows among its own, what it says of every key on each row
fn rows((layout, fragments): &Read) -> Vec<Row> {
    pack_layouts::convert_rows(&layout.parts, fragments)
        .into_iter()
        .filter_map(|p| match p {
            Part::Row(r) => Some(Row { defaults: r.defaults.over(&layout.defaults), ..r }),
            Part::Include(_) => None,
        })
        .collect()
}

fn high(rows: &[Row]) -> f64 {
    rows.iter().map(|r| r.height).sum()
}

fn over(board: Read, share: f64) -> Read {
    let grid = row(high(&rows(&board)) * share, vec![place(Width::Fill, 1)]);
    let (mut layout, fragments) = board;
    layout.parts.insert(0, Part::Row(grid));
    (layout, fragments)
}

// ExpandedCandidateLayout's keys: 15 of 100 across
const ACROSS: f64 = 20.0;
const LIST: f64 = 17.0;

fn expanded(side: Read, bar: Option<Read>, backspace_top: bool) -> Read {
    let mut keys: Vec<Row> = rows(&side).into_iter().filter_map(|r| shown(r, backspace_top)).collect();
    let share = (ACROSS - LIST) / side.0.columns;
    keys.iter_mut().for_each(|r| scale(r, share));
    let count = keys.len();
    if let Some(first) = keys.first_mut() {
        first.cells.insert(0, place(Width::Units(LIST), count as i32));
    }
    if let Some(bar) = bar {
        let mut low = rows(&bar);
        let row = high(&keys) / count.max(1) as f64;
        let tall = row * f64::from(filter_bar_height(1000)) / 1000.0 / high(&low);
        for r in &mut low {
            scale(r, ACROSS / bar.0.columns);
            r.height *= tall;
        }
        keys.extend(low);
    }
    let parts = keys.into_iter().map(Part::Row).collect();
    let layout = Layout { columns: ACROSS, defaults: KeyAttrs::default(), parts, ..side.0 };
    (layout, Vec::new())
}

// a row the board under it decides on, decided; one of another condition as it is
fn shown(r: Row, backspace_top: bool) -> Option<Row> {
    let decided = |c: &Condition| c.any_of.iter().flatten().all(|t| t.name == "backspace-top");
    match &r.condition {
        Some(c) if decided(c) => {
            let holds = c.any_of.iter().any(|g| g.iter().all(|t| t.negated != backspace_top));
            holds.then_some(Row { condition: None, ..r })
        }
        _ => Some(r),
    }
}

// its widths times [by]; what stands before its keys a gap, for the list to come before it
fn scale(r: &mut Row, by: f64) {
    let scaled = |w: Width| match w {
        Width::Units(u) => Width::Units(u * by),
        Width::Fill => Width::Fill,
    };
    r.defaults.width = Some(scaled(r.defaults.width.unwrap_or(Width::Units(1.0))));
    for c in &mut r.cells {
        match c {
            Cell::Key(k) => {
                k.attrs.width = k.attrs.width.map(scaled);
                k.variants.iter_mut().for_each(|v| v.attrs.width = v.attrs.width.map(scaled));
            }
            Cell::Gap(g) => g.width = scaled(g.width),
            Cell::Slot(s) => s.width = scaled(s.width),
        }
    }
    if r.indent != 0.0 {
        let width = Width::Units(r.indent * by);
        r.cells.insert(0, Cell::Gap(Gap { id: None, width, condition: None, line: r.line }));
        r.indent = 0.0;
    }
    r.end_indent *= by;
}

#[cfg(test)]
mod tests;

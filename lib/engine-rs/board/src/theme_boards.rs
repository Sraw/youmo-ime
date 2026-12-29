// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A theme's own layouts in place of the app's (Kotlin `ThemePackLayouts`, `SceneLayouts.of`), for the shells that keep a
//! theme as a directory; and the boards a shell draws on one canvas with their panel, which Android lays out in views.
//! 主题只管外观: what a key does held or swiped is the app's.

use crate::expanded_layout::filter_bar_height;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use youmo_scene::kt::OMap;
use youmo_scene::layout::model::{
    Cell, Condition, DEFAULT_SHOW, Direction, Face, Facts, Fragment, Gap, KeyAttrs, Layout, Part, Row, RowSplit, Slot,
    Term, Width,
};
use youmo_scene::layout::pack_layouts::{self, FRAGMENTS, MAX_BOARD_BYTES, both};
use youmo_scene::wire::LayoutText;

/// The shells' names of the boards a theme may bring, by the layout's id; any other name is the id itself.
const NAMED: [(&str, &str); 5] = [
    ("Luan17", "luan17"),
    ("Stroke", "stroke"),
    ("ZhuyinNine", "zhuyin-nine"),
    ("ZhuyinFull", "zhuyin"),
    ("NumberRow", "number-row"),
];
const SIDE: &str = "expanded-side";
const BAR: &str = "expanded-bottom";

type Read = (Layout, OMap<String, Fragment>);

/// The layouts in a theme's directory that stand for the app's: each file read as its board is asked for.
pub struct ThemeBoards(PathBuf);

impl ThemeBoards {
    /// Of the theme in [dir], where it brings any.
    pub fn of(dir: &Path) -> ThemeBoards {
        ThemeBoards(dir.join("layouts"))
    }

    // one too large is cut just past the most (a BOM not counted), for `own_board` to refuse
    fn text(&self, id: &str) -> Option<(String, String)> {
        let mut read = Vec::new();
        let file = fs::File::open(self.0.join(format!("{id}.xml"))).ok()?;
        file.take(MAX_BOARD_BYTES as u64 + 4).read_to_end(&mut read).ok()?;
        let whole = read.len() <= MAX_BOARD_BYTES;
        let text = String::from_utf8(read);
        let text =
            if whole { text.ok()? } else { text.unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into()) };
        Some((id.to_string(), text))
    }

    fn board(&self, id: &str) -> Option<Read> {
        if !pack_layouts::replaces(id) {
            return None;
        }
        let own: OMap<String, String> =
            [self.text(id)?].into_iter().chain(FRAGMENTS.iter().filter_map(|f| self.text(f))).collect();
        pack_layouts::own_board(id, &pack_layouts::readable(&own, |_| true)).map(|b| (b.layout, b.fragments))
    }

    /// What a shell draws as its board [name] in this theme; none where the app's own is drawn.
    pub fn layout(&self, name: &str) -> Option<LayoutText> {
        self.read(name).map(|(layout, fragments)| LayoutText::read(layout, fragments))
    }

    fn read(&self, name: &str) -> Option<Read> {
        let (side, bar) = (|| self.board(SIDE), || self.board(BAR));
        Some(match Panel::of(name) {
            Some(Panel::Over { id, share }) => over(self.board(id)?, share),
            Some(Panel::Expanded { backspace_top, bar: false }) => expanded(side()?, None, backspace_top)?,
            Some(Panel::Expanded { backspace_top, bar: true }) => {
                let (own_side, own_bar) = (side(), bar());
                if own_side.is_none() && own_bar.is_none() {
                    return None;
                }
                let bar = || own_bar.clone().or_else(|| app(BAR));
                // a side that asks too much leaves the theme its bar
                let with_side = own_side.and_then(|side| expanded(side, bar(), backspace_top));
                with_side.or_else(|| own_bar.as_ref().and_then(|_| expanded(app(SIDE)?, bar(), backspace_top)))?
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
        Panel::Expanded { backspace_top, bar } => expanded(app(SIDE)?, bar.then(|| app(BAR)).flatten(), backspace_top)?,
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

// what a side's rows may ask beside `backspace-top`: a page is made of each way they hold
const MOST_ASKED: usize = 2;

// The list's place is Android's view beside the keys, whichever rows show: a page of its own rows for each way the side's
// `when=`s hold. None where they ask too much.
fn expanded(side: Read, bar: Option<Read>, backspace_top: bool) -> Option<Read> {
    let (keys, low) = (rows(&side), bar.as_ref().map(|b| (rows(b), b.0.columns)));
    let mut asked: Vec<Term> = Vec::new();
    for t in keys.iter().filter_map(|r| r.condition.as_ref()).flat_map(|c| c.any_of.iter().flatten()) {
        let t = Term { negated: false, ..t.clone() };
        if t.name != BACKSPACE_TOP && !asked.contains(&t) {
            asked.push(t);
        }
    }
    if asked.len() > MOST_ASKED {
        return None;
    }
    let pages = (0..1usize << asked.len()).flat_map(|n| {
        let terms: Vec<Term> =
            asked.iter().enumerate().map(|(i, t)| Term { negated: n >> i & 1 == 0, ..t.clone() }).collect();
        let case = Case { terms: &terms, backspace_top };
        let shown = |r: &&Row| r.condition.as_ref().is_none_or(|c| c.holds(&case));
        let shown = keys.iter().filter(shown).map(|r| Row { condition: None, ..r.clone() }).collect();
        let when = (!terms.is_empty()).then(|| Condition { any_of: vec![terms.clone()] });
        let page = page(shown, side.0.columns, low.clone());
        page.into_iter().map(move |r| Row { condition: both(when.as_ref(), r.condition.as_ref()), ..r })
    });
    let parts = pages.map(Part::Row).collect();
    let whole = Layout { columns: ACROSS, defaults: KeyAttrs::default(), parts, ..side.0.clone() };
    pack_layouts::cost(&whole, &Vec::new()).map(|_| (whole, Vec::new()))
}

const BACKSPACE_TOP: &str = "backspace-top";

struct Case<'a> {
    terms: &'a [Term],
    backspace_top: bool,
}

impl Facts for Case<'_> {
    fn has(&self, name: &str, values: Option<&[String]>) -> bool {
        name == BACKSPACE_TOP && self.backspace_top
            || self.terms.iter().any(|t| !t.negated && t.name == name && t.values.as_deref() == values)
    }
}

// [keys], of a side [columns] wide, right of the list, and the bar's rows under both
fn page(mut keys: Vec<Row>, columns: f64, bar: Option<(Vec<Row>, f64)>) -> Vec<Row> {
    let count = keys.len();
    // no list either: such a page is no scene, and the app's stands for it
    if count == 0 {
        return keys;
    }
    let share = (ACROSS - LIST) / columns;
    keys.iter_mut().for_each(|r| scale(r, share));
    keys[0].cells.insert(0, place(Width::Units(LIST), count as i32));
    if let Some((mut low, columns)) = bar {
        let row = high(&keys) / count as f64;
        let tall = row * f64::from(filter_bar_height(1000)) / 1000.0 / high(&low);
        for r in &mut low {
            scale(r, ACROSS / columns);
            r.height *= tall;
        }
        keys.extend(low);
    }
    keys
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

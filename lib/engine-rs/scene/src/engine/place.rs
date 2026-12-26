//! Kotlin `Place` and `Placed`: expanded rows laid out in a board's box, a pixel apart.
use super::env::Env;
use super::expand::{ExpandedRow, Item};
use crate::layout::model::{OnSplit, RowSplit, Width};
use crate::parsed::{Parsed, Problems};
use crate::rules::split_keyboard::{self, Sizes};
use crate::scene_text::n;
use crate::shape::{Rect, kmax, kmin};

#[derive(Clone, Debug)]
pub struct Placed {
    pub item: Item,
    pub copy: i32,
    pub cell: Rect,
    pub hit: Option<Rect>,
    pub head: Rect,
}

const EPSILON: f64 = 1e-9;
const ODD_HALVES: usize = 9;

struct Kept {
    left: f64,
    right: f64,
    last: usize,
    at: f64,
    to: f64,
}

/// How the warning of a row squeezed into the board's columns starts.
pub const WIDE: &str = "the row is ";

struct Laid {
    items: Vec<(Item, i32, Width)>,
    indent: f64,
    end_indent: f64,
}

fn pixel(v: f64) -> f64 {
    (v + 0.5).floor()
}

pub fn rows(
    rows: &[ExpandedRow],
    columns: f64,
    on_split: OnSplit,
    env: &Env,
    board: Option<Rect>,
    warnings: &mut Problems,
    snap: bool,
) -> Parsed<Vec<Placed>> {
    let board = board.unwrap_or(Rect::new(0.0, 0.0, env.width, env.height));
    let row_edge = |v: f64| if snap { pixel(v) } else { v };
    let side = |x: f64| {
        if !snap || (x - board.left).abs() < EPSILON || (x - board.right).abs() < EPSILON { x } else { pixel(x) }
    };
    let mut p = Problems::new();
    let unit = board.width() / columns;
    let sizes =
        (env.split && on_split == OnSplit::Split).then(|| Sizes::new((board.width() / env.density + EPSILON) as i32));
    let bottoms = bottoms(rows, &board, &row_edge);
    let mut out = Vec::new();
    let mut kept: Vec<Kept> = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        let top = if r == 0 { board.top } else { bottoms[r - 1] };
        kept.retain(|k| k.last >= r);
        let mut spans: Vec<&Kept> = kept.iter().collect();
        spans.sort_by(|a, b| a.at.total_cmp(&b.at));
        let from = past(&spans, board.left);
        let room = (board.width() - taken(&spans)) / unit;
        let mut laid = match &sizes {
            None => Laid {
                items: row.items.iter().map(|it| (it.clone(), 0, it.width())).collect(),
                indent: row.indent,
                end_indent: row.end_indent,
            },
            Some(s) => split(row, s, columns, warnings),
        };
        let mut fixed = fixed_of(&laid);
        let over = fixed > room + EPSILON;
        if over {
            let wide = format!("{WIDE}{} units wide here, over the {} it has", n(fixed), n(room));
            if room > EPSILON {
                warnings.add(row.line, wide);
                squeeze(&mut laid, fixed, room);
                fixed = fixed_of(&laid);
            } else {
                p.add(row.line, wide);
            }
        }
        let widths = &laid.items;
        let fills = widths.iter().filter(|w| w.2 == Width::Fill).count();
        let fill_units = if fills > 0 { kmax(0.0, room - fixed) / fills as f64 } else { 0.0 };
        let used = fixed + fill_units * fills as f64;
        let mut x = from + ((room - used) / 2.0 + laid.indent) * unit;
        let mut starts = vec![false; widths.len()];
        let mut new_kept = Vec::new();
        let mut cells = Vec::new();
        for (i, (item, copy, width)) in widths.iter().enumerate() {
            let w = (if let Width::Units(u) = width { *u } else { fill_units }) * unit;
            let at = past(&spans, x);
            starts[i] = i == 0 || at > x + EPSILON;
            x = at;
            if room > EPSILON && reaches(&spans, x, w) {
                p.add(row.line, "an item reaches into the room an item across rows above takes");
            }
            let nr = item.rows();
            if nr > 1 && !matches!(width, Width::Units(_)) {
                p.add(row.line, "an item across rows needs a width in units, not fill");
            }
            let cell = Rect::new(side(x), top, side(x + w), span(nr, r, &bottoms, row.line, &mut p));
            if nr > 1 {
                new_kept.push(keep(
                    &cell,
                    (r + nr as usize - 1).min(rows.len() - 1),
                    x,
                    w,
                    i,
                    widths.len() - 1,
                    &board,
                ));
            }
            x += w;
            cells.push((item.clone(), *copy, cell));
        }
        let last = cells.len().saturating_sub(1);
        for (i, (item, copy, cell)) in cells.into_iter().enumerate() {
            let hit = matches!(item, Item::Key(_))
                .then(|| hit_box(&cell, starts[i], i == last || starts[i + 1], &spans, &board));
            let head = if item.rows() > 1 { Rect::new(cell.left, cell.top, cell.right, bottoms[r]) } else { cell };
            out.push(Placed { item, copy, cell, hit, head });
        }
        kept.extend(new_kept);
    }
    p.result(|| out.clone())
}

fn fixed_of(laid: &Laid) -> f64 {
    let mut fixed = 0.0;
    for w in &laid.items {
        fixed += if let Width::Units(u) = w.2 { u } else { 0.0 };
    }
    fixed + laid.indent + laid.end_indent
}

// each narrower by as much; a filling item, which no room is left for, counts as wide as the row's others are on average
fn squeeze(laid: &mut Laid, fixed: f64, room: f64) {
    let fills = laid.items.iter().filter(|w| w.2 == Width::Fill).count();
    let one = fixed / kmax(1.0, (laid.items.len() - fills) as f64);
    let by = room / (fixed + one * fills as f64);
    for w in &mut laid.items {
        w.2 = Width::Units(by * if let Width::Units(u) = w.2 { u } else { one });
    }
    laid.indent *= by;
    laid.end_indent *= by;
}

fn bottoms(rows: &[ExpandedRow], board: &Rect, row: &dyn Fn(f64) -> f64) -> Vec<f64> {
    let mut total = 0.0;
    for r in rows {
        total += r.height;
    }
    let mut y = board.top;
    rows.iter()
        .enumerate()
        .map(|(r, it)| {
            if r == rows.len() - 1 {
                board.bottom
            } else {
                y += board.height() * it.height / total;
                row(y)
            }
        })
        .collect()
}

fn hit_box(cell: &Rect, start: bool, end: bool, spans: &[&Kept], board: &Rect) -> Rect {
    let left = if start {
        spans.iter().filter(|s| s.to < cell.left + EPSILON + 1.0).map(|s| s.right).reduce(kmax).unwrap_or(board.left)
    } else {
        cell.left
    };
    let right = if end {
        spans.iter().filter(|s| s.at > cell.right - EPSILON - 1.0).map(|s| s.left).reduce(kmin).unwrap_or(board.right)
    } else {
        cell.right
    };
    Rect::new(left, cell.top, right, cell.bottom)
}

fn past(spans: &[&Kept], x: f64) -> f64 {
    let mut at = x;
    for s in spans {
        if at > s.at - EPSILON && at < s.to - EPSILON {
            at = s.to;
        }
    }
    at
}

fn taken(spans: &[&Kept]) -> f64 {
    let mut sum = 0.0;
    let mut end = f64::NEG_INFINITY;
    for s in spans {
        let from = kmax(s.at, end);
        if s.to > from {
            sum += s.to - from;
        }
        end = kmax(end, s.to);
    }
    sum
}

fn reaches(spans: &[&Kept], x: f64, w: f64) -> bool {
    spans.iter().any(|s| s.at > x - EPSILON && x + w > s.at + EPSILON)
}

fn keep(cell: &Rect, last: usize, x: f64, w: f64, i: usize, last_index: usize, board: &Rect) -> Kept {
    let at = if i == 0 { board.left } else { x };
    let to = if i != 0 && i == last_index { board.right } else { x + w };
    Kept { left: cell.left, right: cell.right, last, at, to }
}

fn span(n: i32, r: usize, bottoms: &[f64], line: i32, p: &mut Problems) -> f64 {
    let want = r + n as usize - 1;
    if want > bottoms.len() - 1 {
        p.add(line, format!("rows=\"{n}\" but {} rows from here", bottoms.len() - r));
    }
    bottoms[want.min(bottoms.len() - 1)]
}

fn split_after(it: &Item) -> bool {
    matches!(it, Item::Key(k) if k.attrs.split_after == Some(true))
}

pub fn unhalved(row: &ExpandedRow) -> Option<usize> {
    if row.split != RowSplit::Halves {
        return None;
    }
    let n = row.items.iter().filter(|it| !matches!(it, Item::Gap(_)) && !split_after(it)).count();
    (n != 2 * split_keyboard::HALF_KEYS && n != ODD_HALVES).then_some(n)
}

const TEN: f64 = 2.0 * split_keyboard::HALF_KEYS as f64;

fn split(row: &ExpandedRow, sizes: &Sizes, columns: f64, warnings: &mut Problems) -> Laid {
    let letter = sizes.letter * columns;
    // a letter of the ten that fill the board is as narrow as one of the halves, whatever the columns
    let by = sizes.letter * TEN;
    let scaled = |w: Width| if let Width::Units(u) = w { Width::Units(u * by) } else { w };
    let scale = || Laid {
        items: row.items.iter().map(|it| (it.clone(), 0, scaled(it.width()))).collect(),
        indent: row.indent * by,
        end_indent: row.end_indent * by,
    };
    if row.split == RowSplit::Scale {
        return scale();
    }
    let after: Vec<&Item> = row.items.iter().filter(|it| split_after(it)).collect();
    let halves: Vec<&Item> = row.items.iter().filter(|it| !split_after(it) && !matches!(it, Item::Gap(_))).collect();
    let n = split_keyboard::HALF_KEYS;
    if let Some(u) = unhalved(row) {
        warnings.add(row.line, format!("split=\"halves\" with {u} keys here, not 9 or 10: the row is scaled"));
        return scale();
    }
    let one = Width::Units(letter);
    let shared = halves.len() == ODD_HALVES;
    let mut items: Vec<(Item, i32, Width)> = halves[..n].iter().map(|it| ((*it).clone(), 0, one)).collect();
    items.push((Item::SplitRoom, 0, Width::Fill));
    items.extend(
        halves[halves.len() - n..]
            .iter()
            .enumerate()
            .map(|(i, it)| ((*it).clone(), if i == 0 && shared { 1 } else { 0 }, one)),
    );
    items.extend(after.iter().map(|it| ((*it).clone(), 0, scaled(it.width()))));
    Laid { items, indent: 0.0, end_indent: 0.0 }
}

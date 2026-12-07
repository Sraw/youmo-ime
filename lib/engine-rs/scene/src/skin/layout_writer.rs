//! `SkinLayoutWriter.kt`: a skin's keys placed on the app's own layout of the same id: only where its keys are, in what
//! order and how big change, so its keys' names, long presses and marks stay the app's. Keys pair by name with the
//! cells the app shows in a reference state (pinyin in a text field, not typing), a skin's row with the app's that has
//! most of its keys; keys standing in for one another in other states take their cell's width. The skin's keys the app
//! lacks are left out, and the app's the skin lacks: what the layout check says the board then lacks is told, as for a
//! user's own layout.
//!
//! Kotlin keys its maps by the cells themselves (identity); here a cell is its place in the rows, carried through
//! expansion as its `line` (expansion reads a line only for its messages).

use super::look::{SkinAction, SkinBoard, SkinKeyBox, lowercase_char};
use super::theme::Written;
use crate::engine::env::{Env, Input};
use crate::engine::expand::{self, ExpandedKey, ExpandedRow, Item};
use crate::kt::{OMap, at_least, first_max_by, oget, oput, round_int};
use crate::layout::check::{self, FEATURES, Finding, Sources};
use crate::layout::model::{Cell, Fragment, Gap, KeyAttrs, Layout, LayoutMeta, Part, Row, Width};
use crate::layout::{pack_layouts, writer};
use crate::theme::reader::newer;
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

pub const IDS: [&str; 4] = ["qwerty", "nine", "k18", "k14"];

// a width is rounded to a thousandth of the panel's; room enough for an indent or a gap is in hundredths of it
const STEPS: f64 = 1000.0;
const PERCENT: f64 = 100.0;
const MIN_INDENT: f64 = 0.5;
const MIN_GAP: f64 = 1.0;
const SAME_ROW: f64 = 0.25;
const MIN_HEIGHT: f64 = 0.3;
const MAX_HEIGHT: f64 = 3.0;

fn reference() -> Input {
    Input { ime: Some("pinyin".into()), field: Some("text".into()), composing: false, table: None, ..Input::default() }
}

// in this order: a key's width is the first of these to give it one
fn others() -> Vec<Input> {
    let r = reference;
    let table = || Some("table".to_string());
    vec![
        Input { ime: Some("english".into()), ..r() },
        Input { composing: true, ..r() },
        Input { table: table(), composing: true, ..r() },
        Input { table: table(), table_extra: Some("semicolon".into()), ..r() },
        Input { table: table(), table_extra: Some("star".into()), ..r() },
        Input { table: table(), table_look_up: true, ..r() },
        Input { table: table(), table_look_up: true, looking_up: true, ..r() },
        Input { field: Some("url".into()), ..r() },
        Input { field: Some("email".into()), ..r() },
        Input { ime: Some("shuangpin".into()), scheme_types: vec!["semicolon".into()], ..r() },
    ]
}

// Kotlin's roundToInt, which refuses NaN (the board's layout then left out)
fn round_to_int(v: f64) -> i32 {
    assert!(!v.is_nan(), "NaN");
    round_int(v)
}

/// [board] as a pack's `layouts/<id>.xml`; none where it shares no row with the app's or the import would not take it.
pub fn write(board: &SkinBoard, sources: &Sources) -> Option<Written> {
    let finite = board.width.is_finite()
        && board
            .rows
            .iter()
            .flatten()
            .all(|k| k.x.is_finite() && k.y.is_finite() && k.w.is_finite() && k.h.is_finite());
    if !IDS.contains(&board.id.as_str()) || !finite || board.width <= 0.0 {
        return None;
    }
    // a reader's numbers past what was thought of: this board's layout left out, never the skin
    catch_unwind(AssertUnwindSafe(|| {
        // with the keys the skin draws apart joined, else without: one may be of a pad of its own
        written(board, sources, true).or_else(|| written(board, sources, false))
    }))
    .ok()
    .flatten()
}

fn line(c: &Cell) -> i32 {
    match c {
        Cell::Key(k) => k.line,
        Cell::Gap(g) => g.line,
        Cell::Slot(s) => s.line,
    }
}

fn line_of(c: &mut Cell) -> &mut i32 {
    match c {
        Cell::Key(k) => &mut k.line,
        Cell::Gap(g) => &mut g.line,
        Cell::Slot(s) => &mut s.line,
    }
}

// the cell an item shows: its place in the rows
fn cell(item: &Item) -> Option<usize> {
    match item {
        Item::Key(k) => Some(k.key.line as usize),
        Item::Gap(g) => Some(g.line as usize),
        Item::Slot(s) => Some(s.line as usize),
        Item::SplitRoom => None,
    }
}

fn key_cell(k: &ExpandedKey) -> usize {
    k.key.line as usize
}

fn keys(er: &ExpandedRow) -> Vec<&ExpandedKey> {
    er.items
        .iter()
        .filter_map(|i| match i {
            Item::Key(k) => Some(k.as_ref()),
            _ => None,
        })
        .collect()
}

fn shown(er: &ExpandedRow) -> Vec<&Item> {
    er.items.iter().filter(|i| matches!(i, Item::Key(_) | Item::Slot(_))).collect()
}

fn is_fill(k: &ExpandedKey) -> bool {
    k.attrs.width == Some(Width::Fill)
}

fn matches(key: &ExpandedKey, a: &SkinAction) -> bool {
    match a {
        SkinAction::Letter(c) => {
            let c = lowercase_char(*c);
            key.key.id == c.to_string() || key.key.letters.as_ref().is_some_and(|l| l.group().contains(c))
        }
        SkinAction::Role(name) => key.attrs.role.as_deref() == Some(name) || key.key.id == *name,
        SkinAction::None => false,
    }
}

fn with_meta(l: &Layout, meta: LayoutMeta) -> Layout {
    Layout { meta: Some(meta), ..l.clone() }
}

fn written_text(made: &Layout, min_app: &str) -> String {
    writer::write(&with_meta(made, LayoutMeta { min_app: Some(min_app.to_string()), ..empty_meta() }))
}

fn empty_meta() -> LayoutMeta {
    LayoutMeta { author: None, version: None, license: None, min_app: None, description: None }
}

/// One lacking keys or blank somewhere is for an app that takes it, as the layout check's report and the layout maker say.
pub fn relaxed(features: &str, problems: &[Finding]) -> String {
    let v = FEATURES.iter().find(|(k, _)| *k == "lacks").expect("lacks").1;
    if problems.iter().any(|p| p.key == "lacks" || p.key == "blank") && newer(v, features) {
        v.to_string()
    } else {
        features.to_string()
    }
}

// every key's width written, so a width changed on one key does not move another sharing a default
fn explicit(mut row: Row, file_defaults: &KeyAttrs) -> Row {
    let shared = row.defaults.width.or(file_defaults.width).unwrap_or(Width::Units(1.0));
    for c in &mut row.cells {
        if let Cell::Key(k) = c {
            k.attrs.width = Some(k.attrs.width.unwrap_or(shared));
        }
    }
    row
}

fn with_width(c: &Cell, w: Width) -> Cell {
    let mut c = c.clone();
    match &mut c {
        Cell::Key(k) => k.attrs.width = Some(w),
        Cell::Gap(g) => g.width = w,
        Cell::Slot(s) => s.width = w,
    }
    c
}

fn hundredths(v: f64) -> f64 {
    round_to_int(v * PERCENT) as f64 / PERCENT
}

fn expand(layout: &Layout, input: Input) -> Option<Vec<ExpandedRow>> {
    let mut env = Env::new(1080.0, 800.0, 3.0);
    env.input = input;
    expand::rows(layout, &Vec::new(), &env, None).or_null()
}

// decorations left out; a key in the row whose centre is within a quarter of its height of the row's first. The boxes
// in the order taken, and the rows by their places in it
fn rows_of(board: &SkinBoard) -> (Vec<SkinKeyBox>, Vec<Vec<usize>>) {
    let mut keys: Vec<SkinKeyBox> = board
        .rows
        .iter()
        .flatten()
        .filter(|k| k.action != SkinAction::None && k.w > 0.0 && k.h > 0.0)
        .cloned()
        .collect();
    keys.sort_by(|a, b| (a.y + a.h / 2.0).total_cmp(&(b.y + b.h / 2.0)));
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (i, b) in keys.iter().enumerate() {
        match out.last_mut() {
            Some(row)
                if ((b.y + b.h / 2.0) - (keys[row[0]].y + keys[row[0]].h / 2.0)).abs() < keys[row[0]].h * SAME_ROW =>
            {
                row.push(i)
            }
            _ => out.push(vec![i]),
        }
    }
    for r in &mut out {
        r.sort_by(|a, b| keys[*a].x.total_cmp(&keys[*b].x));
    }
    (keys, out)
}

// what the skin's keys pair with: of a key's name, else of one standing in for it
struct Fits<'e> {
    stand_ins: Vec<HashMap<usize, Vec<&'e ExpandedKey>>>,
    shiftless: bool,
    nine: bool,
}

impl Fits<'_> {
    // a nine keys' 1 is drawn with its marks, as the skin's comma
    fn exact(&self, k: &ExpandedKey, a: &SkinAction) -> bool {
        matches(k, a) || self.nine && k.key.id == "1" && *a == SkinAction::Role("comma".into())
    }

    // 18 and 14 keys have no ⇧: a skin's there is the separator's cell
    fn fits(&self, i: usize, k: &ExpandedKey, a: &SkinAction) -> bool {
        self.exact(k, a)
            || self.stand_ins[i].get(&key_cell(k)).is_some_and(|s| s.iter().any(|x| matches(x, a)))
            || self.shiftless && k.attrs.role.as_deref() == Some("apostrophe") && *a == SkinAction::Role("shift".into())
    }
}

// the app's keys a skin's key is drawn for, and whether another of the skin's keys was drawn for each
struct DrawnFor<'e, 'f> {
    app_keys: Vec<&'e ExpandedKey>,
    fits: &'f Fits<'e>,
    paired: HashSet<usize>,
}

impl DrawnFor<'_, '_> {
    // one left out is the skin's own unless it is an app's key drawn nowhere else (told as lacking): a pad's 2 beside the board's is
    fn elsewhere(&self, b: &SkinKeyBox) -> bool {
        self.app_keys.iter().filter(|k| self.fits.exact(k, &b.action)).all(|k| self.paired.contains(&key_cell(k)))
    }

    // a digit or letter the board draws too: a pad's beside the board, where its side is (a key of a role drawn twice is no pad)
    fn twice(&self, b: &SkinKeyBox) -> bool {
        matches!(b.action, SkinAction::Letter(_))
            && self.app_keys.iter().any(|k| self.fits.exact(k, &b.action))
            && self.elsewhere(b)
    }
}

fn written(board: &SkinBoard, sources: &Sources, joined: bool) -> Option<Written> {
    let app = sources.layout(&board.id)?;
    let mut own: OMap<String, Fragment> = Vec::new();
    for part in &app.parts {
        if let Part::Include(i) = part {
            if oget(&own, &i.src).is_none() {
                own.push((i.src.clone(), sources.fragment(&i.src)?.clone()));
            }
        }
    }
    // the app's columns kept: a split board counts a row's widths in letters
    let mut rows = Vec::new();
    for p in pack_layouts::convert_rows(&app.parts, &own) {
        match p {
            Part::Row(r) => rows.push(explicit(r, &app.defaults)),
            Part::Include(_) => return None,
        }
    }
    let mut cells: Vec<Cell> = Vec::new();
    let mut row_cells: Vec<Vec<usize>> = Vec::new();
    let mut tagged_rows = Vec::new();
    for r in &rows {
        let mut t = r.clone();
        let mut ids = Vec::new();
        for c in &mut t.cells {
            ids.push(cells.len());
            cells.push(c.clone());
            *line_of(c) = (cells.len() - 1) as i32;
        }
        row_cells.push(ids);
        tagged_rows.push(Part::Row(t));
    }
    let base = Layout { parts: rows.iter().cloned().map(Part::Row).collect(), meta: None, ..app.clone() };
    let tagged = Layout { parts: tagged_rows, ..base.clone() };
    let (boxes, all) = rows_of(board);
    let role = |n: &str| SkinAction::Role(n.into());
    // the switch key of the row with the space bar: one in a tool row is not the board's
    let lang = all.iter().any(|r| {
        r.iter().any(|b| boxes[*b].action == role("lang")) && r.iter().any(|b| boxes[*b].action == role("space"))
    });
    let mut placed = Placed::new(&rows, &row_cells, &cells, app.columns);
    let refr = expand(&tagged, Input { lang_key: lang, ..reference() })?;
    let others: Vec<Vec<ExpandedRow>> = others()
        .into_iter()
        .filter_map(|i| expand(&tagged, Input { lang_key: lang, ..i }))
        .filter(|o| o.len() == refr.len())
        .collect();
    let stand_ins: Vec<HashMap<usize, Vec<&ExpandedKey>>> =
        (0..refr.len()).map(|i| stand_ins(&refr[i], others.iter().map(|o| &o[i]).collect())).collect();
    let mut with_it: HashMap<usize, Vec<usize>> = HashMap::new();
    for s in &stand_ins {
        for (c, ks) in s {
            with_it.insert(*c, ks.iter().map(|k| key_cell(k)).collect());
        }
    }
    let shiftless = !rows
        .iter()
        .any(|r| r.cells.iter().any(|c| matches!(c, Cell::Key(k) if k.attrs.role.as_deref() == Some("shift"))));
    let fits = Fits { stand_ins, shiftless, nine: app.family == "nine" };
    let taken = rows_for(&refr, &all, &boxes, &fits)?;
    let skin: Vec<Vec<usize>> =
        if joined { apart(&refr, &taken, &all, &boxes) } else { taken.iter().map(|t| all[*t].clone()).collect() };
    let drawn = drawn(&refr, &skin, &boxes, &fits);
    let app_keys: Vec<&ExpandedKey> = std::iter::once(&refr).chain(others.iter()).flatten().flat_map(keys).collect();
    let paired: HashSet<usize> = drawn.iter().flat_map(|d| d.values().map(|k| key_cell(k))).collect();
    let drawn_for = DrawnFor { app_keys, fits: &fits, paired };
    // of the keys drawn in the row's own: one joined from across two rows, or one left out, is no measure of it
    let heights: Vec<f64> = (0..skin.len())
        .map(|i| {
            let mut own: Vec<usize> =
                drawn[i].keys().map(|j| skin[i][*j]).filter(|b| all[taken[i]].contains(b)).collect();
            if own.is_empty() {
                own = all[taken[i]].clone();
            }
            let mut h: Vec<f64> = own.iter().map(|b| boxes[*b].h).collect();
            h.sort_by(f64::total_cmp);
            h[h.len() / 2]
        })
        .collect();
    let mean = heights.iter().sum::<f64>() / heights.len() as f64;
    let mut carried: Vec<Carry> = Vec::new();
    // before any key moves row
    let ats: Vec<usize> = refr.iter().map(|er| placed.row_of(er)).collect::<Option<_>>()?;
    for (i, er) in refr.iter().enumerate() {
        let at = ats[i];
        let drawn_keys: HashSet<usize> = drawn[i].values().map(|k| key_cell(k)).collect();
        let mut gone = HashSet::new();
        for k in keys(er).into_iter().filter(|k| !drawn_keys.contains(&key_cell(k))) {
            gone.insert(key_cell(k));
            for s in fits.stand_ins[i].get(&key_cell(k)).into_iter().flatten() {
                gone.insert(key_cell(s));
            }
        }
        let line = RowInput { er, skin: &skin[i], drawn: &drawn[i], gone: &gone, with_it: &with_it };
        carried = placed.row(at, line, &boxes, board.width, &carried, &|b| drawn_for.twice(b))?;
        oput(&mut placed.height, at, hundredths((heights[i] / mean).clamp(MIN_HEIGHT, MAX_HEIGHT)));
    }
    for other in &others {
        for i in 0..refr.len() {
            placed.alternates(ats[i], &refr[i], &other[i]);
        }
    }
    let made = placed.layout(&base);
    let features = check::min_app(&with_meta(&made, empty_meta()));
    let done = pack_layouts::convert(
        &app.name,
        None,
        &board.id,
        &written_text(&made, &features),
        &Vec::new(),
        sources,
        &features,
        None,
    );
    let pack_layouts::Converted::Done { problems, .. } = done else { return None };
    let lacks: Vec<Vec<String>> = problems.iter().filter(|p| p.key == "lacks").map(|p| p.args.clone()).collect();
    let min_app = relaxed(&features, &problems);
    let extra = all.iter().flatten().filter(|b| !placed.pairs.contains(b) && drawn_for.elsewhere(&boxes[**b])).count();
    Some(Written { text: written_text(&made, &min_app), min_app, dropped: extra as i32, lacks })
}

// each row's keys by the skin's key drawn for them: of its name, else of one standing in for it; where several are, the
// one nearest the columns of the row's keys drawn once, then the widest (the board's own, not a pad's or side's beside
// it, however wide); a key the skin draws only in another of its rows moves there
fn drawn<'e>(
    refr: &'e [ExpandedRow],
    skin: &[Vec<usize>],
    boxes: &[SkinKeyBox],
    fits: &Fits,
) -> Vec<HashMap<usize, &'e ExpandedKey>> {
    let keys: Vec<Vec<&ExpandedKey>> = refr.iter().map(keys).collect();
    let mut out: Vec<HashMap<usize, &ExpandedKey>> = refr.iter().map(|_| HashMap::new()).collect();
    let has = |m: &HashMap<usize, &ExpandedKey>, k: &ExpandedKey| m.values().any(|v| key_cell(v) == key_cell(k));
    for i in 0..refr.len() {
        let row: Vec<&SkinKeyBox> = skin[i].iter().map(|b| &boxes[*b]).collect();
        let once: Vec<&SkinKeyBox> = keys[i]
            .iter()
            .filter_map(|k| {
                let f: Vec<&&SkinKeyBox> = row.iter().filter(|b| fits.fits(i, k, &b.action)).collect();
                (f.len() == 1).then(|| *f[0])
            })
            .collect();
        let lo = once.iter().map(|b| b.x).reduce(f64::min).unwrap_or(f64::NEG_INFINITY);
        let hi = once.iter().map(|b| b.x + b.w).reduce(f64::max).unwrap_or(f64::INFINITY);
        let off = |b: &SkinKeyBox| 0.0_f64.max((lo - (b.x + b.w)).max(b.x - hi));
        for named in [true, false] {
            let left: Vec<&ExpandedKey> = keys[i].iter().copied().filter(|k| !has(&out[i], k)).collect();
            for k in left {
                let candidates = (0..row.len()).filter(|j| {
                    !out[i].contains_key(j)
                        && if named { fits.exact(k, &row[*j].action) } else { fits.fits(i, k, &row[*j].action) }
                });
                if let Some(j) = first_max_by(candidates, |j| (-off(row[*j]), row[*j].w)) {
                    out[i].insert(j, k);
                }
            }
        }
    }
    for i in 0..refr.len() {
        let left: Vec<&ExpandedKey> = keys[i].iter().copied().filter(|k| !has(&out[i], k)).collect();
        for k in left {
            let found = (0..refr.len()).filter(|r| *r != i).find_map(|r| {
                (0..skin[r].len())
                    .find(|j| !out[r].contains_key(j) && matches(k, &boxes[skin[r][*j]].action))
                    .map(|j| (r, j))
            });
            if let Some((r, j)) = found {
                out[r].insert(j, k);
            }
        }
    }
    out
}

// a key the skin draws in none of the rows taken (one across two rows its own) joins the app's row it is in: one over
// the row's middle, beside its keys
fn apart(refr: &[ExpandedRow], taken: &[usize], all: &[Vec<usize>], boxes: &[SkinKeyBox]) -> Vec<Vec<usize>> {
    let drawn: Vec<usize> = taken.iter().flat_map(|t| all[*t].iter().copied()).collect();
    let mut left: Vec<usize> =
        (0..all.len()).filter(|r| !taken.contains(r)).flat_map(|r| all[r].iter().copied()).collect();
    refr.iter()
        .enumerate()
        .map(|(i, er)| {
            let keys: Vec<&ExpandedKey> =
                keys(er).into_iter().filter(|k| !drawn.iter().any(|b| matches(k, &boxes[*b].action))).collect();
            let row = &all[taken[i]];
            let f = &boxes[row[0]];
            let middle = f.y + f.h / 2.0;
            let beside = |b: &SkinKeyBox| {
                b.y <= middle
                    && middle <= b.y + b.h
                    && !row.iter().any(|t| boxes[*t].x < b.x + b.w && b.x < boxes[*t].x + boxes[*t].w)
            };
            let joins: Vec<usize> = left
                .iter()
                .copied()
                .filter(|b| beside(&boxes[*b]) && keys.iter().any(|k| matches(k, &boxes[*b].action)))
                .collect();
            left.retain(|b| !joins.contains(b));
            let mut out: Vec<usize> = row.iter().copied().chain(joins).collect();
            out.sort_by(|a, b| boxes[*a].x.total_cmp(&boxes[*b].x));
            out
        })
        .collect()
}

// each of the app's rows the skin's after the last taken with most of its keys, the widest of them where as many (the
// board's, not a pad's beside it): a number or tool row is none of them
fn rows_for(refr: &[ExpandedRow], skin: &[Vec<usize>], boxes: &[SkinKeyBox], fits: &Fits) -> Option<Vec<usize>> {
    let mut from = 0_i64;
    let mut out = Vec::new();
    for (i, er) in refr.iter().enumerate() {
        let keys = keys(er);
        let of = |r: &[usize]| -> Vec<usize> {
            r.iter().copied().filter(|b| keys.iter().any(|k| fits.fits(i, k, &boxes[*b].action))).collect()
        };
        let to = skin.len() as i64 - refr.len() as i64 + i as i64;
        let at = first_max_by(from..=to, |r| {
            let o = of(&skin[*r as usize]);
            (o.len(), o.iter().map(|b| boxes[*b].w).sum::<f64>())
        })
        .filter(|r| !of(&skin[*r as usize]).is_empty())?;
        from = at + 1;
        out.push(at as usize);
    }
    Some(out)
}

// the keys shown in a cell's place in other states (as many shown in the row): a skin draws its cell with any one of them
fn stand_ins<'e>(refr: &'e ExpandedRow, others: Vec<&'e ExpandedRow>) -> HashMap<usize, Vec<&'e ExpandedKey>> {
    let a = shown(refr);
    let mut out: HashMap<usize, Vec<&ExpandedKey>> = HashMap::new();
    for b in others.into_iter().map(shown).filter(|b| b.len() == a.len()) {
        for (x, y) in a.iter().zip(b) {
            if let (Item::Key(x), Item::Key(y)) = (x, y) {
                if key_cell(y) != key_cell(x) {
                    out.entry(key_cell(x)).or_default().push(y.as_ref());
                }
            }
        }
    }
    out
}

#[derive(Clone, Copy)]
struct Carry {
    left: bool,
    width: f64,
    rows: i32,
}

// a key and the skin's it is drawn as; [after_extra]: a key of the skin's the app lacks before it
struct Paired<'e> {
    key: &'e ExpandedKey,
    at: usize,
    after_extra: bool,
}

// a row of the skin's to place: its keys [drawn] (by the skin's), the cells left out, and those shown in a key's place
// that move with it from another row
struct RowInput<'r, 'e> {
    er: &'r ExpandedRow,
    skin: &'r [usize],
    drawn: &'r HashMap<usize, &'e ExpandedKey>,
    gone: &'r HashSet<usize>,
    with_it: &'r HashMap<usize, Vec<usize>>,
}

struct Placed<'r> {
    rows: &'r [Row],
    row_cells: &'r [Vec<usize>],
    cells: &'r [Cell],
    columns: f64,
    min_indent: f64,
    min_gap: f64,
    row_of_cell: HashMap<usize, usize>,
    width: HashMap<usize, f64>,
    gap_before: OMap<usize, f64>,
    indent: OMap<usize, f64>,
    end_indent: OMap<usize, f64>,
    height: OMap<usize, f64>,
    gaps: HashMap<usize, f64>,
    carried_at: HashMap<usize, f64>,
    order: HashMap<usize, Vec<usize>>,
    // the skin's keys drawn
    pairs: Vec<usize>,
}

impl<'r> Placed<'r> {
    fn new(rows: &'r [Row], row_cells: &'r [Vec<usize>], cells: &'r [Cell], columns: f64) -> Placed<'r> {
        let mut row_of_cell = HashMap::new();
        for (i, r) in row_cells.iter().enumerate() {
            for c in r {
                row_of_cell.insert(*c, i);
            }
        }
        Placed {
            rows,
            row_cells,
            cells,
            columns,
            min_indent: MIN_INDENT / PERCENT * columns,
            min_gap: MIN_GAP / PERCENT * columns,
            row_of_cell,
            width: HashMap::new(),
            gap_before: Vec::new(),
            indent: Vec::new(),
            end_indent: Vec::new(),
            height: Vec::new(),
            gaps: HashMap::new(),
            carried_at: HashMap::new(),
            order: HashMap::new(),
            pairs: Vec::new(),
        }
    }

    fn round(&self, v: f64) -> f64 {
        round_to_int(v / self.columns * STEPS) as f64 * self.columns / STEPS
    }

    fn row_of(&self, er: &ExpandedRow) -> Option<usize> {
        er.items.iter().find_map(cell).and_then(|c| self.row_of_cell.get(&c).copied())
    }

    /// The skin's row on row [at]. The slots it carries down, or none where none is drawn.
    fn row(
        &mut self,
        at: usize,
        line: RowInput,
        boxes: &[SkinKeyBox],
        across: f64,
        carried: &[Carry],
        twice: &dyn Fn(&SkinKeyBox) -> bool,
    ) -> Option<Vec<Carry>> {
        let RowInput { er, skin, drawn, gone, with_it } = line;
        if drawn.is_empty() {
            return None;
        }
        let mut pairs: Vec<Paired> = Vec::new();
        let mut extra = false;
        for (j, b) in skin.iter().enumerate() {
            match drawn.get(&j) {
                None => extra = true,
                Some(k) => {
                    pairs.push(Paired { key: k, at: *b, after_extra: extra });
                    extra = false;
                }
            }
        }
        let fill = pairs.iter().any(|p| is_fill(p.key));
        let shown: Vec<usize> = pairs.iter().map(|p| key_cell(p.key)).collect();
        let mut moved: OMap<usize, Vec<usize>> = Vec::new();
        for c in shown.iter().filter(|c| !self.row_cells[at].contains(c)) {
            oput(&mut moved, *c, with_it.get(c).cloned().unwrap_or_default());
        }
        for c in shown.iter().chain(moved.iter().flat_map(|(_, v)| v)) {
            self.row_of_cell.insert(*c, at);
        }
        let order = self.ordered(at, &shown, gone, &moved);
        self.order.insert(at, order);
        let drawn_boxes: Vec<usize> = pairs.iter().map(|p| p.at).collect();
        self.pairs.extend(&drawn_boxes);
        let columns = self.columns;
        let pc = |v: f64| v / across * columns;
        let carried_left: f64 = carried.iter().filter(|c| c.left).map(|c| c.width).sum();
        // a slot at the start reaches the skin's first key, drawn or left out, past a pad's beside the board (its side)
        let first = &boxes[*skin.iter().find(|b| drawn_boxes.contains(b) || !twice(&boxes[**b])).expect("a first key")];
        let left = pc(first.x) - carried_left;
        // a fill key's row gives it the room of keys left out at its ends too
        let last = &boxes[if fill { *skin.last().expect("a key") } else { *drawn_boxes.last().expect("a key") }];
        let right = columns - pc(last.x + last.w) - carried.iter().filter(|c| !c.left).map(|c| c.width).sum::<f64>();
        let mut next: Vec<Carry> =
            carried.iter().filter(|c| c.rows > 1).map(|c| Carry { rows: c.rows - 1, ..*c }).collect();
        let ends = self.slots(er, left, right, &mut next)?;
        // the room of the skin's keys left out before the first drawn: past a slot a gap (a fill key's in its row), else the indent's
        let lead = pc(boxes[drawn_boxes[0]].x - first.x);
        let slotted = carried_left > 0.0 || matches!(er.items.first(), Some(Item::Slot(_)));
        let start = if slotted || fill { ends.0 } else { ends.0 + lead };
        if start < -self.min_indent || ends.1 < -self.min_indent {
            return None;
        }
        let carried_sum: f64 = carried.iter().map(|c| c.width).sum();
        self.carried_at.insert(at, carried_sum);
        let slots: f64 = er
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Slot(s) => Some(self.width[&(s.line as usize)]),
                _ => None,
            })
            .sum();
        let room = columns - carried_sum - slots;
        let lead_gap = if slotted && !fill && lead >= self.min_gap {
            let g = self.round(lead);
            oput(&mut self.gap_before, shown[0], g);
            g
        } else {
            0.0
        };
        let sum = self.key_widths(at, &pairs, boxes, fill, &pc) + lead_gap;
        let widest = first_max_by(pairs.iter().filter(|p| !is_fill(p.key)), |p| self.width[&key_cell(p.key)])
            .map(|p| key_cell(p.key));
        self.ends(at, fill, at_least(start, 0.0), at_least(ends.1, 0.0), room - sum, widest);
        (!self.width.values().any(|w| *w <= 0.0)).then_some(next)
    }

    // the cells not shown go with the shown key before them in the app's row, a slot at its own end
    fn ordered(
        &self,
        at: usize,
        shown: &[usize],
        gone: &HashSet<usize>,
        moved: &OMap<usize, Vec<usize>>,
    ) -> Vec<usize> {
        let mut head = Vec::new();
        let mut tail = Vec::new();
        let mut after: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut last: Option<usize> = None;
        for c in &self.row_cells[at] {
            if shown.contains(c) {
                last = Some(*c);
            } else if gone.contains(c) {
            } else if matches!(self.cells[*c], Cell::Slot(_)) {
                if last.is_none() { &mut head } else { &mut tail }.push(*c);
            } else if let Some(l) = last {
                after.entry(l).or_default().push(*c);
            } else {
                head.push(*c);
            }
        }
        let mut out = head;
        for s in shown {
            out.push(*s);
            out.extend(after.get(s).into_iter().flatten());
            out.extend(oget(moved, s).into_iter().flatten());
        }
        out.extend(tail);
        out
    }

    // a slot only at either end, as wide as the skin leaves there; what is left at each end
    fn slots(&mut self, er: &ExpandedRow, mut left: f64, mut right: f64, next: &mut Vec<Carry>) -> Option<(f64, f64)> {
        let last = er.items.len().wrapping_sub(1);
        for (i, item) in er.items.iter().enumerate() {
            let Item::Slot(slot) = item else { continue };
            let first = i == 0;
            let w = self.round(if first { left } else { right });
            if !first && i != last || w <= 0.0 {
                return None;
            }
            self.width.insert(slot.line as usize, w);
            if first {
                left -= w;
            } else {
                right -= w;
            }
            if slot.rows > 1 {
                next.push(Carry { left: first, width: w, rows: slot.rows - 1 });
            }
        }
        Some((left, right))
    }

    // each key's width and the gap before it as the skin has them; their sum. A key of the skin's left out leaves its
    // room: to the fill key where there is one, else as a gap
    fn key_widths(
        &mut self,
        at: usize,
        pairs: &[Paired],
        boxes: &[SkinKeyBox],
        fill: bool,
        pc: &dyn Fn(f64) -> f64,
    ) -> f64 {
        let mut sum = 0.0;
        for (n, p) in pairs.iter().enumerate() {
            let c = key_cell(p.key);
            let b = &boxes[p.at];
            if !is_fill(p.key) {
                let w = self.round(pc(b.w));
                self.width.insert(c, w);
                sum += w;
            }
            let prev = if n == 0 { None } else { pairs.get(n - 1) };
            let Some(g) = gap(prev, p, boxes, fill).map(pc) else { continue };
            if g >= self.min_gap {
                let r = self.round(g);
                oput(&mut self.gap_before, c, r);
                sum += r;
            }
        }
        let gaps = self.gap_before.iter().filter(|(c, _)| self.row_of_cell.get(c) == Some(&at)).map(|(_, g)| *g).sum();
        self.gaps.insert(at, gaps);
        sum
    }

    // the row's indents, and the widest key taking what the rounding leaves over
    fn ends(&mut self, at: usize, fill: bool, left: f64, right: f64, spare: f64, widest: Option<usize>) {
        if fill {
            if left >= self.min_indent {
                let l = self.round(left);
                oput(&mut self.indent, at, l);
            }
            if right >= self.min_indent {
                let r = self.round(right);
                oput(&mut self.end_indent, at, r);
            }
        } else if (left - right).abs() < self.min_indent {
            // centred: the app centres a row, and one shown with a key more (`;`) stays centred
            if let Some(w) = widest.filter(|_| spare < 0.0) {
                let v = self.round(self.width[&w] + spare);
                self.width.insert(w, v);
            }
        } else {
            let l = if left >= self.min_indent { self.round(left) } else { 0.0 };
            let r = if right >= self.min_indent { self.round(right) } else { 0.0 };
            if l > 0.0 {
                oput(&mut self.indent, at, l);
            }
            if r > 0.0 {
                oput(&mut self.end_indent, at, r);
            }
            if let Some(w) = widest {
                let v = self.round(self.width[&w] + spare - l - r);
                self.width.insert(w, v);
            }
        }
    }

    /// Keys shown in [other] in place of [refr]'s: the cell's width where as many show, else the app's within the room.
    fn alternates(&mut self, at: usize, refr: &ExpandedRow, other: &ExpandedRow) {
        let a = shown(refr);
        let b = shown(other);
        if a.len() == b.len() {
            let moves: Vec<(usize, usize)> = a
                .iter()
                .zip(&b)
                .filter_map(|(x, y)| cell(x).and_then(|f| cell(y).map(|t| (f, t))))
                .filter(|(from, to)| !self.width.contains_key(to) && self.width.contains_key(from))
                .collect();
            for (from, to) in moves {
                self.width.insert(to, self.width[&from]);
            }
            return;
        }
        self.fit_in(at, &b);
    }

    fn fit_in(&mut self, at: usize, b: &[&Item]) {
        let fill = b.iter().any(|i| matches!(i, Item::Key(k) if is_fill(k)));
        let get = |m: &HashMap<usize, f64>| m.get(&at).copied().unwrap_or(0.0);
        let ends = get(&self.carried_at)
            + oget(&self.indent, &at).copied().unwrap_or(0.0)
            + oget(&self.end_indent, &at).copied().unwrap_or(0.0)
            + get(&self.gaps);
        let own: Vec<(usize, f64)> = b
            .iter()
            .filter_map(|i| {
                let c = cell(i)?;
                match i.width() {
                    Width::Units(u) => Some((c, u)),
                    Width::Fill => None,
                }
            })
            .collect();
        for (c, own) in own {
            if self.width.contains_key(&c) {
                continue;
            }
            let others: f64 = b
                .iter()
                .filter(|i| cell(i) != Some(c))
                .map(|i| {
                    cell(i).and_then(|x| self.width.get(&x).copied()).unwrap_or(match i.width() {
                        Width::Units(u) => u,
                        Width::Fill => 0.0,
                    })
                })
                .sum();
            let room = self.columns - ends - others;
            let w = if fill || room >= own { own } else { Some(self.round(room)).filter(|r| *r > 0.0).unwrap_or(own) };
            self.width.insert(c, w);
        }
    }

    fn layout(&self, base: &Layout) -> Layout {
        let rows = self
            .rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let mut cells = Vec::new();
                for c in self.order.get(&i).unwrap_or(&self.row_cells[i]) {
                    let line = line(&self.cells[*c]);
                    if let Some(g) = oget(&self.gap_before, c) {
                        cells.push(Cell::Gap(Gap { id: None, width: Width::Units(*g), condition: None, line }));
                    }
                    cells.push(match self.width.get(c) {
                        Some(w) => with_width(&self.cells[*c], Width::Units(*w)),
                        None => self.cells[*c].clone(),
                    });
                }
                Part::Row(Row {
                    indent: oget(&self.indent, &i).copied().unwrap_or(r.indent),
                    end_indent: oget(&self.end_indent, &i).copied().unwrap_or(r.end_indent),
                    height: oget(&self.height, &i).copied().unwrap_or(r.height),
                    cells,
                    ..r.clone()
                })
            })
            .collect();
        Layout { columns: self.columns, parts: rows, meta: None, ..base.clone() }
    }
}

// the room between two keys sized, none past a key left out of a fill key's row
fn gap(prev: Option<&Paired>, p: &Paired, boxes: &[SkinKeyBox], fill: bool) -> Option<f64> {
    let prev = prev?;
    let (a, b) = (&boxes[prev.at], &boxes[p.at]);
    let sized = !is_fill(p.key) && !is_fill(prev.key);
    (sized && !(fill && p.after_extra)).then_some(b.x - (a.x + a.w))
}

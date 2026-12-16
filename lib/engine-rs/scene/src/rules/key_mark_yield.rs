//! Kotlin `KeyMarkYield`: how a key's label and marks give way to each other, line for line.
use super::key_marks::Slot;
use crate::kt::{at_least, first_max_by, first_min_by, same};
use crate::shape::{coerce_in, kmax, kmin};
use std::rc::Rc;

#[derive(Clone, Copy, Debug)]
pub struct Ink {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// Data class equality, as Kotlin's.
impl PartialEq for Ink {
    fn eq(&self, o: &Ink) -> bool {
        same(self.left, o.left) && same(self.top, o.top) && same(self.right, o.right) && same(self.bottom, o.bottom)
    }
}

impl Ink {
    pub fn new(left: f64, top: f64, right: f64, bottom: f64) -> Ink {
        Ink { left, top, right, bottom }
    }
    pub fn width(&self) -> f64 {
        self.right - self.left
    }
    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }
    pub fn moved(&self, dx: f64, dy: f64) -> Ink {
        Ink::new(self.left + dx, self.top + dy, self.right + dx, self.bottom + dy)
    }
    pub fn scaled(&self, s: f64, x: f64, y: f64) -> Ink {
        Ink::new(x + (self.left - x) * s, y + (self.top - y) * s, x + (self.right - x) * s, y + (self.bottom - y) * s)
    }
    pub fn meets(&self, o: &Ink, gap: f64) -> bool {
        self.left < o.right + gap && o.left < self.right + gap && self.top < o.bottom + gap && o.top < self.bottom + gap
    }
    fn in_frame(&self, slot: Slot) -> Ink {
        let mut i = *self;
        if slot.left() {
            i = Ink::new(-i.right, i.top, -i.left, i.bottom);
        }
        if slot.bottom() {
            i = Ink::new(i.left, -i.bottom, i.right, -i.top);
        }
        i
    }
    fn grown(&self, grows: Option<&Rc<dyn Grows + '_>>, s: f64) -> Ink {
        match grows {
            Some(g) => {
                let d = g.at(s);
                Ink::new(self.left - d.left, self.top - d.top, self.right + d.right, self.bottom + d.bottom)
            }
            None => *self,
        }
    }
}

/// How far a drawing's ink reaches past its box scaled by s.
pub trait Grows {
    fn at(&self, s: f64) -> Ink;
}

pub const DROP_SYMBOL: i32 = 1;
pub const DROP_SHORTCUT: i32 = 2;
pub const DROP_DOWN_SHORTCUT: i32 = 3;
pub const DROP_LEFT: i32 = 4;
pub const DROP_RIGHT: i32 = 5;
const BUILT_IN: i32 = 10;
pub const MAX_CLASS_SHRINK: f64 = 0.06;
pub const MIN_MARK_SCALE: f64 = 0.875;
pub const HOPELESS_BAND: f64 = 0.15;
/// The least a mark at the middle of a side is drawn at with nothing shorter left to show: it has no corner to go to.
pub const SIDE_LAST_SCALE: f64 = 0.55;
pub const FIT_SLACK: f64 = 0.5;
const SCALE_STEP: f64 = 0.001;
const OUT_PX: f64 = 0.001;
const SHARE_STEP: f64 = 0.001;
pub const NO_GLYPH: Ink = Ink { left: f64::NAN, top: f64::NAN, right: f64::NAN, bottom: f64::NAN };

#[derive(Clone)]
pub struct Mark<'a> {
    pub ink: Ink,
    pub slot: Slot,
    pub drop: i32,
    pub grows: Option<Rc<dyn Grows + 'a>>,
    pub user: bool,
    /// The size it is drawn at, and its ink at size 1: a mark at the middle of a side shrinks from there on its own.
    pub scale: f64,
    pub unscaled: Ink,
    /// The least a mark at the middle of a side shrinks to on its own.
    pub least: f64,
}

impl<'a> Mark<'a> {
    pub fn new(ink: Ink, slot: Slot) -> Mark<'a> {
        Mark {
            ink,
            slot,
            drop: DROP_SHORTCUT,
            grows: None,
            user: false,
            scale: 1.0,
            unscaled: ink,
            least: MIN_MARK_SCALE - HOPELESS_BAND,
        }
    }

    pub fn expendable(&self) -> i32 {
        self.drop + if self.user { 0 } else { BUILT_IN }
    }

    fn with_ink(&self, ink: Ink) -> Mark<'a> {
        Mark { ink, ..self.clone() }
    }

    fn size_in(&self, t: f64, u: f64, symbol: Option<bool>) -> f64 {
        if symbol.is_none_or(|s| (self.drop == DROP_SYMBOL) == s) { t } else { u }
    }

    fn scaled(&self, t: f64) -> Mark<'a> {
        if t == 1.0 {
            return self.clone();
        }
        let f = self.ink.in_frame(self.slot);
        let x = if self.slot.centred() { (f.left + f.right) / 2.0 } else { f.right };
        // a mark at the middle of a side stays there, as far down as up
        let y = if self.slot.side() { (f.top + f.bottom) / 2.0 } else { f.top };
        let ink = f.scaled(t, x, y).in_frame(self.slot).grown(self.grows.as_ref(), t);
        Mark { ink, scale: t, unscaled: self.ink, ..self.clone() }
    }

    /// A mark at the middle of a side meeting the glyph, which it cannot move off: at the largest size it clears it
    /// and the other marks at, as a mark in a corner gets smaller before it goes; none where even the least does not.
    fn side_shrunk(&self, glyph: &Ink, others: &[&Mark<'a>], edge: &Edge, gap: f64) -> Option<Mark<'a>> {
        let whole =
            if self.scale == 1.0 { self.clone() } else { Mark { ink: self.unscaled, scale: 1.0, ..self.clone() } };
        let at = |t: f64| whole.scaled(t).within(edge);
        let clears = |t: f64| {
            let m = at(t);
            !m.ink.meets(glyph, gap) && !others.iter().any(|o| o.ink.meets(&m.ink, 0.0))
        };
        clears(self.least).then(|| at(largest(self.least, clears)))
    }

    fn within(&self, edge: &Edge) -> Mark<'a> {
        let ink = self.ink;
        if corners_in(&ink, edge) {
            return self.clone();
        }
        let f = edge.face;
        let dx = (f.left + f.right - ink.left - ink.right) / 2.0;
        let dy = (f.top + f.bottom - ink.top - ink.bottom) / 2.0;
        let tried =
            [(dx, 0.0), (0.0, dy)].into_iter().filter(|(x, y)| corners_in(&ink.moved(*x, *y), edge)).map(|(x, y)| {
                let most = x.abs() + y.abs();
                let d = least_in(most, |d| corners_in(&ink.moved(x * d / most, y * d / most), edge));
                ink.moved(x * d / most, y * d / most)
            });
        match first_min_by(tried, |i| (i.left - ink.left).abs() + (i.top - ink.top).abs()) {
            Some(i) => self.with_ink(i),
            None => self.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settled {
    pub glyph: Ink,
    pub marks: Vec<Option<Ink>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub face: Ink,
    pub radii: [f64; 4],
    pub floor: f64,
    pub line: f64,
}

impl Edge {
    pub fn of(face: Ink) -> Edge {
        Edge { face, radii: [0.0; 4], floor: 0.0, line: 0.0 }
    }
    fn radius(&self, slot: Slot, right: bool) -> f64 {
        let left = slot.left() == right;
        self.radii[if slot.bottom() {
            if left { 3 } else { 2 }
        } else if left {
            0
        } else {
            1
        }]
    }
    fn bottom_radius(&self, slot: Slot, right: bool) -> f64 {
        let left = slot.left() == right;
        self.radii[if slot.bottom() {
            if left { 0 } else { 1 }
        } else if left {
            3
        } else {
            2
        }]
    }
}

#[derive(Clone)]
pub struct Member<'a> {
    pub glyph: Ink,
    pub x: f64,
    pub y: f64,
    pub marks: Vec<Mark<'a>>,
    pub room: Ink,
    pub edge: Edge,
    pub moves: bool,
    pub glyph_class: i32,
    pub grows: Option<Rc<dyn Grows + 'a>>,
    pub across: bool,
    pub shortened: bool,
}

impl<'a> Member<'a> {
    pub fn new(glyph: Ink, x: f64, y: f64, marks: Vec<Mark<'a>>, room: Ink) -> Member<'a> {
        Member {
            glyph,
            x,
            y,
            marks,
            room,
            edge: Edge::of(room),
            moves: true,
            glyph_class: 0,
            grows: None,
            across: false,
            shortened: false,
        }
    }

    fn still(&self) -> Member<'a> {
        Member { moves: false, ..self.clone() }
    }

    fn aside(&self) -> Member<'a> {
        let still = self.still();
        if !self.moves || self.glyph.left.is_nan() || self.marks.is_empty() {
            return still;
        }
        let to_right = if self.marks.iter().all(|m| m.slot.left()) {
            true
        } else if self.marks.iter().all(|m| m.slot.right()) {
            false
        } else {
            return still;
        };
        let dx = if to_right { self.room.right - self.glyph.right } else { self.room.left - self.glyph.left };
        Member { glyph: self.glyph.moved(dx, 0.0), x: if to_right { self.room.right } else { self.room.left }, ..still }
    }

    fn across(&self) -> f64 {
        if !self.across || self.glyph.left.is_nan() || self.glyph.width() <= self.room.width() {
            return 1.0;
        }
        largest(1.0 - MAX_CLASS_SHRINK, |s| self.at(s).width() <= self.room.width())
    }

    fn at(&self, s: f64) -> Ink {
        if s == 1.0 { self.glyph } else { self.glyph.scaled(s, self.x, self.y).grown(self.grows.as_ref(), s) }
    }
}

pub struct Group {
    pub scale: f64,
    pub keys: Vec<Settled>,
}

pub struct Board {
    pub scales: Vec<(i32, f64)>,
    pub symbol: f64,
    pub shortcut: f64,
    pub keys: Vec<Settled>,
}

impl Board {
    pub fn scale(&self, class: i32) -> f64 {
        self.scales.iter().find(|(c, _)| *c == class).map(|(_, s)| *s).expect("a class of the board")
    }
    pub fn mark_scale(&self, m: &Mark<'_>) -> f64 {
        if m.drop == DROP_SYMBOL { self.symbol } else { self.shortcut }
    }
}

fn mid(ink: &Ink) -> f64 {
    (ink.left + ink.right) / 2.0
}

pub fn key<'a>(glyph: Ink, marks: Vec<Mark<'a>>, room: Ink, gap: f64, edge: Option<Edge>) -> Settled {
    let mut m = Member::new(glyph, mid(&glyph), (glyph.top + glyph.bottom) / 2.0, marks, room);
    if let Some(e) = edge {
        m.edge = e;
    }
    group(vec![m], gap).keys.remove(0)
}

pub fn group(keys: Vec<Member<'_>>, gap: f64) -> Group {
    let b = board(keys.into_iter().map(|k| Member { glyph_class: 0, ..k }).collect(), gap, MIN_MARK_SCALE);
    Group { scale: b.scales.iter().find(|(c, _)| *c == 0).map_or(1.0, |s| s.1), keys: b.keys }
}

fn kept_some<'a>(v: &[Option<Mark<'a>>]) -> Vec<Mark<'a>> {
    v.iter().flatten().cloned().collect()
}

pub fn board(drawn: Vec<Member<'_>>, gap: f64, min_mark: f64) -> Board {
    assert!(min_mark > 0.0, "minMark {min_mark}: a mark is never sized 0");
    let keys: Vec<Member<'_>> = drawn.iter().map(|m| m.aside()).collect();
    let apart: Vec<Vec<Option<Mark<'_>>>> = keys
        .iter()
        .map(|k| kept_apart(&k.marks.iter().map(|m| m.within(&k.edge)).collect::<Vec<_>>(), &k.edge))
        .collect();
    let hopeless = min_mark - HOPELESS_BAND;
    let as_is: Vec<Option<Settled>> = (0..keys.len())
        .map(|k| {
            let m = drawn[k].still();
            place(&m.glyph, &kept_some(&apart[k]), &m, gap)
        })
        .collect();
    let whole = |k: usize| as_is[k].is_some() && apart[k].iter().all(Option::is_some);
    let marks_at = |k: usize, t: f64, u: f64, symbol: Option<bool>| -> Vec<Option<Mark<'_>>> {
        let ms: Vec<Mark<'_>> = keys[k]
            .marks
            .iter()
            .map(|m| (m, m.size_in(t, u, symbol)))
            .filter(|(_, s)| *s > 0.0)
            .map(|(m, s)| m.scaled(s).within(&keys[k].edge))
            .collect();
        kept_apart(&ms, &keys[k].edge)
    };
    let fit = |k: usize, g: &Ink, marks: &[Option<Mark<'_>>]| {
        marks.iter().all(Option::is_some)
            && (place(g, &kept_some(marks), &keys[k], gap).is_some()
                || sides_shrunk(&keys[k], g, marks, gap)
                    .is_some_and(|m| place(g, &kept_some(&m), &keys[k], gap).is_some()))
    };
    let floor = if min_mark >= 1.0 { min_mark } else { hopeless };
    let asks = |k: usize, only: bool| {
        glyph_asks(
            floor,
            min_mark,
            &|t| if only { marks_at(k, t, 0.0, Some(true)) } else { marks_at(k, t, t, None) },
            &|s, marks| fit(k, &keys[k].at(s), marks),
        )
    };
    let asked: Vec<f64> = (0..keys.len())
        .map(|k| kmin(if whole(k) { 1.0 } else { kmin(asks(k, false), asks(k, true)) }, keys[k].across()))
        .collect();
    let mut scales: Vec<(i32, f64)> = Vec::new();
    for k in 0..keys.len() {
        match scales.iter_mut().find(|(c, _)| *c == keys[k].glyph_class) {
            Some(e) => e.1 = kmin(e.1, asked[k]),
            None => scales.push((keys[k].glyph_class, asked[k])),
        }
    }
    let scale = |c: i32| scales.iter().find(|(x, _)| *x == c).map(|(_, s)| *s).expect("a class");
    let mark_need: Vec<(f64, f64)> = (0..keys.len())
        .map(|k| {
            if whole(k) {
                return (1.0, 1.0);
            }
            let g = keys[k].at(scale(keys[k].glyph_class));
            let need = mark_need_of(floor, min_mark, &|t, u, symbol| fit(k, &g, &marks_at(k, t, u, symbol)));
            if keys[k].shortened { (need.0, 1.0) } else { need }
        })
        .collect();
    let symbol = mark_need.iter().map(|m| m.0).reduce(kmin).unwrap_or(1.0);
    let shortcut = mark_need.iter().map(|m| m.1).reduce(kmin).unwrap_or(1.0);
    let marks_whole = symbol == 1.0 && shortcut == 1.0;
    let settled: Vec<Settled> = (0..keys.len())
        .map(|k| {
            let key = &keys[k];
            let sc = scale(key.glyph_class);
            if marks_whole && whole(k) && sc == 1.0 {
                return as_is[k].clone().expect("whole");
            }
            let marks = marks_at(k, symbol, shortcut, Some(true));
            let aside = (key, key.at(sc));
            let first = settle(&drawn[k], &drawn[k].at(sc), &marks, gap, Some(aside));
            let back: Vec<Mark<'_>> =
                key.marks.iter().map(|m| m.scaled(m.size_in(symbol, shortcut, Some(true))).within(&key.edge)).collect();
            let_back(first, &marks, &back, &|tried| settle(&drawn[k], &drawn[k].at(sc), tried, gap, Some(aside)))
        })
        .collect();
    Board { scales, symbol, shortcut, keys: settled }
}

pub fn onto(key: &Member<'_>, was: &Member<'_>, board: &Board, settled: &Settled) -> Settled {
    let s = board.scale(key.glyph_class);
    let g0 = was.at(s);
    let glyph = key.at(s).moved(settled.glyph.left - g0.left, settled.glyph.top - g0.top);
    let marks: Vec<Option<Mark<'_>>> = key
        .marks
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let c = settled.marks[i]?;
            let t = board.mark_scale(m);
            if t == 1.0 && c == was.marks[i].ink {
                return Some(m.within(&key.edge));
            }
            let w = was.marks[i].scaled(t);
            let at = if c == w.within(&was.edge).ink {
                let sc = m.scaled(t);
                let moved = sc.ink.moved(c.left - w.ink.left, c.top - w.ink.top);
                sc.with_ink(moved)
            } else {
                m.with_ink(c)
            };
            Some(at.within(&key.edge))
        })
        .collect();
    let shown: Vec<usize> = (0..marks.len()).filter(|i| marks[*i].is_some()).collect();
    let apart = kept_apart(&shown.iter().map(|i| marks[*i].clone().expect("shown")).collect::<Vec<_>>(), &key.edge);
    Settled {
        glyph,
        marks: (0..marks.len())
            .map(|i| shown.iter().position(|x| *x == i).and_then(|at| apart[at].as_ref().map(|m| m.ink)))
            .collect(),
    }
}

pub fn again(key: &Member<'_>, glyph: Ink, board: &Board, settled: &Settled, gap: f64) -> Settled {
    if !settled.marks.iter().flatten().any(|m| m.meets(&glyph, slack(gap))) {
        return Settled { glyph, ..settled.clone() };
    }
    let kept: Vec<usize> = (0..key.marks.len()).filter(|i| settled.marks[*i].is_some()).collect();
    let apart = kept_apart(
        &kept
            .iter()
            .map(|i| key.marks[*i].scaled(board.mark_scale(&key.marks[*i])).within(&key.edge))
            .collect::<Vec<_>>(),
        &key.edge,
    );
    let marks: Vec<Option<Mark<'_>>> =
        (0..key.marks.len()).map(|i| kept.iter().position(|x| *x == i).and_then(|at| apart[at].clone())).collect();
    let still = key.still();
    let all: Vec<Mark<'_>> = key.marks.iter().map(|m| m.scaled(board.mark_scale(m)).within(&key.edge)).collect();
    let_back(settle(&still, &glyph, &marks, gap, None), &marks, &all, &|tried| settle(&still, &glyph, tried, gap, None))
}

pub fn fits_whole(key: &Member<'_>, gap: f64) -> bool {
    let apart = kept_apart(&key.marks.iter().map(|m| m.within(&key.edge)).collect::<Vec<_>>(), &key.edge);
    if apart.iter().any(Option::is_none) {
        return false;
    }
    place(&key.glyph, &kept_some(&apart), &key.still(), gap).is_some()
}

pub fn crowded(key: &Member<'_>, gap: f64) -> Vec<usize> {
    let inks: Vec<Ink> = key.marks.iter().map(|m| m.within(&key.edge).ink).collect();
    (0..inks.len())
        .filter(|&i| {
            inks[i].meets(&key.glyph, slack(gap)) || (0..inks.len()).any(|j| j != i && inks[j].meets(&inks[i], 0.0))
        })
        .collect()
}

fn slack(gap: f64) -> f64 {
    at_least(gap - FIT_SLACK, 0.0)
}

type MarksAt<'f, 'a> = &'f dyn Fn(f64) -> Vec<Option<Mark<'a>>>;

fn glyph_asks<'a>(
    floor: f64,
    min_mark: f64,
    marks: MarksAt<'_, 'a>,
    fits: &dyn Fn(f64, &[Option<Mark<'a>>]) -> bool,
) -> f64 {
    let least = 1.0 - MAX_CLASS_SHRINK;
    let live: Vec<Option<Mark<'a>>> =
        marks(largest(floor, |t| marks(t).iter().all(Option::is_some))).into_iter().filter(Option::is_some).collect();
    let need = largest(least, |s| fits(s, &live));
    let saved = if min_mark >= 1.0 {
        1.0
    } else {
        share(largest(min_mark - HOPELESS_BAND, |t| fits(least, &marks(t))), min_mark)
    };
    1.0 - (1.0 - need) * saved
}

fn mark_need_of(floor: f64, min_mark: f64, fits: &dyn Fn(f64, f64, Option<bool>) -> bool) -> (f64, f64) {
    let asked = |t: f64| if t >= min_mark { t } else { 1.0 - (1.0 - min_mark) * share(t, min_mark) };
    let both = largest(floor, |t| fits(t, t, None));
    if both == 1.0 {
        return (1.0, 1.0);
    }
    let w = share(both, min_mark);
    let (symbol, shortcut) = if w > 0.0 {
        let s = largest(both, |t| fits(t, both, Some(true)));
        (asked(s), asked(largest(both, |u| fits(s, u, Some(true)))))
    } else {
        (1.0, 1.0)
    };
    let symbol_alone = asked(largest(floor, |t| fits(t, 0.0, Some(true))));
    let shortcut_alone = asked(largest(floor, |u| fits(0.0, u, Some(true))));
    (w * symbol + (1.0 - w) * symbol_alone, w * shortcut + (1.0 - w) * shortcut_alone)
}

fn share(t: f64, min_mark: f64) -> f64 {
    coerce_in((t - (min_mark - HOPELESS_BAND)) / HOPELESS_BAND, 0.0, 1.0)
}

fn largest(least: f64, fits: impl Fn(f64) -> bool) -> f64 {
    if fits(1.0) {
        return 1.0;
    }
    if least >= 1.0 || !fits(least) {
        return least;
    }
    let (mut lo, mut hi) = (least, 1.0);
    while hi - lo > SCALE_STEP {
        let m = (lo + hi) / 2.0;
        if fits(m) { lo = m } else { hi = m }
    }
    lo
}

fn let_back<'a>(
    first: Settled,
    marks: &[Option<Mark<'a>>],
    all: &[Mark<'a>],
    settle: &dyn Fn(&[Option<Mark<'a>>]) -> Settled,
) -> Settled {
    let lost: Vec<usize> =
        (0..all.len()).filter(|&i| all[i].user && marks[i].is_some() && first.marks[i].is_none()).collect();
    if lost.is_empty() {
        return first;
    }
    let mut back: Vec<usize> = (0..all.len())
        .filter(|&i| {
            !all[i].user
                && first.marks[i].is_none()
                && (marks[i].is_some() || lost.iter().any(|&l| all[l].ink.meets(&all[i].ink, 0.0)))
        })
        .collect();
    back.sort_by_key(|&i| all[i].expendable());
    let mut now: (Settled, Vec<Option<Mark<'a>>>) = (first, marks.to_vec());
    for i in back {
        let (was, tried) = &now;
        let mark = marks[i].clone().unwrap_or_else(|| all[i].clone());
        if was.marks.iter().flatten().any(|m| m.meets(&mark.ink, 0.0)) {
            continue;
        }
        let asked: Vec<Option<Mark<'a>>> = (0..all.len())
            .map(|j| if j == i { Some(mark.clone()) } else { tried[j].clone().filter(|_| was.marks[j].is_some()) })
            .collect();
        let again = settle(&asked);
        if (0..asked.len()).all(|j| asked[j].is_none() == again.marks[j].is_none()) {
            now = (again, asked);
        }
    }
    now.0
}

fn settle<'a>(
    key: &Member<'a>,
    glyph: &Ink,
    marks: &[Option<Mark<'a>>],
    gap: f64,
    aside: Option<(&Member<'a>, Ink)>,
) -> Settled {
    let mut kept = marks.to_vec();
    loop {
        let at: Vec<usize> = (0..kept.len()).filter(|&i| kept[i].is_some()).collect();
        let live: Vec<Mark<'a>> = kept_some(&kept);
        let s = place(glyph, &live, key, gap).or_else(|| aside.and_then(|(m, g)| place(&g, &live, m, gap)));
        if let Some(s) = s {
            let mut each = s.marks.into_iter();
            return Settled {
                glyph: s.glyph,
                marks: kept.iter().map(|m| m.as_ref().and_then(|_| each.next().flatten())).collect(),
            };
        }
        if let Some(smaller) = sides_shrunk(key, glyph, &kept, gap) {
            kept = smaller;
            continue;
        }
        let far = kmax(key.edge.face.width(), key.edge.face.height());
        let out: Vec<Ink> = live.iter().map(|m| out_of(glyph, m, &key.room, &key.edge, gap, 1.0, far)).collect();
        let clash: Vec<usize> = (0..out.len())
            .filter(|&i| {
                out[i].meets(glyph, slack(gap)) || (0..out.len()).any(|j| j != i && out[j].meets(&out[i], 0.0))
            })
            .collect();
        let pool = if clash.is_empty() { (0..live.len()).collect() } else { clash };
        let worst = first_max_by(pool, |&i| live[i].expendable()).expect("a mark to drop");
        kept[at[worst]] = None;
    }
}

/// The marks at the middle of a side that meet the glyph, each at the size it clears it at; none where there are none
/// of those or one does not clear it at the least.
fn sides_shrunk<'a>(
    key: &Member<'a>,
    glyph: &Ink,
    marks: &[Option<Mark<'a>>],
    gap: f64,
) -> Option<Vec<Option<Mark<'a>>>> {
    let gap = slack(gap);
    let meeting: Vec<usize> = (0..marks.len())
        .filter(|&i| marks[i].as_ref().is_some_and(|m| m.slot.side() && m.ink.meets(glyph, gap)))
        .collect();
    if meeting.is_empty() {
        return None;
    }
    let mut out = marks.to_vec();
    for &i in &meeting {
        let others: Vec<&Mark<'a>> = (0..marks.len()).filter(|&j| j != i).filter_map(|j| out[j].as_ref()).collect();
        let m = marks[i].as_ref().expect("meeting").side_shrunk(glyph, &others, &key.edge, gap)?;
        out[i] = Some(m);
    }
    Some(out)
}

/// The size a settled mark is drawn at: the board's for it, or smaller for one at the middle of a side shrunk on its
/// own to clear the glyph.
pub fn drawn_scale(m: &Mark<'_>, ink: &Ink, board: f64) -> f64 {
    let tall = |t: f64| m.scaled(t).ink.height() <= ink.height() + 1e-9;
    if !m.slot.side() || tall(board) {
        return board;
    }
    kmin(board, largest(m.least, tall))
}

fn corners_in(i: &Ink, edge: &Edge) -> bool {
    let f = edge.face;
    if i.left < f.left - 1e-9 || i.right > f.right + 1e-9 {
        return false;
    }
    for (n, &r) in edge.radii.iter().enumerate() {
        if r <= edge.line {
            continue;
        }
        let left = n == 0 || n == 3;
        let x = if left { i.left } else { i.right };
        let y = if n < 2 { i.top } else { i.bottom };
        let cx = if left { f.left + r } else { f.right - r };
        let cy = if n < 2 { f.top + r } else { f.bottom - r };
        let out_x = if left { x < cx } else { x > cx };
        let out_y = if n < 2 { y < cy } else { y > cy };
        if out_x && out_y && ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt() > r - edge.line + 1e-9 {
            return false;
        }
    }
    true
}

fn least<T>(all: T, whole: f64, step: f64, clears: impl Fn(f64) -> Option<T>) -> T {
    let (mut lo, mut hi, mut best) = (0.0, whole, all);
    while hi - lo > step {
        let mid = (lo + hi) / 2.0;
        match clears(mid) {
            Some(c) => {
                hi = mid;
                best = c
            }
            None => lo = mid,
        }
    }
    best
}

fn place(glyph: &Ink, marks: &[Mark<'_>], key: &Member<'_>, gap: f64) -> Option<Settled> {
    placed(glyph, marks, key, slack(gap))
        .filter(|s| s.marks.iter().all(|m| corners_in(m.as_ref().expect("placed"), &key.edge)))
}

fn placed(glyph: &Ink, marks: &[Mark<'_>], key: &Member<'_>, gap: f64) -> Option<Settled> {
    let room = &key.room;
    let edge = &key.edge;
    let inks: Vec<Ink> = marks.iter().map(|m| m.ink).collect();
    if !marks.iter().any(|m| m.ink.meets(glyph, gap)) && all_apart(&inks) {
        return Some(Settled { glyph: *glyph, marks: inks.into_iter().map(Some).collect() });
    }
    let slots: Vec<Slot> = marks.iter().map(|m| m.slot).collect();
    let ok = |p: Vec<Ink>| -> Option<Settled> {
        if key.moves {
            clear_of(glyph, &p, &slots, room, gap)
                .map(|g| Settled { glyph: g, marks: p.into_iter().map(Some).collect() })
        } else if all_apart(&p) && !p.iter().any(|i| i.meets(glyph, gap)) {
            Some(Settled { glyph: *glyph, marks: p.into_iter().map(Some).collect() })
        } else {
            None
        }
    };
    if let Some(s) = ok(marks.iter().map(|m| out_of(glyph, m, room, edge, gap, 0.0, 0.0)).collect()) {
        return Some(s);
    }
    let shared = |f: f64| ok(marks.iter().map(|m| out_of(glyph, m, room, edge, gap, f, 0.0)).collect());
    if let Some(s) = shared(1.0) {
        return Some(least(s, 1.0, SHARE_STEP, shared));
    }
    let far = kmax(edge.face.width(), edge.face.height());
    let along = |inward: f64| ok(marks.iter().map(|m| out_of(glyph, m, room, edge, gap, 1.0, inward)).collect());
    along(far).map(|s| least(s, far, OUT_PX, along))
}

fn kept_apart<'a>(marks: &[Mark<'a>], edge: &Edge) -> Vec<Option<Mark<'a>>> {
    let meeting: Vec<usize> = (0..marks.len())
        .filter(|&i| (0..marks.len()).any(|j| j != i && marks[i].ink.meets(&marks[j].ink, 0.0)))
        .collect();
    if meeting.is_empty() {
        return marks.iter().cloned().map(Some).collect();
    }
    if let Some(o) = outwards(marks, &meeting, edge) {
        return o.into_iter().map(Some).collect();
    }
    let mut now: Vec<Option<Mark<'a>>> = marks.iter().cloned().map(Some).collect();
    loop {
        let clash: Vec<usize> = (0..now.len())
            .filter(|&i| {
                now[i].as_ref().is_some_and(|mi| {
                    (0..now.len()).any(|j| j != i && now[j].as_ref().is_some_and(|mj| mj.ink.meets(&mi.ink, 0.0)))
                })
            })
            .collect();
        if clash.is_empty() {
            return now;
        }
        let w = first_max_by(clash, |&i| marks[i].expendable()).expect("a clash");
        now[w] = None;
    }
}

fn outwards<'a>(marks: &[Mark<'a>], meeting: &[usize], edge: &Edge) -> Option<Vec<Mark<'a>>> {
    let moved = |d: f64, up: bool, side: bool| -> Vec<Mark<'a>> {
        marks
            .iter()
            .enumerate()
            .map(|(i, m)| {
                if !meeting.contains(&i) {
                    return m.clone();
                }
                let f = m.ink.in_frame(m.slot);
                let dy = if up { kmin(d, up_room(&f, m.slot, edge)) } else { 0.0 };
                let dx = if side { kmin(d, side_room(&f.moved(0.0, -dy), m.slot, edge)) } else { 0.0 };
                m.with_ink(f.moved(dx, -dy).in_frame(m.slot))
            })
            .collect()
    };
    let apart = |d: f64, up: bool, side: bool| all_apart(&moved(d, up, side).iter().map(|m| m.ink).collect::<Vec<_>>());
    if apart(0.0, false, false) {
        return Some(marks.to_vec());
    }
    let far = kmax(edge.face.width(), edge.face.height());
    let tried = [(true, false), (false, true), (true, true)]
        .into_iter()
        .filter(|&(up, side)| apart(far, up, side))
        .map(|(up, side)| {
            let (mut lo, mut hi) = (0.0, far);
            while hi - lo > OUT_PX {
                let d = (lo + hi) / 2.0;
                if apart(d, up, side) { hi = d } else { lo = d }
            }
            moved(hi, up, side)
        });
    first_min_by(tried, |out| {
        let mut sum = 0.0;
        for i in 0..out.len() {
            sum += (out[i].ink.left - marks[i].ink.left).abs() + (out[i].ink.top - marks[i].ink.top).abs();
        }
        sum
    })
}

fn up_room(m: &Ink, slot: Slot, edge: &Edge) -> f64 {
    // a mark at the middle of a side has no edge to move along: it shrinks, then goes
    if slot.side() {
        return 0.0;
    }
    let e = edge.face.in_frame(slot);
    let mut least = kmax(edge.floor, arc_least(e.right - m.right, edge.radius(slot, true), edge.line));
    if slot.centred() {
        least = kmax(least, arc_least(m.left - e.left, edge.radius(slot, false), edge.line));
    }
    at_least(m.top - e.top - least, 0.0)
}

fn side_room(m: &Ink, slot: Slot, edge: &Edge) -> f64 {
    if slot.centred() || slot.side() {
        return 0.0;
    }
    let e = edge.face.in_frame(slot);
    let least = kmax(
        kmax(edge.floor, arc_least(m.top - e.top, edge.radius(slot, true), edge.line)),
        arc_least(e.bottom - m.bottom, edge.bottom_radius(slot, true), edge.line),
    );
    at_least(e.right - m.right - least, 0.0)
}

fn arc_least(a: f64, r: f64, line: f64) -> f64 {
    if r <= line || a >= r {
        return line;
    }
    let reach = r - line;
    let across = r - a;
    if across >= reach {
        return f64::INFINITY;
    }
    r - (reach * reach - across * across).sqrt()
}

fn all_apart(inks: &[Ink]) -> bool {
    (0..inks.len()).all(|i| (0..inks.len()).all(|j| j <= i || !inks[i].meets(&inks[j], 0.0)))
}

fn clear_of(glyph: &Ink, marks: &[Ink], slots: &[Slot], room: &Ink, gap: f64) -> Option<Ink> {
    if !all_apart(marks) {
        return None;
    }
    let meeting: Vec<&Ink> = marks.iter().filter(|m| m.meets(glyph, gap)).collect();
    if meeting.is_empty() {
        return Some(*glyph);
    }
    let step_x = if slots.iter().all(|s| s.left()) {
        1.0
    } else if slots.iter().all(|s| s.right()) {
        -1.0
    } else {
        0.0
    };
    let step_y = if !slots.iter().any(|s| s.bottom()) {
        1.0
    } else if slots.iter().all(|s| s.bottom()) {
        -1.0
    } else {
        0.0
    };
    let mut dxs = vec![0.0];
    dxs.extend(
        meeting
            .iter()
            .flat_map(|m| [m.right + gap - glyph.left, m.left - gap - glyph.right])
            .filter(|d| d * step_x > 0.0),
    );
    let mut dys = vec![0.0];
    dys.extend(
        meeting
            .iter()
            .flat_map(|m| [m.bottom + gap - glyph.top, m.top - gap - glyph.bottom])
            .filter(|d| d * step_y > 0.0),
    );
    let b = Ink::new(
        kmin(room.left, glyph.left),
        kmin(room.top, glyph.top),
        kmax(room.right, glyph.right),
        kmax(room.bottom, glyph.bottom),
    );
    let mut moves: Vec<(f64, f64)> = dxs.iter().flat_map(|&dx| dys.iter().map(move |&dy| (dx, dy))).collect();
    moves.sort_by(|a, b| {
        (a.0.abs() + a.1.abs()).partial_cmp(&(b.0.abs() + b.1.abs())).unwrap_or(std::cmp::Ordering::Equal)
    });
    moves.into_iter().map(|(dx, dy)| glyph.moved(dx, dy)).find(|g| {
        g.left >= b.left
            && g.top >= b.top
            && g.right <= b.right
            && g.bottom <= b.bottom
            && !marks.iter().any(|m| m.meets(g, gap))
    })
}

fn out_of(glyph: &Ink, mark: &Mark<'_>, room: &Ink, edge: &Edge, gap: f64, share: f64, inward: f64) -> Ink {
    if !mark.ink.meets(glyph, gap) || mark.slot.side() {
        return mark.ink;
    }
    let s = mark.slot;
    let g = glyph.in_frame(s);
    let m = mark.ink.in_frame(s);
    let r = room.in_frame(s);
    let over = g.right + gap - m.left;
    let under = m.bottom - (g.top - gap);
    let most = |whole: f64, free: f64| free + at_least(whole - free, 0.0) * share;
    let ur = up_room(&m, s, edge);
    let upward = most(ur, at_least(kmin(m.top - r.top, ur), 0.0));
    let up = up_by(&m, s, edge, under, upward, inward);
    if s.centred() {
        return up.in_frame(s);
    }
    let sr = side_room(&m, s, edge);
    let side = side_by(&m, s, edge, over, most(sr, at_least(kmin(r.right - m.right, sr), 0.0)), inward);
    let up_clears = !up.meets(&g, gap);
    let side_clears = !side.meets(&g, gap);
    let moved = |i: &Ink| (i.left - m.left).abs() + (i.top - m.top).abs();
    let pick = if up_clears && side_clears {
        if moved(&side) < moved(&up) { side } else { up }
    } else if up_clears {
        up
    } else if side_clears {
        side
    } else if under - (m.top - up.top) <= over - (side.left - m.left) {
        up
    } else {
        side
    };
    pick.in_frame(s)
}

fn up_by(m: &Ink, slot: Slot, edge: &Edge, under: f64, upward: f64, inward: f64) -> Ink {
    if under <= upward {
        return m.moved(0.0, -under);
    }
    let e = edge.face.in_frame(slot);
    let most =
        if slot.centred() { 0.0 } else { at_least(kmin(inward, edge.radius(slot, true) - (e.right - m.right)), 0.0) };
    if most <= 0.0 {
        return m.moved(0.0, -upward);
    }
    let x = least_in(most, |x| up_room(&m.moved(-x, 0.0), slot, edge) >= under);
    let i = m.moved(-x, 0.0);
    i.moved(0.0, -kmin(under, up_room(&i, slot, edge)))
}

fn side_by(m: &Ink, slot: Slot, edge: &Edge, over: f64, side: f64, inward: f64) -> Ink {
    if over <= side {
        return m.moved(over, 0.0);
    }
    let e = edge.face.in_frame(slot);
    let most = at_least(kmin(inward, edge.radius(slot, true) - (m.top - e.top)), 0.0);
    if most <= 0.0 {
        return m.moved(side, 0.0);
    }
    let y = least_in(most, |y| side_room(&m.moved(0.0, y), slot, edge) >= over);
    let i = m.moved(0.0, y);
    i.moved(kmin(over, side_room(&i, slot, edge)), 0.0)
}

fn least_in(most: f64, ok: impl Fn(f64) -> bool) -> f64 {
    if ok(0.0) {
        return 0.0;
    }
    if !ok(most) {
        return most;
    }
    let (mut lo, mut hi) = (0.0, most);
    while hi - lo > OUT_PX {
        let d = (lo + hi) / 2.0;
        if ok(d) { hi = d } else { lo = d }
    }
    hi
}

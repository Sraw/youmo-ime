//! A desktop's candidate window: what is drawn where, and where the window goes. The platform measures text, draws the
//! [Op]s as they come and says what was clicked. In px of the screen; sizes told in dp are 1/96 of an inch.

use std::ops::Range;
use youmo_scene::engine::measure::TextMeasurer;
use youmo_scene::scene::{Op, TextOp};
use youmo_scene::shape::{PathOp, Rect, Shape};
use youmo_scene::theme::Argb;

/// The colours of a candidate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub text: Argb,
    pub label: Argb,
    /// Its comment and its reading.
    pub comment: Argb,
}

/// How the window looks; lengths in dp.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub paper: Argb,
    /// One px round the window, and between its parts.
    pub edge: Argb,
    pub radius: f64,
    /// Its blur and colour.
    pub shadow: Option<(f64, Argb)>,
    pub plain: Ink,
    /// The highlighted one's.
    pub chosen: Ink,
    pub fill: Option<Argb>,
    pub fill_radius: f64,
    /// Above the candidates: a mode's name, a notice, a card's lines.
    pub head: Argb,
    pub arrow: Argb,
    pub size: f64,
    pub weight: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub text: String,
    pub comment: String,
    /// One for each code point of `text`, empty for none.
    pub readings: Vec<String>,
    /// To read, not to click. In a card it is broken into as many rows as it takes.
    pub faint: bool,
}

/// What the window shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    /// A card's: the word it is of.
    pub title: String,
    /// Each a line of its own above the items, broken where it is too long.
    pub lines: Vec<String>,
    pub items: Vec<Item>,
    pub highlighted: Option<usize>,
    pub previous: bool,
    pub next: bool,
    pub vertical: bool,
    /// Room is kept for readings though none of the items has one, so the window's height stays as they come and go.
    pub reads: bool,
}

/// What a click there is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Item(usize),
    Previous,
    Next,
}

/// The window laid out: its own corner is (0, 0), and the shadow goes `margin` past it on each side.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub width: f64,
    pub height: f64,
    pub margin: f64,
    pub ops: Vec<Op>,
    pub targets: Vec<(Rect, Target)>,
}

impl Window {
    pub fn at(&self, x: f64, y: f64) -> Option<Target> {
        self.targets.iter().find(|(r, _)| r.contains(x, y)).map(|t| t.1)
    }
}

// dp, as Windows 11's own Chinese input method has them at 14 of text
const PAD: f64 = 4.0;
const CELL_SIDE: f64 = 12.0;
const CELL_TOP: f64 = 4.0;
const LABEL_GAP: f64 = 4.0;
const COMMENT_GAP: f64 = 6.0;
const COMMENT: f64 = 0.86;
const ARROW_CELL: f64 = 24.0;
const ARROW: f64 = 4.0;
const LINE_TOP: f64 = 3.0;

// in times the text's size
const WIDEST: f64 = 52.0;
const CARD_WIDEST: f64 = 24.0;
const CARD_LEAST: f64 = 12.0;

const TITLE: f64 = 1.2;
const BOLD: i32 = 600;
// of the character's size, as the phone's candidates have it, but never smaller than can be read
const READING: f64 = 0.5;
const READING_LEAST: f64 = 9.0;
const READING_GAP: f64 = 0.3;
const FAINT: i32 = 0x60;
// a line's height whatever characters it has
const FACE: &str = "中";
const CUT: &str = "…";
const ENDS: [char; 14] = ['。', '，', '、', '；', '：', '！', '？', '」', '』', '》', '”', '’', '）', '…'];

struct Pen<'a> {
    m: &'a dyn TextMeasurer,
    scale: f64,
    ops: Vec<Op>,
}

#[derive(Clone, Copy)]
struct Line {
    ascent: f64,
    descent: f64,
}

impl Line {
    fn height(&self) -> f64 {
        self.ascent + self.descent
    }
}

impl Pen<'_> {
    fn px(&self, dp: f64) -> f64 {
        (dp * self.scale).round()
    }

    fn line(&self, weight: i32, size: f64) -> Line {
        let m = self.m.measure(FACE, "", weight, size);
        Line { ascent: (-m.top).ceil(), descent: m.bottom.ceil() }
    }

    fn width(&self, text: &str, weight: i32, size: f64) -> f64 {
        if text.is_empty() { 0.0 } else { self.m.measure(text, "", weight, size).advance }
    }

    fn text(&mut self, text: &str, (x, baseline): (f64, f64), weight: i32, size: f64, color: Argb) {
        if text.is_empty() {
            return;
        }
        self.ops.push(Op::Text(TextOp {
            text: text.to_owned(),
            x,
            baseline,
            font: String::new(),
            weight,
            size,
            color,
            scale_x: 1.0,
            rotation: 0.0,
            letter_spacing: 0.0,
            stroke: None,
            shadow: None,
            part: None,
        }));
    }

    // as much of it as `most` has room for
    fn cut(&self, text: &str, weight: i32, size: f64, most: f64) -> String {
        if self.width(text, weight, size) <= most {
            return text.to_owned();
        }
        let ends: Vec<usize> = text.char_indices().map(|c| c.0).collect();
        if ends.is_empty() {
            return String::new();
        }
        let cut = |n: usize| format!("{}{CUT}", text[..ends[n]].trim_end());
        // the longest that fits, by halves
        let (mut fits, mut over) = (0, ends.len());
        while over - fits > 1 {
            let middle = (fits + over) / 2;
            if self.width(&cut(middle), weight, size) <= most { fits = middle } else { over = middle }
        }
        cut(fits)
    }

    // broken before the character that has no room
    fn broken(&self, text: &str, weight: i32, size: f64, most: f64) -> Vec<String> {
        let (mut out, mut now) = (Vec::new(), String::new());
        for c in text.chars() {
            now.push(c);
            if self.width(&now, weight, size) > most && now.chars().count() > 1 {
                now.pop();
                let mut next = if c == ' ' || c == '　' { String::new() } else { c.to_string() };
                // no line begins with a mark that ends something
                while next.starts_with(ENDS) && now.chars().count() > 1 {
                    next.insert(0, now.pop().unwrap_or_default());
                }
                out.push(std::mem::replace(&mut now, next).trim_end().to_owned());
            }
        }
        out.extend((!now.is_empty()).then_some(now));
        out
    }
}

/// A word's readings over its characters in one line: the characters side by side, the syllables a gap apart that is the
/// same all along and at least `gap`, each as near the middle of its character as that allows. `advances` of the
/// characters, `widths` of their readings (0: none). The line's width, where the characters begin, and each reading's
/// left, as Android's `ReadingLine` places them.
fn over(advances: &[f64], widths: &[f64], gap: f64) -> (f64, f64, Vec<f64>) {
    let text: f64 = advances.iter().sum();
    let read: Vec<usize> = (0..widths.len()).filter(|&i| widths[i] > 0.0).collect();
    let mut lefts = vec![0.0; advances.len()];
    if read.is_empty() {
        return (text, 0.0, lefts);
    }
    // how far each would start from the first's start to stand over its character: a straight line through those, its
    // slope the gap, fitted by least squares
    let (mut before, mut at, mut wanted) = (0.0, 0.0, Vec::new());
    for (advance, width) in advances.iter().zip(widths) {
        if *width > 0.0 {
            wanted.push(before + advance / 2.0 - at - width / 2.0);
            at += width;
        }
        before += advance;
    }
    let n = read.len() as f64;
    let middle = (n - 1.0) / 2.0;
    let mean = wanted.iter().sum::<f64>() / n;
    let spread: f64 = (0..read.len()).map(|k| (k as f64 - middle).powi(2)).sum();
    let along: f64 = wanted.iter().enumerate().map(|(k, w)| (k as f64 - middle) * (w - mean)).sum();
    let g = if read.len() < 2 { 0.0 } else { (along / spread).max(gap) };
    let line = at + g * (n - 1.0);
    let width = text.max(line);
    let begin = (width - text) / 2.0;
    let mut x = begin + (mean - g * middle).max(-begin).min(text + begin - line);
    for i in read {
        lefts[i] = x;
        x += widths[i] + g;
    }
    (width, begin, lefts)
}

// one item measured: its width without the cell's sides
struct Cell {
    label: String,
    text: String,
    comment: String,
    label_width: f64,
    text_width: f64,
    width: f64,
    read: Option<Read>,
}

enum Read {
    // over the characters: where they begin, each one's left, each reading's and its size
    Over { begin: f64, lefts: Vec<(String, f64)>, size: f64 },
    // zhuyin, upright to the right of each character: the character, its left, its column's and the reading
    Beside { of: Vec<(String, f64, f64, String)>, size: f64 },
}

fn zhuyin(reading: &str) -> bool {
    reading.chars().any(|c| ('ㄅ'..='ㄯ').contains(&c))
}

// longer is never shown whole, and each measuring of it is felt
const LONGEST: usize = 400;

// a line break or the like in a phrase is drawn as a space, Unicode's own two with the rest: DirectWrite breaks at them
fn plain(text: &str) -> String {
    let breaks = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    let mut chars = text.chars().map(|c| if breaks(c) { ' ' } else { c });
    let mut out: String = chars.by_ref().take(LONGEST).collect();
    out.extend(chars.next().map(|_| CUT));
    out
}

struct Sizes {
    text: f64,
    comment: f64,
    reading: f64,
    weight: i32,
    line: Line,
    // over the characters, for pinyin
    room: f64,
}

impl Sizes {
    fn cell(&self, p: &Pen) -> f64 {
        self.line.height() + self.room + 2.0 * p.px(CELL_TOP)
    }
}

impl Cell {
    fn new(p: &Pen, s: &Sizes, item: &Item, most: f64) -> Cell {
        let (label, text, comment) = (plain(&item.label), plain(&item.text), plain(&item.comment));
        let label_width = p.width(&label, s.weight, s.text);
        let gap = if label.is_empty() { 0.0 } else { p.px(LABEL_GAP) };
        let aside = p.width(&comment, s.weight, s.comment);
        let after = if comment.is_empty() { 0.0 } else { p.px(COMMENT_GAP) + aside };
        let left = most - label_width - gap;
        let read = reads(p, s, &text, &item.readings).filter(|r| r.0 + after <= left);
        // the comment goes before the candidate is cut
        let fits = read.is_some() || p.width(&text, s.weight, s.text) + after <= left;
        let (comment, after) = if fits { (comment, after) } else { (String::new(), 0.0) };
        let text = if fits { text } else { p.cut(&text, s.weight, s.text, left) };
        let (text_width, read) = match read {
            Some((width, read)) => (width, Some(read)),
            None => (p.width(&text, s.weight, s.text), None),
        };
        let width = (label_width + gap + text_width + after).ceil();
        Cell { label, text, comment, label_width: label_width + gap, text_width, width, read }
    }

    fn draw(&self, p: &mut Pen, s: &Sizes, ink: &Ink, (x, top): (f64, f64), labels: f64) {
        let baseline = top + p.px(CELL_TOP) + s.room + s.line.ascent;
        p.text(&self.label, (x, baseline), s.weight, s.text, ink.label);
        let x = x + self.label_width.max(labels);
        match &self.read {
            None => p.text(&self.text, (x, baseline), s.weight, s.text, ink.text),
            Some(Read::Over { begin, lefts, size }) => {
                p.text(&self.text, (x + begin, baseline), s.weight, s.text, ink.text);
                let over = baseline - s.line.ascent - p.line(s.weight, *size).descent / 2.0;
                for (reading, left) in lefts {
                    p.text(reading, (x + left, over), s.weight, *size, ink.comment);
                }
            }
            Some(Read::Beside { of, size }) => {
                for (character, left, column, reading) in of {
                    p.text(character, (x + left, baseline), s.weight, s.text, ink.text);
                    upright(p, s, reading, (x + column, baseline), *size, ink.comment);
                }
            }
        }
        let after = x + self.text_width + p.px(COMMENT_GAP);
        p.text(&self.comment, (after, baseline), s.weight, s.comment, ink.comment);
    }
}

// `readings` over or beside `text`, and the width that takes; None where there is none, or not of this text
fn reads(p: &Pen, s: &Sizes, text: &str, readings: &[String]) -> Option<(f64, Read)> {
    if readings.iter().all(String::is_empty) || text.chars().count() != readings.len() {
        return None;
    }
    let characters: Vec<String> = text.chars().map(String::from).collect();
    let advances: Vec<f64> = characters.iter().map(|c| p.width(c, s.weight, s.text)).collect();
    if readings.iter().any(|r| zhuyin(r)) {
        let column = p.width("ㄅ", s.weight, s.reading) * 1.5;
        let (mut x, mut of) = (0.0, Vec::new());
        for ((character, advance), reading) in characters.into_iter().zip(advances).zip(readings) {
            // one way to read it is what there is room for
            let reading = reading.split('/').next().unwrap_or_default().to_owned();
            let width = advance + if reading.is_empty() { 0.0 } else { column };
            of.push((character, x, x + advance, reading));
            x += width;
        }
        return Some((x, Read::Beside { of, size: s.reading }));
    }
    let widths: Vec<f64> = readings.iter().map(|r| p.width(r, s.weight, s.reading)).collect();
    let (width, begin, lefts) = over(&advances, &widths, READING_GAP * s.reading);
    let lefts = readings.iter().cloned().zip(lefts).filter(|r| !r.0.is_empty()).collect();
    Some((width, Read::Over { begin, lefts, size: s.reading }))
}

// ˊˇˋ beside the last symbol and ˙ over the first, as Taiwan's textbooks print it
fn upright(p: &mut Pen, s: &Sizes, reading: &str, (x, baseline): (f64, f64), size: f64, color: Argb) {
    const TONES: [char; 3] = ['ˊ', 'ˇ', 'ˋ'];
    let (tones, symbols): (Vec<char>, Vec<char>) = reading.chars().partition(|c| TONES.contains(c));
    if symbols.is_empty() {
        return;
    }
    let height = s.line.height();
    let step = (height / symbols.len() as f64).min(size * 1.1);
    let size = size.min(step);
    let mut y = baseline - s.line.ascent + (height - step * symbols.len() as f64) / 2.0 + size * 0.88;
    for c in &symbols {
        p.text(&c.to_string(), (x, y), s.weight, size, color);
        y += step;
    }
    if let Some(tone) = tones.first() {
        p.text(&tone.to_string(), (x + size, y - step * 1.5), s.weight, size, color);
    }
}

fn faint(c: Argb) -> Argb {
    Argb::of(c.alpha() * FAINT / 0xff, c.red(), c.green(), c.blue())
}

/// `page` laid out in no more than `most` px of width, `scale` px to a dp.
pub fn lay_out(page: &Page, look: &Look, m: &dyn TextMeasurer, scale: f64, most: f64) -> Window {
    let mut p = Pen { m, scale, ops: Vec::new() };
    let size = look.size * scale;
    let reading = (size * READING).max(READING_LEAST * scale);
    let above = page.reads || page.items.iter().any(|i| i.readings.iter().any(|r| !r.is_empty() && !zhuyin(r)));
    let room = if above { p.line(look.weight, reading).ascent.ceil() } else { 0.0 };
    let line = p.line(look.weight, size);
    let s = Sizes { text: size, comment: size * COMMENT, reading, weight: look.weight, line, room };
    let card = !page.title.is_empty();
    let pad = p.px(PAD);
    let side = p.px(CELL_SIDE);
    let widest = (if card { CARD_WIDEST } else { WIDEST }) * size;
    let most = (widest.min(most) - 2.0 * pad).max(side * 4.0).floor();

    let mut w = Window::default();
    let mut y = pad;
    let mut width = if card { (CARD_LEAST * size).min(most) } else { 0.0 };
    let title = p.cut(&plain(&page.title), BOLD, size * TITLE, most - 2.0 * side);
    if card {
        let l = p.line(BOLD, size * TITLE);
        width = width.max(p.width(&title, BOLD, size * TITLE) + 2.0 * side);
        y += p.px(LINE_TOP);
        p.text(&title, (pad + side, y + l.ascent), BOLD, size * TITLE, look.plain.text);
        y += l.height() + p.px(LINE_TOP);
    }
    let small = p.line(look.weight, s.comment);
    for line in page.lines.iter().filter(|l| !l.is_empty()) {
        for line in p.broken(&plain(line), look.weight, s.comment, most - 2.0 * side) {
            width = width.max((p.width(&line, look.weight, s.comment) + 2.0 * side).ceil());
            y += p.px(LINE_TOP);
            p.text(&line, (pad + side, y + small.ascent), look.weight, s.comment, look.head);
            y += small.height();
        }
    }
    if y > pad {
        y += p.px(LINE_TOP);
    }
    // the parts' rule goes over the whole width, which the items may widen
    let rule = (card && !page.items.is_empty()).then(|| {
        y += p.px(1.0) + p.px(PAD);
        (p.ops.len(), y - p.px(PAD) - p.px(1.0))
    });

    let turns = page.previous || page.next;
    let arrow = p.px(ARROW_CELL);
    // what is drawn in each row, and the item it is of
    let mut rows = Vec::new();
    for (i, item) in page.items.iter().enumerate() {
        if !(card && item.faint) {
            rows.push((i, item.clone()));
            continue;
        }
        for text in p.broken(&plain(&item.text), s.weight, s.text, most - 2.0 * side) {
            rows.push((i, Item { text, faint: true, ..Item::default() }));
        }
    }
    let cells: Vec<Cell> = rows.iter().map(|r| Cell::new(&p, &s, &r.1, most - 2.0 * side)).collect();
    let height = s.cell(&p);
    let vertical = page.vertical || card;
    let labels = if vertical { cells.iter().fold(0.0, |a: f64, c| a.max(c.label_width)) } else { 0.0 };
    let wide = |c: &Cell| c.width - c.label_width + c.label_width.max(labels) + 2.0 * side;
    // each item's left, width and row
    let (mut places, mut row, mut x) = (Vec::new(), 0, 0.0);
    for c in &cells {
        let wide = wide(c).min(most);
        if !places.is_empty() && (vertical || x + wide > most) {
            (row, x) = (row + 1, 0.0);
        }
        places.push((x, wide, row));
        x += wide;
        width = width.max(x);
    }
    if turns {
        if !places.is_empty() && (vertical || x + 2.0 * arrow > most) {
            (row, x) = (row + 1, 0.0);
        }
        width = width.max(x + 2.0 * arrow);
    }
    let width = width.ceil();

    let mut under = Vec::new();
    for (((i, item), c), &(x, wide, row)) in rows.iter().zip(&cells).zip(&places) {
        let wide = if vertical { width } else { wide };
        let top = y + row as f64 * height;
        let r = Rect::new(pad + x, top, pad + x + wide, top + height);
        let chosen = page.highlighted == Some(*i);
        if let (true, Some(color)) = (chosen, look.fill) {
            let round = (look.fill_radius * scale).min(height / 2.0);
            under.push(Op::Fill { shape: Shape::Rect(r, [round; 4]), color, less: None });
        }
        let ink = if chosen { look.chosen } else { look.plain };
        let ink = if item.faint { Ink { text: look.head, label: look.head, comment: look.head } } else { ink };
        c.draw(&mut p, &s, &ink, (pad + x + side, top), labels);
        if !item.faint {
            w.targets.push((r, Target::Item(*i)));
        }
    }
    let high = if places.is_empty() && !turns { 0.0 } else { row as f64 + 1.0 };
    if turns {
        let top = y + row as f64 * height;
        let left = pad + width - 2.0 * arrow;
        if !vertical && places.last().is_some_and(|l| l.2 == row) {
            let inset = p.px(CELL_TOP * 2.0);
            let line = Rect::new(left - p.px(1.0), top + inset, left, top + height - inset);
            p.ops.push(Op::Fill { shape: Shape::Rect(line, [0.0; 4]), color: look.edge, less: None });
        }
        let both = [(page.previous, Target::Previous, 1.0), (page.next, Target::Next, -1.0)];
        for (i, (there, target, way)) in both.into_iter().enumerate() {
            let r = Rect::new(left + i as f64 * arrow, top, left + (i + 1) as f64 * arrow, top + height);
            let color = if there { look.arrow } else { faint(look.arrow) };
            let (x, y, a) = (r.center_x(), r.center_y(), ARROW * scale);
            let points = vec![
                PathOp::MoveTo(x + way * a / 2.0, y - a),
                PathOp::LineTo(x - way * a / 2.0, y),
                PathOp::LineTo(x + way * a / 2.0, y + a),
            ];
            p.ops.push(Op::Stroke { shape: Shape::Path(points), width: (1.2 * scale).max(1.0), color });
            if there {
                w.targets.push((r, target));
            }
        }
    }
    w.width = width + 2.0 * pad;
    w.height = y + high * height + pad;
    if let Some((at, y)) = rule {
        let line = Rect::new(0.0, y, w.width, y + p.px(1.0));
        p.ops.insert(at, Op::Fill { shape: Shape::Rect(line, [0.0; 4]), color: look.edge, less: None });
    }

    let all = |inset: f64| {
        let round = (look.radius * scale).min(w.height / 2.0);
        Shape::Rect(Rect::new(inset, inset, w.width - inset, w.height - inset), [(round - inset).max(0.0); 4])
    };
    if let Some((blur, color)) = look.shadow.filter(|s| s.0 > 0.0 && !s.1.transparent()) {
        let blur = p.px(blur);
        w.margin = blur;
        w.ops.push(Op::Shadow { shape: all(0.0), blur, color });
    }
    w.ops.push(Op::Fill { shape: all(0.0), color: look.paper, less: None });
    if !look.edge.transparent() {
        let width = p.px(1.0).max(1.0);
        w.ops.push(Op::Stroke { shape: all(width / 2.0), width, color: look.edge });
    }
    w.ops.append(&mut under);
    w.ops.append(&mut p.ops);
    w
}

/// Where a window of `size` goes: under `line`, the text being typed, or over it where there is no room, `over` keeping
/// it there while it is up; past the line's end where there is room on neither side, so the line is never under it. On
/// `screen` and not under `cover`, a keyboard on the screen. Its left and top, and whether it is over the line.
pub fn place(
    (width, height): (f64, f64),
    line: &Rect,
    screen: &Rect,
    cover: Option<&Rect>,
    over: bool,
    gap: f64,
) -> (f64, f64, bool) {
    let within = |v: f64, Range { start, end }: Range<f64>, length: f64| v.min(end - length).max(start);
    let across = |x: f64| within(x, screen.left..screen.right, width);
    let free = |x: f64, y: f64| {
        let r = Rect::new(x, y, x + width, y + height);
        let hits = |o: &Rect| r.left < o.right && o.left < r.right && r.top < o.bottom && o.top < r.bottom;
        y >= screen.top && r.bottom <= screen.bottom && !hits(line) && !cover.is_some_and(hits)
    };
    let x = across(line.left);
    let (below, above) = (line.bottom + gap, line.top - gap - height);
    let sides = if over { [(above, true), (below, false)] } else { [(below, false), (above, true)] };
    if let Some(&(y, over)) = sides.iter().find(|s| free(x, s.0)) {
        return (x, y, over);
    }
    let y = within(line.top, screen.top..screen.bottom, height);
    for x in [line.right + gap, line.left - gap - width] {
        if x == across(x) && free(x, y) {
            return (x, y, false);
        }
    }
    let over = line.top - screen.top > screen.bottom - line.bottom;
    (x, within(if over { above } else { below }, screen.top..screen.bottom, height), over)
}

/// [lay_out] and [place]: a column with room on neither side of the line is laid out as rows.
#[allow(clippy::too_many_arguments)]
pub fn window(
    page: &Page,
    look: &Look,
    m: &dyn TextMeasurer,
    scale: f64,
    line: &Rect,
    screen: &Rect,
    cover: Option<&Rect>,
    over: bool,
) -> (Window, (f64, f64, bool)) {
    let gap = (GAP * scale).round();
    let least = cover.filter(|c| c.top >= line.bottom).map_or(screen.bottom, |c| c.top.min(screen.bottom));
    let room = (least - line.bottom).max(line.top - screen.top) - gap;
    let mut w = lay_out(page, look, m, scale, screen.width());
    if page.vertical && page.title.is_empty() && w.height > room {
        w = lay_out(&Page { vertical: false, ..page.clone() }, look, m, scale, screen.width());
    }
    let at = place((w.width, w.height), line, screen, cover, over, gap);
    (w, at)
}

// between the line and the window, dp
const GAP: f64 = 4.0;

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_scene::engine::measure::FixedMeasurer;

    const SCREEN: Rect = Rect::new(0.0, 0.0, 1280.0, 752.0);
    const WHITE: Argb = Argb(-1);
    const INK: Ink = Ink { text: Argb(0xff00_0001_u32 as i32), label: Argb(2), comment: Argb(3) };
    const CHOSEN: Ink = Ink { text: Argb(0xff00_0004_u32 as i32), label: Argb(5), comment: Argb(6) };

    fn look() -> Look {
        Look {
            paper: WHITE,
            edge: Argb(0x7f00_0000),
            radius: 8.0,
            shadow: Some((6.0, Argb(0x4000_0000))),
            plain: INK,
            chosen: CHOSEN,
            fill: Some(Argb(0x7f12_3456)),
            fill_radius: 4.0,
            head: Argb(0xff00_0007_u32 as i32),
            arrow: Argb(0xff00_0008_u32 as i32),
            size: 14.0,
            weight: 400,
        }
    }

    fn page(words: &[&str]) -> Page {
        let item = |(i, w): (usize, &&str)| Item { label: (i + 1).to_string(), text: w.to_string(), ..Item::default() };
        Page { items: words.iter().enumerate().map(item).collect(), highlighted: Some(0), ..Page::default() }
    }

    fn laid(page: &Page) -> Window {
        lay_out(page, &look(), &FixedMeasurer, 1.0, 1280.0)
    }

    fn texts(w: &Window) -> Vec<(&str, f64, f64)> {
        let texts = w.ops.iter().filter_map(|o| if let Op::Text(t) = o { Some(t) } else { None });
        texts.map(|t| (&*t.text, t.x, t.baseline)).collect()
    }

    fn items(w: &Window) -> Vec<Rect> {
        w.targets.iter().filter(|t| matches!(t.1, Target::Item(_))).map(|t| t.0).collect()
    }

    #[test]
    fn a_row_has_windows_own_spacing_at_its_size() {
        let w = laid(&page(&["你好", "你"]));
        // 1 at 4 + 12, its candidate 4 past it, the next number 24 past that
        assert_eq!(texts(&w), [("1", 16.0, 23.0), ("你好", 28.4, 23.0), ("2", 81.0, 23.0), ("你", 93.4, 23.0)]);
        assert_eq!((w.width, w.height), (124.0, 36.0));
        assert_eq!(items(&w), [Rect::new(4.0, 4.0, 69.0, 32.0), Rect::new(69.0, 4.0, 120.0, 32.0)]);
        assert_eq!((w.at(68.0, 10.0), w.at(70.0, 10.0)), (Some(Target::Item(0)), Some(Target::Item(1))));
        assert_eq!((w.at(1.0, 10.0), w.at(70.0, 33.0)), (None, None));
    }

    #[test]
    fn the_shadow_the_paper_and_the_highlight_are_under_the_words() {
        let w = laid(&page(&["你"]));
        assert_eq!(w.margin, 6.0);
        let order: Vec<u8> = w
            .ops
            .iter()
            .map(|o| match o {
                Op::Shadow { .. } => 0,
                Op::Fill { color: WHITE, .. } => 1,
                Op::Stroke { .. } => 2,
                Op::Fill { .. } => 3,
                _ => 4,
            })
            .collect();
        assert_eq!(order, [0, 1, 2, 3, 4, 4]);
        let colors: Vec<Argb> =
            w.ops.iter().filter_map(|o| if let Op::Text(t) = o { Some(t.color) } else { None }).collect();
        assert_eq!(colors, [CHOSEN.label, CHOSEN.text]);
    }

    #[test]
    fn at_twice_the_scale_all_is_twice_as_large() {
        let p = Page { previous: true, vertical: true, ..page(&["你好", "你"]) };
        let (one, two) = (laid(&p), lay_out(&p, &look(), &FixedMeasurer, 2.0, 2560.0));
        assert!((two.width - 2.0 * one.width).abs() <= 2.0 && (two.height - 2.0 * one.height).abs() <= 4.0);
        assert_eq!(two.margin, 12.0);
    }

    #[test]
    fn rows_break_before_a_candidate_with_no_room() {
        let long = "一二三四五六七八九十";
        let w = laid(&Page { next: true, ..page(&[long; 9]) });
        let cells = items(&w);
        assert!(w.width <= WIDEST * 14.0);
        assert_eq!(cells.iter().filter(|c| c.left == 4.0).count(), 3, "{cells:?}");
        assert!(cells.iter().all(|c| c.right <= w.width - PAD && c.bottom <= w.height - PAD));
        // on a narrow screen too, each alone
        let narrow = lay_out(&page(&[long; 3]), &look(), &FixedMeasurer, 1.0, 200.0);
        assert!(narrow.width <= 200.0 && items(&narrow).iter().all(|c| c.left == 4.0));
    }

    #[test]
    fn a_candidate_longer_than_the_window_is_cut_and_its_lines_are_one() {
        let phrase = "地址第一行\n".repeat(40);
        let w = laid(&page(&[&phrase]));
        let text = texts(&w)[1].0;
        assert!(text.ends_with(CUT) && !text.contains('\n') && text.chars().count() > 40, "{text}");
        assert_eq!(texts(&laid(&page(&["一\u{2028}二\u{2029}三"])))[1].0, "一 二 三");
        assert!(w.width <= WIDEST * 14.0);
        // a comment goes first
        let mut p = page(&["一二三"]);
        p.items[0].comment = "很长的注释".repeat(20);
        assert_eq!(texts(&laid(&p)).len(), 2);
    }

    #[test]
    fn a_column_lines_its_candidates_up_and_fills_its_width() {
        let mut p = Page { vertical: true, next: true, ..page(&["你", "你好啊"]) };
        p.items[1].label = "10".into();
        p.items[0].comment = "ni".into();
        let w = laid(&p);
        let t = texts(&w);
        assert_eq!(t[1].1, t[4].1);
        let cells = items(&w);
        assert_eq!((cells[0].width(), cells[0].top, cells[1].top), (w.width - 8.0, 4.0, 32.0));
        assert_eq!(cells[0].width(), cells[1].width());
        // the pages' arrows have a row of their own
        assert_eq!(w.height, 36.0 + 28.0 + 28.0);
    }

    #[test]
    fn both_arrows_show_where_one_turns_and_only_that_one_is_clicked() {
        let w = laid(&Page { next: true, ..page(&["你"]) });
        let arrows: Vec<Argb> = w
            .ops
            .iter()
            .filter_map(|o| match o {
                Op::Stroke { shape: Shape::Path(_), color, .. } => Some(*color),
                _ => None,
            })
            .collect();
        assert_eq!(arrows, [faint(look().arrow), look().arrow]);
        let turns: Vec<Target> = w.targets.iter().map(|t| t.1).filter(|t| !matches!(t, Target::Item(_))).collect();
        assert_eq!(turns, [Target::Next]);
        assert!(!laid(&page(&["你"])).ops.iter().any(|o| matches!(o, Op::Stroke { shape: Shape::Path(_), .. })));
    }

    #[test]
    fn a_notice_alone_and_one_over_candidates() {
        let w = laid(&Page { lines: vec!["全角".into()], ..Page::default() });
        assert_eq!(texts(&w).len(), 1);
        assert!(w.targets.is_empty() && w.height < 36.0);
        let mut p = page(&["你"]);
        p.lines = vec![String::new(), "快速输入".into()];
        let w = laid(&p);
        assert!(texts(&w)[0].2 < items(&w)[0].top);
    }

    #[test]
    fn a_card_has_its_word_its_lines_and_rows_to_click() {
        let mut p = page(&["固定首位", "说不出原因"]);
        p.items.iter_mut().for_each(|i| i.label.clear());
        p.items[1].faint = true;
        let card =
            Page { title: "银行".into(), lines: vec!["词库自带的顺序".repeat(8)], highlighted: None, ..p };
        let w = laid(&card);
        let t = texts(&w);
        assert_eq!(t[0].0, "银行");
        assert!(t.len() > 4 && w.width <= CARD_WIDEST * 14.0);
        assert_eq!(w.targets.len(), 1);
        assert_eq!(items(&w)[0].width(), w.width - 8.0);
    }

    #[test]
    fn what_a_card_says_is_read_to_its_end() {
        let says =
            ["以后打字、手写、语音、联想都不再出现「你好」。", "你在「记事本」里记住的词，最近在这串键下用过 12 次"];
        let mut items: Vec<Item> =
            says.iter().map(|s| Item { text: s.to_string(), faint: true, ..Item::default() }).collect();
        items.push(Item { text: "确定屏蔽".into(), ..Item::default() });
        let w = laid(&Page { title: "你好".into(), items, vertical: true, ..Page::default() });
        let drawn: String = texts(&w).iter().map(|t| t.0).collect();
        assert_eq!(drawn.replace(' ', ""), format!("你好{}确定屏蔽", says.concat()).replace(' ', ""));
        let widest =
            texts(&w).iter().map(|t| t.1 + FixedMeasurer.measure(t.0, "", 400, 14.0).advance).fold(0.0, f64::max);
        assert!(widest <= w.width, "{widest} {}", w.width);
        assert!(texts(&w).iter().all(|t| !t.0.starts_with(ENDS)), "{:?}", texts(&w));
        // the row under them is still its own item's, and under the last line
        let [(row, Target::Item(2))] = w.targets[..] else { panic!("{:?}", w.targets) };
        assert_eq!(row.bottom + 4.0, w.height);
    }

    #[test]
    fn a_phrase_without_end_is_not_measured_to_its_end_and_no_room_is_no_fault() {
        let long = "好".repeat(50_000);
        let drawn = laid(&Page { lines: vec![long.clone()], ..page(&[&long]) });
        let most = texts(&drawn).iter().map(|t| t.0.chars().count()).sum::<usize>();
        assert!(most < 1_000, "{most}");
        for (scale, width) in [(3.0, 0.0), (1.0, 0.0), (1.0, 1.0)] {
            lay_out(&Page { title: "好".into(), ..page(&["", "好"]) }, &look(), &FixedMeasurer, scale, width);
            lay_out(&page(&["", "好"]), &look(), &FixedMeasurer, scale, width);
        }
        // a label takes all the room and more, and its candidate has no text
        let mut none = page(&["", "好"]);
        none.items[0].label = "1".repeat(200);
        laid(&none);
    }

    #[test]
    fn pinyin_stands_over_its_characters_and_the_row_is_higher() {
        let mut p = page(&["你好", "你"]);
        p.items[0].readings = vec!["nǐ".into(), "hǎo".into()];
        let w = laid(&p);
        let t = texts(&w);
        assert_eq!((t[1].0, t[2].0, t[3].0), ("你好", "nǐ", "hǎo"));
        assert!(t[2].2 < t[1].2 && t[2].1 < t[3].1);
        let plain = laid(&page(&["你好", "你"]));
        assert!(w.height > plain.height);
        assert_eq!(t[5].2, t[1].2);
        assert_eq!(w.height, laid(&Page { reads: true, ..page(&["你好", "你"]) }).height);
        // of another text than the one shown: none
        p.items[0].readings.pop();
        assert_eq!(texts(&laid(&p)).len(), 4);
    }

    #[test]
    fn zhuyin_stands_beside_its_character() {
        let mut p = page(&["你好"]);
        p.items[0].readings = vec!["ㄋㄧˇ".into(), "˙ㄏㄠ".into()];
        let w = laid(&p);
        let t = texts(&w);
        let x = |c: &str| t.iter().find(|t| t.0 == c).unwrap().1;
        assert!(x("你") < x("ㄋ") && x("ㄋ") == x("ㄧ") && x("ㄧ") < x("ˇ") && x("ˇ") < x("好"));
        assert_eq!(w.height, laid(&page(&["你好"])).height);
    }

    #[test]
    fn readings_wider_than_their_characters_widen_the_word_on_both_sides() {
        assert_eq!(over(&[10.0, 10.0], &[0.0, 0.0], 2.0), (20.0, 0.0, vec![0.0, 0.0]));
        let (width, begin, lefts) = over(&[10.0, 10.0], &[14.0, 14.0], 2.0);
        assert_eq!((width, begin), (30.0, 5.0));
        assert_eq!(lefts, [0.0, 16.0]);
        let (width, begin, lefts) = over(&[10.0, 10.0, 10.0], &[6.0, 0.0, 6.0], 2.0);
        assert_eq!((width, begin, lefts), (30.0, 0.0, vec![2.0, 0.0, 22.0]));
    }

    const SIZE: (f64, f64) = (300.0, 36.0);

    fn put(line: Rect, over: bool) -> (f64, f64, bool) {
        place(SIZE, &line, &SCREEN, None, over, 4.0)
    }

    #[test]
    fn it_is_under_the_line_and_over_it_where_the_screen_ends() {
        let line = |x: f64, y: f64| Rect::new(x, y, x + 40.0, y + 20.0);
        assert_eq!(put(line(100.0, 100.0), false), (100.0, 124.0, false));
        assert_eq!(put(line(1200.0, 100.0), false), (980.0, 124.0, false));
        assert_eq!(put(line(-30.0, 100.0), false), (0.0, 124.0, false));
        assert_eq!(put(line(100.0, 720.0), false), (100.0, 680.0, true));
        // once over it stays, though its size changes
        assert_eq!(put(line(100.0, 600.0), true), (100.0, 560.0, true));
        assert_eq!(put(line(100.0, 10.0), true), (100.0, 34.0, false));
    }

    #[test]
    fn with_no_room_over_or_under_it_is_beside_the_line() {
        let tall = Rect::new(100.0, 20.0, 400.0, 740.0);
        assert_eq!(put(tall, false), (404.0, 20.0, false));
        let right = Rect::new(900.0, 20.0, 1200.0, 740.0);
        assert_eq!(put(right, false), (596.0, 20.0, false));
        // the line is the whole screen: on it, all the same
        let (x, y, _) = put(SCREEN, false);
        assert!(x >= 0.0 && y >= 0.0 && y + SIZE.1 <= SCREEN.bottom);
    }

    #[test]
    fn it_keeps_out_from_under_the_keyboard_on_the_screen() {
        let keyboard = Rect::new(0.0, 452.0, 1280.0, 752.0);
        let line = Rect::new(100.0, 420.0, 140.0, 440.0);
        assert_eq!(place(SIZE, &line, &SCREEN, Some(&keyboard), false, 4.0), (100.0, 380.0, true));
    }

    #[test]
    fn a_column_with_no_room_is_rows_instead() {
        let p = Page { vertical: true, ..page(&["你"; 9]) };
        let at = |line: &Rect, screen: &Rect| window(&p, &look(), &FixedMeasurer, 1.0, line, screen, None, false).0;
        let line = Rect::new(10.0, 100.0, 50.0, 120.0);
        assert!(at(&line, &SCREEN).height > 200.0);
        assert!(at(&line, &Rect::new(0.0, 0.0, 1280.0, 240.0)).height < 100.0);
    }
}

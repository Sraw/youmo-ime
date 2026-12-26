//! Kotlin `Content`, `KeyContent`, `MarkDrawn`, `Looks` and `Measured`: what a key shows, measured and placed.
use super::drawn::{Drawn, Part, PlacedIcon, PlacedText};
use super::env::Env;
use super::expand::{ExpandedKey, shows_nine_ones_marks};
use super::faces::FaceGeometry;
use super::mark_content::MarkContent;
use super::measure::{IconSizes, TextMeasurer, TextMetrics};
use super::scripts;
use crate::clusters::cluster_ends;
use crate::icons;
use crate::keys::KeyId;
use crate::kt::{OMap, oget, same};
use crate::layout::model::Text;
use crate::rules::key_mark_yield::{self as yield_, Edge};
use crate::rules::key_marks::{self, At, Placed, Slot};
use crate::rules::key_names::PANEL_LOCK;
use crate::rules::screen_shape;
use crate::scene::{KeyState, MarkFate};
use crate::shape::{Rect, Shape, kmax, kmin};
use crate::theme::cascade::TextLook;
use crate::theme::values::{self, Shown};
use std::cell::Cell;

#[derive(Clone, Debug)]
pub struct UserWay {
    pub up: bool,
    /// Left or right: not told among the fates, which are up's and down's.
    pub side: bool,
    pub fate: MarkFate,
}

#[derive(Clone, Debug)]
pub struct MarkDrawn {
    pub drawn: Drawn,
    pub slot: Slot,
    pub drop: i32,
    pub top: f64,
    pub way: Option<UserWay>,
    pub text: bool,
    /// A left or right mark with nothing shorter to step down to: it shrinks further at its side instead.
    pub last: bool,
}

impl MarkDrawn {
    pub fn user(&self) -> bool {
        self.way.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GlyphClass {
    Main,
    Icon,
    Label,
}

#[derive(Clone, Debug)]
pub struct KeyContent {
    pub glyph: Option<Drawn>,
    pub marks: Vec<MarkDrawn>,
    pub room: Rect,
    pub glyph_class: Option<GlyphClass>,
    pub baseline: f64,
    pub yields: bool,
    pub edge: Edge,
    pub anchor: Option<(f64, f64)>,
    pub own: bool,
}

/// Kotlin `Looks`: a key's text looks by part.
pub struct Looks<'a> {
    pub of: Box<dyn Fn(Part) -> TextLook<'a> + 'a>,
}

impl<'a> Looks<'a> {
    pub fn label(&self) -> TextLook<'a> {
        (self.of)(Part::Label)
    }
    pub fn icon(&self) -> TextLook<'a> {
        (self.of)(Part::Icon)
    }
    pub fn badge(&self) -> TextLook<'a> {
        (self.of)(Part::Badge)
    }
    pub fn mark(&self) -> TextLook<'a> {
        (self.of)(Part::Mark)
    }
    pub fn shortcut(&self) -> TextLook<'a> {
        (self.of)(Part::Shortcut)
    }
    pub fn hint(&self) -> TextLook<'a> {
        (self.of)(Part::Hint)
    }
}

pub const DEFAULT_TEXT_DP: f64 = 23.0;

// between two marks' inks, of the text's size: `:;~^` in their own boxes run together
const LEAST_GAP: f64 = 0.3;
const SIDE_ELLIPSIS: &str = "…";

/// Unicode's Spacing Modifier Letters, the tone marks among them.
const MODIFIERS: std::ops::RangeInclusive<char> = '\u{02B0}'..='\u{02FF}';

/// The five strokes as the stroke keys write them.
const STROKES: &str = "一丨丿丶乛";

pub const BOLD: i32 = 700;
pub const ICON_WITH_LABEL_DP: f64 = 13.0;
pub const BADGE_DP: f64 = 15.0;
pub const BADGE_GAP_DP: f64 = 3.0;
pub const SYMBOL_DP: f64 = 10.666667;
pub const SYMBOL_SIDE_DP: f64 = 4.0;
pub const BELOW_DP: f64 = 2.0;
pub const SHORTCUT_ICON_DP: f64 = 11.0;
pub const SHORTCUT_ICON_COMPACT_DP: f64 = 8.0;
pub const SHORTCUT_TEXT_DP: f64 = 9.0;
pub const SHORTCUT_TEXT_SHARE: f64 = 0.45;
pub const LEAST_NAME_SQUEEZE: f64 = 0.65;
pub const MIDDLE_GAP_DP: f64 = 1.0;
pub const SHORTCUT_SIDE_DP: f64 = 3.0;
pub const SHORTCUT_SIDE_COMPACT_DP: f64 = 2.0;
pub const SHORTCUT_EDGE_DP: f64 = 2.0;
pub const SHORTCUT_EDGE_COMPACT_DP: f64 = 1.0;
pub const ROOM_H_DP: f64 = 2.0;
pub const ROOM_V_DP: f64 = 1.0;
pub const MARK_EDGE_DP: f64 = 0.25;
pub const ROOTS_LINES_SCALE: f64 = 0.55;
pub const LINES_SCALE: f64 = 0.5;
pub const ROOTS_INSET_DP: f64 = 6.0;
const ROOTS_MIN_FIT: f64 = 0.1;
pub const RETURN_TEXT_DP: f64 = 16.0;
const FUNCTION_KINDS: [&str; 3] = ["function", "enter", "space"];
const HALF_PX: f64 = 0.5;
const PORTRAIT_PADS: (f64, f64) = (4.0, 8.0);
const LANDSCAPE_PADS: (f64, f64) = (2.0, 4.0);

fn return_action(icon: &str) -> Option<&'static str> {
    Some(match icon {
        "enter" => "newline",
        "send" => "send",
        "search" => "search",
        "go" => "go",
        "next" => "next",
        "done" => "done",
        _ => return None,
    })
}

/// Kotlin data class `Box ==`.
pub fn same_rect(a: &Rect, b: &Rect) -> bool {
    same(a.left, b.left) && same(a.top, b.top) && same(a.right, b.right) && same(a.bottom, b.bottom)
}

fn to_ink(b: &Rect) -> yield_::Ink {
    yield_::Ink::new(b.left, b.top, b.right, b.bottom)
}

#[derive(Clone, Debug)]
pub struct Run {
    pub text: String,
    pub font: String,
    pub offset: f64,
}

/// Kotlin `Content.Measured`.
#[derive(Clone, Debug)]
pub struct Measured {
    pub text: String,
    pub m: TextMetrics,
    pub size: f64,
    pub font: String,
    pub weight: i32,
    pub scale_x: f64,
    pub spacing: f64,
    pub runs: Vec<Run>,
    pub bx: Rect,
}

impl Measured {
    pub fn new(
        text: &str,
        m: TextMetrics,
        size: f64,
        font: &str,
        weight: i32,
        scale_x: f64,
        spacing: f64,
        runs: Option<Vec<Run>>,
    ) -> Measured {
        let mut chars = text.chars();
        let bx = match (chars.next(), chars.next()) {
            // fonts set a tone mark (ˉ ˊ ˇ ˋ ˙) high, over a letter, and a stroke where it falls in a character: alone, centred by its
            // ink; none measured (a font without the glyph) keeps the font's extent, as any character's
            (Some(c), None) if (MODIFIERS.contains(&c) || STROKES.contains(c)) && m.ink.bottom > m.ink.top => {
                Rect::new(m.ink.left * scale_x, m.ink.top, m.ink.right * scale_x, m.ink.bottom)
            }
            (Some(_), None) => Rect::new(m.ink.left * scale_x, m.top, m.ink.right * scale_x, m.bottom),
            _ => Rect::new(0.0, m.top, m.advance.ceil() * scale_x, m.bottom),
        };
        let runs = runs.unwrap_or_else(|| vec![Run { text: text.into(), font: font.into(), offset: 0.0 }]);
        Measured { text: text.into(), m, size, font: font.into(), weight, scale_x, spacing, runs, bx }
    }

    pub fn squeezed(&self, max: f64) -> Measured {
        if self.bx.width() <= max || self.bx.width() <= 0.0 {
            return self.clone();
        }
        Measured::new(
            &self.text,
            self.m,
            self.size,
            &self.font,
            self.weight,
            self.scale_x * max / self.bx.width(),
            self.spacing,
            Some(self.runs.clone()),
        )
    }

    pub fn at(&self, cx: f64, cy: f64, part: Part) -> Drawn {
        let b = self.bx;
        self.in_box(
            &Rect::new(cx - b.width() / 2.0, cy - b.height() / 2.0, cx + b.width() / 2.0, cy + b.height() / 2.0),
            part,
        )
    }

    pub fn in_box(&self, b: &Rect, part: Part) -> Drawn {
        self.from(b.left - self.bx.left, b.top - self.bx.top, part)
    }

    pub fn from(&self, x: f64, baseline: f64, part: Part) -> Drawn {
        let i = self.m.ink;
        let ink =
            Rect::new(i.left * self.scale_x + x, i.top + baseline, i.right * self.scale_x + x, i.bottom + baseline);
        let texts = self
            .runs
            .iter()
            .map(|r| PlacedText {
                text: r.text.clone(),
                x: x + r.offset * self.scale_x,
                baseline,
                size: self.size,
                scale_x: self.scale_x,
                font: r.font.clone(),
                weight: self.weight,
                part,
                spacing: self.spacing,
            })
            .collect();
        Drawn { texts, icons: Vec::new(), ink }
    }
}

// A layout, a theme and a backup may be a stranger's, and iOS draws each character as its outline, up to 54 KB of a
// keyboard's 60 to 70 MB. The app's own boards have 62 characters of labels at most; one squeezed past these is a smudge.
const DRAWN: usize = 500;
/// The most characters drawn of one text.
pub const DRAWN_TEXT: usize = 64;

/// The most characters of each of a board's labels, by their lengths, that together come to no more than [DRAWN]; one at
/// least. Marks are not counted: they are a few characters, and one without room is not drawn.
pub fn share(labels: &[usize]) -> usize {
    let all = |most: usize| labels.iter().map(|n| *n.min(&most)).sum::<usize>();
    (1..=DRAWN_TEXT).rev().find(|most| all(*most) <= DRAWN).unwrap_or(1)
}

/// [text] to its [most]th character, an emoji of several whole where another stands before it.
pub fn readable(text: &str, most: usize) -> &str {
    let Some((end, next)) = text.char_indices().nth(most) else { return text };
    let cut = &text[..end + next.len_utf8()];
    &text[..cluster_ends(cut).into_iter().rev().find(|e| *e <= end).unwrap_or(end)]
}

/// Kotlin `Content.measure`: a text cut in runs by script, each measured in its font.
pub fn measure(measurer: &dyn TextMeasurer, text: &str, look: &TextLook<'_>, weight: i32, size: f64) -> Measured {
    let spacing = look.letter_spacing();
    let font = look.font();
    let runs = scripts::runs(text, &font, look.font_han().as_deref(), look.font_latin().as_deref());
    if runs.len() == 1 {
        let f = &runs[0].1;
        return Measured::new(
            text,
            measurer.measure_spaced(text, f, weight, size, spacing),
            size,
            f,
            weight,
            1.0,
            spacing,
            None,
        );
    }
    let mut pen = 0.0;
    let mut ink: Option<Rect> = None;
    let (mut top, mut bottom) = (0.0, 0.0);
    let mut placed = Vec::new();
    for (t, f) in runs {
        let m = measurer.measure_spaced(&t, &f, weight, size, spacing);
        let i = m.ink.moved(pen, 0.0);
        ink = Some(ink.map_or(i, |x| x.union(&i)));
        top = kmin(top, m.top);
        bottom = kmax(bottom, m.bottom);
        placed.push(Run { text: t, font: f, offset: pen });
        pen += m.advance;
    }
    Measured::new(
        text,
        TextMetrics { advance: pen, ink: ink.expect("a run"), top, bottom },
        size,
        &font,
        weight,
        1.0,
        spacing,
        Some(placed),
    )
}

/// Marks in a row with one gap between their inks, the mean of those they would have as a text: a full-width mark sits
/// left in its box.
fn evenly(measurer: &dyn TextMeasurer, marks: &[String], look: &TextLook<'_>, weight: i32, size: f64) -> Measured {
    let each: Vec<Measured> = marks.iter().map(|m| measure(measurer, m, look, weight, size)).collect();
    // one the font shows nothing of keeps its box
    let ink = |x: &Measured| {
        let i = x.m.ink;
        if i.right > i.left { i } else { Rect::new(0.0, x.m.top, x.m.advance, x.m.bottom) }
    };
    let (first, last) = (each.first().expect("a mark"), each.last().expect("a mark"));
    let boxes: f64 = each.iter().map(|x| x.m.advance).sum();
    let inks: f64 = each.iter().map(|x| ink(x).width()).sum();
    let gaps = boxes - ink(first).left - (last.m.advance - ink(last).right) - inks;
    let gap = kmax(gaps / kmax(1.0, each.len() as f64 - 1.0), size * LEAST_GAP);
    let (mut pen, mut runs) = (0.0, Vec::new());
    let mut whole: Option<Rect> = None;
    for x in &each {
        let i = ink(x);
        let at = pen - i.left;
        runs.extend(x.runs.iter().map(|r| Run { offset: at + r.offset, ..r.clone() }));
        whole = Some(whole.map_or(i.moved(at, 0.0), |w| w.union(&i.moved(at, 0.0))));
        pen += i.width() + gap;
    }
    let top = each.iter().map(|x| x.m.top).fold(0.0, kmin);
    let bottom = each.iter().map(|x| x.m.bottom).fold(0.0, kmax);
    let m = TextMetrics { advance: pen - gap, ink: whole.expect("a mark"), top, bottom };
    Measured::new(&marks.concat(), m, size, &look.font(), weight, 1.0, look.letter_spacing(), Some(runs))
}

struct Shows {
    label: Option<String>,
    icon: Option<String>,
    text_size: Option<f64>,
    own: bool,
}

struct Placing<'l> {
    content: Rect,
    cy: f64,
    align: String,
    look: TextLook<'l>,
    corner: f64,
    ink_name: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    fn side(self) -> bool {
        matches!(self, Dir::Left | Dir::Right)
    }
    fn key(self) -> &'static str {
        match self {
            Dir::Up => "up",
            Dir::Down => "down",
            Dir::Left => "left",
            Dir::Right => "right",
        }
    }
}

#[derive(Clone)]
struct Way {
    dir: Dir,
    symbol: Option<String>,
    shortcut: Option<MarkContent>,
    user: bool,
}

pub struct Content<'a> {
    pub env: &'a Env,
    pub measurer: &'a dyn TextMeasurer,
    pub icons: &'a dyn IconSizes,
    pub themed: Vec<String>,
    /// The most characters drawn of a text, for a board's labels to come to no more than [DRAWN] ([share]).
    pub most: Cell<usize>,
    d: f64,
    text_scale: f64,
}

impl<'a> Content<'a> {
    pub fn new(
        env: &'a Env,
        measurer: &'a dyn TextMeasurer,
        icons: &'a dyn IconSizes,
        themed: Vec<String>,
    ) -> Content<'a> {
        Content {
            env,
            measurer,
            icons,
            themed,
            most: Cell::new(DRAWN_TEXT),
            d: env.density,
            text_scale: screen_shape::text_scale(env.compact, env.floating),
        }
    }

    pub fn of(
        &self,
        key: &ExpandedKey,
        cell: &Rect,
        content: &Rect,
        looks: &Looks<'_>,
        face: Option<&FaceGeometry>,
        snap: bool,
        short: &OMap<i32, i32>,
        states: &[&Looks<'_>],
    ) -> KeyContent {
        let d = self.d;
        let compact_scale = if self.env.compact { key.attrs.compact_text_scale.unwrap_or(1.0) } else { 1.0 };
        let label_look = looks.label();
        let hidden = label_look.hidden();
        let marks = self.with_lock(key, self.marks(key, cell, content, looks, hidden, snap, short), content, snap);
        let below = marks.iter().find(|m| m.slot == Slot::Below);
        let shows = self.shows(key, looks);
        let measured = shows.label.as_ref().filter(|t| !t.is_empty()).map(|text| {
            let size =
                shows.text_size.unwrap_or(DEFAULT_TEXT_DP) * d * self.text_scale * compact_scale * label_look.scale();
            let weight = if key.attrs.bold == Some(true) { BOLD } else { label_look.weight() };
            let marks = &self.env.marks.nine_one;
            if shows_nine_ones_marks(&key.attrs) && *text == marks.concat() {
                return evenly(self.measurer, marks, &label_look, weight, size);
            }
            self.measure(text, &label_look, weight, size)
        });
        let label = measured.clone().filter(|_| !hidden);
        let roots = matches!(&key.attrs.label, Some(Text::Binding { name, .. }) if name == "root");
        let lines = label.as_ref().is_some_and(|l| l.text.contains('\n'));
        let root_lines = roots && lines;
        let icon = shows.icon.clone().filter(|_| !hidden);
        let badge = key.badge.clone();
        let cy = match below {
            Some(b) => (content.top + b.top) / 2.0,
            None => content.center_y(),
        };
        let align = if !roots && !lines && (label.is_none() || icon.is_none()) {
            label_look.align()
        } else {
            values::CENTER.into()
        };
        let placing = Placing {
            content: *content,
            cy,
            align,
            look: looks.label(),
            corner: corner(content, face),
            ink_name: icon.as_ref().and_then(|i| self.icon_every_state(key, looks, states, i)),
        };
        let (glyph, anchor) =
            self.glyph(badge.as_deref(), measured.as_ref(), label.as_ref(), icon.as_deref(), roots, &placing);
        let room = content.inset(ROOM_H_DP * d, ROOM_V_DP * d, ROOM_H_DP * d, ROOM_V_DP * d);
        let glyph_class =
            if glyph.is_none() || root_lines { None } else { Some(glyph_class(key, lines, icon.is_some())) };
        let edge = self.edge(content, face, snap);
        let baseline = glyph.as_ref().and_then(|g| g.texts.first()).map_or(0.0, |t| t.baseline);
        KeyContent {
            glyph,
            marks,
            room,
            glyph_class,
            baseline,
            yields: !root_lines,
            edge,
            anchor,
            own: (shows.own || lines) && glyph_class.is_some(),
        }
    }

    fn edge(&self, content: &Rect, face: Option<&FaceGeometry>, snap: bool) -> Edge {
        let radii = match face.map(|f| &f.pressed) {
            Some(Shape::Rect(b, r)) if same_rect(b, content) => *r,
            _ => [0.0; 4],
        };
        let line = face.map_or(0.0, |f| f.border);
        let within = if snap { *content } else { content.inset(HALF_PX, HALF_PX, HALF_PX, HALF_PX) };
        let half = kmin(within.width(), within.height()) / 2.0;
        Edge {
            face: to_ink(&within),
            radii: if snap { radii } else { radii.map(|r| kmin(r, half)) },
            floor: MARK_EDGE_DP * self.d + line,
            line,
        }
    }

    /// Kotlin `Content.icon`: the icon a key draws by its look (a theme's return icon by the field's action).
    pub fn icon(&self, key: &ExpandedKey, looks: &Looks<'_>, drawn: &str) -> String {
        let returned = if returns(key) {
            return_action(&self.env.texts.return_icon).and_then(|a| looks.icon().return_icon(a))
        } else {
            None
        };
        match returned {
            Some(Shown::Icon(n)) => n,
            None | Some(Shown::ImeName) => looks.icon().content().unwrap_or_else(|| drawn.to_string()),
            _ => drawn.to_string(),
        }
    }

    fn icon_every_state(
        &self,
        key: &ExpandedKey,
        looks: &Looks<'_>,
        states: &[&Looks<'_>],
        name: &str,
    ) -> Option<String> {
        let mut names: Vec<String> = Vec::new();
        let all = states.iter().map(|l| self.icon(key, l, name)).chain(std::iter::once(self.icon(key, looks, name)));
        for n in all {
            if !names.contains(&n) {
                names.push(n);
            }
        }
        (names.len() == 1).then(|| names.remove(0))
    }

    fn shows(&self, key: &ExpandedKey, looks: &Looks<'_>) -> Shows {
        let shown = if key.attrs.role.as_deref() == Some("space") {
            looks.label().space_content()
        } else if returns(key) {
            return_action(&self.env.texts.return_icon).and_then(|a| looks.icon().return_icon(a))
        } else {
            None
        };
        match shown {
            None | Some(Shown::ImeName) => {
                Shows { label: key.label.clone(), icon: key.icon.clone(), text_size: key.attrs.text_size, own: false }
            }
            Some(Shown::None) => Shows { label: None, icon: None, text_size: None, own: false },
            Some(Shown::Text(t)) => Shows {
                label: Some(t),
                icon: None,
                text_size: if key.attrs.role.as_deref() == Some("enter") {
                    Some(RETURN_TEXT_DP)
                } else {
                    key.attrs.text_size
                },
                own: true,
            },
            Some(Shown::Icon(n)) => Shows { label: None, icon: Some(n), text_size: None, own: false },
        }
    }

    fn ink(&self, i: &PlacedIcon, ink_name: Option<&str>) -> Rect {
        ink_name.filter(|n| !self.themed.iter().any(|t| t == n)).and_then(icons::ink).map_or(i.bx, |k| k.of(&i.bx))
    }

    fn icon_drawn(&self, i: PlacedIcon, ink_name: Option<&str>) -> Drawn {
        let ink = self.ink(&i, ink_name);
        Drawn { texts: Vec::new(), icons: vec![i], ink }
    }

    fn placed(&self, p: &Placing<'_>, w: f64, h: f64) -> ((f64, f64), Option<(f64, f64)>) {
        let c = &p.content;
        match p.align.as_str() {
            values::TOP_LEFT => {
                let left = c.left + kmax(SYMBOL_SIDE_DP * self.d, p.corner);
                let top = c.top + p.corner;
                ((left + w / 2.0, top + h / 2.0), Some((left, top)))
            }
            values::TOP_CENTER => ((c.center_x(), c.top + h / 2.0), Some((c.center_x(), c.top))),
            _ => ((c.center_x(), p.cy), None),
        }
    }

    fn icon_dp(&self, name: &str) -> (f64, f64) {
        let (w, h) = self.icons.dp(name);
        (w * self.d, h * self.d)
    }

    fn glyph(
        &self,
        badge: Option<&str>,
        measured: Option<&Measured>,
        label: Option<&Measured>,
        icon: Option<&str>,
        roots: bool,
        p: &Placing<'_>,
    ) -> (Option<Drawn>, Option<(f64, f64)>) {
        let d = self.d;
        let content = &p.content;
        if let Some(b) = badge {
            let lone = icon.filter(|_| measured.is_none());
            let (w, h) = self.badged_size(measured, lone);
            let (c, anchor) = self.placed(p, w, h);
            return (Some(self.badged(b, measured, label, lone, c, p.ink_name.as_deref())), anchor);
        }
        match (label, icon) {
            (Some(label), Some(icon)) => {
                let icon_size = ICON_WITH_LABEL_DP * d;
                let (label_pad, icon_pad) = if self.env.landscape { LANDSCAPE_PADS } else { PORTRAIT_PADS };
                let t =
                    label.at(content.center_x(), content.bottom - label_pad * d - label.bx.height() / 2.0, Part::Label);
                let top = content.top + icon_pad * d;
                let i = PlacedIcon {
                    name: icon.into(),
                    bx: Rect::new(
                        content.center_x() - icon_size / 2.0,
                        top,
                        content.center_x() + icon_size / 2.0,
                        top + icon_size,
                    ),
                    part: Part::Icon,
                };
                let ink = t.ink.union(&self.ink(&i, p.ink_name.as_deref()));
                (Some(Drawn { texts: t.texts, icons: vec![i], ink }), None)
            }
            (Some(label), None) if roots || label.text.contains('\n') => {
                (Some(self.lines(label, &p.look, content, p.cy, roots)), None)
            }
            (Some(label), None) => {
                let (c, anchor) = self.placed(p, label.bx.width(), label.bx.height());
                (Some(label.at(c.0, c.1, Part::Label)), anchor)
            }
            (None, Some(icon)) => {
                let (w, h) = self.icon_dp(icon);
                let (c, anchor) = self.placed(p, w, h);
                let i = PlacedIcon {
                    name: icon.into(),
                    bx: Rect::new(c.0 - w / 2.0, c.1 - h / 2.0, c.0 + w / 2.0, c.1 + h / 2.0),
                    part: Part::Icon,
                };
                (Some(self.icon_drawn(i, p.ink_name.as_deref())), anchor)
            }
            (None, None) => (None, None),
        }
    }

    fn lines(&self, m: &Measured, look: &TextLook<'_>, content: &Rect, cy: f64, roots: bool) -> Drawn {
        let d = self.d;
        let lines: Vec<&str> = m.text.split('\n').collect();
        let sizes: Vec<f64> = (0..lines.len())
            .map(|i| {
                if roots {
                    if lines.len() > 1 { m.size * ROOTS_LINES_SCALE } else { m.size }
                } else if i > 0 {
                    m.size * LINES_SCALE
                } else {
                    m.size
                }
            })
            .collect();
        let at: Vec<Measured> =
            lines.iter().enumerate().map(|(i, l)| self.measure(l, look, m.weight, sizes[i])).collect();
        let wide = at.iter().map(|x| x.m.advance).reduce(kmax).expect("a line");
        let mut tall = 0.0;
        for x in &at {
            tall += x.m.bottom - x.m.top;
        }
        let room_x = kmax(0.0, content.width() - 2.0 * ROOTS_INSET_DP * d);
        let fit = kmin(
            kmin(1.0, if wide > 0.0 { room_x / wide } else { 1.0 }),
            if tall > 0.0 { content.height() / tall } else { 1.0 },
        );
        let scale = if fit < 1.0 { if fit > 0.0 { fit } else { ROOTS_MIN_FIT } } else { 1.0 };
        let ms: Vec<Measured> = if scale == 1.0 {
            at
        } else {
            lines.iter().enumerate().map(|(i, l)| self.measure(l, look, m.weight, sizes[i] * scale)).collect()
        };
        let mut sum = 0.0;
        for x in &ms {
            sum += x.m.bottom - x.m.top;
        }
        let mut top = cy - sum / 2.0;
        let drawn: Vec<Drawn> = ms
            .iter()
            .map(|line| {
                let dr = line.from(content.center_x() - line.m.advance / 2.0, top - line.m.top, Part::Label);
                top += line.m.bottom - line.m.top;
                dr
            })
            .collect();
        let ink = drawn.iter().map(|x| x.ink).reduce(|a, b| a.union(&b)).expect("a line");
        Drawn { texts: drawn.into_iter().flat_map(|x| x.texts).collect(), icons: Vec::new(), ink }
    }

    fn badged_size(&self, measured: Option<&Measured>, icon: Option<&str>) -> (f64, f64) {
        let icon_size = BADGE_DP * self.d;
        let (w, h) = match (measured, icon) {
            (Some(m), _) => (m.bx.width(), m.bx.height()),
            (None, Some(i)) => self.icon_dp(i),
            (None, None) => (0.0, 0.0),
        };
        (icon_size + BADGE_GAP_DP * self.d + w, kmax(icon_size, h))
    }

    fn badged(
        &self,
        badge: &str,
        measured: Option<&Measured>,
        label: Option<&Measured>,
        icon: Option<&str>,
        c: (f64, f64),
        ink_name: Option<&str>,
    ) -> Drawn {
        let d = self.d;
        let (cx, cy) = c;
        let icon_size = BADGE_DP * d;
        let (w, h) = match icon {
            Some(i) => self.icon_dp(i),
            None => (measured.map_or(0.0, |m| m.bx.width()), 0.0),
        };
        let left = cx - (icon_size + BADGE_GAP_DP * d + w) / 2.0;
        let b = PlacedIcon {
            name: badge.into(),
            bx: Rect::new(left, cy - icon_size / 2.0, left + icon_size, cy + icon_size / 2.0),
            part: Part::Badge,
        };
        let after = left + icon_size + BADGE_GAP_DP * d;
        if let Some(icon) = icon {
            let i = PlacedIcon {
                name: icon.into(),
                bx: Rect::new(after, cy - h / 2.0, after + w, cy + h / 2.0),
                part: Part::Icon,
            };
            let ink = self.ink(&b, Some(badge)).union(&self.ink(&i, ink_name));
            return Drawn { texts: Vec::new(), icons: vec![b, i], ink };
        }
        match label.map(|l| l.at(after + w / 2.0, cy, Part::Label)) {
            None => {
                let n = b.name.clone();
                self.icon_drawn(b, Some(&n))
            }
            Some(t) => {
                let ink = t.ink.union(&self.ink(&b, Some(badge)));
                Drawn { texts: t.texts, icons: vec![b], ink }
            }
        }
    }

    fn measure(&self, text: &str, look: &TextLook<'_>, weight: i32, size: f64) -> Measured {
        measure(self.measurer, readable(text, self.most.get()), look, weight, size)
    }

    fn shortcut_size(&self) -> f64 {
        SHORTCUT_TEXT_DP * self.text_scale * self.d
    }

    fn marks(
        &self,
        key: &ExpandedKey,
        cell: &Rect,
        content: &Rect,
        looks: &Looks<'_>,
        hidden: bool,
        snap: bool,
        short: &OMap<i32, i32>,
    ) -> Vec<MarkDrawn> {
        let name = key.attrs.shortcut.as_deref();
        let char = name.is_none_or(|n| !KeyId::of(n).is_function());
        if !char && looks.hint().hidden() {
            return Vec::new();
        }
        let ways = self.ways(name, char, looks, hidden);
        let slots = if char { self.char_slots(&ways) } else { self.function_slots(&ways) };
        let mut sorted: Vec<(Slot, Way)> = slots;
        sorted.sort_by_key(|(_, w)| (w.dir.side(), w.symbol.is_some(), w.dir));
        let steps_of: Vec<i32> =
            sorted.iter().enumerate().map(|(i, (_, w))| steps(w, oget(short, &(i as i32)).copied())).collect();
        let first_shortcut = steps_of.iter().position(|s| *s >= 0);
        let mark_at = |i: usize, slot: Slot, w: &Way, room: f64| -> MarkDrawn {
            let mut fate: Option<MarkFate> = None;
            let st = steps_of[i];
            // a left or right mark at its side's middle: one at a corner steps down as up's and down's do
            let side = w.dir.side() && slot.side();
            let mut last = side;
            let m = if st < 0 {
                let t = w.symbol.clone().unwrap_or_else(|| match &w.shortcut {
                    Some(MarkContent::Text { text, .. }) => text.clone(),
                    _ => unreachable!("a symbol or a text"),
                });
                self.symbol_mark(&t, slot, content, looks)
            } else {
                let drop = if Some(i) == first_shortcut { yield_::DROP_SHORTCUT } else { yield_::DROP_DOWN_SHORTCUT };
                let s = w.shortcut.as_ref().expect("a shortcut");
                let shown = if matches!(s, MarkContent::Text { .. }) {
                    let shown = self.stepped(s, st, room, cell, looks, side);
                    last &= shown == self.rung(s, ladder(s, true).len() as i32, looks, true);
                    shown
                } else {
                    s.clone()
                };
                if w.user {
                    fate = Some(fate_of(s, &shown));
                }
                self.shortcut_mark(&shown, slot, drop, cell, content, looks, snap)
            };
            let m = match w.dir {
                Dir::Left => MarkDrawn { drop: yield_::DROP_LEFT, last, ..m },
                Dir::Right => MarkDrawn { drop: yield_::DROP_RIGHT, last, ..m },
                _ => m,
            };
            let text = matches!(w.shortcut, Some(MarkContent::Text { .. }));
            if w.user {
                let way = UserWay { up: w.dir == Dir::Up, side: w.dir.side(), fate: fate.unwrap_or(MarkFate::AsSet) };
                MarkDrawn { way: Some(way), text, ..m }
            } else if text {
                MarkDrawn { text: true, ..m }
            } else {
                m
            }
        };
        let corners: Vec<Option<MarkDrawn>> = sorted
            .iter()
            .enumerate()
            .map(|(i, (slot, w))| (!slot.centred()).then(|| mark_at(i, *slot, w, f64::INFINITY)))
            .collect();
        let placed: Vec<MarkDrawn> = corners.iter().flatten().cloned().collect();
        sorted
            .iter()
            .enumerate()
            .map(|(i, (slot, w))| {
                corners[i].clone().unwrap_or_else(|| mark_at(i, *slot, w, self.between(*slot, &placed, content)))
            })
            .collect()
    }

    fn stepped(
        &self,
        s: &MarkContent,
        from: i32,
        room: f64,
        cell: &Rect,
        looks: &Looks<'_>,
        side: bool,
    ) -> MarkContent {
        let MarkContent::Text { named, .. } = s else { return s.clone() };
        if room == f64::INFINITY && !named {
            return self.rung(s, from, looks, side);
        }
        let short =
            |r: &MarkContent| self.text_width(r, cell, looks) > room || *named && self.squeezed_past(r, cell, looks);
        let mut steps = from;
        let ladder = ladder(s, side).len() as i32;
        while steps < ladder && short(&self.rung(s, steps, looks, side)) {
            steps += 1;
        }
        self.rung(s, steps, looks, side)
    }

    fn squeezed_past(&self, mark: &MarkContent, cell: &Rect, looks: &Looks<'_>) -> bool {
        let MarkContent::Text { text, .. } = mark else { return false };
        let sl = looks.shortcut();
        self.measure(text, &sl, sl.weight(), self.shortcut_size()).bx.width() * LEAST_NAME_SQUEEZE
            > SHORTCUT_TEXT_SHARE * cell.width()
    }

    fn between(&self, slot: Slot, corners: &[MarkDrawn], content: &Rect) -> f64 {
        let half = corners
            .iter()
            .filter(|c| !c.slot.side() && c.slot.bottom() == slot.bottom())
            .map(|c| {
                if c.slot.left() {
                    content.center_x() - c.drawn.ink.right
                } else {
                    c.drawn.ink.left - content.center_x()
                }
            })
            .reduce(kmin);
        match half {
            None => f64::INFINITY,
            Some(h) => 2.0 * (h - MIDDLE_GAP_DP * self.d),
        }
    }

    fn text_width(&self, mark: &MarkContent, cell: &Rect, looks: &Looks<'_>) -> f64 {
        match mark {
            MarkContent::Text { text, .. } => {
                let sl = looks.shortcut();
                self.measure(text, &sl, sl.weight(), self.shortcut_size())
                    .squeezed(SHORTCUT_TEXT_SHARE * cell.width())
                    .bx
                    .width()
            }
            _ => 0.0,
        }
    }

    /// How long [key]'s label is, as [looks] shows it.
    pub fn label_length(&self, key: &ExpandedKey, looks: &Looks<'_>) -> usize {
        self.shows(key, looks).label.map_or(0, |l| l.chars().count())
    }

    fn ways(&self, name: Option<&str>, char: bool, looks: &Looks<'_>, hidden: bool) -> Vec<Way> {
        let m = &self.env.marks;
        let symbols_shown = m.symbols && !hidden && !looks.mark().hidden();
        let shortcuts_shown = !char || (m.char_shortcuts && !looks.shortcut().hidden());
        // a function key's own left and right (the cursor, deleting) are not the ways set here
        [(Dir::Up, m.up_on), (Dir::Down, m.down_on), (Dir::Left, char && m.left_on), (Dir::Right, char && m.right_on)]
            .into_iter()
            .filter_map(|(dir, on)| {
                if !on {
                    return None;
                }
                let user = m.is_user_way(name, dir.key());
                match m.of_way(name, dir.key()) {
                    MarkContent::Symbol(t) => {
                        (symbols_shown && !t.is_empty()).then_some(Way { dir, symbol: Some(t), shortcut: None, user })
                    }
                    c @ (MarkContent::Icon(_) | MarkContent::Text { .. }) => {
                        shortcuts_shown.then_some(Way { dir, symbol: None, shortcut: Some(c), user })
                    }
                    MarkContent::Empty => None,
                }
            })
            .collect()
    }

    fn function_slots(&self, ways: &[Way]) -> Vec<(Slot, Way)> {
        let m = &self.env.marks;
        let p: Placed<Way> = key_marks::place_function(
            ways.iter().find(|w| w.dir == Dir::Up).cloned(),
            ways.iter().find(|w| w.dir == Dir::Down).cloned(),
            true,
            true,
            m.up_at,
            m.down_at,
            self.env.landscape,
            self.env.compact,
        );
        self.sides_settled(p.at)
    }

    fn char_slots(&self, ways: &[Way]) -> Vec<(Slot, Way)> {
        let m = &self.env.marks;
        let mut slots: Vec<(Slot, Way)> = Vec::new();
        let mut order: Vec<&Way> = ways.iter().collect();
        order.sort_by_key(|w| if w.symbol.is_some() { 0 } else { 1 });
        for w in order.into_iter().filter(|w| !w.dir.side()) {
            let up = w.dir == Dir::Up;
            let at = if up { m.up_at } else { m.down_at };
            let other = if up { m.down_at } else { m.up_at };
            let slot = if w.symbol.is_some() {
                key_marks::symbol_slot(at, other, self.env.landscape, self.env.compact)
            } else {
                key_marks::shortcut_slot(key_marks::on_keys(other, at, self.env.landscape, self.env.compact).shortcut)
            };
            if let Some(s) = slot
                && !slots.iter().any(|(x, _)| *x == s)
            {
                slots.push((s, w.clone()));
            }
        }
        let mut slots = self.sides_settled(slots);
        let short = self.env.landscape || self.env.compact;
        for w in ways.iter().filter(|w| w.dir.side()) {
            let at = if w.dir == Dir::Left { m.left_at } else { m.right_at };
            // a symbol below the label is where a mark at the bottom would be
            let used: Vec<Slot> =
                slots.iter().map(|(s, _)| if *s == Slot::Below { Slot::Bottom } else { *s }).collect();
            let slot = match key_marks::shortcut_slot(at) {
                Some(_) if short && at.middle() => {
                    key_marks::low_order(at).into_iter().filter_map(At::corner).find(|c| !used.contains(c))
                }
                s => s.filter(|s| !used.contains(s)),
            };
            if let Some(s) = slot {
                slots.push((s, w.clone()));
            }
        }
        slots
    }

    /// Up's and down's marks put at the middle of a side: on a landscape or compact key moved to a free corner of that
    /// side, none where neither is.
    fn sides_settled(&self, slots: Vec<(Slot, Way)>) -> Vec<(Slot, Way)> {
        if !self.env.landscape && !self.env.compact || !slots.iter().any(|(s, _)| s.side()) {
            return slots;
        }
        let mut used: Vec<Slot> = slots.iter().map(|(s, _)| *s).filter(|s| !s.side()).collect();
        let mut out = Vec::new();
        for (s, w) in slots {
            if let Some(s) = if s.side() { key_marks::cornered(s, &used) } else { Some(s) } {
                used.push(s);
                out.push((s, w));
            }
        }
        out
    }

    fn symbol_mark(&self, text: &str, slot: Slot, content: &Rect, looks: &Looks<'_>) -> MarkDrawn {
        let ml = looks.mark();
        let size = SYMBOL_DP * self.text_scale * ml.scale() * self.d;
        let measured = self.measure(text, &ml, BOLD, size);
        let v_pad = if slot == Slot::Below { BELOW_DP * self.d } else { 0.0 };
        let bx = slot_box(slot, measured.bx.width(), measured.bx.height(), content, SYMBOL_SIDE_DP * self.d, v_pad);
        MarkDrawn {
            drawn: measured.in_box(&bx, Part::Mark),
            slot,
            drop: yield_::DROP_SYMBOL,
            top: bx.top,
            way: None,
            text: false,
            last: false,
        }
    }

    fn rung(&self, s: &MarkContent, steps: i32, looks: &Looks<'_>, side: bool) -> MarkContent {
        let MarkContent::Text { text, .. } = s else { return s.clone() };
        let sl = looks.shortcut();
        let width = |t: &str| self.measure(t, &sl, sl.weight(), self.shortcut_size()).bx.width();
        let mut now = MarkContent::text(text.clone(), None, None);
        for t in ladder(s, side).into_iter().take(steps.max(0) as usize) {
            let take = match (&t, &now) {
                (MarkContent::Text { text: tt, .. }, MarkContent::Text { text: nt, .. }) => width(tt) < width(nt),
                (MarkContent::Text { .. }, _) => false,
                _ => true,
            };
            if take {
                now = t;
            }
        }
        now
    }

    fn shortcut_mark(
        &self,
        mark: &MarkContent,
        slot: Slot,
        drop: i32,
        cell: &Rect,
        content: &Rect,
        looks: &Looks<'_>,
        snap: bool,
    ) -> MarkDrawn {
        let compact = self.env.compact;
        let d = self.d;
        let h = (if compact { SHORTCUT_SIDE_COMPACT_DP } else { SHORTCUT_SIDE_DP }) * d;
        let v = (if compact { SHORTCUT_EDGE_COMPACT_DP } else { SHORTCUT_EDGE_DP }) * d;
        let drawn = match mark {
            MarkContent::Icon(name) => {
                let dp = if compact { SHORTCUT_ICON_COMPACT_DP } else { SHORTCUT_ICON_DP };
                let b = slot_box(slot, dp * d, dp * d, content, h, v);
                let i = PlacedIcon {
                    name: name.clone(),
                    bx: if snap { laid_out(&b) } else { whole_sized(&b) },
                    part: Part::Shortcut,
                };
                self.icon_drawn(i, Some(name))
            }
            MarkContent::Text { text, .. } => {
                let sl = looks.shortcut();
                let m = self
                    .measure(text, &sl, sl.weight(), SHORTCUT_TEXT_DP * self.text_scale * d)
                    .squeezed(SHORTCUT_TEXT_SHARE * cell.width());
                m.in_box(&slot_box(slot, m.bx.width(), m.bx.height(), content, h, v), Part::Shortcut)
            }
            other => panic!("not a shortcut's mark: {other:?}"),
        };
        let top = drawn.ink.top;
        MarkDrawn { drawn, slot, drop, top, way: None, text: false, last: false }
    }

    fn with_lock(&self, key: &ExpandedKey, marks: Vec<MarkDrawn>, content: &Rect, snap: bool) -> Vec<MarkDrawn> {
        if oget(&key.attrs.actions, "long-press").map(String::as_str) == Some(PANEL_LOCK)
            && self.env.states_of("lock").contains(&KeyState::Locked)
        {
            let lock = self.lock_mark(&marks, content, snap);
            let mut out: Vec<MarkDrawn> = marks.into_iter().filter(|m| m.slot != lock.slot).collect();
            out.push(lock);
            out
        } else {
            marks
        }
    }

    fn lock_mark(&self, marks: &[MarkDrawn], content: &Rect, snap: bool) -> MarkDrawn {
        let compact = self.env.compact;
        let d = self.d;
        let slot = if !marks.iter().any(|m| m.slot == Slot::TopRight) { Slot::TopRight } else { Slot::TopLeft };
        let dp = (if compact { SHORTCUT_ICON_COMPACT_DP } else { SHORTCUT_ICON_DP }) * d;
        let h = (if compact { SHORTCUT_SIDE_COMPACT_DP } else { SHORTCUT_SIDE_DP }) * d;
        let v = (if compact { SHORTCUT_EDGE_COMPACT_DP } else { SHORTCUT_EDGE_DP }) * d;
        let b = slot_box(slot, dp, dp, content, h, v);
        let drawn = self.icon_drawn(
            PlacedIcon {
                name: "lock".into(),
                bx: if snap { laid_out(&b) } else { whole_sized(&b) },
                part: Part::Badge,
            },
            Some("lock"),
        );
        let top = drawn.ink.top;
        MarkDrawn { drawn, slot, drop: yield_::DROP_SHORTCUT, top, way: None, text: false, last: false }
    }
}

fn returns(key: &ExpandedKey) -> bool {
    key.attrs.role.as_deref() == Some("enter")
        && matches!(&key.attrs.icon, Some(Text::Binding { name, .. }) if name == "return-icon")
}

fn glyph_class(key: &ExpandedKey, lines: bool, icon: bool) -> GlyphClass {
    if lines {
        GlyphClass::Label
    } else if icon {
        GlyphClass::Icon
    } else if key.badge.is_none() && !FUNCTION_KINDS.contains(&key.kind()) {
        GlyphClass::Main
    } else {
        GlyphClass::Label
    }
}

fn corner(content: &Rect, face: Option<&FaceGeometry>) -> f64 {
    match face.map(|f| &f.pressed) {
        Some(Shape::Rect(b, r)) if same_rect(b, content) => {
            kmin(r[0], kmin(content.width(), content.height()) / 2.0) * (1.0 - 0.5f64.sqrt())
        }
        _ => 0.0,
    }
}

fn steps(w: &Way, short: Option<i32>) -> i32 {
    match (&w.symbol, &w.shortcut) {
        (Some(_), _) => -1,
        (None, Some(MarkContent::Text { text, .. })) if cluster_ends(text).len() == 1 => short.unwrap_or(0) - 1,
        _ => short.unwrap_or(0),
    }
}

/// A text's steps where it has no room: up's and down's [MarkContent::ladder]; a left or right one, which stays at its
/// side's middle with no corner to take more room in, one character and 「…」, then the character alone, never the sign.
fn ladder(s: &MarkContent, side: bool) -> Vec<MarkContent> {
    if !side {
        return s.ladder();
    }
    let MarkContent::Text { text, sign, named, .. } = s else { return Vec::new() };
    let one = &text[..cluster_ends(text).first().copied().unwrap_or(0)];
    [format!("{one}{SIDE_ELLIPSIS}"), one.to_string()]
        .into_iter()
        .filter(|t| !one.is_empty() && t != text)
        .map(|t| MarkContent::Text { text: t, shorter: None, shortest: None, sign: sign.clone(), named: *named })
        .collect()
}

fn fate_of(s: &MarkContent, shown: &MarkContent) -> MarkFate {
    let sign = MarkContent::Icon(icons::SHORT_TEXT.into());
    match (s, shown) {
        _ if *shown == sign => MarkFate::Sign,
        (MarkContent::Text { sign: own, .. }, MarkContent::Icon(n)) if n == own => MarkFate::Sign,
        (MarkContent::Text { text, .. }, MarkContent::Text { text: t, .. }) if t != text => {
            MarkFate::Shortened(t.clone())
        }
        _ => MarkFate::AsSet,
    }
}

fn laid_out(b: &Rect) -> Rect {
    let x = b.left.floor();
    let y = b.top.floor();
    Rect::new(x, y, x + (b.width() + HALF_PX).floor(), y + (b.height() + HALF_PX).floor())
}

fn whole_sized(b: &Rect) -> Rect {
    Rect::new(b.left, b.top, b.left + (b.width() + HALF_PX).floor(), b.top + (b.height() + HALF_PX).floor())
}

fn slot_box(slot: Slot, w: f64, h: f64, content: &Rect, h_pad: f64, v_pad: f64) -> Rect {
    let x = if slot.left() {
        content.left + h_pad
    } else if slot.right() {
        content.right - h_pad - w
    } else {
        content.center_x() - w / 2.0
    };
    let y = if slot.bottom() {
        content.bottom - v_pad - h
    } else if slot.side() {
        content.center_y() - h / 2.0
    } else {
        content.top + v_pad
    };
    Rect::new(x, y, x + w, y + h)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Kotlin's LoneMarkInkTest: a lone mark is centred by its ink, and by the font's extent where it has none
    #[test]
    fn a_lone_mark_is_boxed_by_its_ink_or_the_fonts_extent_without_one() {
        let inked = TextMetrics { advance: 10.0, ink: Rect::new(1.0, -18.0, 9.0, -14.0), top: -20.0, bottom: 5.0 };
        let empty = TextMetrics { advance: 10.0, ink: Rect::new(0.0, 0.0, 0.0, 0.0), top: -20.0, bottom: 5.0 };
        for mark in ["ˇ", "乛"] {
            let b = Measured::new(mark, inked, 23.0, "sans", 400, 1.0, 0.0, None).bx;
            assert_eq!((b.left, b.top, b.right, b.bottom), (1.0, -18.0, 9.0, -14.0), "{mark}");
            let b = Measured::new(mark, empty, 23.0, "sans", 400, 1.0, 0.0, None).bx;
            assert_eq!((b.left, b.top, b.right, b.bottom), (0.0, -20.0, 0.0, 5.0), "{mark}");
        }
    }
}

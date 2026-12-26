//! Kotlin `Popups` / `PopupBuilder` (in part: what the board's scene needs of it).
use crate::kt::round_int;
use crate::scene::{Op, TextOp};
use crate::theme::colors::Argb;

pub const DISABLED_ALPHA: f64 = 0.3;
const RGB: i32 = 0x00FF_FFFF;

fn of(c: Argb, share: f64) -> Argb {
    Argb((c.0 & RGB) | (round_int(c.alpha() as f64 * share) << 24))
}

/// An op drawn at share of its alpha (a disabled key's).
pub fn faded(op: &Op, share: f64) -> Op {
    let f = |c: Argb| of(c, share);
    match op.clone() {
        Op::Fill { shape, color, less } => Op::Fill { shape, color: f(color), less },
        Op::Shadow { shape, blur, color } => Op::Shadow { shape, blur, color: f(color) },
        Op::InnerShadow { shape, hole, ring, blur, color } => {
            Op::InnerShadow { shape, hole, ring, blur, color: f(color) }
        }
        Op::Stroke { shape, width, color } => Op::Stroke { shape, width, color: f(color) },
        Op::Ripple { shape, color } => Op::Ripple { shape, color: f(color) },
        Op::Gradient { shape, angle, stops } => {
            Op::Gradient { shape, angle, stops: stops.into_iter().map(|(c, at)| (f(c), at)).collect() }
        }
        Op::Text(t) => Op::Text(TextOp {
            color: f(t.color),
            stroke: t.stroke.map(|mut s| {
                s.color = f(s.color);
                s
            }),
            shadow: t.shadow.map(|mut s| {
                s.color = f(s.color);
                s
            }),
            ..t
        }),
        Op::Icon { name, bx, tint, rotation, raster, tint_mask } => {
            Op::Icon { name, bx, tint: f(tint), rotation, raster, tint_mask }
        }
        Op::Picture { shape, blur_dp, brightness, over } => {
            Op::Picture { shape, blur_dp, brightness, over: over.map(f) }
        }
        Op::NineSlice { shape, file, insets, px_per_dp, fallback } => {
            Op::NineSlice { shape, file, insets, px_per_dp, fallback: fallback.map(f) }
        }
        Op::Sticker { file, bx, alpha, stand_in } => {
            Op::Sticker { file, bx, alpha: alpha * share, stand_in: stand_in.iter().map(|o| faded(o, share)).collect() }
        }
    }
}

/// In [PopupBuilder::popup]'s `rows`, alone in the top one: the pencil that edits the list, half a key high.
pub const EDIT: i32 = -2;
const EDIT_ICON_SHARE: f64 = 0.8;

/// As a screen reader says it, and offers it on the key.
pub const EDIT_SAID: &str = "编辑这个键的长按";

/// How high the pencil's row is over keys `height` high.
pub fn edit_height(height: i32) -> i32 {
    height / 2
}

pub const PREVIEW_HEIGHT_DP: f64 = 116.0;
pub const PREVIEW_ROW_DP: f64 = 48.0;
pub const PREVIEW_MIN_WIDTH_DP: f64 = 38.0;
pub const TEXT_PADDING_DP: f64 = 6.0;
pub const SYMBOL_DP: f64 = 23.0;
pub const WORDS_DP: f64 = 16.0;
pub const MIN_WORDS_DP: f64 = 12.0;
pub const KEY_MIN_WIDTH_DP: f64 = 34.0;
pub const KEY_HEIGHT_DP: f64 = 40.0;
pub const LIFT_DP: f64 = 6.0;
pub const KEY_TEXT_DP: f64 = 20.0;
pub const MENU_CELL_DP: f64 = 48.0;
pub const MENU_LIFT_DP: f64 = 52.0;
pub const MENU_FACE_DP: f64 = 33.0;
pub const MENU_SELECTED_DP: f64 = 34.0;
pub const MENU_WORDS_WIDTH: f64 = 1.75;
pub const MENU_PILL_SIDE_DP: f64 = 2.0;
pub const MENU_TEXT_DP: f64 = 14.0;
pub const TAIL_DP: f64 = 10.0;
pub const TAIL_WIDTH_DP: f64 = 16.0;
const TAIL_SHARE: f64 = 3.0;
const ELLIPSIS: &str = "…";
const CELL_OWN: [&str; 3] = ["border", "inner-shadow", "shape"];

pub fn px(dp: f64, density: f64) -> f64 {
    (dp * density + 1e-9).floor()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupKeys {
    pub width: f64,
    pub height: f64,
    pub size: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PopupMotion {
    pub appear: Option<crate::theme::values::Appear>,
    pub going: Option<crate::theme::Transition>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MenuCell {
    pub label: String,
    pub icon: Option<String>,
}

use super::content::{DRAWN_TEXT, Measured, measure, readable};
use super::drawn::{Drawn, Part, PlacedIcon};
use super::env::Env;
use super::faces::{self, FaceGeometry};
use super::measure::{IconSizes, TextMeasurer};
use super::paint::Paint;
use crate::clusters::cluster_ends;
use crate::icons;
use crate::kt::OMap;
use crate::scene::{KeyNode, KeyState, Scene, States};
use crate::shape::{Point, Rect, Shape, kmax, kmin};
use crate::theme::Theme;
use crate::theme::cascade::{Cascade, KeyLook, TextLook};
use crate::theme::selector::Target;
use crate::theme::shape_path::{TOLERANCE, rounded_outline};
use crate::theme::values::{BUBBLE, Value};

/// board's `preview_label`: the text and size a bubble has of the text given, the words' size and the least one, the key's
/// width and the padding (px), as the last measures them.
pub type FitWords = fn(&str, f64, f64, f64, f64, &mut dyn FnMut(&str, f64) -> f64) -> (String, f64);

/// Kotlin `PopupBuilder`: a key's preview, its long press's keys and a menu, each its own scene.
pub struct PopupBuilder<'a> {
    pub theme: &'a Theme,
    pub env: &'a Env,
    pub measurer: &'a dyn TextMeasurer,
    pub icons: &'a dyn IconSizes,
    pub cascade: &'a Cascade,
}

fn target(widget: &str, states: &States) -> Target {
    Target { states: states.iter().map(|s| s.xml().to_string()).collect(), ..Target::widget(widget) }
}

pub(crate) fn node(
    id: &str,
    kind: &str,
    shape: Shape,
    bounds: Rect,
    states: States,
    ops: Vec<Op>,
    label: &str,
) -> KeyNode {
    let mut faces = std::collections::BTreeMap::new();
    let mut pressed = states.clone();
    pressed.insert(KeyState::Pressed);
    faces.insert(states.clone(), ops.clone());
    faces.insert(pressed, ops);
    KeyNode {
        id: id.into(),
        copy: 0,
        kind: kind.into(),
        role: None,
        shape,
        bounds,
        hit: Shape::rect(bounds),
        anchor: Point { x: bounds.center_x(), y: bounds.center_y() },
        up: Point { x: 0.0, y: -1.0 },
        states,
        faces,
        a11y: label.into(),
        actions: Vec::new(),
        label: Some(label.into()),
        alt: None,
        alt_raw: None,
        popup: None,
        menu: Vec::new(),
        sound: "standard".into(),
        own_sound: None,
        shortcut: None,
        letters: None,
        lean: false,
        face: crate::layout::model::Face::Default,
        margin: true,
        motion: None,
        fates: Vec::new(),
        head: bounds,
        content: bounds,
    }
}

impl PopupBuilder<'_> {
    fn d(&self) -> f64 {
        self.env.density
    }

    fn px(&self, dp: f64) -> f64 {
        px(dp, self.d())
    }

    fn paint(&self) -> Paint<'_> {
        Paint { theme: self.theme, density: self.d() }
    }

    fn values(&self, widget: &str, states: &States) -> crate::theme::cascade::Values {
        self.cascade.of(&target(widget, states))
    }

    pub fn motion(&self, widget: &str) -> Option<PopupMotion> {
        let v = self.values(widget, &States::new());
        let look = KeyLook { v: &v, theme: self.theme };
        let appear = look.appear().filter(|a| a.ms > 0);
        let going = look.transition().filter(|t| {
            t.ms > 0 && crate::theme::reader::popup_motion(widget).is_some_and(|m| m.contains(&"transition"))
        });
        (appear.is_some() || going.is_some()).then_some(PopupMotion { appear, going })
    }

    fn scale(&self) -> f64 {
        crate::rules::screen_shape::text_scale(self.env.compact, self.env.floating)
    }

    pub fn words_size(&self) -> (f64, f64) {
        let s = self.scale();
        (WORDS_DP * s * self.d(), MIN_WORDS_DP * s * self.d())
    }

    pub fn padding(&self) -> f64 {
        self.px(TEXT_PADDING_DP)
    }

    pub fn preview_width(&self, text: &str, size: f64) -> f64 {
        let v = self.values("preview", &States::new());
        let t = TextLook::new(&v, self.theme);
        measure(self.measurer, readable(text, DRAWN_TEXT), &t, t.weight(), size).m.advance
    }

    pub fn preview(&self, text: &str, key_width: f64, size: Option<f64>) -> Scene {
        let v = self.values("preview", &States::new());
        let look = KeyLook { v: &v, theme: self.theme };
        let text_look = TextLook::new(&v, self.theme);
        let s = look.size();
        let pxs = size.unwrap_or(SYMBOL_DP * self.scale() * self.d()) * s;
        let m = measure(self.measurer, readable(text, DRAWN_TEXT), &text_look, text_look.weight(), pxs);
        let width =
            kmax(kmax(self.px(PREVIEW_MIN_WIDTH_DP) * s, key_width * s), m.m.advance.ceil() + 2.0 * self.padding() * s)
                .ceil();
        let row = self.px(PREVIEW_ROW_DP) * s;
        let reach = self.px(PREVIEW_HEIGHT_DP) + (row - self.px(PREVIEW_ROW_DP)).ceil();
        let off = self.px(look.offset().abs());
        let moved = if look.offset() < 0.0 { -off } else { off };
        let height = reach - moved;
        let bx = Rect::new(0.0, 0.0, width, reach);
        let head = Rect::new(0.0, 0.0, width, row);
        let bubbly = look.path().is_none() && look.shape() == BUBBLE;
        let face = if bubbly { self.bubble(&head, &look, s, 0.0) } else { self.face(&bx, &look) };
        let g = self.geometry(&face, &look, &bx, &|w| {
            if bubbly { self.bubble(&head, &look, s, w / 2.0) } else { faces::line(&face, w, look.path(), &bx) }
        });
        let mut ops = self.paint().face(&g, &look, false);
        ops.extend(
            self.paint().content(&m.at(width / 2.0, row / 2.0, Part::Label), &|_| TextLook::new(&v, self.theme)),
        );
        let bounds = Rect::new(0.0, 0.0, width, height);
        Scene::new(
            width,
            height,
            Vec::new(),
            vec![node("preview", "preview", face, bounds, States::new(), ops, text)],
            Vec::new(),
        )
    }

    pub fn preview_words(&self, text: &str, key_width: f64, fit: FitWords, asked: &dyn Fn() -> usize) -> Scene {
        let (size, least) = self.words_size();
        let (text, size) = fit(text, size, least, key_width, self.padding(), &mut |t, px| {
            let before = asked();
            let width = self.preview_width(t, px);
            // one not known yet as too wide, so the shorter ones are asked for with it, not a round each
            if asked() > before { f64::INFINITY } else { width }
        });
        self.preview(&text, key_width, Some(size))
    }

    fn bubble(&self, head: &Rect, look: &KeyLook<'_>, s: f64, w: f64) -> Shape {
        let radii = faces::radii(&look.radius(), head, self.d());
        let inner = head.inset(w, w, w, w);
        let round = radii.map(|r| kmax(0.0, r - w));
        let Some((half, height)) = self.tail(head, &radii, look, s) else { return Shape::Rect(inner, round) };
        if w == 0.0 {
            return rounded_outline(*head, &radii, Some((half, height)), TOLERANCE);
        }
        let slant = half.hypot(height);
        let foot = half * (height + w) / height - w * slant / height;
        let tip = height + w - w * slant / half;
        if foot > 0.0 && tip > 0.0 {
            rounded_outline(inner, &round, Some((foot, tip)), TOLERANCE)
        } else {
            Shape::Rect(inner, round)
        }
    }

    fn tail(&self, head: &Rect, radii: &[f64; 4], look: &KeyLook<'_>, s: f64) -> Option<(f64, f64)> {
        if !look.tail() {
            return None;
        }
        let room = head.width() / 2.0 - kmax(radii[2], radii[3]);
        let half = kmin(TAIL_WIDTH_DP * self.d() * s / 2.0, kmin(head.width() / TAIL_SHARE / 2.0, room));
        (half > 0.0).then_some((half, TAIL_DP * self.d() * s))
    }

    pub fn popup_keys(
        &self,
        labels: &[String],
        columns: i32,
        room: Option<f64>,
        min_width: f64,
        height: f64,
    ) -> PopupKeys {
        let v = self.values("popup", &States::new());
        let t = TextLook::new(&v, self.theme);
        let size = KEY_TEXT_DP * self.d();
        let widest = labels
            .iter()
            .map(|l| measure(self.measurer, l, &t, t.weight(), size).m.advance)
            .reduce(kmax)
            .unwrap_or(0.0);
        let fitting = widest.ceil() + 2.0 * self.padding();
        let wanted = kmax(min_width, fitting);
        let width = match room {
            Some(r) if columns > 0 => kmin(wanted, (r / columns as f64).floor()),
            _ => wanted,
        };
        PopupKeys {
            width,
            height,
            size: if fitting > width { kmax(size * width / fitting, self.px(MIN_WORDS_DP)) } else { size },
        }
    }

    pub fn popup(&self, labels: &[String], rows: &[Vec<i32>], keys: PopupKeys, selected: i32) -> Scene {
        let (rows, pencil) = match rows.split_last() {
            Some((top, keys)) if *top == [EDIT] => (keys, true),
            _ => (rows, false),
        };
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let strip = if pencil { f64::from(edit_height(keys.height as i32)) } else { 0.0 };
        let panel = Rect::new(0.0, 0.0, columns as f64 * keys.width, strip + rows.len() as f64 * keys.height);
        let pv = self.values("popup", &States::new());
        let look = KeyLook { v: &pv, theme: self.theme };
        let face = self.face(&panel, &look);
        let base = self.paint().face(
            &self.geometry(&face, &look, &panel, &|w| faces::line(&face, w, look.path(), &panel)),
            &look,
            false,
        );
        let mut nodes = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            let top = panel.bottom - (r as f64 + 1.0) * keys.height;
            for (c, &index) in row.iter().enumerate() {
                let Some(label) = usize::try_from(index).ok().and_then(|i| labels.get(i)) else { continue };
                let cell = Rect::new(c as f64 * keys.width, top, (c as f64 + 1.0) * keys.width, top + keys.height);
                let states: States =
                    if index == selected { [KeyState::Selected].into_iter().collect() } else { States::new() };
                let cv = self.cell_values(&states);
                let cell_look = KeyLook { v: &cv, theme: self.theme };
                let text_look = TextLook::new(&cv, self.theme);
                let face = self.face(&cell, &cell_look);
                let m = self.cut(label, keys.width - 2.0 * self.padding(), &|t| {
                    measure(self.measurer, t, &text_look, text_look.weight(), keys.size)
                });
                let mut ops = self.picked(&states, &face, &cell_look, &cell);
                ops.extend(self.paint().content(&m.at(cell.center_x(), cell.center_y(), Part::Label), &|_| {
                    TextLook::new(&cv, self.theme)
                }));
                nodes.push(node(&format!("popup/{index}"), "popup", face, cell, states, ops, label));
            }
        }
        if pencil {
            nodes.push(self.pencil(Rect::new(0.0, 0.0, panel.width(), strip), selected == EDIT));
        }
        Scene::new(panel.width(), panel.height(), base, nodes, Vec::new())
    }

    fn pencil(&self, cell: Rect, selected: bool) -> KeyNode {
        let states: States = if selected { [KeyState::Selected].into_iter().collect() } else { States::new() };
        let v = self.cell_values(&states);
        let look = KeyLook { v: &v, theme: self.theme };
        let face = self.face(&cell, &look);
        let (w, h) = self.icons.dp(icons::EDIT);
        let scale = kmin(cell.width() / w, cell.height() / h) * EDIT_ICON_SHARE;
        let (w, h) = (w * scale / 2.0, h * scale / 2.0);
        let (x, y) = (cell.center_x(), cell.center_y());
        let icon = Drawn::of_icon(PlacedIcon {
            name: icons::EDIT.into(),
            bx: Rect::new(x - w, y - h, x + w, y + h),
            part: Part::Icon,
        });
        let mut ops = self.picked(&states, &face, &look, &cell);
        ops.extend(self.paint().content(&icon, &|_| TextLook::new(&v, self.theme)));
        node("popup/edit", "popup", face, cell, states, ops, EDIT_SAID)
    }

    // a cell's own ground, the picked one's alone
    fn picked(&self, states: &States, face: &Shape, look: &KeyLook<'_>, cell: &Rect) -> Vec<Op> {
        if !states.contains(&KeyState::Selected) {
            return Vec::new();
        }
        let g = self.geometry(face, look, cell, &|w| faces::line(face, w, look.path(), cell));
        let fg = FaceGeometry {
            face: Some(face.clone()),
            shadow: None,
            border: g.border,
            pressed: face.clone(),
            content: *cell,
            line: g.line,
            depth: None,
        };
        self.paint().face(&fg, look, false)
    }

    fn cut(&self, label: &str, room: f64, measure: &dyn Fn(&str) -> Measured) -> Measured {
        let whole = measure(label);
        if room <= 0.0 || whole.m.advance <= room {
            return whole;
        }
        let mut ends = cluster_ends(label);
        ends.pop();
        let mut best = None;
        let (mut low, mut high) = (0i64, ends.len() as i64 - 1);
        while low <= high {
            let mid = (low + high) / 2;
            let shown = measure(&format!("{}{ELLIPSIS}", &label[..ends[mid as usize]]));
            if shown.m.advance <= room {
                best = Some(shown);
                low = mid + 1;
            } else {
                high = mid - 1;
            }
        }
        best.unwrap_or_else(|| measure(ELLIPSIS))
    }

    fn cell_values(&self, states: &States) -> crate::theme::cascade::Values {
        let t = target("popup", states);
        let mut v: OMap<String, Value> =
            self.cascade.of(&t).iter().filter(|(k, _)| !CELL_OWN.contains(&k.as_str())).cloned().collect();
        for (k, x) in self.cascade.stated(&t, KeyState::Selected.xml()) {
            if CELL_OWN.contains(&k.as_str()) {
                crate::kt::oput(&mut v, k, x);
            }
        }
        std::rc::Rc::new(v)
    }

    pub fn menu_keys(&self, cells: &[MenuCell]) -> PopupKeys {
        let cell = self.px(MENU_CELL_DP);
        let words = cells.iter().any(|c| c.icon.is_none());
        PopupKeys {
            width: if words { (cell * MENU_WORDS_WIDTH).floor() } else { cell },
            height: cell,
            size: MENU_TEXT_DP * self.d(),
        }
    }

    pub fn menu(&self, cells: &[MenuCell], order: &[i32], selected: i32, disabled: &[i32]) -> Scene {
        let keys = self.menu_keys(cells);
        let words = cells.iter().any(|c| c.icon.is_none());
        let d = self.d();
        let mut nodes = Vec::new();
        for (col, &index) in order.iter().enumerate() {
            let Some(item) = usize::try_from(index).ok().and_then(|i| cells.get(i)) else { continue };
            let cell = Rect::new(col as f64 * keys.width, 0.0, (col as f64 + 1.0) * keys.width, keys.height);
            let mut states = States::new();
            if index == selected {
                states.insert(KeyState::Selected);
            }
            if disabled.contains(&index) {
                states.insert(KeyState::Disabled);
            }
            let v = self.values("menu", &states);
            let look = KeyLook { v: &v, theme: self.theme };
            let half = ((keys.height - self.px(if index == selected { MENU_SELECTED_DP } else { MENU_FACE_DP })) / 2.0)
                .floor();
            let side = if words { self.px(MENU_PILL_SIDE_DP) } else { half };
            let inset = cell.inset(side, half, side, half);
            let face = self.face(&inset, &look);
            let content = match &item.icon {
                Some(icon) => {
                    let (w, h) = self.icons.dp(icon);
                    let (w, h) = (w * d, h * d);
                    Drawn::of_icon(PlacedIcon {
                        name: icon.clone(),
                        bx: Rect::new(
                            cell.center_x() - w / 2.0,
                            cell.center_y() - h / 2.0,
                            cell.center_x() + w / 2.0,
                            cell.center_y() + h / 2.0,
                        ),
                        part: Part::Icon,
                    })
                }
                None => {
                    let t = TextLook::new(&v, self.theme);
                    measure(self.measurer, readable(&item.label, DRAWN_TEXT), &t, t.weight(), keys.size).at(
                        cell.center_x(),
                        cell.center_y(),
                        Part::Label,
                    )
                }
            };
            let mut drawn = self.paint().face(
                &self.geometry(&face, &look, &inset, &|w| faces::line(&face, w, look.path(), &inset)),
                &look,
                states.contains(&KeyState::Selected),
            );
            drawn.extend(self.paint().content(&content, &|_| TextLook::new(&v, self.theme)));
            let ops = if states.contains(&KeyState::Disabled) {
                drawn.iter().map(|o| faded(o, DISABLED_ALPHA)).collect()
            } else {
                drawn
            };
            nodes.push(node(&format!("menu/{index}"), "menu", face, cell, states, ops, &item.label));
        }
        Scene::new(order.len() as f64 * keys.width, keys.height, Vec::new(), nodes, Vec::new())
    }

    fn face(&self, b: &Rect, look: &KeyLook<'_>) -> Shape {
        match look.path().filter(|_| b.has_size()) {
            Some(p) => p.flatten(*b, TOLERANCE),
            None => Shape::Rect(*b, faces::radii(&look.radius(), b, self.d())),
        }
    }

    fn geometry(&self, face: &Shape, look: &KeyLook<'_>, _b: &Rect, line: &dyn Fn(f64) -> Shape) -> FaceGeometry {
        let s = look.shadow();
        let d = self.d();
        let shadow = (s.color.is_some() && (s.dx != 0.0 || s.dy != 0.0 || s.blur != 0.0)).then(|| match face {
            Shape::Rect(b, r) => Shape::Rect(b.union(&b.moved(s.dx * d, s.dy * d)), *r),
            Shape::Path(_) => face.moved(s.dx * d, s.dy * d),
        });
        let border = look.border().width * d;
        FaceGeometry {
            face: Some(face.clone()),
            shadow,
            border,
            pressed: face.clone(),
            content: face.bounds(),
            line: (border > 0.0).then(|| line(border)),
            depth: None,
        }
    }
}

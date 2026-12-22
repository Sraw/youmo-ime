//! Kotlin `Scene.kt`: what the engine makes of a layout, a theme and an environment, in px.
use crate::layout::model::{DEFAULT_SHOW, Direction, Face, Letters, MenuItem, Popup};
use crate::parsed::Problem;
use crate::shape::{Point, Rect, Shape, coerce_in, kmax};
use crate::theme::{Argb, Transition};
use std::collections::BTreeMap;

/// Kotlin `Scene`.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub width: f64,
    pub height: f64,
    pub base: Vec<Op>,
    pub keys: Vec<KeyNode>,
    pub slots: Vec<SlotNode>,
    pub board: Rect,
    pub preview: bool,
    pub popups: bool,
    pub warnings: Vec<Problem>,
}

const EDGE: f64 = 1e-6;

impl Scene {
    pub fn new(width: f64, height: f64, base: Vec<Op>, keys: Vec<KeyNode>, slots: Vec<SlotNode>) -> Self {
        Scene {
            width,
            height,
            base,
            keys,
            slots,
            board: Rect::new(0.0, 0.0, width, height),
            preview: true,
            popups: true,
            warnings: Vec::new(),
        }
    }

    /// A touch on or past the scene's edges counts as just inside.
    pub fn key_at(&self, x: f64, y: f64) -> Option<&KeyNode> {
        let cx = coerce_in(x, 0.0, kmax(0.0, self.width - EDGE));
        let cy = coerce_in(y, 0.0, kmax(0.0, self.height - EDGE));
        self.keys.iter().find(|k| k.hit.contains(cx, cy))
    }

    /// ⌫ in the top row (九键, 数字).
    pub fn backspace_on_top(&self) -> bool {
        let Some(top) = self.keys.iter().map(|k| k.bounds.top).reduce(crate::shape::kmin) else { return false };
        let Some(b) = self.keys.iter().find(|k| k.role.as_deref() == Some("backspace")).map(|k| k.bounds) else {
            return false;
        };
        b.top - top < b.height() / 2.0
    }
}

/// Kotlin `KeyState`, in its declared order (what `sorted()` orders by).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyState {
    Pressed,
    Shifted,
    Locked,
    On,
    Disabled,
    Selected,
}

impl KeyState {
    pub const ALL: [KeyState; 6] =
        [KeyState::Pressed, KeyState::Shifted, KeyState::Locked, KeyState::On, KeyState::Disabled, KeyState::Selected];

    pub fn xml(self) -> &'static str {
        match self {
            KeyState::Pressed => "pressed",
            KeyState::Shifted => "shifted",
            KeyState::Locked => "locked",
            KeyState::On => "on",
            KeyState::Disabled => "disabled",
            KeyState::Selected => "selected",
        }
    }

    pub fn of(xml: &str) -> Option<KeyState> {
        Self::ALL.into_iter().find(|s| s.xml() == xml)
    }
}

/// A set of states as a bit set, ordered as Kotlin's `sorted()`.
pub type States = std::collections::BTreeSet<KeyState>;

/// Kotlin `KeyNode`.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyNode {
    pub id: String,
    pub copy: i32,
    pub kind: String,
    pub role: Option<String>,
    pub shape: Shape,
    pub bounds: Rect,
    pub hit: Shape,
    pub anchor: Point,
    pub up: Point,
    pub states: States,
    pub faces: BTreeMap<States, Vec<Op>>,
    pub a11y: String,
    pub actions: Vec<(String, String)>,
    pub label: Option<String>,
    pub alt: Option<String>,
    pub alt_raw: Option<String>,
    pub popup: Option<Popup>,
    pub menu: Vec<MenuItem>,
    pub sound: String,
    /// The file the theme gives this key alone (`<sound key="keys">`).
    pub own_sound: Option<String>,
    pub shortcut: Option<String>,
    pub letters: Option<Letters>,
    pub lean: bool,
    pub face: Face,
    pub margin: bool,
    pub motion: Option<Motion>,
    /// Keyed by `left`? as Kotlin's `Map<Boolean, MarkFate>`.
    pub fates: Vec<(bool, MarkFate)>,
    pub head: Rect,
    pub content: Rect,
}

impl KeyNode {
    pub fn ops(&self, pressed: bool) -> &[Op] {
        let mut s = self.states.clone();
        if pressed {
            s.insert(KeyState::Pressed);
        }
        self.faces.get(&s).map(Vec::as_slice).unwrap_or_else(|| panic!("no face for {s:?}"))
    }
}

/// Kotlin `Motion`.
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    pub transition: Option<Transition>,
    pub press: Option<Transition>,
    pub press_scale: f64,
    pub press_sink: f64,
    pub effect: Option<KeyEffect>,
}

pub const MAX_PRESS_MS: i32 = 80;

/// Kotlin `KeyEffect`.
#[derive(Clone, Debug, PartialEq)]
pub enum KeyEffect {
    Ripple { file: String, radius: f64, ms: i32 },
    Particles { file: String, count: i32, spread: f64, ms: i32 },
}

impl KeyEffect {
    /// Kotlin `Particles.ends`: each particle's flight, x then y, px; none for a ripple. The same seed gives the same
    /// flight on every platform: kotlin.random's generator, as Android's painter draws it.
    pub fn ends(&self, seed: i32) -> Vec<f64> {
        const JITTER: f64 = 0.6;
        const NEAREST: f64 = 0.5;
        let KeyEffect::Particles { count, spread, .. } = *self else { return Vec::new() };
        let mut r = XorWow::new(seed);
        let mut out = Vec::with_capacity(count.max(0) as usize * 2);
        for i in 0..count {
            let angle = (i as f64 + r.next_double() * JITTER) * 2.0 * std::f64::consts::PI / count as f64;
            let d = spread * (NEAREST + (1.0 - NEAREST) * r.next_double());
            out.push(d * angle.cos());
            out.push(d * angle.sin());
        }
        out
    }
}

/// kotlin.random's `Random(seed)`: XorWow, seeded as Kotlin seeds it.
struct XorWow {
    x: i32,
    y: i32,
    z: i32,
    w: i32,
    v: i32,
    addend: i32,
}

impl XorWow {
    fn new(seed: i32) -> XorWow {
        let (s1, s2) = (seed, seed >> 31);
        let mut r = XorWow { x: s1, y: s2, z: 0, w: 0, v: !s1, addend: (s1 << 10) ^ ((s2 as u32) >> 4) as i32 };
        for _ in 0..64 {
            r.next_int();
        }
        r
    }

    fn next_int(&mut self) -> i32 {
        let mut t = self.x;
        t ^= ((t as u32) >> 2) as i32;
        self.x = self.y;
        self.y = self.z;
        self.z = self.w;
        let v0 = self.v;
        self.w = v0;
        t = (t ^ (t << 1)) ^ v0 ^ (v0 << 4);
        self.v = t;
        self.addend = self.addend.wrapping_add(362437);
        t.wrapping_add(self.addend)
    }

    fn next_bits(&mut self, n: u32) -> i64 {
        ((self.next_int() as u32) >> (32 - n)) as i64
    }

    fn next_double(&mut self) -> f64 {
        let hi = self.next_bits(26);
        let lo = self.next_bits(27);
        ((hi << 27) + lo) as f64 / (1_i64 << 53) as f64
    }
}

/// Kotlin `SlotNode`.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotNode {
    pub kind: String,
    pub id: Option<String>,
    pub bounds: Rect,
    pub ops: Vec<Op>,
    pub ink: Option<Ink>,
    pub list: Option<String>,
    pub direction: Direction,
    pub show: i32,
}

impl SlotNode {
    pub fn new(kind: String, id: Option<String>, bounds: Rect) -> Self {
        SlotNode {
            kind,
            id,
            bounds,
            ops: Vec::new(),
            ink: None,
            list: None,
            direction: Direction::Vertical,
            show: DEFAULT_SHOW,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub color: Argb,
    pub width: f64,
}

/// Kotlin `Op`: one drawing step, px.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Fill { shape: Shape, color: Argb, less: Option<Shape> },
    Gradient { shape: Shape, angle: f64, stops: Vec<(Argb, f64)> },
    NineSlice { shape: Shape, file: String, insets: Vec<i32>, px_per_dp: i32, fallback: Option<Argb> },
    Picture { shape: Shape, blur_dp: Option<f64>, brightness: Option<f64>, over: Option<Argb> },
    Shadow { shape: Shape, blur: f64, color: Argb },
    InnerShadow { shape: Shape, hole: Shape, ring: Rect, blur: f64, color: Argb },
    Stroke { shape: Shape, width: f64, color: Argb },
    Ripple { shape: Shape, color: Argb },
    Text(TextOp),
    Icon { name: String, bx: Rect, tint: Argb, rotation: f64, raster: bool, tint_mask: bool },
    Sticker { file: String, bx: Rect, alpha: f64, stand_in: Vec<Op> },
}

/// Kotlin `Op.Text`.
#[derive(Clone, Debug, PartialEq)]
pub struct TextOp {
    pub text: String,
    pub x: f64,
    pub baseline: f64,
    pub font: String,
    pub weight: i32,
    pub size: f64,
    pub color: Argb,
    pub scale_x: f64,
    pub rotation: f64,
    pub letter_spacing: f64,
    pub stroke: Option<TextStroke>,
    pub shadow: Option<TextShadow>,
    pub part: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStroke {
    pub width: f64,
    pub color: Argb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextShadow {
    pub dx: f64,
    pub dy: f64,
    pub blur: f64,
    pub color: Argb,
}

/// Kotlin `MarkFate`.
#[derive(Clone, Debug, PartialEq)]
pub enum MarkFate {
    AsSet,
    Shortened(String),
    Sign,
    Dropped,
}

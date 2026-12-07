//! Kotlin `KeyMarks`: where a key's two marks go.
use crate::kt::OMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum At {
    TopRight,
    BottomRight,
    TopLeft,
    BottomLeft,
    Top,
    Bottom,
    None,
}

impl At {
    pub const SYMBOL_DEFAULT: At = At::TopRight;
    pub const SHORTCUT_DEFAULT: At = At::TopLeft;

    pub fn corner(self) -> Option<Slot> {
        match self {
            At::TopRight => Some(Slot::TopRight),
            At::BottomRight => Some(Slot::BottomRight),
            At::TopLeft => Some(Slot::TopLeft),
            At::BottomLeft => Some(Slot::BottomLeft),
            _ => None,
        }
    }

    pub fn yielded(self) -> At {
        match self {
            At::TopRight => At::BottomRight,
            At::BottomRight => At::TopRight,
            At::TopLeft => At::BottomLeft,
            At::BottomLeft => At::TopLeft,
            At::Top | At::Bottom => At::TopRight,
            At::None => At::None,
        }
    }

    pub fn middle(self) -> bool {
        matches!(self, At::Top | At::Bottom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spots {
    pub symbol: At,
    pub shortcut: At,
}

pub fn settled(symbol: At, shortcut: At) -> Spots {
    Spots { symbol: if symbol == shortcut && symbol != At::None { symbol.yielded() } else { symbol }, shortcut }
}

pub const LOW_ORDER: [At; 4] = [At::TopRight, At::BottomRight, At::TopLeft, At::BottomLeft];
pub const TOP_ORDER: [At; 4] = [At::TopRight, At::TopLeft, At::BottomRight, At::BottomLeft];

pub fn low_order(at: At) -> [At; 4] {
    if at == At::Top { TOP_ORDER } else { LOW_ORDER }
}

pub fn on_keys(symbol_at: At, shortcut_at: At, landscape: bool, compact: bool) -> Spots {
    let s = settled(symbol_at, shortcut_at);
    if !landscape && !compact {
        return s;
    }
    if s.symbol.middle() && s.shortcut.middle() {
        return Spots { symbol: by_edge(s.symbol), shortcut: by_edge(s.shortcut) };
    }
    let symbol = if !s.symbol.middle() {
        s.symbol
    } else {
        *low_order(s.symbol).iter().find(|a| **a != s.shortcut).expect("four corners")
    };
    let shortcut = if !s.shortcut.middle() {
        s.shortcut
    } else {
        *low_order(s.shortcut).iter().find(|a| **a != symbol).expect("four corners")
    };
    Spots { symbol, shortcut }
}

fn by_edge(at: At) -> At {
    if at == At::Top { At::TopRight } else { At::BottomRight }
}

pub fn shortcut_slot(at: At) -> Option<Slot> {
    match at {
        At::Top => Some(Slot::Top),
        At::Bottom => Some(Slot::Bottom),
        _ => at.corner(),
    }
}

pub fn symbol_slot(symbol_at: At, shortcut_at: At, landscape: bool, compact: bool) -> Option<Slot> {
    match on_keys(symbol_at, shortcut_at, landscape, compact).symbol {
        At::Top => Some(Slot::Top),
        At::Bottom => Some(Slot::Below),
        s => s.corner(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Top,
    Bottom,
    Below,
}

impl Slot {
    pub fn left(self) -> bool {
        matches!(self, Slot::TopLeft | Slot::BottomLeft)
    }
    pub fn right(self) -> bool {
        matches!(self, Slot::TopRight | Slot::BottomRight)
    }
    pub fn bottom(self) -> bool {
        matches!(self, Slot::BottomLeft | Slot::BottomRight | Slot::Bottom | Slot::Below)
    }
    pub fn mirrored(self) -> Slot {
        match self {
            Slot::TopLeft => Slot::BottomLeft,
            Slot::BottomLeft => Slot::TopLeft,
            Slot::TopRight => Slot::BottomRight,
            Slot::BottomRight => Slot::TopRight,
            Slot::Top => Slot::Bottom,
            Slot::Bottom | Slot::Below => Slot::Top,
        }
    }
    pub fn centred(self) -> bool {
        !self.left() && !self.right()
    }
}

/// Kotlin `Placed`: slots in the order put.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed<T> {
    pub at: OMap<Slot, T>,
}

impl<T: PartialEq + Clone> Placed<T> {
    pub fn get(&self, slot: Slot) -> Option<&T> {
        self.at.iter().find(|(s, _)| *s == slot).map(|(_, t)| t)
    }
    pub fn slot_of(&self, t: &T) -> Option<Slot> {
        self.at.iter().find(|(_, v)| v == t).map(|(s, _)| *s)
    }
}

fn put<T>(out: &mut OMap<Slot, T>, s: Slot, t: T) {
    match out.iter_mut().find(|(k, _)| *k == s) {
        Some(e) => e.1 = t,
        None => out.push((s, t)),
    }
}

pub fn place<T>(
    symbol: Option<T>,
    shortcut: Option<T>,
    symbol_at: At,
    shortcut_at: At,
    landscape: bool,
    compact: bool,
) -> Placed<T> {
    let mut out = Vec::new();
    let ss = shortcut_slot(on_keys(symbol_at, shortcut_at, landscape, compact).shortcut);
    if let (Some(t), Some(s)) = (shortcut, ss) {
        put(&mut out, s, t);
    }
    if let (Some(t), Some(s)) = (symbol, symbol_slot(symbol_at, shortcut_at, landscape, compact)) {
        put(&mut out, s, t);
    }
    Placed { at: out }
}

pub fn place_function<T>(
    up: Option<T>,
    down: Option<T>,
    up_on: bool,
    down_on: bool,
    up_at: At,
    down_at: At,
    landscape: bool,
    compact: bool,
) -> Placed<T> {
    let mut out = Vec::new();
    let s = settled(up_at, down_at);
    let up_slot = shortcut_slot(on_keys(s.shortcut, s.symbol, landscape, compact).shortcut);
    let down_slot = shortcut_slot(on_keys(s.symbol, s.shortcut, landscape, compact).shortcut);
    if let (Some(u), true, Some(sl)) = (up, up_on, up_slot) {
        put(&mut out, sl, u);
    }
    if let (Some(d), true, Some(sl)) = (down, down_on, down_slot) {
        put(&mut out, sl, d);
    }
    Placed { at: out }
}

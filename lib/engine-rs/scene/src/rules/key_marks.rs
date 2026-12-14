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
    /// The middle of the key's left or right edge: a character key's left and right swipes' by default. After None:
    /// the doors pass a place by its index.
    Left,
    Right,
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

    pub fn side(self) -> Option<Slot> {
        match self {
            At::Left => Some(Slot::Left),
            At::Right => Some(Slot::Right),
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
            // left and right never move for up and down
            At::Left | At::Right | At::None => self,
        }
    }

    pub fn middle(self) -> bool {
        matches!(self, At::Top | At::Bottom)
    }
}

/// The places as the settings store them (`swipe_up_position` and the others), in the pickers' order.
pub const STORED: [(At, &str); 9] = [
    (At::TopRight, "TopRight"),
    (At::BottomRight, "BottomRight"),
    (At::TopLeft, "TopLeft"),
    (At::BottomLeft, "BottomLeft"),
    (At::Top, "Top"),
    (At::Bottom, "Bottom"),
    (At::Left, "Left"),
    (At::Right, "Right"),
    (At::None, "None"),
];

pub fn stored_at(name: &str) -> Option<At> {
    STORED.iter().find(|p| p.1 == name).map(|p| p.0)
}

pub fn stored_name(at: At) -> &'static str {
    STORED.iter().find(|p| p.0 == at).map_or("None", |p| p.1)
}

/// Up's, down's, left's and right's places before the user picks any.
pub const PLACES_DEFAULT: [At; 4] = [At::SYMBOL_DEFAULT, At::SHORTCUT_DEFAULT, At::Left, At::Right];

/// [mark_places] of the stored names, each of `names` not read its way's default; by stored name, the way's index or -1.
pub fn mark_places_stored(on: &[bool], names: &[String]) -> Vec<(&'static str, i32)> {
    let on: [bool; 4] = std::array::from_fn(|w| on.get(w).copied().unwrap_or(false));
    let at = std::array::from_fn(|w| names.get(w).and_then(|n| stored_at(n)).unwrap_or(PLACES_DEFAULT[w]));
    mark_places(on, at).into_iter().map(|(place, way)| (stored_name(place), way.map_or(-1, |w| w as i32))).collect()
}

/// For the 滑动图标位置 picker: each of the nine places and which of the four ways (up, down, left, right by index), of
/// those `on`, has it, the first of them in that order where two do; 不显示 none's.
pub fn mark_places(on: [bool; 4], at: [At; 4]) -> Vec<(At, Option<usize>)> {
    let taken = |place: At| (place != At::None).then(|| (0..4).find(|&w| on[w] && at[w] == place)).flatten();
    STORED.iter().map(|&(place, _)| (place, taken(place))).collect()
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
        _ => at.corner().or(at.side()),
    }
}

pub fn symbol_slot(symbol_at: At, shortcut_at: At, landscape: bool, compact: bool) -> Option<Slot> {
    match on_keys(symbol_at, shortcut_at, landscape, compact).symbol {
        At::Top => Some(Slot::Top),
        At::Bottom => Some(Slot::Below),
        s => s.corner().or(s.side()),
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
    /// The middle of the key's left or right edge.
    Left,
    Right,
}

impl Slot {
    pub fn left(self) -> bool {
        matches!(self, Slot::TopLeft | Slot::BottomLeft | Slot::Left)
    }
    pub fn right(self) -> bool {
        matches!(self, Slot::TopRight | Slot::BottomRight | Slot::Right)
    }
    pub fn side(self) -> bool {
        matches!(self, Slot::Left | Slot::Right)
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
            Slot::Left | Slot::Right => self,
        }
    }
    pub fn centred(self) -> bool {
        !self.left() && !self.right()
    }
}

/// Where a mark goes on a landscape or compact key, too short for one at the middle of a side or edge: the first of
/// its corners not in `used`, none where both are.
pub fn cornered(slot: Slot, used: &[Slot]) -> Option<Slot> {
    let corners: &[Slot] = match slot {
        Slot::Left => &[Slot::TopLeft, Slot::BottomLeft],
        Slot::Right => &[Slot::TopRight, Slot::BottomRight],
        _ => return (!used.contains(&slot)).then_some(slot),
    };
    corners.iter().copied().find(|c| !used.contains(c))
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

#[cfg(test)]
mod places_tests {
    use super::*;

    #[test]
    fn each_place_names_the_first_way_on_there() {
        let names = |v: [&str; 4]| v.map(String::from).to_vec();
        let places = mark_places_stored(&[true, true, true, false], &names(["Left", "TopLeft", "Left", "Left"]));
        assert_eq!(places.len(), 9);
        let way = |p: &str| places.iter().find(|(n, _)| *n == p).unwrap().1;
        assert_eq!((way("Left"), way("TopLeft"), way("TopRight"), way("Right"), way("None")), (0, 1, -1, -1, -1));
        // right off takes no place; the defaults where none is stored
        let places = mark_places_stored(&[true, true, false, false], &[]);
        assert_eq!(places.iter().filter(|(_, w)| *w >= 0).count(), 2);
        assert_eq!(At::Left.yielded(), At::Left, "up and down never move to or from the sides");
    }
}

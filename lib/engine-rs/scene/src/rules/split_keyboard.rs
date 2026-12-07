//! Kotlin `SplitKeyboard`.
pub const HALF_KEYS: usize = 5;
pub const KEY_DP: i32 = 48;
pub const MIN_GAP: f64 = 0.12;
pub const MAX_GAP: f64 = 0.4;
const LETTER: f64 = 0.1;
pub const DOCK_SHARE: f64 = 0.42;
pub const DOCK_MIN_DP: i32 = 320;
pub const DOCK_MAX_DP: i32 = 420;
pub const DOCK_MIN_FREE_DP: i32 = 120;
pub const ONE_HANDED_SHARE: f64 = 0.8;
pub const ONE_HANDED_MIN_FREE_DP: i32 = 56;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dock {
    Right,
    Left,
    Full,
}

pub fn dock_width(width_dp: i32) -> i32 {
    ((width_dp as f64 * DOCK_SHARE) as i32).clamp(DOCK_MIN_DP, DOCK_MAX_DP).min(width_dp)
}

pub fn side(dock: Dock, splitting: bool, letters_shown: bool, width_dp: i32) -> Option<Dock> {
    if !splitting || letters_shown || dock == Dock::Full {
        return None;
    }
    (width_dp - dock_width(width_dp) >= DOCK_MIN_FREE_DP).then_some(dock)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub side: Dock,
    pub width_dp: i32,
}

pub fn placement(
    one_handed: Dock,
    dock: Dock,
    splitting: bool,
    letters_shown: bool,
    width_dp: i32,
) -> Option<Placement> {
    if splitting {
        return side(dock, true, letters_shown, width_dp)
            .map(|s| Placement { side: s, width_dp: dock_width(width_dp) });
    }
    if one_handed == Dock::Full {
        return None;
    }
    let w = ((width_dp as f64 * ONE_HANDED_SHARE) as i32).min(DOCK_MAX_DP);
    (width_dp - w >= ONE_HANDED_MIN_FREE_DP).then_some(Placement { side: one_handed, width_dp: w })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Letters,
    OtherLayout,
    Picker,
    Clipboard,
    ExpandedCandidates,
    Other,
}

pub fn docks(window: Window, letters_last: bool) -> bool {
    match window {
        Window::OtherLayout | Window::Picker | Window::Clipboard => true,
        Window::ExpandedCandidates => !letters_last,
        Window::Letters | Window::Other => false,
    }
}

pub struct Sizes {
    pub gap: f64,
    pub letter: f64,
}

impl Sizes {
    pub fn new(width_dp: i32) -> Sizes {
        let gap = crate::shape::coerce_in(
            1.0 - 2.0 * HALF_KEYS as f64 * KEY_DP as f64 / width_dp.max(1) as f64,
            MIN_GAP,
            MAX_GAP,
        );
        Sizes { gap, letter: (1.0 - gap) / 2.0 / HALF_KEYS as f64 }
    }

    pub fn width(&self, width: f64) -> f64 {
        width / LETTER * self.letter
    }

    pub fn row<K: Clone>(&self, left: &[K], right: &[K], gap: K) -> Vec<(K, f64)> {
        assert!(left.len() == HALF_KEYS && right.len() == HALF_KEYS, "a half of other than {HALF_KEYS} keys");
        let mut v: Vec<(K, f64)> = left.iter().map(|k| (k.clone(), self.letter)).collect();
        v.push((gap, self.gap));
        v.extend(right.iter().map(|k| (k.clone(), self.letter)));
        v
    }
}

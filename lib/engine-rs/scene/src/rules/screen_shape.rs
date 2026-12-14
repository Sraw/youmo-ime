//! Kotlin `ScreenShape` and `KeyTextScale`.
pub const WIDE_DP: i32 = 600;

pub fn landscape(turned: bool, width_dp: i32) -> bool {
    turned || width_dp >= WIDE_DP
}

pub const COMPACT_TEXT: f64 = 0.9;

/// Kotlin `KeyTextScale.of`.
pub fn text_scale(compact: bool, floating: Option<f64>) -> f64 {
    crate::shape::kmin(if compact { COMPACT_TEXT } else { 1.0 }, floating.unwrap_or(1.0))
}

/// A display short side this wide or more (a foldable's inner screen, a tablet) is a large screen.
pub const LARGE_SHORT_SIDE_DP: i32 = 600;

/// What a platform's keyboard can do on a large screen; iOS passes neither and stays a phone's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    pub splits: bool,
    pub side_zone: bool,
}

impl Caps {
    pub const NONE: Caps = Caps { splits: false, side_zone: false };
    pub const ALL: Caps = Caps { splits: true, side_zone: true };

    fn any(self) -> bool {
        self.splits || self.side_zone
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenClass {
    Phone,
    PhoneTurned,
    Large,
}

/// By size alone: a fold's state is not known on every platform, a window's size is (Pura X's outer screen, a tablet's split view).
pub fn screen_class(width_dp: i32, height_dp: i32, caps: Caps) -> ScreenClass {
    if caps.any() && width_dp.min(height_dp) >= LARGE_SHORT_SIDE_DP {
        ScreenClass::Large
    } else if width_dp >= height_dp {
        ScreenClass::PhoneTurned
    } else {
        ScreenClass::Phone
    }
}

/// The rows' large sizes go by the short side alone, for platforms that pass no caps too.
pub fn large_short_side(width_dp: i32, height_dp: i32) -> bool {
    width_dp.min(height_dp) >= LARGE_SHORT_SIDE_DP
}

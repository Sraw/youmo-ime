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

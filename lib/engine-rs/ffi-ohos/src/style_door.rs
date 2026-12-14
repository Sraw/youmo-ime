//! 悬浮键盘 and 单手模式 for HarmonyOS: board's `keyboard_style` over the settings Android stores it in
//! (`keyboard_style_portrait`/`_landscape` and `_under`, `one_handed_side`), the one-handed keys' side and width
//! (`split_keyboard`, as the scene places them), and the floating keyboard's size and place (`floating`). HarmonyOS
//! does not split: a split kept from Android's backup shows as 普通 and is written back as it was.
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use youmo_board::floating::{self, Bounds, Size, Spot};
use youmo_board::keyboard_style::{KeyboardStyle, StyleState, Under};
use youmo_scene::rules::split_keyboard::{self, Dock};

// Kotlin's enum names, as stored
const STYLES: [(&str, KeyboardStyle); 4] = [
    ("NORMAL", KeyboardStyle::Normal),
    ("SPLIT", KeyboardStyle::Split),
    ("FLOATING", KeyboardStyle::Floating),
    ("ONE_HANDED", KeyboardStyle::OneHanded),
];
const UNDERS: [(&str, Under); 4] = [
    ("NORMAL", Under::Normal),
    ("SPLIT", Under::Split),
    ("ONE_HANDED_OVER_NORMAL", Under::OneHandedOverNormal),
    ("ONE_HANDED_OVER_SPLIT", Under::OneHandedOverSplit),
];

fn state(style: &str, under: &str) -> StyleState {
    let style = STYLES.iter().find(|(n, _)| *n == style).map(|(_, s)| *s);
    let under = UNDERS.iter().find(|(n, _)| *n == under).map(|(_, u)| *u);
    StyleState::of(style, under, false)
}

fn name<T: PartialEq>(all: &[(&str, T)], of: T) -> String {
    all.iter().find(|(_, v)| *v == of).map_or("", |(n, _)| *n).to_string()
}

/// What [style] over [under] shows here ("" for none stored): split, which HarmonyOS has not, as normal.
pub fn shown(style: &str, under: &str) -> KeyboardStyle {
    match state(style, under).style() {
        KeyboardStyle::Split => KeyboardStyle::Normal,
        s => s,
    }
}

/// The toolbar's or ⋯'s 悬浮键盘 or 单手模式 ([to]): on, or back to what was under it; stored style and under.
pub fn toggled(style: &str, under: &str, to: KeyboardStyle) -> (String, String) {
    let s = state(style, under);
    let s = match to {
        KeyboardStyle::Floating if s.style() == to => s.floating_off(),
        KeyboardStyle::OneHanded if s.style() == to => s.one_handed_off(),
        _ => s.set(to),
    };
    (name(&STYLES, s.style()), name(&UNDERS, s.under()))
}

/// One-handed at [side] (`Left`, else right) on a keyboard [width_dp] wide: the keys' side (left) and width in dp;
/// none where too narrow to leave room beside them.
pub fn hand_place(side: &str, width_dp: i32) -> Option<(bool, i32)> {
    let dock = if side == "Left" { Dock::Left } else { Dock::Right };
    split_keyboard::placement(dock, Dock::Right, false, true, width_dp).map(|p| (p.side == Dock::Left, p.width_dp))
}

/// The floating keyboard's size (KeyboardArea.floatingSize): the width kept (negative: never resized) within what fits
/// a room [room_px] high beside bars [bars_px] high; the docked keyboard [docked_width_dp] wide with keys
/// [docked_keys_px] high.
pub fn float_size(
    kept_width_dp: f32,
    screen_width_dp: i32,
    docked_width_dp: i32,
    docked_keys_px: i32,
    bars_px: i32,
    room_px: i32,
) -> (Size, Bounds) {
    let bounds = floating::bounds(screen_width_dp, docked_width_dp, docked_keys_px, bars_px, room_px);
    (floating::size(kept_width_dp, screen_width_dp, docked_keys_px, bounds), bounds)
}

object! {
    /// A shape's 键盘样式 and what is under it, as stored.
    pub struct StoredStyle {
        pub style: String,
        pub under: String,
    }
}

object! {
    /// Beside a split's docked narrow keyboard on a large screen, in vp from the left: `kind` `Pad` or `Columns`, none when
    /// `area_width` is 0.
    pub struct WidePlace {
        pub board_x: i32,
        pub kind: String,
        pub area_x: i32,
        pub area_width: i32,
    }
}

/// [side] `Pad`/`Columns`/`None`, [dock] `Right`/`Left`/`Full` as stored; the large screen is [screen_class]'s.
pub fn wide_place(large: bool, side: &str, dock: &str, narrow: bool, width_dp: i32) -> Option<WidePlace> {
    use split_keyboard::{AreaKind, WideSide};
    let side = match side {
        "Columns" => WideSide::Columns,
        "None" => WideSide::None,
        _ => WideSide::Pad,
    };
    let dock = match dock {
        "Left" => Dock::Left,
        "Full" => Dock::Full,
        _ => Dock::Right,
    };
    let placed = split_keyboard::placement(Dock::Full, dock, true, false, width_dp);
    split_keyboard::wide(large, side, placed, narrow, width_dp).map(|w| WidePlace {
        board_x: w.board_x_dp,
        kind: match w.area.map(|a| a.kind) {
            Some(AreaKind::Pad) => "Pad",
            Some(AreaKind::Columns) => "Columns",
            None => "",
        }
        .into(),
        area_x: w.area.map_or(0, |a| a.x_dp),
        area_width: w.area.map_or(0, |a| a.width_dp),
    })
}

/// `Phone`, `PhoneTurned` or `Large`; HarmonyOS draws both the split and the side area.
pub fn screen_class_name(width_dp: i32, height_dp: i32) -> &'static str {
    use youmo_scene::rules::screen_shape::{self as shape, Caps, ScreenClass};
    match shape::screen_class(width_dp, height_dp, Caps::ALL) {
        ScreenClass::Phone => "Phone",
        ScreenClass::PhoneTurned => "PhoneTurned",
        ScreenClass::Large => "Large",
    }
}

#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn screen_class(width_dp: i32, height_dp: i32) -> String {
    screen_class_name(width_dp, height_dp).into()
}

#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn wide_side_place(large: bool, side: String, dock: String, narrow: bool, width_dp: i32) -> Option<WidePlace> {
    wide_place(large, &side, &dock, narrow, width_dp)
}

object! {
    /// The one-handed keys: at the left or not, and their width in vp.
    pub struct HandPlace {
        pub left: bool,
        pub width: i32,
    }
}

object! {
    /// `width_dp` in vp, `keys_height_px` the keys' px; the scene's text and its vp scaled by `text_scale` and `resize`;
    /// the width a resize goes to, `min_dp` to `max_dp`.
    pub struct FloatSize {
        pub width_dp: i32,
        pub keys_height_px: i32,
        pub text_scale: f64,
        pub resize: f64,
        pub min_dp: i32,
        pub max_dp: i32,
    }
}

object! {
    /// A share of the room each way, 0 at its left (top) and 1 at its right (bottom); or a place in px.
    pub struct FloatSpot {
        pub x: f64,
        pub y: f64,
    }
}

#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn spot_of(s: Spot) -> FloatSpot {
    FloatSpot { x: f64::from(s.x), y: f64::from(s.y) }
}

#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn keyboard_style_shown(style: String, under: String) -> String {
    name(&STYLES, shown(&style, &under))
}

/// [to]: `FLOATING` or `ONE_HANDED`.
#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn keyboard_style_toggled(style: String, under: String, to: String) -> StoredStyle {
    // a name it does not know leaves the stored style as it is
    let Some(to) = STYLES.iter().find(|(n, _)| *n == to).map(|(_, s)| *s) else { return StoredStyle { style, under } };
    let (style, under) = toggled(&style, &under, to);
    StoredStyle { style, under }
}

#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn one_handed_place(side: String, width_dp: i32) -> Option<HandPlace> {
    hand_place(&side, width_dp).map(|(left, width)| HandPlace { left, width })
}

#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn floating_size(
    kept_width_dp: f64,
    screen_width_dp: i32,
    docked_width_dp: i32,
    docked_keys_px: i32,
    bars_px: i32,
    room_px: i32,
) -> FloatSize {
    let (s, b) = float_size(kept_width_dp as f32, screen_width_dp, docked_width_dp, docked_keys_px, bars_px, room_px);
    FloatSize {
        width_dp: s.width_dp,
        keys_height_px: s.keys_height_px,
        text_scale: f64::from(s.text_scale),
        resize: f64::from(s.resize),
        min_dp: b.min_dp,
        max_dp: b.max_dp,
    }
}

/// Kept per orientation (negative: never), else the one place 0.6.0 kept.
#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn floating_kept_spot(x: f64, y: f64, old: FloatSpot) -> FloatSpot {
    spot_of(floating::kept_spot(x as f32, y as f32, Spot { x: old.x as f32, y: old.y as f32 }))
}

/// Where a keyboard [w] by [h] at [spot] goes in a room [room_w] by [room_h], in px from its corner.
#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn floating_place(spot: FloatSpot, w: f64, h: f64, room_w: f64, room_h: f64) -> FloatSpot {
    let (x, y) = floating::place(
        Spot { x: spot.x as f32, y: spot.y as f32 },
        (w as f32, h as f32),
        (room_w as f32, room_h as f32),
    );
    FloatSpot { x: f64::from(x), y: f64::from(y) }
}

/// The spot of one at [left], [top] (px from the room's corner), kept within it.
#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn floating_spot(left: f64, top: f64, w: f64, h: f64, room_w: f64, room_h: f64) -> FloatSpot {
    spot_of(floating::spot(left as f32, top as f32, (w as f32, h as f32), (room_w as f32, room_h as f32)))
}

/// Whether a resize by the strip's handle moves the bottom: away from the strip, unless the keyboard touches the room's
/// edge on that side.
#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn floating_grows_down(handle_bottom: bool, top: f64, bottom: f64, room_top: f64, room_bottom: f64) -> bool {
    floating::grows_down(handle_bottom, top as f32, bottom as f32, room_top as f32, room_bottom as f32)
}

/// A resize by the strip's left button, its right corner staying (Android's RustFloatingResize).
#[cfg(target_env = "ohos")]
#[napi]
pub struct FloatingResize(floating::Resize);

#[cfg(target_env = "ohos")]
#[napi]
impl FloatingResize {
    /// `across_px` the room left of the staying corner, `along_px` the room the way it grows.
    #[napi(constructor, catch_unwind)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        width_dp: i32,
        density: f64,
        width_px: f64,
        height_px: f64,
        keys_height_px: f64,
        down: bool,
        across_px: f64,
        along_px: f64,
        min_dp: i32,
        max_dp: i32,
    ) -> Self {
        let start = floating::Resized {
            width_dp,
            density: density as f32,
            width_px: width_px as f32,
            height_px: height_px as f32,
            keys_height_px: keys_height_px as f32,
            down,
            across_px: across_px as f32,
            along_px: along_px as f32,
        };
        FloatingResize(floating::Resize::new(start, Bounds { min_dp, max_dp }))
    }

    /// The width for a finger moved [dx], [dy] px from where it went down.
    #[napi(catch_unwind)]
    pub fn width_dp(&self, dx: f64, dy: f64) -> i32 {
        self.0.width_dp(dx as f32, dy as f32)
    }

    /// The screen reader's 放大 (bigger) or 缩小: a tenth of [now_dp].
    #[napi(catch_unwind)]
    pub fn step(&self, now_dp: i32, bigger: bool) -> i32 {
        self.0.step(now_dp, bigger)
    }

    /// At its least or most: `min`, `max`, else "".
    #[napi(catch_unwind)]
    pub fn limit(&self, width_dp: i32) -> String {
        match self.0.limit(width_dp) {
            floating::Limit::Min => "min",
            floating::Limit::Max => "max",
            floating::Limit::None => "",
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unfolded_screen_is_large_and_its_pad_goes_beside_the_nine_keys() {
        assert_eq!("Large", screen_class_name(673, 841));
        assert_eq!("Phone", screen_class_name(337, 841));
        assert_eq!("PhoneTurned", screen_class_name(851, 393));
        let p = wide_place(true, "Pad", "Right", true, 673).unwrap();
        assert_eq!(("Pad", 0), (p.kind.as_str(), p.area_x));
        assert!(p.board_x > p.area_width);
        let c = wide_place(true, "Columns", "Left", true, 673).unwrap();
        assert_eq!("Columns", c.kind);
        assert!(wide_place(true, "None", "Right", true, 673).is_none());
        assert!(wide_place(false, "Pad", "Right", true, 851).is_none());
    }

    #[test]
    fn the_toolbar_turns_one_handed_on_and_back() {
        assert_eq!(shown("", ""), KeyboardStyle::Normal, "none stored: 普通");
        let (s, u) = toggled("", "", KeyboardStyle::OneHanded);
        assert_eq!((s.as_str(), u.as_str()), ("ONE_HANDED", "NORMAL"));
        assert_eq!(shown(&s, &u), KeyboardStyle::OneHanded);
        assert_eq!(toggled(&s, &u, KeyboardStyle::OneHanded), ("NORMAL".into(), "NORMAL".into()));
    }

    #[test]
    fn floating_over_one_handed_comes_back_one_handed() {
        let (s, u) = toggled("ONE_HANDED", "NORMAL", KeyboardStyle::Floating);
        assert_eq!((s.as_str(), u.as_str()), ("FLOATING", "ONE_HANDED_OVER_NORMAL"));
        assert_eq!(shown(&s, &u), KeyboardStyle::Floating);
        assert_eq!(toggled(&s, &u, KeyboardStyle::Floating), ("ONE_HANDED".into(), "NORMAL".into()));
        // one-handed while floating ends the floating
        assert_eq!(toggled("FLOATING", "NORMAL", KeyboardStyle::OneHanded), ("ONE_HANDED".into(), "NORMAL".into()));
    }

    #[test]
    fn a_split_from_android_shows_normal_and_is_kept() {
        assert_eq!(shown("SPLIT", "SPLIT"), KeyboardStyle::Normal);
        let (s, u) = toggled("SPLIT", "SPLIT", KeyboardStyle::Floating);
        assert_eq!(toggled(&s, &u, KeyboardStyle::Floating), ("SPLIT".into(), "SPLIT".into()));
    }

    #[test]
    fn one_handed_keys_take_most_of_the_width_at_the_side() {
        assert_eq!(hand_place("Left", 393), Some((true, 314)));
        assert_eq!(hand_place("Right", 852), Some((false, 420)));
        assert_eq!(hand_place("Right", 200), None, "no room beside");
    }

    #[test]
    fn the_floating_keyboard_is_narrower_and_its_kept_width_bounded() {
        let (s, b) = float_size(-1.0, 360, 360, 700, 300, 2000);
        assert_eq!(s.width_dp, 300, "0.7 of the screen, at least 300");
        assert_eq!(s.resize, 1.0);
        assert_eq!((b.min_dp, b.max_dp), (260, 360));
        let (wide, _) = float_size(1000.0, 360, 360, 700, 300, 2000);
        assert_eq!(wide.width_dp, 360, "no wider than docked");
        assert!(wide.keys_height_px > s.keys_height_px);
    }
}

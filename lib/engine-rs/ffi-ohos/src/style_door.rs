//! 分体、悬浮键盘 and 单手模式 for HarmonyOS: board's `keyboard_style` over the settings Android stores it in
//! (`keyboard_style_portrait`/`_landscape` and `_under`, `one_handed_side`, `split_dock`, `wide_side`), the docked or
//! one-handed keys' side and width and the side area beside them (`split_keyboard`, as Android's InputView places them),
//! and the floating keyboard's size and place (`floating`).
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use youmo_board::floating::{self, Bounds, Size, Spot};
#[cfg(target_env = "ohos")]
use youmo_board::shell_style::{
    board_splits, hand_place, own_style, own_styled, shown, split_dock_offered, split_place, style_name, style_named,
    style_picked, style_row, toggled,
};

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
    /// A split keyboard's keys docked at a side (Android's InputView with its WideSidePlacing), in vp from the left: the
    /// keys' place; the side area (`area_kind` `Pad` or `Columns`, none where `area_width` is 0); the room
    /// the swap button is centred in (none where `swap_width` is 0).
    pub struct SplitPlace {
        pub board_x: i32,
        pub board_width: i32,
        pub area_kind: String,
        pub area_x: i32,
        pub area_width: i32,
        pub swap_x: i32,
        pub swap_width: i32,
    }
}

#[cfg(target_env = "ohos")]
#[napi(js_name = "keyboardStyleRow", catch_unwind)]
pub fn style_row_napi(stored: StoredStyle, landscape: bool, short_dp: i32, long_dp: i32) -> String {
    style_row(&stored.style, &stored.under, landscape, short_dp, long_dp)
}

#[cfg(target_env = "ohos")]
#[napi(js_name = "keyboardStylePicked", catch_unwind)]
pub fn style_picked_napi(stored: StoredStyle, landscape: bool, short_dp: i32, long_dp: i32, to: String) -> StoredStyle {
    let (style, under) = style_picked((&stored.style, &stored.under), landscape, short_dp, long_dp, &to);
    StoredStyle { style, under }
}

/// `screen_shape::landscape`: turned, or wide enough to be laid out as turned (an unfolded foldable upright).
#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn screen_landscape(width_dp: i32, height_dp: i32) -> bool {
    youmo_scene::rules::screen_shape::landscape(width_dp > height_dp, width_dp)
}

#[cfg(target_env = "ohos")]
#[allow(clippy::too_many_arguments)]
#[napi(js_name = "splitPlace", catch_unwind)]
pub fn split_place_napi(
    dock: String,
    side: String,
    window: String,
    letters_last: bool,
    narrow: bool,
    width_dp: i32,
    cut_left: i32,
    cut_right: i32,
) -> Option<SplitPlace> {
    let p = split_place(&dock, &side, &window, letters_last, narrow, width_dp, (cut_left, cut_right))?;
    Some(SplitPlace {
        board_x: p.board_x,
        board_width: p.board_width,
        area_kind: p.area_kind.into(),
        area_x: p.area_x,
        area_width: p.area_width,
        swap_x: p.swap_x,
        swap_width: p.swap_width,
    })
}

#[cfg(target_env = "ohos")]
#[napi(js_name = "splitDockOffered", catch_unwind)]
pub fn split_dock_offered_napi(
    portrait: StoredStyle,
    turned: StoredStyle,
    short_dp: i32,
    long_dp: i32,
    boards: String,
    users: String,
) -> bool {
    let (portrait, turned) = ((&*portrait.style, &*portrait.under), (&*turned.style, &*turned.under));
    split_dock_offered(portrait, turned, short_dp, long_dp, &boards, &users)
}

#[cfg(target_env = "ohos")]
#[napi(js_name = "boardSplits", catch_unwind)]
pub fn board_splits_napi(stored: StoredStyle, landscape: bool, width_dp: i32, boards: String, board: String) -> bool {
    board_splits((&stored.style, &stored.under), landscape, width_dp, &boards, &board)
}

#[cfg(target_env = "ohos")]
#[napi(js_name = "boardOwnStyle", catch_unwind)]
pub fn own_style_napi(boards: String, landscape: bool, board: String) -> String {
    own_style(&boards, landscape, &board)
}

#[cfg(target_env = "ohos")]
#[napi(js_name = "boardOwnStyled", catch_unwind)]
pub fn own_styled_napi(boards: String, landscape: bool, board: String, to: String) -> String {
    own_styled(&boards, landscape, &board, &to)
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
pub fn keyboard_style_shown(style: String, under: String, landscape: bool, width_dp: i32) -> String {
    style_name(shown(&style, &under, landscape, width_dp))
}

/// [to]: `FLOATING` or `ONE_HANDED`.
#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn keyboard_style_toggled(style: String, under: String, landscape: bool, width_dp: i32, to: String) -> StoredStyle {
    // a name it does not know leaves the stored style as it is
    let Some(to) = style_named(&to) else { return StoredStyle { style, under } };
    let (style, under) = toggled(&style, &under, landscape, width_dp, to);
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

/// The height the floating keyboard moves in, px below [top_inset]; [over_bar]: the docking zone's mark over the system
/// row, not above it.
#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn floating_room(window_height: f64, top_inset: f64, bottom_inset: f64, mark: f64, over_bar: bool) -> f64 {
    f64::from(floating::room(window_height as f32, top_inset as f32, bottom_inset as f32, mark as f32, over_bar))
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

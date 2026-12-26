//! 分体、悬浮键盘 and 单手模式 for HarmonyOS: board's `keyboard_style` over the settings Android stores it in
//! (`keyboard_style_portrait`/`_landscape` and `_under`, `one_handed_side`, `split_dock`, `wide_side`), the docked or
//! one-handed keys' side and width and the side area beside them (`split_keyboard`, as Android's InputView places them),
//! and the floating keyboard's size and place (`floating`).
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use youmo_board::board_styles::BoardStyles;
use youmo_board::floating::{self, Bounds, Size, Spot};
use youmo_board::keyboard_style::{
    KeyboardStyle, STYLE_NAMES as STYLES, StyleState, UNDER_NAMES as UNDERS, default_splits,
};
use youmo_scene::rules::split_keyboard::{self, Dock};

// [landscape] as screen_shape::landscape has it, [width_dp] the screen's: a wide one splits where nothing is stored
fn state(style: &str, under: &str, landscape: bool, width_dp: i32) -> StyleState {
    StyleState::stored(style, under, default_splits(landscape, width_dp))
}

fn name<T: PartialEq>(all: &[(&str, T)], of: T) -> String {
    all.iter().find(|(_, v)| *v == of).map_or("", |(n, _)| *n).to_string()
}

/// What [style] over [under] shows ("" for none stored) on a screen [width_dp] wide, [landscape] as
/// `screen_shape::landscape` says (an unfolded foldable upright is).
pub fn shown(style: &str, under: &str, landscape: bool, width_dp: i32) -> KeyboardStyle {
    state(style, under, landscape, width_dp).style()
}

/// The toolbar's or ⋯'s 悬浮键盘 or 单手模式 ([to]): on, or back to what was under it; stored style and under.
pub fn toggled(style: &str, under: &str, landscape: bool, width_dp: i32, to: KeyboardStyle) -> (String, String) {
    let s = state(style, under, landscape, width_dp);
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

// split_keyboard's names for what shows (SplitKeyboard.Window)
fn window_of(name: &str) -> split_keyboard::Window {
    use split_keyboard::Window;
    match name {
        "Letters" => Window::Letters,
        "OtherLayout" => Window::OtherLayout,
        "Picker" => Window::Picker,
        "Clipboard" => Window::Clipboard,
        "ExpandedCandidates" => Window::ExpandedCandidates,
        _ => Window::Other,
    }
}

/// Split ([dock] `Right`/`Left`/`Full`, [side] `Pad`/`Columns`/`None` as stored), [window] shown (`Letters`, `OtherLayout`,
/// `Picker`, `Clipboard`, `ExpandedCandidates`; [letters_last] the letters under the expanded candidates) on a keyboard
/// [width_dp] wide; [narrow]: a narrow keyboard of keys shows (not the number pad, not a panel); [cut]
/// as split_keyboard::wide has it. None: the keys take the whole width (the letters split in halves by the scene itself).
pub fn split_place(
    dock: &str,
    side: &str,
    window: &str,
    letters_last: bool,
    narrow: bool,
    width_dp: i32,
    cut: (i32, i32),
) -> Option<SplitPlace> {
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
    let docks = split_keyboard::docks(window_of(window), letters_last);
    let p = split_keyboard::placement(Dock::Full, dock, true, !docks, width_dp)?;
    let k = p.width_dp;
    let left = p.side == Dock::Left;
    let wide = split_keyboard::wide(side, Some(p), narrow, width_dp, cut);
    let area = wide.and_then(|w| w.area);
    let board_x = wide.map_or(if left { 0 } else { width_dp - k }, |w| w.board_x_dp);
    // the swap button between the keys and a pad, or in the whole room the keys leave; columns have none
    let (swap_x, swap_width) = match area {
        Some(a) if a.kind == AreaKind::Columns => (0, 0),
        None if wide.is_some() => (0, 0),
        Some(a) if left => (k, a.x_dp - k),
        Some(a) => (a.x_dp + a.width_dp, board_x - a.x_dp - a.width_dp),
        None if left => (k, width_dp - k),
        None => (0, width_dp - k),
    };
    Some(SplitPlace {
        board_x,
        board_width: k,
        area_kind: match area.map(|a| a.kind) {
            Some(AreaKind::Pad) => "Pad",
            Some(AreaKind::Columns) => "Columns",
            None => "",
        }
        .into(),
        area_x: area.map_or(0, |a| a.x_dp),
        area_width: area.map_or(0, |a| a.width_dp),
        swap_x,
        swap_width,
    })
}

/// Whether the letter keyboard of layout id [board] splits, by its own style ([boards], `board_styles` as stored) or
/// the shape's; the panels over it go as it does.
pub fn board_splits((style, under): (&str, &str), landscape: bool, width_dp: i32, boards: &str, board: &str) -> bool {
    BoardStyles::read(boards).splits(state(style, under, landscape, width_dp), landscape, board)
}

/// A board's own style by [STYLES]' names, "" for 跟着总的设置.
pub fn own_style(boards: &str, landscape: bool, board: &str) -> String {
    let own = BoardStyles::read(boards).own(landscape, board);
    own.map_or("", |split| if split { "SPLIT" } else { "NORMAL" }).to_string()
}

/// [boards] with [board]'s own style [to] ("" follows again), without the lines of layouts not among [users]' ids, a line each.
pub fn own_styled(boards: &str, landscape: bool, board: &str, to: &str, users: &str) -> String {
    let mut all = BoardStyles::read(boards);
    all.set(landscape, board, (!to.is_empty()).then_some(to == "SPLIT"));
    all.only(users).write()
}

/// board's `split_dock_offered` for the screen [short_dp] by [long_dp], each shape as `screen_shape::landscape` has it;
/// [boards]: `board_styles` as stored; [users]: the ids of the user's layouts that split, a line each.
pub fn split_dock_offered(
    portrait: (&str, &str),
    turned: (&str, &str),
    short_dp: i32,
    long_dp: i32,
    boards: &str,
    users: &str,
) -> bool {
    use youmo_scene::rules::screen_shape::landscape;
    let screens = [(landscape(false, short_dp), short_dp), (landscape(true, long_dp), long_dp)];
    youmo_board::keyboard_style::split_dock_offered(
        portrait,
        turned,
        screens,
        &BoardStyles::read(boards).only(users).write(),
    )
}

/// The width the settings page's row for the keyboard upright or in [landscape] goes by, on a screen [short_dp] by
/// [long_dp] (Android's KeyboardStyles.screenOf): a tablet is 横屏 both ways, 竖屏's then by the upright one.
fn row_width(landscape: bool, short_dp: i32, long_dp: i32) -> i32 {
    use youmo_scene::rules::screen_shape;
    let is = |turned: bool, w: i32| screen_shape::landscape(turned, w) == landscape;
    if !is(false, short_dp) && is(true, long_dp) { long_dp } else { short_dp }
}

/// 竖屏键盘样式, 横屏键盘样式 as the settings page shows them, by [STYLES]' names.
pub fn style_row(style: &str, under: &str, landscape: bool, short_dp: i32, long_dp: i32) -> String {
    name(&STYLES, shown(style, under, landscape, row_width(landscape, short_dp, long_dp)))
}

/// [to], one of [STYLES]' names, picked in that row: stored style and under; as they were for another name.
pub fn style_picked(
    (style, under): (&str, &str),
    landscape: bool,
    short_dp: i32,
    long_dp: i32,
    to: &str,
) -> (String, String) {
    let Some((_, to)) = STYLES.iter().find(|(n, _)| *n == to) else { return (style.into(), under.into()) };
    let s = state(style, under, landscape, row_width(landscape, short_dp, long_dp)).set(*to);
    (name(&STYLES, s.style()), name(&UNDERS, s.under()))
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
    split_place(&dock, &side, &window, letters_last, narrow, width_dp, (cut_left, cut_right))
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
pub fn own_styled_napi(boards: String, landscape: bool, board: String, to: String, users: String) -> String {
    own_styled(&boards, landscape, &board, &to, &users)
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
    name(&STYLES, shown(&style, &under, landscape, width_dp))
}

/// [to]: `FLOATING` or `ONE_HANDED`.
#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn keyboard_style_toggled(style: String, under: String, landscape: bool, width_dp: i32, to: String) -> StoredStyle {
    // a name it does not know leaves the stored style as it is
    let Some(to) = STYLES.iter().find(|(n, _)| *n == to).map(|(_, s)| *s) else { return StoredStyle { style, under } };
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
    fn the_settings_rows_are_each_shapes_own() {
        let row = |landscape, short, long| style_row("", "", landscape, short, long);
        assert_eq!((row(false, 360, 780), row(true, 360, 780)), ("NORMAL".into(), "SPLIT".into()), "a phone");
        assert_eq!(row(true, 673, 841), "SPLIT", "unfolded: 横屏 both ways");
        let pick = |was: (&str, &str), to| style_picked(was, false, 360, 780, to);
        assert_eq!(pick(("", ""), "ONE_HANDED"), ("ONE_HANDED".into(), "NORMAL".into()));
        assert_eq!(pick(("ONE_HANDED", "SPLIT"), "FLOATING").0, "FLOATING");
        assert_eq!(pick(("ONE_HANDED", "SPLIT"), "NORMAL"), ("NORMAL".into(), "NORMAL".into()));
        assert_eq!(pick(("SPLIT", "SPLIT"), "NEXT"), ("SPLIT".into(), "SPLIT".into()));
    }

    // an unfolded Mate X7 (673 by 841 dp), the nine keys docked right: the pad at the far left, the swap button between
    #[test]
    fn an_unfolded_screens_pad_goes_beside_the_nine_keys() {
        assert!(split_place("Right", "Pad", "OtherLayout", false, true, 337, (0, 0)).is_none(), "folded: a phone");
        let p = split_place("Right", "Pad", "OtherLayout", false, true, 673, (0, 0)).unwrap();
        assert_eq!(("Pad", 0), (p.area_kind.as_str(), p.area_x));
        assert_eq!((p.board_x, p.board_width), (673 - 320, 320));
        assert_eq!((p.swap_x, p.swap_x + p.swap_width), (p.area_width, p.board_x), "between the pad and the keys");
        let l = split_place("Left", "Pad", "OtherLayout", false, true, 673, (0, 0)).unwrap();
        assert_eq!((l.board_x, l.area_x + l.area_width), (0, 673));
        assert_eq!((l.swap_x, l.swap_x + l.swap_width), (320, l.area_x));
        let c = split_place("Left", "Columns", "OtherLayout", false, true, 673, (0, 0)).unwrap();
        assert_eq!("Columns", c.area_kind);
        assert_eq!(c.board_x, c.area_x + c.area_width / 7, "centred between the columns");
        assert_eq!(0, c.swap_width, "columns have no swap button");
        let none = split_place("Right", "None", "OtherLayout", false, true, 673, (0, 0)).unwrap();
        assert_eq!(
            ("", 673 - 320, 0, 673 - 320),
            (none.area_kind.as_str(), none.board_x, none.swap_x, none.swap_width)
        );
    }

    // Android's InputView: the letters split in halves where they are; the panels dock without a pad, centre under columns
    #[test]
    fn what_shows_decides_the_dock() {
        assert!(split_place("Right", "Pad", "Letters", false, false, 851, (0, 0)).is_none());
        assert!(split_place("Full", "Pad", "OtherLayout", false, true, 851, (0, 0)).is_none());
        let turned = split_place("Right", "Pad", "OtherLayout", false, true, 851, (0, 0)).unwrap();
        assert_eq!(
            ("Pad", 0, 851 - 357),
            (turned.area_kind.as_str(), turned.area_x, turned.board_x),
            "a phone on its side"
        );
        let columns = split_place("Left", "Columns", "OtherLayout", false, true, 851, (0, 0)).unwrap();
        assert_eq!(("Columns", (851 - 357) / 2, 0), (columns.area_kind.as_str(), columns.board_x, columns.swap_width));
        let narrow = split_place("Left", "Pad", "OtherLayout", false, true, 480, (0, 0)).unwrap();
        assert_eq!(("", 0, 320), (narrow.area_kind.as_str(), narrow.board_x, narrow.swap_x), "no room for the pad");
        let picker = split_place("Left", "Pad", "Picker", false, false, 673, (0, 0)).unwrap();
        assert_eq!(("", 0, 320), (picker.area_kind.as_str(), picker.board_x, picker.swap_x));
        let centred = split_place("Left", "Columns", "Clipboard", false, false, 673, (0, 0)).unwrap();
        assert_eq!(("", (673 - 320) / 2, 0), (centred.area_kind.as_str(), centred.board_x, centred.swap_width));
        assert!(split_place("Right", "Pad", "ExpandedCandidates", true, false, 673, (0, 0)).is_none());
        assert!(split_place("Right", "Pad", "ExpandedCandidates", false, false, 673, (0, 0)).is_some());
    }

    #[test]
    fn a_board_goes_by_its_own_style_and_the_rest_by_the_shapes() {
        let normal = ("NORMAL", "NORMAL");
        let boards = own_styled("", true, "nine", "SPLIT", "");
        assert!(board_splits(normal, true, 851, &boards, "nine"));
        assert!(!board_splits(normal, true, 851, &boards, "qwerty"));
        assert!(!board_splits(("ONE_HANDED", "NORMAL"), true, 851, &boards, "nine"));
        assert_eq!(
            ("SPLIT", ""),
            (own_style(&boards, true, "nine").as_str(), own_style(&boards, false, "nine").as_str())
        );
        assert!(split_dock_offered(normal, normal, 393, 851, &boards, ""));
        // a layout deleted since: its line offers nothing and goes with the next pick
        let mine = own_styled("", true, "mine", "SPLIT", "mine");
        assert!(split_dock_offered(normal, normal, 393, 851, &mine, "mine"));
        assert!(!split_dock_offered(normal, normal, 393, 851, &mine, ""));
        assert_eq!("landscape NORMAL k14", own_styled(&mine, true, "k14", "NORMAL", ""));
        assert_eq!("", own_styled(&boards, true, "nine", "", ""));
    }

    #[test]
    fn a_wide_screen_splits_where_nothing_is_stored_and_dock_is_offered() {
        assert_eq!(shown("", "", true, 673), KeyboardStyle::Split, "unfolded upright is laid out turned");
        assert_eq!(shown("", "", false, 393), KeyboardStyle::Normal);
        assert_eq!(shown("", "", true, 599), KeyboardStyle::Normal);
        assert!(split_dock_offered(("", ""), ("", ""), 393, 851, "", ""), "a phone on its side splits");
        assert!(!split_dock_offered(("", ""), ("NORMAL", "NORMAL"), 393, 851, "", ""));
        assert!(split_dock_offered(("", ""), ("FLOATING", "SPLIT"), 393, 851, "", ""), "floating over split");
        assert!(!split_dock_offered(("", ""), ("", ""), 320, 560, "", ""), "too narrow either way");
        assert!(
            !split_dock_offered(("", ""), ("NORMAL", "NORMAL"), 673, 841, "", ""),
            "unfolded: 竖屏's is never shown"
        );
    }

    #[test]
    fn the_toolbar_turns_one_handed_on_and_back() {
        assert_eq!(shown("", "", false, 393), KeyboardStyle::Normal, "none stored: 普通");
        let (s, u) = toggled("", "", false, 393, KeyboardStyle::OneHanded);
        assert_eq!((s.as_str(), u.as_str()), ("ONE_HANDED", "NORMAL"));
        assert_eq!(shown(&s, &u, false, 393), KeyboardStyle::OneHanded);
        assert_eq!(toggled(&s, &u, false, 393, KeyboardStyle::OneHanded), ("NORMAL".into(), "NORMAL".into()));
    }

    #[test]
    fn floating_over_one_handed_comes_back_one_handed() {
        let (s, u) = toggled("ONE_HANDED", "NORMAL", false, 393, KeyboardStyle::Floating);
        assert_eq!((s.as_str(), u.as_str()), ("FLOATING", "ONE_HANDED_OVER_NORMAL"));
        assert_eq!(shown(&s, &u, false, 393), KeyboardStyle::Floating);
        assert_eq!(toggled(&s, &u, false, 393, KeyboardStyle::Floating), ("ONE_HANDED".into(), "NORMAL".into()));
        // one-handed while floating ends the floating
        assert_eq!(
            toggled("FLOATING", "NORMAL", false, 393, KeyboardStyle::OneHanded),
            ("ONE_HANDED".into(), "NORMAL".into())
        );
    }

    #[test]
    fn a_split_from_android_splits_and_floating_goes_back_to_it() {
        assert_eq!(shown("SPLIT", "SPLIT", false, 393), KeyboardStyle::Split);
        let (s, u) = toggled("SPLIT", "SPLIT", false, 393, KeyboardStyle::Floating);
        assert_eq!(toggled(&s, &u, false, 393, KeyboardStyle::Floating), ("SPLIT".into(), "SPLIT".into()));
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

//! 分体 and 单手模式 for the keyboard and the settings pages: board's `shell_style` over the settings Android stores them
//! in (`keyboard_style_portrait`/`_landscape` and `_under`, `one_handed_side`, `split_dock`, `wide_side`,
//! `board_styles`). An iOS keyboard does not float.

use crate::panics::calm;
use youmo_board::floating_switch::{Move, board_move};
use youmo_board::keyboard_style::KeyboardStyle;
use youmo_board::motion::{Curve, Motion, Settings};
use youmo_board::shell_style as shell;
use youmo_scene::rules::split_keyboard::Dock;

/// A shape's 键盘样式 and what is under it, as stored; "" for none.
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct StoredStyle {
    pub style: String,
    pub under: String,
}

impl StoredStyle {
    // a backup's floating shows what is under it
    fn here(&self, landscape: bool, width: i32) -> (String, String) {
        shell::docked(&self.style, &self.under, landscape, width)
    }
}

impl From<(String, String)> for StoredStyle {
    fn from((style, under): (String, String)) -> Self {
        StoredStyle { style, under }
    }
}

/// Whether one-handed is what [stored] shows on a screen [width] wide, in [landscape] or not.
#[uniffi::export]
pub fn one_handed(stored: StoredStyle, landscape: bool, width: i32) -> bool {
    calm(|| false, || stored.here(landscape, width).0 == "ONE_HANDED")
}

/// The toolbar's 单手模式: on, or back to what was under it.
#[uniffi::export]
pub fn one_handed_toggled(stored: StoredStyle, landscape: bool, width: i32) -> StoredStyle {
    calm(
        || stored.clone(),
        || {
            let (style, under) = stored.here(landscape, width);
            shell::toggled(&style, &under, landscape, width, KeyboardStyle::OneHanded).into()
        },
    )
}

/// 竖屏键盘样式, 横屏键盘样式 as the page shows them on a screen [shorter] by [longer]: `NORMAL`, `SPLIT` or `ONE_HANDED`.
#[uniffi::export]
pub fn keyboard_style_row(stored: StoredStyle, landscape: bool, shorter: i32, longer: i32) -> String {
    calm(|| "NORMAL".into(), || stored.here(landscape, shell::row_width(landscape, shorter, longer)).0)
}

/// [to] picked in that row.
#[uniffi::export]
pub fn keyboard_style_picked(
    stored: StoredStyle,
    landscape: bool,
    shorter: i32,
    longer: i32,
    to: String,
) -> StoredStyle {
    calm(
        || stored.clone(),
        || {
            let (style, under) = stored.here(landscape, shell::row_width(landscape, shorter, longer));
            shell::style_picked((&style, &under), landscape, shorter, longer, &to).into()
        },
    )
}

/// Whether the letter keyboard of layout id [board] splits, by its own style in [boards] (`board_styles` as stored) or
/// the shape's; the panels over it go as it does.
#[uniffi::export]
pub fn board_splits(stored: StoredStyle, landscape: bool, width: i32, boards: String, board: String) -> bool {
    calm(
        || false,
        || {
            let (style, under) = stored.here(landscape, width);
            shell::board_splits((&style, &under), landscape, width, &boards, &board)
        },
    )
}

/// A board's own style in [boards]: `NORMAL`, `SPLIT`, "" for 跟着总的设置.
#[uniffi::export]
pub fn board_own_style(boards: String, landscape: bool, board: String) -> String {
    calm(String::new, || shell::own_style(&boards, landscape, &board))
}

/// [boards] with [board]'s own style [to] ("" follows again).
#[uniffi::export]
pub fn board_own_styled(boards: String, landscape: bool, board: String, to: String) -> String {
    calm(|| boards.clone(), || shell::own_styled(&boards, landscape, &board, &to))
}

/// The settings' fact `split_dock_offered` on a screen [shorter] by [longer]; [users]: the user's layouts that take a split.
#[uniffi::export]
pub fn split_dock_offered(
    portrait: StoredStyle,
    turned: StoredStyle,
    shorter: i32,
    longer: i32,
    boards: String,
    users: Vec<String>,
) -> bool {
    let (p, t) = (&portrait, &turned);
    calm(
        || false,
        || {
            let (p, t) = ((p.style.as_str(), p.under.as_str()), (t.style.as_str(), t.under.as_str()));
            shell::split_dock_offered(p, t, shorter, longer, &boards, &users.join("\n"))
        },
    )
}

/// What the keyboard shows as a split asks of it; [letters]: a keyboard it leaves in place, in halves or whole.
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct SplitShowing {
    pub window: String,
    pub letters: bool,
    pub narrow: bool,
}

/// [board] shown, [stays] the user's layout's drawn for it (nil: the app's), [over] a page that takes the whole width.
#[uniffi::export]
pub fn split_showing(board: String, stays: Option<bool>, over: bool, clipboard: bool, expanded: bool) -> SplitShowing {
    calm(
        || SplitShowing { window: "Other".into(), letters: false, narrow: false },
        || {
            let s = shell::showing(&board, stays, over, clipboard, expanded);
            SplitShowing { window: s.window.into(), letters: s.letters, narrow: s.narrow }
        },
    )
}

/// The keys docked at a side, in pt from the keyboard's left: their place; the side area ([area_kind] `Pad`, `Columns`,
/// "" for none); the room the button that changes sides is centred in ([swap_width] 0: none).
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct SplitPlace {
    pub board_x: i32,
    pub board_width: i32,
    pub area_kind: String,
    pub area_x: i32,
    pub area_width: i32,
    pub swap_x: i32,
    pub swap_width: i32,
}

/// Where a split puts what [showing] says on a keyboard [width] wide ([dock], [side] as stored; [letters_last]: the
/// letters under the expanded candidates); nil: over the whole width.
#[uniffi::export]
pub fn split_place(
    dock: String,
    side: String,
    showing: SplitShowing,
    letters_last: bool,
    width: i32,
) -> Option<SplitPlace> {
    calm(
        || None,
        || {
            // the whole width is clear of the notch already: nothing is cut
            let p = shell::split_place(&dock, &side, &showing.window, letters_last, showing.narrow, width, (0, 0))?;
            Some(SplitPlace {
                board_x: p.board_x,
                board_width: p.board_width,
                area_kind: p.area_kind.into(),
                area_x: p.area_x,
                area_width: p.area_width,
                swap_x: p.swap_x,
                swap_width: p.swap_width,
            })
        },
    )
}

/// The keys moved by 单手模式, from `full`, `left` or `right` to another: [widens] from where they were, or slides from
/// there, over [ms] by [curve] (a cubic Bézier's two points).
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct HandMove {
    pub widens: bool,
    pub ms: i64,
    pub curve: Vec<f32>,
}

/// None: at once, for the same place or with animation off ([still]).
#[uniffi::export]
pub fn hand_move(was: String, now: String, still: bool) -> Option<HandMove> {
    let side = |s: &str| match s {
        "left" => Some(Dock::Left),
        "right" => Some(Dock::Right),
        _ => None,
    };
    calm(
        || None,
        || {
            let widens = match board_move(true, true, side(&was), side(&now)) {
                Move::None => return None,
                Move::Slide => false,
                Move::Widen => true,
            };
            let ms = Motion::Long.enter(&Settings { disabled: still, ..Settings::default() });
            (ms > 0).then(|| HandMove { widens, ms, curve: Curve::Move.points().to_vec() })
        },
    )
}

/// The keys' side and width (pt) one-handed at [side] (`one_handed_side`: Right, Left) on a keyboard [width] wide;
/// none where too narrow to leave room beside them.
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct HandPlace {
    pub left: bool,
    pub width: i32,
}

#[uniffi::export]
pub fn one_handed_place(side: String, width: i32) -> Option<HandPlace> {
    calm(|| None, || shell::hand_place(&side, width).map(|(left, width)| HandPlace { left, width }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_slides_over_and_widens_back_and_animation_off_moves_nothing() {
        let to = |was: &str, now: &str, still| hand_move(was.into(), now.into(), still).map(|m| (m.widens, m.ms));
        assert_eq!(Some((false, 150)), to("full", "right", false));
        assert_eq!(Some((false, 150)), to("right", "left", false));
        assert_eq!(Some((true, 150)), to("left", "full", false));
        assert_eq!(None, to("left", "left", false));
        assert_eq!(None, to("right", "left", true));
    }

    fn of(style: &str, under: &str) -> StoredStyle {
        StoredStyle { style: style.into(), under: under.into() }
    }

    #[test]
    fn the_toolbar_turns_it_on_and_back_to_a_split() {
        assert!(!one_handed(of("", ""), false, 393), "none stored: 普通");
        let on = one_handed_toggled(of("", ""), false, 393);
        assert_eq!(on, of("ONE_HANDED", "NORMAL"));
        assert!(one_handed(on.clone(), false, 393));
        assert_eq!(one_handed_toggled(on, false, 393), of("NORMAL", "NORMAL"));
        let turned = one_handed_toggled(of("", ""), true, 852);
        assert_eq!(turned, of("ONE_HANDED", "SPLIT"), "sideways it goes over the split there is");
        assert_eq!(one_handed_toggled(turned, true, 852), of("SPLIT", "SPLIT"));
    }

    #[test]
    fn the_settings_page_shows_and_picks_each_shapes_own() {
        let row = |s: StoredStyle, landscape| keyboard_style_row(s, landscape, 393, 852);
        assert_eq!((row(of("", ""), false), row(of("", ""), true)), ("NORMAL".into(), "SPLIT".into()));
        assert_eq!(keyboard_style_row(of("", ""), true, 320, 568), "NORMAL", "too narrow sideways");
        assert_eq!(row(of("FLOATING", "ONE_HANDED_OVER_NORMAL"), false), "ONE_HANDED", "a backup's: what is under it");
        let pick = |s: StoredStyle, to: &str| keyboard_style_picked(s, false, 393, 852, to.into());
        assert_eq!(pick(of("", ""), "SPLIT"), of("SPLIT", "SPLIT"));
        assert_eq!(pick(of("", ""), "ONE_HANDED"), of("ONE_HANDED", "NORMAL"));
        assert_eq!(pick(of("ONE_HANDED", "SPLIT"), "NORMAL"), of("NORMAL", "NORMAL"));
    }

    #[test]
    fn a_board_splits_by_its_own_style_or_the_shapes() {
        let splits = |s, boards: &str, board: &str| board_splits(s, true, 852, boards.into(), board.into());
        assert!(splits(of("", ""), "", "qwerty") && !splits(of("NORMAL", "NORMAL"), "", "qwerty"));
        assert!(splits(of("FLOATING", "SPLIT"), "", "qwerty"), "a backup's floating over a split");
        let boards = board_own_styled(String::new(), true, "nine".into(), "NORMAL".into());
        assert!(!splits(of("", ""), &boards, "nine") && splits(of("", ""), &boards, "k14"));
        assert_eq!(board_own_style(boards, true, "nine".into()), "NORMAL");
        let offered = |s: StoredStyle, boards: &str| split_dock_offered(of("", ""), s, 393, 852, boards.into(), vec![]);
        assert!(offered(of("", ""), "") && !offered(of("NORMAL", "NORMAL"), ""));
        assert!(offered(of("NORMAL", "NORMAL"), "landscape SPLIT nine"));
    }

    #[test]
    fn the_nine_keys_dock_with_what_is_chosen_beside_them() {
        let place = |board: &str, side: &str| {
            split_place("Right".into(), side.into(), split_showing(board.into(), None, false, false, false), false, 734)
        };
        assert_eq!(place("Text", "Pad"), None, "in two halves where they are");
        let p = place("Nine", "Pad").unwrap();
        assert_eq!((p.area_kind.as_str(), p.area_x, p.board_x + p.board_width), ("Pad", 0, 734));
        assert!(p.swap_width > 0 && p.swap_x == p.area_width && p.swap_x + p.swap_width == p.board_x);
        assert_eq!(place("Nine", "Columns").unwrap().area_kind, "Columns");
        assert_eq!(place("Nine", "None").unwrap().area_kind, "");
        assert_eq!(place("Number", "Pad").unwrap().area_kind, "");
    }

    /// iPad sizes in pt, turned (mini, 11-inch, 13-inch): the rows' height still turns on the short side alone at
    /// 600 pt.
    #[test]
    fn test_ipad_unchanged() {
        use crate::sizes_door::{SizeSettings, keyboard_room};
        let keys = |w: f64, h: f64| {
            keyboard_room(None, w, h, 0.0, SizeSettings::default(), 16, String::new(), String::new(), false).keys
        };
        assert!(keys(1000.0, 600.0) > keys(1000.0, 599.0), "turned, 600 pt high: an iPad's taller rows");
        for (w, h) in [(744.0, 1133.0), (834.0, 1194.0), (1032.0, 1376.0)] {
            assert!(keys(h, w) > keys(h, 599.0), "{h}x{w}: a large screen's rows");
        }
    }

    #[test]
    fn the_keys_take_most_of_the_width_at_the_side() {
        assert_eq!(one_handed_place("Left".into(), 393), Some(HandPlace { left: true, width: 314 }));
        assert_eq!(one_handed_place("Right".into(), 852), Some(HandPlace { left: false, width: 420 }));
        assert_eq!(one_handed_place("Right".into(), 200), None, "no room beside");
    }
}

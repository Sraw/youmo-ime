// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 键盘样式 as HarmonyOS's and iOS's keyboards and settings pages ask for it, by the names stored: [keyboard_style] and
//! [board_styles] with the docked or one-handed keys' side and width and the side area beside them (`split_keyboard`, as
//! Android's InputView places them).

use youmo_scene::rules::split_keyboard::{self, Dock};

use crate::board_styles::BoardStyles;
use crate::im_keyboards::Layout;
use crate::keyboard_style::{KeyboardStyle, STYLE_NAMES as STYLES, StyleState, UNDER_NAMES as UNDERS, default_splits};

// [landscape] as screen_shape::landscape has it, [width_dp] the screen's: a wide one splits where nothing is stored
fn state(style: &str, under: &str, landscape: bool, width_dp: i32) -> StyleState {
    StyleState::stored(style, under, default_splits(landscape, width_dp))
}

fn name<T: PartialEq>(all: &[(&str, T)], of: T) -> String {
    all.iter().find(|(_, v)| *v == of).map_or("", |(n, _)| *n).to_string()
}

/// [style] by [STYLES]' names.
pub fn style_name(style: KeyboardStyle) -> String {
    name(&STYLES, style)
}

/// The style [STYLES] calls [name].
pub fn style_named(name: &str) -> Option<KeyboardStyle> {
    STYLES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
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

/// A split keyboard's keys docked at a side (Android's InputView with its WideSidePlacing), in dp from the left: the
/// keys' place; the side area (`area_kind` `Pad` or `Columns`, none where `area_width` is 0); the room the swap button is
/// centred in (none where `swap_width` is 0).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitPlace {
    pub board_x: i32,
    pub board_width: i32,
    pub area_kind: &'static str,
    pub area_x: i32,
    pub area_width: i32,
    pub swap_x: i32,
    pub swap_width: i32,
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

/// What a keyboard shows, as [split_place] asks of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Showing {
    pub window: &'static str,
    /// The letter keyboard a split leaves where it is, in halves or whole.
    pub letters: bool,
    /// A narrow keyboard of keys, which a side area goes beside.
    pub narrow: bool,
}

/// [board] of the scene's shown (`Text`, a letter keyboard by `Layout`'s name, `Number`; any other is a panel) under
/// what covers the keys: [over] a page that takes the whole width (⋯, text editing, quick input), the clipboard, the
/// [expanded] candidates. [stays]: the user's layout drawn for it is not docked by a split, None for the app's.
pub fn showing(board: &str, stays: Option<bool>, over: bool, clipboard: bool, expanded: bool) -> Showing {
    // a user's number pad docks as the app's does, whatever it says of a split
    let keys = board == "Nine" || board == "Number" || Layout::ALL.into_iter().any(|l| format!("{l:?}") == board);
    let letters = keys && board != "Number" && stays.unwrap_or(board == "Text");
    let window = match () {
        () if over => "Other",
        () if clipboard => "Clipboard",
        () if expanded => "ExpandedCandidates",
        () if !keys => "Picker",
        () if letters => "Letters",
        () => "OtherLayout",
    };
    Showing { window, letters, narrow: window == "OtherLayout" && board != "Number" }
}

/// [style] over [under] on a keyboard that never floats (a backup's floating): what is under it, by [STYLES]' names.
pub fn docked(style: &str, under: &str, landscape: bool, width_dp: i32) -> (String, String) {
    let s = state(style, under, landscape, width_dp).floating_off();
    (name(&STYLES, s.style()), name(&UNDERS, s.under()))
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
        },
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

/// [boards] with [board]'s own style [to] ("" follows again).
pub fn own_styled(boards: &str, landscape: bool, board: &str, to: &str) -> String {
    let mut all = BoardStyles::read(boards);
    all.set(landscape, board, (!to.is_empty()).then_some(to == "SPLIT"));
    all.write()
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
    crate::keyboard_style::split_dock_offered(portrait, turned, screens, &BoardStyles::read(boards).only(users).write())
}

/// The width the settings page's row for the keyboard upright or in [landscape] goes by, on a screen [short_dp] by
/// [long_dp] (Android's KeyboardStyles.screenOf): a tablet is 横屏 both ways, 竖屏's then by the upright one.
pub fn row_width(landscape: bool, short_dp: i32, long_dp: i32) -> i32 {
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
    let Some(to) = style_named(to) else { return (style.into(), under.into()) };
    let s = state(style, under, landscape, row_width(landscape, short_dp, long_dp)).set(to);
    (name(&STYLES, s.style()), name(&UNDERS, s.under()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_shows_is_named_for_the_split() {
        let of = |board, stays| {
            let s = showing(board, stays, false, false, false);
            (s.window, s.letters, s.narrow)
        };
        assert_eq!(("Letters", true, false), of("Text", None));
        assert_eq!(("OtherLayout", false, true), of("Nine", None));
        assert_eq!(("OtherLayout", false, true), of("Text", Some(false)), "a user's letters that dock");
        assert_eq!(("Letters", true, false), of("Pinyin14", Some(true)));
        assert_eq!(("OtherLayout", false, false), of("Number", Some(true)), "no area beside the number pad");
        assert_eq!(("Picker", false, false), of("Symbol", Some(true)));
        assert_eq!(("Picker", false, false), of("EmojiSearch", None));
        assert_eq!("Clipboard", showing("Text", None, false, true, false).window);
        assert_eq!("ExpandedCandidates", showing("Nine", None, false, false, true).window);
        assert_eq!("Other", showing("Text", None, true, true, true).window);
    }

    #[test]
    fn a_keyboard_that_never_floats_shows_what_is_under() {
        assert_eq!(docked("FLOATING", "SPLIT", false, 393).0, "SPLIT");
        assert_eq!(docked("FLOATING", "ONE_HANDED_OVER_SPLIT", false, 393), ("ONE_HANDED".into(), "SPLIT".into()));
        assert_eq!(docked("", "", true, 852).0, "SPLIT");
        assert_eq!(docked("", "", true, 568).0, "NORMAL");
    }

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
        assert_eq!(("Pad", 0), (p.area_kind, p.area_x));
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
        assert_eq!(("", 673 - 320, 0, 673 - 320), (none.area_kind, none.board_x, none.swap_x, none.swap_width));
    }

    // Android's InputView: the letters split in halves where they are; the panels dock without a pad, centre under columns
    #[test]
    fn what_shows_decides_the_dock() {
        assert!(split_place("Right", "Pad", "Letters", false, false, 851, (0, 0)).is_none());
        assert!(split_place("Full", "Pad", "OtherLayout", false, true, 851, (0, 0)).is_none());
        let turned = split_place("Right", "Pad", "OtherLayout", false, true, 851, (0, 0)).unwrap();
        assert_eq!(("Pad", 0, 851 - 357), (turned.area_kind, turned.area_x, turned.board_x), "a phone on its side");
        let columns = split_place("Left", "Columns", "OtherLayout", false, true, 851, (0, 0)).unwrap();
        assert_eq!(("Columns", (851 - 357) / 2, 0), (columns.area_kind, columns.board_x, columns.swap_width));
        let narrow = split_place("Left", "Pad", "OtherLayout", false, true, 480, (0, 0)).unwrap();
        assert_eq!(("", 0, 320), (narrow.area_kind, narrow.board_x, narrow.swap_x), "no room for the pad");
        let picker = split_place("Left", "Pad", "Picker", false, false, 673, (0, 0)).unwrap();
        assert_eq!(("", 0, 320), (picker.area_kind, picker.board_x, picker.swap_x));
        let centred = split_place("Left", "Columns", "Clipboard", false, false, 673, (0, 0)).unwrap();
        assert_eq!(("", (673 - 320) / 2, 0), (centred.area_kind, centred.board_x, centred.swap_width));
        assert!(split_place("Right", "Pad", "ExpandedCandidates", true, false, 673, (0, 0)).is_none());
        assert!(split_place("Right", "Pad", "ExpandedCandidates", false, false, 673, (0, 0)).is_some());
    }

    #[test]
    fn a_board_goes_by_its_own_style_and_the_rest_by_the_shapes() {
        let normal = ("NORMAL", "NORMAL");
        let boards = own_styled("", true, "nine", "SPLIT");
        assert!(board_splits(normal, true, 851, &boards, "nine"));
        assert!(!board_splits(normal, true, 851, &boards, "qwerty"));
        assert!(!board_splits(("ONE_HANDED", "NORMAL"), true, 851, &boards, "nine"));
        assert_eq!(
            ("SPLIT", ""),
            (own_style(&boards, true, "nine").as_str(), own_style(&boards, false, "nine").as_str())
        );
        assert!(split_dock_offered(normal, normal, 393, 851, &boards, ""));
        // a layout deleted: its line offers nothing and stays through another's change, for when it is imported again
        let mine = own_styled("", true, "mine", "SPLIT");
        assert!(split_dock_offered(normal, normal, 393, 851, &mine, "mine"));
        assert!(!split_dock_offered(normal, normal, 393, 851, &mine, ""));
        let later = own_styled(&mine, true, "nine", "NORMAL");
        assert_eq!("SPLIT", own_style(&later, true, "mine"));
        assert_eq!("", own_styled(&boards, true, "nine", ""));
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
}

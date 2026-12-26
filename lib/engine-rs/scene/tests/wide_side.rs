//! Kotlin rules/WideSideTest: the large screen's class, and what sits beside a docked narrow keyboard.
use youmo_scene::rules::screen_shape::{Caps, ScreenClass, large_short_side, screen_class};
use youmo_scene::rules::split_keyboard::{self as split, Area, AreaKind, Dock, Placement, Wide, WideSide};

#[test]
fn the_short_side_from_600_dp_is_large_with_caps() {
    assert_eq!(ScreenClass::Large, screen_class(673, 841, Caps::ALL));
    assert_eq!(ScreenClass::Large, screen_class(600, 900, Caps::ALL));
    assert_eq!(ScreenClass::Phone, screen_class(599, 900, Caps::ALL));
    assert_eq!(ScreenClass::Large, screen_class(1280, 800, Caps::ALL));
    assert_eq!(ScreenClass::PhoneTurned, screen_class(914, 599, Caps::ALL));
    assert_eq!(ScreenClass::Phone, screen_class(337, 841, Caps::ALL));
}

#[test]
fn no_caps_is_never_large_and_one_cap_is_enough() {
    assert_eq!(ScreenClass::Phone, screen_class(834, 1194, Caps::NONE));
    assert_eq!(ScreenClass::PhoneTurned, screen_class(1194, 834, Caps::NONE));
    let side_only = Caps { splits: false, side_zone: true };
    assert_eq!(ScreenClass::Large, screen_class(834, 1194, side_only));
    assert_eq!(ScreenClass::Large, screen_class(834, 1194, Caps { splits: true, side_zone: false }));
}

#[test]
fn row_sizes_go_by_the_short_side_alone() {
    assert!(large_short_side(834, 1194));
    assert!(!large_short_side(599, 1194));
}

fn docked(side: Dock, w: i32) -> Option<Placement> {
    split::placement(Dock::Full, side, true, false, w)
}

#[test]
fn a_pad_takes_the_far_side_with_the_swap_button_between() {
    let w = 673;
    let k = split::dock_width(w);
    let pad = k.min(w - k - split::SWAP_DP);
    assert_eq!(
        Some(Wide { board_x_dp: w - k, area: Some(Area { kind: AreaKind::Pad, x_dp: 0, width_dp: pad }) }),
        split::wide(WideSide::Pad, docked(Dock::Right, w), true, w, (0, 0))
    );
    assert_eq!(
        Some(Wide { board_x_dp: 0, area: Some(Area { kind: AreaKind::Pad, x_dp: w - pad, width_dp: pad }) }),
        split::wide(WideSide::Pad, docked(Dock::Left, w), true, w, (0, 0))
    );
    // a tablet's pad is as wide as the keyboard, the rest blank between them
    let wide = split::wide(WideSide::Pad, docked(Dock::Right, 1280), true, 1280, (0, 0)).unwrap();
    assert_eq!(Some(split::DOCK_MAX_DP), wide.area.map(|a| a.width_dp));
}

#[test]
fn panels_under_a_pad_stay_docked_as_today() {
    assert_eq!(None, split::wide(WideSide::Pad, docked(Dock::Right, 673), false, 673, (0, 0)));
}

#[test]
fn columns_centre_the_keyboard_and_its_panels() {
    let w = 673;
    let k = split::dock_width(w);
    let c = (k as f64 * split::COLUMN_SHARE) as i32;
    let x = (w - k - 2 * c) / 2;
    assert_eq!(
        Some(Wide { board_x_dp: x + c, area: Some(Area { kind: AreaKind::Columns, x_dp: x, width_dp: k + 2 * c }) }),
        split::wide(WideSide::Columns, docked(Dock::Left, w), true, w, (0, 0))
    );
    assert_eq!(
        Some(Wide { board_x_dp: (w - k) / 2, area: None }),
        split::wide(WideSide::Columns, docked(Dock::Right, w), false, w, (0, 0))
    );
}

#[test]
fn a_phone_on_its_side_has_the_area_too() {
    let w = 780;
    let k = split::dock_width(w);
    let area = |side| split::wide(side, docked(Dock::Left, w), true, w, (0, 0)).and_then(|d| d.area);
    assert_eq!(Some(Area { kind: AreaKind::Pad, x_dp: w - k, width_dp: k }), area(WideSide::Pad));
    assert_eq!(Some(AreaKind::Columns), area(WideSide::Columns).map(|a| a.kind));
}

#[test]
fn columns_without_room_leave_the_dock_as_it_is() {
    assert!(split::wide(WideSide::Columns, docked(Dock::Left, 448), true, 448, (0, 0)).is_some());
    assert!(docked(Dock::Left, 447).is_some());
    assert_eq!(None, split::wide(WideSide::Columns, docked(Dock::Left, 447), true, 447, (0, 0)));
    assert_eq!(
        None,
        split::wide(WideSide::Columns, docked(Dock::Left, 447), false, 447, (0, 0)),
        "its panels at the same side"
    );
}

#[test]
fn none_full_one_handed_and_floating_keep_todays() {
    let w = 914;
    assert_eq!(None, split::wide(WideSide::None, docked(Dock::Right, w), true, w, (0, 0)));
    // Full docks nowhere
    assert_eq!(None, split::wide(WideSide::Pad, docked(Dock::Full, w), true, w, (0, 0)));
    // one-handed and floating pass no split's dock
    assert_eq!(None, split::wide(WideSide::Pad, None, true, w, (0, 0)));
}

#[test]
fn a_pad_too_narrow_for_its_keys_is_not_drawn() {
    // 600 dp: a 320 dp keyboard leaves 224 dp, a pad of 224 - 56 = 168 dp
    assert!(split::wide(WideSide::Pad, docked(Dock::Right, 600), true, 600, (0, 0)).is_some());
    let k = split::dock_width(480);
    let p = Some(Placement { side: Dock::Right, width_dp: k });
    assert_eq!(None, split::wide(WideSide::Pad, p, true, 480, (0, 0)));
}

#[test]
fn no_side_key_goes_under_a_cutout() {
    let (w, cut) = (851, (56, 30));
    let k = split::dock_width(w);
    let at = |side, dock| split::wide(side, docked(dock, w), true, w, cut).unwrap();
    // the keyboard stays at the edge, only the pad beside it keeps clear
    let left = at(WideSide::Pad, Dock::Left);
    let pad = left.area.unwrap();
    assert_eq!((0, w - 30), (left.board_x_dp, pad.x_dp + pad.width_dp));
    let right = at(WideSide::Pad, Dock::Right);
    assert_eq!((w - k, 56), (right.board_x_dp, right.area.unwrap().x_dp));
    assert!(right.area.unwrap().width_dp + split::SWAP_DP + 56 + k <= w);
    let columns = at(WideSide::Columns, Dock::Left).area.unwrap();
    assert_eq!(56 + (w - 86 - columns.width_dp) / 2, columns.x_dp);
    // room for the columns but for the cutouts
    assert_eq!(None, split::wide(WideSide::Columns, docked(Dock::Left, 448), true, 448, (1, 0)));
}

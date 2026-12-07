//! Kotlin rules/KeyTextScaleTest and SplitKeyboardTest.
use youmo_scene::rules::screen_shape::text_scale;
use youmo_scene::rules::split_keyboard::{self as split, Dock, Placement, Sizes, Window};

fn near(e: f64, a: f64, tol: f64) {
    assert!((e - a).abs() <= tol, "{e} != {a}");
}

#[test]
fn compact_floating_or_both_take_the_smaller() {
    assert_eq!(1.0, text_scale(false, None));
    assert_eq!(0.9, text_scale(true, None));
    assert_eq!(0.85, text_scale(false, Some(0.85)));
    // the smaller, not 0.765
    assert_eq!(0.85, text_scale(true, Some(0.85)));
    assert_eq!(0.9, text_scale(true, Some(0.95)));
}

#[test]
fn each_half_is_a_full_grid_against_the_room_in_the_middle() {
    let sizes = Sizes::new(800);
    let row = sizes.row(&["q", "w", "e", "r", "t"], &["y", "u", "i", "o", "p"], "_");
    assert_eq!(
        vec!["q", "w", "e", "r", "t", "_", "y", "u", "i", "o", "p"],
        row.iter().map(|r| r.0).collect::<Vec<_>>()
    );
    near(1.0, row.iter().map(|r| r.1).sum(), 1e-5);
    // nothing at the edges: the gap in the middle, the letters as wide as each other
    assert_eq!(sizes.gap, row[5].1);
    let mut others: Vec<f64> = row.iter().enumerate().filter(|(i, _)| *i != 5).map(|(_, r)| r.1).collect();
    others.dedup();
    assert_eq!(1, others.len());
}

#[test]
fn the_room_between_is_what_ten_letters_at_their_widest_leave() {
    // a small phone on its side: 480 of 640 dp in letters
    near(0.25, Sizes::new(640).gap, 1e-5);
    near(640.0 * Sizes::new(640).letter, split::KEY_DP as f64, 1e-3);
    // a tablet: no wider than MAX_GAP, the letters wider then
    assert_eq!(split::MAX_GAP, Sizes::new(1280).gap);
    // a phone upright, split all the same: letters narrower than their widest, some room kept
    assert_eq!(split::MIN_GAP, Sizes::new(360).gap);
}

#[test]
fn the_bottom_row_keeps_its_keys_as_wide_in_letters_and_the_space_fills() {
    let sizes = Sizes::new(800);
    near(sizes.letter * 1.5, sizes.width(0.15), 1e-6);
    assert_eq!(0.0, sizes.width(0.0));
}

#[test]
fn the_other_boards_go_to_a_side_only_while_the_letters_split() {
    let dock = Dock::Right;
    assert_eq!(Some(dock), split::side(dock, true, false, 851));
    assert_eq!(Some(Dock::Left), split::side(Dock::Left, true, false, 851));
    assert_eq!(None, split::side(dock, true, true, 851));
    assert_eq!(None, split::side(dock, false, false, 851));
    assert_eq!(None, split::side(Dock::Full, true, false, 851));
}

#[test]
fn the_layouts_pickers_and_clipboard_dock_and_voice_editing_and_the_letters_do_not() {
    for letters in [true, false] {
        assert!(split::docks(Window::OtherLayout, letters));
        assert!(split::docks(Window::Picker, letters));
        assert!(split::docks(Window::Clipboard, letters));
        assert!(!split::docks(Window::Letters, letters));
        // voice, editing, the status area
        assert!(!split::docks(Window::Other, letters));
    }
}

#[test]
fn the_expanded_candidates_go_as_the_board_they_are_opened_from() {
    assert!(!split::docks(Window::ExpandedCandidates, true));
    assert!(split::docks(Window::ExpandedCandidates, false));
}

#[test]
fn a_board_goes_to_a_side_only_with_room_beside_it() {
    let dock = Dock::Right;
    // a phone upright split all the same: 320 of 360 dp at a side would leave a strip of nothing
    assert_eq!(None, split::side(dock, true, false, 360));
    assert_eq!(None, split::side(dock, true, false, 439));
    assert_eq!(Some(dock), split::side(dock, true, false, 440));
}

#[test]
fn a_board_at_a_side_is_one_thumbs_wide() {
    // a phone on its side: about a phone's width upright
    assert_eq!(357, split::dock_width(851));
    // a small one, and a tablet: within the bounds
    assert_eq!(split::DOCK_MIN_DP, split::dock_width(640));
    assert_eq!(split::DOCK_MAX_DP, split::dock_width(1280));
    // never wider than the keyboard
    assert_eq!(300, split::dock_width(300));
}

fn at(side: Dock, width_dp: i32) -> Option<Placement> {
    Some(Placement { side, width_dp })
}

#[test]
fn one_handed_every_board_goes_to_its_side_till_the_letters_split() {
    let (right, left, full) = (Dock::Right, Dock::Left, Dock::Full);
    // a phone upright: four fifths of it, the letters too
    assert_eq!(at(right, 288), split::placement(right, left, false, true, 360));
    assert_eq!(at(left, 288), split::placement(left, right, false, false, 360));
    // a tablet upright: a phone's width
    assert_eq!(at(left, split::DOCK_MAX_DP), split::placement(left, full, false, true, 800));
    assert_eq!(None, split::placement(full, right, false, false, 360));
    // 20% of 250 dp is 50, under a side button: the whole width; 280 leaves 56, just enough
    assert_eq!(None, split::placement(right, full, false, true, 250));
    assert_eq!(at(right, 224), split::placement(right, full, false, true, 280));
    // split, the letters take the width, the other boards go as the split's setting says
    assert_eq!(None, split::placement(left, right, true, true, 800));
    assert_eq!(at(right, split::dock_width(800)), split::placement(left, right, true, false, 800));
    assert_eq!(None, split::placement(left, full, true, false, 800));
}

#[test]
#[should_panic(expected = "a half of other than 5 keys")]
fn a_half_of_other_than_five_keys_is_a_mistake() {
    Sizes::new(800).row(&[0, 1, 2, 3, 4, 5], &[0, 1, 2, 3, 4], -1);
}

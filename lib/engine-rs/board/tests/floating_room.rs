//! The floating keyboard's room: under gesture navigation the docking zone's mark shares the bottom with the bar's
//! frame, so a turned phone's keyboard goes as low as the bar lets it; above a button bar, whose scrim would hide it,
//! the mark keeps a band of its own.

use youmo_board::floating::{self, Spot};

// the emulator turned, 440 dpi: 1080 px high, the bar's frame 48 dp, the mark 32 dp
const HEIGHT: f32 = 1080.0;
const FRAME: f32 = 132.0;
const MARK: f32 = 88.0;

#[test]
fn under_gestures_the_mark_goes_over_the_bars_frame() {
    let room = floating::room(HEIGHT, 0.0, FRAME, MARK, true);
    assert_eq!(room, HEIGHT - FRAME);
    // at its lowest, the keyboard's bottom is right on the bar's frame; the mark under it, within the frame
    let (_, top) = floating::place(Spot { x: 0.5, y: 1.0 }, (1155.0, 630.0), (2340.0, room));
    assert_eq!(top + 630.0, HEIGHT - FRAME);
    let margin = floating::mark_margin(FRAME as i32, MARK as i32, true) as f32;
    assert_eq!(HEIGHT - margin - MARK, top + 630.0, "the mark starts where the keyboard ends");
}

#[test]
fn above_a_button_bar_the_mark_has_its_own_band() {
    let room = floating::room(HEIGHT, 0.0, FRAME, MARK, false);
    assert_eq!(room, HEIGHT - FRAME - MARK);
    let margin = floating::mark_margin(FRAME as i32, MARK as i32, false) as f32;
    assert_eq!(margin, FRAME, "the mark sits on the bar");
    assert_eq!(HEIGHT - margin - MARK, room, "and the keyboard on the mark");
}

#[test]
fn no_bar_or_a_thin_one_leaves_the_mark_its_own_band() {
    for over_bar in [true, false] {
        assert_eq!(floating::room(HEIGHT, 0.0, 0.0, MARK, over_bar), HEIGHT - MARK);
        assert_eq!(floating::mark_margin(0, MARK as i32, over_bar), 0);
    }
    assert_eq!(floating::room(HEIGHT, 0.0, 66.0, MARK, true), HEIGHT - MARK);
    assert_eq!(floating::mark_margin(66, MARK as i32, true), 0);
}

#[test]
fn the_top_inset_is_left_above() {
    assert_eq!(floating::room(HEIGHT, 72.0, FRAME, MARK, true), HEIGHT - 72.0 - FRAME);
    assert_eq!(floating::room(HEIGHT, 72.0, FRAME, MARK, false), HEIGHT - 72.0 - FRAME - MARK);
}

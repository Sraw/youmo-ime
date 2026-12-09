//! The touch layer: a key's touches, a whole keyboard's, and the strokes and glides across it.

use crate::board_touch::{board_touch, draws, ink_pad};
use crate::golden::Case;
use crate::key_swipe_touch::key_swipe_touch;
use crate::key_touch::key_gesture;
use crate::stroke_touch::{glide_touch, page_stroke, split_gap, stroke_shape};

pub(crate) const CASES: &[Case] = &[
    ("touch/key-gesture", key_gesture),
    ("touch/key-gesture-recorded", key_gesture),
    ("keys/key-swipe-touch", key_swipe_touch),
    ("touch/board-touch", board_touch),
    ("touch/glide-touch", glide_touch),
    ("touch/page-stroke", page_stroke),
    ("touch/stroke-shape", stroke_shape),
    ("touch/split-gap", split_gap),
    ("touch/ink-pad", ink_pad),
    ("touch/draws", draws),
];

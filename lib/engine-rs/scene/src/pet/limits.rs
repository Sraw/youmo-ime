//! Kotlin `PetLimits`: what a pet's sheets may be.
use super::{Name, Pet, PetState};

pub const MAX_SHEET_BYTES: i64 = 512 * 1024;
pub const MAX_SHEET_SIDE: i32 = 2048;
pub const MAX_FRAME_SIDE: i32 = 256;
pub const MAX_FRAMES: i32 = 24;
pub const MAX_TOTAL_FRAMES: i32 = 96;
pub const MAX_FPS: i32 = 30;
pub const MAX_RESTING_FPS: i32 = 8;
pub const MIN_SIZE_DP: f64 = 16.0;
pub const MAX_SIZE_DP: f64 = 64.0;
pub const DEFAULT_SIZE_DP: f64 = 40.0;
pub const MAX_OFFSET_DP: f64 = 32.0;
pub const MAX_SINK_DP: f64 = 32.0;
pub const ROOM_TIMES: i32 = 4;

/// Kotlin `PetLimits.FORMAT`.
pub const FORMAT: [(&str, i64); 12] = [
    ("sheetBytes", MAX_SHEET_BYTES),
    ("sheetSide", MAX_SHEET_SIDE as i64),
    ("frameSide", MAX_FRAME_SIDE as i64),
    ("frames", MAX_FRAMES as i64),
    ("totalFrames", MAX_TOTAL_FRAMES as i64),
    ("fps", MAX_FPS as i64),
    ("restingFps", MAX_RESTING_FPS as i64),
    ("minSizeDp", 16),
    ("maxSizeDp", 64),
    ("offsetDp", 32),
    ("sinkDp", 32),
    ("roomTimes", ROOM_TIMES as i64),
];

const KB: i64 = 1024;

/// What a sheet may be wrong in, [Fault::id] and [Fault::args] for a page with words of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Animated,
    Bytes(i64),
    NoImage,
    Side(i32, i32),
    /// Its width and the columns that do not cut it.
    Columns(i32, i32),
    Rows(i32, i32),
    Frame(i32, i32),
}

impl Fault {
    pub fn id(&self) -> &'static str {
        match self {
            Fault::Animated => "animated",
            Fault::Bytes(_) => "bytes",
            Fault::NoImage => "no-image",
            Fault::Side(..) => "side",
            Fault::Columns(..) => "columns",
            Fault::Rows(..) => "rows",
            Fault::Frame(..) => "frame",
        }
    }

    pub fn args(&self) -> Vec<i64> {
        match *self {
            Fault::Animated | Fault::NoImage => Vec::new(),
            Fault::Bytes(n) => vec![n],
            Fault::Side(a, b) | Fault::Columns(a, b) | Fault::Rows(a, b) | Fault::Frame(a, b) => {
                vec![a.into(), b.into()]
            }
        }
    }
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Animated => write!(f, "an animated WebP: a sheet is a still image"),
            Fault::Bytes(n) => write!(f, "{} KB, over {} KB", n / KB, MAX_SHEET_BYTES / KB),
            Fault::NoImage => write!(f, "not an image"),
            Fault::Side(w, h) => write!(f, "{w}×{h} px, over {MAX_SHEET_SIDE} px a side"),
            Fault::Columns(w, n) => write!(f, "{w} px wide, not {n} columns"),
            Fault::Rows(h, n) => write!(f, "{h} px high, not {n} rows"),
            Fault::Frame(w, h) => write!(f, "frames of {w}×{h} px, over {MAX_FRAME_SIDE} px a side"),
        }
    }
}

/// What is wrong with [state]'s sheet, or None.
pub fn check(state: &PetState, w: i32, h: i32, bytes: i64, animated: bool) -> Option<String> {
    fault(state, w, h, bytes, animated).map(|f| f.to_string())
}

pub fn fault(state: &PetState, w: i32, h: i32, bytes: i64, animated: bool) -> Option<Fault> {
    if animated {
        Some(Fault::Animated)
    } else if bytes > MAX_SHEET_BYTES {
        Some(Fault::Bytes(bytes))
    } else if w <= 0 || h <= 0 {
        Some(Fault::NoImage)
    } else if w.max(h) > MAX_SHEET_SIDE {
        Some(Fault::Side(w, h))
    } else if w % state.columns != 0 {
        Some(Fault::Columns(w, state.columns))
    } else if h % state.rows() != 0 {
        Some(Fault::Rows(h, state.rows()))
    } else {
        let (fw, fh) = (w / state.columns, h / state.rows());
        (fw.max(fh) > MAX_FRAME_SIDE).then_some(Fault::Frame(fw, fh))
    }
}

pub fn total(pet: &Pet) -> i32 {
    pet.states.iter().map(|(_, s)| s.frames).sum()
}

pub fn fps(name: Name) -> i32 {
    if resting(name) { MAX_RESTING_FPS } else { MAX_FPS }
}

pub fn resting(name: Name) -> bool {
    matches!(name, Name::Idle | Name::Sleep)
}

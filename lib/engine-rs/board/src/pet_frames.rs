// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What of a theme pet's sheets to decode and how a frame is drawn in its box (the app's `PetFrames`, its rules without the
//! bitmaps): each frame decoded about as large as drawn within a memory budget, the states left out as if the theme had
//! none; drawn as large as the box allows, a whole number of times where it is made big, so pixel art stays sharp.

use youmo_scene::kt::round_int;
use youmo_scene::pet::{Name, Pet, PetState, Place};

use crate::notice_place::Frame;
use crate::pet_touch::{Cells, hit_shape};

pub const BUDGET_BYTES: i64 = 6 * 1024 * 1024;
/// A phone short of memory: half.
pub const LOW_MEMORY_BUDGET_BYTES: i64 = 3 * 1024 * 1024;
/// A box or an idle frame smaller than this is too small to see move: idle stands on one frame.
pub const MIN_MOVING_PX: i32 = 24;
const BYTES_PER_PIXEL: i64 = 4;
/// A pixel more than half opaque is the pet's, for its touches.
pub const HALF_OPAQUE: u8 = 127;

// the most a phone short of memory loses first, idle never
const DROPPED: [Name; 8] =
    [Name::Drag, Name::Tap, Name::Wake, Name::Sleep, Name::Space, Name::Enter, Name::Delete, Name::Typing];

/// A state's sheet as decoded: `width` × `height` for all its frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub width: i32,
    pub height: i32,
}

impl Target {
    pub fn bytes(&self) -> i64 {
        i64::from(self.width) * i64::from(self.height) * BYTES_PER_PIXEL
    }
}

/// What to decode: each kept state's target in the pet's order; `still`, idle on its first frame alone (decode the whole
/// idle sheet, draw frame 0); `dropped`, in the order they went, for the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub targets: Vec<(Name, Target)>,
    pub still: bool,
    pub dropped: Vec<Name>,
}

impl Plan {
    pub fn target(&self, name: Name) -> Option<Target> {
        self.targets.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
    }

    /// The pet the machine plays (`youmo_scene::pet::machine::PetMachine::new`): the states `decoded`, idle a single
    /// frame where the plan is still. None where idle was not decoded: no pet.
    pub fn kept(&self, pet: &Pet, decoded: impl Fn(Name) -> bool) -> Option<Pet> {
        if !decoded(Name::Idle) || self.target(Name::Idle).is_none() {
            return None;
        }
        let states = pet
            .states
            .iter()
            .filter(|(n, _)| self.target(*n).is_some() && decoded(*n))
            .map(|(n, s)| {
                (*n, if self.still && *n == Name::Idle { PetState { frames: 1, ..s.clone() } } else { s.clone() })
            })
            .collect();
        Some(Pet { states, ..pet.clone() })
    }
}

/// What to decode of sheets of `size` (width, height; None: unreadable or failing `youmo_scene::pet::check`, left out)
/// for a box of `box_px`: each frame shrunk to fit it, never enlarged; over `budget` states dropped, then idle shrunk.
/// None where idle cannot be read.
pub fn plan(pet: &Pet, size: impl Fn(Name) -> Option<(i32, i32)>, box_px: i32, budget: i64) -> Option<Plan> {
    let mut targets: Vec<(Name, Target)> = Vec::new();
    for (name, s) in &pet.states {
        let Some((w, h)) = size(*name) else { continue };
        let (fw, fh) = (w / s.columns, h / s.rows());
        let scale = (f64::from(box_px) / f64::from(fw.max(fh))).min(1.0);
        let tw = round_int(f64::from(fw) * scale).max(1);
        let th = round_int(f64::from(fh) * scale).max(1);
        targets.push((*name, Target { width: tw * s.columns, height: th * s.rows() }));
    }
    let idle = pet.idle();
    let mut idle_target = targets.iter().find(|(n, _)| *n == Name::Idle)?.1;
    let total = |t: &[(Name, Target)]| t.iter().map(|(_, t)| t.bytes()).sum::<i64>();
    let mut dropped = Vec::new();
    for name in DROPPED {
        if total(&targets) <= budget {
            break;
        }
        if let Some(i) = targets.iter().position(|(n, _)| *n == name) {
            targets.remove(i);
            dropped.push(name);
        }
    }
    let shrunk = idle_target.bytes() > budget;
    if shrunk {
        let f = (budget as f64 / idle_target.bytes() as f64).sqrt();
        let tw = ((f64::from(idle_target.width / idle.columns) * f).floor() as i32).max(1);
        let th = ((f64::from(idle_target.height / idle.rows()) * f).floor() as i32).max(1);
        idle_target = Target { width: tw * idle.columns, height: th * idle.rows() };
        if let Some(t) = targets.iter_mut().find(|(n, _)| *n == Name::Idle) {
            t.1 = idle_target;
        }
    }
    // a small frame is drawn at the box's size: only a small box, or idle shrunk for memory, is too small to move
    let still = box_px < MIN_MOVING_PX
        || shrunk && (idle_target.width / idle.columns).max(idle_target.height / idle.rows()) < MIN_MOVING_PX;
    if still {
        dropped.extend(targets.iter().map(|(n, _)| *n).filter(|n| *n != Name::Idle));
        targets.retain(|(n, _)| *n == Name::Idle);
    }
    Some(Plan { targets, still, dropped })
}

/// The power-of-two sample to decode a sheet of `size` at: the largest still at least `target`; then scaled to it.
pub fn sample(size: (i32, i32), target: Target) -> i32 {
    let mut sample = 1;
    while size.0 / (sample * 2) >= target.width && size.1 / (sample * 2) >= target.height {
        sample *= 2;
    }
    sample
}

/// Whether `pet`'s frames stand on its box's bottom, its feet on the keyboard's top edge: `pet` as `pet_host::Setup`
/// made it, already at the bar's end where the user's switch keeps it off the top edge.
pub fn stands(pet: &Pet) -> bool {
    pet.place == Place::Above
}

/// Where a frame of `frame_w` × `frame_h` is drawn in a box of `box_px`: its own shape, as large as the box allows, at
/// its middle, or on its bottom where it `stands`; twice or more a whole number of times, so pixel art stays sharp. True
/// where it is to be smoothed (drawn with filtering).
pub fn fit(frame_w: i32, frame_h: i32, box_px: i32, stands: bool) -> (Frame, bool) {
    let fit = box_px as f32 / frame_w.max(frame_h) as f32;
    let scale = if fit >= 2.0 { fit.floor() } else { fit };
    let w = (frame_w as f32 * scale) as i32;
    let h = (frame_h as f32 * scale) as i32;
    let c = box_px / 2;
    let top = if stands { box_px - h } else { c - h / 2 };
    (Frame { left: c - w / 2, top, right: c - w / 2 + w, bottom: top + h }, fit < 2.0)
}

/// Frame `i`'s rectangle in a sheet of `columns`, frames of `frame_w` × `frame_h` as decoded.
pub fn source(i: i32, columns: i32, frame_w: i32, frame_h: i32) -> Frame {
    let (x, y) = (i % columns * frame_w, i / columns * frame_h);
    Frame { left: x, top: y, right: x + frame_w, bottom: y + frame_h }
}

/// A decoded sheet for [hit]: its frames' size, the whole sheet's, and a pixel's alpha.
pub struct Pixels<'a> {
    pub frame_w: i32,
    pub frame_h: i32,
    pub width: i32,
    pub height: i32,
    pub alpha: &'a dyn Fn(i32, i32) -> u8,
}

/// The cells of `cell` px of a box of `box_px` that some frame of `sheets` draws on, each drawn as [fit] places it: what
/// the pet takes of the touches above the keyboard (`pet_touch::drawn`). Off the main thread, as the frames load.
pub fn hit(sheets: &[Pixels], box_px: i32, cell: i32, stands: bool) -> Vec<Cells> {
    let n = (box_px + cell - 1) / cell;
    let mut drawn = vec![false; (n * n) as usize];
    for s in sheets {
        let (dst, _) = fit(s.frame_w, s.frame_h, box_px, stands);
        let sx = dst.width() as f32 / s.frame_w as f32;
        let sy = dst.height() as f32 / s.frame_h as f32;
        let columns: Vec<(i32, i32)> = (0..s.frame_w).map(|i| cells_of(dst.left, i, sx, cell, n)).collect();
        for y in 0..s.height {
            let rows = cells_of(dst.top, y % s.frame_h, sy, cell, n);
            for x in 0..s.width {
                if (s.alpha)(x, y) <= HALF_OPAQUE {
                    continue;
                }
                let cs = columns[(x % s.frame_w) as usize];
                for r in rows.0..=rows.1 {
                    for c in cs.0..=cs.1 {
                        drawn[(r * n + c) as usize] = true;
                    }
                }
            }
        }
    }
    hit_shape(n, n, |c, r| drawn[(r * n + c) as usize])
}

// along one axis, the cells source pixel `i` covers drawn `scale` times from `start`: at least one, within `n`
fn cells_of(start: i32, i: i32, scale: f32, cell: i32, n: i32) -> (i32, i32) {
    let first = (((start as f32 + i as f32 * scale) as i32) / cell).clamp(0, n - 1);
    let last = ((((start as f32 + (i + 1) as f32 * scale) as i32) - 1).max(0) / cell).clamp(first, n - 1);
    (first, last)
}

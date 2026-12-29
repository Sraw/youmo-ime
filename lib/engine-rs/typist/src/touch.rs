//! Where a key was touched, as the engine reads it (ime-core's `KeyBoxes`): for the slips it corrects by place.

use std::cmp::Ordering;
use youmo_engine_ffi::{RsNear, RsTouch};

/// A typing key as drawn, in dp: [char] what it types (a letter in lower case, `2` to `9` on the nine keys).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyBox {
    pub char: char,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    /// Its letters are drawn one over another, so a tap is read by where down it it fell.
    pub stacked: bool,
}

impl KeyBox {
    fn cx(&self) -> f32 {
        (self.left + self.right) / 2.0
    }

    fn cy(&self) -> f32 {
        (self.top + self.bottom) / 2.0
    }

    fn w(&self) -> f32 {
        self.right - self.left
    }

    fn h(&self) -> f32 {
        self.bottom - self.top
    }

    fn apart(&self, to: &KeyBox) -> f32 {
        (self.cx() - to.cx()).powi(2) + (self.cy() - to.cy()).powi(2)
    }
}

/// The finger that pressed the [hit]th of [keys] at [x], [y] (dp, as the keys).
#[derive(Clone, Copy, Debug)]
pub struct Tap<'a> {
    pub keys: &'a [KeyBox],
    pub hit: usize,
    pub x: f32,
    pub y: f32,
}

// keys above/below overlapping by less than this share of width are no neighbours (a corner)
const OVERLAP: f32 = 0.01;
// a key belongs to a row whose line passes at least this share of the line key's height inside it
const SAME_ROW: f32 = 0.25;

impl Tap<'_> {
    /// None where there is no such key, or one of no size.
    pub(crate) fn touch(&self) -> Option<RsTouch> {
        let k = self.keys.get(self.hit).filter(|k| k.w() > 0.0 && k.h() > 0.0)?;
        // a character on several keys (a split keyboard) is at the copy nearest the key hit
        let mut keys: Vec<KeyBox> = vec![*k];
        for b in self.keys.iter().filter(|b| b.char != k.char) {
            match keys.iter_mut().find(|o| o.char == b.char) {
                Some(o) if b.apart(k) < o.apart(k) => *o = *b,
                Some(_) => {}
                None => keys.push(*b),
            }
        }
        let near = |o: &KeyBox| RsNear {
            char: o.char as u16,
            nx: (o.cx() - k.cx()) / k.w(),
            ny: (o.cy() - k.cy()) / k.h(),
            nw: o.w() / k.w(),
            nh: o.h() / k.h(),
            stacked: o.stacked,
        };
        let near = around(&keys, k).iter().map(near).collect();
        let (dx, dy) = ((self.x - k.cx()) / k.w(), (self.y - k.cy()) / k.h());
        Some(RsTouch { dx, dy, width_dp: k.w(), height_dp: k.h(), stacked: k.stacked, near })
    }
}

// the keys beside [k] in its rows, then those over and under it
fn around(keys: &[KeyBox], k: &KeyBox) -> Vec<KeyBox> {
    let rows = rows_of(keys);
    // a key spanning two rows is in both
    let inside: Vec<usize> = (0..rows.len()).filter(|&r| rows[r].contains(k)).collect();
    let (Some(first), Some(last)) = (inside.first(), inside.last()) else { return Vec::new() };
    let mut out: Vec<KeyBox> = Vec::new();
    let mut add = |o: &KeyBox| {
        if o != k && !out.contains(o) {
            out.push(*o);
        }
    };
    for &r in &inside {
        rows[r].iter().rev().find(|o| o.cx() < k.cx()).into_iter().for_each(&mut add);
        rows[r].iter().find(|o| o.cx() > k.cx()).into_iter().for_each(&mut add);
    }
    for other in [first.checked_sub(1), Some(last + 1)].into_iter().flatten().filter_map(|r| rows.get(r)) {
        other.iter().filter(|o| o.right.min(k.right) - o.left.max(k.left) > OVERLAP * k.w()).for_each(&mut add);
    }
    out
}

// top to bottom, left to right; a row is a line through the middle of the key that drew it, drawn lowest keys first,
// so a two-row-high key meets both rows' lines
fn rows_of(keys: &[KeyBox]) -> Vec<Vec<KeyBox>> {
    let by = |a: f32, b: f32| a.partial_cmp(&b).unwrap_or(Ordering::Equal);
    let mut lowest = keys.to_vec();
    lowest.sort_by(|a, b| by(a.h(), b.h()).then(by(a.cy(), b.cy())));
    let mut rows: Vec<(f32, f32, Vec<KeyBox>)> = Vec::new();
    for b in lowest {
        let mut met = false;
        for (y, h, row) in &mut rows {
            if *y > b.top + SAME_ROW * *h && *y < b.bottom - SAME_ROW * *h {
                row.push(b);
                met = true;
            }
        }
        if !met {
            rows.push((b.cy(), b.h(), vec![b]));
        }
    }
    rows.sort_by(|a, b| by(a.0, b.0));
    rows.into_iter()
        .map(|(_, _, mut row)| {
            row.sort_by(|a, b| by(a.cx(), b.cx()));
            row
        })
        .collect()
}

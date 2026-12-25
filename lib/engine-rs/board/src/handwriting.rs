// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Writing on the keys: whether the letters are written on now (ime-core's `HandwritingMode`; its looks are the scene
//! crate's `engine::written_keys`) and the strokes written (`InkPad`).

use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

use youmo_engine::runtime::im;

use crate::posted::NEVER;

/// Not in a `password` field (shown as read), nor English, whose keys are typed.
pub fn offered(im: &str, password: bool) -> bool {
    !password && im::writes_on_keys(im)
}

/// What is typed goes to quick input, Unicode or a lookup, told by the line `aux` above the code: a prompt (its colon, a
/// hint after it at first), or anything with a code. The input method's label, shown alone for a second as it is switched to, is none.
pub fn temp_mode(aux: &str, code_empty: bool, quick_input: bool) -> bool {
    quick_input || !aux.is_empty() && (!code_empty || aux.contains([':', '：']))
}

/// [offered], and the keys shown now are written on: not under a `temp_mode` (quick input, Unicode), on `letters` alone
/// (no numbers, symbols or emoji), nor with touch exploration, whose taps find keys.
pub fn writable(im: &str, password: bool, temp_mode: bool, letters: bool, touch_exploring: bool) -> bool {
    offered(im, password) && !temp_mode && letters && !touch_exploring
}

/// What the letters are written on by.
#[derive(Clone, Debug, Default)]
pub struct Writes<'a> {
    /// The user's toggle, the toolbar's 手写.
    pub open: bool,
    pub im: &'a str,
    pub password: bool,
    pub temp_mode: bool,
    pub recognizer_loadable: bool,
    /// Its taps find keys.
    pub touch_exploring: bool,
}

impl Writes<'_> {
    pub fn on(&self) -> bool {
        self.open
            && writable(self.im, self.password, self.temp_mode, true, self.touch_exploring)
            && self.recognizer_loadable
    }
}

/// Unless set: [InkPad::set_finish_ms].
pub const FINISH_MS: i64 = 700;

// across pads: a keyboard made again goes on from the last's pieces
static PIECES: AtomicI32 = AtomicI32::new(0);

/// x and y in turn.
pub type Stroke = Arc<[f32]>;

#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub strokes: Vec<Stroke>,
    pub piece: i32,
    /// Later reads higher.
    pub id: i32,
}

/// Handwriting strokes: each stroke asks for the piece to be read; the pen up for `finish_ms` ends the piece (ink wiped,
/// reading kept). Pieces are numbered across pads; the engine says which it ended, and the pad wipes the current one if
/// among them ([InkPad::ended]).
#[derive(Debug)]
pub struct InkPad {
    done: Vec<Stroke>,
    current: Option<Vec<f32>>,
    last_up: i64,
    reads: i32,
    finish_ms: i64,
    piece: i32,
    edits: i32,
    wake_at: i64,
}

impl Default for InkPad {
    fn default() -> Self {
        Self {
            done: Vec::new(),
            current: None,
            last_up: 0,
            reads: 0,
            finish_ms: FINISH_MS,
            piece: next_piece(),
            edits: 0,
            wake_at: NEVER,
        }
    }
}

fn next_piece() -> i32 {
    PIECES.fetch_add(1, Ordering::Relaxed)
}

impl InkPad {
    /// The user's to set, the hand's pace.
    pub fn set_finish_ms(&mut self, ms: i64) {
        // a stored setting, checked here rather than at every door: never a panic, at least a millisecond
        self.finish_ms = ms.max(1);
    }

    pub fn piece(&self) -> i32 {
        self.piece
    }

    pub fn finished(&self) -> &[Stroke] {
        &self.done
    }

    /// What was drawn of `finished` holds while this is the same.
    pub fn edits(&self) -> i32 {
        self.edits
    }

    /// The stroke being drawn.
    pub fn under_pen(&self) -> Option<&[f32]> {
        self.current.as_deref()
    }

    pub fn down(&mut self, x: f32, y: f32) {
        self.current = Some(vec![x, y]);
    }

    pub fn moved(&mut self, x: f32, y: f32) {
        if let Some(stroke) = &mut self.current {
            stroke.extend([x, y]);
        }
    }

    pub fn up(&mut self, time: i64) -> Option<Read> {
        self.done.push(self.current.take()?.into());
        self.edits += 1;
        self.last_up = time;
        Some(self.read())
    }

    /// The touch cancelled.
    pub fn cancel(&mut self) {
        self.current = None;
    }

    /// The pen up long enough since the last stroke or `undo`: ink wiped, reading left, the next stroke another piece.
    pub fn finish(&mut self, time: i64) -> bool {
        if self.done.is_empty() || self.current.is_some() || time - self.last_up < self.finish_ms {
            return false;
        }
        self.next();
        true
    }

    /// Uptime ms the platform is to `tick` at; [NEVER] for none.
    pub fn wake_at(&self) -> i64 {
        self.wake_at
    }

    /// `finish` tried `finish_ms` after `now`, the platform's now rather than the stroke's time, as a timer started then.
    pub fn finish_later(&mut self, now: i64) {
        self.wake_at = now + self.finish_ms;
    }

    pub fn finish_off(&mut self) {
        self.wake_at = NEVER;
    }

    /// At `wake_at`, `finish`: the strokes that piece ended with, None where none ended.
    pub fn tick(&mut self, now: i64) -> Option<Vec<Stroke>> {
        if now < self.wake_at {
            return None;
        }
        self.wake_at = NEVER;
        let strokes = self.done.clone();
        self.finish(now).then_some(strokes)
    }

    /// The pad hidden: wiped, the next stroke another's.
    pub fn next(&mut self) {
        self.done.clear();
        self.edits += 1;
        self.current = None;
        self.piece = next_piece();
    }

    /// Whether the one being written was among them, now wiped.
    pub fn ended(&mut self, latest: i32) -> bool {
        if latest < self.piece {
            return false;
        }
        self.next();
        true
    }

    /// None with no stroke, backspace then the engine's; the finishing pause counts from `time` (the stroke is often
    /// rewritten).
    pub fn undo(&mut self, time: i64) -> Option<Read> {
        if self.current.is_some() {
            return None;
        }
        self.done.pop()?;
        self.edits += 1;
        self.last_up = time;
        Some(self.read())
    }

    fn read(&mut self) -> Read {
        self.reads += 1;
        Read { strokes: self.done.clone(), piece: self.piece, id: self.reads }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_alone_is_no_temp_mode() {
        assert!(!temp_mode("", true, false));
        assert!(!temp_mode("拼", true, false), "switched to");
        assert!(temp_mode("拼", false, false), "looking up");
        assert!(temp_mode("Unicode：（输入编码或名字）", true, false));
        assert!(temp_mode("", true, true));
    }

    #[test]
    fn writable_on_letters_alone() {
        let pinyin = "pinyin";
        assert!(writable(pinyin, false, false, true, false));
        assert!(!writable(pinyin, true, false, true, false), "a password");
        assert!(!writable("keyboard-us", false, false, true, false), "English");
        assert!(!writable(pinyin, false, true, true, false), "quick input");
        assert!(!writable(pinyin, false, false, false, false), "numbers");
        assert!(!writable(pinyin, false, false, true, true), "a screen reader");
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 两指手势: two fingers down on the letters together and swiped one way, each way a quick command of the user's
//! (`two_finger_gestures`). The keys keep both touches meanwhile, nothing held back, so fast typing is never slowed:
//! the gesture takes them (cancelled, nothing typed) only once it is sure. Two thumbs typing overlap too, but each moves
//! far less than [ACROSS] and they rarely go the same way: [TwoFinger] reads one only where every test passes.

use crate::shortcut::KeyCommand;
use crate::swipe_slots::Way;

/// The second finger down this soon after the first.
const TOGETHER_MS: i64 = 250;
/// The first finger's drift by then, in key widths: further, it was a stroke, a glide or a slide already.
const STILL: f32 = 0.3;
/// How far each finger goes: across in key widths, up or down in key heights.
const ACROSS: f32 = 0.8;
const ALONG: f32 = 0.5;
/// The two fingers' directions at most this far apart, in degrees.
const APART: f32 = 35.0;
/// The gap between them changed less than this share of what it was: no pinch.
const SPREAD: f32 = 0.4;
/// Read at most this long after the second finger came down: two fingers resting, then moving, are no swipe.
const WITHIN_MS: i64 = 1000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Finger {
    id: i32,
    x0: f32,
    y0: f32,
    x: f32,
    y: f32,
}

impl Finger {
    fn new(id: i32, x: f32, y: f32) -> Self {
        Self { id, x0: x, y0: y, x, y }
    }

    fn moved(&self) -> (f32, f32) {
        (self.x - self.x0, self.y - self.y0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    #[default]
    Idle,
    One {
        first: Finger,
        time: i64,
    },
    Two {
        a: Finger,
        b: Finger,
        time: i64,
        width: f32,
        height: f32,
    },
    /// Read: every event the gesture's to the last lift.
    Taken,
    /// No gesture this touch.
    Off,
}

/// One touch's two fingers, told every event a keyboard has ([crate::board_touch::BoardTouch]).
#[derive(Clone, Copy, Debug, Default)]
pub struct TwoFinger {
    state: State,
}

impl TwoFinger {
    pub fn down(&mut self, id: i32, x: f32, y: f32, time: i64) {
        self.state = State::One { first: Finger::new(id, x, y), time };
    }

    /// A second finger at `x`, `y`, the first now at `first`. `may`: the setting on, both on the letters, the first
    /// finger's touch still the keys' (no stroke, glide, ink nor a swipe of its own holding it); `width` and `height`:
    /// a letter key's.
    pub fn pointer_down(
        &mut self,
        id: i32,
        (x, y): (f32, f32),
        first: (f32, f32),
        time: i64,
        may: bool,
        keys: (f32, f32),
    ) {
        let (width, height) = keys;
        self.state = match self.state {
            State::One { first: f, time: t } if may && width > 0.0 && height > 0.0 && time - t <= TOGETHER_MS => {
                let a = Finger { x: first.0, y: first.1, ..f };
                let (dx, dy) = a.moved();
                if dx.hypot(dy) > STILL * width {
                    State::Off
                } else {
                    State::Two { a, b: Finger::new(id, x, y), time, width, height }
                }
            }
            State::Taken => State::Taken,
            _ => State::Off,
        };
    }

    /// The fingers' places now, by id: the way swiped once it is one, None before and after.
    pub fn moved(&mut self, fingers: &[(i32, f32, f32)], time: i64) -> Option<Way> {
        let State::Two { mut a, mut b, time: t, width, height } = self.state else { return None };
        for &(id, x, y) in fingers {
            if id == a.id {
                (a.x, a.y) = (x, y);
            } else if id == b.id {
                (b.x, b.y) = (x, y);
            }
        }
        if time - t > WITHIN_MS {
            self.state = State::Off;
            return None;
        }
        self.state = State::Two { a, b, time: t, width, height };
        let way = swiped(a, b, width, height)?;
        self.state = State::Taken;
        Some(way)
    }

    /// A finger lifted: the touch ends for the gesture, read or not, till the next first finger.
    pub fn lifted(&mut self, last: bool) {
        self.state = match self.state {
            _ if last => State::Idle,
            State::Taken => State::Taken,
            _ => State::Off,
        };
    }

    /// Read this touch: its events are the gesture's to the last lift.
    pub fn taken(&self) -> bool {
        self.state == State::Taken
    }

    /// Two fingers down that may yet be read.
    pub fn watching(&self) -> bool {
        matches!(self.state, State::Two { .. })
    }

    /// No gesture this touch: a key's own swipe holds it.
    pub fn stop(&mut self) {
        if matches!(self.state, State::One { .. } | State::Two { .. }) {
            self.state = State::Off;
        }
    }
}

fn swiped(a: Finger, b: Finger, width: f32, height: f32) -> Option<Way> {
    let ((ax, ay), (bx, by)) = (a.moved(), b.moved());
    let (mx, my) = (ax + bx, ay + by);
    let way = if mx.abs() >= my.abs() {
        let far = ACROSS * width;
        if ax.signum() != bx.signum() || ax.abs() < far || bx.abs() < far {
            return None;
        }
        if mx > 0.0 { Way::Right } else { Way::Left }
    } else {
        let far = ALONG * height;
        if ay.signum() != by.signum() || ay.abs() < far || by.abs() < far {
            return None;
        }
        if my > 0.0 { Way::Down } else { Way::Up }
    };
    let turn = (ay.atan2(ax) - by.atan2(bx)).abs().to_degrees();
    if turn.min(360.0 - turn) > APART {
        return None;
    }
    let gap = |p: (f32, f32), q: (f32, f32)| (p.0 - q.0).hypot(p.1 - q.1);
    let (was, now) = (gap((a.x0, a.y0), (b.x0, b.y0)), gap((a.x, a.y), (b.x, b.y)));
    if was > 0.0 && (now - was).abs() >= SPREAD * was {
        return None;
    }
    Some(way)
}

/// What each way of a two-finger swipe runs; stored as `two_finger_gestures`: `on` or `off`, then `<way>=<command>`
/// (`none` for none) by `;`. A command this version does not know does nothing and is written back as it was; a way
/// not stored is [DEFAULT]'s.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gestures {
    pub on: bool,
    ways: [Slot; 4],
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Slot {
    Command(Option<KeyCommand>),
    /// A later version's, as stored.
    Later(String),
}

/// 下滑打开 ⋯ 面板 (pulled down as it opens), 左右滑切换笔画/声调筛选, 上滑 none (收起键盘 is one to choose).
pub const DEFAULT: &str = "on;up=none;down=panel;left=filter_kind;right=filter_kind";
/// 0.8.0's test packages' default, which they wrote back when a way was changed and set back: read as never changed.
const TEST_DEFAULT: &str = "on;up=none;down=toolbar;left=filter_kind;right=filter_kind";
/// Written after [TEST_DEFAULT]'s very ways, chosen since, so that they are not read as never changed.
const CHOSEN: &str = ";chosen";
const NONE: &str = "none";

impl Default for Gestures {
    fn default() -> Self {
        let ways = [None, Some(KeyCommand::Panel), Some(KeyCommand::FilterKind), Some(KeyCommand::FilterKind)];
        Self { on: true, ways: ways.map(Slot::Command) }
    }
}

impl Gestures {
    pub fn parse(text: &str) -> Self {
        if text == TEST_DEFAULT {
            return Self::default();
        }
        let mut parts = text.split(';');
        let first = parts.next().unwrap_or_default();
        let mut gestures = Self { on: first != "off", ..Self::default() };
        for part in parts {
            let Some((way, value)) = part.split_once('=') else { continue };
            let Some(way) = Way::of_key(way) else { continue };
            gestures.ways[way as usize] = match value {
                NONE => Slot::Command(None),
                _ => {
                    KeyCommand::of_key(value).map_or_else(|| Slot::Later(value.to_string()), |c| Slot::Command(Some(c)))
                }
            };
        }
        gestures
    }

    pub fn serialize(&self) -> String {
        let ways = Way::ALL.iter().map(|&w| {
            let value = match &self.ways[w as usize] {
                Slot::Command(Some(c)) => c.key(),
                Slot::Command(None) => NONE,
                Slot::Later(text) => text,
            };
            format!(";{}={value}", w.key())
        });
        let mut text: String =
            std::iter::once(if self.on { "on" } else { "off" }).map(str::to_string).chain(ways).collect();
        if text == TEST_DEFAULT {
            text.push_str(CHOSEN);
        }
        text
    }

    /// What a swipe `way` runs now: none while off.
    pub fn command(&self, way: Way) -> Option<KeyCommand> {
        match &self.ways[way as usize] {
            Slot::Command(c) if self.on => *c,
            _ => None,
        }
    }

    /// Each way's, by [Way]'s order: what a keyboard's touches are told.
    pub fn commands(&self) -> [Option<KeyCommand>; 4] {
        Way::ALL.map(|w| self.command(w))
    }

    /// As the settings page shows it, whether on or off: the command's key, `none`, or a later version's as stored.
    pub fn shown(&self, way: Way) -> &str {
        match &self.ways[way as usize] {
            Slot::Command(Some(c)) => c.key(),
            Slot::Command(None) => NONE,
            Slot::Later(text) => text,
        }
    }

    pub fn set(&mut self, way: Way, command: Option<KeyCommand>) {
        self.ways[way as usize] = Slot::Command(command);
    }
}

/// The stored text with `way` set to the command of `key` (`none` or unknown: none); `way` empty: turned `on` or off
/// by `key` (`on`, `off`). For the settings pages.
pub fn with(stored: &str, way: &str, key: &str) -> String {
    let mut g = Gestures::parse(stored);
    match Way::of_key(way) {
        Some(way) => g.set(way, KeyCommand::of_key(key)),
        None => g.on = key == "on",
    }
    g.serialize()
}

/// What the settings pages offer a way, in the table's order, after 无: not 划动选择, which needs a swipe across one key.
pub fn offered() -> Vec<KeyCommand> {
    KeyCommand::ALL.into_iter().map(|c| c.0).filter(|c| *c != KeyCommand::SwipeSelect).collect()
}

#[cfg(test)]
mod tests;

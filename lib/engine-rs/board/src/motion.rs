// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The keyboard's one motion scale (ime-core's `Motion`): every animation takes length and curve from here; nothing typed
//! is animated; at most 150 ms.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// A long press's characters, a candidate's menu.
    Short,
    /// A notice, one panel for another, the idle bar and the candidates.
    Medium,
    /// One-handed to a side, floating and docked, the candidates expanded.
    Long,
}

/// In slows to a stop, out speeds away, a move does both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    Enter,
    Exit,
    Move,
}

/// A cubic Bézier's two points from (0, 0) to (1, 1), as every platform's own animations take it.
pub type Points = [f32; 4];

pub const LINEAR: Points = [0.0, 0.0, 1.0, 1.0];

impl Curve {
    pub fn points(self) -> Points {
        match self {
            Self::Enter => [0.05, 0.7, 0.1, 1.0],
            Self::Exit => [0.3, 0.0, 0.8, 0.15],
            Self::Move => [0.2, 0.0, 0.0, 1.0],
        }
    }
}

/// A theme's `transition=` easing by its name, CSS's; [LINEAR] for another.
pub fn easing(name: &str) -> Points {
    match name {
        "ease" => [0.25, 0.1, 0.25, 1.0],
        "ease-in" => [0.42, 0.0, 1.0, 1.0],
        "ease-out" => [0.0, 0.0, 0.58, 1.0],
        "ease-in-out" => [0.42, 0.0, 0.58, 1.0],
        _ => LINEAR,
    }
}

/// `system_scale`: the system's animation scale, 0 with 移除动画; `disabled`: 关闭动画.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub system_scale: f32,
    pub disabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { system_scale: 1.0, disabled: false }
    }
}

impl Settings {
    pub fn animates(&self) -> bool {
        !self.disabled && self.system_scale > 0.0
    }
}

pub const NOTICE_SLIDE_DP: i32 = 8;

impl Motion {
    /// 0 when animation is off.
    pub fn enter(self, settings: &Settings) -> i64 {
        match self {
            _ if !settings.animates() => 0,
            Self::Short => 100,
            Self::Medium => 120,
            Self::Long => 150,
        }
    }

    /// Three quarters of coming in: what leaves needs no reading.
    pub fn exit(self, settings: &Settings) -> i64 {
        self.enter(settings) * 3 / 4
    }
}

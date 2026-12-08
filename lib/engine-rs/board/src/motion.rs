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

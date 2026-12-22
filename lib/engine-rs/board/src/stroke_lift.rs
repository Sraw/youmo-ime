// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 笔画筛选灵敏度: how far a stroke goes before it is no tap, in heights of the key it came down on, so a tall nine-key
//! row's drift toward the next key (25–30dp) stays a tap.

/// The setting's values; their names are stored (`stroke_lift`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StrokeLift {
    High,
    #[default]
    Medium,
    Low,
}

/// In dp, whatever the key: a floating keyboard shrunk small, a keyboard made very tall.
const MIN_DP: f32 = 16.0;
const MAX_DP: f32 = 64.0;

impl StrokeLift {
    /// A name stored, anything else the default.
    pub fn of(name: &str) -> Self {
        match name {
            "High" => Self::High,
            "Low" => Self::Low,
            _ => Self::Medium,
        }
    }

    pub fn keys(self) -> f32 {
        match self {
            Self::High => 0.32,
            Self::Medium => 0.48,
            Self::Low => 0.8,
        }
    }

    /// In px, for a key `key_height` px tall; `density` px a dp.
    pub fn px(self, key_height: f32, density: f32) -> f32 {
        (self.keys() * key_height).clamp(MIN_DP * density, MAX_DP * density)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("KB-101")
    #[test]
    fn in_key_heights_within_bounds() {
        // a 50dp key at density 2: 16, 24 and 40 dp
        assert_eq!(StrokeLift::High.px(100.0, 2.0), 32.0);
        assert_eq!(StrokeLift::Medium.px(100.0, 2.0), 48.0);
        assert_eq!(StrokeLift::Low.px(100.0, 2.0), 80.0);
        // a floating keyboard's 30dp key, a keyboard made 100dp a row
        assert_eq!(StrokeLift::High.px(60.0, 2.0), 32.0);
        assert_eq!(StrokeLift::Low.px(200.0, 2.0), 128.0);
        assert_eq!(StrokeLift::of("Low"), StrokeLift::Low);
        assert_eq!(StrokeLift::of("24"), StrokeLift::Medium);
    }
}

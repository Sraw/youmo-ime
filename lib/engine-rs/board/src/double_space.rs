// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 连按两下空格: a second tap of the on-screen space soon after the first types the character the user chose, in the
//! Chinese input methods (English makes its own full stop, after its word's space).

/// As a double tap: the system's.
pub const WINDOW_MS: i64 = 300;

/// What the second space does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoubleSpace {
    /// A space, as any.
    Space,
    /// The space the first typed taken back, the character in its place.
    Replace,
    /// The character instead of a space: the first committed a candidate, typing no space.
    Type,
}

/// Whether a space tapped `since_last_ms` after the last one (negative: none, or another key between) is the second of a
/// pair; never in English, a field typed as it is (`raw_keys`: a terminal's, a password's, a number's or a phone's), an
/// address's field (a URL's or a mail's, where Chinese stays on), or with the setting off.
pub fn twice(since_last_ms: i64, on: bool, english: bool, raw_keys: bool, address: bool) -> bool {
    on && !english && !raw_keys && !address && (0..WINDOW_MS).contains(&since_last_ms)
}

/// The second space of a pair, once the first's commit has landed: `composing` still (the first committed nothing) is a
/// space; `before`, the unit before the cursor, a space is the first's.
pub fn second(composing: bool, before: Option<u16>) -> DoubleSpace {
    if composing {
        DoubleSpace::Space
    } else if before == Some(u16::from(b' ')) {
        DoubleSpace::Replace
    } else {
        DoubleSpace::Type
    }
}

/// The settings' choices (`double_space`), stored by name; an unknown one is off. With 英文标点 (`chinese_marks` false)
/// the half-width mark the punctuation keys type then, 、 a comma as on the nine keys' 1.
pub fn text_of(choice: &str, chinese_marks: bool) -> Option<&'static str> {
    let (chinese, english) = match choice {
        "FullStop" => ("。", "."),
        "Comma" => ("，", ","),
        "Pause" => ("、", ","),
        "Exclamation" => ("！", "!"),
        "Question" => ("？", "?"),
        _ => return None,
    };
    Some(if chinese_marks { chinese } else { english })
}

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("KB-371")
    #[test]
    fn a_pair_is_two_taps_close_together_outside_english() {
        assert!(twice(120, true, false, false, false));
        assert!(!twice(WINDOW_MS, true, false, false, false), "too slow");
        assert!(!twice(-1, true, false, false, false), "no first, or a key between");
        assert!(!twice(120, false, false, false, false));
        assert!(!twice(120, true, true, false, false), "English's own full stop");
        assert!(!twice(120, true, false, true, false));
        assert!(!twice(120, true, false, false, true), "a URL's or a mail's field");
    }

    // @Uat("KB-371")
    #[test]
    fn the_second_takes_back_the_firsts_space_or_follows_its_candidate() {
        assert_eq!(second(false, Some(32)), DoubleSpace::Replace);
        assert_eq!(second(false, Some(u16::from(b'a'))), DoubleSpace::Type);
        assert_eq!(second(false, None), DoubleSpace::Type);
        assert_eq!(second(true, Some(32)), DoubleSpace::Space);
    }

    // @Uat("KB-371")
    #[test]
    fn choices_follow_the_punctuation_mode() {
        assert_eq!(text_of("FullStop", true), Some("。"));
        assert_eq!(text_of("Pause", true), Some("、"));
        assert_eq!(text_of("FullStop", false), Some("."));
        assert_eq!(text_of("Pause", false), Some(","));
        assert_eq!(text_of("Question", false), Some("?"));
        assert_eq!(text_of("Off", true), None);
        assert_eq!(text_of("whatever", false), None);
    }
}

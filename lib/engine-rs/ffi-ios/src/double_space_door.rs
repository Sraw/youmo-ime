//! 连按两下空格 for Swift: the board crate's `double_space`, as Android's `RustDoubleSpace`.

use crate::panics::calm;
use youmo_board::double_space::{self, DoubleSpace};

/// What a pair's second space does.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecondSpace {
    Space,
    /// The first's space taken back, the text in its place.
    Replace,
    /// The text instead of a space.
    Type,
}

/// Whether a space tapped [since_last_ms] after the last one (negative: none, or another key between) is a pair's second;
/// [address] a URL's or a mail's field. A field typed as it is (FieldTraits.typedAsIs) never asks: iOS gives a keyboard
/// no terminal's raw keys.
#[uniffi::export]
pub fn double_space_twice(since_last_ms: i64, english: bool, address: bool) -> bool {
    calm(|| false, || double_space::twice(since_last_ms, true, english, false, address))
}

/// Once the first space's commit landed: [before] the UTF-16 unit before the cursor, negative for none.
#[uniffi::export]
pub fn double_space_second(composing: bool, before: i32) -> SecondSpace {
    match calm(|| DoubleSpace::Space, || double_space::second(composing, u16::try_from(before).ok())) {
        DoubleSpace::Space => SecondSpace::Space,
        DoubleSpace::Replace => SecondSpace::Replace,
        DoubleSpace::Type => SecondSpace::Type,
    }
}

/// The text of the setting's [choice] (`double_space`), half-width without [chinese_marks] (英文标点); none for off.
#[uniffi::export]
pub fn double_space_text(choice: String, chinese_marks: bool) -> Option<String> {
    calm(|| None, || double_space::text_of(&choice, chinese_marks).map(String::from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_controllers_secondspace_gets_each_branch() {
        assert_eq!(double_space_second(false, 32), SecondSpace::Replace);
        assert_eq!(double_space_second(false, '好' as i32), SecondSpace::Type);
        assert_eq!(double_space_second(false, -1), SecondSpace::Type);
        assert_eq!(double_space_second(true, 32), SecondSpace::Space);
        assert_eq!(double_space_text("Question".into(), false).as_deref(), Some("?"));
        assert_eq!(double_space_text("Off".into(), true), None);
        assert!(double_space_twice(100, false, false) && !double_space_twice(100, false, true));
    }
}

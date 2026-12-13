//! 连按两下空格 for Swift: the board crate's `double_space`, as Android's `RustDoubleSpace`.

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

/// Whether a space tapped [since_last_ms] after the last one (negative: none, or another key between) is a pair's second.
#[uniffi::export]
pub fn double_space_twice(since_last_ms: i64, english: bool) -> bool {
    double_space::twice(since_last_ms, true, english, false)
}

/// Once the first space's commit landed: [before] the UTF-16 unit before the cursor, negative for none.
#[uniffi::export]
pub fn double_space_second(composing: bool, before: i32) -> SecondSpace {
    match double_space::second(composing, u16::try_from(before).ok()) {
        DoubleSpace::Space => SecondSpace::Space,
        DoubleSpace::Replace => SecondSpace::Replace,
        DoubleSpace::Type => SecondSpace::Type,
    }
}

/// The text of the setting's [choice] (`double_space`); none for off.
#[uniffi::export]
pub fn double_space_text(choice: String) -> Option<String> {
    double_space::text_of(&choice).map(String::from)
}

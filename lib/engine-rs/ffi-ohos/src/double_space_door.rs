//! 连按两下空格 for ArkTS: the board crate's `double_space`, as Android's `RustDoubleSpace`.
use napi_derive_ohos::napi;
use youmo_board::double_space::{self, DoubleSpace};

/// Whether a space tapped [since_last_ms] after the last one (negative: none, or another key between) is a pair's second.
#[napi(catch_unwind)]
pub fn double_space_twice(since_last_ms: i64, english: bool) -> bool {
    double_space::twice(since_last_ms, true, english, false)
}

/// Once the first space's commit landed: [before] the UTF-16 unit before the cursor, negative for none; 'space',
/// 'replace' (the first's space taken back, the text in its place) or 'type' (the text instead of a space).
#[napi(catch_unwind)]
pub fn double_space_second(composing: bool, before: i32) -> String {
    match double_space::second(composing, u16::try_from(before).ok()) {
        DoubleSpace::Space => "space",
        DoubleSpace::Replace => "replace",
        DoubleSpace::Type => "type",
    }
    .into()
}

/// The text of the setting's [choice] (`double_space`); '' for off.
#[napi(catch_unwind)]
pub fn double_space_text(choice: String) -> String {
    double_space::text_of(&choice).unwrap_or_default().into()
}

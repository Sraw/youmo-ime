//! 连按两下空格 for ArkTS: the board crate's `double_space`, as Android's `RustDoubleSpace`.
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use youmo_board::double_space::{self, DoubleSpace};

/// Whether a space tapped [since_last_ms] after the last one (negative: none, or another key between) is a pair's second;
/// [raw_keys] a field whose keys type themselves (HarmonyOS tells of no terminal's; its plain fields are the nearest),
/// [address] a URL's or a mail's field.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn double_space_twice(since_last_ms: i64, english: bool, raw_keys: bool, address: bool) -> bool {
    double_space::twice(since_last_ms, true, english, raw_keys, address)
}

/// Once the first space's commit landed: [before] the UTF-16 unit before the cursor, negative for none; 'space',
/// 'replace' (the first's space taken back, the text in its place) or 'type' (the text instead of a space).
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn double_space_second(composing: bool, before: i32) -> String {
    match double_space::second(composing, u16::try_from(before).ok()) {
        DoubleSpace::Space => "space",
        DoubleSpace::Replace => "replace",
        DoubleSpace::Type => "type",
    }
    .into()
}

/// The text of the setting's [choice] (`double_space`), half-width without [chinese_marks] (英文标点); '' for off.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn double_space_text(choice: String, chinese_marks: bool) -> String {
    double_space::text_of(&choice, chinese_marks).unwrap_or_default().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Typing.ets compares these strings as they are
    #[test]
    fn the_second_spaces_strings_are_typings() {
        assert_eq!(double_space_second(true, i32::from(b' ')), "space");
        assert_eq!(double_space_second(false, i32::from(b' ')), "replace");
        assert_eq!(double_space_second(false, -1), "type");
        assert_eq!(double_space_second(false, 0x4F60), "type");
        assert_eq!(double_space_text("FullStop".into(), true), "。");
        assert_eq!(double_space_text("FullStop".into(), false), ".");
        assert_eq!(double_space_text("Off".into(), true), "");
    }

    #[test]
    fn a_plain_fields_spaces_make_no_pair() {
        assert!(double_space_twice(100, false, false, false));
        assert!(!double_space_twice(100, false, true, false));
        assert!(!double_space_twice(100, false, false, true));
    }
}

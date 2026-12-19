//! Half-typed input in an address's field for ArkTS: the board crate's `pending_input`, as Android's `RustKeyRules`.
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use youmo_board::pending_input;

/// Whether [key] types itself in a URL's or a mail's field (a digit would pick, `_` be ——); the input method's own
/// keys are the caller's to keep.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn types_as_is(key: String) -> bool {
    pending_input::types_as_is(&key, true, |_| false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_and_digits_type_themselves_letters_and_space_do_not() {
        for key in ["_", "?", "=", "-", "1", "#", ":", "&", "/", "@"] {
            assert!(types_as_is(key.into()), "{key}");
        }
        for key in ["a", "Z", " ", ".com", "", "\u{E000}"] {
            assert!(!types_as_is(key.into()), "{key:?}");
        }
    }
}

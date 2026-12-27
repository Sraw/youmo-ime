//! Half-typed input in an address's field for ArkTS: the board crate's `pending_input`, as Android's `RustKeyRules`.
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use youmo_board::pending_input;
use youmo_board::shortcut::{offers_press, press_keys};

/// Whether [key] types itself in a URL's or a mail's field (a digit would pick, `_` be ——), not one [im] types with
/// (`reads_as_key`; none for a keypad's); [semicolon]: 双拼's scheme types on ;.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn types_as_is(key: String, im: String, semicolon: bool, composing: bool, table_keys: String) -> bool {
    let reads = |c: char| pending_input::reads_as_key(c, &im, semicolon, composing, &table_keys);
    pending_input::types_as_is(&key, true, reads)
}

/// Whether an address's field takes a swipe's or a long press's [key] as it is, after the code as typed.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn picked_as_is(key: String) -> bool {
    pending_input::picked_as_is(&key)
}

/// The characters 按键 may be, in the order offered; none on a key of a keyboard with no letter keys to tap. `letters`:
/// [SwipeTab::letters] of its tab.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn press_offered(slot_key: String, letters: bool) -> Vec<String> {
    if offers_press(&slot_key, letters) { press_keys().map(String::from).collect() } else { Vec::new() }
}

/// 按键's character by its command's name (`press_z`), null for any other.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn press_of(name: String) -> Option<String> {
    youmo_board::shortcut::press_of(&name).map(Into::into)
}

/// Whether 按键 taps a key on the keyboard of `form`; else its character is typed as a swipe's is.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn press_taps(form: String) -> bool {
    youmo_board::shortcut::taps(&form)
}

/// The key beside the letters for one of a table's [keys] none of the keyboard is set to press ([pressed]), by the
/// layouts' name; null for none. [written]: the full keyboard is written on.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn table_extra(keys: String, pressed: String, written: bool) -> Option<String> {
    youmo_board::letter_keys::table_extra(&keys, &pressed, written).map(Into::into)
}

/// The scene's `ime` and `composing`.
#[cfg_attr(target_env = "ohos", napi(object))]
pub struct DrawnInput {
    pub ime: String,
    pub composing: bool,
}

/// What the scene of [board] is told of [im] ([drawn](youmo_board::drawn::drawn)).
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn drawn_input(im: String, board: String, semicolon: bool, typed: bool, written: bool) -> DrawnInput {
    let drawn = youmo_board::drawn::drawn(&im, &board, semicolon, typed, written);
    DrawnInput { ime: drawn.ime.into(), composing: drawn.composing }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn as_is(key: &str, im: &str) -> bool {
        types_as_is(key.into(), im.into(), true, true, "/".into())
    }

    #[test]
    fn marks_and_digits_type_themselves_letters_and_space_do_not() {
        for key in ["_", "?", "=", "-", "1", "#", ":", "&", "/", "@"] {
            assert!(as_is(key, ""), "{key}");
        }
        for key in ["a", "Z", " ", ".com", "", "\u{E000}"] {
            assert!(!as_is(key, ""), "{key:?}");
        }
        assert!(!as_is(";", "engine-shuangpin") && as_is(";", "engine-pinyin") && !as_is("/", "engine-wubi"));
    }
}

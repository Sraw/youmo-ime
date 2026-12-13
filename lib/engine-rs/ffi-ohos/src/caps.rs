//! 句首自动大写 in a field: the mode its ArkUI field asks, the board's english_field rule over it.

use youmo_board::auto_caps::{CapsMode, wanted};
use youmo_board::english_field;

/// [mode]: the field's AutoCapitalizationMode; [before]: the text before the cursor.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
pub(crate) fn wanted_at(mode: i32, before: &str) -> bool {
    let asked = match mode {
        1 => Some(CapsMode::Words),
        // ArkUI's AutoCapitalizationMode: its fields' come so (measured on the emulator), where IME Kit's CapitalizeMode
        // has 1 for sentences and 2 for words
        2 => Some(CapsMode::Sentences),
        3 => Some(CapsMode::Characters),
        _ => None,
    };
    english_field::caps_mode(false, asked).is_some_and(|m| wanted(m, before))
}

#[cfg(test)]
mod tests {
    use super::wanted_at;

    #[test]
    fn a_field_asking_no_capitals_starts_its_sentences_with_one() {
        assert!(wanted_at(0, ""));
        assert!(!wanted_at(0, "a"));
        assert!(wanted_at(0, "Hi. "));
        assert!(wanted_at(2, "Hi. "));
        assert!(!wanted_at(2, "hi "));
    }
}

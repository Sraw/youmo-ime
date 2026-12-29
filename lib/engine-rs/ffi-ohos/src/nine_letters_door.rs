//! 九键's 按键字母 page (Android's NineKeyLettersFragment): the `t9_letters` setting as each key's letters, edited,
//! and the letters on no key, by the engine's `NineKeyLetters`.
//! As ffi-ios's door of the same name.

use std::collections::HashMap;
use youmo_board::key_resolver::BesideOne;
use youmo_board::key_slots;
use youmo_engine::pinyin::NineKeyLetters;

/// A phone's letters of 2–9.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn nine_letters_standard() -> Vec<String> {
    NineKeyLetters::standard().phone_keys()
}

/// What 1 shows with nothing typed, with `key_lists` and `scroll_lists` as stored, marks as
/// `punctuation` has them typed; empty: ,.?!.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn nine_one(punctuation: HashMap<String, String>, lists: String, scroll: String) -> Vec<String> {
    key_slots::nine_one(
        &lists,
        punctuation.into_iter().collect(),
        BesideOne { lists: scroll.into(), ..BesideOne::default() },
    )
}

/// `t9_letters` [text] with key [digit]'s (the digit's character code) letters [typed]: a–z, each once, at most five; none typed, a phone's (the
/// field's hint), not a key typing nothing.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn nine_letters_edited(text: String, digit: u32, typed: String) -> String {
    NineKeyLetters::edited(&text, digit, &typed)
}

/// The letters a–z on no key of [text]'s: a pinyin with one cannot be typed.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn nine_letters_missing(text: String) -> String {
    NineKeyLetters::missing(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nine_letters(text: String) -> Vec<String> {
        crate::boards::nine_letters(&text)
    }

    #[test]
    fn one_is_drawn_with_the_first_of_its_long_press() {
        let marks = HashMap::from([(":".to_string(), "：".to_string())]);
        assert_eq!(nine_one(marks, String::new(), String::new()).concat(), "：;~^");
        assert_eq!(nine_one(HashMap::new(), String::new(), String::new()).concat(), ":;~^");
        assert_eq!(nine_one(HashMap::new(), "@2\nt9/1\tset\t*\t@\t~".into(), String::new()).concat(), "@~");
        assert!(nine_one(HashMap::new(), String::new(), "@1\nnine\tt|~".into()).is_empty());
    }

    #[test]
    fn a_phones_letters_are_kept_as_none() {
        assert_eq!(nine_letters(String::new()), ["abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"]);
        assert_eq!(nine_letters("abc,def".into()), nine_letters_standard(), "not eight keys");
        assert_eq!(nine_letters_edited(String::new(), u32::from(b'7'), "PQRS".into()), "");
        assert_eq!(nine_letters_missing(String::new()), "");
    }

    #[test]
    fn a_key_is_edited_as_android_does() {
        let seven = nine_letters_edited(String::new(), u32::from(b'7'), "prs".into());
        assert_eq!(seven, "abc,def,ghi,jkl,mno,prs,tuv,wxyz");
        assert_eq!(nine_letters_missing(seven.clone()), "q");
        // letters alone, lower case, each once, five at most
        let two = nine_letters_edited(seven.clone(), u32::from(b'2'), "A1bAcdefg".into());
        assert_eq!(nine_letters(two.clone())[0], "abcde");
        // none typed: the phone's, not a key typing nothing
        assert_eq!(nine_letters(nine_letters_edited(two.clone(), u32::from(b'2'), "".into()))[0], "abc");
        // a letter may be on two keys
        assert_eq!(nine_letters(nine_letters_edited(two, u32::from(b'3'), "qa".into()))[1], "qa");
        // a key kept empty (Android's own file) reads empty
        assert_eq!(nine_letters("abc,,ghi,jkl,mno,pqrs,tuv,wxyz".into())[1], "");
        assert_eq!(nine_letters_edited(seven.clone(), u32::from(b'1'), "x".into()), seven, "1 has no letters");
    }
}

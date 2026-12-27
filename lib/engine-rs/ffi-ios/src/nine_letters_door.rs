//! 九键's 按键字母 page (Android's NineKeyLettersFragment): the `t9_letters` setting as each key's letters, edited,
//! and the letters on no key, by the engine's `NineKeyLetters`.

use crate::panics::calm;
use youmo_engine::pinyin::NineKeyLetters;

/// The letters of 2–9 as `t9_letters` [text] has them; anything not eight keys as on a phone.
#[uniffi::export]
pub fn nine_letters(text: String) -> Vec<String> {
    calm(Vec::new, || NineKeyLetters::parse(&text).phone_keys())
}

/// A phone's letters of 2–9.
#[uniffi::export]
pub fn nine_letters_standard() -> Vec<String> {
    NineKeyLetters::standard().phone_keys()
}

/// `t9_letters` [text] with key [digit]'s letters [typed]: a–z, each once, at most five; none typed, a phone's (the
/// field's hint), not a key typing nothing.
#[uniffi::export]
pub fn nine_letters_edited(text: String, digit: u8, typed: String) -> String {
    NineKeyLetters::edited(&text, u32::from(digit), &typed)
}

/// The letters a–z on no key of [text]'s: a pinyin with one cannot be typed.
#[uniffi::export]
pub fn nine_letters_missing(text: String) -> String {
    NineKeyLetters::missing(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phones_letters_are_kept_as_none() {
        assert_eq!(nine_letters(String::new()), ["abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"]);
        assert_eq!(nine_letters("abc,def".into()), nine_letters_standard(), "not eight keys");
        assert_eq!(nine_letters_edited(String::new(), b'7', "PQRS".into()), "");
        assert_eq!(nine_letters_missing(String::new()), "");
    }

    #[test]
    fn a_key_is_edited_as_android_does() {
        let seven = nine_letters_edited(String::new(), b'7', "prs".into());
        assert_eq!(seven, "abc,def,ghi,jkl,mno,prs,tuv,wxyz");
        assert_eq!(nine_letters_missing(seven.clone()), "q");
        // letters alone, lower case, each once, five at most
        let two = nine_letters_edited(seven.clone(), b'2', "A1bAcdefg".into());
        assert_eq!(nine_letters(two.clone())[0], "abcde");
        // none typed: the phone's, not a key typing nothing
        assert_eq!(nine_letters(nine_letters_edited(two.clone(), b'2', "".into()))[0], "abc");
        // a letter may be on two keys
        assert_eq!(nine_letters(nine_letters_edited(two, b'3', "qa".into()))[1], "qa");
        // a key kept empty (Android's own file) reads empty
        assert_eq!(nine_letters("abc,,ghi,jkl,mno,pqrs,tuv,wxyz".into())[1], "");
        assert_eq!(nine_letters_edited(seven.clone(), b'1', "x".into()), seven, "1 has no letters");
    }
}

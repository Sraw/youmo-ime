//! The letter keyboards past the full one (`board`'s `letter_board`) for Swift: the 14 and 18 keys, the nine keys of
//! pinyin, 双拼 and English, and the two zhuyin ones. What a key sends is the board's rule; this only converts, as
//! HarmonyOS's `boards` does.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use youmo_board::im_keyboards::{self, ImKeyboard, Layout, spells_words};
use youmo_board::key_resolver::BesideOne;
use youmo_board::key_slots;
use youmo_board::letter_board::{Face, LetterBoard, Now, Sent};
use youmo_board::letter_keys::semicolon_key;
use youmo_board::scheme_page;
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::im;
use youmo_engine::runtime::keyboard::{NINE_DIGITS, NINE_LETTERS};
use youmo_scene::layout::user;

/// The settings' names of the keyboards (`pinyin_keyboard` and the others), as Android's `ImKeyboard`.
const KEYBOARDS: [(&str, ImKeyboard); 6] = [
    ("Keys18", ImKeyboard::Keys18),
    ("Keys14", ImKeyboard::Keys14),
    ("NineKeys", ImKeyboard::NineKeys),
    ("ZhuyinNine", ImKeyboard::ZhuyinNine),
    ("ZhuyinFull", ImKeyboard::ZhuyinFull),
    ("Full", ImKeyboard::Full),
];

/// `T9MultiTap`'s timeouts by the setting `t9_multi_tap`; one not known is Off.
fn multi_tap_ms(setting: &str) -> i64 {
    match setting {
        "Fast" => 400,
        "Medium" => 600,
        "Slow" => 900,
        _ => 0,
    }
}

/// The engine's name of the stored `ShuangpinProfile`, empty for the default.
pub(crate) fn scheme_name(stored: &str) -> &str {
    scheme_page::board_name(stored).unwrap_or("ZIRANMA")
}

pub(crate) fn layout_named(name: &str) -> Option<Layout> {
    Layout::ALL.into_iter().find(|l| format!("{l:?}") == name)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// A key as drawn: its id, send=, label and letters= in one row.
#[derive(uniffi::Record)]
pub struct BoardKey {
    pub id: String,
    pub send: String,
    pub label: String,
    pub letters: String,
}

impl BoardKey {
    fn face(&self) -> Face<'_> {
        Face { id: &self.id, send: &self.send, label: &self.label, letters: &self.letters }
    }
}

/// The typing as a press finds it: the touch's ms, each punctuation key's mark as typed now (read for 1 only), Shift,
/// and whether English's nine keys guess the word ([nine_spells]).
#[derive(uniffi::Record)]
pub struct BoardNow {
    pub time: i64,
    pub composing: bool,
    pub marks: HashMap<String, String>,
    /// [nine_one] as the scene was drawn with it.
    pub nine_one: Vec<String>,
    pub upper: bool,
    pub spells: bool,
}

/// A press: [key] through the engine, [plain] what it types where there is none; or [text] past the engine in place of
/// [replacing] before the cursor. [started]: it typed a letter that uses Shift-once up.
#[derive(uniffi::Record, Debug, Default, PartialEq, Eq)]
pub struct BoardSent {
    pub key: String,
    pub plain: String,
    pub text: String,
    pub replacing: String,
    pub started: bool,
}

/// One letter keyboard in use.
#[derive(uniffi::Object)]
pub struct LetterKeys(Mutex<LetterBoard>);

impl LetterKeys {
    /// None for a keyboard whose keys type themselves. [drawn]: the user's layout's text, whose groups a grouped one goes
    /// by.
    pub(crate) fn of(kind: Layout, scheme: &str, multi_tap: &str, drawn: Option<&str>) -> Option<Arc<Self>> {
        let drawn = drawn.and_then(user::read).and_then(|l| user::held(&l));
        let drawn = drawn.as_ref().map(|(layout, fragments)| (layout, fragments));
        let semicolon = semicolon_key(im::SHUANGPIN, scheme);
        let (board, _) = LetterBoard::new(kind, semicolon, multi_tap_ms(multi_tap), drawn)?;
        Some(Arc::new(LetterKeys(Mutex::new(board))))
    }

    /// [f] of the board, or [none], the next press a key of its own, where it panicked.
    fn calm<T>(&self, none: T, f: impl FnOnce(&mut LetterBoard) -> T) -> T {
        crate::panics::calm(
            || {
                lock(&self.0).reset();
                none
            },
            || f(&mut lock(&self.0)),
        )
    }

    fn sent(board: &LetterBoard, sent: Option<Sent>, letters: &str) -> Option<BoardSent> {
        let started = board.started();
        Some(match sent? {
            Sent::Commit { text, replacing } => BoardSent { text, replacing, started, ..BoardSent::default() },
            Sent::Key(c) => BoardSent { key: c.into(), plain: plain(c, letters), started, ..BoardSent::default() },
        })
    }
}

#[uniffi::export]
impl LetterKeys {
    /// The user's layout's own groups of the letters, for [Keyboard::set_own_keys]; empty where they are the app's.
    pub fn own_groups(&self) -> Vec<String> {
        self.calm(Vec::new(), |board| board.own().unwrap_or_default().to_vec())
    }

    /// The marks the table typed reads ([TableBoard]'s keys).
    pub fn set_table_keys(&self, keys: String) {
        self.calm((), |board| board.set_table_keys(&keys));
    }

    /// Nil: not a key of these, the keyboard's own to act on. [x], [y]: where on the key, 0 to 1.
    pub fn press(&self, key: BoardKey, x: f64, y: f64, now: BoardNow) -> Option<BoardSent> {
        let marks: Vec<(String, String)> = now.marks.into_iter().collect();
        let told = Now {
            time: now.time,
            composing: now.composing,
            marks: &marks,
            nine_one: &now.nine_one,
            upper: now.upper,
            spells: now.spells,
        };
        // a user's nine key may be labelled "2 ABC": its letters are what it types
        let letters = if key.letters.is_empty() { &key.label } else { &key.letters };
        let mut sent = self.calm(None, |board| {
            let pressed = board.press(key.face(), Some((x as f32, y as f32)), told);
            Self::sent(board, pressed, letters)
        })?;
        // without an engine a nine key is its digit, never lost
        if sent.plain.is_empty()
            && !sent.key.is_empty()
            && key.send.len() == 1
            && key.send.as_bytes()[0].is_ascii_digit()
        {
            sent.plain = key.send;
        }
        Some(sent)
    }

    /// A long press's or a swipe's one character; nil: as any keyboard's.
    pub fn picked(&self, text: String, spells: bool) -> Option<BoardSent> {
        let mut chars = text.chars();
        let c = chars.next().filter(|_| chars.next().is_none())?;
        self.calm(None, |board| {
            let picked = board.picked(c, Now { spells, ..Now::default() });
            Self::sent(board, picked, "")
        })
    }

    /// 连按's letter the digit would type now, for its bubble.
    pub fn peek(&self, send: String, time: i64) -> Option<String> {
        self.calm(None, |board| board.peek(&send, time))
    }

    /// Each key's character for the taps between neighbours ([LetterBoard::typing_mark]), empty for one that types no
    /// letter.
    pub fn typing_chars(&self, keys: Vec<BoardKey>) -> Vec<String> {
        let none = vec![String::new(); keys.len()];
        self.calm(none, |board| keys.iter().map(|k| board.typing_mark(k.face())).collect())
    }

    /// The next press is a key of its own: something else was written, the cursor moved.
    pub fn reset(&self) {
        self.calm((), LetterBoard::reset);
    }
}

/// English's nine keys' code as its first letter, so that no key is lost where the engine or the field fails; pinyin's
/// and zhuyin's spell nothing alone.
fn plain(c: char, letters: &str) -> String {
    let code = c as i32;
    if (NINE_DIGITS.0..NINE_DIGITS.1).contains(&code) {
        let upper = code - NINE_DIGITS.0 >= 10;
        let first = letters.chars().next().map(|l| if upper { l.to_ascii_uppercase() } else { l.to_ascii_lowercase() });
        return first.map(String::from).unwrap_or_default();
    }
    if (NINE_LETTERS.0..NINE_LETTERS.1).contains(&code) {
        let n = (code - NINE_LETTERS.0) as u8;
        return char::from(if n < 26 { b'a' + n } else { b'A' + n - 26 }).into();
    }
    if c.is_ascii() { c.into() } else { String::new() }
}

/// The keys of the built-in keyboard [kind] (`Layout`'s name), where no user's layout is chosen; nil for one whose keys
/// type themselves. [scheme]: the stored `ShuangpinProfile`; [multi_tap]: `t9_multi_tap`; [nine_letters]: `t9_letters`,
/// the nine keys' letters.
#[uniffi::export]
pub fn letter_keys(kind: String, scheme: String, multi_tap: String, nine_letters: String) -> Option<Arc<LetterKeys>> {
    crate::panics::calm(
        || None,
        || {
            let keys = LetterKeys::of(layout_named(&kind)?, scheme_name(&scheme), &multi_tap, None)?;
            lock(&keys.0).set_nine_letters(&NineKeyLetters::parse(&nine_letters));
            Some(keys)
        },
    )
}

/// The keyboards [im] may be typed on, by the settings' names, for 选键盘. [scheme]: the stored `ShuangpinProfile`.
#[uniffi::export]
pub fn board_choices(im: String, scheme: String) -> Vec<String> {
    crate::panics::calm(Vec::new, || {
        let name = |k: &ImKeyboard| KEYBOARDS.iter().find(|(_, of)| of == k).map(|(n, _)| n.to_string());
        im_keyboards::choices(&im, scheme_name(&scheme)).iter().filter_map(name).collect()
    })
}

/// Whether English's nine keys guess the word: [english_typing] `t9_english_typing`, [suggests] the engine's
/// `EnglishSuggest`, and the field.
#[uniffi::export]
pub fn nine_spells(english_typing: String, suggests: bool, password: bool, address: bool) -> bool {
    crate::panics::calm(|| false, || spells_words(english_typing != "MultiTap", suggests, password || address))
}

/// What the nine keys' 1 shows and types with nothing typed, the env's marks' `nineOne`, with the user's `key_lists`
/// ([lists]) and `scroll_lists` ([scroll]); [field]: `url`, `email` or another. Empty: ，。？！.
#[uniffi::export]
pub fn nine_one(
    punctuation: HashMap<String, String>,
    lists: String,
    scroll: String,
    english: bool,
    field: String,
) -> Vec<String> {
    crate::panics::calm(Vec::new, || {
        let beside = BesideOne { lists: scroll.into(), english, field: Some(field) };
        key_slots::nine_one(&lists, punctuation.into_iter().collect(), beside)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(send: &str, label: &str, letters: &str) -> BoardKey {
        BoardKey { id: String::new(), send: send.into(), label: label.into(), letters: letters.into() }
    }

    fn now(time: i64, spells: bool) -> BoardNow {
        BoardNow { time, composing: false, marks: HashMap::new(), nine_one: Vec::new(), upper: false, spells }
    }

    // @Uat("T9-99")
    #[test]
    fn english_nine_keys_cycle_their_letters_where_they_do_not_guess() {
        let keys = letter_keys("EnglishNine".into(), String::new(), "Off".into(), String::new()).unwrap();
        let first = keys.press(key("4", "GHI", "ghi"), 0.5, 0.5, now(0, false)).unwrap();
        assert_eq!((first.text.as_str(), first.replacing.as_str(), first.started), ("g", "", true));
        // English's own 0.6 s where the setting is off
        let again = keys.press(key("4", "GHI", "ghi"), 0.5, 0.5, now(300, false)).unwrap();
        assert_eq!((again.text.as_str(), again.replacing.as_str()), ("h", "g"));
        let later = keys.press(key("4", "GHI", "ghi"), 0.5, 0.5, now(2000, false)).unwrap();
        assert_eq!(later.replacing, "");
        let spelt = keys.press(key("4", "GHI", "ghi"), 0.5, 0.5, now(3000, true)).unwrap();
        assert!(!spelt.key.is_empty());
        assert_eq!(spelt.plain, "g");
        let labelled = keys.press(key("4", "4 GHI", "ghi"), 0.5, 0.5, now(5000, true)).unwrap();
        assert_eq!(labelled.plain, "g");
    }

    #[test]
    fn the_nine_keys_cycle_the_users_letters() {
        let mine = "abcd,ef,ghi,jkl,mno,pqrs,tuv,wxyz".to_string();
        let keys = letter_keys("EnglishNine".into(), String::new(), "Off".into(), mine).unwrap();
        let first = keys.press(key("2", "ABC", "abc"), 0.5, 0.5, now(0, false)).unwrap();
        let rest: Vec<String> = [100, 200, 300]
            .iter()
            .map(|t| keys.press(key("2", "ABC", "abc"), 0.5, 0.5, now(*t, false)).unwrap().text)
            .collect();
        assert_eq!((first.text.as_str(), rest), ("a", vec!["b".to_string(), "c".into(), "d".into()]));
    }

    #[test]
    fn grouped_and_zhuyin_keys_send_their_codes_and_the_full_one_has_none() {
        let k14 = letter_keys("Pinyin14".into(), String::new(), "Off".into(), String::new()).unwrap();
        let qw = k14.press(key("", "QW", "qw"), 0.5, 0.5, now(0, false)).unwrap();
        assert!(!qw.key.is_empty() && qw.plain.is_empty() && qw.text.is_empty());
        let chars = k14.typing_chars(vec![key("", "QW", "qw"), key("sym:space", "", "")]);
        assert!(!chars[0].is_empty() && chars[1].is_empty());
        let zhuyin = letter_keys("ZhuyinFull".into(), String::new(), "Off".into(), String::new()).unwrap();
        assert!(zhuyin.press(key("action:zhuyin", "ㄅ", ""), 0.5, 0.5, now(0, false)).is_some());
        assert!(zhuyin.press(key("sym:space", "", ""), 0.5, 0.5, now(0, false)).is_none());
        assert!(letter_keys("Text".into(), String::new(), "Off".into(), String::new()).is_none());
        assert!(letter_keys("??".into(), String::new(), "Off".into(), String::new()).is_none());
    }

    #[test]
    fn pinyin_nine_keys_cycle_only_where_the_setting_says() {
        let off = letter_keys("PinyinNine".into(), String::new(), "Off".into(), String::new()).unwrap();
        let a = off.press(key("2", "ABC", "abc"), 0.5, 0.5, now(0, false)).unwrap();
        let b = off.press(key("2", "ABC", "abc"), 0.5, 0.5, now(100, false)).unwrap();
        assert_eq!(a, b);
        let fast = letter_keys("PinyinNine".into(), String::new(), "Fast".into(), String::new()).unwrap();
        let a = fast.press(key("2", "ABC", "abc"), 0.5, 0.5, now(0, false)).unwrap();
        let b = fast.press(key("2", "ABC", "abc"), 0.5, 0.5, now(100, false)).unwrap();
        assert_ne!(a, b);
        let six = off.press(key("6", "MNO", "mno"), 0.5, 0.5, now(5000, false)).unwrap();
        assert_eq!(six.plain, "6", "without an engine its digit, never its code");
        assert!(!six.key.is_empty() && six.key != "6");
    }

    #[test]
    fn the_keyboards_offered_follow_the_input_method_and_scheme() {
        assert_eq!(board_choices(im::PINYIN.into(), String::new()).len(), 6);
        assert!(board_choices(im::ENGLISH.into(), String::new()).contains(&"NineKeys".to_string()));
        assert!(!board_choices(im::SHUANGPIN.into(), "MS".into()).contains(&"Keys14".to_string()));
        assert!(nine_spells("Predictive".into(), true, false, false));
        assert!(!nine_spells("MultiTap".into(), true, false, false));
        assert!(!nine_spells("Predictive".into(), true, true, false));
    }
}

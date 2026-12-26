//! The letter keyboards past the full one (`board`'s `letter_board`) as HarmonyOS asks for them: which is shown, and what
//! a key of it sends. Plain Rust, so the host's tests run it ([boards_door](crate::boards_door) exports it).
use youmo_board::code_row;
use youmo_board::im_keyboards::{self, Chosen, ImKeyboard, Layout, Shown};
use youmo_board::letter_board::{Face, LetterBoard, Now, Sent};
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::im;
use youmo_engine::runtime::keyboard::{NINE_DIGITS, NINE_LETTERS};
use youmo_scene::layout::user;

const KEYBOARDS: [(&str, ImKeyboard); 6] = [
    ("Keys18", ImKeyboard::Keys18),
    ("Keys14", ImKeyboard::Keys14),
    ("NineKeys", ImKeyboard::NineKeys),
    ("ZhuyinNine", ImKeyboard::ZhuyinNine),
    ("ZhuyinFull", ImKeyboard::ZhuyinFull),
    ("Full", ImKeyboard::Full),
];

/// As the settings store it; one not known is the full keyboard.
fn keyboard(name: &str) -> ImKeyboard {
    KEYBOARDS.iter().find(|(n, _)| *n == name).map_or(ImKeyboard::Full, |(_, k)| *k)
}

pub fn name(keyboard: ImKeyboard) -> String {
    KEYBOARDS.iter().find(|(_, k)| *k == keyboard).map_or("Full", |(n, _)| n).into()
}

/// Each slot a layout is chosen for as Layouts.ets names it, and as im_keyboards does.
pub const SLOTS: [(&str, &str); 8] = [
    ("pinyin", im::PINYIN),
    ("shuangpin", im::SHUANGPIN),
    ("english", im::ENGLISH),
    (im::WUBI, im::WUBI),
    (im::CANGJIE, im::CANGJIE),
    (im::ZIRANMA, im::ZIRANMA),
    (im::ERBI, im::ERBI),
    (im::WUBI_PINYIN, im::WUBI_PINYIN),
];

/// The boards' name of a 双拼 scheme as the app's settings call it.
pub fn scheme_in_app(scheme: &str) -> &str {
    youmo_board::scheme_page::board_name(scheme).unwrap_or(scheme)
}

/// The keyboard shown for [im] (`Layout`'s name), of pinyin's, 双拼's and English's keyboards [chosen], and [im]'s own
/// where it is a table.
pub fn shown(im: &str, chosen: [&str; 4], scheme: &str, password: bool) -> String {
    let [pinyin, shuangpin, english, table] = chosen.map(keyboard);
    let chosen = Chosen { pinyin, shuangpin, english, table, ..Chosen::default() };
    let Shown { layout, .. } = im_keyboards::shown(im, &chosen, scheme_in_app(scheme), password);
    format!("{layout:?}")
}

/// The keyboard [letters] ([shown]'s) gives way to while 快速输入 is open; itself where its keys type the keywords.
pub fn in_quick_input(letters: &str) -> String {
    format!("{:?}", layout_named(letters).in_quick_input())
}

/// The layout id [shown]'s board is drawn with (`board_styles`' boards).
pub fn board_id(shown: &str) -> &'static str {
    layout_named(shown).board()
}

#[cfg(target_env = "ohos")]
#[napi_derive_ohos::napi(js_name = "boardId", catch_unwind)]
pub fn board_id_napi(shown: String) -> String {
    board_id(&shown).into()
}

fn layout_named(shown: &str) -> Layout {
    Layout::ALL.into_iter().find(|l| format!("{l:?}") == shown).unwrap_or(Layout::Text)
}

/// The code row's dp in the keyboard (编码行 嵌在键盘里) over the keyboard [shown] (its `Layout`'s name, as [shown]'s).
pub fn code_strip_dp(shown: &str) -> i32 {
    code_row::keyboard_dp(layout_named(shown), false)
}

/// The strip's dp over the app where the syllables are beside the code over [shown], 0 where they are not.
pub fn syllable_strip_dp(shown: &str) -> i32 {
    let layout = layout_named(shown);
    if code_row::holds_syllables(layout) { code_row::strip_dp(layout) } else { 0 }
}

/// The keyboards [im] may choose from, as the settings store them.
pub fn choices(im: &str, scheme: &str) -> Vec<String> {
    let name = |k: &ImKeyboard| KEYBOARDS.iter().find(|(_, of)| of == k).map(|(n, _)| n.to_string());
    im_keyboards::choices(im, scheme_in_app(scheme)).iter().filter_map(name).collect()
}

/// The keyboard stored for 双拼 once [scheme] no longer offers the one chosen; none while it does.
pub fn fallback(chosen: &str, scheme: &str) -> Option<String> {
    im_keyboards::fallback(im::SHUANGPIN, keyboard(chosen), scheme_in_app(scheme), None).map(name)
}

/// The board of [kind] ([shown]'s), the user's layout [drawn] for it, [nine] `t9_letters` for the nine keys; none for
/// one whose keys type themselves.
pub fn board(kind: &str, scheme: &str, multi_tap_ms: i64, drawn: Option<&str>, nine: &str) -> Option<LetterBoard> {
    let kind = Layout::ALL.into_iter().find(|l| format!("{l:?}") == kind)?;
    let drawn = drawn.and_then(user::read).and_then(|l| user::held(&l));
    let drawn = drawn.as_ref().map(|(layout, fragments)| (layout, fragments));
    let (mut board, _) = LetterBoard::new(kind, scheme == "MS", multi_tap_ms, drawn)?;
    board.set_nine_letters(&NineKeyLetters::parse(nine));
    Some(board)
}

/// The letters of 2–9 as `t9_letters` [text] has them; anything not eight keys as on a phone.
pub fn nine_letters(text: &str) -> Vec<String> {
    let letters = NineKeyLetters::parse(text);
    (b'2'..=b'9').map(|d| String::from_utf16_lossy(letters.letters(u16::from(d)))).collect()
}

/// A press as ArkTS writes it: `key` through the engine, `plain` what it types where that fails; or `text` past it.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoardSent {
    pub key: String,
    pub plain: String,
    pub text: String,
    pub replacing: String,
    /// It typed a letter that uses Shift-once up.
    pub started: bool,
}

pub fn sent(board: &LetterBoard, sent: Option<Sent>, letters: &str) -> Option<BoardSent> {
    let started = board.started();
    Some(match sent? {
        Sent::Commit { text, replacing } => BoardSent { text, replacing, started, ..BoardSent::default() },
        Sent::Key(c) => BoardSent { key: c.into(), plain: plain(c, letters), started, ..BoardSent::default() },
    })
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

/// [LetterBoard::press] of a tap at [at] on the key, [marks] only read for 1.
pub fn press(board: &mut LetterBoard, key: Face, at: (f64, f64), now: Now) -> Option<BoardSent> {
    let pressed = board.press(key, Some((at.0 as f32, at.1 as f32)), now);
    // a user's nine key may be labelled "2 ABC": its letters are what it types
    sent(board, pressed, if key.letters.is_empty() { key.label } else { key.letters })
}

pub fn picked(board: &mut LetterBoard, text: &str, now: Now) -> Option<BoardSent> {
    let mut chars = text.chars();
    let c = chars.next().filter(|_| chars.next().is_none())?;
    let picked = board.picked(c, now);
    sent(board, picked, "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_input_method_shows_the_keyboard_chosen() {
        let of = |im: &str, chosen, scheme: &str| shown(&format!("engine-{im}"), chosen, scheme, false);
        assert_eq!(of("pinyin", ["Keys14", "Keys18", "NineKeys", ""], "Ziranma"), "Pinyin14");
        assert_eq!(of("shuangpin", ["Keys14", "Keys18", "NineKeys", ""], "Ziranma"), "Shuangpin18");
        assert_eq!(shown("keyboard-us", ["Keys14", "Keys18", "NineKeys", ""], "Ziranma", false), "EnglishNine");
        assert_eq!(shown("keyboard-us", ["", "", "NineKeys", ""], "Ziranma", true), "Text");
        assert_eq!(of("pinyin", ["ZhuyinFull", "", "", ""], "Ziranma"), "ZhuyinFull");
        assert_eq!(of("wubi", ["Keys14", "", "", ""], "Ziranma"), "Text", "never chosen for");
        assert_eq!(
            ["Keys18", "Keys14", "NineKeys", "Custom"].map(|k| of("erbi", ["", "", "", k], "Ziranma")),
            ["Table18", "Table14", "TableNine", "Text"]
        );
        assert_eq!(choices("engine-cangjie", "").len(), 4);
        // 微软 has no 14 keys, 乱序17 its own
        assert_ne!(of("shuangpin", ["", "Keys14", "", ""], "MS"), "Shuangpin14");
        assert_eq!(of("shuangpin", ["", "Keys14", "", ""], "Luan17"), "Shuangpin17");
        assert_eq!(of("pinyin", ["??", "", "", ""], "Ziranma"), "Text");
        assert!(!choices("engine-shuangpin", "MS").contains(&"Keys14".to_string()));
        assert_eq!(choices("engine-pinyin", "Ziranma").len(), 6);
        assert_eq!(fallback("Keys14", "MS").as_deref(), Some("Keys18"));
        assert!(
            [("Keys14", "Xiaohe"), ("Keys14", "Luan17"), ("NineKeys", "MS")]
                .iter()
                .all(|(k, s)| fallback(k, s).is_none())
        );
    }

    // @Uat("T9-100")
    #[test]
    fn a_key_with_no_engine_is_lost_only_where_it_spells_nothing() {
        let mut english = board("EnglishNine", "Ziranma", 0, None, "").unwrap();
        let now = Now { spells: true, upper: true, ..Now::default() };
        let four = Face { send: "4", label: "GHI", ..Face::default() };
        let s = press(&mut english, four, (0.5, 0.5), now).unwrap();
        assert_eq!((s.plain.as_str(), s.started), ("G", true));
        assert_eq!(picked(&mut english, "b", now).unwrap().plain, "b");
        let s = press(&mut english, four, (0.5, 0.5), Now { upper: false, ..now }).unwrap();
        assert_eq!(s.plain, "g");
        // a user's key labelled with its digit types its letters, not the label's first character
        let labelled = Face { send: "4", label: "4 GHI", letters: "ghi", ..Face::default() };
        assert_eq!(press(&mut english, labelled, (0.5, 0.5), Now { upper: false, ..now }).unwrap().plain, "g");
        let mut nine = board("PinyinNine", "Ziranma", 0, None, "").unwrap();
        assert_eq!(press(&mut nine, four, (0.5, 0.5), now).unwrap().plain, "");
        assert!(board("Text", "Ziranma", 0, None, "").is_none());
    }

    #[test]
    fn the_nine_keys_type_and_show_the_users_letters() {
        let mine = "abc,def,xyz,jkl,mno,pqrs,tuv,wxyz";
        let mut english = board("EnglishNine", "Ziranma", 0, None, mine).unwrap();
        let four = Face { send: "4", ..Face::default() };
        assert_eq!(press(&mut english, four, (0.5, 0.5), Now::default()).unwrap().text, "x");
        assert_eq!(nine_letters(mine)[2], "xyz");
        assert_eq!(nine_letters("a,b")[2], "ghi");
        assert_eq!(nine_letters("").len(), 8);
    }
}

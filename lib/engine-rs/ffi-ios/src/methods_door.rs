//! The user's input methods for Swift, and what each one's keyboard is: the typist's and the board's rules, converted.

use crate::boards_door::{layout_named, scheme_name};
use crate::panics::calm;
use crate::{KeyReply, Keyboard, TypingError, failed};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use youmo_board::auto_caps::{AutoCaps, Caps, CapsMode};
use youmo_board::code_row;
use youmo_board::english_field;
use youmo_board::im_keyboards::{self, Chosen, Layout};
use youmo_board::letter_board::marked;
use youmo_board::letter_keys::{self, semicolon_key};
use youmo_board::pending_input;
use youmo_board::shortcut::KeyCommand;
use youmo_engine::runtime::im;
use youmo_typist::methods::Named;
use youmo_typist::touch::{KeyBox, Tap};
use youmo_typist::{methods, typist};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// The user's list and the one typed with ([methods::InputMethods]): outlives the engines.
#[derive(uniffi::Object, Default)]
pub struct InputMethods {
    inner: Mutex<methods::InputMethods>,
}

#[uniffi::export]
impl InputMethods {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    pub fn current(&self) -> String {
        lock(&self.inner).current()
    }

    pub fn enabled(&self) -> Vec<String> {
        lock(&self.inner).enabled().to_vec()
    }

    pub fn set_listed(&self, list: Vec<String>) {
        calm(
            || {},
            || {
                lock(&self.inner).set_listed(list);
            },
        )
    }

    pub fn set_available(&self, available: Vec<String>) {
        calm(
            || {},
            || {
                lock(&self.inner).set_available(available);
            },
        )
    }

    /// False with no other to go to.
    pub fn switch_next(&self) -> bool {
        calm(|| false, || lock(&self.inner).switch_next())
    }

    pub fn choose(&self, name: String) {
        calm(
            || {},
            || {
                lock(&self.inner).choose(&name);
            },
        )
    }

    /// 🌐 at `now_ms`, `quick` the setting: after a pause back to the one used before. False with no other to go to.
    pub fn switch_quick(&self, now_ms: i64, quick: bool) -> bool {
        calm(|| false, || lock(&self.inner).switch_quick(now_ms, quick))
    }

    /// 中英切换; false with nothing to go to.
    pub fn switch_language(&self) -> bool {
        calm(|| false, || lock(&self.inner).switch_language())
    }

    /// 长按空格's 在当前输入法和第一个输入法之间切换; false with no other to go to.
    pub fn switch_first(&self) -> bool {
        calm(|| false, || lock(&self.inner).switch_first())
    }

    /// The command `name`'s switch to an input method: whether it is in the user's list; nil for another command.
    pub fn switch_named(&self, name: String) -> Option<bool> {
        let im = KeyCommand::of_key(&name)?.method()?;
        calm(|| None, || Some(lock(&self.inner).switch_named(im) != Named::NotAdded))
    }

    /// Where 🌐 would go now, for 选输入法's finger.
    pub fn quick_target(&self, now_ms: i64, quick: bool) -> Option<String> {
        calm(|| None, || lock(&self.inner).quick_target(now_ms, quick))
    }

    /// The one in use before the current, to keep across restarts.
    pub fn previous(&self) -> Option<String> {
        calm(|| None, || lock(&self.inner).previous())
    }

    pub fn restore_previous(&self, previous: Option<String>) {
        calm(
            || {},
            || {
                lock(&self.inner).restore_previous(previous);
            },
        )
    }
}

/// What a table's keyboard shows ([youmo_typist::table_board::TableBoard]), by letter.
#[derive(uniffi::Record)]
pub struct TableBoard {
    pub labels: HashMap<String, String>,
    pub roots: HashMap<String, String>,
    pub keys: String,
    pub look_up_key: bool,
    pub looking_up: bool,
}

/// A key as drawn, in points: what it sends, and its box.
#[derive(uniffi::Record)]
pub struct DrawnKey {
    pub send: String,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// The finger that pressed the [hit]th of the board's [keys] at [x], [y]; [nine]: they are the nine keys, whose digits
/// are read by place, not the letters; [coded]: each key's send is its letter keyboard's typing character
/// (`LetterKeys::typing_chars`), empty for one that types none.
#[derive(uniffi::Record)]
pub struct KeyTouch {
    pub keys: Vec<DrawnKey>,
    pub hit: u32,
    pub x: f32,
    pub y: f32,
    pub nine: bool,
    pub coded: bool,
}

impl KeyTouch {
    /// Android's typingKeys and which of them was hit; None for another key.
    fn typing(&self) -> Option<(Vec<KeyBox>, usize)> {
        let mut hit = None;
        let mut boxes = Vec::new();
        for (i, k) in self.keys.iter().enumerate() {
            let [(char, stacked)] = marked(&k.send)[..] else { continue };
            // `;` is drawn only where the input method types with it
            let types = if self.coded {
                true
            } else if self.nine {
                ('2'..='9').contains(&char)
            } else {
                char.is_ascii_lowercase() || char == ';'
            };
            if types {
                if i == self.hit as usize {
                    hit = Some(boxes.len());
                }
                boxes.push(KeyBox { char, left: k.left, top: k.top, right: k.right, bottom: k.bottom, stacked });
            }
        }
        Some((boxes, hit?))
    }
}

#[uniffi::export]
impl Keyboard {
    /// Those the text pack has the data for ([typist::Typist::methods]).
    pub fn methods(&self) -> Vec<String> {
        self.typist().methods()
    }

    pub fn method(&self) -> String {
        self.typist().method().to_string()
    }

    /// [typist::Typist::set_method]: the reply is what was typed, to go in; nil where it was the input method already.
    pub fn set_method(&self, name: String, learning: bool) -> Result<Option<KeyReply>, TypingError> {
        self.typist().set_method(&name, learning).map(|r| r.map(Into::into)).map_err(failed)
    }

    /// [typist::Typist::set_options]: all that are set each time, by the schema's keys.
    pub fn set_options(&self, level: String, options: HashMap<String, String>) -> Result<(), TypingError> {
        let options: Vec<_> = options.into_iter().collect();
        self.typist().set_options(&level, &options).map_err(failed)
    }

    /// [typist::Typist::set_own_keys]: what the codes of a user's layout's keys are read by.
    pub fn set_own_keys(&self, groups: Vec<String>) -> Result<(), TypingError> {
        self.typist().set_own_keys(Some(groups)).map_err(failed)
    }

    pub fn set_word_hints(&self, on: bool) {
        calm(
            || {},
            || {
                self.typist().set_word_hints(on);
            },
        )
    }

    /// [typist::Typist::set_corrects].
    pub fn set_corrects(&self, on: bool) {
        calm(|| {}, || self.typist().set_corrects(on))
    }

    /// Nil for an input method that is no table. [compact]: 紧凑 height; [shown]: the keyboard shown,
    /// [own]: of a layout's own groups.
    pub fn table_board(&self, compact: bool, shown: String, own: bool) -> Result<Option<TableBoard>, TypingError> {
        let by_letter = |v: Vec<(char, String)>| v.into_iter().map(|(c, t)| (c.to_string(), t)).collect();
        let board = self.typist().table_board(compact, &shown, own).map_err(failed)?;
        Ok(board.map(|b| TableBoard {
            labels: by_letter(b.labels),
            roots: by_letter(b.roots),
            keys: b.keys,
            look_up_key: b.look_up_key,
            looking_up: b.looking_up,
        }))
    }

    /// [Keyboard::key] with where the finger was.
    pub fn key_at(&self, key: String, touch: KeyTouch, learning: bool) -> Result<KeyReply, TypingError> {
        let k = typist::Key::named(&key).ok_or_else(|| failed("no such key".to_string()))?;
        let mut t = self.typist();
        let reply = match touch.typing() {
            Some((keys, hit)) => t.key_at(k, Tap { keys: &keys, hit, x: touch.x, y: touch.y }, learning),
            None => t.key(k, learning),
        };
        reply.map(Into::into).map_err(failed)
    }

    /// [typist::Typist::field].
    pub fn field(
        &self,
        before: String,
        after: Option<String>,
        selected: bool,
        started: bool,
        learning: bool,
    ) -> Result<(), TypingError> {
        self.typist().field(&before, after.as_deref(), selected, started, learning).map_err(failed)
    }

    /// The cursor moved, and [Keyboard::field] tells at once where to ([typist::Typist::moved]).
    pub fn moved(&self) -> Result<KeyReply, TypingError> {
        self.typist().moved().map(Into::into).map_err(failed)
    }

    /// [typist::Typist::unseen_field].
    pub fn unseen_field(&self, before: String, learning: bool) -> Result<(), TypingError> {
        self.typist().unseen_field(&before, learning).map_err(failed)
    }
}

/// 笔画's screen key by its layout's name, as a key; nil for none.
#[uniffi::export]
pub fn stroke_key(name: String) -> Option<String> {
    calm(|| None, || typist::stroke_key(&name).map(String::from))
}

#[uniffi::export]
pub fn is_table(im: String) -> bool {
    calm(|| false, || im::is_table(&im))
}

/// Whether the input method reads a glide, asked before the engine is open.
#[uniffi::export]
pub fn method_glides(im: String) -> bool {
    calm(|| false, || im::glides(&im))
}

/// Whether strokes drawn keep some of what it offers (笔画筛选).
#[uniffi::export]
pub fn method_filters(im: String) -> bool {
    calm(|| false, || im::filters_by_strokes(&im))
}

/// The letters' board of an input method, and what its scene asks.
#[derive(uniffi::Record, Debug, PartialEq, Eq)]
pub struct Letters {
    /// `Text`, `Nine` (pinyin's nine keys), `Luan17`, `Stroke`, or another letter keyboard by `Layout`'s name.
    pub board: String,
    /// The scene's `ime`.
    pub ime: String,
    /// 微软 双拼's `;`.
    pub semicolon: bool,
    /// What is typed changes the keys: 分词, 确定 or the nine keys' 1.
    pub composing: bool,
    /// The syllables are beside the code (`code_row::holds_syllables`), not in a column of the keys.
    pub row_syllables: bool,
}

/// [scheme]: `ShuangpinProfile`'s value, empty for the default; [shown]: the keyboard chosen for [im]
/// (`ChosenLayouts::letters`), the full one where it names none; [composing]: something is typed.
#[uniffi::export]
pub fn letters(im: String, scheme: String, shown: String, composing: bool) -> Letters {
    calm(
        || Letters { board: "Text".into(), ime: "pinyin".into(), semicolon: false, composing, row_syllables: false },
        || {
            let scheme = scheme_name(&scheme);
            let layout = layout_named(&shown)
                .unwrap_or_else(|| im_keyboards::shown(&im, &Chosen::default(), scheme, false).layout);
            let board = match layout {
                Layout::PinyinNine => "Nine".to_string(),
                Layout::Shuangpin17 => "Luan17".to_string(),
                Layout::Stroke => "Stroke".to_string(),
                Layout::Text => "Text".to_string(),
                other => format!("{other:?}"),
            };
            let semicolon = semicolon_key(&im, scheme);
            let drawn = youmo_board::drawn::drawn(&im, &board, semicolon, composing, false);
            Letters {
                board,
                ime: drawn.ime.into(),
                semicolon,
                composing: drawn.composing,
                row_syllables: code_row::holds_syllables(layout),
            }
        },
    )
}

/// The keyboard [letters] (`ChosenLayouts.letters`') gives way to while 快速输入 is open; itself where its keys type the
/// keywords.
#[uniffi::export]
pub fn quick_input_letters(letters: String) -> String {
    calm(|| letters.clone(), || layout_named(&letters).map_or(letters.clone(), |l| format!("{:?}", l.in_quick_input())))
}

/// Whether [key] goes into a URL's or an email's field as it is (`pending_input::types_as_is`: a digit would pick, `_`
/// be ——), not one [im] types with (`reads_as_key`).
#[uniffi::export]
pub fn types_as_is(key: String, im: String, scheme: String, composing: bool, table_keys: String) -> bool {
    let semicolon = semicolon_key(&im, scheme_name(&scheme));
    let reads = |c: char| pending_input::reads_as_key(c, &im, semicolon, composing, &table_keys);
    calm(|| false, || pending_input::types_as_is(&key, true, reads))
}

/// Whether an address's field takes a swipe's or a long press's [key] as it is, after the code as typed.
#[uniffi::export]
pub fn picked_as_is(key: String) -> bool {
    calm(|| false, || pending_input::picked_as_is(&key))
}

/// The key beside the letters for one of a table's [keys] none of the keyboard is set to press ([pressed]), by the
/// layouts' name; nil for none. The iPhone's keys are never written on.
#[uniffi::export]
pub fn table_extra(keys: String, pressed: String) -> Option<String> {
    calm(|| None, || letter_keys::table_extra(&keys, &pressed, false).map(Into::into))
}

/// The field's `autocapitalizationType`.
#[derive(uniffi::Enum, Clone, Copy, PartialEq, Eq)]
pub enum Capitals {
    Never,
    Words,
    Sentences,
    All,
}

/// The capitals a sentence start gets under 句首自动大写 (the board's `english_field`): never in a [code] field (a
/// password, a URL, an email), else what the field [asked], sentences where it asked none. In one that [corrects]
/// nothing (a one-time code's) no sentence starts: iOS tells `.sentences` of a field that says nothing.
#[uniffi::export]
pub fn field_capitals(code: bool, corrects: bool, asked: Capitals) -> Capitals {
    calm(
        || Capitals::Never,
        || {
            let asked = match asked {
                Capitals::Never => None,
                Capitals::Words => Some(CapsMode::Words),
                Capitals::Sentences => Some(CapsMode::Sentences),
                Capitals::All => Some(CapsMode::Characters),
            };
            match english_field::caps_mode(code, asked) {
                None => Capitals::Never,
                Some(CapsMode::Sentences) if !corrects => Capitals::Never,
                Some(CapsMode::Words) => Capitals::Words,
                Some(CapsMode::Sentences) => Capitals::Sentences,
                Some(CapsMode::Characters) => Capitals::All,
            }
        },
    )
}

/// Android's TextUtils.getCapsMode: whether the next letter after [before] is to be a capital.
#[uniffi::export]
pub fn caps_wanted(mode: Capitals, before: String) -> bool {
    calm(
        || false,
        || {
            match mode {
                Capitals::Never => return false,
                Capitals::All => return true,
                _ => {}
            }
            let opened = before.trim_end_matches(|c| "\"'([{“‘（【「『《".contains(c));
            let text = opened.trim_end_matches([' ', '\t']);
            if text.is_empty() || text.ends_with('\n') {
                return true;
            }
            let spaced = text.len() < opened.len();
            if mode == Capitals::Words || !spaced {
                return spaced;
            }
            let text = text.trim_end_matches(|c| "\"')]}”’）】」』》".contains(c));
            match text.chars().next_back() {
                Some('?' | '!') => true,
                // an abbreviation's word has another period in it
                Some('.') => !text[..text.len() - 1].trim_end_matches(char::is_alphabetic).ends_with('.'),
                _ => false,
            }
        },
    )
}

/// Shift at a sentence's start ([AutoCaps]), by the scene's names for it.
#[derive(uniffi::Object, Default)]
pub struct SentenceShift {
    caps: Mutex<AutoCaps>,
}

#[uniffi::export]
impl SentenceShift {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    pub fn next(&self, shift: String, wants: bool) -> String {
        let was = shift.clone();
        calm(
            || was,
            || {
                let now = match shift.as_str() {
                    "once" => Caps::Once,
                    "lock" => Caps::Lock,
                    _ => Caps::None,
                };
                match lock(&self.caps).next(now, wants) {
                    Caps::None => "none",
                    Caps::Once => "once",
                    Caps::Lock => "lock",
                }
                .into()
            },
        )
    }

    /// A letter used it up, or the user pressed it.
    pub fn changed(&self) {
        calm(
            || {},
            || {
                lock(&self.caps).changed();
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(im: &str, scheme: &str, shown: &str, composing: bool) -> (String, String, bool, bool) {
        let l = letters(im.into(), scheme.into(), shown.into(), composing);
        (l.board, l.ime, l.semicolon, l.composing)
    }

    fn look(board: &str, ime: &str, semicolon: bool, composing: bool) -> (String, String, bool, bool) {
        (board.into(), ime.into(), semicolon, composing)
    }

    #[test]
    fn a_field_asking_no_capitals_starts_sentences_a_code_field_never() {
        assert!(field_capitals(false, true, Capitals::Never) == Capitals::Sentences);
        assert!(field_capitals(false, true, Capitals::Words) == Capitals::Words);
        assert!(field_capitals(true, true, Capitals::Sentences) == Capitals::Never);
    }

    // @Uat("EN-62")
    #[test]
    fn a_one_time_code_has_the_capitals_its_field_asks_and_no_sentences() {
        for (asked, wants) in [
            (Capitals::Never, Capitals::Never),
            (Capitals::Sentences, Capitals::Never),
            (Capitals::Words, Capitals::Words),
            (Capitals::All, Capitals::All),
        ] {
            assert!(field_capitals(false, false, asked) == wants, "{}", asked as u8);
        }
    }

    #[test]
    fn the_syllables_stand_beside_the_code_where_the_keys_have_no_column() {
        let row =
            |im: &str, scheme: &str, shown: &str| letters(im.into(), scheme.into(), shown.into(), true).row_syllables;
        assert!(row(im::SHUANGPIN, "Luan17", "") && row(im::PINYIN, "", "Pinyin18"));
        assert!(!row(im::PINYIN, "", "PinyinNine") && !row(im::SHUANGPIN, "", "ShuangpinNine"));
        assert!(!row(im::SHUANGPIN, "", "") && !row(im::ENGLISH, "", "Text"));
    }

    #[test]
    fn each_input_method_has_its_board() {
        assert_eq!(board(im::PINYIN, "", "", true), look("Text", "pinyin", false, true));
        assert_eq!(board(im::PINYIN, "", "PinyinNine", false), look("Nine", "pinyin", false, false));
        assert_eq!(board(im::PINYIN, "", "Pinyin14", false), look("Pinyin14", "pinyin", false, false));
        assert_eq!(board(im::PINYIN, "", "ZhuyinFull", false), look("ZhuyinFull", "pinyin", false, false));
        assert_eq!(board(im::SHUANGPIN, "", "Text", true), look("Text", "pinyin", false, true));
        assert_eq!(board(im::SHUANGPIN, "", "ShuangpinNine", false), look("ShuangpinNine", "pinyin", false, false));
        assert_eq!(board(im::SHUANGPIN, "MS", "", false), look("Text", "shuangpin", true, false));
        assert_eq!(board(im::SHUANGPIN, "Luan17", "", false), look("Luan17", "pinyin", false, false));
        assert_eq!(board(im::WUBI, "", "", true), look("Text", "table", false, true));
        assert_eq!(board(im::STROKE, "", "", true), look("Stroke", "stroke", false, true));
        assert_eq!(board(im::ENGLISH, "", "Text", true), look("Text", "english", false, false));
        assert_eq!(board(im::ENGLISH, "", "EnglishNine", true), look("EnglishNine", "english", false, true));
    }

    #[test]
    fn a_tables_keys_not_on_the_letters_have_a_key() {
        assert_eq!(table_extra(";*".into(), String::new()).as_deref(), Some("semicolon"));
        assert_eq!(table_extra(";*".into(), ";".into()).as_deref(), Some("star"));
        assert_eq!(table_extra(String::new(), String::new()), None);
    }

    #[test]
    fn capitals_as_android_wants_them() {
        let sentence = |t: &str| caps_wanted(Capitals::Sentences, t.into());
        for t in ["", "  ", "a\n", "Yes. ", "Yes! \"", "(", "He said \"no.\" "] {
            assert!(sentence(t), "{t:?}");
        }
        for t in ["a", "a ", "a.", "e.g. ", "Yes, ", "a.b"] {
            assert!(!sentence(t), "{t:?}");
        }
        assert!(caps_wanted(Capitals::Words, "a ".into()) && !caps_wanted(Capitals::Words, "a".into()));
        assert!(caps_wanted(Capitals::All, "a".into()) && !caps_wanted(Capitals::Never, String::new()));
    }

    #[test]
    fn an_addresss_marks_and_digits_type_themselves_but_the_input_methods_own_keys() {
        let as_is = |key: &str, im: &str, scheme: &str, composing| {
            types_as_is(key.into(), im.into(), scheme.into(), composing, "ab/".into())
        };
        for composing in [false, true] {
            for key in ["1", "_", "?", ".", "@", ";"] {
                assert!(as_is(key, im::PINYIN, "", composing), "{key}");
            }
            for key in ["a", " ", "backspace", ""] {
                assert!(!as_is(key, im::PINYIN, "", composing), "{key}");
            }
            assert!(!as_is("6", im::T9, "", composing));
            assert!(as_is("_", im::T9, "", composing));
            assert!(!as_is(";", im::SHUANGPIN, "MS", composing));
            assert!(as_is(";", im::SHUANGPIN, "Xiaohe", composing));
            assert_eq!(as_is("'", im::PINYIN, "", composing), !composing);
            assert_eq!(as_is("*", im::STROKE, "", composing), !composing);
            assert_eq!(as_is("/", im::WUBI, "", composing), !composing);
            assert!(as_is("1", im::WUBI, "", composing));
        }
    }

    #[test]
    fn a_touch_is_read_on_the_typing_keys_alone() {
        let key = |send: &str| DrawnKey { send: send.into(), left: 0.0, top: 0.0, right: 1.0, bottom: 1.0 };
        let touch = |hit, nine| KeyTouch {
            keys: ["caps", "a", "1", "2", ";", ",", "b"].map(key).into(),
            hit,
            x: 0.0,
            y: 0.0,
            nine,
            coded: false,
        };
        let typing = |t: KeyTouch| t.typing().map(|(k, hit)| (k.iter().map(|k| k.char).collect::<String>(), hit));
        assert_eq!(typing(touch(6, false)), Some(("a;b".into(), 2)));
        assert_eq!(typing(touch(3, true)), Some(("2".into(), 0)));
        assert_eq!(typing(touch(0, false)), None);
        assert_eq!(typing(touch(99, false)), None);
        // a letter keyboard's own characters, every one a key
        let coded = KeyTouch {
            keys: ["", "\u{F0001}", "\u{F0002}"].map(key).into(),
            hit: 2,
            x: 0.0,
            y: 0.0,
            nine: false,
            coded: true,
        };
        assert_eq!(typing(coded), Some(("\u{F0001}\u{F0002}".into(), 1)));
        let stacked =
            KeyTouch { keys: ["\u{F0001}|", "\u{F0002}"].map(key).into(), hit: 0, coded: true, ..touch(0, false) };
        let (keys, _) = stacked.typing().unwrap();
        assert_eq!(keys.iter().map(|k| k.stacked).collect::<Vec<_>>(), [true, false]);
    }
}

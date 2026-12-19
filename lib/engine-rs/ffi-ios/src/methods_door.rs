//! The user's input methods for Swift, and what each one's keyboard is: the typist's and the board's rules, converted.

use crate::boards_door::{layout_named, scheme_name};
use crate::{KeyReply, Keyboard, TypingError, failed};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use youmo_board::auto_caps::{AutoCaps, Caps, CapsMode};
use youmo_board::code_row;
use youmo_board::english_field;
use youmo_board::im_keyboards::{self, Chosen, Layout};
use youmo_board::letter_keys::{semicolon_key, shift_separates};
use youmo_board::word_offer::{self, WordOfferGate};
use youmo_engine::runtime::im;
use youmo_engine::session;
use youmo_engine::text::u16s;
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
        lock(&self.inner).set_listed(list);
    }

    pub fn set_available(&self, available: Vec<String>) {
        lock(&self.inner).set_available(available);
    }

    /// False with no other to go to.
    pub fn switch_next(&self) -> bool {
        lock(&self.inner).switch_next()
    }

    pub fn choose(&self, name: String) {
        lock(&self.inner).choose(&name);
    }

    /// 🌐 at `now_ms`, `quick` the setting: after a pause back to the one used before. False with no other to go to.
    pub fn switch_quick(&self, now_ms: i64, quick: bool) -> bool {
        lock(&self.inner).switch_quick(now_ms, quick)
    }

    /// Where 🌐 would go now, for 选输入法's finger.
    pub fn quick_target(&self, now_ms: i64, quick: bool) -> Option<String> {
        lock(&self.inner).quick_target(now_ms, quick)
    }

    /// The one in use before the current, to keep across restarts.
    pub fn previous(&self) -> Option<String> {
        lock(&self.inner).previous()
    }

    pub fn restore_previous(&self, previous: Option<String>) {
        lock(&self.inner).restore_previous(previous);
    }
}

#[derive(uniffi::Record, Clone)]
pub struct OfferedWord {
    pub text: String,
    pub code: String,
}

impl From<typist::OfferedWord> for OfferedWord {
    fn from(w: typist::OfferedWord) -> Self {
        OfferedWord { text: w.text, code: w.code }
    }
}

/// A table's or 笔画's words to remember ([typist::WordOffer]).
#[derive(uniffi::Record, Clone)]
pub struct WordOffer {
    pub id: i32,
    pub words: Vec<OfferedWord>,
}

impl From<typist::WordOffer> for WordOffer {
    fn from(o: typist::WordOffer) -> Self {
        WordOffer { id: o.id, words: o.words.into_iter().map(Into::into).collect() }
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
            let mut sent = k.send.chars();
            let (Some(char), None) = (sent.next(), sent.next()) else { continue };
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
                boxes.push(KeyBox { char, left: k.left, top: k.top, right: k.right, bottom: k.bottom });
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

    pub fn has_wubi98(&self) -> bool {
        self.typist().has_wubi98()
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

    pub fn set_word_hints(&self, on: bool) {
        self.typist().set_word_hints(on);
    }

    /// Nil for an input method that is no table.
    pub fn table_board(&self) -> Result<Option<TableBoard>, TypingError> {
        let by_letter = |v: Vec<(char, String)>| v.into_iter().map(|(c, t)| (c.to_string(), t)).collect();
        let board = self.typist().table_board().map_err(failed)?;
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
    pub fn field(&self, before: String, started: bool, learning: bool) -> Result<(), TypingError> {
        self.typist().field(&before, started, learning).map_err(failed)
    }

    /// [typist::Typist::unseen_field].
    pub fn unseen_field(&self, before: String, learning: bool) -> Result<(), TypingError> {
        self.typist().unseen_field(&before, learning).map_err(failed)
    }

    pub fn remember(&self, id: i32, index: i32, before: String) -> Result<KeyReply, TypingError> {
        self.typist().remember(id, index, &before).map(Into::into).map_err(failed)
    }

    pub fn unremember(&self, word: OfferedWord) -> Result<KeyReply, TypingError> {
        self.typist().unremember(&word.text, &word.code).map(Into::into).map_err(failed)
    }

    pub fn offer_shown(&self, id: i32) -> Result<KeyReply, TypingError> {
        self.typist().offer_shown(id).map(Into::into).map_err(failed)
    }
}

/// 笔画's screen key by its layout's name, as a key; nil for none.
#[uniffi::export]
pub fn stroke_key(name: String) -> Option<String> {
    typist::stroke_key(&name).map(String::from)
}

#[uniffi::export]
pub fn is_table(im: String) -> bool {
    im::is_table(&im)
}

/// Whether the input method reads a glide, asked before the engine is open.
#[uniffi::export]
pub fn method_glides(im: String) -> bool {
    im::glides(&im)
}

/// Whether strokes drawn keep some of what it offers (笔画筛选).
#[uniffi::export]
pub fn method_filters(im: String) -> bool {
    im::filters_by_strokes(&im)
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
    let scheme = scheme_name(&scheme);
    let layout =
        layout_named(&shown).unwrap_or_else(|| im_keyboards::shown(&im, &Chosen::default(), scheme, false).layout);
    let board = match layout {
        Layout::PinyinNine => "Nine".to_string(),
        Layout::Shuangpin17 => "Luan17".to_string(),
        Layout::Stroke => "Stroke".to_string(),
        Layout::Text => "Text".to_string(),
        other => format!("{other:?}"),
    };
    let semicolon = semicolon_key(&im, scheme);
    let table = im::is_table(&im);
    // TextBoardState.input: no other 双拼 is one to the keys
    let ime = match im.as_str() {
        _ if semicolon => "shuangpin",
        _ if table => "table",
        im::STROKE => "stroke",
        im::ENGLISH => "english",
        _ => "pinyin",
    };
    let told = table || matches!(layout, Layout::PinyinNine | Layout::Stroke | Layout::EnglishNine);
    Letters {
        board,
        ime: ime.into(),
        semicolon,
        composing: if told { composing } else { shift_separates(&im, &im, composing) },
        row_syllables: code_row::holds_syllables(layout),
    }
}

// TextKeyboard.EXTRA_SLOTS, the first wanted first, by the layout's names
const EXTRA_KEYS: [(&str, &str); 2] = [(";", "semicolon"), ("*", "star")];

/// TableKeyboard.extraKey: the key beside the letters for one of a table's [keys] that the letters' swipes ([corners])
/// do not type, or whose corner its roots hide ([labelled]); nil for none.
#[uniffi::export]
pub fn table_extra(keys: String, corners: Vec<String>, labelled: bool) -> Option<String> {
    let wanted = |k: &&(&str, &str)| keys.contains(k.0) && (labelled || !corners.iter().any(|c| c == k.0));
    EXTRA_KEYS.iter().find(wanted).map(|k| k.1.to_string())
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
/// password, a URL, an email), else what the field [asked], sentences where it asked none.
#[uniffi::export]
pub fn field_capitals(code: bool, asked: Capitals) -> Capitals {
    let asked = match asked {
        Capitals::Never => None,
        Capitals::Words => Some(CapsMode::Words),
        Capitals::Sentences => Some(CapsMode::Sentences),
        Capitals::All => Some(CapsMode::Characters),
    };
    match english_field::caps_mode(code, asked) {
        None => Capitals::Never,
        Some(CapsMode::Words) => Capitals::Words,
        Some(CapsMode::Sentences) => Capitals::Sentences,
        Some(CapsMode::Characters) => Capitals::All,
    }
}

/// Android's TextUtils.getCapsMode: whether the next letter after [before] is to be a capital.
#[uniffi::export]
pub fn caps_wanted(mode: Capitals, before: String) -> bool {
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
    }

    /// A letter used it up, or the user pressed it.
    pub fn changed(&self) {
        lock(&self.caps).changed();
    }
}

/// One of an offer's words, by its place there, which a tap names.
#[derive(uniffi::Record)]
pub struct OfferLine {
    pub id: i32,
    pub index: i32,
    pub word: OfferedWord,
}

struct Offers {
    gate: WordOfferGate,
    last: Option<i32>,
}

/// When a reply's offer is shown ([WordOfferGate]), on the keyboard's clock ([crate::clock_door]). Swift times it:
/// [WordOffers::due] [offer_pause_ms] after each `true` not followed by another, [WordOffers::seen] [offer_seen_ms]
/// after it was shown.
#[derive(uniffi::Object)]
pub struct WordOffers {
    inner: Mutex<Offers>,
}

#[uniffi::export]
impl WordOffers {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        let offers = Offers { gate: WordOfferGate::default(), last: None };
        Arc::new(WordOffers { inner: Mutex::new(offers) })
    }

    /// Whether a reply's [offer] is another than the last told (or none now): what is shown of that goes.
    pub fn changes(&self, offer: Option<WordOffer>) -> bool {
        lock(&self.inner).last != offer.map(|o| o.id)
    }

    /// A reply's: whether to time the pause from now.
    pub fn told(&self, offer: Option<WordOffer>) -> bool {
        let mut o = lock(&self.inner);
        o.last = offer.as_ref().map(|o| o.id);
        let word = |w: OfferedWord| session::OfferedWord { text: u16s(&w.text), code: u16s(&w.code) };
        o.gate.offered(offer.map(|o| session::WordOffer { id: o.id, words: o.words.into_iter().map(word).collect() }))
    }

    /// A finger is on the keys, or none now: whether to time the pause from now.
    pub fn touched(&self, down: bool) -> bool {
        let mut o = lock(&self.inner);
        if down {
            o.gate.down();
            return false;
        }
        o.gate.released()
    }

    /// The pause is over: the words to show, those the field has [before] the cursor. [said]: another notice is up.
    pub fn due(&self, before: String, said: bool, voice_over: bool) -> Vec<OfferLine> {
        let mut o = lock(&self.inner);
        let Some(due) = o.gate.due(said, voice_over, true, || Some(u16s(&before))) else { return Vec::new() };
        let now = crate::clock_door::now_ms();
        o.gate.shown(due.id, now);
        let text = String::from_utf16_lossy;
        let line = |(i, w): (usize, session::OfferedWord)| OfferLine {
            id: due.id,
            index: i as i32,
            word: OfferedWord { text: text(&w.text), code: text(&w.code) },
        };
        due.words.into_iter().map(line).collect()
    }

    /// The offer to tell the engine was seen ([Keyboard::offer_shown]); nil for none.
    pub fn seen(&self) -> Option<i32> {
        let mut o = lock(&self.inner);
        let now = crate::clock_door::now_ms();
        o.gate.seen(now)
    }
}

#[uniffi::export]
pub fn offer_pause_ms() -> u32 {
    word_offer::PAUSE_MS as u32
}

#[uniffi::export]
pub fn offer_seen_ms() -> u32 {
    word_offer::SEEN_MS as u32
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
        assert!(field_capitals(false, Capitals::Never) == Capitals::Sentences);
        assert!(field_capitals(false, Capitals::Words) == Capitals::Words);
        assert!(field_capitals(true, Capitals::Sentences) == Capitals::Never);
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
        let corners = || vec![";".to_string()];
        assert_eq!(table_extra(";*".into(), vec![], false).as_deref(), Some("semicolon"));
        assert_eq!(table_extra(";*".into(), corners(), false).as_deref(), Some("star"));
        assert_eq!(table_extra(";*".into(), corners(), true).as_deref(), Some("semicolon"));
        assert_eq!(table_extra(String::new(), vec![], false), None);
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
    }

    #[test]
    fn an_offer_is_shown_once_and_only_words_the_field_has() {
        let _clock = crate::clock_door::tests_on_the_clock();
        let offers = WordOffers::new();
        let word = |t: &str| OfferedWord { text: t.into(), code: "abcd".into() };
        let offer = || Some(WordOffer { id: 3, words: vec![word("你好"), word("好")] });
        assert!(offers.changes(offer()) && offers.told(offer()));
        assert!(!offers.changes(offer()));
        assert!(!offers.touched(true));
        assert!(offers.due("你好".into(), false, false).is_empty());
        assert!(offers.touched(false));
        let due = offers.due("好".into(), false, false);
        assert_eq!(due.iter().map(|l| (l.id, l.index, l.word.text.as_str())).collect::<Vec<_>>(), [(3, 1, "好")]);
        assert!(offers.due("好".into(), false, false).is_empty());
        assert_eq!(offers.seen(), None);
        assert!(offers.changes(None) && !offers.told(None));
    }
}

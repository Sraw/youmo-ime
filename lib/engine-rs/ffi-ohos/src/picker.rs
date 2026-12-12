//! The emoji and symbol panels for ArkTS: the engine's emoji data, the board crate's search query, long presses and skin
//! tones. What the system draws as one emoji is ArkTS's to see.
use napi_derive_ohos::napi;
use youmo_board::emoji_tones;
use youmo_board::picker::{self, EmojiSearchQuery, Outcome};
use youmo_engine::phrase::EmojiData;

#[napi(object)]
pub struct EmojiGroup {
    pub id: String,
    pub emoji: Vec<String>,
}

/// `engine/emoji.data`, as the emoji panel lists and searches it.
#[napi]
pub struct EmojiBook(EmojiData);

#[napi]
impl EmojiBook {
    #[napi(constructor, catch_unwind)]
    pub fn new(text: String) -> Self {
        EmojiBook(EmojiData::read(&text))
    }

    #[napi(catch_unwind)]
    pub fn groups(&self) -> Vec<EmojiGroup> {
        self.0.groups().into_iter().map(|(id, emoji)| EmojiGroup { id, emoji }).collect()
    }

    /// By the pinyin of their words.
    #[napi(catch_unwind)]
    pub fn search(&self, typed: String) -> Vec<String> {
        self.0.search(&typed, EmojiData::SEARCH_LIMIT)
    }
}

/// What a key did to the emoji search's query; `Passed`: the key is the field's.
#[napi(string_enum)]
pub enum QueryOutcome {
    Changed,
    Passed,
    Swallowed,
}

impl From<Outcome> for QueryOutcome {
    fn from(o: Outcome) -> Self {
        match o {
            Outcome::Changed => QueryOutcome::Changed,
            Outcome::Passed => QueryOutcome::Passed,
            Outcome::Swallowed => QueryOutcome::Swallowed,
        }
    }
}

#[napi]
#[derive(Default)]
pub struct EmojiQuery(EmojiSearchQuery);

#[napi]
impl EmojiQuery {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        Self::default()
    }

    #[napi(catch_unwind)]
    pub fn text(&self) -> String {
        self.0.text().to_string()
    }

    #[napi(catch_unwind)]
    pub fn clear(&mut self) {
        self.0.clear();
    }

    #[napi(catch_unwind)]
    pub fn letters(&mut self, letters: String) -> QueryOutcome {
        self.0.type_letters(&letters).into()
    }

    /// `repeat`: one of a held key's.
    #[napi(catch_unwind)]
    pub fn backspace(&mut self, repeat: bool) -> QueryOutcome {
        self.0.backspace(repeat).into()
    }

    #[napi(catch_unwind)]
    pub fn clear_all(&mut self) -> QueryOutcome {
        self.0.clear_all().into()
    }

    #[napi(catch_unwind)]
    pub fn restore(&mut self) -> QueryOutcome {
        self.0.restore().into()
    }
}

/// `emoji` in `tone` (默认 0, then the five), drawn or not.
#[napi(catch_unwind)]
pub fn emoji_in_tone(emoji: String, tone: u32) -> String {
    emoji_tones::preferred(&emoji, tone as usize, |_| true)
}

/// An emoji's long press: its other tones, none for one without.
#[napi(catch_unwind)]
pub fn emoji_tones(emoji: String, tone: u32) -> Vec<String> {
    emoji_tones::others(&emoji, tone as usize, |_| true).unwrap_or_default()
}

/// A symbol's long press in the symbol panel, none for one without.
#[napi(catch_unwind)]
pub fn symbol_popup(symbol: String) -> Vec<String> {
    picker::long_press(&symbol).unwrap_or_default().iter().map(|s| s.to_string()).collect()
}

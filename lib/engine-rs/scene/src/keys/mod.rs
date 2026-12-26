//! Kotlin `scene.keys`: a key's one name, its default lists, swipes and marks.
pub mod scroll_defaults;

/// Kotlin `KeyId`: a key's one name (`full/q`, `fn/comma`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KeyId(pub String);

pub const FUNCTION: &str = "fn";

impl KeyId {
    pub fn name(&self) -> &str {
        &self.0
    }
    pub fn form(&self) -> &str {
        self.0.split('/').next().unwrap_or("")
    }
    pub fn key(&self) -> &str {
        self.0.split_once('/').map_or("", |(_, k)| k)
    }
    pub fn is_function(&self) -> bool {
        self.form() == FUNCTION
    }
    /// The letter a key of a user's layout's own name is (`wubi3/q`), None for the app's.
    pub fn own_letter(&self) -> Option<char> {
        let mut key = self.key().chars();
        let letter = key.next().filter(|c| c.is_ascii_lowercase() && key.next().is_none());
        let form = self.form();
        let layouts =
            !form.is_empty() && form.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        letter.filter(|_| layouts && !crate::layout::check::NAME_PREFIXES.contains(&form))
    }
    /// The only place a bare name becomes a function key's.
    pub fn of(layout_name: &str) -> KeyId {
        KeyId(if layout_name.contains('/') { layout_name.to_string() } else { format!("{FUNCTION}/{layout_name}") })
    }
    pub fn function(name: &str) -> KeyId {
        KeyId(format!("{FUNCTION}/{name}"))
    }
}

/// Kotlin `Commit`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Commit {
    AsKey,
    AsIs,
    Keypad(char),
    Action(String),
}

/// Kotlin `Item`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Item {
    pub text: String,
    pub commit: Commit,
}

impl Item {
    pub fn new(text: impl Into<String>) -> Item {
        Item { text: text.into(), commit: Commit::AsKey }
    }
}

/// Kotlin `DefaultList`.
#[derive(Clone, Debug, PartialEq)]
pub struct DefaultList {
    pub row: Vec<Item>,
    pub symbols: Vec<Item>,
    pub first: Option<Item>,
    pub focus: i32,
}

impl DefaultList {
    pub fn new(row: Vec<Item>, symbols: Vec<Item>, first: Option<Item>) -> DefaultList {
        let focus = match &first {
            Some(f) => row.iter().chain(symbols.iter()).position(|i| i == f).map_or(0, |i| i as i32),
            None => 0,
        };
        DefaultList { row, symbols, first, focus }
    }
    pub fn items(&self) -> Vec<Item> {
        self.row.iter().chain(self.symbols.iter()).cloned().collect()
    }
}

/// Kotlin `KeyboardVariant.Form`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    Full,
    Nine,
    Grouped14,
    Grouped18,
    ZhuyinFull,
    ZhuyinNine,
    Number,
    Panel,
}

pub const STANDARD_NINE: [(char, &str); 8] =
    [('2', "abc"), ('3', "def"), ('4', "ghi"), ('5', "jkl"), ('6', "mno"), ('7', "pqrs"), ('8', "tuv"), ('9', "wxyz")];

/// Kotlin `KeyboardVariant`.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyboardVariant {
    pub form: Form,
    pub nine_letters: Vec<(char, String)>,
    pub semicolon: bool,
    /// A board in halves, which has no key of `;`, under a scheme that types it: the letters' lists press it.
    pub split_semicolon: bool,
}

impl KeyboardVariant {
    pub fn new(form: Form) -> KeyboardVariant {
        KeyboardVariant {
            form,
            nine_letters: STANDARD_NINE.iter().map(|(c, s)| (*c, s.to_string())).collect(),
            semicolon: false,
            split_semicolon: false,
        }
    }
}
pub mod default_marks;
pub mod key_defaults;
pub mod nine_one;
pub mod preset_lists;
pub mod scroll_lists;
pub mod slot_defaults;

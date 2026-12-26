//! Kotlin `ScrollDefaults`: the scroll lists' categories and each one's built-in items.

/// Kotlin `ScrollItem`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ScrollItem {
    Text {
        text: String,
        as_is: bool,
    },
    Command(String),
    /// A text with 使用变量: filled in (`youmo_board::scroll_list_store::filled`) before it is shown or typed.
    Variables(String),
}

pub const NINE: &str = "nine";
pub const NINE_ENGLISH: &str = "nine-english";
pub const NUMBER: &str = "number";
pub const URL: &str = "url";
pub const EMAIL: &str = "email";

/// In the order settings list them.
pub const IDS: [&str; 5] = [NINE, NINE_ENGLISH, NUMBER, URL, EMAIL];

/// 0.7.0's phone and date-time lists, whose fields have the number pad's now.
pub const MERGED: [&str; 2] = ["phone", "datetime"];

/// Null for an id not among [IDS].
pub fn of(id: &str) -> Option<Vec<ScrollItem>> {
    let t: &[&str] = match id {
        NINE => &[",", ".", "?", "!", "…", "、", ":", "~", "@"],
        NINE_ENGLISH => &[",", ".", "?", "!", "'", "-", ":", ";", "@"],
        NUMBER => &["+", "-", "*", "/", "%", ",", ":", "(", ")", "#"],
        URL => &["/", ".", ".com", ":", "-", "_", "?", "=", "&", "#", ".cn", ".net", ".org"],
        EMAIL => &["@", ".", ".com", "-", "_", "+", ".cn", ".net", ".org"],
        _ => return None,
    };
    Some(t.iter().map(|s| ScrollItem::Text { text: s.to_string(), as_is: false }).collect())
}

//! Kotlin `KeyNames`: the names themes call keys by. Published names: never renamed.
pub const ROLES: [&str; 25] = [
    "shift",
    "backspace",
    "space",
    "enter",
    "confirm",
    "symbols",
    "numbers",
    "back",
    "lang",
    "comma",
    "period",
    "semicolon",
    "star",
    "apostrophe",
    "reset",
    "lookup",
    "lookup-on",
    "slash",
    "at",
    "dot",
    "domain",
    "search",
    "lock",
    "emoji",
    "emoticon",
];

pub const BOARDS: [&str; 10] =
    ["qwerty", "zhuyin", "nine", "zhuyin-nine", "stroke", "k14", "k18", "number", "symbols", "handwriting"];

pub const PANEL_LOCK: &str = "panel-lock";
pub const ALL: &str = "*";

/// [text] as a theme's single key's name, `board/key`.
pub fn split(text: &str) -> Result<(String, String), String> {
    let slash = text.find('/').filter(|&s| s > 0).ok_or_else(|| format!("key name \"{text}\" is not board/key"))?;
    let board = &text[..slash];
    let key = &text[slash + 1..];
    if board != ALL && !crate::pat::kebab(board) {
        return Err(format!("key name \"{text}\" has a bad board"));
    }
    if key.is_empty() || key.chars().any(crate::kt::is_whitespace) {
        return Err(format!("key name \"{text}\" has a bad key"));
    }
    Ok((board.to_string(), key.to_string()))
}

pub fn is_role(key: &str) -> bool {
    ROLES.contains(&key)
}

pub const RESOURCES: [(&str, &str); 16] = [
    ("shift", "button_caps"),
    ("backspace", "button_backspace"),
    ("space", "button_space"),
    ("enter", "button_return"),
    ("confirm", "button_confirm"),
    ("lang", "button_lang"),
    ("comma", "button_comma"),
    ("period", "button_period"),
    ("semicolon", "button_semicolon"),
    ("star", "button_star"),
    ("lookup", "button_lookup"),
    ("lookup-on", "button_lookup_on"),
    ("slash", "button_slash"),
    ("at", "button_at"),
    ("dot", "button_dot"),
    ("domain", "button_domain"),
];

pub const BOARD_RESOURCES: [(&str, &str); 2] =
    [("number/space", "button_mini_space"), ("symbols/lock", "button_panel_lock")];

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use std::collections::HashMap;
use std::sync::OnceLock;

// the Kotlin engine's own list, so the two never drift apart
const LIST: &str =
    include_str!("../../../../ime-core/src/main/resources/org/fcitx/fcitx5/android/engine/english/misspellings.txt");

/// `Misspellings.MAP`: misspellings the model learned as words (recieve, definately) to the word meant.
pub fn misspellings() -> &'static HashMap<String, String> {
    static MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    MAP.get_or_init(|| parse(LIST))
}

// as CoarseWords.listLines and associate: trimmed, no blanks or comments, a later line over an earlier
fn parse(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (typed, meant) = line.split_once(' ').unwrap_or((line, line));
        map.insert(typed.to_string(), meant.to_string());
    }
    map
}

#[cfg(test)]
mod tests {
    #[test]
    fn known_misspellings_map_to_the_word() {
        let m = super::misspellings();
        assert_eq!(m.get("recieve").map(String::as_str), Some("receive"));
        assert!(m.len() > 100 && !m.contains_key("receive"));
    }
}

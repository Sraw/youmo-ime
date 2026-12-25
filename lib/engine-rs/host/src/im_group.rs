// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `ImGroup` (`InputContexts.kt`), fcitx's `InputMethodGroup`.

use youmo_engine::runtime::im;

/// `ImGroup.KEYBOARD_US`.
pub const KEYBOARD_US: &str = "keyboard-us";

/// `ImGroup`: a context starts on the first ([input_methods](Self::input_methods)) and toggles to the default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImGroup {
    pub name: String,
    pub input_methods: Vec<String>,
    pub default_input_method: String,
}

impl ImGroup {
    /// `ImGroup.of`.
    pub fn of(name: &str, input_methods: Vec<String>, default_input_method: &str) -> Self {
        ImGroup { name: name.to_string(), input_methods, default_input_method: String::new() }
            .with_default(default_input_method)
    }

    /// `withDefault`, `InputMethodGroup::setDefaultInputMethod`: never the first while there is a second (toggling
    /// would do nothing).
    pub fn with_default(&self, im: &str) -> Self {
        let ims = &self.input_methods;
        let default = if ims.iter().any(|i| i == im) {
            if ims.len() > 1 && ims[0] == im { ims[1].as_str() } else { im }
        } else if ims.len() > 1 {
            ims[1].as_str()
        } else {
            ims.first().map_or("", String::as_str)
        };
        ImGroup { name: self.name.clone(), input_methods: ims.clone(), default_input_method: default.to_string() }
    }

    /// `withInputMethods`, `InputMethodManager::setGroup` as `setEnabledInputMethods` builds it: unavailable ones
    /// dropped, the default kept if listed. None left (all deleted, or a pack's data gone): 拼音 and English, or the first
    /// there is; a keyboard of no input method types nothing but the letters.
    pub fn with_input_methods(&self, list: &[String], available: &[String]) -> Self {
        let usable = |list: &[String]| list.iter().filter(|i| available.contains(i)).cloned().collect::<Vec<_>>();
        let mut kept = usable(list);
        if kept.is_empty() {
            kept = usable(&[im::PINYIN.to_string(), KEYBOARD_US.to_string()]);
        }
        if kept.is_empty() {
            kept = available.first().cloned().into_iter().collect();
        }
        ImGroup { name: self.name.clone(), input_methods: kept, default_input_method: String::new() }
            .with_default(&self.default_input_method)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_default_is_never_the_first_while_there_is_a_second() {
        assert_eq!(ImGroup::of("g", v(&["a", "b", "c"]), "a").default_input_method, "b");
        assert_eq!(ImGroup::of("g", v(&["a", "b", "c"]), "c").default_input_method, "c");
        assert_eq!(ImGroup::of("g", v(&["a", "b"]), "x").default_input_method, "b");
        assert_eq!(ImGroup::of("g", v(&["a"]), "a").default_input_method, "a");
        assert_eq!(ImGroup::of("g", v(&["a"]), "x").default_input_method, "a");
        assert_eq!(ImGroup::of("g", vec![], "x").default_input_method, "");
    }

    #[test]
    fn unavailable_ones_are_dropped_the_default_kept_if_listed() {
        let g = ImGroup::of("g", v(&["a", "b", "c"]), "c");
        let kept = g.with_input_methods(&v(&["a", "x", "c"]), &v(&["a", "b", "c"]));
        assert_eq!(kept.input_methods, v(&["a", "c"]));
        assert_eq!(kept.default_input_method, "c");
        assert_eq!(g.with_input_methods(&v(&["a", "b"]), &v(&["a", "b"])).default_input_method, "b");
        // every one deleted
        let all = v(&["wubi", im::PINYIN, KEYBOARD_US]);
        for list in [&[][..], &["x"]] {
            assert_eq!(g.with_input_methods(&v(list), &all).input_methods, v(&[im::PINYIN, KEYBOARD_US]));
        }
        assert_eq!(g.with_input_methods(&[], &v(&["wubi"])).input_methods, v(&["wubi"]));
        assert!(g.with_input_methods(&[], &[]).input_methods.is_empty());
    }
}

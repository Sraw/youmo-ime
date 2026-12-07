// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `HandwritingRetire`: 0.6.0's handwriting input method gone from the groups and from 繁体's list.

use crate::im_group::ImGroup;
use youmo_engine::runtime::im::PINYIN;

/// `HandwritingRetire.OLD`, `InputMethodCatalog.HANDWRITING_RETIRED`.
pub const OLD: &str = "engine-handwriting";

/// `HandwritingRetire.Outcome`: [moved](Self::moved), pinyin put first where handwriting was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub items: Vec<String>,
    pub default_im: String,
    pub moved: bool,
}

/// `HandwritingRetire.group`: None where it has none.
pub fn group(items: &[String], default_im: &str) -> Option<Outcome> {
    if !items.iter().any(|i| i == OLD) {
        return None;
    }
    let moved = items[0] == OLD;
    let rest: Vec<String> = items.iter().filter(|i| *i != OLD).cloned().collect();
    let out = if moved {
        std::iter::once(PINYIN.to_string()).chain(rest.into_iter().filter(|i| i != PINYIN)).collect()
    } else if rest.is_empty() {
        vec![PINYIN.to_string()]
    } else {
        rest
    };
    // the default by ImGroup's rule again: one that was handwriting falls to the second
    let default = ImGroup::of("", out.clone(), if default_im == OLD { "" } else { default_im }).default_input_method;
    Some(Outcome { items: out, default_im: default, moved })
}

/// `HandwritingRetire.Traditional`: [lost](Self::lost), handwriting was traditional and nothing took that over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Traditional {
    pub enabled: Vec<String>,
    pub lost: bool,
}

/// `HandwritingRetire.traditional`: [enabled] a set in its order; None where it has none; where pinyin took
/// handwriting's place ([moved]) it takes its 繁体 too.
pub fn traditional(enabled: &[String], moved: bool) -> Option<Traditional> {
    if !enabled.iter().any(|i| i == OLD) {
        return None;
    }
    let mut rest: Vec<String> = enabled.iter().filter(|i| *i != OLD).cloned().collect();
    if moved {
        if !rest.iter().any(|i| i == PINYIN) {
            rest.push(PINYIN.to_string());
        }
        Some(Traditional { enabled: rest, lost: false })
    } else {
        Some(Traditional { enabled: rest, lost: true })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_engine::runtime::im::{ENGLISH, WUBI};

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| s.to_string()).collect()
    }

    fn outcome(items: &[&str], default_im: &str, moved: bool) -> Option<Outcome> {
        Some(Outcome { items: v(items), default_im: default_im.to_string(), moved })
    }

    #[test]
    fn each_group_without_handwriting() {
        let cases = [
            ("no handwriting: nothing", v(&[PINYIN, ENGLISH]), ENGLISH, None),
            (
                "handwriting first, pinyin later: pinyin moved first",
                v(&[OLD, ENGLISH, PINYIN]),
                ENGLISH,
                outcome(&[PINYIN, ENGLISH], ENGLISH, true),
            ),
            (
                "handwriting first, no pinyin: pinyin added first",
                v(&[OLD, WUBI, ENGLISH]),
                WUBI,
                outcome(&[PINYIN, WUBI, ENGLISH], WUBI, true),
            ),
            (
                "handwriting in the middle: dropped, the rest kept",
                v(&[WUBI, OLD, ENGLISH]),
                ENGLISH,
                outcome(&[WUBI, ENGLISH], ENGLISH, false),
            ),
            ("handwriting alone: pinyin", v(&[OLD]), OLD, outcome(&[PINYIN], PINYIN, true)),
            (
                "handwriting the default, not first: the second is",
                v(&[PINYIN, OLD, ENGLISH]),
                OLD,
                outcome(&[PINYIN, ENGLISH], ENGLISH, false),
            ),
        ];
        for (what, items, default, expected) in cases {
            assert_eq!(group(&items, default), expected, "{what}");
        }
    }

    #[test]
    fn traditional_handwriting_goes_to_pinyin_where_it_took_handwritings_place() {
        assert_eq!(traditional(&v(&[PINYIN]), true), None);
        assert_eq!(traditional(&v(&[OLD, WUBI]), true), Some(Traditional { enabled: v(&[WUBI, PINYIN]), lost: false }));
        assert_eq!(traditional(&v(&[OLD, WUBI]), false), Some(Traditional { enabled: v(&[WUBI]), lost: true }));
    }
}

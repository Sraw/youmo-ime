// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! After the nine keys' 1 typed a mark, the rest of its long press on the bar: one picked goes in its place, and is typed
//! in its turn. Held for that mark alone, till anything else is pressed or written, or the cursor leaves it.

use crate::key_slots;
use youmo_scene::kt::OMap;

/// Of a pick: `text` in place of `replacing` where that is still before the cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replaced {
    pub text: String,
    pub replacing: String,
}

#[derive(Default)]
pub struct MarkOffers {
    // the whole list, the one typed too
    marks: Vec<String>,
    typed: String,
}

impl MarkOffers {
    /// The key typed `typed`, with the user's `lists` and the marks as `punctuation` maps them.
    pub fn typed(&mut self, typed: &str, lists: &str, punctuation: OMap<String, String>) {
        *self = Self { marks: key_slots::ones_offers(lists, punctuation), typed: typed.into() };
    }

    /// Those offered now, none where it ended.
    pub fn shown(&self) -> Vec<String> {
        self.marks.iter().filter(|m| **m != self.typed).cloned().collect()
    }

    /// The index-th of [shown](Self::shown); [typed](Self::typed) once it is in.
    pub fn pick(&self, index: usize) -> Option<Replaced> {
        let text = self.shown().get(index)?.clone();
        Some(Replaced { text, replacing: self.typed.clone() })
    }

    /// Something else was pressed or written, or the cursor moved from it. False: none were offered.
    pub fn end(&mut self) -> bool {
        self.typed.clear();
        !std::mem::take(&mut self.marks).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(typed: &str, lists: &str, chinese: bool) -> MarkOffers {
        let map =
            [(",", "，"), (".", "。"), ("?", "？"), ("!", "！"), (":", "："), (";", "；"), ("~", "～"), ("^", "……")];
        let map = if chinese {
            map.map(|(k, v)| (k.to_string(), v.to_string())).into_iter().collect()
        } else {
            OMap::default()
        };
        let mut offers = MarkOffers::default();
        offers.typed(typed, lists, map);
        offers
    }

    #[test]
    fn the_rest_of_the_long_press_then_the_columns_marks() {
        assert_eq!(after("：", "", true).shown().join(" "), "； ～ …… 。 @ \\ \" - ， ？ ！");
        assert_eq!(after(":", "", false).shown().join(" "), "; ~ ^ . @ \\ \" - , ? !");
        // neither the 1, a key pressed nor a text of variables; a text of any length
        let own = "@3\nt9/1\tset\t*\t|~\t|1\t|（）\t|谢谢你\t|!\tk|a\tv|$year";
        assert_eq!(after("～", own, true).shown().join(" "), "（） 谢谢你 ！ ， 。 ？");
    }

    #[test]
    fn a_pick_takes_the_marks_place_and_may_be_replaced_till_it_ends() {
        let offers = after("：", "", true);
        assert_eq!(offers.pick(1), Some(Replaced { text: "～".into(), replacing: "：".into() }));
        let mut offers = after("～", "", true);
        assert_eq!(offers.pick(0), Some(Replaced { text: "：".into(), replacing: "～".into() }));
        assert!(offers.end());
        assert!(!offers.end());
        assert_eq!((offers.shown(), offers.pick(0)), (Vec::new(), None));
    }
}

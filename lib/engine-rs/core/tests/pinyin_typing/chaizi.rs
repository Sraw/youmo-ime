// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 拆字: characters found by their parts' pinyin after u, or 双拼's capital U.

use crate::boards::{letters, on, plain, scheme, with_words};
use crate::typist::{Typist, few_words, shown, strings};
use std::cell::RefCell;
use std::rc::Rc;
use youmo_engine::phrase::{PartsLookup, ShuangpinParts};
use youmo_engine::pinyin::{PinyinSegmenter, ShuangpinSegmenter, syllables};
use youmo_engine::session::{Action, Session};
use youmo_engine::text::lossy;

/// 妳 and 好 of 你好's parts, 妟 of 安好's.
struct Parts;

impl PartsLookup for Parts {
    fn of(&self, letters: &str) -> Vec<(String, String)> {
        let found: &[(&str, &str)] = match letters {
            "nihao" => &[("妳", "ni"), ("好", "hao")],
            "anhao" => &[("妟", "yan")],
            _ => &[],
        };
        found.iter().map(|(c, r)| (c.to_string(), r.to_string())).collect()
    }
}

fn pinyin() -> Typist {
    letters(|p| {
        p.page_size = 20;
        p.emoji = Box::new(|_| vec!["👋".into()]);
        p.chaizi = Box::new(Parts);
    })
}

#[test]
fn u_then_their_parts_lists_the_characters_first_each_with_its_reading() {
    let mut s = pinyin();
    let page = s.keys("uni'hao");
    let all = shown(&page);
    assert_eq!(all[..2], ["妳", "好"]);
    assert_eq!(all.iter().filter(|c| *c == "好").count(), 1);
    assert!(!all.contains(&"👋".into()));
    assert_eq!(s.s.candidates(0, 2).iter().map(|c| lossy(&c.hint)).collect::<Vec<_>>(), ["ni", "hao"]);
    assert!(s.s.offers(0).is_empty());
    assert_eq!(s.first(), "妳");
}

// it may be a slip for y
#[test]
fn u_then_a_vowel_shows_the_reading_first() {
    let all = shown(&pinyin().keys("uanhao"));
    assert_ne!(all[0], "妟");
    assert_eq!(all[1], "妟");
}

#[test]
fn without_the_u_or_with_only_part_of_a_spelling_no_character_by_its_parts() {
    for keys in ["nihao", "unih"] {
        assert!(!shown(&pinyin().keys(keys)).contains(&"妳".into()), "{keys}");
    }
}

#[test]
fn shuangpin_looks_up_after_a_capital_u_not_after_its_own_u_key() {
    let ziranma = || {
        let keys = ShuangpinSegmenter::new(scheme("ZIRANMA"), &[], true, true).with_capital_u(true);
        on(few_words(), plain(keys), |p| {
            p.spell = true;
            p.page_size = 20;
            p.chaizi = Box::new(ShuangpinParts::new(scheme("ZIRANMA"), Parts));
        })
    };
    let page = ziranma().keys("Unihk");
    assert_eq!(shown(&page)[..2], ["妳", "好"]);
    assert_eq!(strings(&page.hints)[..2], ["ni", "hao"]);
    assert!(!shown(&ziranma().keys("unihk")).contains(&"妳".into()));
}

/// 行 of chi chu, hinted with both its readings; which hints it was asked about, the last of each picked.
struct Polyphone(Rc<RefCell<Vec<Option<String>>>>);

impl PartsLookup for Polyphone {
    fn of(&self, letters: &str) -> Vec<(String, String)> {
        if letters == "chichu" { vec![("行".into(), "xing/heng".into())] } else { Vec::new() }
    }

    fn shown_in(&self, _text: &str, _before: &str, hint: Option<&str>) -> Option<String> {
        self.0.borrow_mut().push(hint.map(str::to_string));
        Some(hint?.rsplit('/').next()?.to_string())
    }
}

#[test]
fn a_polyphone_by_its_parts_is_blocked_in_the_reading_shown_of_its_hint() {
    let hints = Rc::new(RefCell::new(Vec::new()));
    let blocked = Rc::new(RefCell::new(Vec::new()));
    let (asked, to) = (hints.clone(), blocked.clone());
    let mut s = with_words(few_words(), plain(PinyinSegmenter::new()), |p| {
        p.page_size = 20;
        p.chaizi = Box::new(Polyphone(asked));
        p.block = Some(Box::new(move |_, e| to.borrow_mut().push(e.clone())));
    });
    s.keys("uchichu");
    let at = s.find("行");
    s.act(Action::Block(at));
    let hints = hints.borrow();
    assert!(!hints.is_empty() && hints.iter().all(|h| h.as_deref() == Some("xing/heng")), "{hints:?}");
    let blocked = blocked.borrow();
    let [entry] = &blocked[..] else { panic!("{blocked:?}") };
    let reading: Vec<&str> = entry.syllables.iter().map(|&y| syllables().spelling(y)).collect();
    assert_eq!((lossy(&entry.text).as_str(), reading), ("行", vec!["heng"]));
}

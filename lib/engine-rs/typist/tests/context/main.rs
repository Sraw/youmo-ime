// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a key types and the words after it, over data made for the test.

// what makes the shipped data: youmo-dict is a program, so its builders come in by path
#[allow(dead_code)]
#[path = "../../../dict/src/char_readings.rs"]
mod char_readings;
#[allow(dead_code)]
#[path = "../../../dict/src/container.rs"]
mod container;
#[allow(dead_code)]
#[path = "../../../dict/src/ngram.rs"]
mod ngram;
#[allow(dead_code)]
#[path = "../../../dict/src/pinyin.rs"]
mod pinyin;
#[allow(dead_code)]
#[path = "../../../dict/src/text.rs"]
mod text;

use std::time::Duration;
use youmo_engine::pinyin::syllables;
use youmo_pack::testing::{scratch, stored_zip};
use youmo_typist::typist::{Key, Reply, Typist};

fn typed(t: &mut Typist, keys: &str) -> Reply {
    keys.chars().map(|c| t.key(Key::Char(c), true).unwrap()).last().unwrap()
}

/// The words before a mark swiped in go on ranking what follows, as when it is tapped.
// @Uat("KB-489")
#[test]
fn a_word_after_a_picked_mark_ranks_as_after_one_tapped() {
    let mut b = pinyin::PinyinBuilder::new(&["base".into()]).unwrap();
    b.model.unigram("<unk>", -7.0, 0.0).unwrap();
    for (word, p, reading) in [("你", -2.0, "ni"), ("好", -2.0, "hao"), ("甲", -3.0, "jia"), ("乙", -2.5, "jia")] {
        b.model.unigram(word, p, 0.0).unwrap();
        b.entry(word, vec![syllables().id(reading)], 0.0, 0).unwrap();
    }
    b.model.unigram("，", -2.0, 0.0).unwrap();
    // 甲 is first after 「你，」 alone; 好 is what may come after 你
    b.model.ngram(&["你", "好"], -0.3, 0.0).unwrap();
    b.model.ngram(&["你", "，"], -0.6, 0.0).unwrap();
    b.model.ngram(&["你", "，", "甲"], -0.1, 0.0).unwrap();
    let data = b.build(&[]).unwrap();
    let p = scratch("picked-ranks").join("text.youmopack");
    std::fs::write(&p, stored_zip(&[("manifest.json", b"{}"), ("engine/pinyin.data", &data)])).unwrap();
    let first_after = |mark: Option<Key>| {
        let mut t = Typist::open(&p, None, 0, Duration::from_millis(500)).unwrap();
        if let Some(mark) = mark {
            let you = typed(&mut t, "ni").candidates[0].clone();
            assert!(t.pick(0, &you, true).unwrap().predicting);
            assert_eq!(t.key(mark, true).unwrap().commit, "，");
        }
        typed(&mut t, "jia").candidates[0].clone()
    };
    let after = [None, Some(Key::Char(',')), Key::named("picked:,")].map(first_after);
    assert_eq!(after, ["乙", "甲", "甲"], "after nothing, one tapped, one swiped");
}

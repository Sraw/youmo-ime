// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The sentence models at 高档: what a key shows, however it was come to.

use crate::small::*;
use std::path::PathBuf;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::PINYIN;
use youmo_engine::runtime::keyboard::event;
use youmo_engine::runtime::settings::ModelLevel;

#[test]
fn what_a_key_shows_hangs_on_the_text_before_and_the_keys_alone_whenever_the_large_model_is_read() {
    let model = |name: &str| {
        std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/rerank").join(name)).unwrap()
    };
    // 好 far ahead of 号, which the small model decides; 你 and 拟 close, which go to the large
    let world = || {
        let words = [("你", -2.0, "ni"), ("拟", -2.05, "ni"), ("好", -2.0, "hao"), ("号", -6.0, "hao")];
        let mut w = World::of(words.iter().fold(Pinyin::new(), |p, (w, score, reading)| p.word(w, *score, reading)));
        w.put(files::SENTENCE_MODEL, model("model-a.safetensors"));
        w.put(files::LARGE_MODEL, model("model-b.safetensors"));
        w.settings.model_level = ModelLevel::High;
        w
    };
    // typed at once in a new session after the same text, both models read before
    let fresh = world();
    let replayed = |before: &str, keys: &str| {
        fresh.run(|e| {
            while e.warm_up() {}
            e.before(PINYIN, before);
            while e.read_ahead(&mut || false) {}
            listed(&e.keys(PINYIN, keys))
        })
    };
    let w = world();
    w.run(|e| {
        let mut before = "好".to_string();
        e.before(PINYIN, &before);
        for segment in ["hao", "nini", "haoni"] {
            for n in 1..=segment.len() {
                let typed = e.keys(PINYIN, &segment[n - 1..n]);
                // the cursor to the start and back to the end
                e.press(PINYIN, event::CURSOR, 0);
                let shown = e.press(PINYIN, event::CURSOR, text(&typed.preedit).chars().count() as i32);
                assert_eq!(listed(&shown), replayed(&before, &segment[..n]), "{before}|{}", &segment[..n]);
            }
            assert_eq!(w.large_read.get(), segment != "hao", "{segment}: read at the first key it decides");
            before += &text(&e.on_event(PINYIN, event::PICK, 0, false, None).commit);
            e.before(PINYIN, &before);
            while e.read_ahead(&mut || false) {}
        }
    });
    let all = replayed("", "hao");
    assert!(["好", "号"].iter().all(|c| all.contains(&c.to_string())), "{all:?}");
}

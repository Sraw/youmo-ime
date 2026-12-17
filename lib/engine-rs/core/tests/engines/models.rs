// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The sentence models: which each level runs, when they are read, and typing without them.

use crate::fixture::{Files, With, World, parity, run, shown};
use youmo_engine::rerank::SentencePicker;
use youmo_engine::runtime::assets::EngineAssets;
use youmo_engine::runtime::assets::files::{EMOJI_DATA, ENGLISH_DATA, LARGE_MODEL, SENTENCE_MODEL, STROKE_DATA};
use youmo_engine::runtime::im::{ENGLISH, PINYIN, SHUANGPIN, STROKE, T9, WUBI};
use youmo_engine::runtime::keyboard::event;
use youmo_engine::runtime::settings::{EngineSettings, ModelLevel};
use youmo_engine::session::Context;
use youmo_engine::text::{Text, u16s};

fn modelled() -> Files {
    let mut f = Files::default();
    f.put(SENTENCE_MODEL, parity("rerank/model-a.safetensors"));
    f.put(LARGE_MODEL, parity("rerank/model-b.safetensors"));
    f
}

fn at(level: ModelLevel) -> EngineSettings {
    EngineSettings { model_level: level, ..shown() }
}

/// The models read since the last ask.
fn read(w: &World) -> Vec<String> {
    w.loaded().into_iter().filter(|f| f.ends_with(".safetensors")).collect()
}

fn warmed(w: &mut World) {
    while w.engines.warm_up() {}
}

/// A few readings a key longer than the last, after one of a few contexts, with the decoder's scores.
fn inputs() -> Vec<(Text, Vec<Text>, Vec<f32>)> {
    let mut state = 1_u32;
    let mut next = |n: usize| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (state >> 16) as usize % n
    };
    let texts: Vec<u16> = u16s("我你的国行人大子");
    let mut out = Vec::new();
    for _ in 0..40 {
        let set: Vec<Text> = (0..5).map(|_| (0..1 + next(4)).map(|_| texts[next(texts.len())]).collect()).collect();
        let context = u16s(["", "的", "我你子", "大大的我子你我的你子"][next(4)]);
        for k in 1..=set.iter().map(Vec::len).max().unwrap() {
            let readings = set.iter().map(|t| t[..k.min(t.len())].to_vec()).collect();
            let scores = (0..5).map(|_| -5.0 - next(4) as f32 * 0.1).collect();
            out.push((context.clone(), readings, scores));
        }
    }
    out
}

fn picks(p: &mut dyn SentencePicker) -> Vec<usize> {
    inputs().iter().map(|(c, r, s)| p.pick(c, r, s)).collect()
}

fn picked(a: &EngineAssets, level: ModelLevel, nine_keys: bool) -> Option<Vec<usize>> {
    a.picker(level, nine_keys).map(|mut p| picks(&mut *p))
}

#[test]
fn each_level_picks_with_its_models() {
    run(&modelled(), With::default(), |w| {
        let a = w.assets.clone();
        assert!(picked(&a, ModelLevel::Low, false).is_none());
        assert!(read(w).is_empty());
        let medium = picked(&a, ModelLevel::Medium, false).unwrap();
        assert!(medium.iter().any(|&p| p != 0));
        assert_eq!(read(w), [SENTENCE_MODEL]);
        // the large one where the small is unsure: some picks change, less often on the nine keys
        let high = picked(&a, ModelLevel::High, false).unwrap();
        assert_eq!(read(w), [LARGE_MODEL]);
        let nine = picked(&a, ModelLevel::High, true).unwrap();
        assert!(high != medium && nine != high);
        // in turn each picks as it does alone
        let mut full = a.picker(ModelLevel::High, false).unwrap();
        let mut keyed = a.picker(ModelLevel::High, true).unwrap();
        for (i, (c, r, s)) in inputs().iter().enumerate() {
            assert_eq!((full.pick(c, r, s), keyed.pick(c, r, s)), (high[i], nine[i]), "{i}");
        }
        assert!(read(w).is_empty(), "each read once");
    });
    // no large one: every pick is medium's
    run(&modelled().without(LARGE_MODEL), With::default(), |w| {
        let medium = picked(&w.assets, ModelLevel::Medium, false);
        for nine_keys in [false, true] {
            assert_eq!(picked(&w.assets, ModelLevel::High, nine_keys), medium);
        }
    });
    run(&modelled().without(SENTENCE_MODEL), With::default(), |w| {
        assert!(picked(&w.assets, ModelLevel::High, false).is_none());
    });
}

#[test]
fn the_models_are_read_once_for_every_pinyin_at_the_levels_that_run_them() {
    for (level, files) in [
        (ModelLevel::Low, &[][..]),
        (ModelLevel::Medium, &[SENTENCE_MODEL][..]),
        (ModelLevel::High, &[SENTENCE_MODEL, LARGE_MODEL][..]),
    ] {
        run(&modelled(), With::settings(at(level)), |w| {
            for (im, keys) in [(PINYIN, "ni"), (SHUANGPIN, "ni"), (T9, "64")] {
                assert!(w.offered(im, keys).contains(&"拟".to_string()));
                warmed(w);
            }
            assert_eq!(read(w), files, "{level:?}");
        });
    }
}

#[test]
fn handwriting_and_the_tables_pick_with_the_small_model_alone() {
    run(&modelled(), With::settings(at(ModelLevel::High)), |w| {
        w.keys(WUBI, "vbg");
        assert_eq!(read(w), [SENTENCE_MODEL]);
    });
    run(&modelled(), With::settings(at(ModelLevel::High)), |w| {
        w.write_in(STROKE, 0, &["你"]);
        assert_eq!(read(w), [SENTENCE_MODEL]);
    });
}

#[test]
fn without_the_models_pinyin_types_by_the_word_model() {
    run(&modelled().without(SENTENCE_MODEL), With::settings(at(ModelLevel::High)), |w| {
        assert_eq!(w.typed(PINYIN, "ni"), ["你", "拟"]);
        assert_eq!(w.pick(PINYIN, 1), "拟");
        warmed(w);
        // the large one is asked only through the small
        assert_eq!(read(w), [SENTENCE_MODEL]);
    });
}

#[test]
fn what_the_first_keys_would_wait_for_is_made_between_keys() {
    run(&modelled(), With::settings(at(ModelLevel::High)), |w| {
        let english = w.assets.english().unwrap();
        assert!(!w.assets.index.is_made() && !english.is_warm());
        warmed(w);
        assert!(w.assets.index.is_made() && english.is_warm());
        assert_eq!(read(w), [SENTENCE_MODEL, LARGE_MODEL]);
        // 笔画's order once it was in a field
        let strokes = w.assets.strokes().unwrap();
        assert!(!strokes.is_made());
        w.context(STROKE, "");
        warmed(w);
        assert!(strokes.is_made());
        assert!(!w.engines.warm_up());
    });
    // 笔画 left for another before it was made: not made for nothing
    run(&modelled(), With::default(), |w| {
        w.context(STROKE, "");
        w.context(PINYIN, "");
        warmed(w);
        assert!(!w.assets.strokes().unwrap().is_made());
    });
}

#[test]
fn the_text_before_is_read_ahead_between_keys_till_the_engine_closes() {
    let with = || With { reads_ahead: true, ..With::settings(at(ModelLevel::Medium)) };
    for closed in [false, true] {
        run(&modelled(), with(), |w| {
            w.keys(PINYIN, "ni");
            w.reset(PINYIN);
            w.engines.context(PINYIN, &Context::of(u16s("大大的我子你")), true);
            if closed {
                w.engines.close();
            }
            let mut steps = 0;
            let left = w.engines.read_ahead(&mut || {
                steps += 1;
                true
            });
            assert_eq!((left, steps > 0), (!closed, !closed));
        });
    }
}

#[test]
fn an_optional_file_missing_turns_its_feature_off_alone() {
    run(&Files::default().without(STROKE_DATA).without(EMOJI_DATA), With::default(), |w| {
        for _ in 0..2 {
            assert_eq!(w.offered(PINYIN, "ni"), ["你", "拟"]);
        }
        let missing = w.missing();
        assert_eq!(missing.iter().filter(|m| m.contains(EMOJI_DATA)).count(), 1, "{missing:?}");
    });
    run(&Files::default().without(ENGLISH_DATA), With::default(), |w| {
        assert_eq!(w.offered(ENGLISH, "th"), ["th"]);
        assert_eq!(w.event(ENGLISH, event::CHAR, 't' as i32).candidates, [u16s("t")]);
    });
}

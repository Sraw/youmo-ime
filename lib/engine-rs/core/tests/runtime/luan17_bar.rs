// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 乱序17's bar of syllables through the engines: taken with 辅助码, a stroke filter, 拆字, a phrase or a common word's
//! replacement at the same time, and the session of the 26 keys it types on having no bar elsewhere.

use crate::small::*;
use youmo_engine::runtime::Engines;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::SHUANGPIN;
use youmo_engine::runtime::keyboard::{event, filter_key, stroke_key, syllable_key};
use youmo_engine::runtime::lexicon::Additions;
use youmo_engine::runtime::settings::LUAN17;
use youmo_engine::session::Snapshot;
use youmo_engine::stroke::aux_code::AuxScheme;
use youmo_engine::stroke::{FilterAct, StrokeMode};

fn world() -> World {
    let words = Pinyin::new()
        .word("花", -2.0, "hua")
        .word("话", -2.2, "hua")
        .word("怕", -3.0, "pa")
        .word("爬", -3.2, "pa")
        .word("今", -2.0, "jin")
        .word("你", -2.0, "ni")
        .word("日", -3.0, "ri");
    let mut w = World::of(words);
    w.settings.shuangpin = LUAN17.into();
    w.put(files::AUX_CODE_DATA, "花=ah\n话=us\n怕=xb\n爬=vb\n".as_bytes().to_vec());
    w.settings.aux_code = AuxScheme::Ziranma;
    w.settings.stroke_mode = StrokeMode::PerChar;
    w.put(files::STROKE_DATA, strokes(&[("花", "h"), ("怕", "n"), ("爬", "p")]));
    w.put(files::CHAIZI_DATA, "huahua\t话\npapa\t怕\n".into());
    w
}

fn bar(s: &Snapshot) -> Vec<String> {
    s.syllables.iter().map(|t| text(t)).collect()
}

fn take(e: &mut Engines<'_>, s: &Snapshot, syllable: &str) -> Snapshot {
    let all = bar(s);
    let i = all.iter().position(|t| t == syllable).unwrap_or_else(|| panic!("{syllable} in {all:?}"));
    e.press(SHUANGPIN, event::CHAR, syllable_key(i as i32, s.syllables_id).into())
}

// @Uat("SP-101")
#[test]
fn a_syllable_tapped_on_luan17s_bar_is_taken_and_backspace_gives_it_back() {
    world().run(|e| {
        let hh = e.keys(SHUANGPIN, "hh");
        assert_eq!((listed(&hh)[0].as_str(), &bar(&hh)[..2]), ("花", &["hua", "pa"].map(String::from)[..]));
        let pa = take(e, &hh, "pa");
        assert_eq!((text(&pa.preedit).as_str(), listed(&pa)), ("pa", vec!["怕".to_string(), "爬".into()]));
        // the strip drawn before it: nothing taken or put in
        let stale = take(e, &hh, "hua");
        assert_eq!((text(&stale.preedit).as_str(), stale.commit.len()), ("pa", 0));
        let back = e.press(SHUANGPIN, event::BACKSPACE, 0);
        assert_eq!((text(&back.preedit).as_str(), bar(&back)), ("hua", bar(&hh)));
        assert_eq!(text(&e.press(SHUANGPIN, event::BACKSPACE, 0).preedit), "h");
    });
    // the other schemes' 26 keys are a syllable each: no bar, and a stale tap types nothing
    let mut w = world();
    w.settings.shuangpin = "Xiaohe".into();
    w.run(|e| {
        assert!(e.keys(SHUANGPIN, "ni").syllables.is_empty());
        let s = e.press(SHUANGPIN, event::CHAR, syllable_key(0, 0).into());
        assert!(s.handled && s.commit.is_empty() && text(&s.preedit) == "ni");
    });
}

// @Uat("SP-105")
#[test]
fn an_aux_code_and_strokes_filter_what_the_syllable_taken_leaves() {
    world().run(|e| {
        let hh = e.keys(SHUANGPIN, "hh");
        let pa = take(e, &hh, "pa");
        assert!(pa.aux_code_offered);
        e.press(SHUANGPIN, event::CHAR, filter_key(FilterAct::Aux));
        // v is on Zh
        let s = e.press(SHUANGPIN, event::CHAR, 'z' as i32);
        assert_eq!(listed(&s), ["爬"]);
        e.reset(SHUANGPIN);
        let hh = e.keys(SHUANGPIN, "hh");
        take(e, &hh, "pa");
        let s = e.press(SHUANGPIN, event::CHAR, stroke_key('p' as u16));
        assert_eq!(listed(&s), ["爬"]);
    });
}

#[test]
fn a_syllable_taken_ends_the_filters_before_it_and_backspace_undoes_the_last_first() {
    world().run(|e| {
        for filter in [filter_key(FilterAct::Aux), stroke_key('p' as u16)] {
            let hh = e.keys(SHUANGPIN, "hh");
            let filtered = e.press(SHUANGPIN, event::CHAR, filter);
            let syllables = if bar(&filtered).is_empty() { &hh } else { &filtered };
            let pa = take(e, syllables, "pa");
            assert_eq!((text(&pa.preedit).as_str(), listed(&pa)), ("pa", vec!["怕".to_string(), "爬".into()]));
            e.reset(SHUANGPIN);
        }
        let hh = e.keys(SHUANGPIN, "hh");
        take(e, &hh, "pa");
        e.press(SHUANGPIN, event::CHAR, filter_key(FilterAct::Aux));
        assert_eq!(listed(&e.press(SHUANGPIN, event::CHAR, 'z' as i32)), ["爬"]);
        let mut seen = Vec::new();
        for _ in 0..4 {
            let s = e.press(SHUANGPIN, event::BACKSPACE, 0);
            seen.push((text(&s.preedit), bar(&s).len()));
        }
        let last = |n: usize| (seen[n].0.as_str(), seen[n].1);
        assert!(listed(&hh).len() > 2 && seen[0].0.starts_with("pa") && seen[1].0 == "pa", "{seen:?}");
        assert_eq!((last(2), last(3)), (("hua", bar(&hh).len()), ("h", 4)), "{seen:?}");
    });
}

#[test]
fn a_word_picked_leaves_the_bar_to_the_next_keys_and_is_taken_back_before_its_syllable() {
    world().run(|e| {
        let all = e.keys(SHUANGPIN, "hhhh");
        let pa = take(e, &all, "pa");
        assert_eq!(text(&pa.preedit), "pa hua");
        let one = listed(&pa).iter().position(|t| t == "怕").expect("a character alone");
        let next = e.press(SHUANGPIN, event::PICK, one as i32);
        assert!(text(&next.preedit).starts_with('怕') && bar(&next)[0] == "hua", "{:?}", text(&next.preedit));
        let back = e.press(SHUANGPIN, event::BACKSPACE, 0);
        assert_eq!((text(&back.preedit), bar(&back)), ("pa hua".to_string(), bar(&pa)));
        let back = e.press(SHUANGPIN, event::BACKSPACE, 0);
        // as on the 18 keys
        assert_eq!((text(&back.preedit), bar(&back)), ("hua hua".to_string(), bar(&all)));
    });
}

// @Uat("SP-106")
#[test]
fn a_part_taken_in_chaizi_keeps_the_characters_with_it_there() {
    world().run(|e| {
        let u = e.keys(SHUANGPIN, "Uhhhh");
        assert!(["话", "怕"].iter().all(|c| listed(&u).contains(&c.to_string())), "{:?}", listed(&u));
        let pa = take(e, &u, "pa");
        assert!(listed(&pa)[0] == "怕" && !listed(&pa).contains(&"话".to_string()), "{:?}", listed(&pa));
        assert!(text(&pa.preedit).starts_with("U pa"), "{}", text(&pa.preedit));
    });
}

#[test]
fn a_phrase_is_typed_by_the_initial_taken_and_a_common_word_by_its_own_syllable() {
    let mut w = world();
    w.additions = Some(Additions {
        phrases: "rq,1=日期\nnq,1=您请\n".into(),
        common_words: "# youmo-common-words 1\n花[hua]\t華\n".into(),
        ..Additions::default()
    });
    w.run(|e| {
        let nq = e.keys(SHUANGPIN, "nq");
        assert!(["日期", "您请"].iter().all(|t| listed(&nq).contains(&t.to_string())), "{:?}", listed(&nq));
        let r = take(e, &nq, "r");
        assert!(listed(&r).contains(&"日期".into()) && !listed(&r).contains(&"您请".into()), "{:?}", listed(&r));
        e.reset(SHUANGPIN);
        let hh = e.keys(SHUANGPIN, "hh");
        assert_eq!(listed(&hh)[0], "華");
        let pa = take(e, &hh, "pa");
        assert_eq!(listed(&pa)[0], "怕", "{:?}", listed(&pa));
    });
}

// @Uat("PY-420")
#[test]
fn an_aux_code_filters_the_syllable_listed_and_the_pick_is_its_own() {
    world().run(|e| {
        let typed = e.keys(SHUANGPIN, "hhhh");
        assert_eq!(text(&typed.preedit), "hua hua");
        let tapped = e.press(SHUANGPIN, event::TAP, 1);
        assert_eq!(
            (listed(&tapped), tapped.syllable_listed),
            (vec!["花".to_string(), "话".into(), "怕".into(), "爬".into()], 0)
        );
        assert!(tapped.aux_code_offered);
        // the key 话's code starts on
        let found = ('a'..='z').any(|c| {
            e.press(SHUANGPIN, event::CHAR, filter_key(FilterAct::Aux));
            let one = listed(&e.press(SHUANGPIN, event::CHAR, c as i32)) == ["话"];
            if !one {
                e.press(SHUANGPIN, event::CHAR, filter_key(FilterAct::Aux));
            }
            one
        });
        assert!(found);
        let picked = e.press(SHUANGPIN, event::PICK, 0);
        assert_eq!((text(&picked.preedit).as_str(), picked.syllable_listed, picked.aux_code_on), ("话 hua", -1, false));
        let back = e.press(SHUANGPIN, event::BACKSPACE, 0);
        assert_eq!(text(&back.preedit), "hua hua");
    });
}

#[test]
fn every_filters_way_is_the_same_for_a_syllable_listed() {
    let keep = |way: StrokeMode| {
        let mut w = world();
        (w.settings.stroke_mode, w.settings.tone_mode, w.settings.aux_mode) = (way, way, way);
        w.run(|e| {
            let mut out = Vec::new();
            for (a, b) in ('a'..='z').flat_map(|a| ('a'..='z').map(move |b| (a, b))) {
                e.reset(SHUANGPIN);
                e.keys(SHUANGPIN, "hhhh");
                e.press(SHUANGPIN, event::TAP, 1);
                e.press(SHUANGPIN, event::CHAR, filter_key(FilterAct::Aux));
                e.press(SHUANGPIN, event::CHAR, a as i32);
                out.push(listed(&e.press(SHUANGPIN, event::CHAR, b as i32)));
            }
            for keys in [[1, 2], [4, 4], [2, 4]]
                .map(|t| t.map(|t| filter_key(FilterAct::Tone(t))))
                .into_iter()
                .chain(["ph", "sz", "hh"].map(|s| [0, 1].map(|i| stroke_key(s.as_bytes()[i] as u16))))
            {
                e.reset(SHUANGPIN);
                e.keys(SHUANGPIN, "hhhh");
                e.press(SHUANGPIN, event::TAP, 1);
                e.press(SHUANGPIN, event::CHAR, keys[0]);
                out.push(listed(&e.press(SHUANGPIN, event::CHAR, keys[1])));
            }
            out
        })
    };
    let first = keep(StrokeMode::Head);
    assert!(first.iter().any(|l| l == &["话"]) && first.iter().any(|l| l.is_empty()), "{first:?}");
    assert_eq!(keep(StrokeMode::PerChar), first);
    assert_eq!(keep(StrokeMode::Any), first);
}

// a table that is there and does not read is told, once; one the text pack is too old to have is not
#[test]
fn an_aux_code_table_that_does_not_read_is_told() {
    let told = |file: Option<&str>| {
        let mut w = world();
        w.settings.aux_code = AuxScheme::Moqi;
        if let Some(text) = file {
            w.put(AuxScheme::Moqi.file().unwrap(), text.into());
        }
        w.run(|e| {
            for _ in 0..2 {
                assert!(!e.keys(SHUANGPIN, "hw").aux_code_offered);
                e.reset(SHUANGPIN);
            }
        });
        w.told()
    };
    assert_eq!(told(None), Vec::<String>::new());
    assert_eq!(told(Some("no codes\n")), ["cannot read engine/table/auxcode-moqi.data: no aux codes: Empty"]);
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 生僻字屏蔽: a character held back is in no candidate, prediction
//! or lone code's commit; let through, it is back on the same engines. 𤝰 is two UTF-16 units, so what goes by the
//! unit fails.

use crate::char_readings::ReadingSource;
use crate::chars;
use crate::small::*;
use youmo_engine::handwriting::InkReading;
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::reading::CandidateCard;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::SHUANGPIN;
use youmo_engine::runtime::keyboard::{G18_FIRST, INK, PINYIN_18, event, pinyin_nine_key};
use youmo_engine::runtime::lexicon::Additions;
use youmo_engine::runtime::settings::TableSettings;
use youmo_engine::runtime::{Engines, UserWordKind};
use youmo_engine::session::{Action, Context};
use youmo_engine::text::u16s;

/// In 扩展 B.
const EXT: &str = "𤝰";
/// In no table of the standard's, nor beyond the basic plane.
const OUT: &str = "龘";
/// biang is read by no other character.
const BIANG: &str = "𰻞";

/// The characters typed here common, 的 and 是 among the least so and so to be held; the rest by what they are.
fn levels() -> Vec<u8> {
    let ranked = "大打你好得事鸟".chars().zip(1..).chain([('的', 7000), ('是', 7001)]);
    chars::levels(&ranked.map(|(c, rank)| (c as i32, rank)).collect(), "")
}

fn world() -> World {
    let data = Pinyin::new()
        .word("大", -2.0, "da")
        .word("打", -2.5, "da")
        .word(OUT, -3.0, "da")
        .word(EXT, -3.5, "da")
        .word("大龘", -2.5, "da da")
        .word("的", -1.0, "de")
        .word("得", -2.0, "de")
        .word("是", -1.5, "shi")
        .word("事", -2.0, "shi")
        .word("你", -2.0, "ni")
        .word("好", -2.5, "hao")
        .word(BIANG, -5.0, "biang")
        // niao likelier than ni hao: a path over n-i-h-a-o reads 鸟 first, 你𤝰 another reading's word
        .word("鸟", -1.0, "niao")
        .word("你𤝰", -3.0, "ni hao")
        // the likeliest after 打: what a prediction offers first
        .after("打", OUT, -0.1)
        .after("打", EXT, -0.1);
    let mut w = World::of(data);
    w.put_table(
        "wbx.data",
        wubi(&[
            ("ddda", "大"),
            ("ddda", EXT),
            ("dddb", "的"),
            ("dddb", "得"),
            // 龘 alone under one code, 打 under the code a key away
            ("dfgh", OUT),
            ("dfgj", "打"),
        ]),
    );
    w.put(files::STROKE_DATA, strokes(&[("大", "hpn"), (OUT, "hpnhpn")]));
    w.put(files::CHAIZI_DATA, format!("dalong\t{OUT} {EXT} 大\n").into());
    w.put(files::CHAR_LEVELS_DATA, levels());
    // dates and phrases are not held by design
    w.settings = wubi_settings(TableSettings { auto_select: Some(true), ..TableSettings::default() });
    w.settings.built_in_phrases = false;
    w.settings.emoji = false;
    w
}

/// The user's choice as their file has it, [groups] held whole.
fn choose(e: &mut Engines<'_>, on: bool, groups: &str, more: &str) {
    let rare_chars = format!("# youmo-rare-chars 1\non\t{}\ngroups\t{groups}\n{more}", on as i32);
    e.reload(Additions { rare_chars, ..Additions::default() });
}

fn after_reset(e: &mut Engines<'_>, im: &str, typed: &[i32]) -> Vec<String> {
    e.reset(im);
    e.codes(im, typed);
    e.listed(im)
}

fn nine_keys(e: &mut Engines<'_>, letters: &str) -> Vec<String> {
    let digits = letters.encode_utf16().map(|c| pinyin_nine_key(NineKeyLetters::standard().key(c)));
    after_reset(e, PINYIN, &digits.collect::<Vec<_>>())
}

fn keys18(e: &mut Engines<'_>, letters: &str) -> Vec<String> {
    let typed = codes(NineKeyLetters::g18(), letters).into_iter().map(|c| PINYIN_18.0 + c - G18_FIRST);
    after_reset(e, PINYIN, &typed.collect::<Vec<_>>())
}

/// What a glide over [im]'s [letters] commits, then its candidates.
fn glided(e: &mut Engines<'_>, im: &str, letters: &str) -> Vec<String> {
    e.reset(im);
    let commit = text(&e.glided(im, letters).commit);
    let shown = e.listed(im);
    Some(commit).filter(|c| !c.is_empty()).into_iter().chain(shown).collect()
}

/// Each position's readings written on the pad: what it shows to put in, and the candidates.
fn written(e: &mut Engines<'_>, positions: &[&[&str]]) -> (String, Vec<String>) {
    e.reset(PINYIN);
    let mut shown = String::new();
    // the pad numbers its pieces on: one written before a reset is never read again
    let first = e.ink_ended() + 1;
    for (n, texts) in positions.iter().enumerate() {
        let scores = (0..texts.len()).map(|i| -(i as f64)).collect();
        let reading = InkReading::new(texts.iter().map(|t| u16s(t)).collect(), scores);
        let ink = Action::Ink { piece: first + n as i32, reading: Some(reading) };
        shown = text(&e.sent(PINYIN, INK, &ink).preedit);
    }
    (shown, e.listed(PINYIN))
}

/// What is offered after 打 is put in.
fn after_da(e: &mut Engines<'_>) -> Vec<String> {
    e.context(PINYIN, &Context { cleared: true, ..Context::of(Vec::new()) }, true);
    e.afresh(PINYIN, "da");
    e.pick(PINYIN, "打");
    e.listed(PINYIN)
}

fn after_da_in_wubi(e: &mut Engines<'_>) -> Vec<String> {
    e.context(WUBI, &Context { cleared: true, ..Context::of(Vec::new()) }, true);
    e.reset(WUBI);
    assert_eq!(text(&e.keys(WUBI, "dfgj").commit), "打");
    e.listed(WUBI)
}

fn has(shown: &[String], held: &str) -> bool {
    shown.iter().any(|t| t.contains(held))
}

/// Whether [held], a character of da's, is offered wherever it can be typed: [strokes] its order, [code] 五笔's.
fn offered(e: &mut Engines<'_>, held: &str, strokes: Option<&str>, code: &str) -> bool {
    let mut doors = vec![
        ("full", e.afresh(PINYIN, "da")),
        ("双拼", e.afresh(SHUANGPIN, "da")),
        ("nine keys", nine_keys(e, "da")),
        ("18 keys", keys18(e, "da")),
        ("glide", glided(e, PINYIN, "da")),
        ("parts", e.afresh(PINYIN, "udalong")),
        ("五笔's glide", glided(e, WUBI, code)),
        ("after 打", after_da(e)),
        ("after 五笔's 打", after_da_in_wubi(e)),
    ];
    e.reset(WUBI);
    let typed = e.keys(WUBI, code);
    doors.push(("五笔", [text(&typed.commit)].into_iter().chain(listed(&typed)).collect()));
    if let Some(order) = strokes {
        doors.push(("strokes", e.afresh(PINYIN, &format!("u{order}"))));
    }
    let found: Vec<bool> = doors.iter().map(|(_, shown)| has(shown, held)).collect();
    assert!(found.iter().all(|&f| f == found[0]), "{held} in some alone: {doors:?}");
    found[0]
}

// @Uat("WD-61")
#[test]
fn the_likeliest_held_one_by_one_are_nowhere_and_what_reads_alike_is_there_instead() {
    world().run(|e| {
        choose(e, true, "OUT EXT", "block\t的是\n");
        assert_eq!(e.afresh(PINYIN, "de"), ["得"]);
        assert!(!has(&e.afresh(PINYIN, "shi"), "是"));
        assert_eq!(e.afresh(PINYIN, "dashi")[0], "大事");
        let by_strokes = e.afresh(PINYIN, "uhpn");
        assert!(has(&by_strokes, "大") && !has(&by_strokes, OUT), "{by_strokes:?}");
        // the one left under a code commits itself
        for (code, left) in [("ddda", "大"), ("dddb", "得")] {
            e.reset(WUBI);
            assert_eq!(text(&e.keys(WUBI, code).commit), left);
        }
        assert!(!offered(e, EXT, None, "ddda"));
    });
}

// @Uat("WD-61")
#[test]
fn what_is_held_is_as_chosen_on_every_keyboard() {
    let of_hao = |e: &mut Engines<'_>| has(&glided(e, PINYIN, "nihao"), EXT);
    world().run(|e| {
        assert!(offered(e, EXT, None, "ddda") && offered(e, OUT, Some("hpnhpn"), "dfgh") && of_hao(e));
        choose(e, true, "EXT", "");
        assert!(!offered(e, EXT, None, "ddda") && !of_hao(e));
        assert!(offered(e, OUT, Some("hpnhpn"), "dfgh"));
        choose(e, true, "OUT EXT", "");
        assert!(!offered(e, OUT, Some("hpnhpn"), "dfgh"));
        assert!(!has(&e.afresh(PINYIN, "dada"), OUT), "nor the word with it");
        // a code whose one character is held commits nothing, offers nothing
        e.reset(WUBI);
        let s = e.keys(WUBI, "dfgh");
        assert!(s.commit.is_empty() && e.listed(WUBI).is_empty(), "{s:?}");
        choose(e, true, "OUT EXT", "allow\t龘\n");
        assert!(offered(e, OUT, Some("hpnhpn"), "dfgh"));
        choose(e, true, "OUT EXT", "");
        assert!(!offered(e, OUT, Some("hpnhpn"), "dfgh"));
        choose(e, false, "OUT EXT", "");
        assert!(offered(e, OUT, Some("hpnhpn"), "dfgh") && offered(e, EXT, None, "ddda"));
    });
}

// @Uat("WD-61")
#[test]
fn the_choice_stays_as_the_settings_change() {
    world().run(|e| {
        choose(e, true, "OUT EXT", "");
        for size in [7, 8] {
            let mut s = e.settings().clone();
            s.page_size = size;
            e.set_settings(s);
            assert!(!offered(e, OUT, Some("hpnhpn"), "dfgh"), "{size} a page");
        }
    });
}

#[test]
fn the_users_own_word_with_a_held_character_is_not_offered_but_stays_theirs() {
    let word = format!("大{EXT}");
    world().run(|e| {
        assert!(e.add_word(&word, "da da"));
        let typed = |e: &mut Engines<'_>| {
            e.reset(WUBI);
            let s = e.keys(WUBI, "dddd");
            [has(&e.afresh(PINYIN, "dada"), &word), has(&listed(&s), &word) || text(&s.commit) == word]
        };
        assert_eq!(typed(e), [true; 2]);
        choose(e, true, "EXT", "");
        assert_eq!(typed(e), [false; 2]);
        assert!(e.words(UserWordKind::Added).contains(&word));
    });
}

#[test]
fn a_glide_over_a_table_goes_on_past_a_code_whose_one_character_is_held() {
    world().run(|e| {
        assert!(has(&glided(e, WUBI, "dfgh"), OUT));
        choose(e, true, "OUT EXT", "");
        let over = glided(e, WUBI, "dfgh");
        assert!(has(&over, "打") && !has(&over, OUT), "{over:?}");
        assert!(has(&glided(e, WUBI, "ddda"), "大"));
    });
}

#[test]
fn a_syllable_all_of_whose_characters_are_held_breaks_nothing() {
    world().run(|e| {
        choose(e, true, "EXT", "");
        let shown = e.afresh(PINYIN, "nibianghao");
        assert!(!shown.is_empty() && !has(&shown, BIANG), "{shown:?}");
        assert!(!has(&e.afresh(PINYIN, "biang"), BIANG));
    });
}

#[test]
fn the_handwriting_pad_reads_around_what_is_held() {
    world().run(|e| {
        choose(e, true, "EXT", "");
        assert_eq!(written(e, &[&[EXT, "大"]]).1[0], "大");
        let (shown, offered) = written(e, &[&["你"], &[EXT], &["好"]]);
        assert_eq!(shown, "你好");
        assert!(!has(&offered, EXT), "{offered:?}");
        assert_eq!(written(e, &[&[EXT]]), (String::new(), vec![]));
    });
}

#[test]
fn a_hosts_texts_are_told_which_have_a_held_character() {
    let word = format!("大{EXT}");
    let texts = [u16s(EXT), u16s("大"), u16s(&word)];
    world().run(|e| {
        assert!(e.rare_held(&texts).is_empty() && e.rare_holds_none());
        choose(e, true, "EXT", "");
        assert_eq!(e.rare_held(&texts), [u16s(EXT), u16s(&word)]);
        assert!(!e.rare_holds_none() && e.withheld(&u16s(&word)) && !e.withheld(&u16s("大")));
        choose(e, false, "EXT", "");
        assert!(e.rare_held(&texts).is_empty() && e.rare_holds_none());
    });
}

#[test]
fn with_the_levels_unread_nothing_is_held_and_it_is_told_once() {
    let mut w = world();
    w.put(files::CHAR_LEVELS_DATA, vec![0; 16]);
    w.run(|e| {
        for _ in 0..2 {
            choose(e, true, "EXT", "");
            assert!(has(&e.afresh(PINYIN, "da"), EXT));
        }
        assert!(e.rare_grid().is_none());
    });
    let told = w.told();
    assert_eq!(told.iter().filter(|t| t.contains(files::CHAR_LEVELS_DATA)).count(), 1, "{told:?}");
}

// an older text pack has none of 五笔 98's
#[test]
fn the_grid_tells_of_a_table_that_is_missing_but_not_of_the_98_ones() {
    let w = world();
    w.run(|e| assert!(e.rare_grid().is_some()));
    let told = w.told();
    assert!(told.iter().any(|t| t.contains("cj.data")) && !told.iter().any(|t| t.contains("98")), "{told:?}");
}

// the card reads what is shown; the character itself is offered nowhere
#[test]
fn a_held_character_of_a_phrase_still_has_its_row_on_the_phrases_card() {
    let mut w = world();
    let phrase = format!("你{EXT}");
    w.additions = Some(Additions { phrases: format!("pp,1={phrase}\n"), ..Additions::default() });
    w.run(|e| {
        let rare_chars = "# youmo-rare-chars 1\non\t1\n".to_string();
        e.reload(Additions { phrases: format!("pp,1={phrase}\n"), rare_chars, ..Additions::default() });
        e.keys(PINYIN, "pp");
        let at = e.at(PINYIN, &phrase);
        let Some(CandidateCard::Word { card: c, .. }) = e.card(PINYIN, at, &phrase, false, &|_, t| t.into()) else {
            panic!()
        };
        assert_eq!(c.rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["你", EXT]);
        assert!(!has(&e.afresh(PINYIN, "da"), EXT));
    });
}

const IN_WORD: char = '\u{20000}';
const IN_TABLE: char = '\u{20001}';
const IN_PARTS: char = '\u{20002}';
const READ_ONLY: char = '\u{20003}';
const ADDED: char = '\u{20004}';
const IMPORTED: char = '\u{20005}';
const MERGED: char = '\u{20006}';
const LEARNED: char = '\u{20007}';

/// 扩展 B's characters, each read a, and typed by one thing at most.
fn typed_by_one() -> World {
    let read = [IN_WORD, IN_TABLE, IN_PARTS, READ_ONLY, ADDED, IMPORTED, MERGED, LEARNED, '龘'];
    let data = Pinyin::new().word(&format!("大{IN_WORD}"), -3.0, "da a").with(|b| {
        for c in read {
            b.readings.add(ReadingSource::Mandarin, c as i32, ids("a")[0], 1);
        }
    });
    let mut w = World::of(data);
    w.put_table("wbx.data", wubi(&[("aaaa", &IN_TABLE.to_string())]));
    w.put(files::CHAIZI_DATA, format!("aa\t{IN_PARTS}\n").into());
    w.put(files::CHAR_LEVELS_DATA, levels());
    w
}

fn in_grid(e: &mut Engines<'_>, chars: &[char]) -> Vec<bool> {
    let grid = e.rare_grid().expect("levels");
    chars.iter().map(|&c| grid.index_of(c as i32) >= 0).collect()
}

#[test]
fn of_extension_b_only_what_something_types_is_in_the_grid() {
    for another_kind in [false, true] {
        let mut w = typed_by_one();
        if another_kind {
            w.put_table("cj.data", w.blobs.0[files::PINYIN_DATA].to_vec());
        }
        w.run(|e| {
            // 龘 is not of 扩展 B: a reading is enough
            let shown = in_grid(e, &[IN_WORD, IN_TABLE, IN_PARTS, READ_ONLY, '龘']);
            assert_eq!(shown, [true, true, true, false, true], "another kind of file for 仓颉's: {another_kind}");
        });
        let told = w.told();
        assert!(told.iter().any(|t| t.contains("cj.data")), "{told:?}");
    }
}

#[test]
fn a_character_of_the_users_words_is_in_the_grid_as_long_as_they_are() {
    let mut w = typed_by_one();
    let one = w.dictionary("d", &[&format!("大{MERGED} da'a 0.5")]);
    let other = w.dictionary("e", &[&format!("大{ADDED} da'a 0.5")]);
    w.additions = Some(one);
    w.run(|e| {
        assert_eq!(in_grid(e, &[MERGED, ADDED, IMPORTED, LEARNED]), [true, false, false, false]);
        assert!(e.add_word(&format!("大{ADDED}"), "da a"));
        let lines = [format!("大{IMPORTED} da'a 3"), format!("大{LEARNED} da'a 2")];
        assert_eq!(e.import_words(&lines, "a.txt").imported, 2);
        for _ in 0..2 {
            e.afresh(PINYIN, "da'a");
            e.pick(PINYIN, &format!("大{LEARNED}"));
        }
        assert_eq!(in_grid(e, &[MERGED, ADDED, IMPORTED, LEARNED]), [true; 4]);
        let added = e.user_words(UserWordKind::Added);
        e.remove_words(&added);
        let batch = e.import_batches()[0].id;
        assert_eq!(e.drop_import(batch), Some(1), "the one learned is the user's own");
        assert_eq!(in_grid(e, &[MERGED, ADDED, IMPORTED, LEARNED]), [true, false, false, true]);
        // the characters of another dictionary merged, the first's no more
        e.reload(other);
        assert_eq!(in_grid(e, &[MERGED, ADDED]), [false, true]);
        e.press(PINYIN, event::RESET, 0);
    });
}

#[test]
fn an_import_is_not_first_where_the_first_is_held() {
    world().run(|e| {
        assert_eq!(e.import_words(&["打打 da'da".into()], "a.txt").imported, 1);
        e.reset(PINYIN);
        assert_eq!(listed(&e.keys(PINYIN, "dada"))[..2], ["大龘", "打打"]);
        choose(e, true, "OUT EXT", "");
        e.reset(PINYIN);
        let shown = listed(&e.keys(PINYIN, "dada"));
        assert!(shown[0] == "大大" && shown.contains(&"打打".to_string()), "{shown:?}");
    });
}

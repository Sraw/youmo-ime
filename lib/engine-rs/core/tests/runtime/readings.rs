// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 候选词注音 on the candidates, and a held candidate's card, read as the bar reads it.

use crate::char_readings::ReadingSource;
use crate::small::*;
use crate::{chars, lists};
use youmo_engine::pinyin::{GROUP_SYMBOLS, NineKeyLetters, ZhuyinKeys};
use youmo_engine::reading::{CandidateCard, CardReading, ReadingStyle, WordCard};
use youmo_engine::runtime::Engines;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::{ENGLISH, SHUANGPIN, ZHUYIN};
use youmo_engine::runtime::keyboard::{PINYIN_18, SHUANGPIN_14, ZHUYIN_NINE, event, filter_key, pinyin_nine_key};
use youmo_engine::runtime::lexicon::Additions;
use youmo_engine::runtime::settings::{EngineSettings, TableSettings};
use youmo_engine::session::Snapshot;
use youmo_engine::stroke::aux_code::AuxScheme;
use youmo_engine::stroke::{FilterAct, StrokeMode};

const STYLES: [ReadingStyle; 3] = [ReadingStyle::Off, ReadingStyle::Pinyin, ReadingStyle::Zhuyin];

fn styled(mut w: World, style: ReadingStyle) -> World {
    w.settings = EngineSettings {
        candidate_reading: style,
        ..wubi_settings(TableSettings { auto_select: Some(false), ..TableSettings::default() })
    };
    w
}

/// [text]'s readings and hint in [s].
fn above(s: &Snapshot, word: &str) -> (Vec<String>, String) {
    let at = listed(s).iter().position(|t| t == word).unwrap_or_else(|| panic!("{word} not in {:?}", listed(s)));
    let readings = s.readings.get(at).map(|r| r.iter().map(|t| text(t)).collect()).unwrap_or_default();
    (readings, s.hints.get(at).map(|t| text(t)).unwrap_or_default())
}

/// The same of the candidate asked for by its place.
fn asked(e: &mut Engines<'_>, im: &str, word: &str) -> (Vec<String>, String) {
    let at = e.at(im, word);
    let c = e.candidates(im, at, 1).remove(0);
    (c.readings.iter().map(|t| text(t)).collect(), text(&c.hint))
}

fn read(readings: &[&str]) -> (Vec<String>, String) {
    (readings.iter().map(|r| r.to_string()).collect(), String::new())
}

#[test]
fn off_reads_only_what_is_looked_up_or_typed_by_a_misreading() {
    let mut w = World::new();
    w.put(files::CHAIZI_DATA, "nvzi\t好\n".into());
    let w = styled(w, ReadingStyle::Off);
    for (keys, word, readings) in [
        ("ni", "你", &[][..]),
        ("upsnp", "你", &["nǐ"]),
        ("unvzi", "好", &["hǎo"]),
        ("jiaose", "角色", &["jué", "sè"]),
        ("juese", "角色", &[]),
    ] {
        w.run(|e| {
            let s = e.keys(PINYIN, keys);
            assert_eq!(above(&s, word), read(readings), "{keys}");
            assert_eq!(asked(e, PINYIN, word), read(readings), "{keys}");
        });
    }
}

#[test]
fn on_each_candidate_is_read_as_typed_and_english_is_not() {
    for (style, ni, jue_se) in
        [(ReadingStyle::Pinyin, "nǐ", ["jué", "sè"]), (ReadingStyle::Zhuyin, "ㄋㄧˇ", ["ㄐㄩㄝˊ", "ㄙㄜˋ"])]
    {
        styled(World::new(), style).run(|e| {
            let s = e.keys(PINYIN, "ni");
            assert_eq!([above(&s, "你"), above(&s, "拟"), asked(e, PINYIN, "拟")], [(); 3].map(|()| read(&[ni])));
            for keys in ["jiaose", "juese"] {
                e.reset(PINYIN);
                assert_eq!(above(&e.keys(PINYIN, keys), "角色"), read(&jue_se), "{keys}");
            }
            assert!(e.keys(ENGLISH, "th").readings.is_empty());
        });
    }
}

// 形 on: a word's own reminder is still read in the style, only the codes are drawn as they are
#[test]
fn a_misreadings_reminder_is_read_in_the_style_while_an_aux_code_is_typed() {
    for (style, jue_se) in [(ReadingStyle::Pinyin, ["jué", "sè"]), (ReadingStyle::Zhuyin, ["ㄐㄩㄝˊ", "ㄙㄜˋ"])]
    {
        for mode in StrokeMode::ALL {
            let mut w = styled(World::new(), style);
            w.put(files::AUX_CODE_DATA, "角=ab\n色=cd\n".into());
            w.settings.aux_code = AuxScheme::Ziranma;
            w.settings.aux_mode = mode;
            w.run(|e| {
                e.keys(PINYIN, "jiaose");
                let s = e.press(PINYIN, event::CHAR, filter_key(FilterAct::Aux));
                assert!(s.aux_code_on);
                assert_eq!([above(&s, "角色"), asked(e, PINYIN, "角色")], [(); 2].map(|()| read(&jue_se)), "{mode:?}");
            });
        }
    }
}

#[test]
fn a_tables_hints_stay_beside_its_readings() {
    let typed = |style| styled(World::new(), style).run(|e| e.keys(WUBI, "vbg"));
    let (off, on) = (typed(ReadingStyle::Off), typed(ReadingStyle::Pinyin));
    assert!(off.readings.iter().all(Vec::is_empty) && off.hints.iter().any(|h| !h.is_empty()), "{off:?}");
    assert_eq!(off.hints, on.hints);
    assert_eq!(above(&on, "好").0, ["hǎo"]);
}

#[test]
fn a_character_of_two_readings_is_read_as_typed_in_a_tables_pinyin_lookup_too() {
    let data = Pinyin::new()
        .word("行", -3.0, "xing")
        .read("行", "hang", -1.0)
        .word("好", -2.5, "hao")
        .tone('行', "xing", 2)
        .tone('行', "hang", 2)
        .tone('好', "hao", 3);
    styled(World::of(data), ReadingStyle::Pinyin).run(|e| {
        for (im, keys, word, reading) in
            [(PINYIN, "hang", "行", "háng"), (WUBI, "zhang", "行", "háng"), (WUBI, "vbg", "好", "hǎo")]
        {
            e.reset(im);
            assert_eq!(above(&e.keys(im, keys), word).0, [reading], "{im} {keys}");
            assert_eq!(asked(e, im, word).0, [reading], "{im} {keys}");
        }
    });
}

const XING: [(ReadingSource, &str); 5] = [
    (ReadingSource::Mandarin, "xíng"),
    (ReadingSource::Pinlu, "xíng,háng"),
    (ReadingSource::Xhc, "háng,hàng,héng,xíng"),
    (ReadingSource::Tghz, "háng,héng,xíng"),
    (ReadingSource::HanyuPinyin, "háng,xìng,xíng,hàng,héng"),
];

/// 行 of four readings, 银行 and 江 after it, and their cards.
fn world() -> World {
    let data = Pinyin::new()
        .word("银行", -2.8, "yin hang")
        .read("银行", "yin xing", -2.0)
        .word("行走", -3.0, "xing zou")
        .word("行", -2.0, "xing")
        .read("行", "hang", -1.0)
        .read("行", "heng", -3.0)
        .word("银", -3.0, "yin")
        .word("江", -3.0, "jiang")
        .word("好", -2.5, "hao")
        .after("行", "江", -1.0)
        .after("银行", "江", -1.0)
        .after("江", "行", -1.0)
        .listed('银', "yin", 2)
        .listed('江', "jiang", 1)
        .listed('好', "hao", 3)
        .listed('走', "zou", 3)
        .with(|b| {
            for (source, readings) in XING {
                lists::char_tones(&format!("U+884C: {readings}"), "行", |c, s, t| {
                    b.readings.add(source, c, s, t);
                    b.char_tone(c, s, t)
                })
                .unwrap();
            }
            lists::phrase_tones("银行: yín háng\n银行: yín xíng\n行走: xíng zǒu", "phrases", b).unwrap();
        });
    let mut w = World::of(data);
    let mut info = chars::Info::default();
    let unihan =
        "U+6C5F\tkRSUnicode\t85.3\nU+6C5F\tkTotalStrokes\t6\nU+884C\tkRSUnicode\t144.0\nU+884C\tkTotalStrokes\t6";
    info.unihan(unihan, "unihan").unwrap();
    info.radicals("85; 2F54; 6C34\n144; 2F8F; 884C", "radicals").unwrap();
    info.chaizi("江\t水 工\t氵 工\n行\t彳 亍");
    w.put(files::CHAR_INFO_DATA, info.build().unwrap());
    w.put(files::CHAIZI_DATA, "chichu\t行\n".into());
    w.put(files::STROKE_DATA, strokes(&[("行", "ppshhs")]));
    w
}

// drawn above as one toned reading, 候选词注音 on or off; after 银, as 银行 has it
#[test]
fn a_polyphone_found_by_its_parts_or_strokes_is_read_once_above() {
    for (style, alone, after) in [
        (ReadingStyle::Off, "xíng", "háng"),
        (ReadingStyle::Pinyin, "xíng", "háng"),
        (ReadingStyle::Zhuyin, "ㄒㄧㄥˊ", "ㄏㄤˊ"),
    ] {
        styled(world(), style).run(|e| {
            for keys in ["uchichu", "uppshhs"] {
                e.reset(PINYIN);
                assert_eq!(above(&e.keys(PINYIN, keys), "行"), read(&[alone]), "{style:?} {keys}");
                assert_eq!(asked(e, PINYIN, "行"), read(&[alone]), "{style:?} {keys}");
            }
            e.reset(PINYIN);
            e.keys(PINYIN, "yinuchichu");
            let at = e.at(PINYIN, "银");
            let s = e.press(PINYIN, event::PICK, at);
            assert_eq!(above(&s, "行"), read(&[after]), "{style:?}");
            assert_eq!(asked(e, PINYIN, "行"), read(&[after]), "{style:?}");
        });
    }
}

/// [word]'s card as the bar lists it.
fn card(e: &mut Engines<'_>, im: &str, word: &str) -> CandidateCard {
    let at = e.at(im, word);
    e.card(im, at, word, false, &|_, t| t.into()).unwrap_or_else(|| panic!("no card of {word}"))
}

fn line(c: &CandidateCard) -> &str {
    match c {
        CandidateCard::Char { line, .. } | CandidateCard::Word { line, .. } | CandidateCard::Line { line, .. } => line,
        CandidateCard::Looked(_) => panic!("{c:?}"),
    }
}

fn word_card(c: CandidateCard) -> WordCard {
    let CandidateCard::Word { card, .. } = c else { panic!("{c:?}") };
    card
}

#[test]
fn a_words_card_reads_it_as_the_bar_does_however_it_was_typed() {
    let each = |codes: Vec<i32>| move |e: &mut Engines<'_>, im: &str| drop(e.codes(im, &codes));
    let typed = |keys: &str| each(keys.chars().map(|c| c as i32).collect());
    let grouped = |first: i32, letters: &NineKeyLetters, keys: &str| {
        each(codes(letters, keys).into_iter().map(|c| first + c - letters.key('a' as u16) as i32).collect())
    };
    let zhuyin = "ㄧㄣㄏㄤ".chars().map(|c| ZhuyinKeys::symbol_code(c as u16).unwrap() as i32).collect();
    let glide = |e: &mut Engines<'_>, im: &str| {
        e.glided(im, "yinhang");
    };
    type Typing<'a> = (&'a str, &'a str, Box<dyn Fn(&mut Engines<'_>, &str) + 'a>);
    let rows: [Typing<'_>; 8] = [
        ("full", PINYIN, Box::new(typed("yinhang"))),
        ("简拼", PINYIN, Box::new(typed("yh"))),
        ("双拼", SHUANGPIN, Box::new(typed("ynhh"))),
        ("the nine keys", PINYIN, Box::new(each("9464264".chars().map(|c| pinyin_nine_key(c as u16)).collect()))),
        ("the 18 keys", PINYIN, Box::new(grouped(PINYIN_18.0, NineKeyLetters::g18(), "yinhang"))),
        ("双拼's 14 keys", SHUANGPIN, Box::new(grouped(SHUANGPIN_14.0, NineKeyLetters::g14(), "ynhh"))),
        ("zhuyin's keys", ZHUYIN, Box::new(each(zhuyin))),
        ("a glide", PINYIN, Box::new(glide)),
    ];
    for (which, im, typing) in rows {
        for style in STYLES {
            styled(world(), style).run(|e| {
                e.reset(im);
                typing(e, im);
                let c = card(e, im, "银行");
                let read = if style == ReadingStyle::Zhuyin || im == ZHUYIN && style == ReadingStyle::Off {
                    "ㄧㄣˊ ㄏㄤˊ"
                } else {
                    "yín háng"
                };
                assert_eq!(line(&c), read, "{which} {style:?}");
                if style != ReadingStyle::Off {
                    assert_eq!(asked(e, im, "银行").0.join(" "), read, "{which} {style:?}");
                }
                let c = word_card(c);
                assert_eq!((c.pinyin.join(" ").as_str(), c.zhuyin.join(" ").as_str()), ("yín háng", "ㄧㄣˊ ㄏㄤˊ"));
            });
        }
    }
}

#[test]
fn a_words_card_has_its_characters_rows_whose_cards_put_the_words_reading_first() {
    styled(world(), ReadingStyle::Off).run(|e| {
        for (keys, word, at, reading, others) in [
            ("yinhang", "银行", 1, "háng", ["xíng", "héng", "hàng"]),
            ("xingzou", "行走", 0, "xíng", ["háng", "héng", "hàng"]),
        ] {
            e.reset(PINYIN);
            e.keys(PINYIN, keys);
            let row = word_card(card(e, PINYIN, word)).rows.remove(at);
            assert_eq!((row.text.as_str(), row.pinyin.as_str(), row.radical.as_deref()), ("行", reading, Some("行")));
            let c = e.char_card_of("行", row.reading).unwrap();
            let rows: Vec<(&str, bool)> = c.readings.iter().map(|r| (r.pinyin.as_str(), r.in_word)).collect();
            let rest = others.map(|r| (r, false));
            assert_eq!(rows, [&[(reading, true)][..], &rest].concat(), "{word}");
        }
        let alone: Vec<String> = e.char_card_of("行", None).unwrap().readings.into_iter().map(|r| r.pinyin).collect();
        assert_eq!(alone, ["xíng", "háng", "héng", "hàng"]);
        assert!(e.char_card_of("银行", None).is_none());
    });
}

#[test]
fn a_characters_card_has_its_line_as_typed_and_read_by_its_text_in_a_table() {
    let nine: Vec<i32> =
        ['ㄏ', 'ㄤ'].map(|c| ZHUYIN_NINE.0 + GROUP_SYMBOLS.iter().position(|g| g.contains(c)).unwrap() as i32).to_vec();
    let keys = |s: &str| s.chars().map(|c| c as i32).collect::<Vec<_>>();
    let symbols: Vec<i32> = "ㄏㄤ".chars().map(|c| ZhuyinKeys::symbol_code(c as u16).unwrap() as i32).collect();
    styled(world(), ReadingStyle::Off).run(|e| {
        for (im, typed, word, read) in [
            (PINYIN, keys("xing"), "行", "xíng / háng…"),
            (PINYIN, keys("hang"), "行", "háng / xíng…"),
            (ZHUYIN, symbols.clone(), "行", "ㄏㄤˊ / ㄒㄧㄥˊ…"),
            (PINYIN, nine.clone(), "行", "ㄏㄤˊ / ㄒㄧㄥˊ…"),
            (WUBI, keys("vbg"), "好", "hǎo"),
        ] {
            e.reset(im);
            e.codes(im, &typed);
            let c = card(e, im, word);
            assert_eq!(line(&c), read, "{im} {word}");
            let CandidateCard::Char { card: c, .. } = c else { panic!("{c:?}") };
            assert_eq!((c.text.as_str(), c.readings[0].in_word), (word, true));
        }
    });
}

// 江 follows 银行, and 行 of several readings follows 江
#[test]
fn a_predictions_card_is_read_as_the_bar_reads_it() {
    for style in [ReadingStyle::Pinyin, ReadingStyle::Zhuyin] {
        styled(world(), style).run(|e| {
            e.keys(PINYIN, "yinhang");
            e.pick(PINYIN, "银行");
            e.pick(PINYIN, "江");
            let bar = asked(e, PINYIN, "行").0;
            let c = card(e, PINYIN, "行");
            assert!(line(&c).starts_with(&bar[0]) && bar.len() == 1, "{bar:?} {c:?}");
        });
    }
}

#[test]
fn a_word_typed_by_its_misreading_is_read_its_true_way() {
    for (style, read) in
        [(ReadingStyle::Off, "jué sè"), (ReadingStyle::Pinyin, "jué sè"), (ReadingStyle::Zhuyin, "ㄐㄩㄝˊ ㄙㄜˋ")]
    {
        styled(World::new(), style).run(|e| {
            e.keys(PINYIN, "jiaose");
            let c = card(e, PINYIN, "角色");
            assert_eq!(line(&c), read, "{style:?}");
            assert_eq!(word_card(c).rows[0].reading, Some(CardReading { syllable: ids("jue")[0], tone: Some(2) }));
        });
    }
}

#[test]
fn a_card_is_of_the_text_shown_and_of_han_characters_alone() {
    styled(world(), ReadingStyle::Off).run(|e| {
        let same = |_: &mut Engines<'_>, t: &str| t.to_string();
        assert!(e.card(PINYIN, 0, "银行", false, &same).is_none(), "nothing typed");
        e.keys(PINYIN, "yinhang");
        let at = e.at(PINYIN, "银行");
        assert!(e.card(PINYIN, at, "江", false, &same).is_none() && e.card(PINYIN, 99, "银行", false, &same).is_none());
        // 繁體 output
        assert!(e.card(PINYIN, at, "銀行", false, &same).is_none());
        let c = e.card(PINYIN, at, "銀行", false, &|_, t| t.replace('银', "銀")).unwrap();
        assert_eq!(line(&c), "yín háng");
        let c = word_card(c);
        assert_eq!((c.text.as_str(), c.rows[0].text.as_str(), c.rows[1].text.as_str()), ("銀行", "銀", "行"));
        e.reset(ENGLISH);
        let the = listed(&e.keys(ENGLISH, "the")).remove(0);
        assert!(e.card(ENGLISH, 0, &the, false, &same).is_none());
    });
}

#[test]
fn a_candidate_of_a_later_page_is_the_shown_pages() {
    let mut w = styled(world(), ReadingStyle::Off);
    w.settings.page_size = 1;
    w.run(|e| {
        e.keys(PINYIN, "yinhang");
        let second = e.listed(PINYIN).remove(1);
        e.press(PINYIN, event::PAGE_DOWN, 0);
        assert!(e.card(PINYIN, 0, &second, false, &|_, t| t.into()).is_none());
        assert!(e.card(PINYIN, 0, &second, true, &|_, t| t.into()).is_some());
    });
}

#[test]
fn more_than_eight_han_characters_have_their_line_alone_as_far_as_it_goes() {
    let (nine, eight) = ("银行银行银行银行银", "银行银行银行银行");
    let (mix, para) = ("银行OK银行银行银行", "银行".repeat(100));
    let mut w = styled(world(), ReadingStyle::Pinyin);
    let phrases = format!("nine,1={nine}\neight,1={eight}\nmix,1={mix}\npara,1={para}\n");
    w.additions = Some(Additions { phrases, ..Additions::default() });
    w.run(|e| {
        let mut of = |keys: &str, word: &str| {
            e.afresh(PINYIN, keys);
            (card(e, PINYIN, word), asked(e, PINYIN, word).0)
        };
        for (keys, word) in [("eight", eight), ("mix", mix)] {
            assert!(matches!(of(keys, word).0, CandidateCard::Word { .. }), "{word}");
        }
        let (c, bar) = of("nine", nine);
        assert_eq!(
            (line(&c), &c),
            (WordCard::line_of(nine, &bar).as_str(), &CandidateCard::Line { text: nine.into(), line: bar.join(" ") })
        );
        assert!(line(&c).starts_with("yín háng"));
        let (c, _) = of("para", &para);
        assert_eq!(line(&c), format!("{} …", vec!["yín háng"; WordCard::LINE_CHARS / 2].join(" ")));
    });
    for style in [ReadingStyle::Pinyin, ReadingStyle::Zhuyin] {
        // a sentence typed by the misreading is read on the bar as typed
        styled(World::new(), style).run(|e| {
            let sentence = "角色".repeat(33);
            e.keys(PINYIN, &"jiaose".repeat(33));
            let bar = asked(e, PINYIN, &sentence).0;
            assert_eq!(line(&card(e, PINYIN, &sentence)), format!("{} …", bar[..WordCard::LINE_CHARS].join(" ")));
        });
    }
}

// @Uat("PY-366")
#[test]
fn a_word_a_child_word_ends_is_read_er_apart_and_the_rest_keep_their_r() {
    let tones = [('女', "nv", 3), ('儿', "er", 2), ('小', "xiao", 3), ('孙', "sun", 1), ('哪', "na", 3)];
    let words = [("小女儿", "xiao nv er"), ("孙女儿", "sun nv er"), ("哪儿", "na er"), ("打小儿", "da xiao er")];
    let data = tones.iter().fold(Pinyin::new(), |d, &(c, s, t)| d.word(&c.to_string(), -5.0, s).tone(c, s, t));
    let data = words.iter().fold(data.word("打", -5.0, "da").tone('打', "da", 3), |d, &(w, r)| d.word(w, -3.0, r));
    styled(World::of(data.word("小儿", -3.0, "xiao er")), ReadingStyle::Pinyin).run(|e| {
        for (keys, word, want) in [
            ("xiaonver", "小女儿", "xiǎo nǚ ér"),
            ("xiaoer", "小儿", "xiǎo ér"),
            ("sunnver", "孙女儿", "sūn nǚ r"),
            ("naer", "哪儿", "nǎ r"),
            ("daxiaoer", "打小儿", "dǎ xiǎo r"),
        ] {
            e.reset(PINYIN);
            assert_eq!(above(&e.keys(PINYIN, keys), word).0.join(" "), want, "{word}");
        }
    });
}

#[test]
fn a_character_of_two_units_is_read_as_the_others_are() {
    let mut w = World::of(Pinyin::new().word("你", -2.0, "ni").word("𠮨", -9.0, "ya").tone('𠮨', "ya", 4));
    w.put(files::CHAIZI_DATA, "kouya\t𠮨\n".into());
    styled(w, ReadingStyle::Off).run(|e| assert_eq!(above(&e.keys(PINYIN, "ukouya"), "𠮨"), read(&["yà"])));
}

#[test]
fn a_words_card_counts_strokes_as_the_characters_own_card_does() {
    let mut w = styled(world(), ReadingStyle::Off);
    // the pack's order has one more than Unihan counts
    w.put(files::STROKE_DATA, strokes(&[("行", "psphhsz")]));
    w.run(|e| {
        let same = |_: &mut Engines<'_>, t: &str| t.to_string();
        e.keys(PINYIN, "yinhang");
        let at = e.at(PINYIN, "银行");
        let rows = word_card(e.card(PINYIN, at, "银行", false, &same).unwrap()).rows;
        assert_eq!(rows[1].strokes, Some(7));
    });
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Writing on a Chinese input method's keys and pad, its readings and its character's card.

use crate::char_readings::ReadingSource;
use crate::fixture::{Dir, Files, With, World, done, run, shown, strings, words};
use youmo_engine::handwriting::InkReading;
use youmo_engine::handwriting::session::NO_PIECE;
use youmo_engine::learn::control::learning_op::{CandidateAct, MenuItem};
use youmo_engine::pinyin::{NineKeyLetters, syllables};
use youmo_engine::reading::{CandidateCard, ReadingStyle};
use youmo_engine::runtime::UserWordKind;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::{ENGLISH, PINYIN, SHUANGPIN, T9};
use youmo_engine::runtime::keyboard::{INK, RECALL, event};
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::session::{Action, Offer, Snapshot};
use youmo_engine::text::{lossy, u16s};

/// The pad's reading of [piece], every text scored alike.
pub fn ink(piece: i32, texts: &[&str]) -> Action {
    let texts: Vec<_> = texts.iter().map(|t| u16s(t)).collect();
    let scores = vec![0.0; texts.len()];
    Action::Ink { piece, reading: Some(InkReading::new(texts, scores)) }
}

impl World<'_, '_> {
    pub fn write_in(&mut self, im: &str, piece: i32, texts: &[&str]) -> Snapshot {
        self.engines.on_event(im, event::CHAR, INK, true, Some(&ink(piece, texts)))
    }

    fn write(&mut self, piece: i32, texts: &[&str]) -> Snapshot {
        self.write_in(PINYIN, piece, texts)
    }

    /// [first] then [second] written and their sentence picked.
    fn written(&mut self, piece: i32, first: &str, second: &str) {
        self.afresh(PINYIN);
        self.write(piece, &[first]);
        self.write(piece + 1, &[second]);
        assert_eq!(self.pick(PINYIN, 0), format!("{first}{second}"));
    }
}

#[test]
fn what_is_written_is_read_after_the_text_before_and_picked() {
    run(&Files::default(), With::default(), |w| {
        w.reset(PINYIN);
        w.context(PINYIN, "好");
        assert_eq!(lossy(&w.write(0, &["你", "拟"]).preedit), "拟");
        assert_eq!(w.all(PINYIN), ["拟", "你"]);
        assert_eq!(w.pick(PINYIN, 1), "你");
        assert_eq!(w.engines.ink_ended(), 0);
    });
}

#[test]
fn characters_written_together_are_one_sentence_put_in_by_space() {
    run(&Files::default(), With::default(), |w| {
        w.write(0, &["好"]);
        let two = w.write(1, &["你", "拟"]);
        assert_eq!((lossy(&two.commit), lossy(&two.preedit)), ("".into(), "好拟".into()));
        assert_eq!(w.engines.ink_ended(), NO_PIECE);
        assert_eq!(lossy(&w.event(PINYIN, event::CHAR, ' ' as i32).commit), "好拟");
        assert_eq!(w.engines.ink_ended(), 1);
        assert_eq!(lossy(&w.keys(PINYIN, "ni").preedit), "ni");
    });
}

// the field left or the cursor moved puts it in; 清除 and Escape do not
#[test]
fn a_reset_puts_what_is_written_in_a_drop_or_escape_does_not() {
    run(&Files::default(), With::default(), |w| {
        w.write(0, &["好"]);
        assert_eq!(lossy(&w.reset(PINYIN).commit), "好");
        for (piece, e, arg) in [(1, event::RESET, event::RESET_DROP), (2, event::ESCAPE, 0)] {
            w.write(piece, &["好"]);
            let s = w.event(PINYIN, e, arg);
            assert!(s.commit.is_empty() && s.preedit.is_empty(), "{e}");
            assert!(w.reset(PINYIN).commit.is_empty());
        }
    });
}

#[test]
fn a_letter_after_the_writing_and_a_stroke_after_the_letters_put_in_what_was_there() {
    run(&Files::default(), With::default(), |w| {
        w.write_in(SHUANGPIN, 0, &["好"]);
        let s = w.event(SHUANGPIN, event::CHAR, 'n' as i32);
        assert!(lossy(&s.commit) == "好" && !s.preedit.is_empty());
        let first = w.keys(PINYIN, "ni").candidates[0].clone();
        let s = w.write(1, &["人"]);
        assert_eq!((&s.commit, lossy(&s.preedit)), (&first, "人".to_string()));
        // told again as sent: shown already, it is not written twice
        w.engines.ink_sent(&ink(1, &["人"]), PINYIN);
        assert_eq!(lossy(&w.event(PINYIN, event::CHAR, ' ' as i32).commit), "人");
    });
}

#[test]
fn a_piece_held_with_no_key_is_shown_with_the_next() {
    let next = Action::Ink { piece: NO_PIECE, reading: None };
    run(&Files::default(), With::default(), |w| {
        w.engines.ink(&ink(0, &["好"]), false, PINYIN);
        let s = w.engines.on_event(PINYIN, event::CHAR, INK, true, Some(&next));
        assert_eq!(lossy(&s.preedit), "好");
        // English is written on by none: not held for pinyin's writing either
        w.engines.ink(&ink(1, &["你"]), false, ENGLISH);
        let s = w.engines.on_event(PINYIN, event::CHAR, INK, true, Some(&next));
        assert_eq!(lossy(&s.preedit), "好");
        // one sent that the session never took is held as well
        w.engines.ink_sent(&ink(2, &["拟"]), PINYIN);
        let s = w.engines.on_event(PINYIN, event::CHAR, INK, true, Some(&next));
        assert_eq!(lossy(&s.preedit), "好拟");
    });
}

#[test]
fn a_key_typed_and_deleted_on_a_grouped_keyboard_then_written() {
    for (im, key) in [(T9, '6' as i32), (PINYIN, i32::from(NineKeyLetters::g14().key('n' as u16)))] {
        run(&Files::default(), With::default(), |w| {
            w.event(im, event::CHAR, key);
            w.event(im, event::BACKSPACE, 0);
            let s = w.write_in(im, 0, &["主"]);
            assert_eq!((lossy(&s.commit), lossy(&s.preedit)), (String::new(), "主".into()), "{im}");
        });
    }
}

#[test]
fn a_sentence_written_twice_is_the_users_word_and_moves_no_pinyin_order() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        let before = w.offered(PINYIN, "ni");
        (0..2).for_each(|n| w.written(2 * n, "好", "拟"));
        assert_eq!(w.words(UserWordKind::Learned), ["好拟"]);
        w.afresh(PINYIN);
        assert_eq!(w.offered(PINYIN, "haoni")[0], "好拟");
        assert!(w.offered(PINYIN, "hn").contains(&"好拟".to_string()));
        assert_eq!(w.offered(PINYIN, "ni"), before);
    });
}

#[test]
fn a_sentence_written_and_deleted_at_once_is_not_learned_one_typed_after_is() {
    for (typed_after, learned) in [(false, false), (true, true)] {
        let dir = Dir::new();
        run(&Files::default(), With::dir(&dir), |w| {
            for n in 0..2 {
                w.written(2 * n, "好", "拟");
                if typed_after {
                    w.keys(PINYIN, "hao");
                    w.pick(PINYIN, 0);
                }
                (0..if typed_after { 1 } else { 2 }).for_each(|_| drop(w.event(PINYIN, event::BACKSPACE, 0)));
            }
            w.afresh(PINYIN);
            assert_eq!(w.words(UserWordKind::Learned).contains(&"好拟".to_string()), learned);
        });
    }
}

// each makes the sessions anew: a late reading of what was already put in is not shown
#[test]
fn a_piece_put_in_stays_ended_when_the_sessions_are_made_again() {
    let remakes: [fn(&mut World<'_, '_>); 2] = [
        |w| assert!(w.engines.add_word("你好", "ni hao")),
        |w| {
            let own = ["abcd", "efgh", "ijkl", "mnop", "qrst", "uvwx", "yz"].map(String::from).into();
            w.engines.set_settings(EngineSettings { own_keys: Some(own), ..shown() });
        },
    ];
    for remake in remakes {
        run(&Files::default(), With::default(), |w| {
            w.write(0, &["好"]);
            w.write(1, &["你"]);
            w.event(PINYIN, event::CHAR, ' ' as i32);
            remake(w);
            assert_eq!(w.engines.ink_ended(), 1);
            assert!(w.write(1, &["好"]).preedit.is_empty());
            assert_eq!(lossy(&w.write(2, &["好"]).preedit), "好");
        });
    }
}

// 好 written and picked: 拟 may follow it
fn after_hao(w: &mut World<'_, '_>) -> Vec<String> {
    w.reset(PINYIN);
    let piece = w.engines.ink_ended() + 1;
    w.write(piece, &["好"]);
    strings(&w.event(PINYIN, event::PICK, 0).candidates)
}

#[test]
fn what_follows_a_written_character_is_turned_off_and_taken_back_as_in_pinyin() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        assert_eq!(after_hao(w), ["拟"]);
        assert!(w.menu(PINYIN, "拟").items.contains(&MenuItem::NoPredict));
        let token = done(w.press(PINYIN, CandidateAct::NoPredict, "拟"));
        assert!(w.again(PINYIN).is_empty());
        w.undo(PINYIN, token);
        assert_eq!(w.again(PINYIN), ["拟"]);
        done(w.press(PINYIN, CandidateAct::NoPredict, "拟"));
        assert!(after_hao(w).is_empty());
    });
}

#[test]
fn what_follows_a_written_character_is_forgotten_and_blocked_for_pinyin_too() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        // 拟 pinned under ni: a block takes the pin with it
        w.keys(PINYIN, "ni");
        w.press(PINYIN, CandidateAct::Pin, "拟");
        after_hao(w);
        assert_eq!(w.pick(PINYIN, 0), "拟");
        after_hao(w);
        assert!(w.engines.offers(PINYIN, 0).has(Offer::Forget));
        w.event(PINYIN, event::FORGET, 0);
        assert!(!w.engines.offers(PINYIN, 0).has(Offer::Forget));
        assert!(w.engines.offers(PINYIN, 0).has(Offer::Block));
        w.event(PINYIN, event::BLOCK, 0);
        assert_eq!(w.offered(PINYIN, "ni"), ["你"]);
        assert_eq!(w.words(UserWordKind::Blocked), ["拟"]);
        assert_eq!(w.overview().pinned, 0);
        // blocked with habits off as well
        w.engines.set_use_habits(false);
        assert_eq!(w.offered(PINYIN, "ni"), ["你"]);
    });
}

#[test]
fn what_is_written_stays_through_an_undo() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        w.write(0, &["拟"]);
        assert_eq!(w.pick(PINYIN, 0), "拟");
        w.reset(PINYIN);
        assert_eq!(lossy(&w.write(1, &["拟"]).preedit), "拟");
        let ended = w.engines.ink_ended();
        let token = done(w.press(PINYIN, CandidateAct::Delete, "拟"));
        w.undo(PINYIN, token);
        assert_eq!(w.again(PINYIN), ["拟"]);
        assert_eq!(w.engines.ink_ended(), ended);
    });
}

// @Uat("HW-31")
#[test]
fn a_written_character_blocked_is_back_once_the_block_is_undone() {
    run(&Files::default(), With::default(), |w| {
        let both = strings(&w.write(0, &["拟", "你"]).candidates);
        assert_eq!(both.len(), 2);
        let token = done(w.press(PINYIN, CandidateAct::Block, "拟"));
        assert_eq!(w.again(PINYIN), ["你"]);
        w.undo(PINYIN, token);
        assert_eq!(w.again(PINYIN), both);
        // unblocked on the list of blocked words, then written anew
        done(w.press(PINYIN, CandidateAct::Block, "拟"));
        w.reset(PINYIN);
        let blocked = w.engines.user_words(UserWordKind::Blocked);
        w.engines.remove_words(&blocked);
        assert_eq!(strings(&w.write(1, &["拟", "你"]).candidates), both);
    });
}

// what offers 固定首位 is what shows, not whether anything was ever written
#[test]
fn pinyins_own_candidates_offer_pinning_after_writing_handwritings_do_not() {
    run(&Files::default(), With::default(), |w| {
        w.write(0, &["好", "拟"]);
        assert!(!w.engines.offers(PINYIN, 1).has(Offer::Pin));
        w.pick(PINYIN, 0);
        w.reset(PINYIN);
        w.keys(PINYIN, "ni");
        assert!(w.engines.offers(PINYIN, 1).has(Offer::Pin));
        let readings = w.glided(PINYIN, "ni");
        assert!(!readings.candidates.is_empty(), "a glide is still read under the ink");
    });
}

/// 行 (xíng, háng, héng, hàng), 银 and 江, with 银行 and 江's parts and strokes.
pub fn readings() -> Files {
    let mut b = words(&[("行", -2.0, "xing"), ("银", -3.0, "yin"), ("江", -3.0, "jiang"), ("银行", -3.0, "yin hang")]);
    b.entry("行", crate::fixture::ids("hang"), 0.0, 0).unwrap();
    b.model.ngram(&["行", "江"], -0.5, 0.0).unwrap();
    for (c, source, syllable, tone) in [
        ('行', ReadingSource::Pinlu, "xing", 2),
        ('行', ReadingSource::Pinlu, "hang", 2),
        ('行', ReadingSource::Tghz, "hang", 2),
        ('行', ReadingSource::Tghz, "heng", 2),
        ('行', ReadingSource::Tghz, "xing", 2),
        ('银', ReadingSource::Tghz, "yin", 2),
        ('江', ReadingSource::Mandarin, "jiang", 1),
    ] {
        let id = syllables().id(syllable);
        b.readings.add(source, c as i32, id, tone);
        b.char_tone(c as i32, id, tone).unwrap();
    }
    b.word_tones("银行", crate::fixture::ids("yin hang"), vec![2, 2]).unwrap();
    let mut f = Files::default();
    f.pinyin(b);
    f.put(files::STROKE_DATA, crate::fixture::strokes(&[("行", "ppshhz"), ("江", "nnhhsh")]));
    f.put(files::CHAIZI_DATA, "shuigong\t江\nchichu\t行\n");
    f
}

fn reading(style: ReadingStyle) -> With<'static> {
    With::settings(EngineSettings { candidate_reading: style, ..shown() })
}

#[test]
fn a_written_character_shows_all_its_readings_the_words_first() {
    run(&readings(), reading(ReadingStyle::Pinyin), |w| {
        let one = w.write(0, &["行", "江"]);
        assert_eq!(strings(&one.candidates), ["行", "江"]);
        assert_eq!(one.readings.iter().map(|r| strings(r)).collect::<Vec<_>>(), [["xíng/háng…"], ["jiāng"]]);
        assert_eq!(strings(&w.engines.candidates(PINYIN, 0, 1)[0].readings), ["xíng/háng…"]);
        // what may follow, and 行 typed or looked up after, show one
        let next = w.event(PINYIN, event::PICK, 0);
        assert_eq!(strings(&next.candidates), ["江"]);
        assert_eq!(strings(&next.readings[0]), ["jiāng"]);
        for keys in ["xing", "uppshhz"] {
            w.reset(PINYIN);
            let s = w.keys(PINYIN, keys);
            let at = strings(&s.candidates).iter().position(|t| t == "行").unwrap();
            assert_eq!(strings(&s.readings[at]), ["xíng"], "{keys}");
        }
    });
    run(&readings(), reading(ReadingStyle::Zhuyin), |w| {
        w.write(0, &["银"]);
        let two = w.write(1, &["行"]);
        assert_eq!(lossy(&two.preedit), "银行");
        assert_eq!(strings(&two.readings[0]), ["ㄏㄤˊ/ㄒㄧㄥˊ…"]);
    });
}

#[test]
fn a_polyphone_by_its_parts_is_read_after_what_was_put_before_it() {
    run(&readings(), reading(ReadingStyle::Pinyin), |w| {
        let first = |s: &Snapshot| {
            let at = strings(&s.candidates).iter().position(|t| t == "行").unwrap();
            strings(&s.readings[at])[0].clone()
        };
        assert!(first(&w.keys(PINYIN, "uchichu")).starts_with("xíng"));
        w.reset(PINYIN);
        w.keys(PINYIN, "yinuchichu");
        let at = w.at(PINYIN, "银");
        let after = w.event(PINYIN, event::PICK, at);
        assert!(first(&after).starts_with("háng"), "{:?}", first(&after));
    });
}

#[test]
fn readings_turned_on_keep_what_is_written_another_setting_does_not() {
    run(&readings(), With::default(), |w| {
        assert!(w.write(0, &["银"]).readings.is_empty());
        assert!(w.engines.candidates(PINYIN, 0, 1)[0].readings.is_empty());
        w.write(1, &["行"]);
        let on = EngineSettings { candidate_reading: ReadingStyle::Pinyin, ..shown() };
        w.engines.set_settings(on.clone());
        let again = w.event(PINYIN, event::CHAR, RECALL);
        assert_eq!(lossy(&again.preedit), "银行");
        assert_eq!(strings(&again.readings[0]), ["háng/xíng…"]);
        w.engines.set_settings(EngineSettings { page_size: on.page_size + 1, ..on });
        assert!(w.event(PINYIN, event::CHAR, RECALL).preedit.is_empty());
    });
}

impl World<'_, '_> {
    /// The card shown at once of [text] at [index], of the page shown if [paged].
    fn looked(&mut self, index: i32, text: &str, paged: bool) -> Option<(Vec<String>, Option<i32>)> {
        match self.engines.card(PINYIN, index, text, paged, &|_, t| t.to_string()) {
            Some(CandidateCard::Looked(c)) => Some((c.readings.iter().map(|r| r.pinyin.clone()).collect(), c.strokes)),
            _ => None,
        }
    }
}

#[test]
fn a_written_character_or_one_looked_up_has_its_card_at_once() {
    run(&readings(), With::default(), |w| {
        w.write(0, &["银"]);
        w.write(1, &["行", "江"]);
        let heard = ["háng", "xíng", "héng"].map(String::from).to_vec();
        assert_eq!(w.looked(0, "行", false), Some((heard, Some(6))));
        assert_eq!(w.looked(0, "江", false), None, "not the candidate there");
        assert_eq!(w.looked(5, "行", false), None);
        w.reset(PINYIN);
        w.write(2, &["行"]);
        w.pick(PINYIN, 0);
        let next = w.all(PINYIN)[0].clone();
        let card = w.engines.card(PINYIN, 0, &next, false, &|_, t| t.to_string());
        assert!(matches!(card, Some(CandidateCard::Char { .. })), "what may follow: a tap away, {card:?}");
        for (keys, text, at_once) in [("ushuigong", "江", true), ("upps", "行", true), ("xing", "行", false)] {
            w.reset(PINYIN);
            w.keys(PINYIN, keys);
            let at = w.at(PINYIN, text);
            assert_eq!(w.looked(at, text, false).is_some(), at_once, "{keys}");
            assert!(w.engines.card(PINYIN, at, text, false, &|_, t| t.to_string()).is_some());
        }
    });
}

#[test]
fn a_card_on_the_second_page_is_of_its_character() {
    run(&readings(), With::settings(EngineSettings { page_size: 1, ..shown() }), |w| {
        w.write(0, &["行", "江"]);
        assert_eq!(strings(&w.event(PINYIN, event::PAGE_DOWN, 0).candidates), ["江"]);
        assert!(w.looked(0, "江", true).is_some());
        assert_eq!(w.looked(0, "江", false), None);
        assert_eq!(w.looked(0, "行", true), None);
    });
}

#[test]
fn a_card_goes_by_the_text_as_shown_and_a_letter_has_none() {
    run(&readings(), With::default(), |w| {
        w.write(0, &["银"]);
        assert!(w.engines.card(PINYIN, 0, "銀", false, &|_, t| t.to_string()).is_none());
        let card = w.engines.card(PINYIN, 0, "銀", false, &|_, t| t.replace('银', "銀"));
        assert!(matches!(card, Some(CandidateCard::Looked(c)) if c.text == "銀"));
        w.pick(PINYIN, 0);
        w.reset(PINYIN);
        w.write(1, &["a"]);
        assert!(w.engines.card(PINYIN, 0, "a", false, &|_, t| t.to_string()).is_none());
    });
}

// a character the dictionary has and the model has not, alone and in a word the model has
// @Uat("HW-19")
#[test]
fn a_written_character_past_the_model_is_blocked_alone_and_in_a_word() {
    let mut b = crate::fixture::pinyin();
    b.model.unigram("忐好", -3.0, 0.0).unwrap();
    b.entry("忐", crate::fixture::ids("tan"), 0.0, 0).unwrap();
    b.entry("忐好", crate::fixture::ids("tan hao"), 0.0, 0).unwrap();
    b.char_tone('忐' as i32, syllables().id("tan"), 3).unwrap();
    let mut f = Files::default();
    f.pinyin(b);
    run(&f, With::default(), |w| {
        let both = strings(&w.write(0, &["忐", "你"]).candidates);
        assert_eq!(both.len(), 2, "{both:?}");
        done(w.press(PINYIN, CandidateAct::Block, "忐"));
        assert_eq!(w.again(PINYIN), ["你"]);
        let word = strings(&w.write(1, &["好"]).candidates);
        assert!(!word.iter().any(|t| t.contains('忐')), "{word:?}");
        w.reset(PINYIN);
        let blocked = w.engines.user_words(UserWordKind::Blocked);
        w.engines.remove_words(&blocked);
        let again = strings(&w.write(2, &["忐", "你"]).candidates);
        assert_eq!(again.len(), 2, "{again:?}");
    });
}

fn no_predictions() -> With<'static> {
    With::settings(EngineSettings { prediction: false, ..shown() })
}

// @Uat("HW-23")
#[test]
fn a_mark_typed_after_a_written_sentence_is_the_first_its_backspaces_take() {
    for mark in [',', ' '] {
        for (backspaces, learned) in [(2, true), (3, false)] {
            let dir = Dir::new();
            run(&Files::default(), With { dir: Some(&dir), ..no_predictions() }, |w| {
                for n in 0..2 {
                    w.written(2 * n, "好", "拟");
                    assert!(!w.event(PINYIN, event::CHAR, mark as i32).handled);
                    (0..backspaces).for_each(|_| drop(w.event(PINYIN, event::BACKSPACE, 0)));
                }
                w.afresh(PINYIN);
                // three take the whole sentence: in doubt it may stay, never is one still there taken back
                let words = w.words(UserWordKind::Learned);
                assert!(words == ["好拟"] || !learned && words.is_empty(), "{mark:?} {backspaces}: {words:?}");
            });
        }
    }
}

// 拟 goes before 你 only right after 好
// @Uat("HW-23")
#[test]
fn what_comes_after_a_deleted_character_or_a_mark_is_not_read_after_what_was_before() {
    let gone: [(i32, i32); 2] = [(event::BACKSPACE, 0), (event::CHAR, ',' as i32)];
    for (e, arg) in gone {
        for with in [With::default, no_predictions] {
            // typed, then written
            run(&Files::default(), with(), |w| {
                w.picked(PINYIN, "hao", "好");
                w.event(PINYIN, e, arg);
                assert_eq!(strings(&w.write(0, &["你", "拟"]).candidates), ["你", "拟"], "typed, {e}");
            });
            // written, then typed or written
            for typed in [true, false] {
                run(&Files::default(), with(), |w| {
                    w.afresh(PINYIN);
                    w.write(0, &["好"]);
                    assert_eq!(w.pick(PINYIN, 0), "好");
                    w.event(PINYIN, e, arg);
                    let s = if typed { w.keys(PINYIN, "ni") } else { w.write(1, &["你", "拟"]) };
                    assert_eq!(strings(&s.candidates), ["你", "拟"], "written, {e}, {typed}");
                });
            }
        }
        // the mark itself puts the pinyin in
        run(&Files::default(), With::default(), |w| {
            w.afresh(PINYIN);
            w.keys(PINYIN, "hao");
            assert_eq!(lossy(&w.event(PINYIN, event::CHAR, ',' as i32).commit), "好");
            assert_eq!(strings(&w.write(0, &["你", "拟"]).candidates), ["你", "拟"]);
        });
    }
    // one of two deleted: what is left is still before
    run(&Files::default(), With::default(), |w| {
        w.picked(PINYIN, "hao", "好");
        w.keys(PINYIN, "ni");
        let at = w.at(PINYIN, "你");
        w.pick(PINYIN, at);
        w.event(PINYIN, event::BACKSPACE, 0);
        assert_eq!(strings(&w.write(0, &["你", "拟"]).candidates), ["拟", "你"]);
    });
    // a keypad's digit, which the app takes for itself
    run(&Files::default(), no_predictions(), |w| {
        w.picked(PINYIN, "hao", "好");
        w.event(PINYIN, event::KEYPAD, '1' as i32);
        assert_eq!(strings(&w.write(0, &["你", "拟"]).candidates), ["你", "拟"]);
    });
}

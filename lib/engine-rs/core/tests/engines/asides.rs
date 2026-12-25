// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What is offered beside the words: emoji, characters by their parts (拆字) and the built-in and own phrases.

use crate::fixture::{Dir, Files, With, World, done, record, run, shown, strings, words};
use crate::ink::readings;
use youmo_engine::learn::control::LearningOp;
use youmo_engine::learn::control::backup_ops::BackupOp;
use youmo_engine::learn::control::learning_op::{CandidateAct, MenuItem};
use youmo_engine::pinyin::{CHAIZI, NineKeyLetters, ShuangpinScheme, syllables};
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::{self, PINYIN, SHUANGPIN, WUBI};
use youmo_engine::runtime::keyboard::{
    self, CHAIZI_KEYBOARDS, CHAIZI_U, CUSTOM_BLOCK, G14_FIRST, G18_FIRST, PINYIN_18, SHUANGPIN_14, SHUANGPIN_OWN, event,
};
use youmo_engine::runtime::lexicon::Additions;
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::runtime::{UserWord, UserWordKind};
use youmo_engine::session::Snapshot;
use youmo_engine::text::{lossy, u16s};

fn with_emoji(lines: &str) -> Files {
    let mut f = Files::default();
    f.put(files::EMOJI_DATA, lines);
    f
}

fn with_parts(lines: &str) -> Files {
    let mut f = Files::default();
    f.put(files::CHAIZI_DATA, lines);
    f
}

fn blocked(w: &mut World<'_, '_>) -> Vec<(String, String)> {
    let words: Vec<UserWord> = w.engines.user_words(UserWordKind::Blocked);
    words.iter().map(|w| (lossy(&w.text), lossy(&w.pinyin))).collect()
}

fn has(list: &[String], text: &str) -> bool {
    list.iter().any(|t| t == text)
}

#[test]
fn pinyin_and_the_tables_offer_a_words_emoji_till_turned_off() {
    run(&with_emoji("好\t👌 👍\n"), With::default(), |w| {
        assert_eq!(w.offered(PINYIN, "hao"), ["好", "👌", "👍"]);
        assert_eq!(w.offered(WUBI, "vbg"), ["好", "妤", "👌", "👍"]);
        w.engines.set_settings(EngineSettings { emoji: false, ..shown() });
        assert_eq!(w.offered(WUBI, "vbg"), ["好", "妤"]);
        assert_eq!(w.offered(PINYIN, "hao"), ["好"]);
    });
}

#[test]
fn what_the_phone_cannot_draw_is_not_offered() {
    let mut f = with_emoji("好\t👌 👍\n");
    f.put(files::CHAIZI_DATA, "nvzi\t好 妤\n");
    let with = With { draws: Some((|e| e != "👌", |t| t != "妤")), ..With::default() };
    run(&f, with, |w| {
        assert_eq!(w.offered(PINYIN, "hao"), ["好", "👍"]);
        let parts = w.offered(PINYIN, "unvzi");
        assert!(has(&parts, "好") && !has(&parts, "妤"), "{parts:?}");
        let keyed = w.u(0, "nvzi");
        assert!(has(&strings(&keyed.candidates), "好") && !has(&strings(&keyed.candidates), "妤"), "{keyed:?}");
    });
}

#[test]
fn a_symbol_the_phone_cannot_draw_is_not_offered() {
    let mut f = Files::default();
    f.pinyin(words(&[("箭头", -2.0, "jian tou")]));
    let settings = || EngineSettings { symbols: true, ..shown() };
    let all = run(&f, With::settings(settings()), |w| w.offered(PINYIN, "jiantou"));
    assert!(has(&all, "→") && has(&all, "←"), "{all:?}");
    let with = With { draws: Some((|_| true, |t| t != "→")), ..With::settings(settings()) };
    let drawn = run(&f, with, |w| w.offered(PINYIN, "jiantou"));
    assert!(!has(&drawn, "→") && has(&drawn, "←"), "{drawn:?}");
}

#[test]
fn a_missing_file_is_told_once_and_leaves_the_words() {
    let f = Files::default().without(files::EMOJI_DATA).without(files::CHAIZI_DATA);
    run(&f, With::default(), |w| {
        assert_eq!(w.offered(PINYIN, "hao"), ["好"]);
        w.offered(PINYIN, "hao");
        assert_eq!(w.missing().iter().filter(|e| e.contains(files::EMOJI_DATA)).count(), 1);
        assert!(!has(&w.offered(PINYIN, "unvzi"), "妤"));
        w.offered(PINYIN, "unvzi");
        assert_eq!(w.missing().iter().filter(|e| e.contains(files::CHAIZI_DATA)).count(), 1);
    });
}

// 👍🏻 is two code points read by one syllable, 😃 one read by two
#[test]
fn an_emoji_is_blocked_in_its_words_reading_whatever_its_length_till_unblocked() {
    let files = with_emoji("好\t👌 👍🏻\n你好\t😃\n");
    for (keys, emoji, reading) in [("hao", "👌", "hao"), ("hao", "👍🏻", "hao"), ("nihao", "😃", "ni hao")] {
        let (dir, elsewhere, imported) = (Dir::new(), Dir::new(), Dir::new());
        let one = || vec![(emoji.to_string(), reading.to_string())];
        let (backup, lines) = run(&files, With::dir(&dir), |w| {
            w.keys(PINYIN, keys);
            assert!(w.menu(PINYIN, emoji).items.contains(&MenuItem::Block));
            let token = done(w.press(PINYIN, CandidateAct::Block, emoji));
            assert!(!has(&w.all(PINYIN), emoji));
            assert_eq!(blocked(w), one());
            w.undo(PINYIN, token);
            assert!(blocked(w).is_empty());
            assert!(has(&w.offered(PINYIN, keys), emoji));
            w.keys(PINYIN, keys);
            let at = w.at(PINYIN, emoji);
            w.event(PINYIN, event::BLOCK, at);
            assert!(!has(&w.offered(PINYIN, keys), emoji));
            (w.backup(BackupOp::Copy).bytes.unwrap(), w.engines.export_words())
        });
        run(&files, With::dir(&dir), |w| {
            assert!(!has(&w.offered(PINYIN, keys), emoji), "{emoji} after a restart");
            let listed = w.engines.user_words(UserWordKind::Blocked);
            let token = done(w.engines.apply(None, &LearningOp::RemoveWords(listed)));
            assert!(has(&w.offered(PINYIN, keys), emoji));
            w.undo(PINYIN, token);
            assert_eq!(blocked(w), one());
            assert!(!has(&w.offered(PINYIN, keys), emoji));
        });
        run(&files, With::dir(&elsewhere), |w| {
            w.backup(BackupOp::Restore(backup));
            assert!(!has(&w.offered(PINYIN, keys), emoji), "{emoji} from a backup");
        });
        run(&files, With::dir(&imported), |w| {
            assert_eq!(w.engines.import_words(&lines, "").blocked, 1);
            assert_eq!(blocked(w), one());
            assert!(!has(&w.offered(PINYIN, keys), emoji), "{emoji} from the text export");
        });
    }
}

#[test]
fn a_character_by_its_parts_is_offered_after_u_till_turned_off_and_blocked_as_it_reads() {
    let dir = Dir::new();
    let files = with_parts("nvzi\t好 妤\n");
    run(&files, With::dir(&dir), |w| {
        assert_eq!(w.offered(PINYIN, "unvzi")[..2], ["好", "妤"]);
        w.keys(PINYIN, "unvzi");
        assert!(w.menu(PINYIN, "好").items.contains(&MenuItem::Block));
        done(w.press(PINYIN, CandidateAct::Block, "好"));
        assert_eq!(blocked(w), [("好".to_string(), "hao".to_string())]);
    });
    run(&files, With::dir(&dir), |w| {
        assert!(!has(&w.offered(PINYIN, "unvzi"), "好"));
        let listed = w.engines.user_words(UserWordKind::Blocked);
        w.engines.remove_words(&listed);
        assert!(has(&w.offered(PINYIN, "unvzi"), "好"));
        w.engines.set_settings(EngineSettings { chaizi: false, ..shown() });
        assert!(!has(&w.offered(PINYIN, "unvzi"), "妤"));
        // no capital U for it either: 双拼's U is the letter
        assert!(!has(&w.offered(SHUANGPIN, "Unvzi"), "妤"));
    });
}

// 行 reads xing before hang; after 银 it reads hang
#[test]
fn a_polyphone_by_its_parts_is_blocked_in_the_reading_shown() {
    let files = readings();
    let first = ("uchichu", None, "xing", "hang");
    let after_yin = ("yinuchichu", Some("银"), "hang", "xing");
    for (keys, picked, reading, other) in [first, after_yin] {
        run(&files, With::default(), |w| {
            w.keys(PINYIN, keys);
            if let Some(text) = picked {
                let at = w.at(PINYIN, text);
                w.event(PINYIN, event::PICK, at);
            }
            done(w.press(PINYIN, CandidateAct::Block, "行"));
            assert_eq!(blocked(w), [("行".to_string(), reading.to_string())]);
            if picked.is_none() {
                assert!(!has(&w.offered(PINYIN, keys), "行"));
            }
            assert!(!has(&w.offered(PINYIN, reading), "行"));
            assert!(has(&w.offered(PINYIN, other), "行"), "still typed {other}");
        });
    }
}

// 拆字 typed on the grouped keyboards: the keyboard's own U, then the parts' keys
struct Board {
    session: &'static str,
    im: &'static str,
    codes: fn(&str) -> Vec<i32>,
}

// 自然码's keys of [spelling], three letters a part
fn shuangpin(spelling: &str) -> String {
    let scheme = ShuangpinScheme::named("ZIRANMA").unwrap();
    let parts = spelling.as_bytes().chunks(3).map(|c| std::str::from_utf8(c).unwrap());
    parts.map(|s| scheme.encode(syllables().id(s)).unwrap()).collect()
}

fn typings(letters: &NineKeyLetters, keys: &str) -> Vec<i32> {
    letters.typings(&u16s(keys))[0].iter().map(|&c| i32::from(c)).collect()
}

const BOARDS: [Board; 6] = [
    Board {
        session: im::T9,
        im: PINYIN,
        codes: |s| {
            typings(NineKeyLetters::standard(), s).iter().map(|&d| keyboard::pinyin_nine_key(d as u16)).collect()
        },
    },
    Board { session: im::PINYIN_KEYS, im: PINYIN, codes: |s| typings(NineKeyLetters::g14(), s) },
    Board {
        session: im::PINYIN_KEYS18,
        im: PINYIN,
        codes: |s| typings(NineKeyLetters::g18(), s).iter().map(|c| c - G18_FIRST + PINYIN_18.0).collect(),
    },
    Board { session: im::SHUANGPIN_KEYS18, im: SHUANGPIN, codes: |s| typings(NineKeyLetters::g18(), &shuangpin(s)) },
    Board {
        session: im::SHUANGPIN_KEYS14,
        im: SHUANGPIN,
        codes: |s| {
            typings(NineKeyLetters::g14(), &shuangpin(s)).iter().map(|c| c - G14_FIRST + SHUANGPIN_14.0).collect()
        },
    },
    Board { session: im::SHUANGPIN_NINE, im: SHUANGPIN, codes: |s| typings(NineKeyLetters::nine_sp(), &shuangpin(s)) },
];

impl World<'_, '_> {
    fn press_keys(&mut self, im: &str, codes: &[i32]) -> Snapshot {
        codes.iter().map(|&c| self.event(im, event::CHAR, c)).last().unwrap()
    }

    /// The U of the [board]th of [BOARDS], then [keys] on it.
    fn u(&mut self, board: usize, keys: &str) -> Snapshot {
        let b = &BOARDS[board];
        self.reset(b.im);
        let at = CHAIZI_KEYBOARDS.iter().position(|(s, _)| *s == b.session).unwrap();
        let u = self.event(b.im, event::CHAR, CHAIZI_U.0 + at as i32);
        if keys.is_empty() { u } else { self.press_keys(b.im, &(b.codes)(keys)) }
    }
}

// the marker the U is kept as, shown to nobody
fn no_marker(s: &Snapshot) {
    let texts = s.candidates.iter().chain([&s.commit, &s.preedit]);
    assert!(!texts.flatten().any(|c| *c == CHAIZI), "{s:?}");
}

const PARTS: &str = "niuniuniu\t犇\nniuniu\t甲\nmiuniu\t乙\nhaohaohao\t好\n";

#[test]
fn each_grouped_keyboards_u_finds_a_character_by_its_parts() {
    run(&with_parts(PARTS), With::default(), |w| {
        for (i, b) in BOARDS.iter().enumerate() {
            let u = w.u(i, "");
            assert!(u.handled);
            assert_eq!((lossy(&u.preedit), lossy(&u.candidates[0])), ("U".into(), "U".into()), "{}", b.session);
            no_marker(&u);
            let s = w.u(i, "niuniuniu");
            no_marker(&s);
            // several letters a key cannot be read: the parts' full pinyin shows
            assert_eq!(
                (lossy(&s.preedit), lossy(&s.candidates[0])),
                ("U niu niu niu".into(), "犇".into()),
                "{}",
                b.session
            );
            assert_eq!(w.pick(b.im, 0), "犇");
        }
    });
}

#[test]
fn after_a_grouped_keyboards_u_enter_backspace_and_the_bars_keys_do_as_in_typing() {
    run(&with_parts(PARTS), With::default(), |w| {
        for (i, b) in BOARDS.iter().enumerate() {
            w.u(i, "niuniuniu");
            let enter = w.event(b.im, event::ENTER, 0);
            assert!(lossy(&enter.commit).starts_with('U') && enter.commit.len() > 1, "{}: {enter:?}", b.session);
            no_marker(&enter);
            w.u(i, "");
            assert_eq!(lossy(&w.event(b.im, event::ENTER, 0).commit), "U");
            // the keys go first, then the U
            w.u(i, "niuniuniu");
            let keys = (b.codes)("niuniuniu").len();
            let left = (0..keys).map(|_| w.event(b.im, event::BACKSPACE, 0)).last().unwrap();
            assert_eq!(lossy(&left.preedit), "U", "{}", b.session);
            let gone = w.event(b.im, event::BACKSPACE, 0);
            assert!(gone.preedit.is_empty() && gone.candidates.is_empty());
            // mid-typing it ends the typing and goes in after it
            w.press_keys(b.im, &(b.codes)("niuniu"));
            let at = CHAIZI_KEYBOARDS.iter().position(|(s, _)| *s == b.session).unwrap();
            let u = w.event(b.im, event::CHAR, CHAIZI_U.0 + at as i32);
            assert!(u.handled && u.commit.len() > 1 && lossy(&u.commit).ends_with('U') && u.preedit.is_empty());
            no_marker(&u);
            for c in [' ', '1', '7'] {
                w.u(i, "");
                let after = w.event(b.im, event::CHAR, c as i32);
                let got = (lossy(&after.commit), after.handled, after.preedit.is_empty());
                assert_eq!(got, ("U".into(), false, true), "{} {c:?}", b.session);
            }
        }
    });
}

#[test]
fn with_parts_off_a_grouped_keyboards_u_is_the_letter() {
    let settings = EngineSettings { chaizi: false, ..shown() };
    run(&with_parts(PARTS), With::settings(settings), |w| {
        for (i, b) in BOARDS.iter().enumerate() {
            let u = w.u(i, "");
            assert_eq!((u.handled, lossy(&u.commit), u.preedit.is_empty()), (true, "U".into(), true), "{}", b.session);
        }
    });
}

// m and n share the nine keys' 6
#[test]
fn a_syllable_taken_off_the_bar_keeps_the_parts_spelt_with_it() {
    run(&with_parts(PARTS), With::default(), |w| {
        let s = w.u(0, "niuniu");
        assert!(has(&strings(&s.candidates), "甲") && has(&strings(&s.candidates), "乙"));
        let at = strings(&s.syllables).iter().position(|t| t == "miu").unwrap();
        let taken = w.event(PINYIN, event::CHAR, i32::from(keyboard::syllable_key(at as i32, s.syllables_id)));
        let left = strings(&taken.candidates);
        assert!(left[0] == "乙" && !has(&left, "甲"), "{left:?}");
    });
}

#[test]
fn the_u_after_another_grouped_keyboard_goes_to_its_own() {
    for (from, to) in [(2, 0), (0, 1), (3, 5)] {
        run(&with_parts(PARTS), With::default(), |w| {
            w.press_keys(BOARDS[from].im, &(BOARDS[from].codes)("niuniu"));
            w.event(BOARDS[from].im, event::ENTER, 0);
            assert_eq!(strings(&w.u(to, "niuniuniu").candidates)[0], "犇", "{}", BOARDS[to].session);
        });
    }
}

#[test]
fn a_layouts_own_groups_find_the_parts_by_them() {
    let own = ["abcd", "efgh", "ijkl", "mnop", "qrst", "uvwx", "yz"];
    let letters = NineKeyLetters::custom(&own);
    let settings = EngineSettings { own_keys: Some(own.map(String::from).into()), ..shown() };
    let shuangpins = |keys: &[i32]| keys.iter().map(|c| SHUANGPIN_OWN.0 + c - CUSTOM_BLOCK.0).collect();
    run(&with_parts(PARTS), With::settings(settings), |w| {
        let typed = typings(&letters, "niuniuniu");
        for (im, session, keys) in
            [(PINYIN, im::PINYIN_KEYS_OWN, typed.clone()), (im::SHUANGPIN, im::SHUANGPIN_KEYS_OWN, shuangpins(&typed))]
        {
            let at = CHAIZI_KEYBOARDS.iter().position(|(s, _)| *s == session).unwrap();
            w.event(im, event::CHAR, CHAIZI_U.0 + at as i32);
            assert_eq!(strings(&w.press_keys(im, &keys).candidates)[0], "犇", "{im}");
        }
    });
}

#[test]
fn nothing_found_by_parts_is_learned_and_a_blocked_one_is_not_offered() {
    for (i, b) in BOARDS.iter().enumerate() {
        let dir = Dir::new();
        run(&with_parts(PARTS), With::dir(&dir), |w| {
            w.u(i, "niuniuniu");
            w.pick(b.im, 0);
            // 好 is a dictionary word: the fallback puts the U and it together
            w.u(i, "haohaohao");
            let all = w.all(b.im);
            let fallback = all.iter().position(|t| t.starts_with('U') && t.chars().count() > 1).expect("a fallback");
            w.pick(b.im, fallback as i32);
            assert!(w.words(UserWordKind::Learned).iter().all(|t| t != "犇" && !t.starts_with('U')));
            w.u(i, "haohaohao");
            let at = w.at(b.im, "好");
            w.event(b.im, event::BLOCK, at);
            let after = strings(&w.u(i, "haohaohao").candidates);
            let parts: Vec<String> = after.into_iter().take_while(|t| !t.starts_with('U')).collect();
            assert!(!has(&parts, "好"), "{}: {parts:?}", b.session);
        });
    }
}

// m and n share the nine keys' 6, b and n the 14 and 18 keys' bn: the parts' spelling is not how the keys read
#[test]
fn enter_after_a_grouped_keyboards_u_puts_in_what_the_keys_read_and_a_word_of_u_is_learned() {
    let mut b = words(&[("年", -2.0, "nian"), ("盘", -3.0, "pan")]);
    b.model.unigram("U盘", -3.0, 0.0).unwrap();
    b.entry("U盘", vec![syllables().id("U"), syllables().id("pan")], 0.0, 0).unwrap();
    let mut files = with_parts("miannian\t丙\nbiannian\t乙\n");
    files.pinyin(b);
    for (i, parts) in [(0, "miannian"), (1, "biannian"), (2, "biannian")] {
        let dir = Dir::new();
        run(&files, With::dir(&dir), |w| {
            w.press_keys(PINYIN, &(BOARDS[i].codes)(parts));
            assert_eq!(lossy(&w.event(PINYIN, event::ENTER, 0).commit), "niannian");
            let s = w.u(i, parts);
            assert_eq!(lossy(&s.preedit).replace(' ', ""), format!("U{parts}"));
            assert_eq!(lossy(&w.event(PINYIN, event::ENTER, 0).commit), "Uniannian");
            for (keys, text) in [("pan", "U盘"), ("niannian", "U年年")] {
                w.u(i, keys);
                let at = w.at(PINYIN, text);
                assert_eq!(w.pick(PINYIN, at), text);
            }
        });
        let state = record(&dir);
        let learned: Vec<String> = state.stats().keys().map(|k| lossy(&k.text)).collect();
        assert!(has(&learned, "U盘") && !learned.iter().any(|t| t.contains("U年")), "{learned:?}");
        assert!(state.stats().keys().all(|k| !k.code.keys.contains(&CHAIZI)), "filed under the U's key");
    }
}

// @Uat("PY-44")
#[test]
fn a_word_before_a_lone_u_put_in_stays_learned_as_the_u_is_deleted_and_none_follows_it() {
    for b in &BOARDS {
        for c in [' ', '1'] {
            let dir = Dir::new();
            run(&with_parts(PARTS), With::dir(&dir), |w| {
                w.press_keys(b.im, &(b.codes)("ni"));
                let at = w.at(b.im, "拟");
                assert_eq!(w.pick(b.im, at), "拟");
                let at = CHAIZI_KEYBOARDS.iter().position(|(s, _)| *s == b.session).unwrap();
                w.event(b.im, event::CHAR, CHAIZI_U.0 + at as i32);
                assert_eq!(lossy(&w.event(b.im, event::CHAR, c as i32).commit), "U");
                // the key put in after it, then the U
                (0..2).for_each(|_| drop(w.event(b.im, event::BACKSPACE, 0)));
                w.press_keys(b.im, &(b.codes)("hao"));
                let at = w.at(b.im, "好");
                w.pick(b.im, at);
            });
            let state = record(&dir);
            let used = state.stats().iter().any(|(k, s)| lossy(&k.text) == "拟" && s.uses.sum_from(i32::MIN) == 1);
            assert!(used, "{} {c:?}", b.session);
            let pairs: Vec<_> = state.pairs.keys().map(|p| (lossy(&p.prev), lossy(&p.next))).collect();
            assert!(pairs.is_empty(), "{} {c:?}: {pairs:?}", b.session);
        }
    }
}

// only the key list's U enters 拆字: the marker typed as itself (a user's own list item) is the app's
#[test]
fn the_marker_typed_as_itself_is_the_apps_and_ends_the_typing() {
    run(&with_parts(PARTS), With::default(), |w| {
        let raw = w.event(PINYIN, event::CHAR, i32::from(CHAIZI));
        assert!(!raw.handled && raw.preedit.is_empty());
        let first = w.press_keys(PINYIN, &(BOARDS[0].codes)("ni")).candidates[0].clone();
        let raw = w.event(PINYIN, event::CHAR, i32::from(CHAIZI));
        assert!(!raw.handled && raw.preedit.is_empty());
        assert_eq!(raw.commit, first);
    });
}

fn is_time(t: &str) -> bool {
    let (h, m) = t.split_once(':').unwrap_or(("", ""));
    (1..=2).contains(&h.len()) && m.len() == 2 && (h.to_string() + m).bytes().all(|b| b.is_ascii_digit())
}

fn is_date(t: &str) -> bool {
    let parts: Vec<&str> = t.split('-').collect();
    parts.iter().map(|p| p.len()).eq([4, 2, 2]) && t.bytes().all(|b| b == b'-' || b.is_ascii_digit())
}

#[test]
fn the_built_in_phrases_follow_their_setting() {
    let off = || EngineSettings { built_in_phrases: false, ..shown() };
    run(&Files::default(), With::default(), |w| {
        assert!(w.offered(PINYIN, "sj").iter().any(|t| is_time(t)));
        let table = w.offered(WUBI, "jjad");
        assert!(table[0] == "日期" && table.iter().any(|t| is_date(t)), "{table:?}");
        w.engines.set_settings(off());
        assert!(!w.offered(PINYIN, "sj").iter().any(|t| is_time(t)));
        assert_eq!(w.offered(WUBI, "jjad"), ["日期"]);
    });
}

fn own_phrases(phrases: &str) -> Additions {
    Additions { phrases: phrases.to_string(), ..Additions::default() }
}

#[test]
fn common_words_read_anew_are_offered_at_once() {
    let common = |to: &str| Additions {
        common_words: format!("# youmo-common-words 1\n你好[ni hao]\t{to}\n"),
        ..Additions::default()
    };
    run(&Files::default(), With { additions: Some(common("您好啊")), ..With::default() }, |w| {
        assert!(has(&w.offered(PINYIN, "nihao"), "您好啊"));
        w.engines.reload(common("你们好"));
        let now = w.offered(PINYIN, "nihao");
        assert!(has(&now, "你们好") && !has(&now, "您好啊"), "{now:?}");
    });
}

// a session keeps its phrase book, so each switch must make the sessions anew
#[test]
fn with_habits_off_the_built_in_dates_come_in_place_of_the_users_phrase() {
    let with = With { additions: Some(own_phrases("rq,1=我的日期\n")), ..With::default() };
    run(&Files::default(), with, |w| {
        assert_eq!(w.offered(WUBI, "jjad"), ["日期"]);
        assert!(has(&w.offered(PINYIN, "rq"), "我的日期"));
        w.engines.set_use_habits(false);
        let borrowed = w.offered(WUBI, "jjad");
        assert!(borrowed[0] == "日期" && borrowed.iter().any(|t| is_date(t)), "{borrowed:?}");
        assert!(!has(&w.offered(PINYIN, "rq"), "我的日期"));
        w.engines.set_use_habits(true);
        assert_eq!(w.offered(WUBI, "jjad"), ["日期"]);
        // the user's phrase deleted: the built-in dates are theirs again
        w.engines.reload(own_phrases(""));
        assert!(w.offered(WUBI, "jjad").iter().any(|t| is_date(t)));
    });
}

fn phrases_on(shuangpin: &str, phrases: &str) -> With<'static> {
    let settings = EngineSettings { shuangpin: shuangpin.into(), ..shown() };
    With { additions: Some(own_phrases(phrases)), ..With::settings(settings) }
}

#[test]
fn on_luan17_a_phrase_key_is_typed_by_the_keys_labelled_with_it() {
    let phrases = "dz,1=地址\nlxd,1=联系电话\ndzyx,2=地址邮箱\nrq,1=我的日期\nkf,1=咖啡\npyq,1=朋友圈\nzd,1=字典\n\
                   wd,2=文档\nsm,1=什么\n";
    run(&Files::default(), phrases_on("Luan17", phrases), |w| {
        for (keys, at, text) in [
            ("dz", 0, "地址"),
            ("lxd", 0, "联系电话"),
            ("dzyx", 1, "地址邮箱"),
            // NR sends n, JK j, HP h, WZ w, MS m: their labels' other initials are typed on them
            ("nq", 0, "我的日期"),
            ("jf", 0, "咖啡"),
            ("hyq", 0, "朋友圈"),
            ("wd", 0, "字典"),
            ("wd", 1, "文档"),
            ("sm", 0, "什么"),
            ("mm", 0, "什么"),
        ] {
            assert_eq!(w.offered(SHUANGPIN, keys)[at], text, "{keys}");
        }
    });
    // elsewhere 自然码's v types zh, yet a phrase key is the letters typed
    run(&Files::default(), phrases_on("Ziranma", "zd,1=字典\n"), |w| {
        assert!(!has(&w.offered(SHUANGPIN, "vd"), "字典"));
        assert_eq!(w.offered(SHUANGPIN, "zd")[0], "字典");
    });
}

#[test]
fn the_built_in_dates_are_on_no_shuangpin() {
    for scheme in ["Luan17", "Ziranma"] {
        run(&Files::default(), phrases_on(scheme, ""), |w| {
            for keys in ["sj", "xq"] {
                let shown = w.offered(SHUANGPIN, keys);
                let built_in = |t: &String| is_time(t) || t.starts_with("星期") || t.starts_with('周');
                assert!(!shown.iter().any(built_in), "{scheme} {keys}: {shown:?}");
            }
        });
    }
}

// 乱序17's screen has no p for the strokes
#[test]
fn shuangpins_capital_u_looks_up_by_strokes_only_where_its_switch_and_scheme_let_it() {
    for (chaizi, scheme, looks) in [(true, "Xiaohe", true), (false, "Xiaohe", false), (true, "Luan17", false)] {
        let settings = EngineSettings { chaizi, shuangpin: scheme.into(), ..shown() };
        run(&Files::default(), With::settings(settings), |w| {
            assert_eq!(w.typed(SHUANGPIN, "Uzph").contains(&"好".to_string()), looks, "{chaizi} {scheme}");
        });
    }
}

#[test]
fn two_keyboards_that_group_alike_take_characters_apart_each_by_its_own_codes() {
    run(&Files::default(), With::default(), |w| {
        let nine = w.assets.keyed_parts(&NineKeyLetters::standard(), None);
        let own = NineKeyLetters::custom(&["abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"]);
        assert!(!std::rc::Rc::ptr_eq(&nine, &w.assets.keyed_parts(&own, None)));
    });
}
